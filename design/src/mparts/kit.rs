//! 動きの部品に共通の道具 (design/motion/01.md §4 の使い回す部品)。色と線は tokens (今の色 B)・角 4px・矢印 1 種類・字は BIZ UDPGothic
#![allow(unused_imports)] // 場面のファイルが kit::* で使う再輸出 (使わないものもある)
pub(crate) use crate::svg::{Ctx, Part, RectOpts, annot_box, arrow, el, line, margin, rect, tf};
pub(crate) use crate::text::{Anchor, measure, metrics, svg_text};
pub(crate) use crate::tokens::{Weight, tokens, type_style};

/// 札 (tag-generic。面の色・角 4px)。size は type_style の名前 ("xs"・"sm"・"md")。返すのは (SVG, 幅, 高さ)
pub fn tag(c: &Ctx, x: f64, y: f64, text: &str, size: &str, fill_text: &str) -> (String, f64, f64) {
    let s = type_style(size);
    let m = metrics(&s);
    let (px, py) = (24.0, 14.0);
    let w = measure(text, &s, false) + px * 2.0;
    let h = m.cap_height + py * 2.0 + 8.0;
    (format!("{}\n{}", rect(x, y, w, h, RectOpts { fill: Some(&c.p.surface), rx: Some(4.0), ..Default::default() }), svg_text(x + px, y + py + m.cap_height + 4.0, text, &s, &tf(fill_text))), w, h)
}

/// 蛍光ペンの帯 (annot-highlighter。荷物の床の色 45%)。字の行の下半分に引く
pub fn highlighter(c: &Ctx, x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { fill: Some(&c.p.cargo), opacity: Some(0.45), rx: Some(2.0), ..Default::default() })
}

/// 寸法線 (dim-line。1.5px・端は 20px の線・値つき)。横 (y を通る x1 → x2)。値は線の上の真ん中
pub fn dim_h(c: &Ctx, x1: f64, x2: f64, y: f64, label: &str) -> String {
    let t = tokens();
    let p = c.p;
    format!(
        "{}\n{}\n{}\n{}",
        line(x1, y, x2, y, &p.text, t.stroke.dimension, ""),
        line(x1, y - 10.0, x1, y + 10.0, &p.text, t.stroke.dimension, ""),
        line(x2, y - 10.0, x2, y + 10.0, &p.text, t.stroke.dimension, ""),
        svg_text((x1 + x2) / 2.0, y - 14.0, label, &type_style("xs"), &tf(&p.text).anchor(Anchor::Middle).tabular())
    )
}

/// 寸法線 (縦。x を通る y1 → y2)。値は線の右
pub fn dim_v(c: &Ctx, x: f64, y1: f64, y2: f64, label: &str) -> String {
    let t = tokens();
    let p = c.p;
    format!(
        "{}\n{}\n{}\n{}",
        line(x, y1, x, y2, &p.text, t.stroke.dimension, ""),
        line(x - 10.0, y1, x + 10.0, y1, &p.text, t.stroke.dimension, ""),
        line(x - 10.0, y2, x + 10.0, y2, &p.text, t.stroke.dimension, ""),
        svg_text(x + 16.0, (y1 + y2) / 2.0 + 10.0, label, &type_style("xs"), &tf(&p.text).tabular())
    )
}

/// チェック (12fps の手書き風の線。強調の紺)。(x, y) は 40px の箱の左上
pub fn check(c: &Ctx, x: f64, y: f64) -> String {
    format!("<polyline points=\"{},{} {},{} {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"4\" stroke-linecap=\"square\"/>", x + 8.0, y + 21.0, x + 17.0, y + 31.0, x + 34.0, y + 9.0, c.p.emphasis)
}

/// 取り消し線 (3px・字の色)
pub fn strike(c: &Ctx, x1: f64, y: f64, x2: f64) -> String {
    line(x1, y, x2, y, &c.p.text, 3.0, "")
}

// ---- 赤ペン (2026-11-29、持ち主「訂正を赤ペンで書いて捨てるの海外ぽいかもね」) ----
// Johnny Harris の書き込みの型。写真や図の上で、言ったことを赤い線で消して、横に手で書き直す。
// 色は tokens の alert (× の赤 #B3353F) を、暗くした写真の上でも読めるように明るくした赤。字は Klee One (OFL。fonts/KleeOne-SemiBold.ttf)。
// 動きは reveal の draw (左から見せる) で、書いているように見せる。効果音は付けない

/// 赤ペンの色 (写真の上。alert と同じ色相で明るく)
pub const RED_PEN: &str = "#E04A55";

/// 手で引いた消し線 (少し右上がりに揺らす。太さ 7px・端は丸)
pub fn pen_strike(x1: f64, y: f64, x2: f64) -> String {
    let w = x2 - x1;
    format!(
        "<path d=\"M{} {} C{} {} {} {} {} {}\" fill=\"none\" stroke=\"{RED_PEN}\" stroke-width=\"7\" stroke-linecap=\"round\"/>",
        crate::js::num(x1),
        crate::js::num(y + 6.0),
        crate::js::num(x1 + w * 0.35),
        crate::js::num(y - 2.0),
        crate::js::num(x1 + w * 0.7),
        crate::js::num(y + 3.0),
        crate::js::num(x2),
        crate::js::num(y - 6.0)
    )
}

/// 手で書いた字 (Klee One・SemiBold・赤ペン)。px は字の大きさ
pub fn pen_text(x: f64, y: f64, s: &str, px: f64, anchor: &str) -> String {
    format!(
        "<text x=\"{}\" y=\"{}\" font-family=\"Klee One\" font-weight=\"600\" font-size=\"{}\" fill=\"{RED_PEN}\" text-anchor=\"{anchor}\">{s}</text>",
        crate::js::num(x),
        crate::js::num(y),
        crate::js::num(px)
    )
}

/// 部品の SVG の行をつないで 1 つの部品にする
pub fn part(v: Vec<String>) -> Part {
    Part { body: v.join("\n"), ..Default::default() }
}

/// 字 (始まりで置く)
pub fn txt(x: f64, y: f64, s: &str, size: &str, fill: &str) -> String {
    svg_text(x, y, s, &type_style(size), &tf(fill))
}

/// 表のセルの字 (数は 3 桁ごとの , を付ける)
pub fn cell_text(c: &crate::svg::Cell) -> String {
    match c {
        crate::svg::Cell::S(s) => s.to_string(),
        crate::svg::Cell::N(n) => crate::js::locale(*n),
    }
}

/// 囲み (字の色の 3px の線・角 4px。塗らない)
pub fn callout_box(c: &Ctx, x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { stroke: Some(&c.p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() })
}
