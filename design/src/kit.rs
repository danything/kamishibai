//! 部品を組む汎用の道具 (作品の parts/*.toml の kind = "items" の 1 つ 1 つ)。色と線は tokens・角 4px・矢印 1 種類・字は BIZ UDPGothic。
//! 色は palette の役の名前 (text・emphasis …) で書く (#RRGGBB もそのまま使える)。
use serde::Deserialize;

use crate::svg::{Ctx, Part, RectOpts, arrow, el, line, rect, tf};
use crate::text::{Anchor, measure, metrics, svg_text};
use crate::tokens::{Weight, tokens, type_style};

/// 札 (tag-generic。面の色・角 4px)。size は type_style の名前 ("xs"・"sm"・"md")
pub fn tag(c: &Ctx, x: f64, y: f64, text: &str, size: &str, fill_text: &str) -> String {
    let s = type_style(size);
    let m = metrics(&s);
    let (px, py) = (24.0, 14.0);
    let w = measure(text, &s, false) + px * 2.0;
    let h = m.cap_height + py * 2.0 + 8.0;
    format!("{}\n{}", rect(x, y, w, h, RectOpts { fill: Some(&c.p.surface), rx: Some(4.0), ..Default::default() }), svg_text(x + px, y + py + m.cap_height + 4.0, text, &s, &tf(fill_text)))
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
        "<text x=\"{}\" y=\"{}\" font-family=\"Klee One\" font-weight=\"600\" font-size=\"{}\" fill=\"{RED_PEN}\" text-anchor=\"{anchor}\">{}</text>",
        crate::js::num(x),
        crate::js::num(y),
        crate::js::num(px),
        crate::text::esc(s)
    )
}

/// 囲み (字の色の 3px の線・角 4px。塗らない)
pub fn callout_box(c: &Ctx, x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { stroke: Some(&c.p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() })
}

/// 大きい一枚 (笑いどころ。2026-11-29): 地の色の上に、太字の大きな字を真ん中に。下に強調の色の短い線を 1 本 (札でも図でもないと分かるように)。
/// 字は xl (96px) の太字。いちばん長い行が 1600px を超えるときだけ縮める。要素は 1 つ (「一枚」) で、カットと一緒に出る
pub fn gag_card(c: &Ctx, lines: &[&str]) -> Part {
    let p = c.p;
    let mut s = type_style("xl").weight(Weight::Bold);
    let widest = lines.iter().map(|l| measure(l, &s, false)).fold(0.0, f64::max);
    if widest > 1600.0 {
        s = s.size(s.size * 1600.0 / widest);
    }
    let lh = s.size * 1.35;
    let n = lines.len() as f64;
    // 字幕 (下の端 y = 936) にかからないよう、塊の真ん中を y = 450 に置く
    let top = 450.0 - (n * lh) / 2.0 + s.size * 0.85;
    let mut v = vec![el("一枚")];
    for (i, l) in lines.iter().enumerate() {
        v.push(svg_text(960.0, top + i as f64 * lh, l, &s, &tf(&p.text).anchor(Anchor::Middle)));
    }
    let under = top + (n - 1.0) * lh + s.size * 0.45;
    v.push(line(960.0 - 80.0, under, 960.0 + 80.0, under, &p.emphasis, 6.0, ""));
    Part { body: v.join("\n"), ..Default::default() }
}

// ---- 作品の TOML の 1 つ 1 つ ([[part]] の kind = "items" の items) -----------------------------

fn d_md() -> String {
    "md".into()
}
fn d_sm() -> String {
    "sm".into()
}
fn d_text() -> String {
    "text".into()
}
fn d_start() -> String {
    "start".into()
}
fn d_pen() -> f64 {
    56.0
}

/// 部品の 1 つの描くもの。kit = "…" で種類を選ぶ
#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "kit", rename_all = "snake_case", deny_unknown_fields)]
pub enum Item {
    /// 要素の区切り (reveal の [[reveal]] の element の名前。ここから次の el までが 1 つの要素)
    El { name: String },
    /// SVG をそのまま (色は #{役の名前} で書ける。部品の svg と同じ)
    Svg { svg: String },
    /// 字 (size は xs〜xxl・weight は regular / bold・anchor は start / middle / end)
    Text {
        x: f64,
        y: f64,
        text: String,
        #[serde(default = "d_md")]
        size: String,
        #[serde(default)]
        bold: bool,
        #[serde(default = "d_text")]
        fill: String,
        #[serde(default = "d_start")]
        anchor: String,
        #[serde(default)]
        tabular: bool,
    },
    /// 四角 (塗りと線は役の名前。無ければ塗らない・線なし)
    Rect { x: f64, y: f64, w: f64, h: f64, fill: Option<String>, stroke: Option<String>, sw: Option<f64>, rx: Option<f64>, opacity: Option<f64>, dash: Option<String> },
    /// 線 (太さの既定は寸法線の 1.5px)
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        #[serde(default = "d_text")]
        stroke: String,
        sw: Option<f64>,
    },
    /// 矢印 (開いた山形の頭)
    Arrow {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        #[serde(default = "d_text")]
        stroke: String,
        sw: Option<f64>,
    },
    /// 札 (面の色・角 4px)
    Tag {
        x: f64,
        y: f64,
        text: String,
        #[serde(default = "d_sm")]
        size: String,
        #[serde(default = "d_text")]
        fill: String,
    },
    /// 蛍光ペンの帯
    Highlighter { x: f64, y: f64, w: f64, h: f64 },
    /// 寸法線 (横)
    DimH { x1: f64, x2: f64, y: f64, label: String },
    /// 寸法線 (縦)
    DimV { x: f64, y1: f64, y2: f64, label: String },
    /// チェック (40px の箱の左上)
    Check { x: f64, y: f64 },
    /// 取り消し線
    Strike { x1: f64, y: f64, x2: f64 },
    /// 赤ペンの消し線
    PenStrike { x1: f64, y: f64, x2: f64 },
    /// 赤ペンの字
    PenText {
        x: f64,
        y: f64,
        text: String,
        #[serde(default = "d_pen")]
        px: f64,
        #[serde(default = "d_start")]
        anchor: String,
    },
    /// 囲み (字の色の線)
    Callout { x: f64, y: f64, w: f64, h: f64 },
}

/// 役の名前 (text・emphasis …) なら palette の色、そうでなければそのまま (#RRGGBB)
fn color(c: &Ctx, s: &str) -> String {
    c.p.role(s).map(String::from).unwrap_or_else(|| s.to_string())
}

fn anchor(s: &str) -> Anchor {
    match s {
        "middle" => Anchor::Middle,
        "end" => Anchor::End,
        _ => Anchor::Start,
    }
}

impl Item {
    pub fn draw(&self, c: &Ctx) -> String {
        let t = tokens();
        match self {
            Item::El { name } => el(name),
            Item::Svg { svg } => crate::parts::fill(svg, c.p),
            Item::Text { x, y, text, size, bold, fill, anchor: a, tabular } => {
                let s = type_style(size).weight(if *bold { Weight::Bold } else { Weight::Regular });
                let mut o = tf(&color(c, fill)).anchor(anchor(a));
                if *tabular {
                    o = o.tabular();
                }
                svg_text(*x, *y, text, &s, &o)
            }
            Item::Rect { x, y, w, h, fill, stroke, sw, rx, opacity, dash } => {
                let (f, s) = (fill.as_deref().map(|v| color(c, v)), stroke.as_deref().map(|v| color(c, v)));
                rect(*x, *y, *w, *h, RectOpts { fill: f.as_deref(), stroke: s.as_deref(), sw: *sw, rx: *rx, opacity: *opacity, dash: dash.as_deref() })
            }
            Item::Line { x1, y1, x2, y2, stroke, sw } => line(*x1, *y1, *x2, *y2, &color(c, stroke), sw.unwrap_or(t.stroke.dimension), ""),
            Item::Arrow { x1, y1, x2, y2, stroke, sw } => arrow(*x1, *y1, *x2, *y2, &color(c, stroke), sw.unwrap_or(t.stroke.dimension)),
            Item::Tag { x, y, text, size, fill } => tag(c, *x, *y, text, size, &color(c, fill)),
            Item::Highlighter { x, y, w, h } => highlighter(c, *x, *y, *w, *h),
            Item::DimH { x1, x2, y, label } => dim_h(c, *x1, *x2, *y, label),
            Item::DimV { x, y1, y2, label } => dim_v(c, *x, *y1, *y2, label),
            Item::Check { x, y } => check(c, *x, *y),
            Item::Strike { x1, y, x2 } => strike(c, *x1, *y, *x2),
            Item::PenStrike { x1, y, x2 } => pen_strike(*x1, *y, *x2),
            Item::PenText { x, y, text, px, anchor } => pen_text(*x, *y, text, *px, anchor),
            Item::Callout { x, y, w, h } => callout_box(c, *x, *y, *w, *h),
        }
    }
}
