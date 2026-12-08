//! BGM をコードで作る (著作権の心配が無いように、外から落とさない)。静かなパッドと、低く短い拍の音。
//! - 曲は 2〜3 つ (章の切れ目で替える)。速さはどの曲も同じ (拍の格子がそろう)
//! - パッド: 和音の音をサイン波 (少しずらした 2 本 + 弱い 2 倍音) で鳴らし、2 小節ごとに 1 拍かけて次の和音へ移る
//! - 拍の音: 1・3 拍目に低いキック (110→50Hz を 0.12 秒で下げるサイン)、裏拍にごく小さなハイハット (雑音の差分)、1・3 拍目にベース
//! - **流すのは要所だけ** (持ち主「海外系の YouTube って、あまり BGM を多用しなくない？」、2026-11-23): play の区間
//!   (章のカードの前後・絵が主の場面・まとめとエンド) だけで鳴らし、1.5 秒でゆっくり入って、ゆっくり抜ける。ほかは声だけ
//! - 大きさ: 作ったあと ffmpeg で測り、声のない所 (開いた所) が tokens の audio.music の目安 (声の基準 −8dB) になるように合わせる。
//!   声のある所は underVoiceDb まで下げ (ダッキング)。切り替えは rampSec (0.3 秒) でなめらかに
//! - 場面 0 (ダイジェスト): 無し (none) か、速い曲 (fast。同じ音色で BPM 130〜140、拍をはっきり)。fast は声の下で浅く (−4dB) 下げ、場面 1 に入ったら抜ける
//! - スマッシュカット: 止める (Stop) は切った瞬間に 10ms で 0 に、戻すのは声が戻る所から 0.2 秒。下げる (Low −20dB・Soft −6dB) も同じ形
use std::f64::consts::PI;
use std::path::Path;

use super::script::SmashBgm;
use super::voicevox::{SAMPLE_RATE, pcm_wav};
use crate::err::Result;

/// 曲 (和音の根の MIDI の番号と、和音の形)
struct Song {
    chords: [(i32, &'static [i32]); 4],
}

const MAJ7: &[i32] = &[0, 4, 7, 11];
const MIN7: &[i32] = &[0, 3, 7, 10];
const SIX: &[i32] = &[0, 4, 7, 9];
const SUS: &[i32] = &[0, 5, 7, 10];

const SONGS: [Song; 5] = [
    // C△7 → Am7 → F△7 → G6
    Song { chords: [(48, MAJ7), (45, MIN7), (41, MAJ7), (43, SIX)] },
    // Dm7 → B♭△7 → F△7 → C7sus4
    Song { chords: [(50, MIN7), (46, MAJ7), (41, MAJ7), (48, SUS)] },
    // E♭△7 → Cm7 → A♭△7 → B♭6
    Song { chords: [(51, MAJ7), (48, MIN7), (44, MAJ7), (46, SIX)] },
    // 2026-11-28: 章ごとに曲を替える (持ち主の決定) ので 2 つ足した。G△7 → Em7 → C△7 → D6
    Song { chords: [(43, MAJ7), (40, MIN7), (48, MAJ7), (50, SIX)] },
    // Am7 → F△7 → Dm7 → E7sus4
    Song { chords: [(45, MIN7), (41, MAJ7), (50, MIN7), (52, SUS)] },
];

/// 曲の数 (章ごとに順に使う)
pub fn song_count() -> usize {
    SONGS.len()
}

fn hz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

/// 音量の決まり (tokens.json の audio.music)
pub struct Levels {
    /// 開いた所の目安 (LUFS)
    pub open_lufs: f64,
    /// 声のある所 (開いた所からの dB。負)
    pub duck_db: f64,
    /// 場面 0 (開いた所からの dB)
    pub digest_db: f64,
    /// 場面 0 の声の下 (場面 0 の大きさからの dB。負。本編より浅く)
    pub digest_duck_db: f64,
    pub ramp_sec: f64,
    /// 説明の章に薄く敷く所の声の下 (開いた所からの dB。負。2026-11-28)
    pub bed_duck_db: f64,
    pub back_sec: f64,
    /// 要所の区間に入る・抜けるのにかける秒
    pub fade_sec: f64,
}

/// スマッシュカットの区間 (秒): 切った所・声が戻る所・扱い
pub struct Hole {
    pub from: f64,
    pub to: f64,
    pub how: SmashBgm,
}

/// 場面 0 の BGM
pub struct DigestBgm {
    /// 場面 0 の区間 (秒)
    pub span: (f64, f64),
    /// None = 鳴らさない・Some(BPM) = 速い曲
    pub fast_bpm: Option<f64>,
    /// 場面 0 の中の声の区間 (秒)
    pub voice: Vec<(f64, f64)>,
}

/// 曲を合成する (利得をかける前)。strong なら拍をはっきり (キックを毎拍・ハイハットを大きく)
fn synth(total: f64, bpm: f64, songs: &[(f64, usize)], strong: bool) -> Vec<f64> {
    let rate = SAMPLE_RATE as f64;
    let n = (total * rate) as usize;
    let beat = 60.0 / bpm;
    let mut buf = vec![0f64; n];
    let chord_len = beat * 8.0;
    let song_at = |t: f64| songs.iter().rev().find(|s| s.0 <= t).map(|s| s.1).unwrap_or(0).min(SONGS.len() - 1);
    // 曲の替わり目は 2 秒で重ねる
    let xf = 2.0;
    // 発振器ごとの位相 (曲 × 和音 × 音 × ずらし。和音が替わっても位相が飛ばないように、和音ごとに別に持つ)
    let mut phase = vec![0f64; SONGS.len() * 4 * 8];
    let step: Vec<f64> = (0..SONGS.len() * 4 * 8)
        .map(|k| {
            let (sg, c, iv, d) = (k / 32, (k / 8) % 4, (k / 2) % 4, k % 2);
            let (root, shape) = SONGS[sg].chords[c];
            let f = hz((root + 12 + shape[iv.min(shape.len() - 1)]) as f64) * (1.0 + if d == 0 { -0.0017 } else { 0.0017 });
            2.0 * PI * f / rate
        })
        .collect();
    for (i, out) in buf.iter_mut().enumerate() {
        let t = i as f64 / rate;
        let ci = ((t / chord_len).floor() as usize) % 4;
        let within = t % chord_len;
        // 和音の移り (1 拍かけて前の和音から)
        let mix = (within / beat).min(1.0);
        let prev = (ci + 3) % 4;
        let cur_song = song_at(t);
        let prev_song = song_at(t - xf);
        let song_mix = songs.iter().rev().find(|s| s.0 <= t).map(|s| ((t - s.0) / xf).clamp(0.0, 1.0)).unwrap_or(1.0);
        let mut v = 0.0;
        let pair = if prev_song == cur_song { [(cur_song, 1.0), (cur_song, 0.0)] } else { [(cur_song, song_mix), (prev_song, 1.0 - song_mix)] };
        for (sg, sw) in pair {
            if sw <= 0.0 {
                continue;
            }
            for (c, cw) in [(ci, mix), (prev, 1.0 - mix)] {
                let w = sw * (0.5 - 0.5 * (PI * cw).cos());
                if w <= 0.0 {
                    continue;
                }
                for j in 0..8 {
                    let k = sg * 32 + c * 8 + j;
                    phase[k] += step[k];
                    let ph = phase[k];
                    v += w * (ph.sin() + 0.15 * (2.0 * ph).sin()) * 0.05;
                }
            }
        }
        *out = v;
    }
    // ---- 拍の音 ----
    let mut seed: u32 = 12345;
    let mut noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f64 / (1u32 << 24) as f64 * 2.0 - 1.0
    };
    let beats = (total / beat) as usize + 1;
    for b in 0..beats {
        let t0 = b as f64 * beat;
        let i0 = (t0 * rate) as usize;
        if strong || b % 2 == 0 {
            let ci = ((t0 / chord_len).floor() as usize) % 4;
            let (root, _) = SONGS[song_at(t0)].chords[ci];
            let fb = hz((root - 12) as f64);
            let (mut pk, mut pb) = (0.0, 0.0);
            let kick = if strong { 0.42 } else { 0.30 };
            for k in 0..(rate * 0.9) as usize {
                let i = i0 + k;
                if i >= n {
                    break;
                }
                let t = k as f64 / rate;
                let fk = 50.0 + 60.0 * (-t / 0.04).exp();
                pk += 2.0 * PI * fk / rate;
                pb += 2.0 * PI * fb / rate;
                let attack = (t / 0.01).min(1.0);
                buf[i] += kick * attack * (-t / 0.09).exp() * pk.sin() + 0.16 * attack * (-t / 0.5).exp() * pb.sin();
            }
        }
        // 裏拍のハイハット (8 分の裏)
        let ih = ((t0 + beat / 2.0) * rate) as usize;
        let mut last = 0.0;
        let hat = if strong { 0.06 } else { 0.025 };
        for k in 0..(rate * 0.05) as usize {
            let i = ih + k;
            if i >= n {
                break;
            }
            let x = noise();
            let hp = x - last;
            last = x;
            buf[i] += hat * (-(k as f64 / rate) / 0.012).exp() * hp;
        }
    }
    buf
}

/// 利得を合わせて、開いた所 (利得 0dB) が target LUFS になる係数を返す
fn calibrate(buf: &[f64], target: f64, tmp: &Path) -> Result<(f64, f64)> {
    let peak = buf.iter().fold(0f64, |a, v| a.max(v.abs())).max(1e-6);
    let pre = 0.5 / peak;
    std::fs::write(tmp, pcm_wav(&buf.iter().map(|v| (v * pre * 32767.0) as i16).collect::<Vec<_>>(), SAMPLE_RATE))?;
    let measured = super::loudness::measure(tmp)?.i;
    let _ = std::fs::remove_file(tmp);
    let gain_db = target - measured;
    Ok((pre * 10f64.powf(gain_db / 20.0), gain_db))
}

/// 10ms ごとの値を、幅 sec の移動平均でなめらかにする
fn smooth(v: &[f64], sec: f64) -> Vec<f64> {
    let half = ((sec / 0.01) / 2.0) as usize;
    let n = v.len();
    let mut pre = vec![0.0; n + 1];
    for i in 0..n {
        pre[i + 1] = pre[i] + v[i];
    }
    (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(half), (i + half + 1).min(n));
            (pre[b] - pre[a]) / (b - a) as f64
        })
        .collect()
}

/// BGM を作って書く。songs は (始まりの秒, 曲の番号) を時刻の順に。voice は声の聞こえる区間 (秒)。play は BGM を流す区間 (秒)。
/// 返すのは (開いた所に合わせた利得 dB, 作ったあとの LUFS。鳴っていない所も数えるので低く出る)
#[allow(clippy::too_many_arguments)]
pub fn write_bgm(
    file: &Path,
    total: f64,
    bpm: f64,
    songs: &[(f64, usize)],
    voice: &[(f64, f64)],
    play: &[(f64, f64)],
    bed: &[(f64, f64)],
    digest: Option<&DigestBgm>,
    holes: &[Hole],
    lv: &Levels,
) -> Result<(f64, f64)> {
    let rate = SAMPLE_RATE as f64;
    let n = (total * rate) as usize;
    let buf = synth(total, bpm, songs, false);
    let (base, gain_db) = calibrate(&buf, lv.open_lufs, &file.with_extension("raw.wav"))?;
    // ---- 利得の形 (10ms ごと) ----
    let blk = 0.01;
    let nb = (total / blk) as usize + 1;
    let idx = |t: f64| ((t / blk).max(0.0) as usize).min(nb);
    // 声のある所 (1.5 秒より短い隙間はつなぐ。文と文・数字の後の間で上げ下げしない)
    let mut target = vec![0.0f64; nb];
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for &(a, b) in voice {
        match merged.last_mut() {
            Some(m) if a - m.1 < 1.5 => m.1 = m.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    // 説明の章に薄く敷く所 (bed) は、声の下をさらに下げる (声より 22〜24 dB 下)
    let in_bed = |t: f64| bed.iter().any(|&(a, b)| t >= a && t < b);
    for &(a, b) in &merged {
        for (k, x) in target[idx(a)..idx(b + blk)].iter_mut().enumerate() {
            let tt = (idx(a) + k) as f64 * blk;
            *x = if in_bed(tt) { lv.bed_duck_db } else { lv.duck_db };
        }
    }
    let duck = smooth(&target.iter().map(|d| 10f64.powf(d / 20.0)).collect::<Vec<_>>(), lv.ramp_sec);
    // 流す所 (要所だけ)。入りと抜けは fade_sec の移動平均でゆっくり。場面 0 は下の別の扱い
    let mut on = vec![0.0f64; nb];
    for &(a, b) in play.iter().chain(bed) {
        for x in &mut on[idx(a)..idx(b)] {
            *x = 1.0;
        }
    }
    if let Some(d) = digest {
        for x in &mut on[idx(d.span.0)..idx(d.span.1)] {
            *x = 0.0;
        }
    }
    let on = smooth(&on, lv.fade_sec);
    // 場面 0 の速い曲
    let fast: Option<(Vec<f64>, Vec<f64>, usize)> = match digest {
        Some(d) if d.fast_bpm.is_some() => {
            let len = d.span.1 - d.span.0 + 1.0;
            let fbuf = synth(len, d.fast_bpm.unwrap_or(bpm), &[(0.0, 0)], true);
            let (fbase, _) = calibrate(&fbuf, lv.open_lufs + lv.digest_db, &file.with_extension("fast.wav"))?;
            // 声の下は浅く下げ (0.1 秒でなめらかに)、場面 0 の終わりから 0.8 秒で抜ける
            let fnb = (len / blk) as usize + 1;
            let mut ft = vec![1.0f64; fnb];
            for &(a, b) in &d.voice {
                let (a, b) = (((a - d.span.0) / blk).max(0.0) as usize, (((b - d.span.0) / blk) as usize + 1).min(fnb));
                for x in &mut ft[a.min(b)..b] {
                    *x = 10f64.powf(lv.digest_duck_db / 20.0);
                }
            }
            let ft = smooth(&ft, 0.1);
            let s0 = (d.span.0 * rate) as usize;
            Some((fbuf.iter().map(|v| v * fbase).collect(), ft, s0))
        }
        _ => None,
    };
    let mut pcm = vec![0i16; n];
    for (i, out) in pcm.iter_mut().enumerate() {
        let t = i as f64 / rate;
        let bi = ((t / blk) as usize).min(nb - 1);
        let mut g = duck[bi] * on[bi];
        let mut v = buf[i] * base;
        let mut hole_g = 1.0;
        for h in holes {
            let floor = match h.how {
                SmashBgm::Stop => 0.0,
                SmashBgm::Low => 0.1,
                SmashBgm::Soft => 0.5,
            };
            let down = if h.how == SmashBgm::Soft { 0.1 } else { 0.01 };
            hole_g *= if t < h.from {
                1.0
            } else if t < h.from + down {
                1.0 - (1.0 - floor) * (t - h.from) / down
            } else if t < h.to {
                floor
            } else if t < h.to + lv.back_sec {
                floor + (1.0 - floor) * (t - h.to) / lv.back_sec
            } else {
                1.0
            };
        }
        g *= hole_g;
        g *= ((total - t) / 2.0).clamp(0.0, 1.0);
        v *= g;
        if let (Some((fb, ft, s0)), Some(d)) = (&fast, digest)
            && i >= *s0
            && i - s0 < fb.len()
        {
            let k = i - s0;
            let fg = ft[(((k as f64 / rate) / blk) as usize).min(ft.len() - 1)] * (1.0 - ((t - d.span.1) / 0.8).clamp(0.0, 1.0)) * (t / 0.05).min(1.0);
            v += fb[k] * fg;
        }
        *out = (v * 32767.0).clamp(-32767.0, 32767.0) as i16;
    }
    std::fs::write(file, pcm_wav(&pcm, SAMPLE_RATE))?;
    let after = super::loudness::measure(file)?.i;
    Ok((gain_db, after))
}

/// 長さ d 以上で、いちばん近い格子の長さ (声のひと言が切れないように、切り上げ)
pub fn snap_up(d: f64, bpm: f64) -> f64 {
    let grid = 60.0 / bpm / 2.0;
    (d / grid - 1e-9).ceil().max(1.0) * grid
}

#[cfg(test)]
mod tests {
    #[test]
    fn snap() {
        assert!((super::snap_up(1.0, 100.0) - 1.2).abs() < 1e-9);
    }
}
