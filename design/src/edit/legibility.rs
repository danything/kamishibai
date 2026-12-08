//! 焼き付ける字幕が、下の絵の上で読めるかを測る。
//! 背景 + V2 の絵を重ねて描き、字幕の字の点 (不透明な所) の下の色と字の色のコントラスト比を 1 点ずつ見る。
//! 字幕の字 (48px 以上) は WCAG の「大きい字」なので 3:1 を下限にし、それを下回る点の割合を返す。
use resvg::tiny_skia::{Pixmap, PixmapPaint, Transform};
use std::path::Path;

use crate::color::{luminance, to_linear};
use crate::err::{Ctx, Result};
use crate::raster::render;
use crate::tokens::tokens;

pub const MIN_CONTRAST: f64 = 3.0;
/// 字幕の行の範囲 (2 行の上の端 約 800・下の端 936) より少し広く
const Y0: usize = 760;
const Y1: usize = 960;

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
    Ok(pm.data()[Y0 * w * 4..Y1 * w * 4].to_vec())
}

/// 字幕の SVG の字の点のうち、下の絵とのコントラスト比が MIN_CONTRAST に届かない割合 (0..1)
pub fn bad_ratio(sub_svg: &str, text_hex: &str, under: &[u8]) -> Result<f64> {
    let (w, _) = size();
    let ink = render(sub_svg, None)?;
    let ink = ink.data();
    let lt = luminance(text_hex);
    let (mut n, mut bad) = (0usize, 0usize);
    for y in Y0..Y1 {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if ink[i + 3] < 128 {
                continue;
            }
            let j = ((y - Y0) * w + x) * 4;
            let lb = 0.2126 * to_linear(under[j] as f64 / 255.0) + 0.7152 * to_linear(under[j + 1] as f64 / 255.0) + 0.0722 * to_linear(under[j + 2] as f64 / 255.0);
            let c = (lt.max(lb) + 0.05) / (lt.min(lb) + 0.05);
            n += 1;
            if c < MIN_CONTRAST {
                bad += 1;
            }
        }
    }
    Ok(if n > 0 { bad as f64 / n as f64 } else { 0.0 })
}

/// 板つきの字幕で、字の点の下の色 (下の絵に板の色を opacity で重ねた色) と字の色のコントラスト比が MIN_CONTRAST に届かない割合 (0..1)。
/// text_svg は板を描かない字だけの SVG (話者ごとの字幕の色を確かめる。2026-11-30)
pub fn bad_ratio_plated(text_svg: &str, text_hex: &str, plate_hex: &str, opacity: f64, under: &[u8]) -> Result<f64> {
    let (w, _) = size();
    let ink = render(text_svg, None)?;
    let ink = ink.data();
    let lt = luminance(text_hex);
    let ch = |i: usize| i64::from_str_radix(&plate_hex[1 + i * 2..3 + i * 2], 16).unwrap_or(0) as f64;
    let plate = [ch(0), ch(1), ch(2)];
    let (mut n, mut bad) = (0usize, 0usize);
    for y in Y0..Y1 {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if ink[i + 3] < 128 {
                continue;
            }
            let j = ((y - Y0) * w + x) * 4;
            let mix = |k: usize| (under[j + k] as f64 * (1.0 - opacity) + plate[k] * opacity) / 255.0;
            let lb = 0.2126 * to_linear(mix(0)) + 0.7152 * to_linear(mix(1)) + 0.0722 * to_linear(mix(2));
            let c = (lt.max(lb) + 0.05) / (lt.min(lb) + 0.05);
            n += 1;
            if c < MIN_CONTRAST {
                bad += 1;
            }
        }
    }
    Ok(if n > 0 { bad as f64 / n as f64 } else { 0.0 })
}
