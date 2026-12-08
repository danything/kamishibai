//! 効果音 (台本の「音」の列のものだけ。2026-11-23 の決め: 小さく控えめに)。
//! 音源は使わずコードで作る (AI の生成も録音も使わない)。声の基準 (-16 LUFS) より約 18 dB 下・0.3 秒以下・動きが止まる所で鳴らす
use std::path::{Path, PathBuf};

use super::voicevox::{SAMPLE_RATE, pcm_wav};
use crate::err::Result;

/// 形: flip (札・ナンバーがめくれる: 短い紙の音)・thud (座席・ブロックが置かれる / 外れる: 低い短い音)・click (仕切りが立つ・チェック: 短い音)
#[cfg(test)]
fn kinds() -> &'static [&'static str] {
    &["flip", "thud", "click", "paper"]
}

/// 決まった種の小さな乱数 (毎回同じ音になるように)
fn noise(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 20001) as f64 / 10000.0 - 1.0
}

/// 音の波 (-1..1)。長さは 0.3 秒以下
pub fn synth(kind: &str) -> Vec<f64> {
    let rate = SAMPLE_RATE as f64;
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let (len, f): (f64, Box<dyn Fn(f64, f64) -> f64>) = match kind {
        // 書類・通達の枠が出るときの紙の音 (2026-11-28): 高域通過のノイズを 2 回 (紙を置いて少し滑らせる)、0.28 秒
        "paper" => (0.28, Box::new(|t, n| n * ((-t / 0.05).exp() * (t / 0.01).min(1.0) + 0.5 * (-(t - 0.09).max(0.0) / 0.06).exp() * if t > 0.09 { 1.0 } else { 0.0 }))),
        // 紙の音: 高めのノイズを 1 次の高域通過で、立ち上がり 5ms・0.12 秒
        "flip" => (0.12, Box::new(|t, n| n * (-t / 0.03).exp() * (t / 0.005).min(1.0))),
        // 低い音: 95Hz から下がるサイン + 少しのノイズ、0.25 秒
        "thud" => (0.25, Box::new(|t, n| ((2.0 * std::f64::consts::PI * (95.0 - 100.0 * t) * t).sin() * 0.9 + n * 0.1) * (-t / 0.06).exp() * (t / 0.004).min(1.0))),
        // 短い音: 1.4kHz のサイン、0.06 秒
        _ => (0.06, Box::new(|t, _| (2.0 * std::f64::consts::PI * 1400.0 * t).sin() * (-t / 0.012).exp() * (t / 0.002).min(1.0))),
    };
    let n = (len * rate) as usize;
    let mut prev = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            let raw = noise(&mut seed);
            // 紙の音だけ高域通過 (前の値との差)
            let nz = if kind == "flip" || kind == "paper" {
                let d = raw - prev;
                prev = raw;
                d * 0.5
            } else {
                raw
            };
            f(t, nz)
        })
        .collect()
}

/// 効果音の WAV を書く (ピーク -24 dBFS。声の基準 -16 LUFS の声のピークはおよそ -2〜-4 dBFS なので、約 18〜20 dB 下)。(ファイル, サンプル数)
pub fn write(dir: &Path, kind: &str) -> Result<(PathBuf, usize)> {
    std::fs::create_dir_all(dir)?;
    let f = dir.join(format!("sfx-{kind}.wav"));
    let w = synth(kind);
    let peak = w.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-9);
    let gain = 10f64.powf(-24.0 / 20.0) / peak;
    let pcm: Vec<i16> = w.iter().map(|v| (v * gain * 32767.0) as i16).collect();
    std::fs::write(&f, pcm_wav(&pcm, SAMPLE_RATE))?;
    Ok((f, pcm.len()))
}

/// ごく薄い環境音 (検査場・ガレージの場面。2026-11-28、持ち主の決定): 低い帯のノイズ (部屋の空気の音) を、場面の長さだけ。
/// 声の基準 (-16 LUFS) より約 30 dB 下 (ピーク -40 dBFS 前後)。頭と終わりは 0.8 秒で出入りする。音源は使わずコードで作る
pub fn write_room(dir: &Path, name: &str, sec: f64) -> Result<(PathBuf, usize)> {
    std::fs::create_dir_all(dir)?;
    let f = dir.join(format!("room-{name}.wav"));
    let rate = SAMPLE_RATE as f64;
    let n = (sec.max(0.1) * rate) as usize;
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    // 2 段の低域通過 (約 300Hz) でこもった空気の音にし、ゆっくり揺らす
    let k = 1.0 - (-2.0 * std::f64::consts::PI * 300.0 / rate).exp();
    let (mut a, mut b) = (0.0, 0.0);
    let w: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            a += k * (noise(&mut seed) - a);
            b += k * (a - b);
            let env = (t / 0.8).min(1.0) * ((sec - t) / 0.8).clamp(0.0, 1.0);
            b * env * (1.0 + 0.15 * (2.0 * std::f64::consts::PI * 0.2 * t).sin())
        })
        .collect();
    let peak = w.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-9);
    let gain = 10f64.powf(-40.0 / 20.0) / peak;
    let pcm: Vec<i16> = w.iter().map(|v| (v * gain * 32767.0) as i16).collect();
    std::fs::write(&f, pcm_wav(&pcm, SAMPLE_RATE))?;
    Ok((f, pcm.len()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn short() {
        for k in super::kinds() {
            let w = super::synth(k);
            assert!(!w.is_empty() && w.len() as f64 / super::SAMPLE_RATE as f64 <= 0.3, "{k}");
        }
    }
}
