//! 焼き付ける字幕が、下の絵の上で読めるかを測る。
//! 背景 + V2 の絵を重ねて描き、字幕の字の点 (不透明な所) の下の色と字の色のコントラスト比を 1 点ずつ見る。
//! 字幕の字 (48px 以上) は WCAG の「大きい字」なので 3:1 を下限にし、それを下回る点の割合を返す。
use resvg::tiny_skia::{Pixmap, PixmapPaint, Transform};
use std::path::Path;

use crate::color::{hex_bytes, luminance, luminance_rgb};
use crate::err::{Ctx, Result};
use crate::raster::render;
use crate::tokens::tokens;

pub const MIN_CONTRAST: f64 = 3.0;

/// 字幕の行の範囲 (y0, y1)。塊の下の端 (subtitle.position.bottom) から、字幕の字 (subtitle.size) の行 × maxLines とルビの上まで。
/// 上下に字の半分の余白をとる (60px・2 行・板つきの今は 約 702〜966。板の上の端は 約 745)
fn range() -> (usize, usize) {
    let t = tokens();
    let s = crate::tokens::sub_style();
    let bottom = t.subtitle.position.bottom;
    let top = bottom - s.size * (t.subtitle.max_lines as f64 * s.line_height + t.subtitle.ruby.scale) - s.size * 0.5;
    let y1 = (bottom + s.size * 0.5).min(t.video.height);
    (top.max(0.0).floor() as usize, y1.ceil() as usize)
}

fn size() -> (usize, usize) {
    (tokens().video.width as usize, tokens().video.height as usize)
}

/// PNG を重ねた絵の、字幕の行の範囲の画素 (RGBA。地は不透明なので乗算済みでも同じ)
pub fn underlay(files: &[&Path]) -> Result<Vec<u8>> {
    let (w, h) = size();
    let mut pm = Pixmap::new(w as u32, h as u32).ctx(|| "絵を作れない".into())?;
    for f in files {
        let img = Pixmap::load_png(f).ctx(|| format!("{} を読めない", f.display()))?;
        pm.draw_pixmap(0, 0, img.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    let (y0, y1) = range();
    Ok(pm.data()[y0 * w * 4..y1 * w * 4].to_vec())
}

/// 字の点 (ink の不透明な所) のうち、下の色 (lum_under(j) = under の j バイト目からの点の相対輝度) と字の色のコントラスト比が
/// MIN_CONTRAST に届かない割合 (0..1)
fn bad_ratio_of(ink: &Pixmap, text_hex: &str, lum_under: impl Fn(usize) -> f64) -> f64 {
    let (w, _) = size();
    let ink = ink.data();
    let lt = luminance(text_hex);
    let (mut n, mut bad) = (0usize, 0usize);
    let (y0, y1) = range();
    for y in y0..y1 {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if ink[i + 3] < 128 {
                continue;
            }
            let lb = lum_under(((y - y0) * w + x) * 4);
            let c = (lt.max(lb) + 0.05) / (lt.min(lb) + 0.05);
            n += 1;
            if c < MIN_CONTRAST {
                bad += 1;
            }
        }
    }
    if n > 0 { bad as f64 / n as f64 } else { 0.0 }
}

/// 字幕の SVG の字の点のうち、下の絵とのコントラスト比が MIN_CONTRAST に届かない割合 (0..1)
pub fn bad_ratio(sub_svg: &str, text_hex: &str, under: &[u8]) -> Result<f64> {
    let ink = render(sub_svg, None)?;
    Ok(bad_ratio_of(&ink, text_hex, |j| luminance_rgb([under[j], under[j + 1], under[j + 2]].map(|v| v as f64 / 255.0))))
}

/// 板つきの字幕で、字の点の下の色 (下の絵に板の色を opacity で重ねた色) と字の色のコントラスト比が MIN_CONTRAST に届かない割合 (0..1)。
/// ink は板を描かない字だけの SVG を描いたもの (話者ごとの字幕の色を確かめる。2026-11-30。下の絵ごとに描き直さないよう、描いて渡す)
pub fn bad_ratio_plated(ink: &Pixmap, text_hex: &str, plate_hex: &str, opacity: f64, under: &[u8]) -> f64 {
    let plate = hex_bytes(plate_hex).map(|v| v as f64);
    bad_ratio_of(ink, text_hex, |j| luminance_rgb([0, 1, 2].map(|k| (under[j + k] as f64 * (1.0 - opacity) + plate[k] * opacity) / 255.0)))
}
