//! 台本 → 声の WAV・字幕 (焼き付ける PNG と控えの SRT)・Resolve のタイムライン (FCPXML) を作る。
//! 使い方: ./run.sh edit 01        (<作品>/01/script.md → <作品>/build/01/。<作品> は KAMISHIBAI_WORK)
//!         ./run.sh edit --script /work/02/script.md --out /work/build/02 [--fps 24]
//! 写真は /photos (run.sh が <作品>/photos か PHOTOS を読み取り専用で置く) から、1920×1080 の PNG にして build に写す。
pub mod anim;
pub mod fcpxml;
pub mod kansai;
pub mod legibility;
pub mod loudness;
pub mod music;
pub mod overlap;
pub mod pictures;
pub mod readings_extra;
pub mod reveal;
pub mod script;
pub mod sfx;
pub mod subs;
pub mod timeline;
pub mod voicevox;

use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::build::{clean, write};
use crate::err::{Ctx, Result, bail};
use crate::js::{self, fixed, num, pad, round};
use crate::raster::{png, render};
use crate::tokens::{dark_variant, palette, tokens};
use legibility::{MIN_CONTRAST, bad_ratio, underlay};
use pictures::{Kind, Slot};
use script::{PauseKind, Scene};
use subs::Sub;
use timeline::{Audio, AudioTrack, Still, Timeline, Track};
use voicevox::{SAMPLE_RATE, Silence};

pub struct Args {
    pub video: Option<String>,
    pub script: Option<String>,
    pub out: Option<String>,
    pub fps: Option<f64>,
    pub photos: Option<String>,
}

/// パスを今の場所から絶対にして、. と .. を外す (Node の path.resolve)
pub fn resolve(p: &str) -> PathBuf {
    let base = std::env::current_dir().unwrap_or_default().join(p);
    let mut out = PathBuf::new();
    for c in base.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// 「@end+0.2」「@smash1+2.5」の + の後ろの秒 (2026-11-28)
fn word_offset(w: &str) -> Option<f64> {
    w.starts_with('@').then(|| w.split_once('+')).flatten().and_then(|(_, x)| x.trim().parse().ok())
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

pub(crate) fn base_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// 回 NN の書き出し先 (作品のフォルダの build/NN)
pub fn build_dir(nn: &str) -> PathBuf {
    crate::work::build(nn)
}

/// 回 NN の台本 (作品のフォルダの NN/script.md)
pub fn script_of(nn: &str) -> Result<PathBuf> {
    crate::work::script(nn)
}

/// 決まった形の正規表現 (static の LazyLock で 1 回だけ作るときに使う)
pub(crate) fn re(s: &str) -> regex::Regex {
    regex::Regex::new(s).unwrap()
}

/// encodeURI (空白や日本語を %XX に。; , / ? : @ & = + $ # と英数字・- _ . ! ~ * ' ( ) は残す)
fn encode_uri(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b";,/?:@&=+$-_.!~*'()#".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// URL の %XX をすべてバイトに戻す (%23 の # や %3F の ? も)。%XX でない % はそのまま
fn decode_uri(s: &str) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let (Some(&h), Some(&l)) = (b.get(i + 1), b.get(i + 2))
            && let (Some(h), Some(l)) = (hex(h), hex(l))
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 名前の終わりの .jpg・.jpeg を、大文字小文字を問わずに取る (.JPEG・.Jpg も)
fn strip_jpeg_ext(name: &str) -> &str {
    for ext in [".jpeg", ".jpg"] {
        if name.len() >= ext.len()
            && let Some(tail) = name.get(name.len() - ext.len()..)
            && tail.eq_ignore_ascii_case(ext)
        {
            return &name[..name.len() - ext.len()];
        }
    }
    name
}

fn list_dir(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(d).map(|it| it.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// 文 (台本の書き方)・声の聞こえる所の頭と終わり (フレーム)
struct Spoken<'a> {
    text: &'a str,
    a: i64,
    b: i64,
}

struct Clip {
    name: String,
    file: PathBuf,
    text: String,
    speak: String,
    kana: String,
    samples: usize,
    sec: f64,
    sil: Silence,
    /// 拍の終わりの時刻 (秒。ダイジェストの切り抜きのときだけ入る)
    mora_ends: Vec<f64>,
    /// 話す人 (tokens の voice.speakers の鍵。2026-11-30)
    speaker: String,
}

/// 録った声 (持ち主の肉声) を 48kHz・モノラル・16bit にして raw に置く。まだ無ければ、文の字数から長さを決めた仮の無音を置く。
/// 返すのは (録った声があったか, 元のファイル)
fn recorded_voice(out_dir: &Path, sp: &crate::tokens::Speaker, name: &str, text: &str, raw: &Path) -> Result<(bool, PathBuf)> {
    let dir = sp.recorded.clone().unwrap_or_else(|| "voice/owner".into());
    let src = out_dir.join(&dir).join(name);
    let dst = raw.join(name);
    if src.exists() {
        loudness::ffmpeg(&["-y", "-i", &src.to_string_lossy(), "-ar", &SAMPLE_RATE.to_string(), "-ac", "1", "-c:a", "pcm_s16le", &dst.to_string_lossy()])?;
        return Ok((true, src));
    }
    // 仮の無音: 1 字あたりの秒 (句読点と空白は数えない) + 前後 0.1 秒ずつ
    let chars = text.chars().filter(|c| !c.is_whitespace() && !"、。？！「」…—".contains(*c)).count();
    let sec = 0.2 + chars as f64 * sp.placeholder_sec_per_char.unwrap_or(0.16);
    let n = (sec * SAMPLE_RATE as f64).round() as usize;
    fs::write(&dst, voicevox::pcm_wav(&vec![0i16; n], SAMPLE_RATE))?;
    Ok((false, src))
}

struct Placed {
    clip: usize,
    start: i64,
    dur: i64,
    after: f64,
}

/// スマッシュカット (型 1・型 2・型 3) を置いた所 (フレーム): 切った所 = 前の声の聞こえる終わり・戻る所 = 次の声の聞こえる頭
struct SmashEvent {
    scene: usize,
    index: usize,
    cut_frame: i64,
    resume: i64,
    clip: usize,
}

struct SceneTime {
    scene: usize,
    start: i64,
    end: i64,
    placed: Vec<Placed>,
    chapter: i64,
}

/// 写真の PNG (暗くしたか・書類か)
struct PhotoInfo {
    plain: PathBuf,
    dim: Option<PathBuf>,
    paper: f64,
}

/// 関西の工夫の書き方 (readings.md と画面に出す)
fn extras_label(x: &crate::tokens::KansaiExtras) -> String {
    let mut v = Vec::new();
    if let Some(h) = x.head {
        v.push(format!("句の頭 {}倍", num(h)));
    }
    if x.devoice {
        v.push("無声の母音を有声に".into());
    }
    if let Some(o) = x.onemora {
        v.push(format!("1 拍の名詞 {}倍", num(o)));
    }
    if let Some(d) = x.downstep {
        v.push(format!("下がりを {} 戻す", num(d)));
    }
    if x.endx {
        v.push("文中・文末の言い方".into());
    }
    if let Some(t) = x.tame {
        v.push(format!("数の前の溜め {} 秒", num(t)));
    }
    for (k, val) in &x.preset {
        v.push(format!("{k} {val}"));
    }
    if v.is_empty() { "なし".into() } else { v.join("・") }
}

pub fn run(a: Args) -> Result<Timeline> {
    let t = tokens();
    let video = match (&a.video, &a.script) {
        (Some(v), _) => v.clone(),
        (None, Some(sp)) => crate::work::episode_of(&resolve(sp)),
        _ => bail!("使い方: ./run.sh edit 01  (または --script と --out)"),
    };
    let script_path = match &a.script {
        Some(sp) => PathBuf::from(sp),
        None => script_of(&video)?,
    };
    let out_dir = resolve(&a.out.clone().unwrap_or_else(|| s(&build_dir(&video))));
    let fps = a.fps.unwrap_or(t.video.fps);
    let (vw, vh) = (t.video.width, t.video.height);
    let photos_dir = PathBuf::from(a.photos.clone().unwrap_or("/photos".into()));
    let parts_dir = resolve(&s(&crate::work::out().join("png")));
    let ff = |sec: f64| round(sec * fps) as i64;

    // コンテナの中のパス (/work/... と /y/...) を、Resolve が開ける Windows のパス (file:///C:/...) にする。
    // 作品のフォルダ (/work) は HOST_WORK、道具のリポジトリ (/y) は HOST_ROOT
    let host_of = |k: &str| std::env::var(k).unwrap_or_default().replace('\\', "/").trim_end_matches('/').to_string();
    let (host_root, host_work) = (host_of("HOST_ROOT"), host_of("HOST_WORK"));
    // FCPXML に書くホストの絶対パスに要る。声や絵を作ったあとで止まらないように、先に確かめる
    if host_root.is_empty() && host_work.is_empty() {
        bail!("HOST_WORK も HOST_ROOT も無い (run.sh から動かす)");
    }
    let container_root = resolve("..");
    let container_work = resolve(&s(&crate::work::dir()));
    let host_path = |p: &Path| -> Result<String> {
        if !host_work.is_empty()
            && let Ok(rel) = p.strip_prefix(&container_work)
        {
            return Ok(format!("{host_work}/{}", s(rel)));
        }
        let rel = p.strip_prefix(&container_root).ctx(|| format!("作品のフォルダの外のファイル: {}", p.display()))?;
        if host_root.is_empty() {
            bail!("HOST_ROOT が無い: {}", p.display());
        }
        Ok(format!("{host_root}/{}", s(rel)))
    };
    let file_url = |p: &Path| -> String {
        let h = host_path(p).unwrap_or_else(|e| panic!("{e}"));
        format!("file:///{}", encode_uri(&h).replace('#', "%23").replace('?', "%3F"))
    };

    // ---- 台本 -------------------------------------------------------------------
    let md = fs::read_to_string(&script_path).ctx(|| format!("{} を読めない", script_path.display()))?;
    // クレジットの書いていない台本は、ほかの回 (番号の順) の台本のクレジットを使う
    let mut fallback_credit = None;
    for nn in crate::work::episodes() {
        if fallback_credit.is_none() {
            fallback_credit = script::parse_credit(&fs::read_to_string(crate::work::episode(&nn).join("script.md"))?);
        }
    }
    let script_name = crate::work::script_label(&script_path);
    let mut sc = match script::parse_script(&script_name, &md, fallback_credit) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("台本を読めない: {e}");
            std::process::exit(1);
        }
    };
    let mut used: Vec<(String, usize)> = Vec::new();
    // 台本の表を先に、足りない所を作品の readings.toml、道具の側の表 (どの作品でも正しい読み) の順で補う
    let work_readings = crate::work::readings();
    let tool_readings: Vec<&readings_extra::Extra> = readings_extra::EXTRA_READINGS.iter().filter(|e| !work_readings.iter().any(|w| w.surface == e.surface)).collect();
    let mut all_readings = sc.readings.clone();
    let extra = work_readings.iter().map(|w| (w.surface.as_str(), w.reading.as_str())).chain(tool_readings.iter().map(|e| (e.surface, e.reading)));
    for (surface, reading) in extra {
        if !sc.readings.iter().any(|r| r.surface == surface) {
            all_readings.push(script::Reading { surface: surface.into(), reading: reading.into() });
        }
    }
    // 小数の読みの規則 (2・5 を伸ばす。readings_extra::decimal_reading) が当たった数
    let mut decimal_log: Vec<String> = Vec::new();
    for scene in &mut sc.scenes {
        for x in &mut scene.sentences {
            // 「——」(スマッシュカットの切る所の印) は読ませない
            let (dec, hits) = readings_extra::decimal_reading(&x.text);
            decimal_log.extend(hits.into_iter().map(|h| format!("場面 {}: {h} (「{}」)", scene.id, x.text)));
            x.speak = script::apply_readings(&dec, &all_readings, &mut used).replace("——", "").replace('—', "");
        }
    }
    // スマッシュカットの型 1: 「X——」で切る文は、声を続きまで作り (絵の列の「声は「…」で作り」)、X の最後の拍で切る。
    // 字幕は台本の文 (「X——」) のまま
    let mut cut_of: HashMap<(usize, usize), String> = HashMap::new();
    let mut cut_notes: Vec<String> = Vec::new();
    for (si, scene) in sc.scenes.iter_mut().enumerate() {
        for sm in scene.smashes.clone() {
            let Some(after) = sm.after.as_deref() else { continue };
            if !sm.cut || !after.trim_end_matches('。').ends_with('—') {
                continue;
            }
            let head = after.trim_end_matches('。').trim_end_matches('—');
            let Some(j) = scene.sentences.iter().position(|x| x.text.trim_end_matches('。').trim_end_matches('—') == head) else {
                cut_notes.push(format!("場面 {}: 切る文「{after}」が読み上げに無い", scene.id));
                continue;
            };
            match &sm.voice_full {
                Some(full) if full.starts_with(head) => {
                    scene.sentences[j].speak = script::apply_readings(full, &all_readings, &mut used);
                    cut_of.insert((si, j), script::apply_readings(head, &all_readings, &mut used));
                    cut_notes.push(format!("場面 {}: 声は「{full}」で作り、「{head}」の最後の拍で切った", scene.id));
                }
                _ => cut_notes.push(format!("場面 {}: 「{after}」は続きの文 (声は「…」で作り) が無いので、言い切りの声のまま", scene.id)),
            }
        }
    }
    // 字幕の表記: 同じ対応表を逆に (読み → 表記) 使い、読み上げの文に直に書いてある読みを表記に戻す。
    // 短い読み (さん・キロ) は、ほかの語の中にも出るので戻さない (単位は subs::written が数の後だけ戻す)
    let mut notation: Vec<(String, String)> = all_readings
        .iter()
        .filter(|r| r.reading != r.surface && r.reading.chars().count() >= 3 && !r.reading.contains("キロ") && !["kg", "km"].contains(&r.surface.as_str()))
        .map(|r| (r.reading.clone(), r.surface.clone()))
        .collect();
    notation.sort_by_key(|x| std::cmp::Reverse(x.0.chars().count()));
    // 字幕のルビ: 語は tokens.json の subtitle.ruby.words。読みは対応表 (台本の表と readings_extra.rs) を先に使う
    let ruby: Vec<(String, String)> = t
        .subtitle
        .ruby
        .words
        .iter()
        .map(|(w, r)| {
            let from_table = all_readings.iter().find(|x| x.surface == *w).map(|x| x.reading.clone());
            (w.clone(), from_table.unwrap_or_else(|| r.as_str().unwrap_or("").to_string()))
        })
        .filter(|(_, r)| !r.is_empty())
        .collect();
    let n_sent: usize = sc.scenes.iter().map(|s| s.sentences.len()).sum();
    println!("台本: {} (場面 {}・文 {n_sent})", sc.title, sc.scenes.len());
    // 声の名前 (sNN[a-z]-MM.wav)
    let voice_name = |scene_id: &str, j: usize| {
        let digits: String = scene_id.chars().take_while(|c| c.is_ascii_digit()).collect();
        format!("s{}{}-{}.wav", pad(&digits, 2, '0'), &scene_id[digits.len()..], pad(j, 2, '0'))
    };
    // 場面 0 のダイジェストが切り抜く文 (拍の時刻が要る)
    let digest_need: Vec<String> = sc.scenes.iter().filter_map(|s| s.digest.as_ref()).flat_map(|d| d.clips.iter().flatten().map(|c| voice_name(&c.0, c.1))).collect();
    // 場面 0 の BGM (none / fast)。環境の DIGEST_BGM が先
    let digest_mode = std::env::var("DIGEST_BGM").ok().filter(|m| m == "none" || m == "fast").unwrap_or(t.audio.music.digest_mode.clone());

    // ---- 書き出し先 (前のものを消す。声は使い直すので消さない) -----------------------------
    clean(&out_dir.join("pictures"))?;
    clean(&out_dir.join("subtitles"))?;
    // render が書いた MP4 は消さない (書き直すのに数分かかる。台本を直したら render し直す)
    for n in list_dir(&out_dir) {
        let p = out_dir.join(&n);
        // 前の edit・render・upload が書いた次のものも消さない: hold-extra.json (場面の後に足す間)・youtube.json (upload の記録)・flicker.md (チラつきの検査)
        if !p.is_dir() && !n.ends_with(".mp4") && !["hold-extra.json", "youtube.json", "flicker.md"].contains(&n.as_str()) {
            fs::remove_file(&p)?;
        }
    }
    let raw = out_dir.join("voice/raw"); // VOICEVOX が出したまま (使い直す)。voice/ の直下は大きさをそろえたもの
    for d in [&raw, &out_dir.join("pictures"), &out_dir.join("subtitles")] {
        fs::create_dir_all(d)?;
    }

    // ---- 声 ---------------------------------------------------------------------
    let engine = voicevox::wait_engine(120)?;
    let manifest_path = raw.join("manifest.json");
    let mut manifest = voicevox::load_manifest(&manifest_path)?;
    let mut clips: Vec<Clip> = Vec::new();
    let mut scene_clips: Vec<Vec<usize>> = Vec::new();
    let (mut made, mut reused) = (0, 0);
    let mut wanted = vec!["manifest.json".to_string()];
    // 関西のアクセント (tokens.json の voice.accent)。型は <作品>/NN/kansai.tsv (読むだけ)
    let kansai_v = if t.voice.accent == "kansai" {
        let Some(k) = &t.voice.kansai else { bail!("voice.accent が kansai なのに voice.kansai が無い") };
        Some(k)
    } else {
        None
    };
    let tsv_path = kansai_v.map(|_| resolve(&s(&crate::work::episode(&video).join("kansai.tsv"))));
    // 型は NN/kansai.tsv だけを読む
    let kansai_table: Option<kansai::Table> = match (&tsv_path, kansai_v) {
        (Some(p), Some(_)) if p.exists() => Some(kansai::load(p)?),
        _ => None,
    };
    let mut standard_kept: Vec<(String, String)> = Vec::new();
    let mut kansai_differs: Vec<(String, String)> = Vec::new();
    let mut tamed_all: Vec<(String, String)> = Vec::new();
    // 録った声の文 (声の名前・文・置き場・あったか・秒)
    let mut recorded_list: Vec<(String, String, PathBuf, bool, f64)> = Vec::new();
    for (si, scene) in sc.scenes.iter().enumerate() {
        let mut list = Vec::new();
        for (j, x) in scene.sentences.iter().enumerate() {
            let digits: String = scene.id.chars().take_while(|c| c.is_ascii_digit()).collect();
            let name = format!("s{}{}-{}.wav", pad(&digits, 2, '0'), &scene.id[digits.len()..], pad(j + 1, 2, '0'));
            wanted.push(name.clone());
            let spk_conf = t.voice.speaker(&x.speaker);
            // 録った声の話者 (持ち主の肉声。2026-11-30): VOICEVOX で作らず、録った WAV か仮の無音を置く
            if spk_conf.recorded.is_some() {
                let (have, src) = recorded_voice(&out_dir, &spk_conf, &name, &x.text, &raw)?;
                let info = voicevox::read_wav_file(&raw.join(&name))?;
                let sil = if have { voicevox::silence(&info) } else { Silence { lead_sec: 0.1, trail_sec: 0.1, longest_gap_sec: 0.0, peak_db: -90.0, all_silent: false } };
                recorded_list.push((name.clone(), x.text.clone(), src, have, info.sec));
                list.push(clips.len());
                clips.push(Clip {
                    file: out_dir.join("voice").join(&name),
                    name,
                    text: x.text.clone(),
                    speak: x.speak.clone(),
                    kana: String::new(),
                    samples: info.samples,
                    sec: info.sec,
                    sil,
                    mora_ends: vec![],
                    speaker: x.speaker.clone(),
                });
                continue;
            }
            let accent = match kansai_v {
                Some(k) => voicevox::Accent::Kansai(k, kansai_table.as_ref().and_then(|tb| kansai::lookup(tb, &name, &x.speak))),
                None => voicevox::Accent::Standard,
            };
            // 段落 (場面) ごとの話す速さと、スマッシュカットの言いかけの声のスタイル (tokens の pace.rules。2026-11-28)
            let mut over = serde_json::Map::new();
            // 話者の声 (台本の「めたん:」など。tokens の voice.speakers。pace.rules の speaker はその上に重ねる)
            if let Some(id) = spk_conf.speaker_id.filter(|&id| id != t.voice.speaker_id) {
                over.insert("speaker".into(), id.into());
            }
            for (k, v) in &spk_conf.preset {
                over.insert(k.clone(), v.clone());
            }
            let (sp, spk, _) = t.pace.for_sentence(&video, &scene.id, &x.text);
            if let Some(v) = sp {
                over.insert("speedScale".into(), v.into());
            }
            if let Some(v) = spk {
                over.insert("speaker".into(), v.into());
            }
            if let Some(v) = t
                .pace
                .rules
                .iter()
                .filter(|r| r.video == video && (r.scenes.is_empty() || r.scenes.contains(&scene.id)) && r.contains.as_deref().is_none_or(|c| x.text.contains(c)))
                .filter_map(|r| r.pause_scale)
                .next_back()
            {
                over.insert("pauseLengthScale".into(), v.into());
            }
            // つっこみの声をぼそっと (抑揚と大きさ。2026-11-29、持ち主「日本式のツッコミテロップとか効果音とかやすっぽすぎる」)
            let hit = |f: fn(&crate::tokens::PaceRule) -> Option<f64>| {
                t.pace
                    .rules
                    .iter()
                    .filter(|r| r.video == video && (r.scenes.is_empty() || r.scenes.contains(&scene.id)) && r.contains.as_deref().is_none_or(|c| x.text.contains(c)))
                    .filter_map(f)
                    .next_back()
            };
            if let Some(v) = hit(|r| r.intonation_scale) {
                over.insert("intonationScale".into(), v.into());
            }
            if let Some(v) = hit(|r| r.volume_scale) {
                over.insert("volumeScale".into(), v.into());
            }
            let made_one = voicevox::synth_cached(&mut manifest, &raw, &name, &x.speak, &x.text, &accent, cut_of.get(&(si, j)).map(|s| s.as_str()), digest_need.contains(&name), &over)?;
            let made_one_moras = made_one.mora_ends.clone();
            if !made_one.tamed.is_empty() {
                tamed_all.push((name.clone(), made_one.tamed.join("・")));
            }
            if let Some(w) = made_one.standard_why {
                standard_kept.push((name.clone(), w));
            }
            if let Some(w) = made_one.kansai_note {
                kansai_differs.push((name.clone(), w));
            }
            let (kana, was_reused) = (made_one.kana, made_one.reused);
            if was_reused {
                reused += 1
            } else {
                made += 1
            }
            let info = voicevox::read_wav_file(&raw.join(&name))?;
            if info.rate != SAMPLE_RATE || info.channels != 1 {
                bail!("{name}: {}Hz {}ch (48000Hz 1ch のはず)", info.rate, info.channels);
            }
            list.push(clips.len());
            clips.push(Clip {
                file: out_dir.join("voice").join(&name),
                name,
                text: x.text.clone(),
                speak: x.speak.clone(),
                kana,
                samples: info.samples,
                sec: info.sec,
                sil: voicevox::silence(&info),
                mora_ends: made_one_moras,
                speaker: x.speaker.clone(),
            });
        }
        scene_clips.push(list);
    }
    // 台本から消えた文 (場面の名前が変わる前の古い文など) は manifest からも外す (2026-11-28)
    manifest.retain(|k, _| wanted.contains(k));
    fs::write(&manifest_path, js::json(&Value::Object(manifest), 1))?;
    for d in [raw.clone(), out_dir.join("voice")] {
        for n in list_dir(&d) {
            let p = d.join(&n);
            if !wanted.contains(&n) && !p.is_dir() {
                fs::remove_file(&p)?; // 台本から消えた文
            }
        }
    }
    println!("声: {made} 本作った・{reused} 本使い直した ({engine})");
    let accent_note = match (kansai_v, &tsv_path) {
        (Some(k), Some(p)) => format!(
            "関西 (京阪式・文末 {}・工夫 {})。型は `{video}/kansai.tsv`{}。標準語のままにした文 {} / {}・読みが TSV と違うが型を当てた文 {}・数の前の溜め {} 文",
            k.sentence_end,
            extras_label(&k.extras),
            if p.exists() { "" } else { " (**無いので全部標準語**)" },
            standard_kept.len(),
            clips.len(),
            kansai_differs.len(),
            tamed_all.len()
        ),
        _ => "標準語 (VOICEVOX の東京式のまま)".to_string(),
    };
    println!("アクセント: {accent_note}");

    // ---- 声の大きさ (全部の文をつないで loudnorm を 2 パス) ----------------------------------------
    let raws: Vec<PathBuf> = clips.iter().map(|c| raw.join(&c.name)).collect();
    let outs: Vec<PathBuf> = clips.iter().map(|c| c.file.clone()).collect();
    let loud = loudness::normalize(&raws, &outs, &raw)?;
    println!("声の大きさ: {} → {} LUFS・ピーク {} → {} dBTP ({})", num(loud.before.i), num(loud.after.i), num(loud.before.tp), num(loud.after.tp), loud.kind);

    // ---- 場面 0 のダイジェスト: 本編の声からひと言を切り抜く (新しい声は作らない) ------------------------------
    // ひと言の頭と終わりは、その文の拍の時刻 (合成に渡した AudioQuery) から決め、前後 30ms の一番静かな所で切る (8ms のフェード)。
    // カットの長さ: 声のあるカットは字幕が読み終わる長さ (下の len)、声の無いカットは台本の秒 (0.5〜1.0)。速い BGM (fast) ならその拍の格子に切り上げる
    struct DigestCut {
        len: f64,
        /// (WAV, サンプル数, ひと言の台本の書き方, 切り抜いた元の文の声の名前)
        voice: Option<(PathBuf, usize, String, String)>,
    }
    let mut digest_plan: HashMap<usize, Vec<DigestCut>> = HashMap::new();
    let mut digest_phrases: Vec<String> = Vec::new();
    let fast_bpm = t.audio.music.fast_bpm;
    for (k, scene) in sc.scenes.iter().enumerate() {
        let Some(dg) = &scene.digest else { continue };
        let mut plan = Vec::new();
        for (i, (_, sec)) in dg.cuts.iter().enumerate() {
            let mut voice = None;
            if let Some((sid, no, phrase)) = dg.clips.get(i).cloned().flatten() {
                let name = voice_name(&sid, no);
                match clips.iter().find(|c| c.name == name) {
                    None => digest_phrases.push(format!("{}: {name} が無い (切り抜かなかった)", i + 1)),
                    Some(c) => {
                        let strip = |s: &str| s.trim_end_matches('。').trim_end_matches('—').to_string();
                        let (text, ph) = (strip(&c.text), strip(&phrase));
                        let info = voicevox::read_wav_file(&c.file)?;
                        let (a, b) = if text == ph || c.mora_ends.is_empty() {
                            (c.sil.lead_sec.max(0.0), c.sec - c.sil.trail_sec)
                        } else if let Some(pos) = text.find(&ph) {
                            let pre = &text[..pos];
                            let pre_speak = script::apply_readings(pre, &all_readings, &mut used);
                            let has_word = pre_speak.chars().any(|ch| ch.is_alphanumeric());
                            let n_pre = if has_word { voicevox::count_moras(&pre_speak)? } else { 0 };
                            let n_ph = voicevox::count_moras(&script::apply_readings(&ph, &all_readings, &mut used))?;
                            let a = if n_pre == 0 { c.sil.lead_sec } else { c.mora_ends.get(n_pre - 1).copied().unwrap_or(0.0) };
                            let b = c.mora_ends.get((n_pre + n_ph).saturating_sub(1)).copied().unwrap_or(c.sec);
                            (a, b)
                        } else {
                            digest_phrases.push(format!("{}: 「{phrase}」が {name} の文「{}」に無い (文ぜんぶを使った)", i + 1, c.text));
                            (c.sil.lead_sec, c.sec - c.sil.trail_sec)
                        };
                        let pcm = voicevox::snip_wav(&info, a, b);
                        let f = out_dir.join(format!("voice/d00-{}.wav", pad(i + 1, 2, '0')));
                        fs::write(&f, voicevox::pcm_wav(&pcm, SAMPLE_RATE))?;
                        let ps = pcm.len() as f64 / SAMPLE_RATE as f64;
                        digest_phrases.push(format!("{}: 「{phrase}」← {} ({} 秒から {} 秒)", i + 1, name.replace(".wav", ""), fixed(a, 2), fixed(ps, 2)));
                        voice = Some((f, pcm.len(), phrase.clone(), name.clone()));
                    }
                }
            }
            // 声のあるカット (2026-11-28、持ち主「ダイジェストの文字が小さいし、わからん」): 字幕が読み終わる前に替えない。
            // ひと言 + 0.7 秒・字幕の字数 ÷ 1 秒 6 字 + 0.4 秒・最短 2 秒 (motion.anim.minVisibleSec) のいちばん長いもの
            let mut len = match &voice {
                Some((_, n, phrase, _)) => {
                    let chars = subs::display_text(&subs::written(phrase, &notation)).chars().filter(|c| !c.is_whitespace()).count() as f64;
                    (*n as f64 / SAMPLE_RATE as f64 + 0.7).max(chars / t.subtitle.chars_per_second + 0.4).max(t.motion.anim.min_visible_sec)
                }
                None => sec.clamp(0.5, 1.0),
            };
            if digest_mode == "fast" {
                len = music::snap_up(len, fast_bpm);
            }
            plan.push(DigestCut { len, voice });
        }
        digest_plan.insert(k, plan);
    }
    // 場面 0 の頭の見出し (「この動画で分かること」) の秒。速い BGM ならその拍の格子に切り上げる
    let digest_head: HashMap<usize, f64> = sc
        .scenes
        .iter()
        .enumerate()
        .filter_map(|(k, s)| s.digest.as_ref().and_then(|d| d.heading.as_ref()).map(|h| (k, if digest_mode == "fast" { music::snap_up(h.2, fast_bpm) } else { h.2 })))
        .collect();

    // ---- 間を文に当てる -------------------------------------------------------------
    let unit_re = regex::Regex::new(r"[0-9][0-9,.]*\s*(?:万|千)?[0-9]*\s*(?:円|キロ|メートル|ミリ|センチ|倍|リットル|トン|平方|kg|km)").unwrap();
    let mark_re = regex::Regex::new(r"^([0-9]+|[一二三四五])(段目|つ目)").unwrap();
    let mut notes: Vec<String> = Vec::new();
    let place_pauses = |scene: &Scene, n: usize, notes: &mut Vec<String>| -> Vec<f64> {
        let mut after = vec![0.0; n];
        if n == 0 {
            let lost: Vec<String> = scene.pauses.iter().filter(|p| p.kind != PauseKind::Chapter).map(|p| num(p.sec)).collect();
            if !lost.is_empty() {
                notes.push(format!("場面 {}: 読み上げが無いので、数・絵の間 {} 秒は場面の長さに含めた", scene.id, lost.join("+")));
            }
            return after;
        }
        let texts: Vec<&str> = scene.sentences.iter().map(|x| x.text.as_str()).collect();
        // 数字の後の間: 単位の付いた数字の文 → 無ければ数字の文。大きい間 (答え) は後ろの文に、小さい間は残りに散らす
        // 大事な数字のあとは pace.numberPause (tokens.json) より短くしない (2026-11-28、持ち主の決定。前は台本の 0.6)
        let nums: Vec<f64> = scene.pauses.iter().filter(|p| p.kind == PauseKind::Number).map(|p| p.sec.max(t.pace.number_pause)).collect();
        if !nums.is_empty() {
            let mut cand: Vec<usize> = (0..n).filter(|&i| unit_re.is_match(texts[i])).collect();
            if cand.len() < nums.len() {
                cand = (0..n).filter(|&i| texts[i].chars().any(|c| c.is_ascii_digit())).collect();
            }
            if cand.is_empty() {
                cand = vec![n - 1];
            }
            let max = nums.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let min = nums.iter().cloned().fold(f64::INFINITY, f64::min);
            let is_big = |x: f64| x == max && max != min;
            let big: Vec<f64> = nums.iter().cloned().filter(|&x| is_big(x)).collect();
            let small: Vec<f64> = nums.iter().cloned().filter(|&x| !is_big(x)).collect();
            let big_at: Vec<usize> = cand[cand.len().saturating_sub(big.len())..].to_vec();
            let rest: Vec<usize> = cand[..cand.len() - big_at.len()].to_vec();
            for (k, sec) in big.iter().enumerate() {
                let i = big_at.get(k).copied().unwrap_or(cand[cand.len() - 1]);
                after[i] += sec;
            }
            for (k, sec) in small.iter().enumerate() {
                let pool = if rest.is_empty() { &cand } else { &rest };
                let i = if pool.len() >= small.len() { pool[(((k as f64 + 0.5) * pool.len() as f64) / small.len() as f64).floor() as usize] } else { pool[k.min(pool.len() - 1)] };
                after[i] += sec;
            }
            if cand.len() < nums.len() {
                notes.push(format!("場面 {}: 数字の間 {} つに、数字の文が {} つしか無い (同じ文に重ねた)", scene.id, nums.len(), cand.len()));
            }
        }
        // 絵の間: 「N段目」「Nつ目」の区切りがその数だけあれば、各区切りの前の文の後ろと最後に。無ければ均等に
        let pics: Vec<f64> = scene.pauses.iter().filter(|p| p.kind == PauseKind::Picture).map(|p| p.sec).collect();
        if !pics.is_empty() {
            let marks: Vec<usize> = (0..n).filter(|&i| mark_re.is_match(texts[i])).collect();
            // 前と同じく、-1 になった間は捨てる (JavaScript の配列の -1 番に入って消えていた)
            let at: Vec<i64> = if pics.len() > 1 && marks.len() == pics.len() {
                marks[1..].iter().map(|&i| i as i64 - 1).chain([n as i64 - 1]).collect()
            } else {
                (0..pics.len()).map(|k| if pics.len() == 1 { n as i64 - 1 } else { (n as i64 - 1).min(round(((k + 1) * n) as f64 / pics.len() as f64) as i64 - 1) }).collect()
            };
            for (k, sec) in pics.iter().enumerate() {
                if at[k] >= 0 {
                    after[at[k] as usize] += sec;
                }
            }
        }
        after
    };

    // ---- 並べる -----------------------------------------------------------------
    let mut times: Vec<SceneTime> = Vec::new();
    // 文の間は「聞こえる無音」で取る: WAV の頭とお尻の無音 (VOICEVOX の pre/postPhonemeLength) を差し引く
    let mut tt: i64 = 0;
    let mut prev_trail = 0.0;
    // BGM の速さ (台本に「BPM 96」があれば台本、無ければ tokens)。場面 0 のカットはこの拍に合わせる
    let bpm = regex::Regex::new(r"BPM\s*[:：]?\s*([0-9]{2,3})").unwrap().captures(&md).and_then(|m| m[1].parse::<f64>().ok()).unwrap_or(t.audio.music.bpm);
    // 場面 0 のカットの長さ (上の digest_plan)
    let digest_cuts: HashMap<usize, Vec<f64>> = digest_plan.iter().map(|(k, p)| (*k, p.iter().map(|c| c.len).collect())).collect();
    // スマッシュカット: 文の後の無音 (前の声の聞こえる終わり → 次の声の聞こえる頭)。次の文が来たら使う
    let mut pending: Option<(usize, usize, f64)> = None; // (場面, smashes の番号, 無音の秒)
    let mut events: Vec<SmashEvent> = Vec::new();
    // 場面の最後の絵が出そろってから読める長さが足りない場面は、次の場面の前の間を足す (前の edit が hold-extra.json に書いた秒。2026-11-28)
    let hold_extra_path = out_dir.join("hold-extra.json");
    let hold_extra: HashMap<String, f64> = fs::read_to_string(&hold_extra_path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    // 足りない秒 (need) を、次の場面の前の無音と、前の場面の絵を次の声の頭まで残す L カットに分ける (間延びしないように。2026-11-28)。
    // 無音は 0.5 秒まで (章の前は 1.5 秒。前の場面がスマッシュカットの間で終わるなら 0 = 落ちの間を延ばさない)、
    // 残りは L カットで 2 秒まで (章の前と、スマッシュカットの間のあとは L カットしない)
    let split_hold = |k: usize, smash_end: bool| -> (f64, f64) {
        let need = if k == 0 { 0.0 } else { hold_extra.get(&sc.scenes[k - 1].id).copied().unwrap_or(0.0) };
        let chapter = sc.scenes[k].pauses.iter().any(|p| p.kind == PauseKind::Chapter);
        // 2026-11-28: 長さを 14:30 前後に収めるため、無音は 0.5 秒 (章の前は 1.5 秒) までにし、残りは L カット (2 秒まで) に回す
        let pause = need.min(if smash_end {
            0.0
        } else if chapter {
            1.5
        } else {
            0.5
        });
        // 型 3 の間で終わる場面は、落ちのあと次の場面と重ねない (L カットもしない。2026-11-28、持ち主の決定)
        (pause, if chapter || smash_end { 0.0 } else { (need - pause).min(2.0) })
    };
    let mut lcut_of: Vec<i64> = vec![0; sc.scenes.len()];
    // 前の場面がスマッシュカット・間で終わった場面 (J カットをせず、無音が明けてから絵を替える。2026-11-28)
    let mut after_smash: Vec<bool> = vec![false; sc.scenes.len()];
    for (k, scene) in sc.scenes.iter().enumerate() {
        after_smash[k] = pending.is_some();
        // 前の場面の絵を延ばす無音は、この場面の頭より前に置く (章のカードのある場面でも、前の絵が延びるように)
        if k > 0 && !scene_clips[k].is_empty() {
            let (hold_pause, hold_lcut) = split_hold(k, pending.is_some());
            tt += ff(hold_pause);
            lcut_of[k] = ff(hold_lcut);
        }
        let chapter_sec = scene.pauses.iter().filter(|p| p.kind == PauseKind::Chapter).fold(0.0, |a, p| a + p.sec);
        // 章の頭は pace.chapterPause (1.0 秒) より短くしない (2026-11-28)
        let chapter_sec = if chapter_sec > 0.0 { chapter_sec.max(t.pace.chapter_pause) } else { 0.0 };
        // 前の場面がスマッシュカット・注釈の間で終わり、この場面が章のカードで始まるときは、その無音を前の場面に入れる
        // (前は章のカードの側に入り、前の場面の落ちの画や注釈が無音の頭で章のカードに替わっていた。2026-11-28)
        if k > 0
            && chapter_sec > 0.0
            && let Some((pk, pi, sec)) = pending.take()
        {
            tt += ff(sec - prev_trail).max(0);
            if let Some(e) = events.iter_mut().rev().find(|e| e.scene == pk && e.index == pi) {
                e.resume = tt;
            }
            prev_trail = 0.0;
        }
        let start = tt;
        let list = &scene_clips[k];
        let after = place_pauses(scene, list.len(), &mut notes);
        // スマッシュカットを置く文: 「X」の後 → X で終わる文 (型 1 は「X——」の文)。無ければ場面の最後の文
        let clean = |s: &str| s.trim_end_matches('。').trim_end_matches('—').to_string();
        let smash_at: Vec<Option<usize>> = (0..list.len())
            .map(|j| {
                let text = clean(&scene.sentences[j].text);
                scene.smashes.iter().position(|sm| {
                    sm.after.as_deref().is_some_and(|a| {
                        let a = clean(a);
                        !a.is_empty() && (text.ends_with(&a) || text == a)
                    })
                })
            })
            .collect();
        for (i, sm) in scene.smashes.iter().enumerate() {
            if !smash_at.contains(&Some(i)) {
                notes.push(format!("場面 {}: スマッシュカットの「{}」の文が見つからない (置かなかった)", scene.id, sm.after.clone().unwrap_or_default()));
            }
        }
        let gap = |tt: i64, prev_trail: f64, lead: f64, scene_change: bool| {
            let target = if scene_change {
                t.pause.scene_change.default
            } else if tt < ff(30.0) {
                t.pause.hook_sentence.default
            } else {
                t.pause.between_sentences.default
            };
            ff(target - prev_trail - lead).max(0)
        };
        let mut placed = Vec::new();
        for (j, &ci) in list.iter().enumerate() {
            let c = &clips[ci];
            let first = j == 0;
            match pending.take() {
                // スマッシュカットの無音 (章の頭でも、切ったあとの無音を先にする)
                Some((pk, pi, sec)) => {
                    if first && chapter_sec > 0.0 {
                        tt += ff(chapter_sec);
                    }
                    tt += ff(sec - prev_trail - c.sil.lead_sec).max(0);
                    if let Some(e) = events.iter_mut().rev().find(|e| e.scene == pk && e.index == pi) {
                        e.resume = tt + ff(c.sil.lead_sec);
                    }
                }
                None if first => {
                    if k > 0 && chapter_sec == 0.0 {
                        tt += gap(tt, prev_trail, c.sil.lead_sec, true);
                    }
                    tt += ff(chapter_sec);
                }
                None => {
                    // 並べ立ての所は pace.rules の between (0.2 秒) に詰める。スマッシュカットの言いかけ (型 1) の前は pace.preSmash (0.8 秒) 空ける (2026-11-28)
                    let (_, _, between) = t.pace.for_sentence(&video, &scene.id, &scene.sentences[j].text);
                    let mut g = match between {
                        Some(b) => ff(b - prev_trail - c.sil.lead_sec).max(0),
                        None => gap(tt, prev_trail, c.sil.lead_sec, false),
                    };
                    if smash_at[j].is_some_and(|i| scene.smashes[i].cut && scene.smashes[i].voice_full.is_some()) {
                        g = g.max(ff(t.pace.pre_smash - prev_trail - c.sil.lead_sec));
                    }
                    tt += g;
                }
            }
            prev_trail = c.sil.trail_sec;
            let dur = ((c.samples as f64 / SAMPLE_RATE as f64) * fps).floor() as i64;
            placed.push(Placed { clip: ci, start: tt, dur, after: after[j] });
            if let Some(i) = smash_at[j] {
                let sm = &scene.smashes[i];
                let cut = tt + dur - ff(c.sil.trail_sec);
                events.push(SmashEvent { scene: k, index: i, cut_frame: cut, resume: cut + ff(sm.silence), clip: ci });
                pending = Some((k, i, sm.silence));
                // 数字の後の間はスマッシュの無音に含める
                tt += dur;
            } else {
                tt += dur + ff(after[j]);
            }
        }
        if list.is_empty() {
            match digest_cuts.get(&k) {
                Some(d) => tt = start + ff(digest_head.get(&k).copied().unwrap_or(0.0) + d.iter().sum::<f64>()),
                None => tt = tt.max(start + ff(scene.estimate)),
            }
        }
        times.push(SceneTime { scene: k, start, end: tt, placed, chapter: ff(chapter_sec) });
    }
    // 最後の文の後に間 ([間: …の後]) があれば、その無音のぶん終わりを延ばす (落ちの一枚を見せる。2026-11-29。前は 1 秒で切れていた)
    let tail = pending.map(|(_, _, sec)| (sec - prev_trail).max(1.0)).unwrap_or(1.0);
    let total = tt + ff(tail);
    times.last_mut().unwrap().end = total;

    // ---- 字幕 (読み上げの全文) ---------------------------------------------------------
    // 1 文 = 1 つの声。台本の書き方の文 (読みの置き換えの前) を 13 字 × 2 行の枚に分け、その文の声の
    // 聞こえる所 (頭とお尻の無音を除く) を字数の割合で割り振る。同じ文の枚は間を空けずに替え、
    // 文の最後の枚は次の声の少し前まで (長くても 1 秒) 残す。しゃべっている間は常に字幕が出る。
    // 台本の「字幕」の列 (要点) は字幕には使わない (script.json の points に残す)
    let mut subs_v: Vec<Sub> = Vec::new();
    let mut sub_issues: Vec<String> = Vec::new();
    let gap_f = ff(t.subtitle.gap_seconds).max(1);
    let linger = ff(1.0);
    let min_f = ff(t.subtitle.min_seconds);
    let all_placed: Vec<(usize, &Placed)> = times.iter().flat_map(|st| st.placed.iter().map(move |p| (st.scene, p))).collect();
    let mut mismatch: Vec<String> = Vec::new();
    // 枚と行の切れ目は、VOICEVOX の句 (文節) の切れ目に合わせる (持ち主「改行の位置がおかしい」、2026-11-23)。
    // 前の分け方 (読点・助詞の後) で語の途中で折れていた所と、今の分け方で残った所を数える。文ごとに 1 回だけ求める
    struct Cards {
        /// 今の分け方の枚
        new: Vec<String>,
        /// 前の分け方の枚 (句の切れ目が分からなければ new と同じ)
        old: Vec<String>,
        bad_new: Vec<String>,
        bad_old: Vec<String>,
        /// 字幕の字 (読みを書き方に戻し、表示の形にしたもの)
        disp: String,
        has_bounds: bool,
    }
    let cards_for = |c: &Clip| -> Cards {
        let w = subs::written(&c.text, &notation);
        let disp = subs::display_text(&w);
        let old = subs::sentence_cards(&w);
        match subs::phrase_bounds(&disp, &c.kana) {
            Some(bd) => {
                let new = subs::sentence_cards_b(&w, Some(&bd));
                Cards { bad_new: subs::bad_breaks(&disp, &bd, &new), bad_old: subs::bad_breaks(&disp, &bd, &old), new, old, disp, has_bounds: true }
            }
            None => Cards { new: old.clone(), old, bad_new: vec![], bad_old: vec![], disp, has_bounds: false },
        }
    };
    let card_sets: HashMap<usize, Cards> = all_placed.iter().map(|&(_, p)| (p.clip, cards_for(&clips[p.clip]))).collect();
    let mut breaks_before: Vec<String> = Vec::new();
    let mut breaks_after: Vec<String> = Vec::new();
    let mut breaks_examples: Vec<(String, String)> = Vec::new();
    let mut bounds_missing: Vec<String> = Vec::new();
    for (k, &(si, p)) in all_placed.iter().enumerate() {
        let scene = &sc.scenes[si];
        let c = &clips[p.clip];
        let cs = &card_sets[&p.clip];
        let cards = &cs.new;
        if !cs.has_bounds {
            bounds_missing.push(c.name.replace(".wav", ""));
        }
        if cs.old != *cards && breaks_examples.len() < 12 {
            breaks_examples.push((cs.old.join(" | ").replace('\n', " / "), cards.join(" | ").replace('\n', " / ")));
        }
        breaks_before.extend(cs.bad_old.iter().map(|b| format!("{}: {b}", c.name.replace(".wav", ""))));
        breaks_after.extend(cs.bad_new.iter().map(|b| format!("{}: {b}", c.name.replace(".wav", ""))));
        if cards.is_empty() {
            continue;
        }
        // 字幕の文と声の文が同じ台本の文か (字幕は台本の書き方、声は読みの置き換えのあと)
        if subs::norm(&cards.concat()) != subs::norm(&cs.disp) {
            mismatch.push(format!("{}: 「{}」と字幕「{}」", c.name, c.text, cards.join(" | ")));
        }
        let voice_end = p.start + p.dur;
        let a1 = (p.start + ff(c.sil.lead_sec)).min(voice_end - 1);
        let b1 = (voice_end - ff(c.sil.trail_sec)).max(a1 + 1);
        let next = all_placed.get(k + 1).map(|x| x.1.start).unwrap_or(total);
        let w: Vec<usize> = cards.iter().map(|x| subs::chars(x).max(1)).collect();
        let wsum: usize = w.iter().sum();
        let at = |acc: usize| a1 + round(((b1 - a1) as f64 * acc as f64) / wsum as f64) as i64;
        let mut acc = 0;
        let n = cards.len();
        for (i, card) in cards.iter().enumerate() {
            let start = if i == 0 { p.start } else { at(acc) };
            acc += w[i];
            // スマッシュカットで切った文 (型 1・型 2) の最後の枚は、切った瞬間に消す (残さない・フェードしない)
            let smashed = i + 1 == n && events.iter().any(|e| e.clip == p.clip && sc.scenes[e.scene].smashes[e.index].cut);
            let end = if i + 1 < n {
                at(acc)
            } else if smashed {
                b1.max(start + 1)
            } else {
                // 声の後ろに少し残す (短い文は 1 秒に近づける)。次の声の gap 前まで
                let want = (voice_end + linger).max(start + min_f);
                want.min(next - gap_f).max(voice_end.min(next - gap_f))
            };
            let wrapped = subs::wrap_card(card);
            if !wrapped.ok {
                sub_issues.push(format!("場面 {}: 13 字 × 2 行に折れない: {card}", scene.id));
            }
            // 型 1 (言いかけ「X——」) の最後の枚は、声に合わせて伸ばし、「——」は切ったコマで足して無音の間は残す (2026-11-28、持ち主の決定。
            // 前は声の頭から「…ふんさ——」まで全部出ていて、落ちが 1.6〜2.8 秒前から見えていた)
            if smashed && card.ends_with('—') {
                let base = card.trim_end_matches('—').to_string();
                let resume = events.iter().find(|e| e.clip == p.clip).map(|e| e.resume).unwrap_or(end + ff(1.0));
                let total_c = subs::chars(&base).max(1);
                let mut stages: Vec<(String, i64)> = Vec::new();
                if let Some(pos) = base.rfind('、').filter(|&q| q + '、'.len_utf8() < base.len()) {
                    stages.push((base[..pos + '、'.len_utf8()].to_string(), start));
                    let pre = subs::chars(&base[..pos + '、'.len_utf8()]);
                    stages.push((base.clone(), start + ((end - start) as f64 * pre as f64 / total_c as f64) as i64));
                } else {
                    stages.push((base.clone(), start));
                }
                stages.push((card.clone(), end));
                for (si2, (txt, s0)) in stages.iter().enumerate() {
                    let e0 = stages.get(si2 + 1).map(|x| x.1).unwrap_or((resume - gap_f).max(end + 1));
                    if e0 > *s0 {
                        subs_v.push(Sub { start: *s0, end: e0, lines: subs::wrap_card(txt).lines, scene: scene.id.clone(), cut_in: i > 0 || si2 > 0, cut_out: true, speaker: c.speaker.clone() });
                    }
                }
                continue;
            }
            subs_v.push(Sub { start, end, lines: wrapped.lines, scene: scene.id.clone(), cut_in: i > 0, cut_out: i + 1 < n || smashed, speaker: c.speaker.clone() });
        }
    }
    for su in &subs_v {
        for issue in subs::check_sub(su, fps) {
            sub_issues.push(format!("字幕 (場面 {}) 「{}」: {issue}", su.scene, su.lines.join("／")));
        }
    }
    // しゃべっている間 (声の聞こえる所) に字幕の無いフレームを数える
    let mut shown = vec![false; total as usize + 1];
    for su in &subs_v {
        for f in su.start.max(0)..su.end.min(total) {
            shown[f as usize] = true;
        }
    }
    let (mut gap_runs, mut gap_frames) = (0usize, 0i64);
    for &(_, p) in &all_placed {
        let c = &clips[p.clip];
        let (a1, b1) = (p.start + ff(c.sil.lead_sec), p.start + p.dur - ff(c.sil.trail_sec));
        let mut inside = false;
        for f in a1.max(0)..b1.min(total) {
            if !shown[f as usize] {
                gap_frames += 1;
                if !inside {
                    gap_runs += 1;
                }
                inside = true;
            } else {
                inside = false;
            }
        }
    }
    let cps: Vec<f64> = subs_v.iter().map(|s| subs::chars(&s.lines.join("")) as f64 / ((s.end - s.start) as f64 / fps)).collect();
    let cps_max = cps.iter().cloned().fold(0.0, f64::max);
    let cps_avg = if cps.is_empty() { 0.0 } else { cps.iter().sum::<f64>() / cps.len() as f64 };
    // 字幕に、読ませるための読み (対応表の読み) や数の後の単位のカタカナが残っていないか (表記に戻し忘れ)
    let left_words: Vec<String> = notation.iter().map(|(r, _)| regex::escape(&r.chars().filter(|c| !c.is_whitespace()).collect::<String>())).collect();
    let left_re = regex::Regex::new(&format!("{}[0-9](キロ|メートル|センチ|ミリ)", left_words.iter().map(|w| format!("{w}|")).collect::<String>())).unwrap();
    let mut kana_left: Vec<String> = subs_v.iter().map(|s| s.lines.join("")).filter(|l| left_re.is_match(l)).collect();
    kana_left.dedup();
    println!(
        "字幕: しゃべっている間に字幕の無い所 {gap_runs} か所・{} 秒・字幕と声の文の食い違い {}・カタカナの読みが残った字幕 {}・1 秒の字数 平均 {}・最大 {}",
        fixed(gap_frames as f64 / fps, 2),
        mismatch.len(),
        kana_left.len(),
        fixed(cps_avg, 1),
        fixed(cps_max, 1)
    );
    write(out_dir.join("subtitles.srt"), subs::srt(&subs_v, fps))?;

    // ---- 絵 ---------------------------------------------------------------------
    let mut stills: Vec<Still> = Vec::new();
    let mut audio: Vec<Audio> = Vec::new();
    let bg_file = out_dir.join("pictures/background.png");
    write(&bg_file, png(&pictures::background_svg()?)?)?;
    let mut pic_log: Vec<String> = Vec::new();
    let mut photo_cache: HashMap<PathBuf, PhotoInfo> = HashMap::new();
    let mut photo_order: Vec<PathBuf> = Vec::new();
    // V2 の絵の区間 (字幕の字の色を、下の絵で決めるため)。dim = 写真を暗くした
    let mut v2: Vec<(i64, i64, PathBuf, bool)> = Vec::new();
    let photo_dir = if photos_dir.exists() { Some(photos_dir.as_path()) } else { None };
    // 場面の絵の区間: 場面の切り替えは、次の声の聞こえる頭より jCut 秒先 (J カット)。章のカードのある場面は場面の頭から
    let vis: Vec<i64> = times
        .iter()
        .enumerate()
        .map(|(k, st)| {
            if k == 0 {
                return 0;
            }
            if st.chapter > 0 {
                return st.start;
            }
            // 前の場面の最後の絵が読み切れないときは、次の声の頭を過ぎても前の絵を残す (L カット。上の split_hold)
            match st.placed.first() {
                Some(p) => (p.start + ff(clips[p.clip].sil.lead_sec) - if after_smash[k] { 0 } else { ff(t.pause.j_cut) } + lcut_of[k]).clamp(times[k - 1].start + 1, st.end),
                None => st.start,
            }
        })
        .collect();
    let region = |k: usize| (vis[k], vis.get(k + 1).copied().unwrap_or(total));
    // Ken Burns の型 (順に使う): 寄る・引く・左へ・右へ。1 カットに 1 つ
    let kb_kinds = [
        timeline::KenBurns { s0: 1.0, s1: 1.04, dx0: 0.0, dx1: 0.0 },
        timeline::KenBurns { s0: 1.04, s1: 1.0, dx0: 0.0, dx1: 0.0 },
        timeline::KenBurns { s0: 1.03, s1: 1.03, dx0: 18.0, dx1: -18.0 },
        timeline::KenBurns { s0: 1.03, s1: 1.03, dx0: -18.0, dx1: 18.0 },
    ];
    let mut kb_n = 0usize;
    // 長い区間を分けたカットの寄り・引き: 全体 → 左寄り → 右寄り → 中央寄り (どれも 5 秒でわずかに動く)
    let framings = [
        timeline::KenBurns { s0: 1.0, s1: 1.03, dx0: 0.0, dx1: 0.0 },
        timeline::KenBurns { s0: 1.22, s1: 1.25, dx0: 200.0, dx1: 230.0 },
        timeline::KenBurns { s0: 1.22, s1: 1.25, dx0: -200.0, dx1: -230.0 },
        timeline::KenBurns { s0: 1.3, s1: 1.27, dx0: 0.0, dx1: 0.0 },
    ];
    let mut framed_log: Vec<String> = Vec::new();
    // 部品の描いた所の外接の箱 (寄りを安全域に合わせるため) と、合わせ直した数
    let mut content_boxes: HashMap<PathBuf, Option<(f64, f64, f64, f64)>> = HashMap::new();
    let mut kb_fitted = 0usize;
    // 動きを付けた部品 (場面・部品・動き)
    let mut anim_log: Vec<String> = Vec::new();
    // 図に要素を足していく対応 (NN/reveal.toml。無ければ下書きを書く)
    let reveal_path = resolve(&s(&crate::work::episode(&video).join("reveal.toml")));
    // NN/reveal/*.toml (手で書いた場面) に出てくる場面は、NN/reveal.toml (自動の下書き) の行を使わない
    let reveal_rules = {
        let main = reveal::parse_rules(&fs::read_to_string(&reveal_path).unwrap_or_default());
        let all = reveal::load(&reveal_path);
        let hand: Vec<reveal::Rule> = all[main.len()..].to_vec();
        let hand_scenes: std::collections::HashSet<String> = hand.iter().map(|r| r.scene.clone()).chain(reveal::load_cuts(&reveal_path).into_iter().map(|c| c.scene)).collect();
        main.into_iter().filter(|r| !hand_scenes.contains(&r.scene)).chain(hand).collect::<Vec<_>>()
    };
    let mut reveal_auto: Vec<reveal::Rule> = Vec::new();
    let mut reveal_log: Vec<String> = Vec::new();
    let mut hold_log: Vec<String> = Vec::new();
    // 短く出て消えるもの (書き出しの前の警告) と、後の文の行をそのカットでは動かさなかった所 (2026-11-28)
    let mut flash_log: Vec<String> = Vec::new();
    let mut later_log: Vec<String> = Vec::new();
    let mut hold_extra_new = hold_extra.clone();
    let anim_t_all = &t.motion.anim;
    let anim_t_hold = t.motion.anim.hold_sec;
    let mut sfx_events: Vec<(i64, String, String)> = Vec::new();
    let cut_rules = reveal::load_cuts(&reveal_path);
    let mut cut_trans: Vec<(i64, i64, Option<String>, Option<String>)> = Vec::new();
    let mut deferred: Vec<Still> = Vec::new();
    let mut checks: Vec<timeline::Check> = Vec::new();
    let mut digest_log: Vec<String> = Vec::new();
    let label_re = regex::Regex::new(r"札\s*「[^」]*」").unwrap();
    for st in &times {
        let scene = &sc.scenes[st.scene];
        let (ra, rb) = region(st.scene);
        // この場面に置く絵: (絵, 当たらなかった絵, 頭, 終わり, Ken Burns を付けるか, 仮の絵の名前の後ろ, フェードアウト, 上に重ねる)
        struct Seg {
            slot: Slot,
            unmatched: Vec<pictures::Unmatched>,
            a: i64,
            b: i64,
            kb: bool,
            tag: String,
            fade_out: i64,
            on_top: bool,
        }
        let mut segs: Vec<Seg> = Vec::new();
        let even = |order: &[Slot], unmatched: &[pictures::Unmatched], a: i64, b: i64, tag: &str| -> Vec<Seg> {
            let n = order.len().max(1) as i64;
            order
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let i = i as i64;
                    Seg {
                        slot: s.clone(),
                        unmatched: unmatched.to_vec(),
                        a: a + round(((b - a) * i) as f64 / n as f64) as i64,
                        b: a + round(((b - a) * (i + 1)) as f64 / n as f64) as i64,
                        kb: true,
                        tag: tag.to_string(),
                        fade_out: 0,
                        on_top: false,
                    }
                })
                .collect()
        };
        let sub_scene = |text: &str| {
            let mut s2 = scene.clone();
            s2.picture = text.to_string();
            pictures::pictures_for(&video, &s2, &sc, photo_dir, &parts_dir)
        };
        // 場面 0 のダイジェスト: カットを拍の格子に合わせて並べ、最後のカットは場面 1 に重ねながら薄くする
        if let (Some(dg), Some(lens)) = (&scene.digest, digest_cuts.get(&st.scene)) {
            let mut a = ra;
            // 頭の見出し (地の色の 1 枚。2026-11-28): 何の予告かを先に言う。そのあとカットに替わる (拍の所で切る)
            if let (Some((title, sub, _)), Some(hs)) = (&dg.heading, digest_head.get(&st.scene)) {
                let hf = out_dir.join("pictures/digest-heading.png");
                write(&hf, png(&pictures::digest_heading(title, sub.as_deref())?)?)?;
                let hl = ff(*hs);
                stills.push(Still {
                    file: hf, name: format!("ダイジェストの見出し {title}"), track: Track::Chapter, start: a, dur: hl, fade_in: 0, fade_out: 0, motion: None, kb: None, trans: None
                });
                digest_log.push(format!("0. 見出し「{title}」{} ({} 秒)", sub.as_deref().map(|s| format!("「{s}」")).unwrap_or_default(), fixed(*hs, 2)));
                a += hl;
            }
            let mut prev_group: Option<(Vec<Slot>, usize)> = None;
            for (i, ((text, _), len)) in dg.cuts.iter().zip(lens).enumerate() {
                // 札の字は絵を探す言葉に入れない
                let f = sub_scene(&label_re.replace_all(text, ""));
                let pics: Vec<Slot> = f.order.iter().filter(|s| matches!(s, Slot::Pic(_))).cloned().collect();
                let (slot, group) = if !pics.is_empty() {
                    let idx = if text.contains("最後") { pics.len() - 1 } else { 0 };
                    (pics[idx].clone(), Some((pics.clone(), idx)))
                } else if let Some((g, idx)) = prev_group.as_ref() {
                    // 前のカットの絵の次の段 (無ければ同じ絵のまま。例: 車検証の「乗用」→「貨物」に蛍光ペン)
                    let k = (*idx + 1).min(g.len() - 1);
                    (g[k].clone(), Some((g.clone(), k)))
                } else {
                    (Slot::Placeholder, None)
                };
                prev_group = group;
                let last = i + 1 == dg.cuts.len();
                let b = a + ff(*len);
                let xf = if last { ff(dg.xfade) } else { 0 };
                digest_log.push(format!("{}. {} ({} 秒 → {} 秒)", i + 1, js::slice16(text, 0, Some(40)), num(dg.cuts[i].1), fixed(*len, 2)));
                segs.push(Seg { slot, unmatched: f.unmatched.clone(), a, b: b + xf, kb: false, tag: format!("-d{}", i + 1), fade_out: xf, on_top: last });
                // 札 (何の話か。左上に「ダイジェスト」と 2 行で。2026-11-28)。最後のカットは場面 1 に重なる所で消す
                if let Some(Some(lb)) = dg.labels.get(i) {
                    let lf = out_dir.join(format!("pictures/digest-tag-{}.png", i + 1));
                    write(&lf, png(&pictures::digest_label(lb)?)?)?;
                    stills.push(Still {
                        file: lf,
                        name: format!("ダイジェストの札 {lb}"),
                        track: Track::Chapter,
                        start: a,
                        dur: b - a,
                        fade_in: 0,
                        fade_out: if last { ff(0.2) } else { 0 },
                        motion: None,
                        kb: None,
                        trans: None,
                    });
                }
                // 絵の字 (短い字。字幕の列の言葉をカットに順に割り振る)
                if !dg.words.is_empty() {
                    let w = &dg.words[i * dg.words.len() / dg.cuts.len()];
                    let wf = out_dir.join(format!("pictures/digest-word-{}.png", i + 1));
                    write(&wf, png(&pictures::digest_word(w)?)?)?;
                    stills.push(Still {
                        file: wf, name: format!("ダイジェストの字 {w}"), track: Track::Chapter, start: a, dur: b - a, fade_in: 0, fade_out: 0, motion: None, kb: None, trans: None
                    });
                }
                // 切り抜いたひと言の声と字幕 (本編と同じ板の字幕。カットの終わりで消す)
                if let Some((vf, samples, phrase, src)) = digest_plan.get(&st.scene).and_then(|p| p.get(i)).and_then(|c| c.voice.clone()) {
                    let vs = a + ff(0.05);
                    let vd = ((samples as f64 / SAMPLE_RATE as f64) * fps).floor() as i64;
                    audio.push(Audio {
                        file: vf, name: format!("ダイジェスト {} ({})", i + 1, src.replace(".wav", "")), track: AudioTrack::Voice, start: vs, dur: vd, samples, rate: SAMPLE_RATE
                    });
                    let card = subs::written(&phrase, &notation);
                    let wrapped = subs::wrap_card(&card);
                    subs_v.push(Sub {
                        start: vs,
                        end: (b - 1).max(vs + 1),
                        lines: wrapped.lines,
                        scene: scene.id.clone(),
                        cut_in: true,
                        cut_out: true,
                        speaker: clips.iter().find(|c| c.name == src).map(|c| c.speaker.clone()).unwrap_or_default(),
                    });
                }
                a = b;
            }
        }
        // 場面の文 (台本の書き方)・声の聞こえる所の頭と終わり (フレーム)
        let spoken: Vec<Spoken> = st
            .placed
            .iter()
            .map(|p| {
                let c = &clips[p.clip];
                Spoken { text: &c.text, a: p.start + ff(c.sil.lead_sec), b: p.start + p.dur - ff(c.sil.trail_sec) }
            })
            .collect();
        let mut names: Vec<String> = Vec::new();
        let mut unmatched_all: Vec<pictures::Unmatched> = Vec::new();
        if scene.digest.is_none() && cut_rules.iter().any(|c| c.scene == scene.id) {
            // reveal の [[cut]]: 文と語の所で絵を替える (<作品>/NN/motion.md のカット)。最初のカットは場面の頭から
            let mut cs: Vec<&reveal::CutRule> = cut_rules.iter().filter(|c| c.scene == scene.id).collect();
            let at_of = |c: &reveal::CutRule| -> i64 {
                // 「@smash1」: その場面の 1 つ目のスマッシュカット (切る) の、切った瞬間
                // 「@smash1+2.5」: 切った瞬間から 2.5 秒あと (2026-11-28。型 2 の落ちの画を見せてから戻る)
                let off = c.word.as_deref().and_then(word_offset).map(ff).unwrap_or(0);
                if let Some(n) = c.word.as_deref().and_then(|w| w.strip_prefix("@smash")).and_then(|n| n.split('+').next()).and_then(|n| n.parse::<usize>().ok())
                    && let Some(e) = events.iter().filter(|e| e.scene == st.scene && scene.smashes[e.index].cut).nth(n.saturating_sub(1))
                {
                    return (e.cut_frame + off).clamp(ra, rb);
                }
                let Some(sp) = c.sentence.checked_sub(1).and_then(|i| spoken.get(i)) else { return ra };
                let frac = match c.word.as_deref() {
                    Some(w) if w.starts_with("@end") => 1.0,
                    Some(w) => reveal::find_sentence(w, &[sp.text.to_string()]).map(|x| x.1).unwrap_or(0.0),
                    None => 0.0,
                };
                (sp.a + ((sp.b - sp.a) as f64 * frac) as i64 + off).clamp(ra, rb)
            };
            // カットは時刻の順に並べる (reveal ファイルの後ろに足したカットも、文の順に入る。2026-11-28)
            cs.sort_by_key(|c| (c.sentence > 0 || c.word.is_some(), at_of(c)));
            let mut starts: Vec<i64> = cs.iter().enumerate().map(|(i, c)| if i == 0 { ra } else { at_of(c) }).collect();
            for i in 1..starts.len() {
                starts[i] = starts[i].max(starts[i - 1]);
            }
            // 出そろってから読める長さ (2026-11-28、持ち主「これ一瞬しか見えへん」): カットの部品の要素が出そろってから、次のカットまで
            // tokens の motion.anim.holdSec (3 秒) を空ける。足りなければ次のカットを遅らせる (スマッシュカットの瞬間は動かさない・次のカットは 1.5 秒は残す)
            let hold = ff(anim_t_hold);
            let rule_t = |r: &reveal::Rule| -> Option<i64> {
                let sp = r.sentence.checked_sub(1).and_then(|i| spoken.get(i))?;
                let frac = match r.word.as_deref() {
                    Some(w) if w.starts_with("@end") => 1.0,
                    Some(w) => reveal::find_sentence(w, &[sp.text.to_string()]).map(|x| x.1).unwrap_or(0.0),
                    None => 0.0,
                };
                Some(sp.a + ((sp.b - sp.a) as f64 * frac) as i64 + r.word.as_deref().and_then(word_offset).map(ff).unwrap_or(0))
            };
            for i in 0..cs.len() {
                let end_i = if i + 1 < cs.len() { starts[i + 1] } else { rb };
                let last = reveal_rules
                    .iter()
                    .filter(|r| r.scene == scene.id && r.part == cs[i].pic)
                    .filter(|r| reveal::Enter::parse(&r.enter).enters())
                    .filter_map(|r| rule_t(r).map(|t| t + ff(reveal::Enter::parse(&r.enter).sec(anim_t_all))))
                    .filter(|&t| t >= starts[i] && t < end_i)
                    .max();
                let Some(last) = last else { continue };
                if i + 1 < cs.len() && end_i - last < hold && !cs[i + 1].word.as_deref().is_some_and(|w| w.starts_with("@smash")) {
                    let limit = (if i + 2 < cs.len() { starts[i + 2] } else { rb }) - ff(1.5);
                    let want = (last + hold).min(limit);
                    if want > starts[i + 1] {
                        hold_log.push(format!(
                            "| {} | {} | {} → {} 秒 (次のカットを {} 秒遅らせた) |",
                            scene.id,
                            cs[i].pic,
                            fixed((end_i - last) as f64 / fps, 1),
                            fixed((want - last) as f64 / fps, 1),
                            fixed((want - starts[i + 1]) as f64 / fps, 1)
                        ));
                        starts[i + 1] = want;
                    }
                }
                let after = (if i + 1 < cs.len() { starts[i + 1] } else { rb }) - last;
                if i + 1 == cs.len() {
                    // 場面の最後の絵: 足りない分を次の edit で場面の後の間に足す (下の cap まで: 2.5 秒・章の前は 1.5 秒)
                    let old = hold_extra.get(&scene.id).copied().unwrap_or(0.0);
                    // 次の場面の前に実際に足せる秒 (split_hold と同じ上限)。足せない所 (最後の場面・前がスマッシュカットの間で終わる・次に声が無い) は 0。
                    // 2026-11-29: 前は足せない分まで毎回 old に積み増していて、edit のたびに「もう一度 edit すると入る」が出続けた (02 の場面 10)
                    let kn = st.scene + 1;
                    let cap = if kn >= sc.scenes.len() || scene_clips[kn].is_empty() || after_smash[kn] {
                        0.0
                    } else if sc.scenes[kn].pauses.iter().any(|p| p.kind == PauseKind::Chapter) {
                        1.5
                    } else {
                        2.5
                    };
                    let need = (old + (hold - after) as f64 / fps).clamp(0.0, cap);
                    if (need - old).abs() > 0.05 {
                        hold_extra_new.insert(scene.id.clone(), (need * 100.0).round() / 100.0);
                    }
                }
                if after < ff(2.0) {
                    hold_log.push(format!(
                        "| {} | {} | まだ {} 秒 (直せなかった: {}) |",
                        scene.id,
                        cs[i].pic,
                        fixed(after as f64 / fps, 1),
                        if i + 1 == cs.len() { "場面の最後のカット" } else { "次のカットがスマッシュカットか、次のカットの時間が足りない" }
                    ));
                }
            }
            for (i, c) in cs.iter().enumerate() {
                let (a, b) = (starts[i], if i + 1 < cs.len() { starts[i + 1] } else { rb });
                let slot = pictures::slot_for(&c.pic, photo_dir, &parts_dir).unwrap_or_else(|| {
                    reveal_log.push(format!("| {} | {} | (カットの絵が無い) | — | — | reveal ファイル |", scene.id, c.pic));
                    Slot::Placeholder
                });
                // 型 2 (無言で画が否定) の写真は、上に重ねた線ごと 2.5 秒でゆっくり寄る (タグの z。2026-11-28、笑いどころの間の決まり)
                let zoom = c.word.as_deref().is_some_and(|w| w.starts_with("@smash")) && c.pic.starts_with("photo:");
                let z = if zoom { "z" } else { "" };
                segs.push(Seg { slot, unmatched: vec![], a, b, kb: c.over.is_none() || zoom, tag: format!("-c{}{z}", i + 1), fade_out: 0, on_top: false });
                // 書類・通達の枠が出るときは紙の音 (tokens の pace.paperPics。スマッシュカットの瞬間には付けない。2026-11-28)
                if t.pace.paper_pics.contains(&c.pic) && !c.word.as_deref().is_some_and(|w| w.starts_with("@smash")) {
                    sfx_events.push((a, "paper".to_string(), scene.id.clone()));
                }
                // over: この絵の上に重ねる部品 (写真の上の札など)。後ろに積むので、絵の上に描かれる
                if let Some(o) = &c.over {
                    match pictures::slot_for(o, photo_dir, &parts_dir) {
                        // kb: true で reveal の動きを付ける (前は false で、重ねる部品の要素が頭から全部出ていた。2026-11-28)。部品なので寄りは付かない
                        Some(slot) => segs.push(Seg { slot, unmatched: vec![], a, b, kb: true, tag: format!("-c{}o{z}", i + 1), fade_out: 0, on_top: false }),
                        None => reveal_log.push(format!("| {} | {o} | (重ねる部品が無い) | — | — | reveal ファイル |", scene.id)),
                    }
                }
                cut_trans.push((a, b, c.enter.clone(), c.exit.clone()));
            }
        } else if scene.digest.is_none() {
            // スマッシュカット (切る): 切った瞬間に、[切る: …] より後ろに書いた絵 (次: …) へ替える (J カットにしない)
            let cuts: Vec<(&SmashEvent, &script::Smash)> = events.iter().filter(|e| e.scene == st.scene).map(|e| (e, &scene.smashes[e.index])).filter(|(_, sm)| sm.cut).collect();
            let mut a = ra;
            let mut from = 0usize;
            for (e, sm) in &cuts {
                let at = e.cut_frame.clamp(a, rb);
                let f = sub_scene(&scene.picture[from..sm.at]);
                unmatched_all.extend(f.unmatched.clone());
                segs.extend(even(&f.order, &f.unmatched, a, at, ""));
                a = at;
                from = sm.at;
                checks.push(timeline::Check { name: format!("smash-{}-{}", scene.id, e.index + 1), frame: e.cut_frame });
            }
            let f = if from == 0 { pictures::pictures_for(&video, scene, &sc, photo_dir, &parts_dir) } else { sub_scene(&scene.picture[from..]) };
            unmatched_all.extend(f.unmatched.clone());
            segs.extend(even(&f.order, &f.unmatched, a, rb, if from == 0 { "" } else { "-after" }));
        }
        // 写真だけ: 6 秒を超える区間は 5 秒前後のカットに分け、寄り・引き (全体・左寄り・右寄り・中央寄り) を替える。
        // 図・表・字のある絵 (ベクターの部品) は分けず、止めたまま見せる (持ち主「説明中の内容をズームしたりして切り替えるのはなんで？」、2026-11-23)
        let mut split_segs: Vec<(Seg, Option<usize>)> = Vec::new();
        for sg in segs {
            let len = sg.b - sg.a;
            let photo = matches!(&sg.slot, Slot::Pic(p) if p.kind == Kind::Photo);
            if sg.kb && photo && len > ff(6.0) {
                let k = ((len as f64) / ff(5.0) as f64).ceil() as i64;
                framed_log.push(format!(
                    "| {} | {} | {} 秒 → {} カット |",
                    scene.id,
                    js::slice16(
                        &match &sg.slot {
                            Slot::Pic(p) => p.label.clone(),
                            Slot::Placeholder => "仮の絵".into(),
                        },
                        0,
                        Some(40)
                    ),
                    fixed(len as f64 / fps, 1),
                    k
                ));
                for i in 0..k {
                    let (a, b) = (sg.a + len * i / k, sg.a + len * (i + 1) / k);
                    split_segs.push((
                        Seg { slot: sg.slot.clone(), unmatched: sg.unmatched.clone(), a, b, kb: true, tag: sg.tag.clone(), fade_out: if i + 1 == k { sg.fade_out } else { 0 }, on_top: sg.on_top },
                        Some(i as usize),
                    ));
                }
            } else {
                split_segs.push((sg, None));
            }
        }
        for (sg, framing) in split_segs {
            let (a0, a1) = (sg.a, sg.b);
            if a1 <= a0 {
                continue;
            }
            let slot = &sg.slot;
            let (file, name, dim) = match slot {
                Slot::Placeholder => {
                    let f = out_dir.join(format!("pictures/scene-{}{}-placeholder.png", scene.id, sg.tag));
                    write(&f, png(&pictures::placeholder(scene, &sg.unmatched)?)?)?;
                    (f, format!("仮 場面{}{}", scene.id, sg.tag), false)
                }
                Slot::Pic(p) if p.kind == Kind::Photo => {
                    if !photo_cache.contains_key(&p.file) {
                        let jpeg = fs::read(&p.file).ctx(|| format!("{} を読めない", p.file.display()))?;
                        let stem = base_name(&p.file);
                        let stem = strip_jpeg_ext(&stem);
                        let plain = out_dir.join(format!("pictures/photo-{stem}.png"));
                        let pm = render(&pictures::photo_svg(&jpeg, false)?, None)?;
                        write(&plain, pm.encode_png().ctx(|| "PNG に書けない".into())?)?;
                        let paper = pictures::paper_ratio(&pm);
                        let dim = if paper >= pictures::PAPER_LIMIT {
                            None
                        } else {
                            let f = out_dir.join(format!("pictures/photo-{stem}-dim.png"));
                            write(&f, png(&pictures::photo_svg(&jpeg, true)?)?)?;
                            Some(f)
                        };
                        photo_cache.insert(p.file.clone(), PhotoInfo { plain, dim, paper });
                        photo_order.push(p.file.clone());
                    }
                    let info = &photo_cache[&p.file];
                    // 字幕が載る区間だけ、暗くした写真を使う (書類は暗くしない)
                    let has_sub = subs_v.iter().any(|su| su.start < a1 && su.end > a0);
                    match (&info.dim, has_sub) {
                        (Some(d), true) => (d.clone(), base_name(&p.file), true),
                        _ => (info.plain.clone(), base_name(&p.file), false),
                    }
                }
                Slot::Pic(p) => {
                    // 部品は build にも写す (design/out は作り直すと消えるため)
                    let f = out_dir.join(format!("pictures/part-{}", base_name(&p.file)));
                    if !f.exists() {
                        fs::copy(&p.file, &f)?;
                    }
                    (f, p.label.clone(), false)
                }
            };
            names.push(base_name(&file));
            // 写真だけ: 止まった写真が 2.5 秒以上なら Ken Burns を 1 つ (寄る・引く・横へ を順に)。
            // 図・表・字のある絵には付けない (持ち主、2026-11-23。tokens の motion.kenBurns)
            let photo_slot = matches!(slot, Slot::Pic(p) if p.kind == Kind::Photo);
            let kb = if let Some(fi) = framing {
                // 寄り・引きのカット (それぞれゆっくり動く)
                Some(framings[fi % framings.len()])
            } else if sg.kb && sg.tag.ends_with('z') && a1 - a0 >= ff(1.0) {
                // 型 2 の写真と上の線: どちらも同じ寄り (1.00 → 1.04) にして、線が写真からずれないように
                Some(timeline::KenBurns { s0: 1.0, s1: 1.0 + 0.04 * ((a1 - a0) as f64 / ff(2.5) as f64).max(1.0), dx0: 0.0, dx1: 0.0 })
            } else if sg.kb && photo_slot && a1 - a0 >= ff(2.5) {
                kb_n += 1;
                Some(kb_kinds[(kb_n - 1) % kb_kinds.len()])
            } else {
                None
            };
            // 部品 (写真でない絵) は、寄っても描いた所が画面の安全域 (文字の安全域) の外に出ないように、寄りと横の位置を合わせる
            // (持ち主「棒グラフの数字が右で切れている」、2026-11-23)
            let is_photo = matches!(slot, Slot::Pic(p) if p.kind == Kind::Photo);
            let kb = match (kb, is_photo) {
                (Some(k), false) if !sg.tag.ends_with('z') => {
                    let bx = match content_boxes.get(&file) {
                        Some(b) => *b,
                        None => {
                            let b = pictures::content_box(&file);
                            content_boxes.insert(file.clone(), b);
                            b
                        }
                    };
                    let fitted = pictures::fit_kb(k, bx, vw, vh, t.safe_area.title.x, t.safe_area.title.y);
                    if fitted != k {
                        kb_fitted += 1;
                    }
                    Some(fitted)
                }
                (k, _) => k,
            };
            if !is_photo && !sg.on_top && scene.digest.is_none() && a1 - a0 < ff(t.motion.anim.min_visible_sec) {
                flash_log.push(format!("| {} | {} | (絵ぜんぶ) | {} | {} | カット (絵) そのものが短い |", scene.id, base_name(&file), fixed(a0 as f64 / fps, 2), fixed((a1 - a0) as f64 / fps, 2)));
            }
            let still = Still { file: file.clone(), name, track: Track::Picture, start: a0, dur: a1 - a0, fade_in: 0, fade_out: sg.fade_out, motion: None, kb, trans: None };
            // 図の中身の動き (持ち主「数字とか図とかを出すのを、アニメーションにでけへんの？」、2026-11-23):
            // 表は行を読み上げの文に合わせて 1 つずつ出し、答えの行の数を数え上げる。棒は 0 から伸びる。場面 0 (ダイジェスト) には付けない
            let part_id = base_name(&file).trim_start_matches("part-").trim_end_matches(".png").to_string();
            let anim_t = &t.motion.anim;
            let voice_starts: Vec<i64> = st.placed.iter().map(|q| q.start + ff(clips[q.clip].sil.lead_sec)).filter(|&s| s >= a0 && s < a1).collect();
            let animated: Option<(anim::Gen, Vec<(i64, f64)>)> = if !sg.kb || is_photo {
                None
            } else if let Some(tb) = crate::parts::table_of(&part_id) {
                let n = crate::svg::table_rows(&tb);
                // 行 k は、区間の中の文を行の数で割った所の文の頭 (文が無ければ区間を等分)
                let starts: Vec<(i64, f64)> = (0..n)
                    .map(|k| {
                        let at = if voice_starts.is_empty() { (a1 - a0) * k as i64 / n as i64 } else { voice_starts[(k * voice_starts.len() / n).min(voice_starts.len() - 1)] - a0 };
                        (at.max(0), if k + 1 == n && tb.answer.is_some() { anim_t.count_up_sec } else { anim_t.row_sec })
                    })
                    .collect();
                let tb2 = std::sync::Arc::new(tb);
                Some((std::sync::Arc::new(move |c: &crate::svg::Ctx, pr: &[f64]| crate::svg::table_anim(c, &tb2, pr)) as anim::Gen, starts))
            } else if let Some((bars, note)) = crate::parts::bars_of(&part_id) {
                Some((
                    std::sync::Arc::new(move |c: &crate::svg::Ctx, pr: &[f64]| crate::svg::bar_compare_anim(c, &bars, note, pr.first().copied().unwrap_or(1.0))) as anim::Gen,
                    vec![(ff(0.2), anim_t.bar_grow_sec)],
                ))
            } else if let Ok(src) = fs::read_to_string(crate::work::out().join(format!("svg/{part_id}.svg"))) {
                // ほかの図: 土台を先に出し、要素 (字) を、読み上げでその字に触れた文の時刻に足す (reveal.rs・NN/reveal.toml)
                let (base, els) = reveal::split(&src);
                if els.is_empty() {
                    None
                } else {
                    // この区間の文 (場面の中の番号・字・聞こえる所の頭と終わり)
                    let sents: Vec<(usize, String, i64, i64)> = st
                        .placed
                        .iter()
                        .enumerate()
                        .map(|(j, q)| {
                            let c = &clips[q.clip];
                            (j + 1, c.text.clone(), q.start + ff(c.sil.lead_sec), q.start + q.dur - ff(c.sil.trail_sec))
                        })
                        .filter(|s| s.2 < a1 && s.3 > a0)
                        .collect();
                    let texts: Vec<String> = sents.iter().map(|s| s.1.clone()).collect();
                    // 要素ごとの動き (reveal ファイルに同じ要素の行が何行あってもよい: 出す → 動く → 消える など)。acts[要素] = [(動きの番号, 形)]
                    let mut acts: Vec<Vec<(usize, reveal::Enter)>> = Vec::new();
                    let mut sfx_pending: Vec<(usize, String)> = Vec::new();
                    let mut anims: Vec<(i64, f64)> = Vec::new();
                    // 文の中の時刻 (word が「@end」なら文の終わり、語なら語の所、無ければ文の頭)
                    let at_of = |i: usize, word: &Option<String>| -> i64 {
                        let frac = match word.as_deref() {
                            Some(w) if w.starts_with("@end") => 1.0,
                            Some(w) => reveal::find_sentence(w, &texts[i..=i]).map(|x| x.1).unwrap_or(0.0),
                            None => 0.0,
                        };
                        // 「@end+0.2」: 文の終わりから 0.2 秒あと (2026-11-28。注釈は前振りの文が終わってから出す)
                        (sents[i].2 + ((sents[i].3 - sents[i].2) as f64 * frac) as i64 + word.as_deref().and_then(word_offset).map(ff).unwrap_or(0) - a0).max(0)
                    };
                    for e in &els {
                        let rules: Vec<&reveal::Rule> = reveal_rules.iter().filter(|r| r.scene == scene.id && r.part == part_id && r.element == e.name).collect();
                        // (文, 語, 形, 効果音)
                        // 最後の bool: この区間より後で言う文の行 (この区間では動かさない)
                        type Act = (Option<usize>, Option<String>, reveal::Enter, Option<String>, bool, Option<i64>);
                        let mut list: Vec<Act> = Vec::new();
                        if rules.is_empty() {
                            match reveal::find_sentence(&e.name, &texts) {
                                Some((i, _)) => {
                                    // 要素の数 (2 桁以上) が文の中で言われるなら数え上げ、ほかはフェード
                                    let digits: String = e.name.split('#').next().unwrap_or("").chars().filter(|c| c.is_ascii_digit()).collect();
                                    let said: String = texts[i].chars().filter(|c| c.is_ascii_digit()).collect();
                                    let enter = if digits.len() >= 2 && said.contains(&digits) { reveal::Enter::Count } else { reveal::Enter::Fade };
                                    // 語の所: 要素の名前そのもの
                                    list.push((Some(i), Some(e.name.split('#').next().unwrap_or("").to_string()), enter, None, false, None));
                                }
                                None => list.push((None, None, reveal::Enter::Fade, None, false, None)),
                            }
                        } else {
                            for r in &rules {
                                let pos = sents.iter().position(|s| s.0 == r.sentence);
                                // 区間の後で言う文の行は、この区間ではまだ動かさない (2026-11-28、持ち主「アニメーションが一瞬表示された後に消えるカットが何回かある」)。
                                // 前は区間の中に文が無い行を全部「図と一緒に出す」にしていたので、後のカットで出すはずの要素が前のカットで一瞬出て、カットが替わると消えていた
                                let later = pos.is_none() && r.sentence > 0 && st.placed.get(r.sentence - 1).is_some_and(|q| q.start + ff(clips[q.clip].sil.lead_sec) >= a1);
                                // 区間の外の文の「@end+秒」(切ったあとの写真の上の線など): 文の終わり + 秒が区間の中に入るなら、その時刻に出す (2026-11-28)
                                let raw = if pos.is_none() {
                                    r.word
                                        .as_deref()
                                        .filter(|w| w.starts_with("@end"))
                                        .and_then(word_offset)
                                        .and_then(|off| st.placed.get(r.sentence.checked_sub(1)?).map(|q| q.start + q.dur - ff(clips[q.clip].sil.trail_sec) + ff(off) - a0))
                                } else {
                                    None
                                };
                                let abs = raw.filter(|&x| x > 0 && x < a1 - a0);
                                let later = (later && abs.is_none()) || raw.is_some_and(|x| x >= a1 - a0);
                                list.push((pos, r.word.clone(), reveal::Enter::parse(&r.enter), r.sound.clone(), later, abs));
                            }
                        }
                        let mut mine = Vec::new();
                        for (no, word, enter, sound, later, abs) in list {
                            // 文が無い「出す形」は、図と一緒に出す (始まりを 1 コマ前にして、最初から出し切った形)。
                            // 後の文の行は、区間の終わりより後に置く (出す形なら出さないまま、消す・動かす形ならそのまま)
                            let (at, len) = match no {
                                Some(i) => (at_of(i, &word), enter.sec(anim_t)),
                                None if abs.is_some() => (abs.unwrap_or(0), enter.sec(anim_t)),
                                None if later => (a1 - a0 + ff(60.0), enter.sec(anim_t)),
                                None => (-1, 0.0),
                            };
                            if later {
                                later_log.push(format!("| {} | {part_id} | {} | {} | {} |", scene.id, js::slice16(&e.name, 0, Some(24)), enter.name(), fixed(a0 as f64 / fps, 2)));
                            }
                            reveal_auto.push(reveal::Rule {
                                scene: scene.id.clone(),
                                part: part_id.clone(),
                                element: e.name.clone(),
                                sentence: no.map(|i| sents[i].0).unwrap_or(0),
                                word: word.clone(),
                                enter: enter.name(),
                                sound: sound.clone(),
                            });
                            reveal_log.push(format!(
                                "| {} | {part_id} | {} | {} | {} | {} |",
                                scene.id,
                                js::slice16(&e.name, 0, Some(24)),
                                match no {
                                    Some(i) => format!(
                                        "{} 文目「{}」{}",
                                        sents[i].0,
                                        js::slice16(&sents[i].1, 0, Some(20)),
                                        word.as_deref().filter(|_| !rules.is_empty()).map(|w| format!(" の「{w}」")).unwrap_or_default()
                                    ),
                                    None => "図が出た時".into(),
                                },
                                enter.name(),
                                if rules.is_empty() { "自動" } else { "reveal ファイル" }
                            ));
                            mine.push((anims.len(), enter));
                            if let Some(s) = &sound {
                                sfx_pending.push((anims.len(), s.clone()));
                            }
                            anims.push((at, len));
                        }
                        acts.push(mine);
                    }
                    // 同時に動くのは 2 つまで: 近い時刻の動きは、前の動きから tokens の stagger だけずらす
                    let gap = ff(anim_t.stagger_sec).max(1);
                    let mut order: Vec<usize> = (0..anims.len()).filter(|&k| anims[k].0 >= 0).collect();
                    order.sort_by_key(|&k| anims[k].0);
                    let mut prev: Option<i64> = None;
                    for k in order {
                        if let Some(pv) = prev
                            && anims[k].0 < pv + gap
                        {
                            anims[k].0 = pv + gap;
                        }
                        prev = Some(anims[k].0);
                    }
                    // 短く出て消えるもの (2026-11-28、書き出しの前の警告): 要素が出てから、消える動き (vanish・out) か区間 (カット) の終わりまでが
                    // motion.anim.minVisibleSec より短いもの。区間の終わりで同じ部品が次のカットに続くときも出るので、一覧を見て分ける
                    let min_v = ff(anim_t.min_visible_sec);
                    for (k, e) in els.iter().enumerate() {
                        let enter_at = match acts[k].first() {
                            Some((i, en)) if en.enters() => anims[*i].0.max(0),
                            // 頭から出ている要素 (前のカットから続く土台・持ち越しの要素) は数えない
                            _ => continue,
                        };
                        if enter_at >= a1 - a0 {
                            continue;
                        }
                        let exit_at =
                            acts[k].iter().filter(|(_, en)| matches!(en, reveal::Enter::Vanish | reveal::Enter::Out(..))).map(|(i, _)| anims[*i].0 + ff(anims[*i].1)).filter(|&x| x > enter_at).min();
                        let end = exit_at.unwrap_or(a1 - a0).min(a1 - a0);
                        if end - enter_at < min_v {
                            flash_log.push(format!(
                                "| {} | {part_id} | {} | {} | {} | {} |",
                                scene.id,
                                js::slice16(&e.name, 0, Some(24)),
                                fixed((a0 + enter_at) as f64 / fps, 2),
                                fixed((end - enter_at) as f64 / fps, 2),
                                if exit_at.is_some_and(|x| x < a1 - a0) { "消える動き (vanish・out) まで" } else { "カットの終わりまで" }
                            ));
                        }
                    }
                    // 効果音は動きが止まる所 (動きの終わり) で鳴らす
                    for (k, s) in &sfx_pending {
                        sfx_events.push((a0 + anims[*k].0 + ff(anims[*k].1), s.clone(), scene.id.clone()));
                    }
                    let rise = anim_t.row_rise;
                    let (els2, acts2) = (std::sync::Arc::new(els), std::sync::Arc::new(acts));
                    let draw: anim::Gen = std::sync::Arc::new(move |_c: &crate::svg::Ctx, pr: &[f64]| {
                        let mut body = base.clone();
                        for (k, e) in els2.iter().enumerate() {
                            let a: Vec<(reveal::Enter, f64)> = acts2[k].iter().map(|(i, en)| (en.clone(), pr.get(*i).copied().unwrap_or(1.0))).collect();
                            body.push('\n');
                            body.push_str(&reveal::compose(e, &a, rise));
                        }
                        crate::svg::Part { body, ..Default::default() }
                    });
                    Some((draw, anims))
                }
            } else {
                None
            };
            match animated {
                Some((draw, anims)) if !sg.on_top => {
                    let pal = palette(None)?;
                    anim::push_anim(&mut stills, &out_dir, &pal, &format!("anim-{part_id}-{}{}", scene.id, sg.tag), draw, a0, a1, &anims, 0, fps)?;
                    anim_log.push(format!(
                        "| {} | {part_id} | {} |",
                        scene.id,
                        if crate::parts::bars_of(&part_id).is_some() {
                            "棒が伸びる".to_string()
                        } else if crate::parts::table_of(&part_id).is_some() {
                            format!("行を {} 回に分けて出し、答えを数え上げる", anims.len())
                        } else {
                            format!("要素 {} 個を、読み上げに合わせて足す", anims.len())
                        }
                    ));
                }
                _ => {
                    if sg.on_top {
                        deferred.push(still)
                    } else {
                        stills.push(still)
                    }
                }
            }
            v2.push((a0, a1, file, dim));
        }
        let mut seen = std::collections::HashSet::new();
        unmatched_all.retain(|u| seen.insert(u.no.clone()));
        let um: Vec<String> = unmatched_all.iter().map(|u| format!("絵 {}", u.no)).collect();
        pic_log.push(format!("| {} | {} | {} |", scene.id, names.join("・"), if um.is_empty() { "—".into() } else { um.join("・") }));
        if let Some(ch) = &scene.chapter {
            let f = out_dir.join(format!("pictures/chapter-{}.png", ch.no));
            let note = t.pace.chapter_notes.get(&video).and_then(|m| m.get(&ch.no)).map(|s| s.as_str());
            write(&f, png(&pictures::chapter_card(&ch.no, &ch.title, note)?)?)?;
            let dur = (st.end - st.start).min(st.chapter + ff(2.0));
            let xf = ff(0.3);
            stills.push(Still { file: f, name: format!("章 {} {}", ch.no, ch.title), track: Track::Chapter, start: st.start, dur, fade_in: 0, fade_out: xf, motion: None, kb: None, trans: None });
            // 章のカードのあとは、その章のあいだずっと、左上に小さく薄めの章の名前を出す (持ち主「左上のタイトル、しばらくしたら消えるのなんで？」、2026-11-23)。
            // 終わりは次の章の頭 (終わりの画面の前で止める。下の「章の名前の終わり」で直す)
            let next = times.iter().filter(|x| x.start > st.start && sc.scenes[x.scene].chapter.is_some()).map(|x| x.start).next().unwrap_or(total);
            let lf = out_dir.join(format!("pictures/chapter-label-{}.png", ch.no));
            write(&lf, png(&pictures::chapter_label(&ch.no, &ch.title)?)?)?;
            let a = st.start + dur - xf;
            if next > a + xf {
                stills.push(Still {
                    file: lf,
                    name: format!("章の名前 {} {}", ch.no, ch.title),
                    track: Track::Chapter,
                    start: a,
                    dur: next - a,
                    fade_in: xf,
                    fade_out: xf,
                    motion: None,
                    kb: None,
                    trans: None,
                });
            }
            // 章のカードへのつなぎ (wipe): 地の色の板が左から右へ横切る。章の頭で板がちょうど画面を覆い、その後ろでカードに替わる (<作品>/01/motion.md §1.1)
            let wn = ff(t.motion.anim.wipe_sec).max(2);
            let ws = (st.start - wn / 2).max(0);
            let wf = out_dir.join("pictures/wipe.png");
            let bg = palette(None)?.bg;
            // 止まった絵 (板は画面の外) はどの章でも同じなので 1 回だけ書く (pictures/ は edit の頭で消してある)
            if !wf.exists() {
                write(&wf, png(&format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1920\" height=\"1080\"><rect x=\"1920\" y=\"0\" width=\"1920\" height=\"1080\" fill=\"{bg}\"/></svg>"))?)?;
            }
            let (w_sec, pm) = (wn as f64 / fps, ((st.start - ws) as f64 / wn as f64).clamp(0.05, 0.95));
            let motion: timeline::Motion = std::sync::Arc::new(move |t: f64| {
                // 板の左の端: 頭までは -1920 → 0 (画面を覆う)、そのあと 0 → 1920 (移動の ease-in-out)
                let s = |q: f64| {
                    let q = q.clamp(0.0, 1.0);
                    q * q * (3.0 - 2.0 * q)
                };
                let p = (t / w_sec).clamp(0.0, 1.0);
                let x = if p < pm { -1920.0 * (1.0 - s(p / pm)) } else { 1920.0 * s((p - pm) / (1.0 - pm)) };
                format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1920\" height=\"1080\"><rect x=\"{x:.1}\" y=\"0\" width=\"1920\" height=\"1080\" fill=\"{bg}\"/></svg>")
            });
            stills.push(Still { file: wf, name: format!("つなぎ wipe {}", ch.no), track: Track::Chapter, start: ws, dur: wn, fade_in: 0, fade_out: 0, motion: Some(motion), kb: None, trans: None });
        }
        // 02 は右下を画面の注釈だけの場所にする (<作品>/02/motion.md §1.7・§6 の 8・9): 場面 10 の注は表の注と同じなので出さず、ほかは右上へ
        // 01 も 2026-11-30 から右上 (掛け合いの字幕は 2 行で横に長く、右下のクレジットに字幕の板が重なった)
        let corner_top = true;
        if let Some(c) = scene.corner.as_ref().filter(|_| !crate::work::episode_config(&video).no_corner.contains(&scene.id)) {
            let f = out_dir.join(format!("pictures/corner-{}.png", scene.id));
            write(&f, png(&pictures::corner_note(c, corner_top)?)?)?;
            stills.push(Still { file: f, name: c.clone(), track: Track::Corner, start: st.start, dur: st.end - st.start, fade_in: 0, fade_out: 0, motion: None, kb: None, trans: None });
        }
        for p in &st.placed {
            let c = &clips[p.clip];
            audio.push(Audio { file: c.file.clone(), name: c.name.trim_end_matches(".wav").into(), track: AudioTrack::Voice, start: p.start, dur: p.dur, samples: c.samples, rate: SAMPLE_RATE });
        }
    }

    // ダイジェストの最後のカット (場面 1 に重ねながら薄くする) は、場面 1 の絵の上に描く
    stills.extend(deferred);
    // 検査場・ガレージの場面に、ごく薄い環境音 (tokens の pace.ambient。声より約 30 dB 下。2026-11-28)
    for st in times.iter().filter(|st| t.pace.ambient.get(&video).is_some_and(|v| v.contains(&sc.scenes[st.scene].id))) {
        let (ra, rb) = region(st.scene);
        let (f, samples) = sfx::write_room(&out_dir.join("sfx"), &sc.scenes[st.scene].id, (rb - ra) as f64 / fps)?;
        audio.push(Audio { file: f, name: format!("環境音 (場面 {})", sc.scenes[st.scene].id), track: AudioTrack::Effect, start: ra, dur: rb - ra, samples, rate: SAMPLE_RATE });
        anim_log.push(format!("| {} | 環境音 | 部屋の空気 ({}〜{} 秒) |", sc.scenes[st.scene].id, fixed(ra as f64 / fps, 1), fixed(rb as f64 / fps, 1)));
    }
    // 効果音 (reveal の sound): コードで作った短い音を、動きが止まる所に置く (A3)
    // 同じ種類の音は 1 回だけ書く
    let mut sfx_files: HashMap<String, (PathBuf, usize)> = HashMap::new();
    for (at, kind, sid) in &sfx_events {
        if !sfx_files.contains_key(kind.as_str()) {
            sfx_files.insert(kind.to_string(), sfx::write(&out_dir.join("sfx"), kind)?);
        }
        let (f, samples) = sfx_files[kind.as_str()].clone();
        let dur = ((samples as f64 / SAMPLE_RATE as f64) * fps).ceil() as i64;
        audio.push(Audio { file: f, name: format!("効果音 {kind} (場面 {sid})"), track: AudioTrack::Effect, start: *at, dur, samples, rate: SAMPLE_RATE });
        anim_log.push(format!("| {sid} | 効果音 | {kind} ({}) |", fixed(*at as f64 / fps, 2)));
    }
    // カットのつなぎ ([[cut]] の in・out): その区間の頭で始まる絵に入り、終わりで終わる絵に抜けを付ける (0.5 秒)
    for (a, b, enter, exit) in &cut_trans {
        let n = ff(0.5);
        for (want, side) in [(enter, true), (exit, false)] {
            let Some(k) = want else { continue };
            let kind = reveal::parse_trans_kind(k);
            let hit = stills.iter_mut().filter(|s| s.track == Track::Picture).find(|s| if side { s.start == *a } else { s.start + s.dur == *b && s.start >= *a });
            if let Some(s) = hit {
                let mut t = s.trans.unwrap_or(timeline::Trans { kind, enter: None, exit: None });
                t.kind = kind;
                if side {
                    t.enter = Some(n.min(s.dur));
                } else {
                    t.exit = Some(n.min(s.dur));
                }
                s.trans = Some(t);
            }
        }
    }
    // 場面のつなぎ (NN/reveal.toml の [[trans]]): 入りは場面の最初の絵、抜けは最後の絵に付ける
    for tr in reveal::load_trans(&reveal_path) {
        let Some(st) = times.iter().find(|x| sc.scenes[x.scene].id == tr.scene) else { continue };
        let n = ff(tr.sec);
        // 場面の絵の区間 (J カット・L カットで声の場面とずれる) の中の絵から選ぶ (2026-11-28 に直した。前は声の場面の頭 st.start から探していたので、
        // J カットで場面の頭より前に出る最初の絵を外し、2 枚目の絵に入りのスライドを付けていた。最初の絵が一瞬出て消え、スライドでまた入る「チラつき」の元)
        let (ra, rb) = region(st.scene);
        let pics: Vec<usize> = (0..stills.len()).filter(|&i| stills[i].track == Track::Picture && stills[i].start >= ra && stills[i].start < rb).collect();
        let pick = if tr.entering { pics.iter().min_by_key(|&&i| stills[i].start) } else { pics.iter().max_by_key(|&&i| stills[i].start + stills[i].dur) };
        if let Some(&i) = pick {
            let s = &mut stills[i];
            let mut t = s.trans.unwrap_or(timeline::Trans { kind: tr.kind, enter: None, exit: None });
            t.kind = tr.kind;
            if tr.entering {
                t.enter = Some(n.min(s.dur));
            } else {
                t.exit = Some(n.min(s.dur));
            }
            s.trans = Some(t);
            anim_log.push(format!("| {} | つなぎ | {:?} ({}, {} 秒) |", tr.scene, tr.kind, if tr.entering { "入り" } else { "抜け" }, tr.sec));
        }
    }
    // 場面の後に足す間 (次の edit で使う)。変わったら知らせる
    if hold_extra_new != hold_extra {
        fs::write(&hold_extra_path, serde_json::to_string_pretty(&hold_extra_new).unwrap_or_default())?;
        println!(
            "出そろってからの長さが足りない場面の後の間を {} か所で直した (hold-extra.json)。もう一度 edit すると入る",
            hold_extra_new.iter().filter(|(k, v)| hold_extra.get(*k) != Some(*v)).count()
        );
    }
    // NN/reveal.toml が無ければ、自動で探した対応を下書きとして書く (手で直したら、次の edit はそれを読む)
    if !reveal_path.exists() && !reveal_auto.is_empty() {
        fs::create_dir_all(crate::work::episode(&video))?;
        fs::write(&reveal_path, reveal::write_rules(&reveal_auto, &video))?;
        println!("図に要素を足す対応の下書き: {video}/reveal.toml ({} 要素)", reveal_auto.len());
    }
    // 章の名前の終わり: 終わりの画面 (end-screen の部品) が出たら止める
    if let Some(es) = stills.iter().filter(|s| s.track == Track::Picture && s.name.contains("end-screen")).map(|s| s.start).min() {
        for s in stills.iter_mut().filter(|s| s.name.starts_with("章の名前")) {
            if s.start + s.dur > es {
                s.dur = (es - s.start).max(1);
            }
        }
    }

    // ---- BGM (コードで作る。edit/music.rs) ------------------------------------------------
    // 曲は章の切れ目で替える (章の番号を 3 つに分ける)。声のある所は下げ、場面 0 は上げ、スマッシュカットは止めるか下げる
    let mut songs: Vec<(f64, usize)> = vec![(0.0, 0)];
    let mut ch_i = 0usize;
    for st in &times {
        if sc.scenes[st.scene].chapter.is_some() {
            // 章ごとに曲を替える (2026-11-28、持ち主の決定。前は章を 2〜3 つにまとめて替えていた)
            let song = ch_i % music::song_count();
            ch_i += 1;
            if songs.last().is_some_and(|s| s.1 != song) {
                songs.push((st.start as f64 / fps, song));
            }
        }
    }
    let voiced: Vec<(f64, f64)> = times
        .iter()
        .flat_map(|st| st.placed.iter())
        .map(|p| {
            let c = &clips[p.clip];
            ((p.start as f64) / fps + c.sil.lead_sec, (p.start + p.dur) as f64 / fps - c.sil.trail_sec)
        })
        .collect();
    let digest_span = times.iter().find(|st| sc.scenes[st.scene].digest.is_some()).map(|st| (st.start as f64 / fps, st.end as f64 / fps));
    let mut holes: Vec<music::Hole> = events.iter().map(|e| music::Hole { from: e.cut_frame as f64 / fps, to: e.resume as f64 / fps, how: sc.scenes[e.scene].smashes[e.index].bgm }).collect();
    let mv = &t.audio.music;
    let levels = music::Levels {
        open_lufs: t.audio.voice_short_term_lufs + mv.in_pause_db,
        duck_db: mv.under_voice_db - mv.in_pause_db,
        digest_db: mv.digest_db - mv.in_pause_db,
        digest_duck_db: mv.digest_duck_db,
        ramp_sec: mv.ramp_sec,
        bed_duck_db: mv.bed_under_voice_db - mv.in_pause_db,
        back_sec: mv.back_sec,
        fade_sec: mv.fade_sec,
    };
    // 流す所 (要所だけ): tokens の audio.music.play の場面 (その場面の絵の区間) と、章のカードの前後 chapterPadSec 秒
    let play_ids: Vec<String> = mv.play.get(&video).cloned().unwrap_or_default();
    let mut play: Vec<(f64, f64)> = Vec::new();
    let mut bgm_rows: Vec<String> = Vec::new();
    for st in &times {
        let scene = &sc.scenes[st.scene];
        let (a, b) = (st.start as f64 / fps, st.end as f64 / fps);
        let listed = play_ids.contains(&scene.id);
        if listed {
            play.push((a, b));
        }
        if scene.chapter.is_some() {
            play.push((a - mv.chapter_pad_sec, (st.start + st.chapter) as f64 / fps + mv.chapter_pad_sec));
        }
        let how = if scene.digest.is_some() {
            if digest_mode == "fast" { format!("あり (場面 0 の速い曲 BPM {})", num(fast_bpm)) } else { "なし (場面 0 は BGM 無し)".into() }
        } else if listed {
            "あり".into()
        } else if scene.chapter.is_some() {
            format!("章のカードの前後 {} 秒だけ", num(mv.chapter_pad_sec))
        } else {
            "なし (声だけ)".into()
        };
        bgm_rows.push(format!("| {} | {} | {how} |", scene.id, scene.title));
    }
    // 終わりの画面 (最後の場面の後ろ) は流す
    if let Some(last) = times.last() {
        play.push((last.end as f64 / fps - 3.0, total as f64 / fps));
    }
    let digest_voice: Vec<(f64, f64)> = audio.iter().filter(|a| a.name.starts_with("ダイジェスト")).map(|a| (a.start as f64 / fps, (a.start + a.dur) as f64 / fps)).collect();
    let digest_bgm = digest_span.map(|span| music::DigestBgm { span, fast_bpm: if digest_mode == "fast" { Some(fast_bpm) } else { None }, voice: digest_voice.clone() });
    let mut voiced = voiced;
    voiced.extend(digest_voice.iter().copied());
    fs::create_dir_all(out_dir.join("music"))?;
    let bgm_file = out_dir.join("music/bgm.wav");
    // 説明の章に薄く敷く所 (tokens の audio.music.bed)。大事な数字のあとの間 (答えの所) は止める (2026-11-28)
    let bed_ids: Vec<String> = mv.bed.get(&video).cloned().unwrap_or_default();
    let mut bed: Vec<(f64, f64)> = Vec::new();
    for st in times.iter().filter(|st| bed_ids.contains(&sc.scenes[st.scene].id)) {
        bed.push((st.start as f64 / fps, st.end as f64 / fps));
        for (j, p) in st.placed.iter().enumerate() {
            if p.after >= t.pace.number_pause - 1e-6 {
                let c = &clips[p.clip];
                let from = (p.start + p.dur) as f64 / fps - c.sil.trail_sec;
                let to = st.placed.get(j + 1).map(|q| q.start as f64 / fps + clips[q.clip].sil.lead_sec).unwrap_or(st.end as f64 / fps);
                if to > from {
                    holes.push(music::Hole { from, to, how: script::SmashBgm::Stop });
                }
            }
        }
        if let Some(r) = bgm_rows.iter_mut().find(|r| r.starts_with(&format!("| {} |", sc.scenes[st.scene].id))) {
            *r = format!("| {} | {} | 薄く敷く (声より {}dB 下。大事な数字のあとの間とスマッシュカットで止める) |", sc.scenes[st.scene].id, sc.scenes[st.scene].title, num(-mv.bed_under_voice_db));
        }
    }
    let (bgm_gain, bgm_lufs) = music::write_bgm(&bgm_file, total as f64 / fps, bpm, &songs, &voiced, &play, &bed, digest_bgm.as_ref(), &holes, &levels)?;
    let bgm_samples = voicevox::read_wav_file(&bgm_file)?.samples;
    audio.push(Audio { file: bgm_file, name: "BGM (コードで作った)".into(), track: AudioTrack::Music, start: 0, dur: total, samples: bgm_samples, rate: SAMPLE_RATE });
    let bgm_note = format!(
        "BPM {}・曲 {} つ (替わり目 {})・開いた所 {} LUFS・声の下 {} dB・場面 0 {} dB・上げ下げ {} 秒・全体 {} LUFS (利得 {} dB)",
        num(bpm),
        songs.len(),
        songs.iter().map(|s| format!("{} 秒 → {} 曲目", fixed(s.0, 1), s.1 + 1)).collect::<Vec<_>>().join("・"),
        num(levels.open_lufs),
        num(levels.duck_db),
        num(levels.digest_db),
        num(levels.ramp_sec),
        fixed(bgm_lufs, 1),
        fixed(bgm_gain, 1)
    );
    println!("BGM: {bgm_note}");

    // ---- 場面 0 の「ダイジェスト」の字 (左上に小さく。冒頭のクレジットと同じ扱い・板なし) ----------------------------
    // 持ち主「無いと、『お使いの端末は正常です』みたいなミームになる」(2026-11-23)。場面 0 の間だけ。下の絵が暗い (写真を暗くした) 所は地の色の 70%
    let digest_end = times.iter().find(|st| sc.scenes[st.scene].digest.is_some()).map(|st| st.end);
    // 札 (「ダイジェスト」と何の話か) のあるダイジェストは、札に「ダイジェスト」が入っているので、左上の小さな字は出さない (2026-11-28)
    let digest_tagged = sc.scenes.iter().any(|s| s.digest.as_ref().is_some_and(|d| d.labels.iter().any(|l| l.is_some())));
    if let Some(de) = digest_end.filter(|_| !digest_tagged) {
        let mut cuts: Vec<i64> = vec![0];
        cuts.extend(v2.iter().filter(|v| v.0 > 0 && v.0 < de).map(|v| v.0));
        cuts.push(de);
        cuts.sort();
        cuts.dedup();
        for w in cuts.windows(2) {
            let dark = v2.iter().any(|v| v.0 <= w[0] && v.1 > w[0] && v.3);
            let f = out_dir.join(format!("pictures/digest-label{}.png", if dark { "-dark" } else { "" }));
            if !f.exists() {
                write(&f, png(&pictures::opening_credit("ダイジェスト", dark)?)?)?;
            }
            stills.push(Still { file: f, name: "ダイジェスト".into(), track: Track::Corner, start: w[0], dur: w[1] - w[0], fade_in: 0, fade_out: 0, motion: None, kb: None, trans: None });
        }
    }

    // ---- 冒頭のクレジット (台本の「冒頭 0〜3 秒、下の隅にクレジット「…」」。字幕と並ばないよう V4 の左上) ----------------------------
    // 2 行目 (「声: …」のすぐ後ろの「…」。掛け合いの台本の「実話をもとにした再現です。…」、2026-11-30) があれば 2 行にして 5 秒出す
    let credit_re = regex::Regex::new(r"クレジット[^「\n]{0,40}「(声:[^」]+)」(?:[ 　]*「([^」]+)」)?").unwrap();
    let mut opening_credit_note = String::from("なし (台本に「クレジット「声: …」」が無い)");
    // 2 行のものがあればそれを先に (台本の変更の記録に、前の 1 行の書き方が残っているため)
    let credit_m = credit_re.captures_iter(&md).find(|m| m.get(2).is_some()).or_else(|| credit_re.captures(&md));
    if let Some(m) = credit_m {
        let text = match m.get(2) {
            Some(l2) => format!("{}\n{}", &m[1], l2.as_str()),
            None => m[1].to_string(),
        };
        let secs = if m.get(2).is_some() { 5.0 } else { 3.0 };
        // 声のある最初の場面 (場面 1) の頭から 3 秒。場面 0 のダイジェストには出さない。
        // 「ダイジェスト」の字と同じ左上なので、場面 0 の後ろは 0.3 秒あけてから出す
        let c0 = times.iter().find(|x| !x.placed.is_empty()).map(|x| x.start).unwrap_or(0);
        let c0 = match digest_end {
            Some(de) => c0.max(de + ff(0.3)),
            None => c0,
        };
        let dur = ff(secs).min(total - c0);
        // 下の絵が暗い (写真を暗くした) なら地の色の 70%、ほかは薄い字
        // 出ている間の半分より長く下が暗いときだけ (2026-11-30: 前は少しでも重なると暗い扱いで、場面 0 の最後の写真に 0.1 秒重なっただけで、明るい絵の上に明るい字が出て読めなかった)
        let dark_frames: i64 = v2.iter().filter(|v| v.3).map(|v| (v.1.min(c0 + dur) - v.0.max(c0)).max(0)).sum();
        let dark = dark_frames * 2 > dur;
        let f = out_dir.join("pictures/opening-credit.png");
        write(&f, png(&pictures::opening_credit(&text, dark)?)?)?;
        let fade = ff(t.motion.duration.instant);
        stills.push(Still { file: f, name: text.clone(), track: Track::Corner, start: c0, dur, fade_in: 0, fade_out: fade, motion: None, kb: None, trans: None });
        opening_credit_note = format!(
            "「{}」を {}〜{} 秒、左上に ({})",
            text.replace('\n', " ／ "),
            fixed(c0 as f64 / fps, 1),
            fixed((c0 + dur) as f64 / fps, 1),
            if dark { "下が暗いので地の色の 70%" } else { "薄い字" }
        );
    }

    // ---- 字幕を焼く (V5 = lane 4。1 枚ずつ透明な PNG) ----------------------------------------
    // 字の色は、下の絵 (背景 + V2) の上で読める方を選ぶ: ふつうは字の色 (text)、下が暗い所は
    // 暗い場面の字の色 (地の色 = darkVariant の text)。字の点ごとにコントラスト比を測り (legibility.rs)、
    // 3:1 に届かない点が少ない方にする。写真を暗くした所 (pictures.rs の photo_svg) は、地の色の字にそろえる。
    // 1 枚の途中で V2 の絵が替わり色も替わるときは、替わる所で PNG を分ける (SUB_MIN より短い切れ端は隣の色に寄せる)。
    // 縁取り・影・帯は使わない決まりなので、どちらでも読めない所は readings.md に出す
    let sub_fade = ff(t.motion.duration.instant);
    let sub_min = ff(0.5);
    let bad_limit = 0.1; // 3:1 に届かない点がこれより多い字幕を readings.md に出す
    let light = palette(None)?.text;
    let dark = dark_variant(&palette(None)?).text;
    let (mut n_light, mut n_dark, mut n_split) = (0, 0, 0);
    let mut sub_legibility: Vec<String> = Vec::new();
    let mut under: HashMap<PathBuf, Vec<u8>> = HashMap::new();
    // 話者ごとの字幕の色 (tokens の voice.speakers の subtitleColor = 色の役の名前。無い話者は板の上の明るい字。2026-11-30)
    let pal_now = palette(None)?;
    let sub_fg = |speaker: &str| -> Option<String> { t.voice.speaker(speaker).subtitle_color.and_then(|r| pal_now.role(&r).map(String::from)) };
    let plate_fill = pal_now.dark_scene_or();
    let plate_op = crate::tokens::sub_plate().map(|p| p.opacity).unwrap_or(0.0);
    let mut speaker_subs: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    struct Piece {
        start: i64,
        end: i64,
        file: PathBuf,
        bad_l: f64,
        bad_d: f64,
        dark: bool,
    }
    // 字幕に板があるとき (tokens.json の subtitle.plate) は、下の絵で字の色を選ばない (板の上の明るい字 1 つ)
    let plated = crate::tokens::sub_plate().is_some();
    for (k, su) in subs_v.iter().enumerate() {
        let mut cuts = vec![su.start];
        if !plated {
            cuts.extend(v2.iter().filter(|v| v.0 > su.start && v.0 < su.end).map(|v| v.0));
        }
        cuts.push(su.end);
        // 板なしのときだけ、明るい字と暗い字の 2 つを下の絵で比べる
        let (svg_l, svg_d) = if plated { (String::new(), String::new()) } else { (pictures::subtitle_card(&su.lines, false, &ruby)?, pictures::subtitle_card(&su.lines, true, &ruby)?) };
        let mut pieces: Vec<Piece> = Vec::new();
        for i in 0..cuts.len() - 1 {
            let a0 = cuts[i];
            let v = v2.iter().find(|v| v.0 <= a0 && a0 < v.1);
            let key = v.map(|v| v.2.clone()).unwrap_or_default();
            if plated {
                // 板の上の字 (話者の色) が、下の絵に板を重ねた色の上で読めるか。字幕の間に出る V2 の絵ごとに測り、いちばん悪い値を残す (2026-11-30)
                let fg = sub_fg(&su.speaker).unwrap_or_else(|| dark.clone());
                let ink = crate::raster::render(&pictures::subtitle_card_fg(&su.lines, true, &ruby, Some(&fg), true)?, None)?;
                let (mut worst, mut worst_file) = (0.0f64, key.clone());
                let mut keys: Vec<Option<PathBuf>> = v2.iter().filter(|v| v.0 < cuts[i + 1] && v.1 > a0).map(|v| Some(v.2.clone())).collect();
                if keys.is_empty() {
                    keys.push(None);
                }
                for vf in &keys {
                    let kk = vf.clone().unwrap_or_default();
                    if !under.contains_key(&kk) {
                        let u = match vf {
                            Some(f) => underlay(&[&bg_file, f])?,
                            None => underlay(&[&bg_file])?,
                        };
                        under.insert(kk.clone(), u);
                    }
                    let b = legibility::bad_ratio_plated(&ink, &fg, &plate_fill, plate_op, &under[&kk]);
                    if b > worst {
                        worst = b;
                        worst_file = kk;
                    }
                }
                pieces.push(Piece { start: a0, end: cuts[i + 1], file: if worst > 0.0 { worst_file } else { key }, bad_l: worst, bad_d: worst, dark: true });
                continue;
            }
            if !under.contains_key(&key) {
                let u = match v {
                    Some(v) => underlay(&[&bg_file, &v.2])?,
                    None => underlay(&[&bg_file])?,
                };
                under.insert(key.clone(), u);
            }
            let u = &under[&key];
            let (bad_l, bad_d) = (bad_ratio(&svg_l, &light, u)?, bad_ratio(&svg_d, &dark, u)?);
            let dimmed = v.is_some_and(|v| v.3);
            pieces.push(Piece { start: a0, end: cuts[i + 1], file: key, bad_l, bad_d, dark: dimmed || bad_d < bad_l });
        }
        let runs = |pieces: &[Piece]| {
            let mut acc: Vec<(usize, usize, bool)> = Vec::new();
            for (i, p) in pieces.iter().enumerate() {
                match acc.last_mut() {
                    Some(last) if last.2 == p.dark => last.1 = i,
                    _ => acc.push((i, i, p.dark)),
                }
            }
            acc
        };
        // 短い切れ端は隣の色に寄せる。ただし寄せると字の半分より多くが読めなくなるなら、短くても分けたままにする
        loop {
            let rs = runs(&pieces);
            if rs.len() <= 1 {
                break;
            }
            let adoptable = |r: &(usize, usize, bool)| pieces[r.0..=r.1].iter().all(|p| (if r.2 { p.bad_l } else { p.bad_d }) <= 0.5);
            let Some(i) = rs.iter().position(|r| pieces[r.1].end - pieces[r.0].start < sub_min && adoptable(r)) else { break };
            let to = rs[if i > 0 { i - 1 } else { i + 1 }].2;
            for p in &mut pieces[rs[i].0..=rs[i].1] {
                p.dark = to;
            }
        }
        let segs: Vec<(i64, i64, bool)> = runs(&pieces).iter().map(|r| (pieces[r.0].start, pieces[r.1].end, r.2)).collect();
        if segs.len() > 1 {
            n_split += 1;
        }
        let no = pad(k + 1, 3, '0');
        for p in &pieces {
            let bad = if p.dark { p.bad_d } else { p.bad_l };
            if bad > bad_limit {
                sub_legibility.push(format!(
                    "字幕 {no} 「{}」 ({}) が {} の上 ({} 秒) で、字の {}% がコントラスト比 {}:1 に届かない (もう一方の色なら {}%)",
                    su.lines.join("／"),
                    if plated {
                        format!("板の上の{}の字", t.voice.speaker(&su.speaker).name)
                    } else if p.dark {
                        "地の色の字".to_string()
                    } else {
                        "字の色".to_string()
                    },
                    base_name(&p.file),
                    fixed((p.end - p.start) as f64 / fps, 1),
                    num(round(bad * 100.0)),
                    num(MIN_CONTRAST),
                    num(round((if p.dark { p.bad_l } else { p.bad_d }) * 100.0))
                ));
            }
        }
        for (j, g) in segs.iter().enumerate() {
            if g.2 {
                n_dark += 1
            } else {
                n_light += 1
            }
            let f = out_dir.join(format!("subtitles/sub-{no}{}.png", if g.2 { "-dark" } else { "" }));
            if !f.exists() {
                write(&f, png(&pictures::subtitle_card_fg(&su.lines, g.2, &ruby, sub_fg(&su.speaker).as_deref(), false)?)?)?;
            }
            *speaker_subs.entry(su.speaker.clone()).or_default() += 1;
            stills.push(Still {
                file: f,
                name: js::slice16(&format!("字幕 {no} {}", su.lines.join(" ")), 0, Some(60)),
                track: Track::Subtitle,
                start: g.0,
                dur: g.1 - g.0,
                // 同じ文の中で枚が替わる所はフェードしない (薄くなる間が無いように)
                fade_in: if j == 0 && !su.cut_in { sub_fade } else { 0 },
                fade_out: if j == segs.len() - 1 && !su.cut_out { sub_fade } else { 0 },
                motion: None,
                kb: None,
                trans: None,
            });
        }
    }

    // ---- FCPXML -----------------------------------------------------------------
    // FCPXML の並びは、前と同じく「書いた順」(絵 → 章 → クレジット → 声 を場面ごとに、そのあと字幕、最後に BGM)
    let tl = Timeline {
        video: video.clone(),
        dir: out_dir.clone(),
        name: js::slice16(&format!("{video} {}", sc.title), 0, Some(80)),
        event: format!("kamishibai {video}"),
        fps,
        width: vw as u32,
        height: vh as u32,
        total,
        background: bg_file.clone(),
        stills,
        audio,
        checks,
    };
    let xml = fcpxml::fcpxml(&tl, &file_url);
    write(out_dir.join("timeline.fcpxml"), &xml)?;
    // パスが実在するか (URL → コンテナのパスに戻して確かめる)
    let src_re = regex::Regex::new(r#"src="file:///([^"]+)""#).unwrap();
    let mut missing: Vec<String> = Vec::new();
    for m in src_re.captures_iter(&xml) {
        let host = decode_uri(&m[1].replace("&amp;", "&"));
        let ok = host.strip_prefix(&host_root).is_some_and(|rest| Path::new(&format!("{}{rest}", s(&container_root))).exists());
        if !ok {
            missing.push(host);
        }
    }
    let mut srcs: Vec<&str> = regex::Regex::new(r#"src="([^"]+)""#).unwrap().captures_iter(&xml).map(|m| m.get(1).unwrap().as_str()).collect();
    srcs.sort();
    srcs.dedup();

    // ---- JSON・クレジット・一覧 ------------------------------------------------------------
    let sec = |f: i64| f as f64 / fps;
    // 秒を 0.1 秒に丸めて 60.0 になったら分に繰り上げる (「0:60.0」と書かない)
    let mmss = |x: f64| {
        let (m, s) = ((x / 60.0).floor(), fixed(x % 60.0, 1));
        if s == "60.0" { format!("{}:00.0", num(m + 1.0)) } else { format!("{}:{}", num(m), pad(s, 4, '0')) }
    };
    let chapter_json = |c: &script::Chapter| -> Map<String, Value> {
        let mut o = Map::new();
        o.insert("no".into(), c.no.clone().into());
        o.insert("title".into(), c.title.clone().into());
        o
    };
    let fv = |x: f64| Value::from(x);
    let mut root = Map::new();
    root.insert("source".into(), script_name.clone().into());
    root.insert("title".into(), sc.title.clone().into());
    root.insert("fps".into(), fv(fps));
    root.insert("totalSec".into(), fv(sec(total)));
    root.insert(
        "chapters".into(),
        Value::Array(
            times
                .iter()
                .filter_map(|x| sc.scenes[x.scene].chapter.as_ref().map(|c| (x, c)))
                .map(|(x, c)| {
                    let mut o = chapter_json(c);
                    o.insert("startSec".into(), fv(sec(x.start)));
                    Value::Object(o)
                })
                .collect(),
        ),
    );
    root.insert(
        "scenes".into(),
        Value::Array(
            times
                .iter()
                .map(|x| {
                    let scene = &sc.scenes[x.scene];
                    let mut o = Map::new();
                    o.insert("id".into(), scene.id.clone().into());
                    o.insert("title".into(), scene.title.clone().into());
                    o.insert("estimateSec".into(), fv(scene.estimate));
                    o.insert("startSec".into(), fv(sec(x.start)));
                    o.insert("endSec".into(), fv(sec(x.end)));
                    o.insert("pauses".into(), Value::Array(scene.pauses.iter().map(|p| json!({"kind": p.kind, "sec": fv(p.sec)})).collect()));
                    if let Some(c) = &scene.chapter {
                        o.insert("chapter".into(), Value::Object(chapter_json(c)));
                    }
                    o.insert(
                        "sentences".into(),
                        Value::Array(
                            x.placed
                                .iter()
                                .map(|p| {
                                    let c = &clips[p.clip];
                                    let mut s = Map::new();
                                    s.insert("file".into(), format!("voice/{}", c.name).into());
                                    s.insert("text".into(), c.text.clone().into());
                                    s.insert("speak".into(), c.speak.clone().into());
                                    s.insert("kana".into(), c.kana.clone().into());
                                    s.insert("startSec".into(), fv(sec(p.start)));
                                    s.insert("sec".into(), fv(c.sec));
                                    s.insert("pauseAfterSec".into(), fv(p.after));
                                    s.insert("subtitles".into(), Value::Array(card_sets.get(&p.clip).map_or_else(|| cards_for(c).new, |cs| cs.new.clone()).into_iter().map(Value::from).collect()));
                                    Value::Object(s)
                                })
                                .collect(),
                        ),
                    );
                    // 台本の「字幕」の列 (要点)。字幕には使わない。絵の見出し・強調の文字の材料
                    o.insert("points".into(), Value::Array(scene.cards.iter().map(|c| Value::from(c.clone())).collect()));
                    Value::Object(o)
                })
                .collect(),
        ),
    );
    root.insert("excluded".into(), serde_json::to_value(&sc.excluded)?);
    write(out_dir.join("script.json"), js::json(&Value::Object(root), 1))?;
    if let Some(c) = &sc.credit {
        write(out_dir.join("credit.txt"), format!("{c}\n"))?;
    }

    let plain_kana = |k: &str| k.replace(['\'', '_', '/'], "");
    let est_total: f64 = sc.scenes.iter().fold(0.0, |a, s| a + s.estimate);
    let mut rep: Vec<String> = Vec::new();
    rep.push(format!("# {video} {} — 読みの一覧と書き出しの記録", sc.title));
    rep.push(String::new());
    // 話者 (台本に出てくる順。VOICEVOX の ID か、録った声か)
    let mut speaker_keys: Vec<&str> = Vec::new();
    for c in &clips {
        if !speaker_keys.contains(&c.speaker.as_str()) {
            speaker_keys.push(&c.speaker);
        }
    }
    let speakers_desc = speaker_keys
        .iter()
        .map(|k| {
            let sp = t.voice.speaker(k);
            let name = if sp.name.is_empty() { k.to_string() } else { sp.name.clone() };
            if sp.recorded.is_some() { format!("{name} (録った声)") } else { format!("{name} (ID {})", sp.speaker_id.unwrap_or(t.voice.speaker_id)) }
        })
        .collect::<Vec<_>>()
        .join("・");
    rep.push(format!("- 台本: `{script_name}` (書き出しのときに読んだもの)・VOICEVOX ENGINE {engine}・話者 {speakers_desc}・{}", js::json(&Value::Object(t.voice.preset.clone()), 0)));
    rep.push(format!("- {}×{}・{}fps・長さ **{}** (台本の見積もり {})・声 {} 本", num(vw), num(vh), num(fps), mmss(sec(total)), mmss(est_total), clips.len()));
    rep.push(format!(
        "- 文の間 {} 秒 (最初の 30 秒は {} 秒)。WAV の頭とお尻の無音を含めた、聞こえる無音の長さ・章と数字と絵の間は台本の「間」の列 (無音の上に足す)",
        num(t.pause.between_sentences.default),
        num(t.pause.hook_sentence.default)
    ));
    rep.push(String::new());
    rep.extend(["## 場面の長さ (台本の見積もりとの差)", "", "| # | 場面 | 見積もり | 実際 | 差 | 声 | 間 (台本) | 始まり |", "|---|---|---|---|---|---|---|---|"].map(String::from));
    for x in &times {
        let scene = &sc.scenes[x.scene];
        let actual = sec(x.end - x.start);
        let voice: f64 = x.placed.iter().fold(0.0, |a, p| a + clips[p.clip].sec);
        let d = actual - scene.estimate;
        let bold = if d.abs() >= 5.0 { "**" } else { "" };
        let ps: Vec<String> = scene
            .pauses
            .iter()
            .map(|p| {
                format!(
                    "{}{}",
                    match p.kind {
                        PauseKind::Chapter => "章",
                        PauseKind::Number => "数",
                        PauseKind::Picture => "絵",
                        PauseKind::Smash => "切",
                    },
                    num(p.sec)
                )
            })
            .collect();
        rep.push(format!(
            "| {} | {} | {} | {} | {bold}{}{}{bold} | {} | {} | {} |",
            scene.id,
            scene.title,
            mmss(scene.estimate),
            mmss(actual),
            if d >= 0.0 { "+" } else { "" },
            fixed(d, 1),
            fixed(voice, 1),
            if ps.is_empty() { "—".into() } else { ps.join(" ") },
            mmss(sec(x.start))
        ));
    }
    rep.extend(["", "差が 5 秒以上を太字にした。", ""].map(String::from));
    rep.extend(["## 章 (概要欄のチャプターの下書き)", "", "```", "0:00 はじめに"].map(String::from));
    for x in &times {
        if let Some(c) = &sc.scenes[x.scene].chapter {
            let st = sec(x.start);
            rep.push(format!("{}:{} {}", num((st / 60.0).floor()), pad(num((st % 60.0).floor()), 2, '0'), c.title));
        }
    }
    rep.extend(["```", ""].map(String::from));
    rep.extend(["## 読み上げから外した【要確認】", ""].map(String::from));
    if sc.excluded.is_empty() {
        rep.push("- なし".into());
    } else {
        rep.extend(sc.excluded.iter().map(|e| format!("- 場面 {}: {} ({})", e.scene, e.text, e.why)));
    }
    rep.push(String::new());
    rep.extend(["## 読みの置き換え (台本の「読みの注意」)", ""].map(String::from));
    rep.extend(used.iter().map(|(k, n)| format!("- {k} ({n} か所)")));
    rep.extend(sc.reading_skipped.iter().map(|r| format!("- 置き換えなし: {} | {} ({})", r.surface, r.reading, r.why)));
    rep.extend(work_readings.iter().map(|e| format!("- 作品の側で足した読み (readings.toml。台本の表に足してほしい): {} → {} — {}", e.surface, e.reading, e.found)));
    rep.extend(tool_readings.iter().map(|e| format!("- 道具の側で足した読み (src/edit/readings_extra.rs): {} → {} — {}", e.surface, e.reading, e.found)));
    rep.extend(readings_extra::UNSURE.iter().map(|(w, q)| format!("- **要確認** (読みのまま): {w} — {q}")));
    rep.push(String::new());
    rep.extend(["## 間の置き場所 (自動。編集で動かしてよい)", ""].map(String::from));
    for x in &times {
        let p: Vec<String> = x.placed.iter().filter(|y| y.after > 0.0).map(|y| format!("{} の後 {} 秒", clips[y.clip].name.replace(".wav", ""), fixed(y.after, 1))).collect();
        if !p.is_empty() {
            rep.push(format!("- 場面 {}: {}", sc.scenes[x.scene].id, p.join("・")));
        }
    }
    rep.extend(notes.iter().map(|n| format!("- {n}")));
    rep.push(String::new());
    // ---- テンポ (声の長さ・無音の長さ・絵の切り替えの数・長い絵) ----
    rep.extend(["## テンポ (場面ごと)", ""].map(String::from));
    rep.push(format!(
        "- 文と文 {} 秒 (最初の 30 秒は {} 秒)・場面の切り替え {} 秒 (どれも聞こえる無音)・絵は声より {} 秒先に替える (J カット。スマッシュカットの所を除く)・合成の頭と尻の無音 {} / {} 秒・止まった絵が 2.5 秒以上なら Ken Burns を 1 つ",
        num(t.pause.between_sentences.default),
        num(t.pause.hook_sentence.default),
        num(t.pause.scene_change.default),
        num(t.pause.j_cut),
        t.voice.preset.get("prePhonemeLength").map(|v| v.to_string()).unwrap_or_default(),
        t.voice.preset.get("postPhonemeLength").map(|v| v.to_string()).unwrap_or_default()
    ));
    rep.extend(["", "| # | 場面 | 長さ | 声 (聞こえる所) | 無音 | 絵の切り替え |", "|---|---|---|---|---|---|"].map(String::from));
    let (mut sum_voice, mut sum_sil, mut sum_sw) = (0.0, 0.0, 0usize);
    for st in &times {
        let (ra, rb) = region(st.scene);
        let len = sec(st.end - st.start);
        let v: f64 = st
            .placed
            .iter()
            .map(|p| {
                let c = &clips[p.clip];
                (c.sec - c.sil.lead_sec - c.sil.trail_sec).max(0.0)
            })
            .sum();
        let mut starts: Vec<i64> = tl.stills.iter().filter(|s| s.track == Track::Picture && s.start >= ra && s.start < rb).map(|s| s.start).collect();
        starts.sort();
        starts.dedup();
        sum_voice += v;
        sum_sil += len - v;
        sum_sw += starts.len();
        rep.push(format!("| {} | {} | {} | {} | {} | {} |", sc.scenes[st.scene].id, sc.scenes[st.scene].title, fixed(len, 1), fixed(v, 1), fixed(len - v, 1), starts.len()));
    }
    rep.push(format!("| 計 | | {} | {} | **{}** | {} |", fixed(sec(total), 1), fixed(sum_voice, 1), fixed(sum_sil, 1), sum_sw));
    // 同じ絵が続く = その間に V2 のほかの絵が 1 つも出ない (場面 1 の重ねる絵は、段の中で字が出るので数えない)
    let pics: Vec<&Still> = tl.stills.iter().filter(|s| s.track == Track::Picture).collect();
    // 「6 秒を超えない」は写真だけの目安 (持ち主、2026-11-23)。図・表は止めたまま見せるので数えない
    let is_photo_file = |s: &Still| base_name(&s.file).starts_with("photo-");
    let long: Vec<&Still> = pics.iter().copied().filter(|s| is_photo_file(s) && s.dur > ff(6.0) && !pics.iter().any(|o| o.start > s.start && o.start < s.start + s.dur)).collect();
    rep.push(String::new());
    rep.push(format!("### 同じ写真が 6 秒を超えて続く所 (写真だけを数える): **{} か所** (Ken Burns あり {})", long.len(), long.iter().filter(|s| s.kb.is_some()).count()));
    rep.push(String::new());
    rep.extend(long.iter().map(|s| format!("- {} から {} 秒: {}{}", mmss(sec(s.start)), fixed(sec(s.dur), 1), s.name, if s.kb.is_some() { " (Ken Burns)" } else { "" })));
    rep.push(String::new());
    rep.push(format!("### 長い写真を分けた所 (写真だけ。6 秒を超える区間を 5 秒前後のカットにし、全体・左寄り・右寄り・中央寄りを順に): {} か所", framed_log.len()));
    rep.extend(["", "| # | 絵 | 長さ → カット |", "|---|---|---|"].map(String::from));
    rep.extend(framed_log.iter().cloned());
    rep.push(format!("- 寄り (Ken Burns・寄り引きのカット) を、部品の描いた所が文字の安全域から出ないように合わせ直したカット: {kb_fitted}"));
    rep.push(String::new());
    rep.push(format!("### 図の中身の動き (表の行・棒・数え上げ。場面 1 は段の中で): {} か所", anim_log.len()));
    rep.extend(["", "| # | 部品 | 動き |", "|---|---|---|"].map(String::from));
    rep.extend(anim_log.iter().cloned());
    rep.push(String::new());
    rep.push(format!("### 出そろってから次の絵までの長さ (目安 {} 秒・2 秒未満は直す。直した所と直せなかった所): {} 件", t.motion.anim.hold_sec, hold_log.len()));
    rep.extend(["", "| 場面 | 絵 | 長さ |", "|---|---|---|"].map(String::from));
    rep.extend(hold_log.iter().cloned());
    rep.push(String::new());
    // 書き出しの前の警告 (2026-11-28、持ち主「アニメーションが一瞬表示された後に消えるカットが何回かある」)
    rep.push(format!("### 短く出て消えるもの (出てから消える・替わるまでが {} 秒より短い要素とカット。書き出しの前の警告): {} 件", t.motion.anim.min_visible_sec, flash_log.len()));
    rep.extend(["", "| 場面 | 部品 | 要素 | 出た時刻 | 出ていた秒 | どこまで |", "|---|---|---|---|---|---|"].map(String::from));
    rep.extend(flash_log.iter().cloned());
    rep.push(String::new());
    rep.push(format!("### 後の文の行をそのカットでは動かさなかった所 (前は前のカットで一瞬出ていた): {} 件", later_log.len()));
    rep.extend(["", "| 場面 | 部品 | 要素 | 形 | カットの頭 |", "|---|---|---|---|---|"].map(String::from));
    rep.extend(later_log.iter().cloned());
    println!("短く出て消えるもの: {} 件・後の文の行を前のカットで動かさなかった所 {} 件 (readings.md)", flash_log.len(), later_log.len());
    // 字幕の板と図の重なり (2026-11-28、字幕を大きくしたとき。場面と絵ごとにまとめる)
    {
        let hits = overlap::check(&tl.stills, 600.0);
        let mut by: Vec<(String, String, i64, usize, usize)> = Vec::new();
        for h in &hits {
            let sid = times.iter().find(|x| h.frame >= x.start && h.frame < x.end).map(|x| sc.scenes[x.scene].id.clone()).unwrap_or_default();
            match by.iter_mut().find(|b| b.0 == sid && b.1 == h.pic) {
                Some(b) => {
                    b.3 += 1;
                    b.4 = b.4.max(h.pixels);
                }
                None => by.push((sid, h.pic.clone(), h.frame, 1, h.pixels)),
            }
        }
        rep.push(String::new());
        rep.push(format!("### 字幕の板と図の重なり (字幕 {}px。板の中に図の描いた画素がある字幕の枚数): {} か所", crate::tokens::sub_style().size, by.len()));
        rep.extend(["", "| 場面 | 図 | 最初の時刻 | 字幕の枚数 | 重なった画素 (いちばん多い字幕) |", "|---|---|---|---|---|"].map(String::from));
        for b in &by {
            rep.push(format!("| {} | {} | {} | {} | {} |", b.0, b.1, js::slice16(&fixed(b.2 as f64 / fps, 1), 0, None), b.3, b.4));
        }
        println!("字幕の板と図の重なり: {} か所 (readings.md)", by.len());
    }
    rep.push(String::new());
    rep.push(format!("### 図に足していく要素 ({video}/reveal.toml。自動 = 要素の字を読み上げの文から探した・図が出た時 = 見つからなかった): {} 要素", reveal_log.len()));
    rep.extend(["", "| # | 部品 | 要素 | 出す文 | 形 | 決め方 |", "|---|---|---|---|---|---|"].map(String::from));
    rep.extend(reveal_log.iter().cloned());
    rep.push(String::new());
    println!("テンポ: 無音の計 {} 秒・絵の切り替え {}・6 秒を超える写真 {} (Ken Burns あり {})", fixed(sum_sil, 1), sum_sw, long.len(), long.iter().filter(|s| s.kb.is_some()).count());
    // ---- スマッシュカット・ダイジェスト・BGM ----
    rep.extend(["## スマッシュカット", ""].map(String::from));
    if events.is_empty() {
        rep.push("- なし".into());
    }
    for e in &events {
        let sm = &sc.scenes[e.scene].smashes[e.index];
        rep.push(format!(
            "- 場面 {}: {} 「{}」の後 ({}) → 無音 {} 秒 ({} → {})・BGM {}{}",
            sc.scenes[e.scene].id,
            if sm.cut { "切る" } else { "間" },
            sm.after.clone().unwrap_or_default(),
            clips[e.clip].name.replace(".wav", ""),
            fixed(sec(e.resume - e.cut_frame), 2),
            mmss(sec(e.cut_frame)),
            mmss(sec(e.resume)),
            match sm.bgm {
                script::SmashBgm::Stop => "を止める",
                script::SmashBgm::Low => "を大きく下げる",
                script::SmashBgm::Soft => "を少し下げる",
            },
            sm.next.as_ref().map(|n| format!("・次の絵: {}", js::slice16(n, 0, Some(50)))).unwrap_or_default()
        ));
    }
    rep.extend(cut_notes.iter().map(|n| format!("- {n}")));
    rep.push("- 確かめ用 (render のとき): `check/smash-*.wav` (前後 2 秒の声と BGM)・`check/smash-*-before.png`・`-after.png` (0.1 秒前と後)".into());
    rep.push(String::new());
    rep.extend(["## ダイジェスト (場面 0)", ""].map(String::from));
    if digest_log.is_empty() {
        rep.push("- なし".into());
    }
    rep.push(if digest_mode == "fast" {
        format!("- BGM は速い曲 (BPM {})。カットの長さはその 8 分音符 ({} 秒) の格子に切り上げた", num(fast_bpm), fixed(30.0 / fast_bpm, 2))
    } else {
        format!(
            "- BGM は無し。カットの長さは、声のあるカットはひと言 + 0.7 秒・字幕の字数 ÷ 1 秒 {} 字 + 0.4 秒・{} 秒のいちばん長いもの、声の無いカットは 0.5〜1.0 秒",
            num(t.subtitle.chars_per_second),
            num(t.motion.anim.min_visible_sec)
        )
    });
    rep.extend(digest_log.iter().map(|d| format!("- {d}")));
    rep.push("- 切り抜いたひと言 (本編の声から。新しい声は作っていない。字幕は本編と同じ板でひと言だけ):".into());
    rep.extend(digest_phrases.iter().map(|d| format!("  - {d}")));
    rep.push(String::new());
    rep.extend(["## BGM", ""].map(String::from));
    rep.push(format!("- `music/bgm.wav` (A2)。{bgm_note}"));
    rep.push("- 外から落とした曲は使っていない。`src/edit/music.rs` がサイン波のパッド・キック・ベース・ハイハットをコードで作る".into());
    rep.push(format!("- 流すのは要所だけ (tokens の audio.music.play の場面・章のカードの前後 {} 秒・場面 0・終わりの画面)。入りと抜けは {} 秒", num(mv.chapter_pad_sec), num(mv.fade_sec)));
    rep.extend(["", "| # | 場面 | BGM |", "|---|---|---|"].map(String::from));
    rep.extend(bgm_rows.iter().cloned());
    rep.push(String::new());
    rep.extend(["## 字幕の折り目 (文節 = VOICEVOX の句の切れ目に合わせた)", ""].map(String::from));
    rep.push(format!(
        "- 語の途中で折れている所 (枚と行の切れ目のうち、句の切れ目でも読点の後でもない所): 前の分け方 **{} 件** → 今 **{} 件**。句の切れ目を当てられず前の分け方のままの文: {}",
        breaks_before.len(),
        breaks_after.len(),
        if bounds_missing.is_empty() { "なし".to_string() } else { bounds_missing.join("・") }
    ));
    rep.extend(breaks_after.iter().map(|b| format!("  - 残り: {b}")));
    rep.push("- 前の分け方で語の途中で折れていた所:".into());
    rep.extend(breaks_before.iter().map(|b| format!("  - {b}")));
    rep.push("- 直した例 (前 → 今。` | ` は枚の切れ目、` / ` は行の切れ目):".into());
    rep.extend(breaks_examples.iter().map(|(a, b)| format!("  - {a} → {b}")));
    rep.push(String::new());
    println!("字幕の折り目: 語の途中 {} 件 → {} 件 (句の切れ目を当てられない文 {})", breaks_before.len(), breaks_after.len(), bounds_missing.len());
    rep.extend(["## 字幕", ""].map(String::from));
    let ts = &t.subtitle;
    rep.push(format!(
        "- {} 枚。`subtitles/sub-NNN.png` を V5 に焼き付けた (字の色 {light} {n_light} 個・下が暗いので地の色 {dark} {n_dark} 個・途中で下の絵が替わり色を替えた枚 {n_split})。出と消えは {} 秒のフェード (不透明度のキーフレーム)。`subtitles.srt` は控え (Resolve には読み込まない。読み込むと 2 重になる)。決まり: {} 字 × {} 行・{} 秒以上・1 秒 {} 字まで (字数に空白は数えない)",
        subs_v.len(),
        num(t.motion.duration.instant),
        ts.max_chars_per_line,
        ts.max_lines,
        num(ts.min_seconds),
        num(ts.chars_per_second)
    ));
    rep.push(format!(
        "- 字幕は読み上げの全文 (台本の書き方。読みの置き換えと読み仮名の括弧の前の文)。1 文の声の中で、枚を字数の割合で割り振った。しゃべっている間 (声の聞こえる所) に字幕の無い所: **{gap_runs} か所・{} 秒**・字幕と声の文の食い違い: **{}**・1 秒の字数: 平均 {}・最大 {}",
        fixed(gap_frames as f64 / fps, 2),
        mismatch.len(),
        fixed(cps_avg, 1),
        fixed(cps_max, 1)
    ));
    rep.extend(mismatch.iter().map(|m| format!("  - 食い違い: {m}")));
    rep.push(format!(
        "- 字幕は表記で出す: 読み上げの文に直に書いてある読みは、対応表 (台本の「読みの注意」・作品の readings.toml・道具の `readings_extra.rs`) を逆に使って表記に戻し、数の後の単位 (キロ・メートル・センチ・ミリ・平方メートル) は kg・km・m・cm・mm・m² にした。カタカナの読みが残った字幕: **{}**",
        kana_left.len()
    ));
    rep.extend(kana_left.iter().map(|m| format!("  - 残り: {m}")));
    rep.push("- 台本の「字幕」の列 (要点) は字幕には使わない。`script.json` の場面ごとの `points` に残した (絵の見出し・強調の文字の材料)".into());
    if sub_issues.is_empty() {
        rep.push("- 決まりを外れたものは無い".into());
    } else {
        rep.extend(sub_issues.iter().map(|s| format!("- {s}")));
    }
    if sub_legibility.is_empty() {
        rep.push(format!("- 字幕はどれも、下の絵の上で字の {}% 以上がコントラスト比 {}:1 を下回ることは無い", num(bad_limit * 100.0), num(MIN_CONTRAST)));
    } else {
        rep.push("- **読みにくい字幕** (縁取り・影・帯は使わない決まり。写真を暗くする・字幕の出る時刻をずらす・絵を替えるのどれかで直す):".into());
        rep.extend(sub_legibility.iter().map(|s| format!("  - {s}")));
    }
    rep.push(String::new());
    rep.push(format!("- 冒頭のクレジット: {opening_credit_note}"));
    rep.push(String::new());
    // 話者 (台本の「ずんだもん:」「めたん:」「持ち主:」。2026-11-30)
    rep.extend(["## 話者 (声と字幕の色)", ""].map(String::from));
    {
        let mut by: std::collections::BTreeMap<String, (usize, f64)> = std::collections::BTreeMap::new();
        for c in &clips {
            let e = by.entry(c.speaker.clone()).or_default();
            e.0 += 1;
            e.1 += c.sec;
        }
        for (k, (n, sec)) in &by {
            let sp = t.voice.speaker(k);
            let voice = if sp.recorded.is_some() {
                "録った声 (VOICEVOX で作らない)".to_string()
            } else {
                format!(
                    "VOICEVOX の ID {}{}",
                    sp.speaker_id.unwrap_or(t.voice.speaker_id),
                    if sp.preset.is_empty() { String::new() } else { format!("・{}", js::json(&Value::Object(sp.preset.clone()), 0)) }
                )
            };
            let color = sp.subtitle_color.clone().map(|r| format!("字幕の色 {r} ({})", pal_now.role(&r).unwrap_or("?"))).unwrap_or_else(|| format!("字幕の色 板の上の明るい字 ({dark})"));
            rep.push(format!(
                "- {} (`{k}`): {n} 文・{} 秒・字幕 {} 枚・{voice}・{color}",
                if sp.name.is_empty() { k.clone() } else { sp.name.clone() },
                fixed(*sec, 1),
                speaker_subs.get(k).copied().unwrap_or(0)
            ));
        }
        for (name, text, src, have, sec) in &recorded_list {
            let rel = src.strip_prefix(&out_dir).map(|p| p.display().to_string()).unwrap_or(src.display().to_string());
            rep.push(format!(
                "- 録った声 {}「{text}」: {} ({} 秒)",
                name.replace(".wav", ""),
                if *have {
                    format!("`build/{video}/{rel}` を使った")
                } else {
                    format!("**まだ無い**。仮の無音を置いた。録ったら `build/{video}/{rel}` に置いて edit し直す")
                },
                fixed(*sec, 2)
            ));
        }
    }
    rep.push(String::new());
    rep.extend(["## 写真を暗くして字を載せる (design-guide §2)", ""].map(String::from));
    rep.push(format!(
        "- 字幕が載る区間の写真は、地を暗い場面の色 ({}) にし、写真の上に同じ色を {}% 重ねた `photo-*-dim.png` を V2 に置き、字は地の色 ({dark}) にそろえた",
        palette(None)?.dark_scene.unwrap_or_default(),
        num(round(t.color.opacity.photo_dim * 100.0))
    ));
    rep.push(format!("- 白い書類の写真 (明るく色の薄い点が写真の {}% 以上) は暗くすると書類に見えなくなるので暗くせず、字の色を点ごとに測って選ぶ", num(round(pictures::PAPER_LIMIT * 100.0))));
    for f in &photo_order {
        let i = &photo_cache[f];
        rep.push(format!(
            "  - {}: 明るく色の薄い点 {}% → {}",
            base_name(f),
            num(round(i.paper * 100.0)),
            match &i.dim {
                Some(d) => format!("暗くした ({})", base_name(d)),
                None => format!("書類なので暗くしない ({})", base_name(&i.plain)),
            }
        ));
    }
    if photo_order.is_empty() {
        rep.push("  - 写真なし".into());
    }
    rep.push(String::new());
    rep.extend(["## 絵の割り当て (仮)", "", "| # | V2 に置いたもの (順に、場面を等分) | 部品が無く仮の PNG にした絵 |", "|---|---|---|"].map(String::from));
    rep.extend(pic_log);
    rep.push(String::new());
    rep.extend(["## 台本を読んだときの注意", ""].map(String::from));
    if sc.warnings.is_empty() {
        rep.push("- なし".into());
    } else {
        rep.extend(sc.warnings.iter().map(|w| format!("- {w}")));
    }
    rep.push(String::new());
    rep.extend(["## FCPXML", ""].map(String::from));
    rep.push(format!("- `timeline.fcpxml` (FCPXML 1.11)。素材 {} 個", srcs.len()));
    rep.push(if missing.is_empty() { "- 素材のパスはすべて実在する (書き出しのときに確かめた)".into() } else { format!("- **無いファイル**: {}", missing.join(", ")) });
    rep.push(String::new());
    rep.extend(["## 声の大きさ (全部の文をつないで ffmpeg の loudnorm を 2 パス)", ""].map(String::from));
    rep.push(format!("- 目標: {} LUFS (integrated)・{} dBTP・LRA {}", num(loud.target.0), num(loud.target.1), num(loud.target.2)));
    rep.push(format!("- 前 (VOICEVOX のまま): {} LUFS・ピーク {} dBTP・LRA {} LU", num(loud.before.i), num(loud.before.tp), num(loud.before.lra)));
    rep.push(format!(
        "- 後 (voice/*.wav): **{} LUFS**・ピーク **{} dBTP**・LRA {} LU ({})",
        num(loud.after.i),
        num(loud.after.tp),
        num(loud.after.lra),
        if loud.kind == "linear" {
            "一定の利得 (linear)".to_string()
        } else {
            format!("{}: 上げるとピークが目標を超えるので、loudnorm がゆっくり利得を動かして抑えた", loud.kind)
        }
    ));
    if loud.length_fixed != 0 {
        rep.push(format!("- loudnorm の後の全体の長さが {} サンプル違ったので、後ろを詰めるか足して元の長さにした", loud.length_fixed));
    }
    rep.extend(["- VOICEVOX が出したままの WAV は `voice/raw/` (使い直し用)", ""].map(String::from));
    rep.extend(["## 声の無音の具合 (10ms ごと・-40dBFS より下を無音。voice/raw で測った)", ""].map(String::from));
    let mn = |f: &dyn Fn(&Clip) -> f64| clips.iter().map(f).fold(f64::INFINITY, f64::min);
    let mx = |f: &dyn Fn(&Clip) -> f64| clips.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    rep.push(format!(
        "- 頭の無音 {}〜{} 秒・お尻 {}〜{} 秒・文の中のいちばん長い無音 {} 秒・ピーク {} dBFS",
        fixed(mn(&|c| c.sil.lead_sec), 2),
        fixed(mx(&|c| c.sil.lead_sec), 2),
        fixed(mn(&|c| c.sil.trail_sec), 2),
        fixed(mx(&|c| c.sil.trail_sec), 2),
        fixed(mx(&|c| c.sil.longest_gap_sec), 2),
        fixed(mx(&|c| c.sil.peak_db), 1)
    ));
    let odd: Vec<&Clip> = clips.iter().filter(|c| c.sil.all_silent || c.sil.lead_sec > 0.3 || c.sil.trail_sec > 0.3 || c.sil.longest_gap_sec > 1.2 || c.sil.peak_db > -0.5).collect();
    if odd.is_empty() {
        rep.push("- 目立つもの (無音だけ・頭やお尻が 0.3 秒超・中に 1.2 秒超の無音・割れ) は無い".into());
    } else {
        rep.extend(
            odd.iter()
                .map(|c| format!("- 目立つもの: {} 頭 {} / お尻 {} / 中 {} 秒・ピーク {} dB", c.name, num(c.sil.lead_sec), num(c.sil.trail_sec), num(c.sil.longest_gap_sec), fixed(c.sil.peak_db, 1))),
        );
    }
    rep.push(String::new());
    rep.extend(["## アクセント", ""].map(String::from));
    rep.push(format!("- {accent_note}"));
    if kansai_v.is_some() {
        rep.push("- 型を直したら: `<作品>/NN/kansai.tsv` の「型」の列を直して `./run.sh edit NN` (型の変わった文だけ作り直す)".into());
        if standard_kept.is_empty() {
            rep.push("- 標準語のままにした文は無い".into());
        } else {
            rep.push(
                "- 標準語のままにした文 (TSV の句と VOICEVOX の句が合わない。台本の文が変わったときなど。TSV のその文の行を直す。draft.ps1 は TSV を全部上書きするので、型を直したあとは流さない):"
                    .into(),
            );
            rep.extend(standard_kept.iter().map(|(n, w)| format!("  - {}: {w}", n.replace(".wav", ""))));
        }
        if !tamed_all.is_empty() {
            rep.push("- 数の前に溜めを入れた句 (数は台本の表記から探した):".into());
            rep.extend(tamed_all.iter().map(|(n, w)| format!("  - {}: {w}", n.replace(".wav", ""))));
        }
        if !kansai_differs.is_empty() {
            rep.push("- 読みを直したので TSV の `かな` と違うが、句と拍の数が同じなので TSV の型のまま関西にした文 (TSV は上書きしない。型が新しい読みに合うか耳で確かめる):".into());
            rep.extend(kansai_differs.iter().map(|(n, w)| format!("  - {}: {w}", n.replace(".wav", ""))));
        }
    }
    rep.push(String::new());
    // 小数の読みの規則が当たった数 (持ち主「2.6L も『にてん』って聞こえる」、2026-11-23)
    rep.extend(["## 小数の読み (小数点の前の 1 桁と、小数点のあとの 2・5 を伸ばす。字幕は表記のまま)", ""].map(String::from));
    if decimal_log.is_empty() {
        rep.push("- 当たった数は無い".into());
    }
    rep.extend(decimal_log.iter().map(|d| format!("- {d}")));
    rep.push(String::new());
    // 読みの割れる語 (持ち主の指摘「通っています」が「かよっています」、2026-11-23)。読みを人が見比べる一覧
    let split_words = ["通", "行っ", "下", "上", "方", "何", "後", "分", "間", "来", "開", "外", "生", "前", "大"];
    rep.extend(["## 読みの割れる語 (通・行っ・下・上・方・何・後・分・間・来・開・外・生・前・大。VOICEVOX の読みと見比べる)", "", "| 声 | 語 | 読み |", "|---|---|---|"].map(String::from));
    for c in &clips {
        let a: Vec<char> = c.text.chars().collect();
        let mut found: Vec<String> = Vec::new();
        for w in split_words {
            let wc: Vec<char> = w.chars().collect();
            for i in 0..a.len() {
                if a[i..].starts_with(&wc) {
                    let (s0, s1) = (i.saturating_sub(2), (i + wc.len() + 3).min(a.len()));
                    found.push(a[s0..s1].iter().collect());
                }
            }
        }
        if !found.is_empty() {
            rep.push(format!("| {} | {} | {} |", c.name.replace(".wav", ""), found.join("・"), plain_kana(&c.kana)));
        }
    }
    rep.push(String::new());
    rep.extend(["## 読み (VOICEVOX が読んだ仮名。アクセントの印は東京式のまま外した)", "", "| 声 | 秒 | 台本の文 | 読ませた文 (置き換えのあと) | 読み |", "|---|---|---|---|---|"].map(String::from));
    for c in &clips {
        rep.push(format!("| {} | {} | {} | {} | {} |", c.name.replace(".wav", ""), fixed(c.sec, 2), c.text, if c.speak == c.text { "〃" } else { &c.speak }, plain_kana(&c.kana)));
    }
    write(out_dir.join("readings.md"), rep.join("\n") + "\n")?;

    // ---- 台本の概要欄のチャプターに、実際の時刻を書き戻す (「m:ss 章の題」だけの行。ほかは触らない) ----
    // 書き戻す直前に台本を読み直す (edit の間に台本を直すと、始めに読んだ古い中身で上書きして直しが消えていた。2026-11-28)
    let md = fs::read_to_string(&script_path).unwrap_or(md);
    let mut new_md = md.clone();
    let mut chapter_changed = 0;
    for x in &times {
        if let Some(c) = &sc.scenes[x.scene].chapter {
            let st = sec(x.start);
            let stamp = format!("{}:{}", num((st / 60.0).floor()), pad(num((st % 60.0).floor()), 2, '0'));
            let line_re = regex::Regex::new(&format!(r"(?m)^[0-9]+:[0-9]{{2}} {}(\r?)$", regex::escape(&c.title))).unwrap();
            let replaced = line_re.replace_all(&new_md, |m: &regex::Captures| format!("{stamp} {}{}", c.title, &m[1])).into_owned();
            if replaced != new_md {
                chapter_changed += 1;
                new_md = replaced;
            }
        }
    }
    // 台本の担当が書き直している間など、書き戻したくないときは NO_CHAPTER_WRITE=1 を付けて流す
    if new_md != md && std::env::var("NO_CHAPTER_WRITE").is_err() {
        fs::write(&script_path, &new_md)?;
        println!("台本の概要欄のチャプター: {chapter_changed} 章の時刻を書き戻した ({script_name})");
    }

    println!(
        "長さ {} (見積もり {})・字幕 {} 枚 (注意 {})・素材 {}",
        mmss(sec(total)),
        mmss(est_total),
        subs_v.len(),
        sub_issues.len(),
        if missing.is_empty() { "すべてある".to_string() } else { format!("無い {}", missing.len()) }
    );
    println!("→ {}/ (timeline.fcpxml・subtitles/・subtitles.srt・voice/・pictures/・readings.md・script.json)", host_path(&out_dir)?);
    if !missing.is_empty() {
        std::process::exit(1);
    }
    Ok(tl)
}

#[cfg(test)]
mod tests {
    #[test]
    fn decode_uri_all_escapes() {
        assert_eq!(super::decode_uri("a%20b%23c%3Fd%E5%86%99"), "a b#c?d写");
        assert_eq!(super::decode_uri("100%"), "100%");
        assert_eq!(super::decode_uri("%zz%e"), "%zz%e");
    }

    #[test]
    fn strip_jpeg_ext_any_case() {
        assert_eq!(super::strip_jpeg_ext("a.JPEG"), "a");
        assert_eq!(super::strip_jpeg_ext("a.Jpg"), "a");
        assert_eq!(super::strip_jpeg_ext("a.png"), "a.png");
        assert_eq!(super::strip_jpeg_ext("写"), "写");
    }
}
