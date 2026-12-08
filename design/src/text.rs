//! 文字の幅を字体の hmtx の表で測る (font.rs)。SVG の部品の大きさを文字に合わせるために使う。
use std::sync::LazyLock;

use crate::font::Font;
use crate::js::{num, r};
use crate::tokens::{font_weight, tokens, TypeStyle, Weight};

pub const FONT_REGULAR: &str = "fonts/BIZUDPGothic-Regular.ttf";
pub const FONT_BOLD: &str = "fonts/BIZUDPGothic-Bold.ttf";
/// 赤ペンの書き込みだけに使う手書き風の字体 (Klee One、OFL。2026-11-29)。幅は測らない (字の位置は始まりか終わりで置く)
pub const FONT_PEN: &str = "fonts/KleeOne-SemiBold.ttf";

struct Fonts {
    regular: Font,
    bold: Font,
}

static FONTS: LazyLock<Fonts> = LazyLock::new(|| {
    let load = |p: &str| {
        let bytes = std::fs::read(p).unwrap_or_else(|e| panic!("{p} を読めない ({e})。./run.sh fonts で取る"));
        Font::read(Box::leak(bytes.into_boxed_slice())).unwrap_or_else(|e| panic!("{p}: {e}"))
    };
    Fonts { regular: load(FONT_REGULAR), bold: load(FONT_BOLD) }
});

fn font(w: Weight) -> &'static Font {
    match w {
        Weight::Regular => &FONTS.regular,
        Weight::Bold => &FONTS.bold,
    }
}

/// 1 字の送り幅 (px)。数字は等幅の枠 (digitCellEm) にそろえる
fn advance(ch: char, s: &TypeStyle, tabular: bool) -> f64 {
    if tabular && ch.is_ascii_digit() {
        return tokens().font.digit_cell_em * s.size;
    }
    let f = font(s.weight);
    (f.advance(ch) / f.units_per_em) * s.size
}

/// 文字列の幅 (px)。字間 (tracking, em) を含む。最後の字の後ろの字間は含めない
pub fn measure(str: &str, s: &TypeStyle, tabular: bool) -> f64 {
    let mut w = 0.0;
    let mut n = 0usize;
    for ch in str.chars() {
        w += advance(ch, s, tabular);
        n += 1;
    }
    w + (n.max(1) - 1) as f64 * s.tracking * s.size
}

pub struct Metrics {
    pub descent: f64,
    pub cap_height: f64,
}

/// 字の高さの目安 (px): descent (下への深さ) と cap height
pub fn metrics(s: &TypeStyle) -> Metrics {
    let f = font(s.weight);
    let k = s.size / f.units_per_em;
    Metrics { descent: -f.descent * k, cap_height: f.cap_height * k }
}

/// XML の文字 (& < >)
pub fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Anchor {
    #[default]
    Start,
    Middle,
    End,
}

#[derive(Clone, Default)]
pub struct TextOpts {
    pub anchor: Anchor,
    pub fill: String,
    pub opacity: Option<f64>,
    pub tabular: bool,
}

impl TextOpts {
    pub fn fill(fill: &str) -> Self {
        Self { fill: fill.into(), ..Default::default() }
    }
    pub fn anchor(mut self, a: Anchor) -> Self {
        self.anchor = a;
        self
    }
    pub fn opacity(mut self, o: f64) -> Self {
        self.opacity = Some(o);
        self
    }
    pub fn tabular(mut self) -> Self {
        self.tabular = true;
        self
    }
}

/// 1 行の文字を SVG の <text> にする。tabular なら数字を 1 字ずつ等幅の枠に置く
/// (BIZ UDPGothic に tnum が無いため)
pub fn svg_text(x: f64, y: f64, str: &str, s: &TypeStyle, o: &TextOpts) -> String {
    let w = measure(str, s, o.tabular);
    let left = match o.anchor {
        Anchor::Middle => x - w / 2.0,
        Anchor::End => x - w,
        Anchor::Start => x,
    };
    let common = format!(
        "font-family=\"{}\" font-weight=\"{}\" font-size=\"{}\" fill=\"{}\"{}",
        tokens().font.family,
        num(font_weight(s.weight)),
        num(s.size),
        o.fill,
        o.opacity.map(|v| format!(" opacity=\"{}\"", num(v))).unwrap_or_default()
    );
    if !o.tabular {
        return format!("<text x=\"{}\" y=\"{}\" {common} letter-spacing=\"{}\">{}</text>", num(r(left)), num(r(y)), num(r(s.tracking * s.size)), esc(str));
    }
    // 数字のときは 1 字ずつ x を決める (数字は枠の真ん中に置く)
    let mut cx = left;
    let mut spans = String::new();
    for ch in str.chars() {
        let a = advance(ch, s, true);
        let e = esc(&ch.to_string());
        if ch.is_ascii_digit() {
            let natural = advance(ch, s, false);
            spans.push_str(&format!("<tspan x=\"{}\">{e}</tspan>", num(r(cx + (a - natural) / 2.0))));
        } else {
            spans.push_str(&format!("<tspan x=\"{}\">{e}</tspan>", num(r(cx))));
        }
        cx += a + s.tracking * s.size;
    }
    format!("<text y=\"{}\" {common}>{spans}</text>", num(r(y)))
}

/// 行を分けた文字 (\n で区切る)。y は 1 行目のベースライン
pub fn svg_lines(x: f64, y: f64, str: &str, s: &TypeStyle, o: &TextOpts) -> String {
    str.split('\n')
        .enumerate()
        .map(|(i, line)| svg_text(x, y + i as f64 * s.size * s.line_height, line, s, o))
        .collect::<Vec<_>>()
        .join("\n")
}
