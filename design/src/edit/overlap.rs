//! 字幕の板と図の重なりの確かめ (2026-11-28、字幕を 48 → 58px にしたとき)。
//! 字幕の PNG の描いた所の箱 (板) の中に、同じ時刻に出ている図 (写真でない部品) の描いた画素がいくつあるかを数える。
//! 写真と、板の中がほぼ埋まる絵 (暗い場面の地など) は数えない
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use resvg::tiny_skia::Pixmap;

use super::timeline::{Still, Track};

/// 1 つの重なり: (字幕の頭のコマ, 図のファイルの名前, 重なった画素の数)
pub struct Hit {
    pub frame: i64,
    pub pic: String,
    pub pixels: usize,
}

/// y0 より下の行の、描いた画素の印 (1 行を 64 画素ずつの u64 に詰める。部品の PNG が多いので、覚えておく量を小さくする)
fn opaque_rows(pm: &Pixmap, y0: usize) -> Vec<Vec<u64>> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let d = pm.data();
    (y0.min(h)..h)
        .map(|y| {
            let mut row = vec![0u64; w.div_ceil(64)];
            for x in 0..w {
                if d[(y * w + x) * 4 + 3] > 40 {
                    row[x / 64] |= 1 << (x % 64);
                }
            }
            row
        })
        .collect()
}

pub fn check(stills: &[Still], from_y: f64) -> Vec<Hit> {
    let y0 = from_y.max(0.0) as usize;
    let mut masks: HashMap<PathBuf, Option<Vec<Vec<u64>>>> = HashMap::new();
    let mut out = Vec::new();
    let is_photo = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("photo-"));
    for s in stills.iter().filter(|s| s.track == Track::Subtitle) {
        let Some(bx) = super::pictures::content_box(&s.file) else { continue };
        let (sx0, sy0, sx1, sy1) = bx;
        for p in stills.iter().filter(|p| p.track == Track::Picture && p.start < s.start + s.dur && p.start + p.dur > s.start && !is_photo(&p.file)) {
            let m = masks.entry(p.file.clone()).or_insert_with(|| Pixmap::load_png(&p.file).ok().map(|pm| opaque_rows(&pm, y0)));
            let Some(m) = m else { continue };
            let (mut n, mut all) = (0usize, 0usize);
            for y in (sy0 as usize).max(y0)..(sy1 as usize) {
                let Some(row) = m.get(y - y0) else { break };
                for x in (sx0 as usize)..(sx1 as usize).min(row.len() * 64) {
                    all += 1;
                    if row[x / 64] >> (x % 64) & 1 == 1 {
                        n += 1;
                    }
                }
            }
            // 板の中がほぼ埋まる絵 (暗い場面の地・全面の背景) は重なりと数えない
            if n > 0 && (n as f64) < all as f64 * 0.9 {
                out.push(Hit { frame: s.start, pic: p.file.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default(), pixels: n });
            }
        }
    }
    out
}
