//! VOICEVOX ENGINE で 1 文ずつ WAV を作る。同じ文と設定なら、前に作った WAV を使い直す (manifest.json)。
//! ENGINE は別のコンテナ (run.sh が起こす) を HTTP で叩く。CORE を直に呼ばない理由は README の「依存を選んだ記録」
use serde_json::{Map, Value};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::err::{bail, Ctx, Result};
use crate::js::json;
use crate::tokens::{tokens, Kansai};

use super::kansai::{self, Phrase};

pub const SAMPLE_RATE: u32 = 48000;

pub fn base() -> String {
    std::env::var("VOICEVOX_URL").unwrap_or("http://127.0.0.1:50021".into())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(300))).build().into()
}

fn enc(s: &str) -> String {
    // encodeURIComponent
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// ENGINE が起きるまで待つ。版を返す
pub fn wait_engine(timeout_sec: u64) -> Result<String> {
    let until = Instant::now() + Duration::from_secs(timeout_sec);
    let a = agent();
    let mut last = String::new();
    while Instant::now() < until {
        match a.get(format!("{}/version", base())).call() {
            Ok(mut r) => {
                let v: Value = r.body_mut().read_json()?;
                return Ok(v.as_str().map(String::from).unwrap_or(v.to_string()));
            }
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    bail!("VOICEVOX ENGINE ({}) に繋がらない: {last}", base())
}

pub struct Synth {
    pub wav: Vec<u8>,
    pub kana: String,
    /// 拍 (モーラ) の終わりの時刻 (秒。WAV の頭から。ポーズの拍は入れない)。合成に渡した AudioQuery から計算する
    pub mora_ends: Vec<f64>,
}

/// AudioQuery の拍の終わりの時刻 (秒)。ENGINE と同じく、頭の無音 (prePhonemeLength)・子音と母音の長さ・
/// ポーズ (pauseLength があればそれ、無ければ拍の長さ × pauseLengthScale) を足し、全部を話速 (speedScale) で割る
pub fn mora_ends(q: &Value) -> Vec<f64> {
    let f = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_f64());
    let speed = f(q, "speedScale").unwrap_or(1.0).max(0.01);
    let pause_scale = f(q, "pauseLengthScale").unwrap_or(1.0);
    let pause_len = f(q, "pauseLength");
    let mut t = f(q, "prePhonemeLength").unwrap_or(0.1);
    let mut out = Vec::new();
    for ap in q.get("accent_phrases").and_then(|a| a.as_array()).into_iter().flatten() {
        for m in ap.get("moras").and_then(|a| a.as_array()).into_iter().flatten() {
            t += f(m, "consonant_length").unwrap_or(0.0) + f(m, "vowel_length").unwrap_or(0.0);
            out.push(t / speed);
        }
        if let Some(pm) = ap.get("pause_mora").filter(|p| !p.is_null()) {
            t += pause_len.unwrap_or(f(pm, "vowel_length").unwrap_or(0.0)) * pause_scale;
        }
    }
    out
}

/// 文の拍の数 (audio_query の拍。ポーズの拍は数えない)
pub fn count_moras(text: &str) -> Result<usize> {
    let speaker = tokens().voice.speaker_id;
    let q: Value = agent().post(format!("{}/audio_query?speaker={speaker}&text={}", base(), enc(text))).send_empty().ctx(|| format!("audio_query: {text}"))?.body_mut().read_json()?;
    Ok(q.get("accent_phrases").and_then(|a| a.as_array()).map(|a| a.iter().map(|ap| ap.get("moras").and_then(|m| m.as_array()).map(|m| m.len()).unwrap_or(0)).sum()).unwrap_or(0))
}

/// 声から一部を切り抜く (場面 0 のダイジェストのひと言)。a・b (秒) の前後 30ms で一番静かな所で切り、両端に 8ms のフェード
pub fn snip_wav(w: &WavInfo, a: f64, b: f64) -> Vec<i16> {
    let (_, sa) = cut_wav(w, a);
    let (head, _) = cut_wav(w, b);
    let start = ((sa * w.rate as f64) as usize).min(head.len());
    let mut pcm = head[start..].to_vec();
    let fade = ((w.rate as f64 * 0.008) as usize).min(pcm.len());
    for (k, v) in pcm.iter_mut().take(fade).enumerate() {
        *v = (*v as f64 * k as f64 / fade as f64) as i16;
    }
    pcm
}

/// 声を途中で切る (スマッシュカットの型 1)。at (秒) の前後 30ms で一番静かな 5ms の所で切り、切り口に 8ms のフェード。
/// 切った所の秒を返す
pub fn cut_wav(w: &WavInfo, at: f64) -> (Vec<i16>, f64) {
    let rate = w.rate as f64;
    let win = (rate * 0.005) as usize;
    let c = (at * rate) as i64;
    let lo = (c - (rate * 0.03) as i64).max(0) as usize;
    let hi = ((c + (rate * 0.03) as i64).max(0) as usize).min(w.pcm.len().saturating_sub(win));
    let mut best = (f64::INFINITY, (c.max(0) as usize).min(w.pcm.len()));
    let mut i = lo;
    while i < hi {
        let e: f64 = w.pcm[i..i + win].iter().map(|v| (*v as f64).powi(2)).sum();
        if e < best.0 {
            best = (e, i + win / 2);
        }
        i += (win / 2).max(1);
    }
    let end = best.1.min(w.pcm.len());
    let mut pcm = w.pcm[..end].to_vec();
    let fade = ((rate * 0.008) as usize).min(pcm.len());
    let n = pcm.len();
    for k in 0..fade {
        let g = k as f64 / fade as f64;
        pcm[n - 1 - k] = (pcm[n - 1 - k] as f64 * g) as i16;
    }
    (pcm, end as f64 / rate)
}

/// 1 文を声にする。preset は tokens.json の voice.preset に重ねる値 (話速の聞き比べ)
pub fn synth(text: &str, preset: &Map<String, Value>, rate: Option<u32>) -> Result<Synth> {
    synth_with(text, preset, rate, |_, _| Ok(()))
}

/// 1 文を声にする。edit は audio_query と synthesis の間で AudioQuery を書き換える
/// (関西のアクセント。edit(書き換えるもの, 標準語のままのもの))
pub fn synth_with(text: &str, preset: &Map<String, Value>, rate: Option<u32>, edit: impl FnOnce(&mut Value, &Value) -> Result<()>) -> Result<Synth> {
    // 話者 (スタイル) は preset の "speaker" で文ごとに替えられる (2026-11-28。スマッシュカットの言いかけだけ)
    let speaker = preset.get("speaker").and_then(|v| v.as_u64()).map(|v| v as u32).unwrap_or(tokens().voice.speaker_id);
    let a = agent();
    let mut q: Value = a
        .post(format!("{}/audio_query?speaker={speaker}&text={}", base(), enc(text)))
        .send_empty()
        .ctx(|| format!("audio_query: {text}"))?
        .body_mut()
        .read_json()?;
    let kana = q.get("kana").and_then(|k| k.as_str()).unwrap_or("").to_string();
    let o = q.as_object_mut().ctx(|| "audio_query の形が違う".into())?;
    for (k, v) in preset.iter().filter(|(k, _)| k.as_str() != "speaker") {
        o.insert(k.clone(), v.clone());
    }
    if let Some(r) = rate {
        o.insert("outputSamplingRate".into(), r.into());
        o.insert("outputStereo".into(), false.into());
    }
    let orig = q.clone();
    edit(&mut q, &orig)?;
    let ends = mora_ends(&q);
    if let Ok(d) = std::env::var("DUMP_QUERY") {
        // 確かめる用: 書き換えた AudioQuery を置く (kansai/tools/synth.ps1 の -JsonDir と見比べる)
        let _ = std::fs::create_dir_all(&d);
        let n = std::fs::read_dir(&d).map(|it| it.count()).unwrap_or(0);
        let _ = std::fs::write(Path::new(&d).join(format!("{n:04}.json")), json(&q, 1));
    }
    let wav = a
        .post(format!("{}/synthesis?speaker={speaker}", base()))
        .header("content-type", "application/json")
        .send(json(&q, 0))
        .ctx(|| format!("synthesis: {text}"))?
        .body_mut()
        .with_config()
        .limit(1 << 30)
        .read_to_vec()?;
    Ok(Synth { wav, kana, mora_ends: ends })
}

// ---- WAV ------------------------------------------------------------------

pub struct WavInfo {
    pub samples: usize,
    pub rate: u32,
    pub channels: u16,
    pub sec: f64,
    pub pcm: Vec<i16>,
}

pub fn read_wav(buf: &[u8]) -> Result<WavInfo> {
    let tag = |o: usize| buf.get(o..o + 4).unwrap_or(b"");
    let u16at = |o: usize| u16::from_le_bytes([buf[o], buf[o + 1]]);
    let u32at = |o: usize| u32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
    if tag(0) != b"RIFF" || tag(8) != b"WAVE" {
        bail!("WAV でない");
    }
    let (mut o, mut rate, mut channels, mut bits) = (12usize, 0u32, 0u16, 0u16);
    while o + 8 <= buf.len() {
        let id = tag(o);
        let size = u32at(o + 4) as usize;
        if id == b"fmt " {
            channels = u16at(o + 10);
            rate = u32at(o + 12);
            bits = u16at(o + 22);
        } else if id == b"data" {
            if bits != 16 {
                bail!("16bit でない: {bits}");
            }
            let len = size.min(buf.len() - o - 8);
            let pcm: Vec<i16> = buf[o + 8..o + 8 + len].as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect();
            let samples = pcm.len() / channels.max(1) as usize;
            return Ok(WavInfo { samples, rate, channels, sec: samples as f64 / rate as f64, pcm });
        }
        o += 8 + size + (size % 2);
    }
    bail!("WAV に data が無い")
}

pub fn read_wav_file(p: &Path) -> Result<WavInfo> {
    read_wav(&std::fs::read(p).ctx(|| format!("{} を読めない", p.display()))?).ctx(|| p.display().to_string())
}

#[derive(Clone, Copy, Debug)]
pub struct Silence {
    pub lead_sec: f64,
    pub trail_sec: f64,
    pub longest_gap_sec: f64,
    pub peak_db: f64,
    pub all_silent: bool,
}

/// 無音の様子 (10ms ごとの RMS が -40dBFS より下を無音とみる)
pub fn silence(w: &WavInfo) -> Silence {
    let win = crate::js::round(w.rate as f64 / 100.0) as usize;
    let n = w.samples / win;
    let mut quiet = Vec::with_capacity(n);
    let mut peak = 0f64;
    for i in 0..n {
        let mut s = 0.0;
        for k in 0..win {
            let v = w.pcm[(i * win + k) * w.channels as usize] as f64 / 32768.0;
            s += v * v;
            peak = peak.max(v.abs());
        }
        quiet.push(20.0 * ((s / win as f64).sqrt() + 1e-9).log10() < -40.0);
    }
    let mut lead = 0;
    while lead < n && quiet[lead] {
        lead += 1;
    }
    let mut trail = 0;
    while trail < n - lead && quiet[n - 1 - trail] {
        trail += 1;
    }
    let (mut longest, mut run) = (0, 0);
    for &q in &quiet[lead..n - trail] {
        if q {
            run += 1;
        } else {
            longest = longest.max(run);
            run = 0;
        }
    }
    Silence {
        lead_sec: lead as f64 / 100.0,
        trail_sec: trail as f64 / 100.0,
        longest_gap_sec: longest as f64 / 100.0,
        peak_db: 20.0 * (peak + 1e-9).log10(),
        all_silent: lead >= n,
    }
}

/// 16bit・モノラルの WAV
pub fn pcm_wav(pcm: &[i16], rate: u32) -> Vec<u8> {
    let n = pcm.len() as u32;
    let mut b = Vec::with_capacity(44 + pcm.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n * 2).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(n * 2).to_le_bytes());
    for s in pcm {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

// ---- 使い直し -----------------------------------------------------------------

/// 文の名前 → { speak, preset, kana } (書いた順のまま)
pub type Manifest = Map<String, Value>;

pub fn preset_key() -> String {
    let t = tokens();
    let mut o = Map::new();
    o.insert("id".into(), t.voice.speaker_id.into());
    for (k, v) in &t.voice.preset {
        o.insert(k.clone(), v.clone());
    }
    o.insert("rate".into(), SAMPLE_RATE.into());
    json(&Value::Object(o), 0)
}

pub fn load_manifest(p: &Path) -> Result<Manifest> {
    if !p.exists() {
        return Ok(Map::new());
    }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p)?).ctx(|| format!("{} の形が違う", p.display()))?;
    Ok(v.as_object().cloned().unwrap_or_default())
}

/// アクセントの当て方 (edit が文ごとに渡す)
pub enum Accent<'a> {
    Standard,
    /// 関西: 当て方の値と、その文の TSV の句 (無ければ None。標準語のままにする)
    Kansai(&'a Kansai, Option<&'a Vec<Phrase>>),
}

pub struct Made {
    /// VOICEVOX の読み (東京式の印つき)
    pub kana: String,
    pub reused: bool,
    /// 関西にするはずが、標準語のままにした理由
    pub standard_why: Option<String>,
    /// 関西にしたが、読みが TSV と違う (句の数が同じなので型をそのまま当てた)
    pub kansai_note: Option<String>,
    /// 数の前に溜めを入れた句 (関西の工夫の tame)
    pub tamed: Vec<String>,
    /// 拍の終わりの時刻 (秒。合成に渡した AudioQuery から。ダイジェストの切り抜きに使う)
    pub mora_ends: Vec<f64>,
}

/// 声を作るか、前のものを使い直す。text は台本の表記の文 (関西の工夫で、溜めを入れる数を探す)
/// cut があれば、声を cut (読みの置き換えのあとの前半) の最後の拍で切る (スマッシュカットの型 1。speak は続きまで書いた文)
#[allow(clippy::too_many_arguments)]
/// over: 文ごとに voice.preset に重ねる値 (tokens の pace.rules の speedScale と、話者の "speaker")
pub fn synth_cached(m: &mut Manifest, dir: &Path, name: &str, speak: &str, text: &str, accent: &Accent, cut: Option<&str>, need_moras: bool, over: &Map<String, Value>) -> Result<Made> {
    let file = dir.join(name);
    let accent_key = match accent {
        Accent::Standard => "standard".to_string(),
        Accent::Kansai(v, rows) => kansai::cache_key(v, *rows),
    };
    let key = if over.is_empty() { preset_key() } else { format!("{}+{}", preset_key(), json(&Value::Object(over.clone()), 0)) };
    let strs = |hit: &Value, k: &str| -> Vec<String> { hit.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() };
    if let Some(hit) = m.get(name)
        && hit.get("speak").and_then(|v| v.as_str()) == Some(speak)
        && hit.get("text").and_then(|v| v.as_str()).unwrap_or(text) == text
        && hit.get("preset").and_then(|v| v.as_str()) == Some(key.as_str())
        && hit.get("accent").and_then(|v| v.as_str()).unwrap_or("standard") == accent_key
        // 標準語のままにした文は、当て方を直したときに関西になるかもしれないので、毎回作り直す
        && hit.get("standardWhy").is_none()
        && hit.get("cut").and_then(|v| v.as_str()) == cut
        && (!need_moras || hit.get("moraEnds").is_some())
        && file.exists()
    {
        return Ok(Made {
            kana: hit.get("kana").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            reused: true,
            standard_why: hit.get("standardWhy").and_then(|v| v.as_str()).map(String::from),
            kansai_note: hit.get("kansaiNote").and_then(|v| v.as_str()).map(String::from),
            tamed: strs(hit, "tamed"),
            mora_ends: hit.get("moraEnds").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default(),
        });
    }
    let (mut why, mut note, mut tamed): (Option<String>, Option<String>, Vec<String>) = (None, None, vec![]);
    // 関西のときは、声の設定を voice.kansai.extras.preset で上書きする (間 1.2 → 1.0)
    let mut preset = tokens().voice.preset.clone();
    if let Accent::Kansai(v, _) = accent {
        for (k, val) in &v.extras.preset {
            preset.insert(k.clone(), val.clone());
        }
    }
    for (k, val) in over {
        preset.insert(k.clone(), val.clone());
    }
    let s = synth_with(speak, &preset, Some(SAMPLE_RATE), |q, orig| {
        // 1 語が 2 句に分かれたら、TSV の句に合わせてまとめる (高さの基準の orig も同じ形に)
        let mut orig_m = orig.clone();
        if let Accent::Kansai(_, Some(r)) = accent {
            kansai::merge_split(q, &mut orig_m, r);
        }
        let orig = &orig_m;
        if let Accent::Kansai(v, rows) = accent {
            match kansai::check(q, *rows) {
                Ok(n) => {
                    note = n;
                    kansai::apply(q, orig, rows.unwrap(), v)?;
                    tamed = kansai::apply_extras(q, orig, &v.extras, text);
                }
                Err(e) => why = Some(e),
            }
        }
        Ok(())
    })?;
    let mut e = Map::new();
    match cut {
        // スマッシュカットの型 1: 続きまで作り、prefix の最後の拍の終わりで切る (切り口は 8ms のフェード)
        Some(prefix) => {
            let n = count_moras(prefix)?;
            let at = s.mora_ends.get(n.saturating_sub(1)).copied().unwrap_or(0.0);
            let w = read_wav(&s.wav)?;
            let (pcm, sec) = cut_wav(&w, at);
            std::fs::write(&file, pcm_wav(&pcm, w.rate))?;
            e.insert("cut".into(), prefix.into());
            e.insert("cutSec".into(), sec.into());
            e.insert("cutMoras".into(), n.into());
        }
        None => std::fs::write(&file, &s.wav)?,
    }
    e.insert("speak".into(), speak.into());
    e.insert("text".into(), text.into());
    e.insert("preset".into(), key.into());
    e.insert("kana".into(), s.kana.clone().into());
    e.insert("accent".into(), accent_key.into());
    if let Some(w) = &why {
        e.insert("standardWhy".into(), w.clone().into());
    }
    if let Some(n) = &note {
        e.insert("kansaiNote".into(), n.clone().into());
    }
    if !tamed.is_empty() {
        e.insert("tamed".into(), Value::Array(tamed.iter().map(|t| Value::from(t.clone())).collect()));
    }
    e.insert("moraEnds".into(), Value::Array(s.mora_ends.iter().map(|x| Value::from((x * 10000.0).round() / 10000.0)).collect()));
    m.insert(name.into(), Value::Object(e));
    Ok(Made { kana: s.kana, reused: false, standard_why: why, kansai_note: note, tamed, mora_ends: s.mora_ends })
}
