//! Resolve を通さずに、タイムライン (edit が作ったもの。FCPXML と同じデータ) から MP4 を書く。
//! - 1 コマずつ、V1 の背景 → V2 絵 → V3 章 → V4 クレジット → V5 字幕 を重ねる (tiny-skia。resvg の描く所)。
//!   動きのある部品 (Still の motion) は、そのコマの SVG を resvg で描く
//! - 同じ形のコマ (重ねるものと不透明度が前のコマと同じ) は描き直さない。描くコマは CPU の数のスレッドで並べて描く (std の thread::scope)
//! - 生の画素 (RGBA) を ffmpeg にパイプで渡し、H.264 にする。設定は design-guide §7.1 (YouTube の推奨)
//! - 音 (大きさをそろえた voice/*.wav と BGM・効果音) は、タイムラインの時刻どおりに 1 本のモノラルに混ぜ、AAC 384kbps のステレオで入れる
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

use crate::edit::timeline::Timeline;
use crate::edit::voicevox::{SAMPLE_RATE, pcm_wav, read_wav_file};
use crate::err::{Ctx, Result, bail};
use crate::js::{fixed, round};
use crate::raster;

/// 1 度に描くコマの数 (並べて描く単位)。描いたコマはこの数だけメモリに持つ (1 コマ 8MB)
const CHUNK: i64 = 48;

/// そのコマに重ねるもの: (Still の番号, 不透明度を 1/1000 に丸めたもの, 動きの時刻 (動きのあるものだけ))
type Sig = Vec<(usize, u16, i64)>;

fn sig_at(tl: &Timeline, order: &[usize], f: i64) -> Sig {
    order
        .iter()
        .filter_map(|&i| {
            let s = &tl.stills[i];
            let o = s.opacity_at(f)?;
            if o <= 0.0 {
                return None;
            }
            // つなぎ (trans) は、入りと抜けの間だけコマごとに描く
            let in_trans = s.trans.is_some_and(|x| x.at(f - s.start, s.dur, tl.width as f64, tl.height as f64).is_some());
            // つなぎの外の止まった絵は -1 (place でつなぎを当てない)。前は 0 を渡していて、入りのつなぎの頭 (画面の外) をもう一度当て、
            // 入りのスライドが終わったあと絵が消えていた (2026-11-28、持ち主「アニメーションが一瞬表示された後に消える」の元)
            Some((
                i,
                (o * 1000.0).round() as u16,
                if s.motion.is_some() || s.kb.is_some() || in_trans {
                    f - s.start
                } else if s.trans.is_some() {
                    -1
                } else {
                    0
                },
            ))
        })
        .collect()
}

/// その絵を描く transform と、ワイプの見せる幅 (1 = 全部)。Ken Burns と場面のつなぎを合わせる
fn place(tl: &Timeline, s: &crate::edit::timeline::Still, t: i64) -> (Transform, f64, bool) {
    let (cx, cy) = (tl.width as f32 / 2.0, tl.height as f32 / 2.0);
    let mut tr = Transform::identity();
    let mut moved = false;
    if let Some(kb) = &s.kb {
        // Ken Burns: 真ん中を中心に拡大し、横にずらす
        let (sc, dx) = kb.at(t as f64 / (s.dur.max(1)) as f64);
        tr = Transform::from_translate(cx + dx as f32, cy).pre_scale(sc as f32, sc as f32).pre_translate(-cx, -cy);
        moved = true;
    }
    let mut wipe = 1.0;
    if t < 0 {
        return (tr, wipe, moved);
    }
    if let Some((sc, dx, dy, w)) = s.trans.and_then(|x| x.at(t, s.dur, tl.width as f64, tl.height as f64)) {
        tr = Transform::from_translate(cx + dx as f32, cy + dy as f32).pre_scale(sc as f32, sc as f32).pre_translate(-cx, -cy).pre_concat(tr);
        wipe = w;
        moved = true;
    }
    (tr, wipe, moved)
}

/// ワイプ: 左から w (割合) の幅だけ見せる型紙
fn wipe_mask(tl: &Timeline, w: f64) -> Option<resvg::tiny_skia::Mask> {
    let mut m = resvg::tiny_skia::Mask::new(tl.width, tl.height)?;
    let r = resvg::tiny_skia::Rect::from_xywh(0.0, 0.0, (tl.width as f64 * w.clamp(0.0, 1.0)).max(1.0) as f32, tl.height as f32)?;
    let path = resvg::tiny_skia::PathBuilder::from_rect(r);
    m.fill_path(&path, resvg::tiny_skia::FillRule::Winding, false, Transform::identity());
    Some(m)
}

fn load(p: &Path) -> Result<Arc<Pixmap>> {
    Ok(Arc::new(Pixmap::load_png(p).ctx(|| format!("{} を読めない", p.display()))?))
}

fn compose(tl: &Timeline, bg: &Pixmap, images: &HashMap<PathBuf, Arc<Pixmap>>, sig: &Sig) -> Result<Pixmap> {
    let mut pm = bg.clone();
    for &(i, o, t) in sig {
        let s = &tl.stills[i];
        let paint = PixmapPaint { opacity: o as f32 / 1000.0, ..Default::default() };
        // Ken Burns と場面のつなぎ (動くときは双線形で描く)
        let (tr, wipe, moved) = place(tl, s, t);
        let paint = if moved { PixmapPaint { quality: FilterQuality::Bilinear, ..paint } } else { paint };
        let mask = if wipe < 1.0 { wipe_mask(tl, wipe) } else { None };
        match &s.motion {
            Some(m) => {
                let layer = raster::render(&m(t as f64 / tl.fps), None)?;
                pm.draw_pixmap(0, 0, layer.as_ref(), &paint, tr, mask.as_ref());
            }
            None => {
                let img = images.get(&s.file).ctx(|| format!("{} を読んでいない", s.file.display()))?;
                pm.draw_pixmap(0, 0, img.as_ref().as_ref(), &paint, tr, mask.as_ref());
            }
        }
    }
    Ok(pm)
}

/// 声と BGM を 1 本に並べる (48kHz・モノラル)。クリップの長さはタイムラインの長さ (FCPXML と同じ) で切る
fn mix_audio(tl: &Timeline, from: i64, to: i64) -> Result<Vec<i16>> {
    let at = |f: i64| round(f as f64 / tl.fps * SAMPLE_RATE as f64) as i64;
    let n = (at(to) - at(from)).max(0) as usize;
    let mut buf = vec![0i32; n];
    // 声 (A1) と BGM (A2)
    for a in &tl.audio {
        let pcm = read_wav_file(&a.file)?.pcm;
        let len = (at(a.start + a.dur) - at(a.start)).max(0) as usize;
        let off = at(a.start) - at(from);
        for (k, v) in pcm.iter().take(len).enumerate() {
            let i = off + k as i64;
            if i >= 0 && (i as usize) < n {
                buf[i as usize] += *v as i32;
            }
        }
    }
    Ok(buf.into_iter().map(|v| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16).collect())
}

pub fn run(tl: &Timeline, from_sec: Option<f64>, to_sec: Option<f64>) -> Result<()> {
    let started = Instant::now();
    let from = from_sec.map(|s| round(s * tl.fps) as i64).unwrap_or(0).clamp(0, tl.total);
    let to = to_sec.map(|s| round(s * tl.fps) as i64).unwrap_or(tl.total).clamp(from, tl.total);
    let partial = from > 0 || to < tl.total;
    let out = tl.dir.join(if partial { format!("{}-part.mp4", tl.video) } else { format!("{}.mp4", tl.video) });
    let wav = tl.dir.join(format!("{}-audio.wav", tl.video));
    std::fs::write(&wav, pcm_wav(&mix_audio(tl, from, to)?, SAMPLE_RATE))?;

    // 重ねる順: トラックの順 (V2 → V5)、同じトラックは書いた順
    let mut order: Vec<usize> = (0..tl.stills.len()).collect();
    order.sort_by_key(|&i| tl.stills[i].track);
    // 画像を最後に使うコマ (過ぎたらメモリから外す)
    let mut last_use: HashMap<PathBuf, i64> = HashMap::new();
    for s in &tl.stills {
        let e = last_use.entry(s.file.clone()).or_insert(0);
        *e = (*e).max(s.start + s.dur);
    }
    let bg = load(&tl.background)?;

    let (w, h) = (tl.width, tl.height);
    let fps = crate::js::num(tl.fps);
    let size = format!("{w}x{h}");
    let wav_s = wav.to_string_lossy().into_owned();
    let out_s = out.to_string_lossy().into_owned();
    // design-guide §7.1: H.264 High・B フレーム 2・クローズド GOP (fps の半分)・CABAC・可変ビットレート (1080p60 は 12 Mbps)・4:2:0・BT.709・
    // AAC-LC 48kHz ステレオ 384kbps・MP4 のファスト スタート
    let gop = (tl.fps / 2.0).round().to_string();
    #[rustfmt::skip]
    let args: Vec<&str> = vec![
        "-hide_banner", "-loglevel", "error", "-nostats", "-y",
        "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-framerate", &fps, "-i", "pipe:0",
        "-i", &wav_s,
        "-map", "0:v", "-map", "1:a",
        "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
        "-c:v", "libx264", "-profile:v", "high", "-preset", "medium",
        "-b:v", "12M", "-maxrate", "16M", "-bufsize", "24M",
        "-bf", "2", "-g", &gop, "-keyint_min", &gop, "-sc_threshold", "0", "-flags", "+cgop",
        "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
        // 生の画素には色の印が無く、上の 3 つが H.264 の VUI に入らないことがあるので、ビットストリームに直に書く
        "-bsf:v", "h264_metadata=colour_primaries=1:transfer_characteristics=1:matrix_coefficients=1:video_full_range_flag=0",
        "-c:a", "aac", "-b:a", "384k", "-ar", "48000", "-ac", "2",
        "-movflags", "+faststart",
        &out_s,
    ];
    let mut child = Command::new("ffmpeg").args(&args).stdin(Stdio::piped()).spawn().ctx(|| "ffmpeg を起こせない".into())?;
    let mut stdin = child.stdin.take().ctx(|| "ffmpeg の入口が無い".into())?;

    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let mut images: HashMap<PathBuf, Arc<Pixmap>> = HashMap::new();
    let mut prev: Option<(Sig, Arc<Pixmap>)> = None;
    let (mut drawn, mut written) = (0usize, 0usize);
    let mut f0 = from;
    while f0 < to {
        let f1 = (f0 + CHUNK).min(to);
        let sigs: Vec<Sig> = (f0..f1).map(|f| sig_at(tl, &order, f)).collect();
        // 描くコマ: 前のコマと形が違うもの
        let mut need: Vec<usize> = Vec::new();
        for k in 0..sigs.len() {
            let before = if k == 0 { prev.as_ref().map(|p| &p.0) } else { Some(&sigs[k - 1]) };
            if before != Some(&sigs[k]) {
                need.push(k);
            }
        }
        for &k in &need {
            for &(i, _, _) in &sigs[k] {
                let s = &tl.stills[i];
                if s.motion.is_none() && !images.contains_key(&s.file) {
                    images.insert(s.file.clone(), load(&s.file)?);
                }
            }
        }
        // 並べて描く
        let mut done: Vec<Option<Pixmap>> = (0..need.len()).map(|_| None).collect();
        std::thread::scope(|sc| -> Result<()> {
            let per = need.len().div_ceil(threads).max(1);
            let handles: Vec<_> = need
                .chunks(per)
                .map(|ks| {
                    let (sigs, images, bg) = (&sigs, &images, &bg);
                    sc.spawn(move || ks.iter().map(|&k| compose(tl, bg, images, &sigs[k])).collect::<Result<Vec<_>>>())
                })
                .collect();
            let mut i = 0;
            for hd in handles {
                for pm in hd.join().map_err(|_| "描く所で止まった")?? {
                    done[i] = Some(pm);
                    i += 1;
                }
            }
            Ok(())
        })?;
        drawn += need.len();
        let mut di = 0;
        for (k, sig) in sigs.iter().enumerate() {
            if need.get(di) == Some(&k) {
                let pm = done[di].take().ctx(|| "描いたコマが無い".into())?;
                prev = Some((sig.clone(), Arc::new(pm)));
                di += 1;
            }
            let pm = &prev.as_ref().ctx(|| "最初のコマが無い".into())?.1;
            stdin.write_all(pm.data()).ctx(|| "ffmpeg に渡せない".into())?;
            written += 1;
        }
        images.retain(|p, _| last_use.get(p).is_some_and(|&e| e > f1));
        f0 = f1;
        if written % (60 * 60 * 2) < CHUNK as usize {
            eprintln!("  {} / {} 秒 (描いたコマ {drawn})", fixed(written as f64 / tl.fps, 0), fixed((to - from) as f64 / tl.fps, 0));
        }
    }
    drop(stdin);
    let st = child.wait()?;
    let _ = std::fs::remove_file(&wav);
    if !st.success() {
        bail!("ffmpeg が失敗した ({st})");
    }
    let mb = std::fs::metadata(&out).map(|m| m.len() as f64 / 1e6).unwrap_or(0.0);
    println!(
        "MP4: {} ({} 秒・{written} コマ・描いたコマ {drawn}・{} MB・{} 秒かかった)",
        out.display(),
        fixed((to - from) as f64 / tl.fps, 2),
        fixed(mb, 1),
        fixed(started.elapsed().as_secs_f64(), 0)
    );
    write_checks(tl)?;
    // 全部を書いたときは、書いた MP4 のチラつきを調べる (2026-11-28。src/flicker.rs)
    if !partial {
        crate::flicker::report(&out, &tl.dir, crate::tokens::tokens().motion.anim.flash_max_sec, Some(tl))?;
    }
    Ok(())
}

/// 決めた時刻の静止画を書く (MP4 を書かずに見た目を確かめる。2026-11-28)。small なら 1/3 に縮めた絵 (スマホの小さい表示の目安) も書く。
/// 名前は <dir>/<tag>-<秒>.png と <tag>-<秒>-small.png
pub fn stills(tl: &Timeline, times: &[f64], dir: &Path, tag: &str, small: bool) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut order: Vec<usize> = (0..tl.stills.len()).collect();
    order.sort_by_key(|&i| tl.stills[i].track);
    let bg = load(&tl.background)?;
    let mut images: HashMap<PathBuf, Arc<Pixmap>> = HashMap::new();
    for &t in times {
        let f = (round(t * tl.fps) as i64).clamp(0, tl.total - 1);
        let sig = sig_at(tl, &order, f);
        for &(i, _, _) in &sig {
            let s = &tl.stills[i];
            if s.motion.is_none() && !images.contains_key(&s.file) {
                images.insert(s.file.clone(), load(&s.file)?);
            }
        }
        let pm = compose(tl, &bg, &images, &sig)?;
        let name = format!("{tag}-{}", fixed(t, 2));
        pm.save_png(dir.join(format!("{name}.png"))).map_err(|e| format!("PNG を書けない: {e}"))?;
        if small {
            let (w, h) = (tl.width / 3, tl.height / 3);
            let mut sm = Pixmap::new(w, h).ctx(|| "縮めた絵を作れない".into())?;
            let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
            sm.draw_pixmap(0, 0, pm.as_ref(), &paint, Transform::from_scale(1.0 / 3.0, 1.0 / 3.0), None);
            sm.save_png(dir.join(format!("{name}-small.png"))).map_err(|e| format!("PNG を書けない: {e}"))?;
        }
    }
    println!("静止画: {} 枚 ({}/{tag}-*.png)", times.len(), dir.display());
    Ok(())
}

/// 確かめ用 (スマッシュカットの前後など): 前後 2 秒の音 (声と BGM) と、0.1 秒前・0.1 秒後の静止画を build/NN/check/ に書く
pub fn write_checks(tl: &Timeline) -> Result<()> {
    if tl.checks.is_empty() {
        return Ok(());
    }
    let dir = tl.dir.join("check");
    std::fs::create_dir_all(&dir)?;
    let mut order: Vec<usize> = (0..tl.stills.len()).collect();
    order.sort_by_key(|&i| tl.stills[i].track);
    let bg = load(&tl.background)?;
    let two = round(2.0 * tl.fps) as i64;
    let tenth = round(0.1 * tl.fps) as i64;
    for c in &tl.checks {
        let (a, b) = ((c.frame - two).max(0), (c.frame + two).min(tl.total));
        std::fs::write(dir.join(format!("{}.wav", c.name)), pcm_wav(&mix_audio(tl, a, b)?, SAMPLE_RATE))?;
        for (tag, f) in [("before", c.frame - tenth), ("after", c.frame + tenth)] {
            let sig = sig_at(tl, &order, f.clamp(0, tl.total - 1));
            let mut images: HashMap<PathBuf, Arc<Pixmap>> = HashMap::new();
            for &(i, _, _) in &sig {
                let s = &tl.stills[i];
                if s.motion.is_none() && !images.contains_key(&s.file) {
                    images.insert(s.file.clone(), load(&s.file)?);
                }
            }
            let pm = compose(tl, &bg, &images, &sig)?;
            pm.save_png(dir.join(format!("{}-{tag}.png", c.name))).map_err(|e| format!("PNG を書けない: {e}"))?;
        }
    }
    println!("確かめ用: {} か所 ({}/)", tl.checks.len(), dir.display());
    Ok(())
}
