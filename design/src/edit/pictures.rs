//! 場面の絵の列から、V2 に置く絵 (out/png の部品・写真・仮の PNG) を決めて作る。
//! 部品と写真の当て方は下の表 (仮)。部品が増えたら PARTS に 1 行足す。
use regex::Regex;
use resvg::tiny_skia::Pixmap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use super::script::{Scene, Script};
use super::{base_name, re};
use crate::js::{idx16, num, slice16};
use crate::raster::base64;
use crate::svg::{self, Ctx, Part};
use crate::text::{Anchor, TextOpts, measure, metrics, svg_text};
use crate::tokens::{TypeStyle, Weight, dark_variant, palette, tokens, type_style};

/// 動画ごとの「絵 N」→ out/png の部品 (無いものは仮の PNG)
fn parts_for(video: &str, no: &str) -> &'static [&'static str] {
    match (video, no) {
        ("01", "3") => &["bubble-struck"],
        ("01", "4") => &["checklist"],
        ("01", "5") => &["floor-plan", "bar-compare"],
        ("01", "8a") => &["table-tax"],
        ("01", "9") => &["chart"],
        ("01", "10") => &["flow"],
        ("01", "13") => &["table-cost"],
        ("01", "15") => &["hook-compare"],
        // 2026-11-23 に描いた絵 (仮の絵を差し替えた)
        ("01", "1") => &["plate-3", "plate-1"],
        ("01", "2") => &["seats-8", "seats-5", "seats-3"],
        ("01", "7") => &["ruler-seats", "ruler-tax"],
        ("01", "8b") => &["table-upkeep"],
        ("01", "6") => &["weight-blocks"],
        ("01", "12") => &["partition-top", "partition-side"],
        ("02", "4") => &["bed-exploded"],
        // 02 は場面 1〜11 が reveal/02 の [[cut]] で絵を決めるので、絵 6・8 はダイジェスト (場面 0) だけが使う。② は上からの図、④ はペール缶が入る所 (motion/02.md §6 の 10)
        ("02", "6") => &["m2-8-load"],
        ("01", "11") => &["todoroku-screen"],
        ("02", "2") => &["cargo-dims"],
        ("02", "3") => &["material-dobuchi", "material-panel", "material-mat", "material-all"],
        ("02", "5") => &["panel-cut"],
        ("02", "7") => &["bed-top"],
        ("02", "8") => &["cargo-dims"],
        ("02", "9") => &["table-bed-cost"],
        _ => &[],
    }
}

/// 絵の番号の無い場面 (または同じ番号を別の場面と分ける場面) の部品。当たったら場面の絵はこれだけにする
fn scene_parts(video: &str, scene: &str) -> &'static [&'static str] {
    match (video, scene) {
        ("01", "5") => &["notice-doc"],
        // 動きの計画 (design/motion/01.md) の部品
        ("01", "4") => &["m-seats"],
        ("01", "6") => &["m-checklist"],
        ("01", "9b") => &["m-weight"],
        ("01", "10") => &["weight-2t"],
        ("01", "13") => &["per-person"],
        ("01", "16") => &["calendar-yearly"],
        ("01", "11a") => &["rear-opening"],
        ("01", "11c") => &["inspection-talk"],
        _ => &[],
    }
}

/// 部品がまだ無い絵の、代わりの写真 (storyboard-photos の名前の一部)。線画ができたら parts_for に足し、ここから外す
fn stand_in(video: &str, no: &str, photo_dir: Option<&Path>) -> Option<PathBuf> {
    let want = match (video, no) {
        // 絵 1 (デリカの横と上からの線画): 本物のデリカの外観 (後ろ斜め。1 ナンバーと最大積載量の字が見える)
        // 02 の絵 1 は 01 と同じ絵を使い回す
        ("02", "1") => "163248-rear",
        _ => return None,
    };
    find_photo(want, photo_dir)
}

/// storyboard-photos から、名前に want を含む写真 (名前の順で最初)
fn find_photo(want: &str, photo_dir: Option<&Path>) -> Option<PathBuf> {
    let d = photo_dir?;
    let mut names: Vec<String> = std::fs::read_dir(d).ok()?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|f| f.contains(want)).collect();
    names.sort();
    names.first().map(|f| d.join(f))
}

/// 絵の列の言葉 → 部品 (絵の番号が無いもの)
static PART_WORDS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| vec![(re("次の動画"), "end-screen"), (re("料金の札"), "fee-tag"), (re("通達の表紙"), "notice-doc")]);

/// 絵の列の言葉 → 写真 (storyboard-photos の名前の一部)。番号で当たった写真の、どの版を使うかにも使う
static PHOTO_WORDS: LazyLock<Vec<(Regex, Regex)>> =
    LazyLock::new(|| vec![(re("車検証"), re("cert")), (re("保安基準|適合性の書面"), re("hoan")), (re("届出書|届け出の書"), re("todoke")), (re("作る途中の写真"), re("^20260105_"))]);
static VARIANT_WORDS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| vec![(re("ドア|積載量"), "door"), (re("外観"), "rear"), (re("ネット|仕切り"), "net")]);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Part,
    Photo,
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub kind: Kind,
    pub file: PathBuf,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct Unmatched {
    pub no: String,
    pub desc: Option<String>,
}

#[derive(Clone)]
pub enum Slot {
    Pic(Picture),
    Placeholder,
}

fn w() -> f64 {
    tokens().video.width
}
fn h() -> f64 {
    tokens().video.height
}

/// 幅に収まるように行を折る (字単位)
fn wrap(text: &str, s: &TypeStyle, width: f64, max_lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        let next = format!("{cur}{ch}");
        if measure(&next, s, false) > width {
            out.push(std::mem::take(&mut cur));
            if !crate::js::trim(&ch.to_string()).is_empty() {
                cur.push(ch);
            }
            if out.len() == max_lines {
                break;
            }
        } else {
            cur = next;
        }
    }
    if out.len() < max_lines && !cur.is_empty() {
        out.push(cur);
    } else if out.len() == max_lines && !cur.is_empty() {
        let last = out[max_lines - 1].clone();
        out[max_lines - 1] = slice16(&last, 0, Some(-1)) + "…";
    }
    out
}

/// 仮の PNG: 場面の番号・題・絵の列・当たらなかった絵の説明 (透明の地に破線の枠)
pub fn placeholder(scene: &Scene, refs: &[Unmatched]) -> crate::err::Result<String> {
    let p = palette(None)?;
    let t = tokens();
    let (x, y, pw, ph) = (192.0, 150.0, w() - 384.0, 640.0);
    let big = type_style("lg").weight(Weight::Bold);
    let body = type_style("sm");
    let small = type_style("xs");
    let inner = pw - 96.0;
    let mut parts = vec![
        format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" fill-opacity=\"0.85\" stroke=\"{}\" stroke-width=\"{}\" stroke-dasharray=\"16 12\"/>",
            num(x),
            num(y),
            num(pw),
            num(ph),
            num(t.radius.all),
            p.surface,
            p.text_muted,
            num(t.stroke.hairline * 2.0)
        ),
        svg_text(x + 48.0, y + 48.0 + metrics(&small).cap_height, "仮の絵 (差し替える)", &small, &TextOpts::fill(&p.emphasis)),
        svg_text(x + 48.0, y + 120.0 + metrics(&big).cap_height, &format!("場面 {}  {}", scene.id, scene.title), &big, &TextOpts::fill(&p.text)),
    ];
    let mut cy = y + 230.0;
    for l in wrap(&scene.picture, &body, inner, 5) {
        parts.push(svg_text(x + 48.0, cy, &l, &body, &TextOpts::fill(&p.text)));
        cy += body.size * body.line_height;
    }
    cy += 16.0;
    for r in refs {
        let Some(desc) = &r.desc else { continue };
        if cy > y + ph - 40.0 {
            continue;
        }
        for l in wrap(&format!("絵 {}: {desc}", r.no), &small, inner, 2) {
            if cy > y + ph - 30.0 {
                break;
            }
            parts.push(svg_text(x + 48.0, cy, &l, &small, &TextOpts::fill(&p.text_muted)));
            cy += small.size * small.line_height;
        }
    }
    Ok(svg::wrap_svg(&Part { body: parts.join("\n"), ..Default::default() }, None))
}

/// 章の名前 (章のカードのあと、その章のあいだずっと左上に小さく薄めに出す)。番号は字の色 (差し色を増やさない)、題は薄い字
pub fn chapter_label(no: &str, title: &str) -> crate::err::Result<String> {
    let p = palette(None)?;
    let t = tokens();
    let s = type_style("xs");
    let base = 120.0 + metrics(&s).cap_height;
    let wn = measure(no, &s.weight(Weight::Bold), true);
    let body = format!(
        "{}\n{}",
        svg_text(t.grid.margin, base, no, &s.weight(Weight::Bold), &TextOpts::fill(&p.text).opacity(0.8)),
        svg_text(t.grid.margin + wn + 16.0, base, title, &s, &TextOpts::fill(&p.text_muted))
    );
    Ok(svg::wrap_svg(&Part { body, ..Default::default() }, None))
}

/// note: 題の下に小さく出す、残りの問いの行き先 (「なぜ 3 人?」は 章 04 など。2026-11-28、持ち主の決定)
pub fn chapter_card(no: &str, title: &str, note: Option<&str>) -> crate::err::Result<String> {
    let p = palette(None)?;
    let corner = svg::chapter_corner(&Ctx { p: &p }, no, title);
    let s = type_style("sm");
    let m = tokens().grid.margin;
    // 下の絵 (暗い写真など) に関わらず読めるよう、地の色の板 (0.88) を敷く (2026-11-28、章 01 のカードが車検証の写真の上で読みにくかった)
    let w = measure(title, &type_style("lg"), false).max(note.map(|n| measure(n, &s, false)).unwrap_or(0.0)) + 48.0;
    let h = if note.is_some() { 220.0 } else { 160.0 };
    let mut body = format!("<rect x=\"{}\" y=\"100\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" opacity=\"0.88\"/>\n{}", num(m - 24.0), num(w), num(h), p.bg, corner.body);
    if let Some(n) = note {
        // 題 (lg) の下。chapter_corner の位置 (y 120 から番号・線・題) に合わせる
        body.push('\n');
        body.push_str(&svg_text(m, 290.0, n, &s, &TextOpts::fill(&p.text_muted)));
    }
    Ok(svg::wrap_svg(&Part { body, ..corner }, None))
}

/// 焼き付ける字幕 1 枚 (透明の地)。dark = 写真の上 (暗い場面の字の色 = 地の色)。ruby は (語, 読み)
pub fn subtitle_card(lines: &[String], dark: bool, ruby: &[(String, String)]) -> crate::err::Result<String> {
    let p = palette(None)?;
    let p = if dark { dark_variant(&p) } else { p };
    Ok(svg::wrap_svg(&svg::subtitle_ruby(&Ctx { p: &p }, &lines.join("\n"), ruby), None))
}

/// 話者の色の字幕 1 枚 (板つきのときだけ色を替える。fg が None なら subtitle_card と同じ)。text_only なら板を描かない (読めるかを測る用)
pub fn subtitle_card_fg(lines: &[String], dark: bool, ruby: &[(String, String)], fg: Option<&str>, text_only: bool) -> crate::err::Result<String> {
    if crate::tokens::sub_plate().is_none() || (fg.is_none() && !text_only) {
        return subtitle_card(lines, dark, ruby);
    }
    let p = palette(None)?;
    Ok(svg::wrap_svg(&svg::subtitle_lines_with(&Ctx { p: &p }, &lines.join("\n"), ruby, fg, !text_only), None))
}

/// 隅の小さな文字 (注)
/// top なら右上 (章の名前と同じ高さ)、でなければ右下 (字幕の下の端の高さ)
pub fn corner_note(text: &str, top: bool) -> crate::err::Result<String> {
    let s = type_style("xs");
    let p = palette(None)?;
    let t = tokens();
    let y = if top { 120.0 + metrics(&s).cap_height } else { t.subtitle.position.bottom - metrics(&s).descent };
    let body = svg_text(w() - t.grid.margin, y, text, &s, &TextOpts::fill(&p.text_muted).anchor(Anchor::End));
    Ok(svg::wrap_svg(&Part { body, ..Default::default() }, None))
}

/// 場面 0 (ダイジェスト) の絵の字
pub fn digest_word(text: &str) -> crate::err::Result<String> {
    // 場面 0 (ダイジェスト。声も字幕も無い) の絵の字。短い字 (数字・一語) を下の真ん中に大きく。字幕の板と同じ板を敷く
    let p = palette(None)?;
    let s = type_style("xl").weight(Weight::Bold);
    let t = tokens();
    let plate = p.dark_scene.clone().unwrap_or(p.text.clone());
    let fg = dark_variant(&p).text;
    let wd = measure(text, &s, false) + s.size * 0.9;
    let base = t.subtitle.position.bottom - metrics(&s).descent;
    let (y0, y1) = (base - s.size * 0.88 - s.size * 0.18, base + metrics(&s).descent + s.size * 0.18);
    let body = format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{plate}\" opacity=\"0.75\"/>\n{}",
        num(w() / 2.0 - wd / 2.0),
        num(y0),
        num(wd),
        num(y1 - y0),
        num(s.size * 0.18),
        svg_text(w() / 2.0, base, text, &s, &TextOpts::fill(&fg).anchor(Anchor::Middle))
    );
    Ok(svg::wrap_svg(&Part { body, ..Default::default() }, None))
}

/// 場面 0 (ダイジェスト) の頭の見出し (2026-11-28、持ち主「ダイジェストの文字が小さいし、わからん」)。地の色の 1 枚に、
/// 「この動画で分かること」を xl の Bold で真ん中に、下に何の動画かの 1 行 (lg・薄い字)
pub fn digest_heading(title: &str, sub: Option<&str>) -> crate::err::Result<String> {
    let p = palette(None)?;
    let s = type_style("xl").weight(Weight::Bold);
    let m = type_style("lg");
    let cy = h() / 2.0;
    let mut body = format!("<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", num(w()), num(h()), p.bg);
    let title_y = if sub.is_some() { cy - 10.0 } else { cy + metrics(&s).cap_height / 2.0 };
    body.push('\n');
    body.push_str(&svg_text(w() / 2.0, title_y, title, &s, &TextOpts::fill(&p.text).anchor(Anchor::Middle)));
    if let Some(sub) = sub {
        body.push('\n');
        body.push_str(&svg_text(w() / 2.0, title_y + m.size * 1.6, sub, &m, &TextOpts::fill(&p.text_muted).anchor(Anchor::Middle)));
    }
    Ok(svg::wrap_svg(&Part { body, ..Default::default() }, None))
}

/// 場面 0 (ダイジェスト) の切り抜きの札 (2026-11-28): 左上に「ダイジェスト」(sm) と、何の話かの札 (lg の Bold・6〜8 字) を 2 行で。
/// 写真の上でも読めるよう、字幕と同じ板 (暗い場面の地 75%・明るい字) を 1 枚敷く。YouTube の上の帯 (96px) より下
pub fn digest_label(label: &str) -> crate::err::Result<String> {
    let p = palette(None)?;
    let t = tokens();
    let small = type_style("sm");
    let big = type_style("lg").weight(Weight::Bold);
    let plate = p.dark_scene.clone().unwrap_or(p.text.clone());
    let fg = dark_variant(&p).text;
    let pad_x = big.size * 0.45;
    let pad_y = big.size * 0.3;
    let x0 = t.grid.margin;
    let y0 = 128.0;
    let line1 = y0 + pad_y + metrics(&small).cap_height;
    let line2 = line1 + small.size * 0.5 + big.size * 0.95;
    let wd = measure(label, &big, false).max(measure("ダイジェスト", &small, false)) + pad_x * 2.0;
    let ht = line2 + metrics(&big).descent + pad_y - y0;
    let body = format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{plate}\" opacity=\"0.75\"/>\n{}\n{}",
        num(x0),
        num(y0),
        num(wd),
        num(ht),
        num(big.size * 0.18),
        svg_text(x0 + pad_x, line1, "ダイジェスト", &small, &TextOpts::fill(&fg).opacity(0.8)),
        svg_text(x0 + pad_x, line2, label, &big, &TextOpts::fill(&fg))
    );
    Ok(svg::wrap_svg(&Part { body, ..Default::default() }, None))
}

/// 冒頭のクレジット (左上に小さく)
pub fn opening_credit(text: &str, dark: bool) -> crate::err::Result<String> {
    let s = type_style("xs");
    let p = palette(None)?;
    let t = tokens();
    let opts = if dark { TextOpts::fill(&dark_variant(&p).text).opacity(0.7) } else { TextOpts::fill(&p.text_muted) };
    // YouTube の上の帯 (96px) より下
    // 改行で 2 行まで (2 行目は「実話をもとにした再現です。…」。2026-11-30)
    let body = text.split('\n').enumerate().map(|(i, l)| svg_text(t.grid.margin, 120.0 + metrics(&s).cap_height + i as f64 * s.size * s.line_height, l, &s, &opts)).collect::<Vec<_>>().join("\n");
    Ok(svg::wrap_svg(&Part { body, ..Default::default() }, None))
}

/// 写真を 1920×1080 の透明な一枚の真ん中に収める (切らない)。
/// dim なら、写真を暗くして字を載せる形 (design-guide §2): 地を暗い場面の色にし、写真の上に同じ色を photoDim (tokens.json) 重ねる
pub fn photo_svg(jpeg: &[u8], dim: bool) -> crate::err::Result<String> {
    let (ww, hh) = (num(w()), num(h()));
    let img = format!("<image x=\"0\" y=\"0\" width=\"{ww}\" height=\"{hh}\" preserveAspectRatio=\"xMidYMid meet\" href=\"data:image/jpeg;base64,{}\"/>", base64(jpeg));
    let body = if dim {
        let p = palette(None)?;
        let ds = p.dark_scene.clone().unwrap_or(p.text.clone());
        format!("<rect width=\"{ww}\" height=\"{hh}\" fill=\"{ds}\"/>{img}<rect width=\"{ww}\" height=\"{hh}\" fill=\"{ds}\" opacity=\"{}\"/>", num(tokens().color.opacity.photo_dim))
    } else {
        img
    };
    Ok(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{ww}\" height=\"{hh}\" viewBox=\"0 0 {ww} {hh}\">{body}</svg>"))
}

/// 写真が「白い書類」か (暗くすると意味が変わる絵)。写真の点のうち、明るく (相対輝度 0.5 以上) 色の薄い
/// (RGB の幅が 0.15 より小さい) 点が半分以上なら書類とみる。書類は暗くせず、字の色を点ごとに測って選ぶ
pub fn paper_ratio(pm: &Pixmap) -> f64 {
    let (mut n, mut paper) = (0usize, 0usize);
    for px in pm.data().as_chunks::<4>().0 {
        if px[3] < 255 {
            continue; // 写真の外 (透明)
        }
        n += 1;
        let [r, g, b] = [px[0], px[1], px[2]].map(|v| v as f64 / 255.0);
        let lum = 0.2126 * crate::color::to_linear(r) + 0.7152 * crate::color::to_linear(g) + 0.0722 * crate::color::to_linear(b);
        let spread = r.max(g).max(b) - r.min(g).min(b);
        if lum >= 0.5 && spread < 0.15 {
            paper += 1;
        }
    }
    if n > 0 { paper as f64 / n as f64 } else { 0.0 }
}

pub const PAPER_LIMIT: f64 = 0.5;

/// 透明な一枚の、描いた所 (不透明度 1/16 より上の点) の外接の箱 (x0, y0, x1, y1)。何も無ければ None
pub fn pixmap_box(pm: &Pixmap) -> Option<(f64, f64, f64, f64)> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let d = pm.data();
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            if d[(y * w + x) * 4 + 3] > 16 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x0 == usize::MAX { None } else { Some((x0 as f64, y0 as f64, x1 as f64, y1 as f64)) }
}

/// PNG のファイルの描いた所の外接の箱
pub fn content_box(file: &Path) -> Option<(f64, f64, f64, f64)> {
    Pixmap::load_png(file).ok().and_then(|pm| pixmap_box(&pm))
}

/// 寄り (Ken Burns) を、描いた所 (bx) が安全域 (左右 mx・上下 my の内側) から出ないように合わせる。
/// 横の位置を安全域に収まる範囲に寄せ、それでも収まらなければ拡大を 1.0 まで下げる
pub fn fit_kb(k: super::timeline::KenBurns, bx: Option<(f64, f64, f64, f64)>, w: f64, h: f64, mx: f64, my: f64) -> super::timeline::KenBurns {
    let Some((x0, y0, x1, y1)) = bx else { return k };
    let (cx, cy) = (w / 2.0, h / 2.0);
    // 拡大 s のとき、横の位置 dx が取れる範囲 (無ければ None)
    let range = |s: f64| -> Option<(f64, f64)> {
        // 縦: 上下は動かさないので、拡大だけで収まるか
        let (ty0, ty1) = (cy + (y0 - cy) * s, cy + (y1 - cy) * s);
        if ty0 < my.min(y0) - 0.5 || ty1 > (h - my).max(y1) + 0.5 {
            return None;
        }
        let lo = mx.min(x0) - (cx + (x0 - cx) * s);
        let hi = (w - mx).max(x1) - (cx + (x1 - cx) * s);
        if lo <= hi { Some((lo, hi)) } else { None }
    };
    let mut out = k;
    let smax = k.s0.max(k.s1);
    let mut scale = 1.0;
    // 大きい拡大から順に、収まる拡大を探す (0.01 刻み)
    let mut s = smax;
    while s > 1.0 {
        if range(s).is_some() {
            scale = s / smax;
            break;
        }
        s -= 0.01;
    }
    if s <= 1.0 {
        scale = 1.0 / smax;
    }
    out.s0 = (k.s0 * scale).max(1.0);
    out.s1 = (k.s1 * scale).max(1.0);
    for (s_now, dx) in [(out.s0, &mut out.dx0), (out.s1, &mut out.dx1)] {
        if let Some((lo, hi)) = range(s_now) {
            *dx = dx.clamp(lo, hi);
        } else {
            *dx = 0.0;
        }
    }
    out
}

pub fn background_svg() -> crate::err::Result<String> {
    let p = palette(None)?;
    Ok(svg::wrap_svg(&Part { bg: true, ..svg::background(&Ctx { p: &p }) }, None))
}

pub struct Found {
    pub order: Vec<Slot>,
    pub unmatched: Vec<Unmatched>,
}

/// 場面の絵の列 → 置く絵の並び (列に出てくる順)
pub fn pictures_for(video: &str, scene: &Scene, script: &Script, photo_dir: Option<&Path>, parts_dir: &Path) -> Found {
    static PIC_NO: LazyLock<Regex> = LazyLock::new(|| re(r"絵\s*([0-9]+[a-z]?)"));
    static PHOTO_NO: LazyLock<Regex> = LazyLock::new(|| re(r"(?:([0-9]{8})_)?([0-9]{6})"));
    let text = &scene.picture;
    let fixed: Vec<Slot> = scene_parts(video, &scene.id)
        .iter()
        .map(|id| parts_dir.join(format!("{id}.png")))
        .filter(|f| f.exists())
        .map(|f| Slot::Pic(Picture { kind: Kind::Part, label: base_name(&f), file: f }))
        .collect();
    if !fixed.is_empty() {
        return Found { order: fixed, unmatched: vec![] };
    }
    let desc = |no: &str| script.drawings.get(no.trim_end_matches(|c: char| c.is_ascii_lowercase())).cloned();
    // at は UTF-16 の位置 (前の TypeScript と同じ並べ方)
    let mut hits: Vec<(f64, Option<Picture>, Option<Unmatched>)> = Vec::new();
    for m in PIC_NO.captures_iter(text) {
        let no = m[1].to_string();
        let at = idx16(text, m.get(0).unwrap().start()) as f64;
        let parts = parts_for(video, &no);
        if parts.is_empty() {
            // 部品がまだ無い絵は、代わりの写真があれば写真を置く (仮の絵の文字だけの画面にしない)
            match stand_in(video, &no, photo_dir) {
                Some(f) => {
                    let label = format!("{} (絵 {no} の代わり)", f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                    hits.push((at, Some(Picture { kind: Kind::Photo, file: f, label }), None));
                }
                None => hits.push((at, None, Some(Unmatched { no: no.clone(), desc: desc(&no) }))),
            }
        }
        for (k, id) in parts.iter().enumerate() {
            let f = parts_dir.join(format!("{id}.png"));
            if f.exists() {
                hits.push((at + k as f64 * 0.01, Some(Picture { kind: Kind::Part, file: f, label: format!("{id} (絵 {no})") }), None));
            } else {
                hits.push((at, None, Some(Unmatched { no: no.clone(), desc: desc(&no) })));
            }
        }
    }
    for (r, part) in PART_WORDS.iter() {
        let f = parts_dir.join(format!("{part}.png"));
        if let Some(m) = r.find(text)
            && f.exists()
        {
            hits.push((idx16(text, m.start()) as f64, Some(Picture { kind: Kind::Part, file: f, label: part.to_string() }), None));
        }
    }
    let mut photos: Vec<String> = match photo_dir {
        Some(d) if d.exists() => std::fs::read_dir(d)
            .map(|it| {
                it.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|f| {
                        let l = f.to_lowercase();
                        l.ends_with(".jpg") || l.ends_with(".jpeg")
                    })
                    .collect()
            })
            .unwrap_or_default(),
        _ => vec![],
    };
    photos.sort();
    let mut used: Vec<String> = Vec::new();
    let mut add_photo = |hits: &mut Vec<_>, at: f64, f: &str| {
        if used.iter().any(|u| u == f) {
            return;
        }
        used.push(f.to_string());
        hits.push((at, Some(Picture { kind: Kind::Photo, file: photo_dir.unwrap().join(f), label: f.to_string() }), None));
    };
    // (?:(\d{8})_)?(\d{6})(?!\d) を、後ろが数字でない所だけ取る (regex に先読みが無いので手で)
    let mut pos = 0;
    while let Some(m) = PHOTO_NO.captures_at(text, pos) {
        let whole = m.get(0).unwrap();
        if text[whole.end()..].chars().next().is_some_and(|c| c.is_ascii_digit()) {
            pos = whole.start() + text[whole.start()..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            continue;
        }
        pos = whole.end();
        let (date, num6) = (m.get(1).map(|x| x.as_str()), &m[2]);
        let at = idx16(text, whole.start()) as isize;
        let cands: Vec<&String> = photos.iter().filter(|f| f.contains(num6) && date.is_none_or(|d| f.starts_with(d))).collect();
        if cands.is_empty() {
            hits.push((at as f64, None, Some(Unmatched { no: format!("写真 {}", whole.as_str()), desc: Some("storyboard-photos に無い".into()) })));
            continue;
        }
        // 版 (door・rear・net) が分かれていたら、近くの言葉で選ぶ
        let near = slice16(text, (at - 40).max(0), Some(at + 10));
        let v = VARIANT_WORDS.iter().find(|(r, tag)| r.is_match(&near) && cands.iter().any(|f| f.contains(&format!("-{tag}"))));
        let pick = match v {
            Some((_, tag)) => cands.iter().find(|f| f.contains(&format!("-{tag}"))).unwrap(),
            None => cands[0],
        }
        .clone();
        add_photo(&mut hits, at as f64, &pick);
    }
    for (r, name) in PHOTO_WORDS.iter() {
        let Some(m) = r.find(text) else { continue };
        let at = idx16(text, m.start()) as f64 + 0.001;
        for f in photos.iter().filter(|f| name.is_match(f)) {
            add_photo(&mut hits, at, f);
        }
    }
    // 「完成形の写真に戻る」のように番号の無い完成形の写真は、02 の完成形 (20260316_163334) を置く
    if let Some(m) = text.find("完成形の写真")
        && !hits.iter().any(|h| h.1.as_ref().is_some_and(|p| p.kind == Kind::Photo))
        && let Some(f) = find_photo("20260316_163334", photo_dir)
    {
        let label = base_name(&f);
        hits.push((idx16(text, m) as f64, Some(Picture { kind: Kind::Photo, file: f, label }), None));
    }
    hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    // 同じ写真 (代わりの写真と、番号で当たった写真) は最初の 1 つだけ
    let mut seen: Vec<PathBuf> = Vec::new();
    hits.retain(|h| match &h.1 {
        Some(p) if p.kind == Kind::Photo => {
            if seen.contains(&p.file) {
                return false;
            }
            seen.push(p.file.clone());
            true
        }
        _ => true,
    });
    // 当たらなかった絵は、まとめて 1 枚の仮の PNG にし、最初に出てきた所に置く
    let unmatched: Vec<Unmatched> = hits.iter().filter_map(|h| h.2.clone()).collect();
    let mut order = Vec::new();
    let mut placed = false;
    for (_, pic, _) in hits {
        if let Some(p) = pic {
            order.push(Slot::Pic(p));
        } else if !placed {
            order.push(Slot::Placeholder);
            placed = true;
        }
    }
    if order.is_empty() {
        order.push(Slot::Placeholder);
    }
    Found { order, unmatched }
}

/// reveal の [[cut]] の pic から絵を探す。「photo:名前の一部」は storyboard-photos の写真、ほかは部品 (out/png)
pub fn slot_for(pic: &str, photo_dir: Option<&Path>, parts_dir: &Path) -> Option<Slot> {
    if let Some(want) = pic.strip_prefix("photo:") {
        let f = find_photo(want, photo_dir)?;
        return Some(Slot::Pic(Picture { kind: Kind::Photo, label: base_name(&f), file: f }));
    }
    let f = parts_dir.join(format!("{pic}.png"));
    f.exists().then(|| Slot::Pic(Picture { kind: Kind::Part, label: pic.to_string(), file: f }))
}
