//! 動きのある絵を置く (図の中身の動き: 表の行・棒・reveal の要素)。絵は重ねる透明な PNG。
//! 動いている間はコマごとに描き (Still の motion)、動き終わったら止まった PNG に替える。長さは tokens の motion.anim。
use std::path::Path;
use std::sync::Arc;

use super::timeline::{Still, Track};
use crate::build::write;
use crate::err::Result;
use crate::raster::png;
use crate::svg::{self, Ctx, Part};
use crate::tokens::Palette;

/// 動きの進み (0..1) の組を受けて絵を返す
pub type Gen = Arc<dyn Fn(&Ctx, &[f64]) -> Part + Send + Sync>;

/// 動きのある絵を置く。anims は (動きの始まり = a からのフレーム, 長さの秒) の組。
/// a から最初の動きまでは進み 0 の絵、動いている間はコマごとに描き (Still の motion)、動き終わったら進み 1 の止まった絵にする
#[allow(clippy::too_many_arguments)]
pub fn push_anim(out: &mut Vec<Still>, out_dir: &Path, pal: &Palette, name: &str, draw: Gen, a: i64, b: i64, anims: &[(i64, f64)], fade_in: i64, fps: f64) -> Result<()> {
    if b <= a {
        return Ok(());
    }
    let c = Ctx { p: pal };
    let n = anims.len();
    let still = |file: &str, prog: Vec<f64>| -> Result<std::path::PathBuf> {
        let f = out_dir.join(format!("pictures/{file}.png"));
        write(&f, png(&svg::wrap_svg(&draw(&c, &prog), None))?)?;
        Ok(f)
    };
    let label = name.to_string();
    if n == 0 {
        let f = still(name, vec![])?;
        out.push(Still { file: f, name: label, track: Track::Picture, start: a, dur: b - a, fade_in, fade_out: 0, motion: None, kb: None, trans: None });
        return Ok(());
    }
    // 動いている区間 (重なる動きはまとめる)。その間だけコマごとに描き、間は止まった絵 (その時の進み) にする
    let len_f = |len: f64| (len * fps).round().max(1.0) as i64;
    let mut wins: Vec<(i64, i64)> = anims.iter().map(|(s, len)| ((*s).clamp(0, b - a), (s + len_f(*len)).clamp(0, b - a))).filter(|w| w.1 > w.0).collect();
    wins.sort();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for w in wins {
        match merged.last_mut() {
            Some(m) if w.0 <= m.1 => m.1 = m.1.max(w.1),
            _ => merged.push(w),
        }
    }
    let prog_at = |rel: i64| -> Vec<f64> { anims.iter().map(|(s, len)| ((rel - s) as f64 / len_f(*len) as f64).clamp(0.0, 1.0)).collect() };
    let mut cursor = 0i64;
    let mut k = 0usize;
    let mut first_still = true;
    let mut push = |out: &mut Vec<Still>, file: std::path::PathBuf, s: i64, e: i64, motion: Option<super::timeline::Motion>| {
        out.push(Still { file, name: label.clone(), track: Track::Picture, start: a + s, dur: e - s, fade_in: if first_still { fade_in } else { 0 }, fade_out: 0, motion, kb: None, trans: None });
        first_still = false;
    };
    for (ws, we) in merged {
        if ws > cursor {
            let f = still(&format!("{name}-s{k}"), prog_at(cursor))?;
            k += 1;
            push(out, f, cursor, ws, None);
        }
        let (pal2, draw2, anims2) = (pal.clone(), draw.clone(), anims.to_vec());
        let motion: super::timeline::Motion = Arc::new(move |t: f64| {
            let c = Ctx { p: &pal2 };
            // t はこの区間 (ws から) の秒
            let now = ws as f64 / fps + t;
            let prog: Vec<f64> = anims2.iter().map(|(s, len)| ((now - *s as f64 / fps) / len.max(1e-3)).clamp(0.0, 1.0)).collect();
            svg::wrap_svg(&draw2(&c, &prog), None)
        });
        let f = still(&format!("{name}-s{k}"), prog_at(we))?;
        k += 1;
        push(out, f, ws, we, Some(motion));
        cursor = we;
    }
    if b - a > cursor {
        let f = still(name, prog_at(b - a))?;
        push(out, f, cursor, b - a, None);
    }
    Ok(())
}
