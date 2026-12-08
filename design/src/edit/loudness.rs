//! 声の大きさをそろえる: 全部の文を 1 本につなぎ、ffmpeg の loudnorm を 2 パスで掛けて、文ごとに切り戻す。
//! 1 文ずつ掛けると、文ごとに大きさが変わる (短い文ほど測り方がぶれる) ので、動画 1 本を 1 つの番組として測る。
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::voicevox::{pcm_wav, read_wav_file, SAMPLE_RATE};
use crate::err::{bail, Ctx, Result};
use crate::js::{fixed, num};
use crate::tokens::tokens;

#[derive(Clone, Copy, Debug)]
pub struct Loud {
    pub i: f64,
    pub tp: f64,
    pub lra: f64,
    pub thresh: f64,
}

pub struct LoudResult {
    pub before: Loud,
    pub after: Loud,
    pub kind: String,
    pub target: (f64, f64, f64),
    pub length_fixed: i64,
}

fn target() -> (f64, f64, f64) {
    let a = &tokens().audio;
    (a.voice_short_term_lufs, a.voice_true_peak_dbtp, a.voice_lra)
}

pub fn ffmpeg(args: &[&str]) -> Result<String> {
    let out = Command::new("ffmpeg")
        .args(["-hide_banner", "-nostats", "-y"])
        .args(args)
        .output()
        .ctx(|| "ffmpeg を起こせない (run.sh の kamishibai のイメージで動かす)".into())?;
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    if !out.status.success() {
        bail!("ffmpeg {}\n{}", args.join(" "), tail(&err, 2000));
    }
    Ok(err)
}

/// 文字列の後ろの n 字 (UTF-8 の途中で切らない)
fn tail(s: &str, n: usize) -> &str {
    s.char_indices().rev().nth(n.saturating_sub(1)).map_or(s, |(i, _)| &s[i..])
}

/// loudnorm の print_format=json を読む (stderr の最後の {...})
fn last_json(err: &str) -> Result<serde_json::Map<String, serde_json::Value>> {
    let re = Regex::new(r#"\{[^{}]*"input_i"[^{}]*\}"#).unwrap();
    let Some(m) = re.find_iter(err).last() else { bail!("loudnorm の結果が読めない:\n{}", tail(err, 1000)) };
    let v: serde_json::Value = serde_json::from_str(m.as_str())?;
    Ok(v.as_object().cloned().unwrap_or_default())
}

fn field(j: &serde_json::Map<String, serde_json::Value>, k: &str) -> f64 {
    j.get(k).and_then(|v| v.as_str()).and_then(|s| s.trim().parse().ok()).unwrap_or(f64::NAN)
}

pub fn measure(file: &Path) -> Result<Loud> {
    let (i, tp, lra) = target();
    let af = format!("loudnorm=I={}:TP={}:LRA={}:print_format=json", num(i), num(tp), num(lra));
    let j = last_json(&ffmpeg(&["-i", &file.to_string_lossy(), "-af", &af, "-f", "null", "-"])?)?;
    Ok(Loud { i: field(&j, "input_i"), tp: field(&j, "input_tp"), lra: field(&j, "input_lra"), thresh: field(&j, "input_thresh") })
}

/// raw の WAV (48kHz・モノラル) を順につないで 2 パスの loudnorm を掛け、outs に書く。
/// 文の長さ (サンプル数) は変えない。work は一時のファイルの置き場
pub fn normalize(raws: &[PathBuf], outs: &[PathBuf], work: &Path) -> Result<LoudResult> {
    let pcms: Vec<Vec<i16>> = raws.iter().map(|f| read_wav_file(f).map(|w| w.pcm)).collect::<Result<_>>()?;
    let total: usize = pcms.iter().map(|p| p.len()).sum();
    let all: Vec<i16> = pcms.concat();
    let in_file = work.join("voice-all.wav");
    let out_file = work.join("voice-all-norm.wav");
    std::fs::write(&in_file, pcm_wav(&all, SAMPLE_RATE))?;

    // 1 パス目: 測る
    let (ti, ttp, tlra) = target();
    let before = measure(&in_file)?;
    // 2 パス目: 測った値を渡す。上げてもピークが TP を超えなければ一定の利得 (linear)、超えるなら loudnorm がゆっくり利得を動かしてピークを抑える (dynamic)
    let pass2 = |aim: f64| -> Result<(serde_json::Map<String, serde_json::Value>, Loud)> {
        let af = format!(
            "loudnorm=I={}:TP={}:LRA={}:measured_I={}:measured_TP={}:measured_LRA={}:measured_thresh={}:linear=true:print_format=json,aresample={SAMPLE_RATE}",
            fixed(aim, 2),
            num(ttp),
            num(tlra),
            num(before.i),
            num(before.tp),
            num(before.lra),
            num(before.thresh)
        );
        let rate = SAMPLE_RATE.to_string();
        let j = last_json(&ffmpeg(&["-i", &in_file.to_string_lossy(), "-af", &af, "-ar", &rate, "-ac", "1", "-c:a", "pcm_s16le", &out_file.to_string_lossy()])?)?;
        Ok((j, measure(&out_file)?))
    };
    let (mut j, mut after) = pass2(ti)?;
    // dynamic のときは目標より少し小さく出やすい。0.3 LU より外れたら、差の分だけ目標をずらして 1 回だけ掛け直す
    if (after.i - ti).abs() > 0.3 {
        (j, after) = pass2(ti + (ti - after.i))?;
    }

    // 切り戻す (loudnorm は 192kHz で処理して戻すので、全体の長さが数サンプルずれたら後ろを詰めるか足す)
    let norm = read_wav_file(&out_file)?.pcm;
    let mut fixed_pcm = vec![0i16; total];
    let n = total.min(norm.len());
    fixed_pcm[..n].copy_from_slice(&norm[..n]);
    let mut o = 0;
    for (k, p) in pcms.iter().enumerate() {
        std::fs::write(&outs[k], pcm_wav(&fixed_pcm[o..o + p.len()], SAMPLE_RATE)).ctx(|| format!("{} に書けない", outs[k].display()))?;
        o += p.len();
    }
    for f in [&in_file, &out_file] {
        let _ = std::fs::remove_file(f);
    }
    Ok(LoudResult {
        before,
        after,
        kind: j.get("normalization_type").and_then(|v| v.as_str()).unwrap_or("?").to_string(),
        target: (ti, ttp, tlra),
        length_fixed: norm.len() as i64 - total as i64,
    })
}
