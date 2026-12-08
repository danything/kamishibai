//! 書き出した MP4 のチラつきを、コマごとに調べて拾う (2026-11-28、持ち主「アニメーションが一瞬表示された後に消えるカットが何回かある、バグ？」)。
//!   design flicker 01 [--file …] [--max 0.75]   ../delica/build/01/01.mp4 を調べて、build/01/flicker.md と flicker/ (前・中・後の静止画) に書く
//!
//! 見つけ方: ffmpeg で 1 コマずつ 192×108 の白黒に縮めて受け取り、字幕の帯 (下の 30%) を除いた所で比べる。
//! 「出る前のコマ (前)」と「消えたあとのコマ (後)」がほぼ同じなのに、間のコマがどれも前と違う、という短い区間 (max 秒まで) を
//! 「一瞬出て消えたもの」として出す。フェードで出て消える動き・写真の上の札なども拾うので、時刻ごとに目で見て、
//! 道具のバグ・reveal の設定・意図した動きに分ける (render のときは、その時刻に出ていた絵の名前も付ける)
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::edit::timeline::Timeline;
use crate::err::{Ctx, Result};
use crate::js::fixed;

const W: usize = 192;
const H: usize = 108;
/// 字幕の帯 (y がこれより下) は比べない (字幕は文ごとに替わるので)
const SUB_Y: usize = H * 70 / 100;
/// 画素が「違う」とみる差 (0〜255)
const PX: u8 = 20;
/// 前と後が「同じ」とみる違う画素の数 (以下)
const SAME: usize = 4;
/// 間のコマが前と「違う」とみる違う画素の数 (以上)。192×108 で 1 画素 = 10×10 px。札 1 枚 (200×60) で 12 画素ほど
const DIFF: usize = 10;

pub struct Flash {
    /// 出た最初のコマ・消えたあとの最初のコマ
    pub from: i64,
    pub to: i64,
    /// 違った所の箱 (1920×1080 の px)
    pub bbox: (usize, usize, usize, usize),
    /// 間のコマで違った画素の数 (いちばん多いコマ)
    pub pixels: usize,
}

fn diff(a: &[u8], b: &[u8]) -> usize {
    a[..W * SUB_Y].iter().zip(&b[..W * SUB_Y]).filter(|(x, y)| x.abs_diff(**y) > PX).count()
}

fn bbox(a: &[u8], b: &[u8]) -> (usize, usize, usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (W, SUB_Y, 0, 0);
    for y in 0..SUB_Y {
        for x in 0..W {
            if a[y * W + x].abs_diff(b[y * W + x]) > PX {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    let s = 1920 / W;
    (x0 * s, y0 * s, x1.max(x0) * s, y1.max(y0) * s)
}

/// MP4 を調べる。max_len はコマの数 (これより長く出ていたものは数えない)
pub fn scan(mp4: &Path, max_len: usize) -> Result<(Vec<Flash>, i64, f64)> {
    let probe = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=r_frame_rate", "-of", "csv=p=0"])
        .arg(mp4)
        .output()
        .ctx(|| "ffprobe を起こせない".into())?;
    let rate = String::from_utf8_lossy(&probe.stdout).trim().to_string();
    let fps = match rate.split_once('/') {
        Some((a, b)) => a.parse::<f64>().unwrap_or(60.0) / b.parse::<f64>().unwrap_or(1.0),
        None => rate.parse().unwrap_or(60.0),
    };
    let mut child = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-nostats", "-i"])
        .arg(mp4)
        .args(["-an", "-vf", &format!("scale={W}:{H}:flags=area,format=gray"), "-f", "rawvideo", "pipe:1"])
        .stdout(Stdio::piped())
        .spawn()
        .ctx(|| "ffmpeg を起こせない".into())?;
    let mut out = child.stdout.take().ctx(|| "ffmpeg の出口が無い".into())?;
    // 直近の max_len + 2 コマだけ持つ
    let keep = max_len + 2;
    let mut ring: Vec<Vec<u8>> = Vec::with_capacity(keep);
    let mut found: Vec<Flash> = Vec::new();
    let mut n: i64 = 0;
    let mut buf = vec![0u8; W * H];
    loop {
        match out.read_exact(&mut buf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        }
        if ring.len() == keep {
            ring.remove(0);
        }
        ring.push(buf.clone());
        n += 1;
        // いまのコマ (後) を e、L コマ前から出ていたとみる: 前 = e - L - 1
        let e = ring.len() - 1;
        let after = &ring[e];
        for l in 1..=max_len.min(e.saturating_sub(1)) {
            let before = &ring[e - l - 1];
            if diff(before, after) > SAME {
                continue;
            }
            let inside: Vec<usize> = (e - l..e).map(|k| diff(before, &ring[k])).collect();
            if inside.iter().all(|&d| d >= DIFF) {
                // いちばん違うコマで箱を取る
                let (kmax, &px) = inside.iter().enumerate().max_by_key(|x| x.1).unwrap();
                let from = n - 1 - l as i64;
                // 同じものを重ねて数えない (前の区間と重なれば長い方を残す)
                if let Some(last) = found.last_mut()
                    && from < last.to
                {
                    if (n - 1 - from) > (last.to - last.from) {
                        *last = Flash { from, to: n - 1, bbox: bbox(before, &ring[e - l + kmax]), pixels: px };
                    }
                } else {
                    found.push(Flash { from, to: n - 1, bbox: bbox(before, &ring[e - l + kmax]), pixels: px });
                }
                break;
            }
        }
    }
    let st = child.wait()?;
    if !st.success() {
        crate::err::bail!("ffmpeg が失敗した ({st})");
    }
    Ok((found, n, fps))
}

/// 1 コマを PNG に (確かめ用)
fn grab(mp4: &Path, sec: f64, out: &Path) -> Result<()> {
    let st = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &fixed(sec.max(0.0), 3), "-i"])
        .arg(mp4)
        .args(["-frames:v", "1", "-vf", "scale=960:540"])
        .arg(out)
        .status()
        .ctx(|| "ffmpeg を起こせない".into())?;
    if !st.success() {
        crate::err::bail!("ffmpeg が静止画を書けない ({st})");
    }
    Ok(())
}

/// 調べて build/NN/flicker.md に書く。tl があれば、その時刻に出ていた絵 (V2〜V4) の名前を付ける
pub fn report(mp4: &Path, dir: &Path, max_sec: f64, tl: Option<&Timeline>) -> Result<usize> {
    let fps_guess = tl.map(|t| t.fps).unwrap_or(60.0);
    let (found, frames, fps) = scan(mp4, (max_sec * fps_guess).round() as usize)?;
    let shots = dir.join("flicker");
    let _ = std::fs::remove_dir_all(&shots);
    std::fs::create_dir_all(&shots)?;
    let mut rep = vec![
        format!("# チラつきの候補 ({})", mp4.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        String::new(),
        format!(
            "- 調べたコマ {frames} ({} 秒)。{} 秒より短く出て、出る前と同じ絵に戻ったもの (字幕の帯は除く): **{} か所**",
            fixed(frames as f64 / fps, 1),
            fixed(max_sec, 2),
            found.len()
        ),
        "- 静止画は flicker/ (NNN-a = 出る前・NNN-b = 出ている間・NNN-c = 消えたあと。960×540)".into(),
        String::new(),
        "| # | 時刻 (秒) | 長さ (秒) | 箱 (x0,y0)-(x1,y1) | 違った画素 | その時に出ていた絵 |".into(),
        "|---|---|---|---|---|---|".into(),
    ];
    for (i, f) in found.iter().enumerate() {
        let (a, b) = (f.from as f64 / fps, f.to as f64 / fps);
        let mid = (a + b) / 2.0;
        grab(mp4, a - 1.0 / fps, &shots.join(format!("{:03}-a.png", i + 1)))?;
        grab(mp4, mid, &shots.join(format!("{:03}-b.png", i + 1)))?;
        grab(mp4, b + 1.0 / fps, &shots.join(format!("{:03}-c.png", i + 1)))?;
        let names = tl
            .map(|t| {
                let fr = (mid * t.fps).round() as i64;
                let mut v: Vec<String> = t
                    .stills
                    .iter()
                    .filter(|s| s.track != crate::edit::timeline::Track::Subtitle && s.start <= fr && fr < s.start + s.dur)
                    .map(|s| format!("{} ({}〜{})", s.name, fixed(s.start as f64 / t.fps, 2), fixed((s.start + s.dur) as f64 / t.fps, 2)))
                    .collect();
                v.dedup();
                v.join("・")
            })
            .unwrap_or_else(|| "—".into());
        rep.push(format!(
            "| {} | {} | {} | ({},{})-({},{}) | {} | {} |",
            i + 1,
            fixed(a, 2),
            fixed(b - a, 2),
            f.bbox.0,
            f.bbox.1,
            f.bbox.2,
            f.bbox.3,
            f.pixels,
            names
        ));
    }
    std::fs::write(dir.join("flicker.md"), rep.join("\n") + "\n")?;
    println!("チラつきの候補: {} か所 ({})", found.len(), dir.join("flicker.md").display());
    Ok(found.len())
}

#[cfg(test)]
mod tests {
    #[test]
    fn diff_counts_only_above_band() {
        let a = vec![0u8; super::W * super::H];
        let mut b = a.clone();
        // 字幕の帯の中は数えない
        b[super::W * (super::H - 1)] = 255;
        assert_eq!(super::diff(&a, &b), 0);
        b[0] = 255;
        assert_eq!(super::diff(&a, &b), 1);
    }
}
