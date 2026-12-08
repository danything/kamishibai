//! SVG の部品。どれも 1920×1080 の透明な一枚に、置く場所に置いて書く
//! (Resolve は解像度の違う静止画を拡大して合わせるので、全画面の大きさにそろえる)。
//! 色・字体・線・角はすべて tokens.json から。
use crate::color::contrast;
use crate::js::{locale, num, r, round};
use crate::text::{Anchor, TextOpts, measure, metrics, svg_lines, svg_text};
use crate::tokens::{Palette, TypeStyle, Weight, tokens, type_style};

pub(crate) fn w() -> f64 {
    tokens().video.width
}
pub(crate) fn h() -> f64 {
    tokens().video.height
}
pub(crate) fn margin() -> f64 {
    tokens().grid.margin
}

pub struct Ctx<'a> {
    pub p: &'a Palette,
}

#[derive(Default, Clone)]
pub struct Part {
    pub body: String,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub bg: bool,
}

impl Part {
    fn body(body: String) -> Self {
        Part { body, ..Default::default() }
    }
}

// ---- 小さな道具 -------------------------------------------------------------

#[derive(Default)]
pub struct RectOpts<'a> {
    pub fill: Option<&'a str>,
    pub stroke: Option<&'a str>,
    pub sw: Option<f64>,
    pub rx: Option<f64>,
    pub opacity: Option<f64>,
    pub dash: Option<&'a str>,
}

pub fn rect(x: f64, y: f64, rw: f64, rh: f64, a: RectOpts) -> String {
    let t = tokens();
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\"{}{}{}/>",
        num(r(x)),
        num(r(y)),
        num(r(rw)),
        num(r(rh)),
        num(a.rx.unwrap_or(t.radius.all)),
        a.fill.unwrap_or("none"),
        a.stroke.filter(|s| !s.is_empty()).map(|s| format!(" stroke=\"{s}\" stroke-width=\"{}\"", num(a.sw.unwrap_or(t.stroke.hairline)))).unwrap_or_default(),
        a.opacity.map(|o| format!(" opacity=\"{}\"", num(o))).unwrap_or_default(),
        a.dash.filter(|d| !d.is_empty()).map(|d| format!(" stroke-dasharray=\"{d}\"")).unwrap_or_default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn line(x1: f64, y1: f64, x2: f64, y2: f64, stroke: &str, sw: f64, extra: &str) -> String {
    format!(
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke}\" stroke-width=\"{}\"{}{extra}/>",
        num(r(x1)),
        num(r(y1)),
        num(r(x2)),
        num(r(y2)),
        num(sw),
        if extra.contains("stroke-linecap") { "" } else { " stroke-linecap=\"butt\"" },
    )
}

/// 矢印は 1 種類: 開いた山形の頭。線と同じ太さ
pub(crate) fn arrow(x1: f64, y1: f64, x2: f64, y2: f64, stroke: &str, sw: f64) -> String {
    let a = (y2 - y1).atan2(x2 - x1);
    let l = tokens().arrow.head_length;
    let t = (tokens().arrow.head_angle * std::f64::consts::PI) / 180.0;
    let p1 = [x2 - l * (a - t).cos(), y2 - l * (a - t).sin()];
    let p2 = [x2 - l * (a + t).cos(), y2 - l * (a + t).sin()];
    format!(
        "{}<polyline points=\"{},{} {},{} {},{}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\" stroke-linejoin=\"miter\"/>",
        line(x1, y1, x2, y2, stroke, sw, ""),
        num(r(p1[0])),
        num(r(p1[1])),
        num(r(x2)),
        num(r(y2)),
        num(r(p2[0])),
        num(r(p2[1])),
        num(sw)
    )
}

pub(crate) fn tf(fill: &str) -> TextOpts {
    TextOpts::fill(fill)
}

// ---- 地と質感 ---------------------------------------------------------------

/// 紙のざらつき (Vox の型)。不透明度は tokens の grain
pub fn grain(c: &Ctx) -> Part {
    // ノイズを「点の濃さ」にだけ使い、色は字の色 (明るい地では暗い繊維、暗い地では明るい粒)。
    // 地の平均の明るさはほとんど変わらない。id は色ごとに分ける (1 枚に違う色の部品を並べるため)
    let id = format!("grain{}", &c.p.text[1..]);
    Part::body(format!(
        "<filter id=\"{id}\" x=\"0\" y=\"0\" width=\"100%\" height=\"100%\"><feTurbulence type=\"fractalNoise\" baseFrequency=\"0.9\" numOctaves=\"2\" seed=\"7\"/><feColorMatrix type=\"matrix\" values=\"0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  1.6 0 0 0 -0.75\" result=\"specks\"/><feFlood flood-color=\"{}\" result=\"ink\"/><feComposite in=\"ink\" in2=\"specks\" operator=\"in\"/></filter>\n<rect width=\"{}\" height=\"{}\" filter=\"url(#{id})\" opacity=\"{}\"/>",
        c.p.text,
        num(w()),
        num(h()),
        num(tokens().color.opacity.grain)
    ))
}

/// 背景 (地の色 + 下にごく薄いグラデーション 1 つ + ざらつき)
pub fn background(c: &Ctx) -> Part {
    let p = c.p;
    let id = format!("bgGrad{}{}", &p.bg[1..], &p.surface[1..]);
    let amount = if p.dark { 0.18 } else { 0.35 };
    Part::body(format!(
        "<defs><linearGradient id=\"{id}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{s}\" stop-opacity=\"0\"/><stop offset=\"1\" stop-color=\"{s}\" stop-opacity=\"{}\"/></linearGradient></defs>\n<rect width=\"{W}\" height=\"{H}\" fill=\"{}\"/><rect width=\"{W}\" height=\"{H}\" fill=\"url(#{id})\"/>\n{}",
        num(amount),
        p.bg,
        grain(c).body,
        s = p.surface,
        W = num(w()),
        H = num(h()),
    ))
}

// ---- 章の題 -----------------------------------------------------------------

/// 章の題 (左上に小さく)。章の頭の 1.5〜2 秒、声なしで出す
pub fn chapter_corner(c: &Ctx, no: &str, title: &str) -> Part {
    let p = c.p;
    let num_s = type_style("sm").weight(Weight::Bold).tracking(0.08);
    let title_s = type_style("lg");
    let x = margin();
    let y0 = 120.0; // YouTube の上の帯 (96px) より下
    let num_base = y0 + metrics(&num_s).cap_height;
    let rule_y = num_base + 20.0;
    let title_base = rule_y + 20.0 + metrics(&title_s).cap_height;
    Part::body(format!(
        "{}\n{}\n{}",
        svg_text(x, num_base, no, &num_s, &tf(&p.emphasis).tabular()),
        line(x, rule_y, x + 48.0, rule_y, &p.text_muted, tokens().stroke.rule, ""),
        svg_text(x, title_base, title, &title_s, &tf(&p.text))
    ))
}

/// 章の題 (全面)。章の切れ目のカード
pub fn chapter_full(c: &Ctx, no: &str, title: &str, sub: Option<&str>) -> Part {
    let p = c.p;
    let t = tokens();
    let num_s = type_style("sm").weight(Weight::Bold).tracking(0.08);
    let title_s = type_style("xl");
    let sub_s = type_style("md");
    let x = margin() + t.grid.column_width + t.grid.gutter; // 2 列目から
    let num_base = 430.0;
    let rule_y = num_base + 28.0;
    let title_base = rule_y + 36.0 + metrics(&title_s).cap_height;
    let sub_base = title_base + 40.0 + metrics(&sub_s).cap_height;
    Part {
        bg: true,
        body: format!(
            "{}\n{}\n{}\n{}\n{}",
            background(c).body,
            svg_text(x, num_base, no, &num_s, &tf(&p.emphasis).tabular()),
            line(x, rule_y, x + 64.0, rule_y, &p.text_muted, t.stroke.rule, ""),
            svg_text(x, title_base, title, &title_s, &tf(&p.text)),
            sub.map(|s| svg_text(x, sub_base, s, &sub_s, &tf(&p.text_muted))).unwrap_or_default()
        ),
        ..Default::default()
    }
}

// ---- 文字 -------------------------------------------------------------------

/// ロワーサード (下の名札)。帯は敷かず、左に縦の線 1 本
pub fn lower_third(c: &Ctx, label: &str, main: &str) -> Part {
    let p = c.p;
    let s = &tokens().stroke;
    let lab = type_style("sm");
    let mn = type_style("lg");
    let x = margin();
    let bottom = 760.0; // 字幕 (上の端 約 800) より上
    let main_base = bottom - metrics(&mn).descent;
    let lab_base = main_base - metrics(&mn).cap_height - 20.0;
    let top = lab_base - metrics(&lab).cap_height;
    Part::body(format!(
        "{}\n{}\n{}",
        line(x + s.emphasis / 2.0, top - 4.0, x + s.emphasis / 2.0, bottom, &p.emphasis, s.emphasis, ""),
        svg_text(x + 28.0, lab_base, label, &lab, &tf(&p.text_muted)),
        svg_text(x + 28.0, main_base, main, &mn, &tf(&p.text))
    ))
}

/// 字の数 (空白は数えない。字幕の 13 字の決まり)
pub fn chars(s: &str) -> usize {
    s.chars().filter(|c| !crate::js::is_space(*c)).count()
}

/// 字幕。2 行まで・1 行 13 字まで。下の端を subtitle.position.bottom に
pub fn subtitle(c: &Ctx, text: &str) -> Part {
    if crate::tokens::sub_plate().is_some() {
        return subtitle_lines(c, text, &[]);
    }
    let t = tokens();
    let s = crate::tokens::sub_style();
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.len() > t.subtitle.max_lines {
        panic!("字幕は {} 行まで: {text}", t.subtitle.max_lines);
    }
    for l in &lines {
        if chars(l) > t.subtitle.max_chars_per_line {
            eprintln!("字幕の 1 行が {} 字を超える: {l}", t.subtitle.max_chars_per_line);
        }
    }
    let last_base = t.subtitle.position.bottom - metrics(&s).descent;
    let first_base = last_base - (lines.len() - 1) as f64 * s.size * s.line_height;
    Part::body(svg_lines(t.subtitle.position.x, first_base, text, &s, &tf(&c.p.text).anchor(Anchor::Middle)))
}

/// 行の中のルビを付ける語 (長い語を先に・重ならないように)。返すのは (語の頭の字の位置, 語, 読み)
fn ruby_hits(line: &str, ruby: &[(String, String)]) -> Vec<(usize, String, String)> {
    let a: Vec<char> = line.chars().collect();
    let mut words: Vec<&(String, String)> = ruby.iter().collect();
    words.sort_by_key(|w| std::cmp::Reverse(w.0.chars().count()));
    let mut used = vec![false; a.len()];
    let mut out = Vec::new();
    for (w, r) in words {
        let wc: Vec<char> = w.chars().collect();
        if wc.is_empty() {
            continue;
        }
        let mut i = 0;
        while i + wc.len() <= a.len() {
            if a[i..i + wc.len()] == wc[..] && !used[i..i + wc.len()].iter().any(|u| *u) {
                used[i..i + wc.len()].iter_mut().for_each(|u| *u = true);
                out.push((i, w.clone(), r.clone()));
                i += wc.len();
            } else {
                i += 1;
            }
        }
    }
    out.sort_by_key(|h| h.0);
    out
}

/// 字幕 (ルビつき)。ruby は (語, 読み)。語の真ん中の上に、字幕の字の subtitle.ruby.scale 倍の字で読みを置く。
/// 下の行にルビが付くときは、上の行の字と重ならないように行の間を空ける (下の端は subtitle.position.bottom のまま)。
/// ルビが 1 つも当たらなければ subtitle と同じ
pub fn subtitle_ruby(c: &Ctx, text: &str, ruby: &[(String, String)]) -> Part {
    let t = tokens();
    let lines: Vec<&str> = text.split('\n').collect();
    let hits: Vec<Vec<(usize, String, String)>> = lines.iter().map(|l| ruby_hits(l, ruby)).collect();
    if crate::tokens::sub_plate().is_some() {
        return subtitle_lines(c, text, ruby);
    }
    if hits.iter().all(|h| h.is_empty()) {
        return subtitle(c, text);
    }
    let s = crate::tokens::sub_style();
    let rs = s.size(s.size * t.subtitle.ruby.scale);
    let (m, rm) = (metrics(&s), metrics(&rs));
    // 漢字・仮名の上の端は、ベースラインから字の大きさの約 0.88 倍 (BIZ UDPGothic の ascent)
    let top = 0.88;
    let ruby_base_above = s.size * top + t.subtitle.ruby.gap + rm.descent; // 行のベースライン → ルビのベースライン
    let ruby_height = ruby_base_above + rs.size * top; // 行のベースライン → ルビの上の端
    let step = s.size * s.line_height;
    // 下の行から上へ、ベースラインを決める
    let mut bases = vec![0.0; lines.len()];
    bases[lines.len() - 1] = t.subtitle.position.bottom - m.descent;
    for i in (0..lines.len() - 1).rev() {
        let need = if hits[i + 1].is_empty() { step } else { step.max(m.descent + 6.0 + ruby_height) };
        bases[i] = bases[i + 1] - need;
    }
    let x = t.subtitle.position.x;
    let o = tf(&c.p.text).anchor(Anchor::Middle);
    let mut parts = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        parts.push(svg_text(x, bases[i], line, &s, &o));
        let left = x - measure(line, &s, false) / 2.0;
        let a: Vec<char> = line.chars().collect();
        for (at, w, r) in &hits[i] {
            let pre: String = a[..*at].iter().collect();
            let wx = left + if pre.is_empty() { 0.0 } else { measure(&pre, &s, false) + s.tracking * s.size };
            let cx = wx + measure(w, &s, false) / 2.0;
            parts.push(svg_text(cx, bases[i] - ruby_base_above, r, &rs, &o));
        }
    }
    Part::body(parts.join("\n"))
}

/// 字幕 (板つき。tokens.json の subtitle.plate)。行ごとに、暗い場面の地の色を半透明にした角丸の板を敷き、
/// 字は明るい色 (暗い場面の字の色 = 地の色) にする。ルビの付く行は板の上を広げてルビを板の中に収める。
/// 字には薄い影を足す (太い縁取りは使わない)。下の端 (最後の行のベースライン) は板なしと同じ
fn subtitle_lines(c: &Ctx, text: &str, ruby: &[(String, String)]) -> Part {
    subtitle_lines_with(c, text, ruby, None, true)
}

/// ルビの無い字幕 n 行の、行のベースライン (上から) と、ベースラインから板 (板が無ければ字) の上の端・下の端までの長さ。
/// subtitle_lines_with と同じ置き方 (最後の行の下の端を subtitle.position.bottom に・板と板の間は 4px 以上)。目安と Fusion のテンプレートが使う
pub fn subtitle_rows(n: usize) -> (Vec<f64>, f64, f64) {
    let t = tokens();
    let s = crate::tokens::sub_style();
    let m = metrics(&s);
    let pad_y = crate::tokens::sub_plate().map(|pl| pl.pad_y_em * s.size).unwrap_or(0.0);
    let (above, below) = (s.size * 0.88 + pad_y, m.descent + pad_y);
    let step = s.size * s.line_height;
    let n = n.max(1);
    let mut bases = vec![0.0; n];
    bases[n - 1] = t.subtitle.position.bottom - m.descent;
    for i in (0..n - 1).rev() {
        bases[i] = bases[i + 1] - step.max(below + 4.0 + above);
    }
    (bases, above, below)
}

/// 板つきの字幕で、字の色を替える (話者ごとの字幕の色。2026-11-30)。plates = false なら板と影を描かない (字の点だけ。読めるかを測るとき)
pub fn subtitle_lines_with(c: &Ctx, text: &str, ruby: &[(String, String)], fg_over: Option<&str>, plates_on: bool) -> Part {
    let t = tokens();
    let Some(pl) = crate::tokens::sub_plate() else { return subtitle(c, text) };
    // 板と字の色は、その絵の色の候補 (暗い場面の変種でも元の候補) から取る。暗い場面でも板は同じ
    let base_p = crate::tokens::palette(Some(&c.p.name)).unwrap_or_else(|_| c.p.clone());
    let plate_fill = base_p.dark_scene.clone().unwrap_or(base_p.text.clone());
    let fg = fg_over.map(String::from).unwrap_or_else(|| crate::tokens::dark_variant(&base_p).text);
    let s = crate::tokens::sub_style();
    let rs = s.size(s.size * t.subtitle.ruby.scale);
    let lines: Vec<&str> = text.split('\n').collect();
    let hits: Vec<Vec<(usize, String, String)>> = lines.iter().map(|l| ruby_hits(l, ruby)).collect();
    let (m, rm) = (metrics(&s), metrics(&rs));
    // 漢字・仮名の上の端は、ベースラインから字の大きさの約 0.88 倍 (BIZ UDPGothic の ascent)
    let top = 0.88;
    let (pad_x, pad_y) = (pl.pad_x_em * s.size, pl.pad_y_em * s.size);
    let ruby_base_above = s.size * top + t.subtitle.ruby.gap + rm.descent;
    let ruby_height = ruby_base_above + rs.size * top;
    // 行のベースラインから板の上の端まで (ルビの行は広げる)・下の端まで
    let above = |i: usize| if hits[i].is_empty() { s.size * top } else { ruby_height } + pad_y;
    let below = m.descent + pad_y;
    let step = s.size * s.line_height;
    let mut bases = vec![0.0; lines.len()];
    bases[lines.len() - 1] = t.subtitle.position.bottom - m.descent;
    for i in (0..lines.len() - 1).rev() {
        // 板と板の間を 4px 以上空ける
        bases[i] = bases[i + 1] - step.max(below + 4.0 + above(i + 1));
    }
    let x = t.subtitle.position.x;
    let o = tf(&fg).anchor(Anchor::Middle);
    let mut plates = Vec::new();
    let mut texts = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let lw = measure(line, &s, false);
        let left = x - lw / 2.0;
        // ルビが行より広いときは、板もルビの幅まで広げる
        let a: Vec<char> = line.chars().collect();
        let (mut l, mut r_) = (left, left + lw);
        let mut rubies = Vec::new();
        for (at, w, rd) in &hits[i] {
            let pre: String = a[..*at].iter().collect();
            let wx = left + if pre.is_empty() { 0.0 } else { measure(&pre, &s, false) + s.tracking * s.size };
            let cx = wx + measure(w, &s, false) / 2.0;
            let rw = measure(rd, &rs, false);
            l = l.min(cx - rw / 2.0);
            r_ = r_.max(cx + rw / 2.0);
            rubies.push(svg_text(cx, bases[i] - ruby_base_above, rd, &rs, &o));
        }
        let (y0, y1) = (bases[i] - above(i), bases[i] + below);
        plates.push(rect(l - pad_x, y0, r_ - l + pad_x * 2.0, y1 - y0, RectOpts { fill: Some(&plate_fill), opacity: Some(pl.opacity), rx: Some(pl.radius_em * s.size), ..Default::default() }));
        texts.push(svg_text(x, bases[i], line, &s, &o));
        texts.extend(rubies);
    }
    if !plates_on {
        return Part::body(texts.join("\n"));
    }
    let shadow = if pl.shadow_blur > 0.0 && pl.shadow_opacity > 0.0 {
        format!(
            "<filter id=\"subshadow\" x=\"-10%\" y=\"-30%\" width=\"120%\" height=\"160%\"><feDropShadow dx=\"0\" dy=\"1\" stdDeviation=\"{}\" flood-color=\"{plate_fill}\" flood-opacity=\"{}\"/></filter>",
            num(pl.shadow_blur / 2.0),
            num(pl.shadow_opacity)
        )
    } else {
        String::new()
    };
    let group = if shadow.is_empty() { "<g>".to_string() } else { "<g filter=\"url(#subshadow)\">".to_string() };
    Part::body(format!("{shadow}\n{}\n{group}\n{}\n</g>", plates.join("\n"), texts.join("\n")))
}

/// 出典 (左下に小さく)
pub fn source_note(c: &Ctx, text: &str) -> Part {
    let s = type_style("xs");
    Part::body(svg_text(margin(), tokens().subtitle.position.bottom - metrics(&s).descent, text, &s, &tf(&c.p.text_muted)))
}

/// 蛍光ペンの強調 (Vox の型)。語の下半分に cargo の面を引く
pub fn highlighter(c: &Ctx, before: &str, mark: &str, after: &str) -> Part {
    let p = c.p;
    let s = type_style("lg");
    let x = margin();
    let base = 540.0;
    let w0 = measure(before, &s, false);
    let gap = s.tracking * s.size;
    let w1 = measure(mark, &s, false);
    let m = metrics(&s);
    let hx = x + w0 + if before.is_empty() { 0.0 } else { gap } - 6.0;
    Part::body(format!(
        "{}\n{}",
        rect(
            hx,
            base - m.cap_height * 0.55,
            w1 + 12.0,
            m.cap_height * 0.55 + m.descent * 0.9,
            RectOpts { fill: Some(&p.cargo), opacity: Some(tokens().color.opacity.highlighter), rx: Some(0.0), ..Default::default() }
        ),
        svg_text(x, base, &format!("{before}{mark}{after}"), &s, &tf(&p.text))
    ))
}

// ---- 吹き出し・注記・凡例 -------------------------------------------------------

/// 吹き出し。struck なら取り消し線を引いて薄くする (大きな × は使わない)
pub fn bubble(c: &Ctx, text: &str, struck: bool) -> Part {
    let p = c.p;
    let t = tokens();
    let s = type_style("md");
    let pad_x = 40.0;
    let pad_y = 28.0;
    let bw = measure(text, &s, false) + pad_x * 2.0;
    let m = metrics(&s);
    let bh = m.cap_height + m.descent + pad_y * 2.0 + 8.0;
    let x = 560.0;
    let y = 280.0;
    let base = y + pad_y + m.cap_height + 4.0;
    let tail =
        format!("<path d=\"M{},{} L{},{} L{},{} Z\" fill=\"{}\"/>", num(r(x + 56.0)), num(r(y + bh - 1.0)), num(r(x + 56.0)), num(r(y + bh + 28.0)), num(r(x + 92.0)), num(r(y + bh - 1.0)), p.surface);
    let text_opacity = if struck { t.color.opacity.disabled } else { 1.0 };
    let strike = if struck { line(x + pad_x - 6.0, base - m.cap_height * 0.4, x + bw - pad_x + 6.0, base - m.cap_height * 0.4, &p.text, t.stroke.emphasis, "") } else { String::new() };
    Part::body(format!(
        "{}{tail}\n{}\n{strike}",
        rect(x, y, bw, bh, RectOpts { fill: Some(&p.surface), ..Default::default() }),
        svg_text(x + pad_x, base, text, &s, &tf(&p.text).opacity(text_opacity))
    ))
}

/// 注記の枠: 見せたい所を角丸の線で囲み、引き出し線で言葉を付ける
pub fn callout(c: &Ctx, bx: [f64; 4], label: &str, to_right: bool) -> Part {
    let p = c.p;
    let t = tokens();
    let [bx, by, bw, bh] = bx;
    let s = type_style("sm");
    let sx = if to_right { bx + bw } else { bx };
    let ex = if to_right { sx + 120.0 } else { sx - 120.0 };
    let ey = by - 40.0;
    let tx = if to_right { ex + 16.0 } else { ex - 16.0 };
    Part::body(format!(
        "{}\n<polyline points=\"{},{} {},{} {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>\n<circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"{}\"/>\n{}",
        rect(bx, by, bw, bh, RectOpts { stroke: Some(&p.text), sw: Some(3.0), ..Default::default() }),
        num(r(sx)),
        num(r(by + bh / 2.0)),
        num(r(sx + (ex - sx) / 2.0)),
        num(r(ey)),
        num(r(ex)),
        num(r(ey)),
        p.text,
        num(t.stroke.dimension),
        num(r(ex)),
        num(r(ey)),
        p.text,
        svg_text(tx, ey + metrics(&s).cap_height / 2.0, label, &s, &tf(&p.text).anchor(if to_right { Anchor::Start } else { Anchor::End }))
    ))
}

/// 凡例 (四角の見本 + 言葉)。右上に置く。色は役の名前 (people・cargo) か "disabled"
pub fn legend(c: &Ctx, items: &[(&str, &str)]) -> Part {
    let p = c.p;
    let s = type_style("sm");
    let sw = 28.0;
    let row_h = 56.0;
    let widest = items.iter().map(|(l, _)| measure(l, &s, false)).fold(f64::NEG_INFINITY, f64::max);
    let x = w() - margin() - (sw + 16.0 + widest);
    let y = 140.0;
    Part::body(
        items
            .iter()
            .enumerate()
            .map(|(i, (label, color))| {
                let yy = y + i as f64 * row_h;
                let disabled = *color == "disabled";
                let fill = if disabled { p.text_muted.as_str() } else { p.role(color).unwrap_or("") };
                let op = if disabled { tokens().color.opacity.disabled } else { 1.0 };
                format!(
                    "{}\n{}",
                    rect(x, yy, sw, sw, RectOpts { fill: Some(fill), opacity: Some(op), ..Default::default() }),
                    svg_text(x + sw + 16.0, yy + sw / 2.0 + metrics(&s).cap_height / 2.0, label, &s, &tf(&p.text))
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// チェックリスト。checked 個目までチェックが付いた形
pub fn checklist(c: &Ctx, items: &[&str], checked: usize) -> Part {
    let p = c.p;
    let t = tokens();
    let s = type_style("md");
    let bx = 40.0;
    let row_h = 96.0;
    let x = margin() + t.grid.column_width + t.grid.gutter;
    let y = 250.0;
    Part::body(
        items
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let yy = y + i as f64 * row_h;
                let check = if i < checked {
                    format!(
                        "<polyline points=\"{},{} {},{} {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"4\" stroke-linecap=\"square\"/>",
                        num(r(x + 8.0)),
                        num(r(yy + 21.0)),
                        num(r(x + 17.0)),
                        num(r(yy + 31.0)),
                        num(r(x + 34.0)),
                        num(r(yy + 9.0)),
                        p.emphasis
                    )
                } else {
                    String::new()
                };
                format!(
                    "{}{check}\n{}",
                    rect(x, yy, bx, bx, RectOpts { stroke: Some(&p.text_muted), sw: Some(t.stroke.rule), ..Default::default() }),
                    svg_text(x + bx + 28.0, yy + bx / 2.0 + metrics(&s).cap_height / 2.0, &format!("{}. {label}", i + 1), &s, &tf(&p.text))
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

// ---- 寸法・表・グラフ ------------------------------------------------------------

/// 寸法線 (横)。端は短い縦線、数字は線の上
pub fn dimension(c: &Ctx, x1: f64, x2: f64, y: f64, label: &str) -> String {
    let p = c.p;
    let d = tokens().stroke.dimension;
    let s = type_style("sm");
    format!(
        "{}\n{}{}\n{}",
        line(x1, y, x2, y, &p.text, d, ""),
        line(x1, y - 10.0, x1, y + 10.0, &p.text, d, ""),
        line(x2, y - 10.0, x2, y + 10.0, &p.text, d, ""),
        svg_text((x1 + x2) / 2.0, y - 16.0, label, &s, &tf(&p.text).anchor(Anchor::Middle).tabular())
    )
}

/// 寸法線 (縦)。数字は線の横
pub fn dimension_v(c: &Ctx, x: f64, y1: f64, y2: f64, label: &str, left: bool) -> String {
    let p = c.p;
    let d = tokens().stroke.dimension;
    let s = type_style("sm");
    let tx = if left { x - 20.0 } else { x + 20.0 };
    format!(
        "{}\n{}{}\n{}",
        line(x, y1, x, y2, &p.text, d, ""),
        line(x - 10.0, y1, x + 10.0, y1, &p.text, d, ""),
        line(x - 10.0, y2, x + 10.0, y2, &p.text, d, ""),
        svg_text(tx, (y1 + y2) / 2.0 + metrics(&s).cap_height / 2.0, label, &s, &tf(&p.text).anchor(if left { Anchor::End } else { Anchor::Start }).tabular())
    )
}

#[derive(Clone)]
pub enum Cell {
    S(&'static str),
    N(f64),
}

impl Cell {
    fn text(&self) -> String {
        match self {
            Cell::S(s) => s.to_string(),
            Cell::N(n) => locale(*n),
        }
    }
}

pub struct Table {
    pub head: Vec<&'static str>,
    pub rows: Vec<Vec<Cell>>,
    pub answer: Option<Vec<Cell>>,
    pub unit: Option<&'static str>,
    pub y: Option<f64>,
}

/// 表。見出しの行は小さく薄く、数字は右揃えで等幅の枠に、答えの行は太く強調の色。
/// 縦の罫線は引かない。地は surface の面 1 枚
pub fn table(c: &Ctx, a: &Table) -> Part {
    table_anim(c, a, &[])
}

/// 行の数 (答えの行を含む)
pub fn table_rows(a: &Table) -> usize {
    a.rows.len() + usize::from(a.answer.is_some())
}

/// 表 (動きつき)。rows_p は行ごとの進み (0..1。足りない行は 1)。行はフェードしながら上から rowRise px 下りてくる。
/// 答えの行の数 (最後の列) は、行が出るのと同じ進みで数え上げる。見出しと枠は最初から出す
pub fn table_anim(c: &Ctx, a: &Table, rows_p: &[f64]) -> Part {
    let rise = tokens().motion.anim.row_rise;
    let rp = |k: usize| crate::tokens::ease_out(rows_p.get(k).copied().unwrap_or(1.0));
    let wrap_row = |k: usize, body: String| -> String {
        let e = rp(k);
        if e >= 1.0 { body } else { format!("<g opacity=\"{}\" transform=\"translate(0 {})\">{body}</g>", num((e * 1000.0).round() / 1000.0), num((-rise * (1.0 - e) * 10.0).round() / 10.0)) }
    };
    let p = c.p;
    let t = tokens();
    let hs = type_style("sm");
    let bs = type_style("md");
    let ans = type_style("lg");
    let cols = a.head.len();
    let get = |row: &[Cell], i: usize| row.get(i).map(|c| c.text()).unwrap_or_default();
    let widths: Vec<f64> = (0..cols)
        .map(|i| {
            let mut all = vec![measure(a.head.get(i).copied().unwrap_or(""), &hs, false)];
            all.extend(a.rows.iter().map(|row| measure(&get(row, i), &bs, true)));
            if let Some(an) = &a.answer {
                all.push(measure(&get(an, i), &ans, true));
            }
            all.into_iter().fold(f64::NEG_INFINITY, f64::max)
        })
        .collect();
    let col_gap = 72.0;
    let pad = 48.0;
    let table_w = widths.iter().sum::<f64>() + col_gap * (cols as f64 - 1.0);
    let panel_w = table_w + pad * 2.0;
    // 上に寄せた表 (y が 260 より上) は、章の題 (左上。x 96〜約 520) と重ならないよう、右に寄せる (右の安全域は守る)
    let centered = (w() - panel_w) / 2.0;
    let x0 = if a.y.unwrap_or(260.0) < 260.0 { centered.max(560.0).min(w() - tokens().safe_area.title.x - panel_w).max(centered) } else { centered };
    let y0 = a.y.unwrap_or(260.0);
    let head_h = 64.0;
    let row_h = 84.0;
    let ans_h = if a.answer.is_some() { 112.0 } else { 0.0 };
    let panel_h = pad + head_h + row_h * a.rows.len() as f64 + ans_h + pad - 16.0;
    let col_x = |i: usize| x0 + pad + widths[..i].iter().fold(0.0, |s, w| s + w) + col_gap * i as f64;
    let text_at = |i: usize, y: f64, v: &str, s: &TypeStyle, fill: &str| {
        if i > 0 { svg_text(col_x(i) + widths[i], y, v, s, &tf(fill).anchor(Anchor::End).tabular()) } else { svg_text(col_x(i), y, v, s, &tf(fill)) }
    };
    let mut parts = vec![rect(x0, y0, panel_w, panel_h, RectOpts { fill: Some(&p.surface), ..Default::default() })];
    let head_base = y0 + pad + metrics(&hs).cap_height;
    for (i, hd) in a.head.iter().enumerate() {
        parts.push(text_at(i, head_base, hd, &hs, &p.text_muted));
    }
    let mut y = y0 + pad + head_h;
    parts.push(line(x0 + pad, y - 16.0, x0 + panel_w - pad, y - 16.0, &p.text_muted, t.stroke.hairline, ""));
    for (k, row) in a.rows.iter().enumerate() {
        let base = y + row_h / 2.0 + metrics(&bs).cap_height / 2.0 - 8.0;
        let mut body = Vec::new();
        for (i, v) in row.iter().enumerate() {
            body.push(text_at(i, base, &v.text(), &bs, &p.text));
        }
        y += row_h;
        body.push(line(x0 + pad, y - 8.0, x0 + panel_w - pad, y - 8.0, &p.text, t.stroke.hairline, &format!(" opacity=\"{}\"", num(t.color.opacity.grid_line))));
        parts.push(wrap_row(k, body.join("\n")));
    }
    if let Some(an) = &a.answer {
        let k = a.rows.len();
        let mut body = vec![line(x0 + pad, y, x0 + panel_w - pad, y, &p.text, t.stroke.rule, "")];
        let base = y + ans_h / 2.0 + metrics(&ans).cap_height / 2.0;
        let last = an.len().saturating_sub(1);
        for (i, v) in an.iter().enumerate() {
            // 答えの行の最後の列 (差・合計) は数え上げる。「約 」「−」などの字はそのまま
            let s = v.text();
            let shown = if i == last && i > 0 {
                let pr = rows_p.get(k).copied().unwrap_or(1.0);
                let start = s.find(|ch: char| ch.is_ascii_digit()).unwrap_or(s.len());
                let end = s.rfind(|ch: char| ch.is_ascii_digit()).map(|e| e + 1).unwrap_or(s.len());
                if start < end { format!("{}{}{}", &s[..start], count_text(&s[start..end], pr), &s[end..]) } else { s }
            } else {
                s
            };
            body.push(text_at(i, base, &shown, &ans, if i == 0 { &p.text } else { &p.emphasis }));
        }
        parts.push(wrap_row(k, body.join("\n")));
    }
    if let Some(u) = a.unit {
        parts.push(svg_text(x0 + panel_w, y0 + panel_h + 44.0, u, &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::End)));
    }
    Part::body(parts.join("\n"))
}

pub struct Series {
    pub label: &'static str,
    pub per_x: f64,
    pub color: &'static str,
}

pub struct Chart {
    pub x_max: f64,
    pub x_step: f64,
    pub x_unit: &'static str,
    pub y_max: f64,
    pub y_step: f64,
    pub y_unit: &'static str,
    pub series: Vec<Series>,
    pub threshold: Option<(f64, &'static str)>,
}

/// 折れ線のグラフの枠: 軸・目盛り・補助線・系列・しきい値・交点
pub fn chart(c: &Ctx, a: &Chart) -> Part {
    let p = c.p;
    let t = tokens();
    let ts = type_style("xs");
    let ls = type_style("sm");
    let (l, rr, top, b) = (340.0, w() - margin() - 200.0, 200.0, 800.0);
    let xf = |v: f64| l + ((rr - l) * v) / a.x_max;
    let yf = |v: f64| b - ((b - top) * v) / a.y_max;
    let mut parts = Vec::new();
    let mut v = 0.0;
    while v <= a.y_max {
        parts.push(line(l, yf(v), rr, yf(v), &p.text, t.stroke.hairline, &format!(" opacity=\"{}\"", num(t.color.opacity.grid_line))));
        parts.push(svg_text(l - 20.0, yf(v) + metrics(&ts).cap_height / 2.0, &locale(v), &ts, &tf(&p.text_muted).anchor(Anchor::End).tabular()));
        v += a.y_step;
    }
    let mut v = 0.0;
    while v <= a.x_max {
        parts.push(svg_text(xf(v), b + 48.0, &locale(v), &ts, &tf(&p.text_muted).anchor(Anchor::Middle).tabular()));
        v += a.x_step;
    }
    parts.push(line(l, b, rr, b, &p.text_muted, t.stroke.dimension, ""));
    parts.push(svg_text(rr, b + 96.0, a.x_unit, &ts, &tf(&p.text_muted).anchor(Anchor::End)));
    parts.push(svg_text(l - 20.0, top - 40.0, a.y_unit, &ts, &tf(&p.text_muted).anchor(Anchor::End)));
    if let Some((tv, tl)) = a.threshold {
        parts.push(line(l, yf(tv), rr, yf(tv), &p.emphasis, t.stroke.dimension, " stroke-dasharray=\"10 8\""));
        // 線の左の端の上に (系列の線と重ならない所)
        parts.push(svg_text(l + 16.0, yf(tv) - 16.0, tl, &ls, &tf(&p.emphasis)));
    }
    for s in &a.series {
        let x_end = a.x_max.min(a.y_max / s.per_x);
        let color = p.role(s.color).unwrap_or("");
        parts.push(line(xf(0.0), yf(0.0), xf(x_end), yf(x_end * s.per_x), color, t.stroke.car_line, " stroke-linecap=\"round\""));
        parts.push(svg_text(xf(x_end) + 16.0, yf(x_end * s.per_x) + metrics(&ls).cap_height / 2.0 + if x_end < a.x_max { 24.0 } else { 0.0 }, s.label, &ls, &tf(color)));
        if let Some((tv, _)) = a.threshold {
            let cx = tv / s.per_x;
            parts.push(line(xf(cx), yf(tv), xf(cx), b, color, t.stroke.hairline, " stroke-dasharray=\"4 6\""));
            parts.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"9\" fill=\"{}\"/>", num(r(xf(cx))), num(r(yf(tv))), p.emphasis));
            parts.push(svg_text(xf(cx) + 12.0, b - 20.0, &format!("約 {}", locale(round(cx / 100.0) * 100.0)), &ts, &tf(color).tabular()));
        }
    }
    Part::body(parts.join("\n"))
}

pub struct Bar {
    pub label: &'static str,
    pub value: f64,
    pub unit: &'static str,
    pub color: &'static str,
}

/// 大きな数字 1 つ (見出し・「約」・数字・単位)。cx を真ん中に置く
#[derive(Clone)]
pub struct BigNumber<'a> {
    pub label: &'a str,
    pub prefix: &'a str,
    pub value: &'a str,
    pub unit: &'a str,
    /// 数字の色 (役割の名前: emphasis・text …)
    pub color: &'a str,
}

/// 冒頭の比べ (01 の絵 15): 同じ物差しの上に大きな数字を左右に並べ、その間に小さな問いの印
pub fn hook_compare(c: &Ctx, left: &BigNumber, right: &BigNumber, mid: &str) -> Part {
    hook_compare_sel(c, left, right, mid, [true, true, true])
}

/// 冒頭の比べの一部だけ (show = [左, 右, 間の問い])。場面 1 で、左 → 右 → 両方と問い の別のカットにする
pub fn hook_compare_sel(c: &Ctx, left: &BigNumber, right: &BigNumber, mid: &str, show: [bool; 3]) -> Part {
    hook_compare_anim(c, left, right, mid, show, [1.0, 1.0, 1.0])
}

/// 数え上げの途中の字: 最後の値 value ("3.5"・"43,500" など) の p (0..1、ease-out をかける) の所。小数の桁と桁区切りは最後の値にそろえる
pub fn count_text(value: &str, p: f64) -> String {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
    let Ok(v) = digits.parse::<f64>() else { return value.to_string() };
    if p >= 1.0 {
        return value.to_string();
    }
    // 言う前 (進み 0) は数字を出さない (場所は空けておく)。持ち主「言う前に 0 が見える所を無くす」(2026-11-23)
    if p <= 0.0 {
        return String::new();
    }
    let dec = digits.split('.').nth(1).map(|d| d.len()).unwrap_or(0);
    let x = v * crate::tokens::ease_out(p);
    let s = format!("{x:.dec$}");
    if value.contains(',') {
        let (ip, fp) = s.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((s.clone(), String::new()));
        let ic: Vec<char> = ip.chars().collect();
        let mut out = String::new();
        for (i, ch) in ic.iter().enumerate() {
            if i > 0 && (ic.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(*ch);
        }
        out + &fp
    } else {
        s
    }
}

/// 冒頭の比べ (動きつき)。prog = [物差しを引く, 左の数え上げ, 右の数え上げ] (0..1)。見出し・単位は最初から出す
pub fn hook_compare_anim(c: &Ctx, left: &BigNumber, right: &BigNumber, mid: &str, show: [bool; 3], prog: [f64; 3]) -> Part {
    let p = c.p;
    let t = tokens();
    let (ls, ps, ns, us) = (type_style("sm"), type_style("md"), type_style("xxl"), type_style("sm"));
    let (x0, x1, ruler_y) = (240.0, w() - 240.0, 640.0);
    // 物差しは左から引く (線の長さ = 進み)
    let xr = x0 + (x1 - x0) * crate::tokens::ease_out(prog[0]);
    let mut parts = vec![line(x0, ruler_y, xr, ruler_y, &p.text_muted, t.stroke.hairline * 2.0, "")];
    // 目盛り (物差し)
    let mut x = x0;
    while x <= xr + 0.5 {
        parts.push(line(x, ruler_y, x, ruler_y + 16.0, &p.text_muted, t.stroke.hairline * 2.0, ""));
        x += (x1 - x0) / 12.0;
    }
    for ((b, cx), pr) in [(left, 600.0), (right, w() - 600.0)].into_iter().zip([prog[1], prog[2]]).zip([show[0], show[1]]).filter(|x| x.1).map(|x| x.0) {
        let fill = p.role(b.color).unwrap_or(&p.text).to_string();
        parts.push(svg_text(cx, 300.0, b.label, &ls, &tf(&p.text_muted).anchor(Anchor::Middle)));
        let (wp, wv, wu) = (measure(b.prefix, &ps, false), measure(b.value, &ns, true), measure(b.unit, &us, false));
        let gap = 12.0;
        let sx = cx - (wp + gap + wv + gap + wu) / 2.0;
        let base = 300.0 + 40.0 + metrics(&ns).cap_height + 24.0;
        parts.push(svg_text(sx, base, b.prefix, &ps, &tf(&p.text_muted)));
        // 数は右揃え (最後の値の幅に合わせる) で数え上げる
        parts.push(svg_text(sx + wp + gap + wv, base, &count_text(b.value, pr), &ns, &tf(&fill).tabular().anchor(Anchor::End)));
        parts.push(svg_text(sx + wp + gap + wv + gap, base, b.unit, &us, &tf(&p.text_muted)));
        // 物差しの上の印
        parts.push(rect(cx - 10.0, ruler_y - 10.0, 20.0, 20.0, RectOpts { fill: Some(&fill), rx: Some(10.0), ..Default::default() }));
    }
    // 間の問い (境目は?): 物差しの上に破線の縦線と小さな字
    if show[2] {
        let mx = w() / 2.0;
        parts.push(line(mx, ruler_y - 64.0, mx, ruler_y + 24.0, &p.text_muted, t.stroke.hairline * 2.0, " stroke-dasharray=\"8 8\""));
        parts.push(svg_text(mx, ruler_y - 84.0, mid, &ls, &tf(&p.text).anchor(Anchor::Middle)));
    }
    Part::body(parts.join("\n"))
}

/// 棒で比べる (同じ物差しの上に置く)
pub fn bar_compare(c: &Ctx, items: &[Bar], note: Option<&str>) -> Part {
    bar_compare_anim(c, items, note, 1.0)
}

/// 棒で比べる (動きつき)。棒は 0 から伸び (ease-out)、値の字は伸びきる直前 (進み 0.8 から) にフェードで出る。見出しは最初から
pub fn bar_compare_anim(c: &Ctx, items: &[Bar], note: Option<&str>, prog: f64) -> Part {
    let grow = crate::tokens::ease_out(prog);
    let label_op = ((prog - 0.8) / 0.2).clamp(0.0, 1.0);
    let p = c.p;
    let ls = type_style("sm");
    let ns = type_style("lg");
    let us = type_style("sm");
    let max = items.iter().map(|i| i.value).fold(f64::NEG_INFINITY, f64::max);
    let (l, y0, gap, bar_h) = (480.0, 380.0, 150.0, 56.0);
    // 棒の最大の長さは、値の字 (数と単位) の幅を引いて、字が文字の安全域 (右の余白) の内側に収まるようにする
    let label_w = items.iter().map(|it| 24.0 + measure(&crate::js::fixed(it.value, 2), &ns, true) + 10.0 + measure(it.unit, &us, false)).fold(0.0, f64::max);
    let rr = (1500.0f64).min(w() - tokens().safe_area.title.x - label_w);
    let mut parts = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let y = y0 + i as f64 * gap;
        let bw_full = ((rr - l) * it.value) / max;
        let bw = bw_full * grow;
        parts.push(svg_text(l - 32.0, y + bar_h / 2.0 + metrics(&ls).cap_height / 2.0, it.label, &ls, &tf(&p.text).anchor(Anchor::End)));
        parts.push(rect(l, y, bw.max(6.0 * grow.min(1.0)), bar_h, RectOpts { fill: p.role(it.color), ..Default::default() }));
        if label_op > 0.0 {
            let n = crate::js::fixed(it.value, 2);
            let nx = l + bw_full + 24.0;
            parts.push(svg_text(nx, y + bar_h / 2.0 + metrics(&ns).cap_height / 2.0, &n, &ns, &tf(&p.text).tabular().opacity(label_op)));
            parts.push(svg_text(nx + measure(&n, &ns, true) + 10.0, y + bar_h / 2.0 + metrics(&ns).cap_height / 2.0, it.unit, &us, &tf(&p.text_muted).opacity(label_op)));
        }
    }
    if let Some(n) = note
        && label_op > 0.0
    {
        parts.push(svg_text(l, y0 + gap * items.len() as f64 + 40.0, n, &type_style("md").weight(Weight::Bold), &tf(&p.text).opacity(label_op)));
    }
    Part::body(parts.join("\n"))
}

/// 流れの図 (手続き)。crossed の箱は取り消し線 + 小さな ×
pub fn flow(c: &Ctx, steps: &[&str], crossed: &[usize], active: Option<usize>) -> Part {
    let p = c.p;
    let t = tokens();
    let s = type_style("sm");
    let gap = 56.0;
    let pad_x = 28.0;
    let bh = 96.0;
    let widths: Vec<f64> = steps.iter().map(|st| measure(st, &s, false) + pad_x * 2.0).collect();
    let total = widths.iter().fold(0.0, |a, b| a + b) + gap * (steps.len() as f64 - 1.0);
    let mut x = (w() - total) / 2.0;
    let y = 492.0;
    let mut parts = Vec::new();
    for (i, st) in steps.iter().enumerate() {
        let bw = widths[i];
        let cr = crossed.contains(&i);
        let act = active == Some(i);
        parts.push(rect(
            x,
            y,
            bw,
            bh,
            RectOpts {
                fill: Some(if cr { "none" } else { &p.surface }),
                stroke: if act {
                    Some(&p.emphasis)
                } else if cr {
                    Some(&p.text_muted)
                } else {
                    None
                },
                sw: Some(if act { t.stroke.emphasis } else { t.stroke.hairline }),
                dash: if cr { Some("6 6") } else { None },
                ..Default::default()
            },
        ));
        let base = y + bh / 2.0 + metrics(&s).cap_height / 2.0;
        parts.push(svg_text(x + bw / 2.0, base, st, &s, &tf(&p.text).anchor(Anchor::Middle).opacity(if cr { t.color.opacity.disabled } else { 1.0 })));
        if i < steps.len() - 1 {
            parts.push(arrow(x + bw + 10.0, y + bh / 2.0, x + bw + gap - 10.0, y + bh / 2.0, &p.text_muted, t.stroke.dimension));
        }
        if cr {
            let ch = metrics(&s).cap_height;
            parts.push(el(&format!("取り消し {st}")));
            parts.push(line(x + pad_x - 4.0, base - ch * 0.4, x + bw - pad_x + 4.0, base - ch * 0.4, &p.text, 3.0, ""));
        }
        x += bw + gap;
    }
    Part::body(parts.join("\n"))
}

// ---- 車の図 -----------------------------------------------------------------

/// 上から見た床の色分け (01 の絵 5)。前が右。寸法は外観図の値 (mm) を 0.25px/mm で。
/// 前の 2 席は数えない (薄く)、残した 2 列目の左の席の床が人の床、外した所と荷室が荷物の床
pub fn floor_plan(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let k = 0.25; // px/mm
    let (len, wid) = (4730.0 * k, 1795.0 * k);
    let (x0, y0) = ((w() - len) / 2.0, 300.0);
    let xf = |mm: f64| x0 + len - mm * k; // 前の端から mm
    let yf = |mm: f64| y0 + mm * k; // 左の側面から mm (上が車の左)
    let mut parts = Vec::new();
    // 車体
    parts.push(rect(x0, y0, len, wid, RectOpts { stroke: Some(&p.text), sw: Some(t.stroke.car_line), rx: Some(48.0), ..Default::default() }));
    // 荷物の床 (外した 2 列目の右と中央 + 3 列目 + 荷室): 2,000×1,300mm を右後ろに寄せて描く
    let (cargo_l, cargo_w) = (2000.0, 1300.0);
    let rear = 4730.0 - 380.0; // 荷室の後ろの端
    parts.push(rect(xf(rear), yf(1795.0 - 247.0 - cargo_w), cargo_l * k, cargo_w * k, RectOpts { fill: Some(&p.cargo), rx: Some(t.radius.all), ..Default::default() }));
    // 人の床: 残した左の席の真下 + 前 25cm。510×(455+250)mm
    let seat_front = 2090.0 - 455.0 / 2.0 - 250.0;
    parts.push(rect(xf(seat_front + 705.0), yf(160.0), 705.0 * k, 510.0 * k, RectOpts { fill: Some(&p.people), rx: Some(t.radius.all), ..Default::default() }));
    // 座席は線だけ (下の床の色が見えるように)。数えない席は面を薄く塗る
    let seat = |front: f64, left: f64, counted: bool| {
        if counted {
            rect(xf(front + 455.0), yf(left), 455.0 * k, 510.0 * k, RectOpts { stroke: Some(&p.text), sw: Some(t.stroke.dimension), rx: Some(t.radius.all), ..Default::default() })
        } else {
            rect(xf(front + 455.0), yf(left), 455.0 * k, 510.0 * k, RectOpts { fill: Some(&p.text_muted), opacity: Some(t.color.opacity.disabled), rx: Some(t.radius.all), ..Default::default() })
        }
    };
    parts.push(seat(1150.0, 160.0, false));
    parts.push(seat(1150.0, 1795.0 - 160.0 - 510.0, false));
    parts.push(seat(2090.0 - 455.0 / 2.0, 160.0, true));
    // 仕切り (ワイヤーネット): 網なので破線。人の床の長さに沿って、人の床と荷物の床の境に立てる
    let part_y = yf(160.0 + 510.0 + 40.0);
    parts.push(line(xf(seat_front + 705.0) - 4.0, part_y, xf(seat_front) + 4.0, part_y, &p.text, t.stroke.car_line, " stroke-dasharray=\"6 5\""));
    parts.push(svg_text(xf(seat_front) + 4.0, part_y + 40.0, "仕切り", &type_style("sm"), &tf(&p.text).anchor(Anchor::End)));
    let ls = type_style("sm");
    let ns = type_style("lg");
    // 荷物の床の上の字: 床の色との差が大きいほう
    let on_cargo = if contrast(&p.cargo, &p.bg) > contrast(&p.cargo, &p.text) { &p.bg } else { &p.text };
    parts.push(svg_text(xf(rear) + (cargo_l * k) / 2.0, yf(1795.0 - 247.0 - cargo_w / 2.0) + 12.0, "2.60", &ns, &tf(on_cargo).anchor(Anchor::Middle).tabular()));
    parts.push(svg_text(xf(rear) + (cargo_l * k) / 2.0, yf(1795.0 - 247.0 - cargo_w / 2.0) + 56.0, "m²", &ls, &tf(on_cargo).anchor(Anchor::Middle)));
    parts.push(svg_text(xf(seat_front + 705.0) + (705.0 * k) / 2.0, y0 - 32.0, "0.36 m²", &ls, &tf(&p.text).anchor(Anchor::Middle).tabular()));
    parts.push(line(xf(seat_front + 705.0) + (705.0 * k) / 2.0, y0 - 20.0, xf(seat_front + 705.0) + (705.0 * k) / 2.0, yf(160.0) - 4.0, &p.people, t.stroke.hairline, ""));
    parts.push(svg_text(xf(1150.0 + 455.0 / 2.0), y0 + wid + 56.0, "数えない", &ls, &tf(&p.text_muted).anchor(Anchor::Middle)));
    parts.push(dimension(c, xf(rear), xf(rear - cargo_l), y0 + wid + 72.0, "2,000"));
    parts.push(dimension_v(c, x0 - 40.0, yf(1795.0 - 247.0 - cargo_w), yf(1795.0 - 247.0), "1,300", true));
    parts.push(arrow(x0 + len + 40.0, y0 + wid / 2.0, x0 + len + 110.0, y0 + wid / 2.0, &p.text_muted, t.stroke.dimension));
    parts.push(svg_text(x0 + len + 75.0, y0 + wid / 2.0 - 24.0, "前", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    Part::body(parts.join("\n"))
}

/// ナンバー枠 (サムネの「いつもの印」)。分類番号の 3 に斜線、上に 1
pub fn plate(c: &Ctx, x: f64, y: f64, scale: f64) -> String {
    let p = c.p;
    let t = tokens();
    let (pw, ph) = (330.0 * scale, 165.0 * scale); // 中板 330×165mm
    let big = type_style("xxl").size(0.5 * ph).tracking(0.0);
    let small = type_style("lg").size(0.19 * ph).weight(Weight::Bold).tracking(0.04);
    let kana = type_style("md").size(0.2 * ph).weight(Weight::Regular);
    let fg = if p.dark { &p.bg } else { &p.text };
    let plate_fill = if p.dark { &p.text } else { &p.surface };
    let top_base = y + ph * 0.3;
    let old_w = measure("300", &small, true);
    let ox = x + pw * 0.5 - old_w - 12.0;
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        rect(x, y, pw, ph, RectOpts { fill: Some(plate_fill), stroke: Some(if p.dark { &p.text_muted } else { &p.text }), sw: Some(t.stroke.rule), rx: Some(10.0 * scale), ..Default::default() }),
        svg_text(ox, top_base, "300", &small, &tf(fg).opacity(t.color.opacity.disabled).tabular()),
        line(ox - 4.0, top_base - ph * 0.07, ox + old_w + 4.0, top_base - ph * 0.07, &p.alert, t.stroke.emphasis, ""),
        svg_text(x + pw * 0.5 + 12.0, top_base, "100", &small, &tf(fg).tabular()),
        svg_text(x + pw * 0.09, y + ph * 0.82, "せ", &kana, &tf(fg)),
        svg_text(x + pw * 0.58, y + ph * 0.88, "1 70", &big, &tf(fg).anchor(Anchor::Middle).tabular())
    )
}

// ---- 枠・終わりの画面・サムネ -------------------------------------------------------

/// 編集のときに重ねて見る目安 (書き出さない): 格子・セーフエリア・YouTube が重なる所
pub fn guides(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let g = &t.grid;
    let ts = type_style("xs");
    let mut parts = Vec::new();
    for i in 0..g.columns as usize {
        parts.push(rect(g.margin + i as f64 * (g.column_width + g.gutter), 0.0, g.column_width, h(), RectOpts { fill: Some(&p.people), opacity: Some(0.06), rx: Some(0.0), ..Default::default() }));
    }
    let sa = &t.safe_area;
    parts.push(rect(
        sa.action.x,
        sa.action.y,
        w() - sa.action.x * 2.0,
        h() - sa.action.y * 2.0,
        RectOpts { stroke: Some(&p.people), sw: Some(2.0), rx: Some(0.0), dash: Some("12 8"), ..Default::default() },
    ));
    parts.push(rect(sa.title.x, sa.title.y, w() - sa.title.x * 2.0, h() - sa.title.y * 2.0, RectOpts { stroke: Some(&p.people), sw: Some(2.0), rx: Some(0.0), ..Default::default() }));
    parts.push(svg_text(sa.title.x + 8.0, sa.title.y + 36.0, "タイトルのセーフエリア 90%", &ts, &tf(&p.people)));
    parts.push(svg_text(w() - sa.action.x - 8.0, sa.action.y + 30.0, "アクションのセーフエリア 93%", &ts, &tf(&p.people).anchor(Anchor::End)));
    let yt = &t.youtube;
    for (k, z) in [("controls", &yt.controls), ("topBar", &yt.top_bar), ("watermark", &yt.watermark)] {
        parts.push(rect(z.x, z.y, z.w, z.h, RectOpts { fill: Some(&p.alert), opacity: Some(0.22), rx: Some(0.0), ..Default::default() }));
        let label = format!("YouTube: {k}");
        let lx = match k {
            "topBar" => w() / 2.0,
            "watermark" => z.x + z.w,
            _ => z.x + z.w / 2.0,
        };
        let ly = if k == "watermark" { z.y - 12.0 } else { z.y + z.h / 2.0 + 10.0 };
        parts.push(svg_text(lx, ly, &label, &ts, &tf(&p.alert).anchor(if k == "watermark" { Anchor::End } else { Anchor::Middle })));
    }
    // 字幕の場所
    let sub = &t.subtitle.position;
    // 字幕の字 (subtitle.size) で 1 行の字数 × 行の数。板があれば板の外側まで (ルビの無い行)
    let s = crate::tokens::sub_style();
    let pad_x = crate::tokens::sub_plate().map(|pl| pl.pad_x_em * s.size).unwrap_or(0.0);
    let (bases, above, below) = subtitle_rows(t.subtitle.max_lines);
    let sub_w = t.subtitle.max_chars_per_line as f64 * s.size + pad_x * 2.0;
    let (sub_top, sub_bottom) = (bases[0] - above, bases[bases.len() - 1] + below);
    let sub_h = sub_bottom - sub_top;
    parts.push(rect(sub.x - sub_w / 2.0, sub_top, sub_w, sub_h, RectOpts { stroke: Some(&p.cargo), sw: Some(2.0), rx: Some(0.0), dash: Some("6 6"), ..Default::default() }));
    let label = format!("字幕 ({} 字 × {} 行・{}px)", t.subtitle.max_chars_per_line, t.subtitle.max_lines, num(s.size));
    parts.push(svg_text(sub.x - sub_w / 2.0, sub_top - 12.0, &label, &ts, &tf(&p.cargo)));
    Part::body(parts.join("\n"))
}

/// 終わりの画面 (最後の 20 秒)。要素の場所は空けて、地と小さな文字だけ
pub fn end_screen(c: &Ctx, heading: &str, show_slots: bool) -> Part {
    let p = c.p;
    let t = tokens();
    let lay = &t.youtube.end_screen.layout;
    let z = |k: &str, f: &str| lay.get(k).and_then(|v| v.get(f)).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let mut parts = vec![background(c).body];
    let hs = type_style("md").weight(Weight::Bold);
    parts.push(svg_text(z("video1", "x"), z("video1", "y") - 48.0, heading, &hs, &tf(&p.text)));
    if show_slots {
        for k in lay.keys() {
            let (x, y, zw, zh) = (z(k, "x"), z(k, "y"), z(k, "w"), z(k, "h"));
            parts.push(if k == "subscribe" {
                format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-dasharray=\"8 8\"/>",
                    num(x + zw / 2.0),
                    num(y + zh / 2.0),
                    num(zw / 2.0),
                    p.text_muted
                )
            } else {
                rect(x, y, zw, zh, RectOpts { stroke: Some(&p.text_muted), sw: Some(2.0), dash: Some("8 8"), ..Default::default() })
            });
            parts.push(svg_text(x + zw / 2.0, y + zh / 2.0 + 10.0, k, &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
        }
    }
    parts.push(svg_text(w() - margin(), h() - 120.0 - 24.0, &t.voice.credit, &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::End)));
    Part { bg: true, body: parts.join("\n"), ..Default::default() }
}

/// サムネイル (1280×720)。文字は 0〜2 語・縁取りなし・主役は 1 つ
pub fn thumbnail(c: &Ctx, text: &str) -> Part {
    let p = c.p;
    let t = tokens();
    let [tw, th] = t.font.thumbnail.canvas;
    let ts = type_style("xxl").size(t.font.thumbnail.size).line_height(t.font.thumbnail.line_height).tracking(0.0);
    let parts = [
        format!("<rect width=\"{}\" height=\"{}\" fill=\"{}\"/>", num(tw), num(th), p.bg),
        format!(
            "<filter id=\"tgrain\"><feTurbulence type=\"fractalNoise\" baseFrequency=\"0.9\" numOctaves=\"2\" seed=\"3\"/><feColorMatrix type=\"saturate\" values=\"0\"/></filter><rect width=\"{}\" height=\"{}\" filter=\"url(#tgrain)\" opacity=\"{}\"/>",
            num(tw),
            num(th),
            num(t.color.opacity.grain)
        ),
        plate(c, 80.0, 300.0, 1.75),
        svg_text(tw - 64.0, 64.0 + metrics(&ts).cap_height, text, &ts, &tf(&p.text).anchor(Anchor::End)),
        // 2026-11-28 持ち主の題名 案 A「…維持費は年3万5千円安く、高速代は約1.2倍」に揃え、得を維持費の 1 つの数で (強調の紺)
        svg_text(tw - 64.0, 420.0, "維持費は年", &ts.size(88.0), &tf(&p.emphasis).anchor(Anchor::End)),
        svg_text(tw - 64.0, 530.0, "3.5万円安く", &ts.size(88.0), &tf(&p.emphasis).anchor(Anchor::End)),
    ];
    Part { width: Some(tw), height: Some(th), bg: true, body: parts.join("\n") }
}

pub fn wrap_svg(part: &Part, with_bg: Option<&Palette>) -> String {
    let pw = part.width.unwrap_or(w());
    let ph = part.height.unwrap_or(h());
    let bg = match with_bg {
        Some(p) if !part.bg => format!("<rect width=\"{}\" height=\"{}\" fill=\"{}\"/>", num(pw), num(ph), p.bg),
        _ => String::new(),
    };
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{bg}{}\n</svg>\n", part.body, w = num(pw), h = num(ph))
}

// ---- 冒頭 (01 の絵 15、4 段) -------------------------------------------------------
// どの段も 1920×1080 の透明な一枚で、重ねて使う (edit/hook.rs が読み上げの文の時刻に合わせて出す)。
// 字幕 (下の端 y = 936) と冒頭のクレジット (左上) に重ならないよう、絵は y = 150〜780 に収める。

/// デリカの横の線画 (01 の絵 1)。外観図の寸法 (全長 4,730・全高 1,870・軸距 2,850mm) と、
/// 横の写真 (Car/delica/side.png) の形をなぞった簡単な線。前が右。x0 = 後ろの端、ground = 地面の y、k = px/mm
pub fn delica_side(c: &Ctx, x0: f64, ground: f64, k: f64) -> String {
    let p = c.p;
    let t = tokens();
    let pt = |x: f64, hh: f64| format!("{},{}", num(r(x0 + x * k)), num(r(ground - hh * k)));
    let sw = t.stroke.car_line;
    // 車輪のアーチ (下の線から車輪の上を通る弧)
    let arch = |from: f64, to: f64| format!("L{} A{} {} 0 1 0 {}", pt(from, 330.0), num(r(471.0 * k)), num(r(471.0 * k)), pt(to, 330.0));
    // 車体の外形 (後ろの下 → 後ろ → 屋根 → 前の窓 → ボンネット → 前 → 下と車輪のアーチ)
    let body = format!(
        "<path d=\"M{} L{} L{} Q{} {} L{} L{} L{} L{} Q{} {} L{} L{} {} L{} {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"/>",
        pt(90.0, 330.0),
        pt(80.0, 760.0),
        pt(150.0, 1700.0),
        pt(190.0, 1860.0),
        pt(300.0, 1870.0),
        pt(2400.0, 1820.0),
        pt(3250.0, 1700.0),
        pt(3900.0, 1250.0),
        pt(4420.0, 990.0),
        pt(4640.0, 900.0),
        pt(4670.0, 760.0),
        pt(4700.0, 520.0),
        pt(4620.0, 330.0),
        arch(4320.0, 3380.0),
        pt(1470.0, 330.0),
        arch(1470.0, 530.0),
        p.surface,
        p.text,
        num(sw)
    );
    let poly = |pts: &[(f64, f64)]| {
        format!(
            "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"/>",
            pts.iter().map(|&(x, hh)| pt(x, hh)).collect::<Vec<_>>().join(" "),
            p.bg,
            p.text,
            num(t.stroke.dimension)
        )
    };
    let mut parts = vec![
        // 地面
        line(x0 - 120.0 * k, ground, x0 + 4850.0 * k, ground, &p.text_muted, t.stroke.hairline * 2.0, ""),
        body,
        // 窓 (後ろ・2 列目のスライドドア・前のドア)
        poly(&[(250.0, 1260.0), (260.0, 1760.0), (1150.0, 1790.0), (1150.0, 1270.0)]),
        poly(&[(1300.0, 1270.0), (1300.0, 1795.0), (2350.0, 1790.0), (2350.0, 1270.0)]),
        poly(&[(2480.0, 1270.0), (2480.0, 1780.0), (3170.0, 1690.0), (3700.0, 1270.0)]),
    ];
    // ドアの切れ目 (スライドドアの前後)
    for x in [1230.0, 2420.0] {
        parts.push(line(x0 + x * k, ground - 420.0 * k, x0 + x * k, ground - 1250.0 * k, &p.text, t.stroke.hairline * 2.0, ""));
    }
    // 前の灯
    parts.push(line(x0 + 4400.0 * k, ground - 880.0 * k, x0 + 4600.0 * k, ground - 820.0 * k, &p.text, t.stroke.dimension, " stroke-linecap=\"round\""));
    // 車輪 (タイヤとホイール)
    for cx in [1000.0, 3850.0] {
        let (x, y) = (x0 + cx * k, ground - 350.0 * k);
        parts.push(format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/><circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
            num(r(x)),
            num(r(y)),
            num(r(350.0 * k)),
            p.text,
            num(r(x)),
            num(r(y)),
            num(r(190.0 * k)),
            p.surface,
            p.text,
            num(t.stroke.dimension)
        ));
    }
    parts.join("\n")
}

/// ナンバー枠 (分類番号だけを別にして、3 → 1 を替えられるように)。frame = 枠と残りの字、class_no = 分類番号
pub fn plate_parts(c: &Ctx, x: f64, y: f64, scale: f64, frame: bool, class_no: Option<&str>) -> String {
    let p = c.p;
    let t = tokens();
    let (pw, ph) = (330.0 * scale, 165.0 * scale);
    let big = type_style("xxl").size(0.5 * ph).tracking(0.0);
    let small = type_style("lg").size(0.19 * ph).weight(Weight::Bold).tracking(0.04);
    let kana = type_style("md").size(0.2 * ph).weight(Weight::Regular);
    let mut parts = Vec::new();
    if frame {
        parts.push(rect(x, y, pw, ph, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(10.0 * scale), ..Default::default() }));
        parts.push(svg_text(x + pw * 0.44, y + ph * 0.3, "袖ヶ浦", &small.weight(Weight::Regular), &tf(&p.text).anchor(Anchor::End)));
        parts.push(svg_text(x + pw * 0.09, y + ph * 0.82, "せ", &kana, &tf(&p.text)));
        parts.push(svg_text(x + pw * 0.58, y + ph * 0.88, "1 70", &big, &tf(&p.text).anchor(Anchor::Middle).tabular()));
    }
    if let Some(n) = class_no {
        parts.push(svg_text(x + pw * 0.5, y + ph * 0.3, n, &small, &tf(&p.emphasis).tabular()));
    }
    parts.join("\n")
}

/// 冒頭 1 段目 (得) の地: デリカの横の線画とナンバー枠 (分類番号なし)
pub fn hook_gain_base(c: &Ctx) -> Part {
    Part::body(format!("{}\n{}", delica_side(c, 150.0, 720.0, 0.17), plate_parts(c, 1040.0, 170.0, 1.45, true, None)))
}

/// 冒頭 1 段目の分類番号 ("300" か "100")
pub fn hook_gain_class(c: &Ctx, no: &str) -> Part {
    Part::body(plate_parts(c, 1040.0, 170.0, 1.45, false, Some(no)))
}

/// 冒頭 1 段目の字: big = 「税金 年4万円以上安く」(強調の紺・Bold)、でなければ小さな「税+自賠責 年 約3.5万円安く」(薄い字)
pub fn hook_gain_text(c: &Ctx, big: bool) -> Part {
    hook_gain_text_anim(c, big, 1.0)
}

/// 冒頭 1 段目の字 (動きつき)。big の「4」を 0 から数え上げる (p は 0..1)。「税金」「年」「万円以上安く」は最初から出す
pub fn hook_gain_text_anim(c: &Ctx, big: bool, p_count: f64) -> Part {
    let p = c.p;
    if big {
        let s = type_style("xl").size(84.0).weight(Weight::Bold);
        let (x, y) = (1040.0, 530.0 + 96.0);
        let w_nen = measure("年", &s, false);
        let w_num = measure("4", &s, true);
        Part::body(format!(
            "{}\n{}\n{}\n{}",
            svg_text(1040.0, 530.0, "税金", &type_style("md").weight(Weight::Bold), &tf(&p.emphasis)),
            svg_text(x, y, "年", &s, &tf(&p.emphasis)),
            svg_text(x + w_nen + w_num, y, &count_text("4", p_count), &s, &tf(&p.emphasis).tabular().anchor(Anchor::End)),
            svg_text(x + w_nen + w_num, y, "万円以上安く", &s, &tf(&p.emphasis))
        ))
    } else {
        Part::body(svg_text(1040.0, 700.0, "税+自賠責 年 約3.5万円安く", &type_style("sm"), &tf(&p.text_muted)))
    }
}

/// 上から見た座席 (01 の絵 2 の最後の形)。前 2 + 2 列目の左 1 = 3 席は実線、外した 5 席は点線。前が右
pub fn seats_top(c: &Ctx, x0: f64, y0: f64, k: f64) -> String {
    seats_stage(c, x0, y0, k, 2)
}

/// 座席を外していく途中 (01 の絵 2)。stage 0 = 8 人乗り (2-3-3)・1 = 3 列目を外した・2 = 2 列目の 6 の側も外した (3 人)
pub fn seats_stage(c: &Ctx, x0: f64, y0: f64, k: f64, stage: usize) -> String {
    let p = c.p;
    let t = tokens();
    let (len, wid) = (4730.0 * k, 1795.0 * k);
    let xf = |mm: f64| x0 + len - mm * k; // 前の端から mm
    let yf = |mm: f64| y0 + mm * k; // 左の側面から mm (上が車の左)
    let mut parts = vec![rect(x0, y0, len, wid, RectOpts { stroke: Some(&p.text), sw: Some(t.stroke.car_line), rx: Some(48.0), ..Default::default() })];
    let seat = |front: f64, left: f64, sw_mm: f64, kept: bool| {
        if kept {
            rect(xf(front + 455.0), yf(left), 455.0 * k, sw_mm * k, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(t.radius.all), ..Default::default() })
        } else {
            rect(
                xf(front + 455.0),
                yf(left),
                455.0 * k,
                sw_mm * k,
                RectOpts { stroke: Some(&p.text_muted), sw: Some(t.stroke.dimension), rx: Some(t.radius.all), dash: Some("10 8"), ..Default::default() },
            )
        }
    };
    // 前の 2 席
    parts.push(seat(1150.0, 160.0, 510.0, true));
    parts.push(seat(1150.0, 1795.0 - 160.0 - 510.0, 510.0, true));
    // 2 列目 (4:6。左の 1 席を残す) と 3 列目 (3 席)
    for (i, left) in [140.0, 660.0, 1180.0].iter().enumerate() {
        parts.push(seat(2090.0 - 455.0 / 2.0, *left, 475.0, i == 0 || stage < 2));
        parts.push(seat(2900.0, *left, 475.0, stage == 0));
    }
    // 4:6 の分かれ目
    let split = yf(140.0 + 475.0 + 22.0);
    parts.push(line(xf(2090.0 + 300.0), split, xf(2090.0 - 300.0), split, &p.text_muted, t.stroke.hairline * 2.0, ""));
    parts.push(arrow(x0 + len + 30.0, y0 + wid / 2.0, x0 + len + 100.0, y0 + wid / 2.0, &p.text_muted, t.stroke.dimension));
    parts.push(svg_text(x0 + len + 65.0, y0 + wid / 2.0 - 24.0, "前", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    parts.join("\n")
}

/// 吹き出し (置き場所を選べる版)。struck なら取り消し線を引いて薄くする
pub fn bubble_at(c: &Ctx, x: f64, y: f64, text: &str, struck: bool) -> String {
    let p = c.p;
    let t = tokens();
    let s = type_style("md");
    let (pad_x, pad_y) = (40.0, 28.0);
    let bw = measure(text, &s, false) + pad_x * 2.0;
    let m = metrics(&s);
    let bh = m.cap_height + m.descent + pad_y * 2.0 + 8.0;
    let base = y + pad_y + m.cap_height + 4.0;
    let tail =
        format!("<path d=\"M{},{} L{},{} L{},{} Z\" fill=\"{}\"/>", num(r(x + 56.0)), num(r(y + bh - 1.0)), num(r(x + 56.0)), num(r(y + bh + 28.0)), num(r(x + 92.0)), num(r(y + bh - 1.0)), p.surface);
    let strike = if struck { line(x + pad_x - 6.0, base - m.cap_height * 0.4, x + bw - pad_x + 6.0, base - m.cap_height * 0.4, &p.text, t.stroke.emphasis, "") } else { String::new() };
    format!(
        "{}{tail}\n{}\n{strike}",
        rect(x, y, bw, bh, RectOpts { fill: Some(&p.surface), ..Default::default() }),
        svg_text(x + pad_x, base, text, &s, &tf(&p.text).opacity(if struck { t.color.opacity.disabled } else { 1.0 }))
    )
}

/// 冒頭 2 段目 (意外さ) の地: 上からの座席 (3 席)
pub fn hook_seats(c: &Ctx) -> Part {
    Part::body(seats_top(c, 400.0, 400.0, 0.2))
}

/// 冒頭 2 段目の吹き出し。struck なら取り消し線と「3人乗りで通った」
pub fn hook_bubble(c: &Ctx, struck: bool) -> Part {
    let p = c.p;
    let mut s = bubble_at(c, 400.0, 170.0, "2人乗りやないとあかん？", struck);
    if struck {
        s.push('\n');
        s.push_str(&svg_text(1080.0, 250.0, "3人乗りで通った", &type_style("lg").weight(Weight::Bold), &tf(&p.emphasis)));
    }
    Part::body(s)
}

/// 冒頭 4 段目 (分かること) の札 (i = 0..4 のどれか 1 つ)。question なら「なぜ 3 人?」の小さな問い
pub fn hook_topic(c: &Ctx, i: usize, question: bool) -> Part {
    let p = c.p;
    if question {
        return Part::body(svg_text(w() / 2.0, 680.0, "なぜ 3 人?", &type_style("md"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    }
    let names = ["条件", "手続き", "費用", "損益の境目"];
    let s = type_style("md").weight(Weight::Bold);
    let (pad_x, bh, gap) = (44.0, 120.0, 40.0);
    let widths: Vec<f64> = names.iter().map(|n| measure(n, &s, false) + pad_x * 2.0).collect();
    let total = widths.iter().sum::<f64>() + gap * (names.len() as f64 - 1.0);
    let x = (w() - total) / 2.0 + widths[..i].iter().map(|wd| wd + gap).sum::<f64>();
    let y = 400.0;
    Part::body(format!(
        "{}\n{}\n{}",
        rect(x, y, widths[i], bh, RectOpts { fill: Some(&p.surface), ..Default::default() }),
        svg_text(x + widths[i] / 2.0, y + bh / 2.0 + metrics(&s).cap_height / 2.0, names[i], &s, &tf(&p.text).anchor(Anchor::Middle)),
        svg_text(x + 20.0, y - 16.0, &format!("{}", i + 1), &type_style("xs"), &tf(&p.emphasis).tabular())
    ))
}

// ---- 01・02 の場面の絵 (2026-11-23。仮の絵を差し替えた) ---------------------------------------
// どれも 1920×1080 の透明な一枚。字幕 (y = 800〜936) と章の題 (左上) に重ならないよう、y = 150〜770 に収める

/// 札 (角丸の面に字)。中心 cx・上 y。返すのは (SVG, 幅)
fn tag(cx: f64, y: f64, text: &str, s: &TypeStyle, fill: &str, fg: &str) -> String {
    let wd = measure(text, s, false) + 64.0;
    let bh = s.size * 2.0;
    format!(
        "{}\n{}",
        rect(cx - wd / 2.0, y, wd, bh, RectOpts { fill: Some(fill), ..Default::default() }),
        svg_text(cx, y + bh / 2.0 + metrics(s).cap_height / 2.0, text, s, &tf(fg).anchor(Anchor::Middle))
    )
}

/// 座席を外す (01 の絵 2、場面 4)。stage は seats_stage と同じ
pub fn seats_remove(c: &Ctx, stage: usize) -> Part {
    let p = c.p;
    let label = ["8 人乗り (2-3-3)", "3 列目を外す", "2 列目の「6」の側を外す → 3 人"][stage.min(2)];
    Part::body(format!("{}\n{}", seats_stage(c, 400.0, 330.0, 0.2, stage), svg_text(400.0, 270.0, label, &type_style("md").weight(Weight::Bold), &tf(if stage == 2 { &p.emphasis } else { &p.text }))))
}

/// 国の通達の表紙を模した枠 (01 場面 5。文字は描き起こし)。「乗車定員の上限」は書いていない
pub fn notice_doc(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (x, y, dw, dh) = (420.0, 150.0, 640.0, 620.0);
    let mut parts = vec![rect(x, y, dw, dh, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(t.stroke.hairline * 2.0), rx: Some(4.0), ..Default::default() })];
    let ts = type_style("sm").weight(Weight::Bold);
    parts.push(svg_text(x + dw / 2.0, y + 80.0, "自動車の用途等の区分について", &ts, &tf(&p.text).anchor(Anchor::Middle)));
    parts.push(svg_text(x + dw / 2.0, y + 124.0, "(依命通達)", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    // 本文の行 (中身は描かない。線だけ)
    let mut ly = y + 190.0;
    for i in 0..10 {
        let lw = if i % 4 == 3 { dw * 0.5 } else { dw - 120.0 };
        parts.push(line(x + 60.0, ly, x + 60.0 + lw, ly, &p.text_muted, 6.0, &format!(" opacity=\"{}\"", num(t.color.opacity.grid_line))));
        ly += 40.0;
    }
    // 書いてあるのは「比べ方」だけ: 蛍光ペンの行
    parts.push(rect(x + 50.0, y + 330.0, dw - 100.0, 44.0, RectOpts { fill: Some(&p.cargo), opacity: Some(t.color.opacity.highlighter), rx: Some(0.0), ..Default::default() }));
    parts.push(svg_text(x + 64.0, y + 362.0, "荷物の床と人の床の比べ方", &type_style("sm"), &tf(&p.text)));
    // 虫めがねと「乗車定員の上限 → 書いていない」
    let (mx, my) = (1230.0, 380.0);
    parts.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"70\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>", num(mx), num(my), p.text, num(t.stroke.car_line)));
    parts.push(line(mx + 50.0, my + 50.0, mx + 110.0, my + 110.0, &p.text, t.stroke.car_line * 2.0, " stroke-linecap=\"round\""));
    parts.push(svg_text(mx + 140.0, my - 20.0, "乗車定員の上限", &type_style("md"), &tf(&p.text)));
    parts.push(svg_text(mx + 140.0, my + 60.0, "書いてへん", &type_style("lg").weight(Weight::Bold), &tf(&p.text)));
    Part::body(parts.join("\n"))
}

/// 重さの棒 (01 場面 10): 荷物を最小の 100kg にしても 2,075kg で、2,000kg の線を越える
pub fn weight_two_ton(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    // 1,500kg より下は省略 (棒の下の端を波線で切る)。赤 (×) はこの動画では場面 9 の 400kg だけなので使わない
    let (x0, base, k, from) = (560.0, 720.0, 0.8, 1500.0); // px/kg
    let bw = 260.0;
    let mut parts = Vec::new();
    let mut y = base;
    for (label, kg, fill) in [("車両重量 1,810", 1810.0 - from, p.surface.as_str()), ("人 165", 165.0, p.people.as_str()), ("荷物 100", 100.0, p.cargo.as_str())] {
        let hh = kg * k;
        y -= hh;
        parts.push(rect(x0, y, bw, hh, RectOpts { fill: Some(fill), stroke: Some(&p.text), sw: Some(t.stroke.hairline * 2.0), rx: Some(0.0), ..Default::default() }));
        parts.push(svg_text(x0 + bw + 24.0, y + hh / 2.0 + 12.0, label, &type_style("sm"), &tf(&p.text).tabular()));
    }
    parts.push(format!(
        "<path d=\"M{},{} l40,-14 l40,14 l40,-14 l40,14 l40,-14 l40,14 l20,-7\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
        num(x0),
        num(base - 20.0),
        p.bg,
        num(t.stroke.rule * 2.0)
    ));
    parts.push(svg_text(x0, base + 50.0, "1,500kg より下は省略", &type_style("xs"), &tf(&p.text_muted)));
    let ly = base - (2000.0 - from) * k;
    parts.push(line(x0 - 80.0, ly, x0 + bw + 520.0, ly, &p.text, t.stroke.dimension, " stroke-dasharray=\"10 8\""));
    parts.push(svg_text(x0 - 96.0, ly + 12.0, "2,000kg", &type_style("sm"), &tf(&p.text).anchor(Anchor::End).tabular()));
    parts.push(svg_text(x0 + bw / 2.0, y - 24.0, "2,075kg", &type_style("lg").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle).tabular()));
    parts.push(svg_text(1260.0, 300.0, "2 トン以下は無理", &type_style("md").weight(Weight::Bold), &tf(&p.text)));
    parts.push(svg_text(1260.0, 360.0, "→ 積める重さを大きく取る", &type_style("sm"), &tf(&p.text_muted)));
    Part::body(parts.join("\n"))
}

/// 乗車定員のものさし (01 の絵 7、場面 12)。tax なら税額も出す
pub fn ruler_seats(c: &Ctx, tax: bool) -> Part {
    let p = c.p;
    let t = tokens();
    let (x0, cell, y) = (300.0, 160.0, 420.0);
    let mut parts = Vec::new();
    for n in 1..=8 {
        let x = x0 + (n - 1) as f64 * cell;
        let fill = if n <= 3 { &p.surface } else { &p.people };
        parts.push(rect(x + 4.0, y, cell - 8.0, 120.0, RectOpts { fill: Some(fill), rx: Some(t.radius.all), ..Default::default() }));
        parts.push(svg_text(x + cell / 2.0, y + 80.0, &format!("{n} 人"), &type_style("md"), &tf(&p.text).anchor(Anchor::Middle).tabular()));
    }
    parts.push(svg_text(x0 + cell * 1.5, y - 40.0, "トラック", &type_style("md").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    parts.push(svg_text(x0 + cell * 5.5, y - 40.0, "貨客兼用", &type_style("md").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    parts.push(line(x0 + cell * 3.0, y - 90.0, x0 + cell * 3.0, y + 150.0, &p.text, t.stroke.rule, ""));
    if tax {
        let ns = type_style("lg").weight(Weight::Bold);
        parts.push(svg_text(x0 + cell * 1.5, y + 230.0, "8,000 円", &ns, &tf(&p.emphasis).anchor(Anchor::Middle).tabular()));
        parts.push(svg_text(x0 + cell * 5.5, y + 230.0, "16,000 円", &ns, &tf(&p.text).anchor(Anchor::Middle).tabular()));
        parts.push(svg_text(x0 + cell * 3.0, y + 300.0, "自動車税 (1 年)", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    }
    Part::body(parts.join("\n"))
}

/// 人数で変わるか (01 場面 13): 重量税・自賠責・高速は変わらない、自動車税だけ変わる
pub fn per_person(c: &Ctx) -> Part {
    let p = c.p;
    let s = type_style("md");
    let mut parts = Vec::new();
    for (i, (name, why)) in [("重量税", "車両総重量で決まる"), ("自賠責", "用途で決まる"), ("高速", "1 ナンバーかどうか")].iter().enumerate() {
        let cx = 480.0 + i as f64 * 480.0;
        parts.push(tag(cx, 220.0, name, &s, &p.surface, &p.text));
        parts.push(svg_text(cx, 360.0, why, &type_style("sm"), &tf(&p.text_muted).anchor(Anchor::Middle)));
        parts.push(svg_text(cx, 420.0, "人数では変わらない", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    }
    parts.push(tag(w() / 2.0, 540.0, "人数で変わるのは 自動車税", &type_style("md").weight(Weight::Bold), &p.surface, &p.emphasis));
    Part::body(parts.join("\n"))
}

/// カレンダーに毎年の印 (01 場面 16)
pub fn calendar_yearly(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let mut parts = Vec::new();
    for (i, year) in ["2026", "2027", "2028", "2029"].iter().enumerate() {
        let x = 300.0 + i as f64 * 340.0;
        parts.push(rect(x, 220.0, 280.0, 300.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(t.stroke.hairline * 2.0), ..Default::default() }));
        parts.push(rect(x, 220.0, 280.0, 60.0, RectOpts { fill: Some(&p.text), rx: Some(t.radius.all), ..Default::default() }));
        parts.push(svg_text(x + 140.0, 262.0, year, &type_style("sm").weight(Weight::Bold), &tf(&p.bg).anchor(Anchor::Middle).tabular()));
        parts.push(format!("<circle cx=\"{}\" cy=\"400\" r=\"60\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>", num(x + 140.0), p.emphasis, num(t.stroke.emphasis)));
        parts.push(svg_text(x + 140.0, 414.0, "車検", &type_style("sm"), &tf(&p.emphasis).anchor(Anchor::Middle)));
    }
    parts.push(svg_text(300.0, 640.0, "持込の手数料 1 回 2,600 円", &type_style("md").weight(Weight::Bold), &tf(&p.text).tabular()));
    parts.push(svg_text(300.0, 700.0, "(2026 年 4 月から。前は 2,300 円)", &type_style("xs"), &tf(&p.text_muted).tabular()));
    Part::body(parts.join("\n"))
}

/// トドロクの重量分布計算書 (01 の絵 11、場面 18)。画面を録る代わりの模式図 (入力 → 結果)
pub fn todoroku_screen(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    // 下の端は y 730 (字幕の板 y 745 より上。2026-11-28 に字幕を 60px にしたので 610 → 580)
    let (x, y, sw, sh) = (360.0, 150.0, 1200.0, 580.0);
    let mut parts = vec![
        rect(x, y, sw, sh, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.dimension), ..Default::default() }),
        rect(x, y, sw, 64.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(t.stroke.dimension), ..Default::default() }),
        svg_text(x + 32.0, y + 44.0, "tk.doany.io/tools/weight", &type_style("sm"), &tf(&p.text_muted)),
        svg_text(x + 60.0, y + 140.0, "重量分布計算書", &type_style("md").weight(Weight::Bold), &tf(&p.text)),
    ];
    // 前軸 + 後軸 = 車両総重量 2,325 (場面 9b の値。空車は前が重く、荷物と 2 列目の人で後ろが増える。デモの値、2026-11-28)
    // 2026-11-28: 実物 (doa/todoroku の CargoCalc) に合わせ、類別の最大車両総重量を入れる欄・上限・判定にした。車両総重量の数値は有料なので出さない
    let rows = [("前軸の重さ", "1,140 kg"), ("後軸の重さ", "1,185 kg"), ("座席の位置", "2 列目 左"), ("最大の総重量", "2,340 kg")];
    for (i, (k, v)) in rows.iter().enumerate() {
        let ry = y + 200.0 + i as f64 * 74.0;
        parts.push(svg_text(x + 60.0, ry + 40.0, k, &type_style("sm"), &tf(&p.text)));
        parts.push(rect(x + 300.0, ry, 260.0, 56.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text_muted), sw: Some(t.stroke.hairline * 2.0), ..Default::default() }));
        parts.push(svg_text(x + 540.0, ry + 40.0, v, &type_style("sm"), &tf(&p.text).anchor(Anchor::End).tabular()));
    }
    parts.push(arrow(x + 620.0, y + 330.0, x + 700.0, y + 330.0, &p.text_muted, t.stroke.dimension));
    parts.push(svg_text(x + 740.0, y + 260.0, "判定 (前輪荷重割合など)", &type_style("sm"), &tf(&p.text_muted)));
    parts.push(svg_text(x + 740.0, y + 320.0, "OK", &type_style("lg").weight(Weight::Bold), &tf(&p.text)));
    parts.push(svg_text(x + 740.0, y + 400.0, "積める重さの上限", &type_style("sm"), &tf(&p.text_muted)));
    parts.push(svg_text(x + 740.0, y + 460.0, "350 kg", &type_style("lg").weight(Weight::Bold), &tf(&p.emphasis).tabular()));
    parts.push(svg_text(x + 60.0, y + sh - 40.0, "判定までは無料 (ログインして使う)", &type_style("xs"), &tf(&p.text_muted)));
    Part::body(parts.join("\n"))
}

/// 上から見た荷室とベッド (02 の絵 7、場面 3): 右側だけの細長い台 (斜線)。床の色・仕切り・タイヤハウス・左の席の後ろは「台なし」。前が右。
/// 形は動きの部品 (mparts/v02.rs) と同じ (02 の計画 §6 の 6)
pub fn bed_top(c: &Ctx) -> Part {
    crate::mparts::v02::bed_top_static(c)
}

/// 材料 (02 の絵 3、場面 4): 胴縁の断面 30×40・3×6 のコンパネ 1 枚・5 つ折りのマット
pub fn materials(c: &Ctx, which: usize) -> Part {
    let p = c.p;
    let t = tokens();
    let mut parts = Vec::new();
    let sw = t.stroke.rule;
    if which == 0 || which == 3 {
        // 胴縁の断面 (角を落とした 30×40mm)。5px/mm
        let (x, y) = (if which == 3 { 260.0 } else { 760.0 }, 300.0);
        parts.push(rect(x, y, 150.0, 200.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(sw), rx: Some(18.0), ..Default::default() }));
        parts.push(dimension(c, x, x + 150.0, y - 30.0, "30"));
        parts.push(dimension_v(c, x + 190.0, y, y + 200.0, "40", false));
        parts.push(svg_text(x + 75.0, y + 300.0, "胴縁 (角を落とす)", &type_style("sm"), &tf(&p.text).anchor(Anchor::Middle)));
    }
    if which == 1 || which == 3 {
        // 3×6 のコンパネ (910×1820mm)
        let (x, y, k) = (if which == 3 { 780.0 } else { 560.0 }, 300.0, 0.3);
        parts.push(rect(x, y, 1820.0 * k, 910.0 * k, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(sw), rx: Some(2.0), ..Default::default() }));
        parts.push(dimension(c, x, x + 1820.0 * k, y - 30.0, "約 180cm"));
        parts.push(dimension_v(c, x - 30.0, y, y + 910.0 * k, "約 90cm", true));
        parts.push(svg_text(x + 910.0 * k, y + 910.0 * k + 70.0, "JAS コンパネ 3×6 を 1 枚", &type_style("sm"), &tf(&p.text).anchor(Anchor::Middle)));
    }
    if which == 2 || which == 3 {
        // 5 つ折りのマット (灰 = 薄い字の色 50%・5 面の折り目。02 の計画 §6 の 3)
        let (x, y) = (if which == 3 { 1400.0 } else { 660.0 }, 340.0);
        let fw = if which == 3 { 64.0 } else { 120.0 };
        for i in 0..5 {
            parts.push(rect(x + i as f64 * fw, y, fw, 160.0, RectOpts { fill: Some(&p.text_muted), opacity: Some(0.5), rx: Some(0.0), ..Default::default() }));
            parts.push(rect(x + i as f64 * fw, y, fw, 160.0, RectOpts { stroke: Some(&p.text), sw: Some(t.stroke.hairline), rx: Some(0.0), ..Default::default() }));
        }
        parts.push(svg_text(x + fw * 2.5, y + 240.0, "5 つ折りのマット", &type_style("sm"), &tf(&p.text).anchor(Anchor::Middle)));
    }
    Part::body(parts.join("\n"))
}

/// 荷室の右側の寸法 (02 の絵 2、場面 5): 台 約 80×190cm・高さ 約 40cm・下にペール缶・後ろはタイヤハウスの上
pub fn cargo_dims(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let k = 0.42; // px/mm (横から見た図)
    let (x0, floor) = (420.0, 640.0);
    let mut parts = vec![line(x0 - 40.0, floor, x0 + 1900.0 * k + 120.0, floor, &p.text, t.stroke.car_line, "")];
    // 台 (天板と脚)
    let top = floor - 400.0 * k;
    parts.push(rect(x0, top - 18.0, 1900.0 * k, 18.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(t.stroke.dimension), rx: Some(0.0), ..Default::default() }));
    // タイヤハウス (台の後ろの端の下。台の後ろの端 1900mm が、タイヤハウス 1600〜2300mm の前半分の上にかかる。02 の計画 §6 の 1)
    parts.push(format!(
        "<path d=\"M{},{} A{} {} 0 0 1 {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>",
        num(r(x0 + 1600.0 * k)),
        num(floor),
        num(r(350.0 * k)),
        num(r(350.0 * k)),
        num(r(x0 + 2300.0 * k)),
        num(floor),
        p.text_muted,
        num(t.stroke.rule)
    ));
    for mm in [40.0, 900.0, 1700.0] {
        parts.push(rect(x0 + mm * k, top, 12.0, 400.0 * k, RectOpts { fill: Some(&p.text), rx: Some(0.0), ..Default::default() }));
    }
    // ペール缶 (20L、約 30×35cm) と、缶の上と天板の下のすき間
    parts.push(rect(x0 + 300.0 * k, floor - 350.0 * k, 300.0 * k, 350.0 * k, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.dimension), ..Default::default() }));
    parts.push(svg_text(x0 + 450.0 * k, floor - 160.0 * k, "20L", &type_style("xs"), &tf(&p.text).anchor(Anchor::Middle)));
    parts.push(line(x0 + 450.0 * k, top + 2.0, x0 + 450.0 * k, floor - 350.0 * k - 2.0, &p.text, t.stroke.rule, " stroke-dasharray=\"4 4\""));
    // 長さと幅の数字は描かない (台本: 台の長さは出さない・幅は上からの図で出す)
    parts.push(dimension_v(c, x0 - 40.0, top, floor, "約 40cm", true));
    parts.push(svg_text(x0 + 1950.0 * k, floor + 50.0, "タイヤハウス", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    parts.push(svg_text(x0, floor + 100.0, "数字は写真からの目安", &type_style("xs"), &tf(&p.text_muted)));
    Part::body(parts.join("\n"))
}

/// コンパネの切り方 (02 の絵 5、場面 7): 3×6 を 1 枚 → 前の板 約 70cm と残りの後ろの板。幅は約 80cm に切る
pub fn panel_cut(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let k = 0.5;
    // 2026-11-28: 下の注が字幕の板にかかっていた (02 のダイジェスト) ので 100 上げた
    let (x, y) = (500.0, 200.0);
    let (pw, ph) = (1820.0 * k, 910.0 * k);
    let mut parts = vec![rect(x, y, pw, ph, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(2.0), ..Default::default() })];
    let dash = " stroke-dasharray=\"14 10\"";
    // 長さを前と後ろの 2 つに (真ん中あたりの目安。分け方の寸法は描かない)、幅を約 80cm に (02 の計画 §6 の 2)
    parts.push(line(x + pw / 2.0, y - 20.0, x + pw / 2.0, y + ph + 20.0, &p.text, t.stroke.dimension, dash));
    parts.push(line(x - 20.0, y + 800.0 * k, x + pw + 20.0, y + 800.0 * k, &p.text, t.stroke.dimension, dash));
    parts.push(rect(x, y + 800.0 * k, pw, 110.0 * k, RectOpts { fill: Some(&p.bg), opacity: Some(0.6), rx: Some(0.0), ..Default::default() }));
    parts.push(svg_text(x + pw / 4.0, y + 400.0 * k, "前", &type_style("md").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    parts.push(svg_text(x + pw * 3.0 / 4.0, y + 400.0 * k, "後ろ", &type_style("md").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    parts.push(dimension_v(c, x - 40.0, y, y + ph, "元の幅 約 90cm", true));
    parts.push(dimension_v(c, x + pw + 40.0, y, y + 800.0 * k, "約 80cm", false));
    parts.push(svg_text(x, y + ph + 70.0, "3×6 (約 90×180cm) を 1 枚。切る線は点線・数字は写真からの目安", &type_style("xs"), &tf(&p.text_muted)));
    Part::body(parts.join("\n"))
}

/// 寝たときの断面 (02 の絵 8、場面 9): 足を伸ばして約 185cm・頭の上に座れるくらいの空き
pub fn bed_section(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let k = 0.42;
    let (x0, floor) = (400.0, 700.0);
    let top = floor - 400.0 * k;
    let roof = floor - 1300.0 * k;
    let mut parts = vec![
        line(x0 - 40.0, floor, x0 + 2000.0 * k, floor, &p.text, t.stroke.car_line, ""),
        line(x0 - 40.0, roof, x0 + 2000.0 * k, roof, &p.text, t.stroke.car_line, ""),
        rect(x0, top - 18.0, 1900.0 * k, 18.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(t.stroke.dimension), rx: Some(0.0), ..Default::default() }),
        // マット (灰 = 薄い字の色 50%・5 面の折り目。02 の計画 §6 の 3)
        rect(x0 + 20.0 * k, top - 18.0 - 30.0 * k, 1850.0 * k, 30.0 * k, RectOpts { fill: Some(&p.text_muted), opacity: Some(0.5), rx: Some(4.0), ..Default::default() }),
    ];
    for i in 1..5 {
        let fx = x0 + 20.0 * k + 1850.0 * k * i as f64 / 5.0;
        parts.push(line(fx, top - 18.0 - 30.0 * k, fx, top - 18.0, &p.text, t.stroke.hairline, ""));
    }
    // 横たわる人 (頭・胴・脚を丸い棒で)
    let py = top - 18.0 - 30.0 * k - 60.0;
    parts.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"40\" fill=\"{}\"/>", num(r(x0 + 120.0 * k)), num(r(py + 10.0)), p.text_muted));
    parts.push(rect(x0 + 260.0 * k, py - 10.0, 1500.0 * k, 50.0, RectOpts { fill: Some(&p.text_muted), rx: Some(25.0), ..Default::default() }));
    parts.push(dimension(c, x0 + 20.0 * k, x0 + 1870.0 * k, py - 70.0, "約 185cm"));
    parts.push(dimension_v(c, x0 + 1950.0 * k, roof, top - 18.0, "座れるくらいの空き", false));
    parts.push(svg_text(x0, floor + 60.0, "1 人用・足をまっすぐ伸ばせる", &type_style("sm"), &tf(&p.text)));
    Part::body(parts.join("\n"))
}

/// 高速の料金の札 (01 場面 15 のスマッシュカットの「次」の絵): 「高速代 約1.2倍」と「普通車 → 中型車」
pub fn fee_tag(c: &Ctx) -> Part {
    let p = c.p;
    let big = type_style("xxl").weight(Weight::Bold);
    Part::body(format!(
        "{}\n{}\n{}\n{}",
        svg_text(w() / 2.0, 300.0, "高速代", &type_style("lg"), &tf(&p.text).anchor(Anchor::Middle)),
        svg_text(w() / 2.0 - 40.0, 520.0, "約1.2", &big, &tf(&p.text).anchor(Anchor::Middle).tabular()),
        svg_text(w() / 2.0 + measure("約1.2", &big, true) / 2.0 - 10.0, 520.0, "倍", &type_style("lg"), &tf(&p.text)),
        svg_text(w() / 2.0, 660.0, "普通車 → 中型車", &type_style("md"), &tf(&p.text_muted).anchor(Anchor::Middle))
    ))
}

/// 重さのブロック (01 の絵 6、場面 9b): 上限 2,340kg の線と、事前の計算 (1,890 + 165 + 250) と量ったあと (1,810 + 165 + 350)
pub fn weight_blocks(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (base, k, from) = (720.0, 0.62, 1500.0);
    let bw = 240.0;
    let mut parts = Vec::new();
    // 省略の注は土台 (印の前)。ほかは要素 <!--el:名前--> (reveal.rs)
    parts.push(svg_text(440.0, base + 100.0, "1,500kg より下は省略", &type_style("xs"), &tf(&p.text_muted)));
    for (i, (title, car, cargo)) in [("事前の計算", 1890.0, 250.0), ("量ったあと", 1810.0, 350.0)].iter().enumerate() {
        let x0 = 520.0 + i as f64 * 520.0;
        parts.push(format!("<!--el:{title}-->"));
        let mut y = base;
        for (label, kg, fill) in
            [(format!("車両重量 {}", locale(*car)), car - from, p.surface.as_str()), ("人 165".to_string(), 165.0, p.people.as_str()), (format!("荷物 {}", locale(*cargo)), *cargo, p.cargo.as_str())]
        {
            parts.push(format!("<!--el:{label}-->"));
            let hh = kg * k;
            y -= hh;
            parts.push(rect(x0, y, bw, hh, RectOpts { fill: Some(fill), stroke: Some(&p.text), sw: Some(t.stroke.hairline * 2.0), rx: Some(0.0), ..Default::default() }));
            parts.push(svg_text(x0 + bw + 16.0, y + hh / 2.0 + 10.0, &label, &type_style("xs"), &tf(&p.text).tabular()));
        }
        parts.push(svg_text(x0 + bw / 2.0, base + 50.0, title, &type_style("sm").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
        parts.push(format!("<!--el:{}kg-->", locale(car + 165.0 + cargo)));
        parts.push(svg_text(x0 + bw / 2.0, y - 20.0, &format!("{}kg", locale(car + 165.0 + cargo)), &type_style("sm"), &tf(&p.text).anchor(Anchor::Middle).tabular()));
    }
    parts.push("<!--el:上限 2,340kg-->".to_string());
    let ly = base - (2340.0 - from) * k;
    parts.push(line(440.0, ly, 1560.0, ly, &p.emphasis, t.stroke.dimension, " stroke-dasharray=\"10 8\""));
    parts.push(svg_text(1560.0, ly - 16.0, "上限 2,340kg", &type_style("sm"), &tf(&p.emphasis).anchor(Anchor::End).tabular()));
    Part::body(parts.join("\n"))
}

/// 後ろから見た出し入れ口 (01 場面 11a): 開いた口 幅 約 1.3m・高さ 約 1.0〜1.2m (写真からの目安)
pub fn rear_opening(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let k = 0.3; // px/mm
    let (cx, ground) = (760.0, 740.0);
    let (bw, bh) = (1795.0 * k, 1870.0 * k);
    let x0 = cx - bw / 2.0;
    let mut parts = vec![
        line(x0 - 60.0, ground, x0 + bw + 60.0, ground, &p.text_muted, t.stroke.hairline * 2.0, ""),
        rect(x0, ground - bh, bw, bh - 120.0 * k, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.car_line), rx: Some(40.0), ..Default::default() }),
    ];
    for dx in [260.0, 1535.0] {
        parts.push(rect(x0 + dx * k - 110.0 * k, ground - 700.0 * k, 220.0 * k, 700.0 * k, RectOpts { fill: Some(&p.text), rx: Some(20.0), ..Default::default() }));
    }
    // 開いた口 (1,300 × 1,100mm。床は地面から約 600mm)
    let (ow, oh, floor) = (1300.0 * k, 1100.0 * k, 600.0 * k);
    parts.push(rect(cx - ow / 2.0, ground - floor - oh, ow, oh, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(16.0), ..Default::default() }));
    parts.push(dimension(c, cx - ow / 2.0, cx + ow / 2.0, ground - floor - oh - 40.0, "約 1.3m"));
    parts.push(dimension_v(c, cx + ow / 2.0 + 60.0, ground - floor - oh, ground - floor, "約 1.0〜1.2m", false));
    parts.push(svg_text(1250.0, 300.0, "800mm を大きく超える", &type_style("md").weight(Weight::Bold), &tf(&p.emphasis)));
    parts.push(svg_text(1250.0, 360.0, "測るのは「開いた口」の高さ", &type_style("sm"), &tf(&p.text)));
    parts.push(svg_text(1250.0, 410.0, "(荷室の高さではない)", &type_style("xs"), &tf(&p.text_muted)));
    parts.push(svg_text(x0, ground + 50.0, "写真からの目安", &type_style("xs"), &tf(&p.text_muted)));
    Part::body(parts.join("\n"))
}

/// 仕切り (01 の絵 12、場面 11b)。side = false: 上からの図 (残した席の右横にワイヤーネット)・true: 右のスライドドアから見た図 (背もたれの上端の破線)
pub fn partition(c: &Ctx, side: bool) -> Part {
    let p = c.p;
    let t = tokens();
    if !side {
        let k = 0.2;
        let (x0, y0) = (400.0, 330.0);
        let len = 4730.0 * k;
        let xf = |mm: f64| x0 + len - mm * k;
        let yf = |mm: f64| y0 + mm * k;
        let seat_front = 2090.0 - 455.0 / 2.0;
        let ny = yf(140.0 + 475.0 + 40.0);
        return Part::body(format!(
            "{}\n{}\n{}\n{}",
            seats_stage(c, x0, y0, k, 2),
            line(xf(seat_front + 600.0), ny, xf(seat_front - 100.0), ny, &p.emphasis, t.stroke.emphasis, " stroke-dasharray=\"8 6\""),
            svg_text(xf(seat_front + 250.0), y0 + 1795.0 * k + 60.0, "仕切り (ワイヤーネット 約 60×120cm)", &type_style("sm"), &tf(&p.emphasis).anchor(Anchor::Middle)),
            svg_text(x0, y0 - 40.0, "仕切りは席の横の 1 枚だけ", &type_style("md"), &tf(&p.text))
        ));
    }
    // 横から見た席 (座面・背もたれ) と、背もたれの上端の破線・その下に積んだ荷物
    let (gx, floor) = (560.0, 700.0);
    let mut parts = vec![
        line(gx - 100.0, floor, gx + 900.0, floor, &p.text, t.stroke.car_line, ""),
        rect(gx, floor - 200.0, 260.0, 60.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(12.0), ..Default::default() }),
        rect(gx + 220.0, floor - 470.0, 60.0, 330.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(12.0), ..Default::default() }),
        line(gx + 100.0, floor - 140.0, gx + 100.0, floor, &p.text, t.stroke.rule, ""),
    ];
    let top = floor - 470.0;
    parts.push(line(gx + 180.0, top, gx + 900.0, top, &p.text, t.stroke.dimension, " stroke-dasharray=\"12 8\""));
    parts.push(svg_text(gx + 900.0, top - 20.0, "積載はこの高さまで", &type_style("sm"), &tf(&p.text).anchor(Anchor::End)));
    for (i, hh) in [200.0, 280.0, 160.0].iter().enumerate() {
        let x = gx + 340.0 + i as f64 * 180.0;
        parts.push(rect(x, floor - hh, 160.0, *hh, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(t.stroke.hairline * 2.0), rx: Some(6.0), ..Default::default() }));
    }
    parts.push(svg_text(gx - 100.0, 160.0, "席の後ろは背もたれが仕切りの代わり", &type_style("md"), &tf(&p.text)));
    parts.push(svg_text(gx - 100.0, 210.0, "(最大積載量 500kg 以下のとき)", &type_style("xs"), &tf(&p.text_muted)));
    Part::body(parts.join("\n"))
}

/// 検査官とのやりとり (01 場面 11c。レガシィのときの話)
pub fn inspection_talk(c: &Ctx) -> Part {
    let p = c.p;
    Part::body(format!(
        "{}\n{}\n{}\n{}",
        bubble_at(c, 360.0, 220.0, "ボルトで留めていない", false),
        svg_text(360.0, 190.0, "検査官", &type_style("xs"), &tf(&p.text_muted)),
        bubble_at(c, 860.0, 450.0, "ボルトも回せば外れる", false),
        svg_text(860.0, 420.0, "そう返したら、そのまま通った (レガシィのとき)", &type_style("xs"), &tf(&p.text_muted))
    ))
}

/// ベッドの分解図 (02 の絵 4): 1 段目 胴縁のはしご形の枠 (前と後ろの 2 つ) と脚 6 本・2 段目 コンパネ 2 枚・3 段目 5 つ折りのマット (灰)。
/// 右の札は外した (02 の計画 §6 の 3・4)。形は動きの部品 (mparts/v02.rs) と同じ
pub fn bed_exploded(c: &Ctx) -> Part {
    crate::mparts::v02::bed_exploded_static(c)
}

/// 台を載せる (02 の絵 6): 横の線画の後ろのドアから、台を 1 つずつ入れる
pub fn bed_loading(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    Part::body(format!(
        "{}\n{}\n{}\n{}",
        delica_side(c, 700.0, 700.0, 0.17),
        rect(250.0, 520.0, 340.0, 40.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(4.0), ..Default::default() }),
        arrow(600.0, 540.0, 780.0, 540.0, &p.text, t.stroke.dimension),
        svg_text(250.0, 330.0, "1 つずつ後ろのドアから入れ、右側に沿って奥へ", &type_style("sm"), &tf(&p.text))
    ))
}

// ---- 動きの計画 (design/motion/01.md) の部品。要素は <!--el:名前--> で分け、reveal/01.toml で出す時刻と形を決める ----

pub(crate) fn el(name: &str) -> String {
    format!("<!--el:{name}-->")
}

/// 写真の上の注釈 (白い字と薄い板。m-19-note と同じ形)
pub(crate) fn joke_note_on_photo(c: &Ctx, lines: &[&str]) -> String {
    let p = c.p;
    let s = type_style("sm");
    let w = lines.iter().map(|l| measure(l, &s, false)).fold(0.0, f64::max) + 40.0;
    let n = lines.len() as f64;
    let (x1, h) = (1824.0, 36.0 * 1.4 * n + 28.0);
    let y0 = 700.0 - h;
    let plate = p.dark_scene.clone().unwrap_or(p.text.clone());
    let mut body = format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{plate}\" opacity=\"0.55\"/>", x1 - w, y0, w, h);
    for (i, l) in lines.iter().enumerate() {
        body.push('\n');
        body.push_str(&svg_text(x1 - 20.0, y0 + 14.0 + 36.0 + i as f64 * 36.0 * 1.4, l, &s, &tf(&p.bg).anchor(Anchor::End)));
    }
    body
}

/// 囲みの枠 (annot-box。3px・強調の紺・角 4px)
pub fn annot_box(c: &Ctx, x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { stroke: Some(&c.p.emphasis), sw: Some(3.0), rx: Some(4.0), ..Default::default() })
}

/// 01 場面 4: 座席を外す (8 席 → 3 列目を外す → 6 の側を外す → 3 人)。席を 1 つずつ要素にする
pub fn m_seats(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (x0, y0, k) = (400.0, 330.0, 0.2);
    let (len, wid) = (4730.0 * k, 1795.0 * k);
    let xf = |mm: f64| x0 + len - mm * k;
    let yf = |mm: f64| y0 + mm * k;
    let seat_rect = |front: f64, left: f64, sw_mm: f64, fill: &str, stroke: &str, dash: Option<&str>| {
        rect(
            xf(front + 455.0),
            yf(left),
            455.0 * k,
            sw_mm * k,
            RectOpts { fill: Some(fill), stroke: Some(stroke), sw: Some(if dash.is_some() { t.stroke.dimension } else { t.stroke.rule }), rx: Some(t.radius.all), dash, ..Default::default() },
        )
    };
    let none = "none";
    let mut v = vec![rect(x0, y0, len, wid, RectOpts { stroke: Some(&p.text), sw: Some(t.stroke.car_line), rx: Some(48.0), ..Default::default() })];
    v.push(arrow(x0 + len + 30.0, y0 + wid / 2.0, x0 + len + 100.0, y0 + wid / 2.0, &p.text_muted, t.stroke.dimension));
    v.push(svg_text(x0 + len + 65.0, y0 + wid / 2.0 - 24.0, "前", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    // 外した席の点線の枠 (土台。席の下に隠れていて、席が外れると見える)
    let lefts = [140.0, 660.0, 1180.0];
    for l in lefts {
        v.push(seat_rect(2090.0 - 455.0 / 2.0, l, 475.0, none, &p.text_muted, Some("10 8")));
        v.push(seat_rect(2900.0, l, 475.0, none, &p.text_muted, Some("10 8")));
    }
    v.push(el("前の席"));
    v.push(seat_rect(1150.0, 160.0, 510.0, &p.surface, &p.text, None));
    v.push(seat_rect(1150.0, 1795.0 - 160.0 - 510.0, 510.0, &p.surface, &p.text, None));
    for (i, l) in lefts.iter().enumerate() {
        v.push(el(&format!("2列目 {}", ["左", "中", "右"][i])));
        v.push(seat_rect(2090.0 - 455.0 / 2.0, *l, 475.0, &p.surface, &p.text, None));
    }
    for (i, l) in lefts.iter().enumerate() {
        v.push(el(&format!("3列目 {}", ["左", "中", "右"][i])));
        v.push(seat_rect(2900.0, *l, 475.0, &p.surface, &p.text, None));
    }
    v.push(el("見出し"));
    v.push(svg_text(400.0, 270.0, "8 人乗り (2-3-3)", &type_style("md").weight(Weight::Bold), &tf(&p.text)));
    let pad = 14.0;
    v.push(el("囲み 3列目"));
    v.push(annot_box(c, xf(2900.0 + 455.0) - pad, yf(140.0) - pad, 455.0 * k + pad * 2.0, (1180.0 + 475.0 - 140.0) * k + pad * 2.0));
    // 4:6 の分かれ目と「4」「6」
    let split = yf(140.0 + 475.0 + 22.0);
    let sx = xf(2090.0 - 455.0 / 2.0 + 455.0);
    v.push(el("分かれ目"));
    v.push(line(xf(2090.0 + 300.0), split, xf(2090.0 - 300.0), split, &p.emphasis, t.stroke.rule, ""));
    v.push(svg_text(sx - 36.0, yf(140.0 + 475.0 / 2.0) + 12.0, "4", &type_style("sm").weight(Weight::Bold), &tf(&p.emphasis).anchor(Anchor::Middle)));
    v.push(svg_text(sx - 36.0, yf(660.0 + 1015.0 / 2.0) + 12.0, "6", &type_style("sm").weight(Weight::Bold), &tf(&p.emphasis).anchor(Anchor::Middle)));
    v.push(el("囲み 6の側"));
    v.push(annot_box(c, xf(2090.0 - 455.0 / 2.0 + 455.0) - pad, yf(660.0) - pad, 455.0 * k + pad * 2.0, (1180.0 + 475.0 - 660.0) * k + pad * 2.0));
    v.push(el("残す席"));
    v.push(seat_rect(2090.0 - 455.0 / 2.0, 140.0, 475.0, &p.people, &p.text, None));
    let num_at = |x: f64, y: f64, n: &str| svg_text(x, y + 14.0, n, &type_style("md").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle));
    v.push(el("番号 1 2"));
    v.push(num_at(xf(1150.0 + 455.0 / 2.0), yf(160.0 + 255.0), "1"));
    v.push(num_at(xf(1150.0 + 455.0 / 2.0), yf(1795.0 - 160.0 - 255.0), "2"));
    v.push(el("番号 3"));
    v.push(num_at(xf(2090.0), yf(140.0 + 237.0), "3"));
    v.push(el("前2 + 左1 = 3人"));
    v.push(svg_text(400.0, y0 + wid + 55.0, "前 2 + 左 1 = 3 人", &type_style("md").weight(Weight::Bold), &tf(&p.emphasis)));
    Part::body(v.join("\n"))
}

/// 01 場面 6: 条件 5 つ (番号と箱・条件の字・右に小さな絵 cond-icons)。チェックはここでは付けない
pub fn m_checklist(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let s = type_style("md");
    let bx = 40.0;
    let row_h = 120.0;
    let x = margin() + t.grid.column_width + t.grid.gutter;
    let y = 220.0;
    let ix = 1380.0; // 絵の左
    let items = ["荷物の床が 1m² 以上", "荷物の床が人の床より広い", "荷物の重さが人の重さより重い", "出し入れ口が縦横 800mm 以上", "人と荷物の間に仕切り"];
    let xs = type_style("xs");
    // 5 つの箱は土台 (場面 5 の終わりに同じ位置に出ているので、消さずにつなぐ。2026-11-28)
    let mut v: Vec<String> = (0..items.len()).map(|i| rect(x, y + i as f64 * row_h, bx, bx, RectOpts { stroke: Some(&p.text_muted), sw: Some(t.stroke.rule), ..Default::default() })).collect();
    for (i, label) in items.iter().enumerate() {
        let yy = y + i as f64 * row_h;
        let base = yy + bx / 2.0 + metrics(&s).cap_height / 2.0;
        v.push(el(&format!("{}.", i + 1)));
        v.push(svg_text(x + bx + 28.0, base, &format!("{}.", i + 1), &s, &tf(&p.text)));
        v.push(el(&format!("条件 {}", i + 1)));
        v.push(svg_text(x + bx + 28.0 + measure("0. ", &s, false), base, label, &s, &tf(&p.text)));
        let cy = yy + bx / 2.0;
        match i {
            0 => {
                v.push(el("絵1 四角"));
                v.push(rect(ix, cy - 40.0, 80.0, 80.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(t.stroke.dimension), rx: Some(4.0), ..Default::default() }));
                v.push(svg_text(ix + 100.0, cy + 10.0, "1m²", &xs, &tf(&p.text)));
            }
            1 => {
                v.push(el("絵2 床の大小"));
                v.push(rect(ix, cy - 34.0, 120.0, 68.0, RectOpts { fill: Some(&p.cargo), rx: Some(4.0), ..Default::default() }));
                v.push(svg_text(ix + 150.0, cy + 12.0, ">", &type_style("md").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
                v.push(rect(ix + 180.0, cy - 18.0, 48.0, 36.0, RectOpts { fill: Some(&p.people), rx: Some(4.0), ..Default::default() }));
            }
            2 => {
                // 天秤: 台と腕 (荷物の側が下がった形)
                let (cx0, top) = (ix + 120.0, cy - 20.0);
                v.push(el("絵3 天秤"));
                v.push(line(cx0, top, cx0, cy + 44.0, &p.text, t.stroke.rule, ""));
                v.push(line(cx0 - 40.0, cy + 44.0, cx0 + 40.0, cy + 44.0, &p.text, t.stroke.rule, ""));
                v.push(line(cx0 - 110.0, top + 14.0, cx0 + 110.0, top - 14.0, &p.text, t.stroke.rule, ""));
                v.push(el("絵3 ブロック"));
                v.push(rect(cx0 - 140.0, top + 12.0 - 52.0, 72.0, 52.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(t.stroke.dimension), rx: Some(4.0), ..Default::default() }));
                v.push(rect(cx0 + 74.0, top - 12.0 - 34.0, 44.0, 34.0, RectOpts { fill: Some(&p.people), stroke: Some(&p.text), sw: Some(t.stroke.dimension), rx: Some(4.0), ..Default::default() }));
                v.push(el("55kg"));
                v.push(svg_text(cx0 + 140.0, top - 20.0, "1 人 55kg", &xs, &tf(&p.text).tabular()));
            }
            3 => {
                v.push(el("絵4 口"));
                v.push(rect(ix, cy - 44.0, 100.0, 88.0, RectOpts { stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(8.0), ..Default::default() }));
                v.push(el("絵4 800"));
                v.push(line(ix, cy + 58.0, ix + 100.0, cy + 58.0, &p.text, t.stroke.dimension, ""));
                v.push(line(ix + 114.0, cy - 44.0, ix + 114.0, cy + 44.0, &p.text, t.stroke.dimension, ""));
                v.push(svg_text(ix + 130.0, cy + 10.0, "800 以上", &xs, &tf(&p.text).tabular()));
            }
            _ => {
                v.push(el("絵5 席と箱"));
                v.push(rect(ix, cy - 30.0, 48.0, 60.0, RectOpts { fill: Some(&p.people), rx: Some(4.0), ..Default::default() }));
                v.push(rect(ix + 110.0, cy - 30.0, 80.0, 60.0, RectOpts { fill: Some(&p.cargo), rx: Some(4.0), ..Default::default() }));
                v.push(el("絵5 仕切り"));
                v.push(line(ix + 79.0, cy - 50.0, ix + 79.0, cy + 50.0, &p.text, 3.0, ""));
            }
        }
    }
    Part::body(v.join("\n"))
}

/// 01 場面 9b: 最大積載量の決め方 (ブロックを下から積む。400 の赤のブロックは線を越えて消え、350 が空の箱に収まる)
pub fn m_weight(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    // 2026-11-28: 字幕を 60px にしたので、下の注が字幕の板 (y 745 から) に重ならないよう、基準の線を 640 → 610・縮尺を 0.62 → 0.56 にした (場面 10 の s09_11.rs もそろえる)
    let (base, k, from) = (610.0, 0.56, 1500.0);
    let bw = 240.0;
    let ky = |kg: f64| base - (kg - from) * k;
    let xs = type_style("xs");
    let block = |x: f64, top: f64, bot: f64, fill: &str| {
        rect(x, ky(top), bw, ky(bot) - ky(top), RectOpts { fill: Some(fill), stroke: Some(&p.text), sw: Some(t.stroke.hairline * 2.0), rx: Some(0.0), ..Default::default() })
    };
    let label = |x: f64, top: f64, bot: f64, s: &str| svg_text(x + bw + 16.0, (ky(top) + ky(bot)) / 2.0 + 10.0, s, &xs, &tf(&p.text).tabular());
    let (xl, xr) = (520.0, 1040.0);
    let ly = ky(2340.0);
    let mut v = vec![line(440.0, base, 1600.0, base, &p.text, t.stroke.rule, ""), svg_text(1600.0, base + 50.0, "1,500kg より下は省略", &xs, &tf(&p.text_muted).anchor(Anchor::End))];
    v.push(el("上限の線"));
    v.push(line(440.0, ly, 1560.0, ly, &p.text, t.stroke.dimension, " stroke-dasharray=\"10 8\""));
    v.push(el("上限 2,340kg"));
    v.push(svg_text(1560.0, ly - 16.0, "上限 2,340kg", &type_style("sm"), &tf(&p.text).anchor(Anchor::End).tabular()));
    v.push(el("この下に収める"));
    for i in 0..3 {
        let ax = 780.0 + i as f64 * 20.0;
        v.push(arrow(ax, ly + 8.0, ax, ly + 44.0, &p.text, t.stroke.dimension));
    }
    v.push(svg_text(846.0, ly + 36.0, "この下に", &xs, &tf(&p.text)));
    v.push(svg_text(846.0, ly + 68.0, "収める", &xs, &tf(&p.text)));
    v.push(el("事前の計算"));
    v.push(svg_text(xl + bw / 2.0, base + 50.0, "事前の計算", &type_style("sm").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("左 車両重量"));
    v.push(block(xl, 1890.0, 1500.0, &p.surface));
    v.push(el("車両重量 1,890"));
    v.push(label(xl, 1890.0, 1500.0, "車両重量 1,890"));
    v.push(el("左 人と荷物"));
    v.push(block(xl, 2055.0, 1890.0, &p.surface));
    v.push(label(xl, 2055.0, 1890.0, "人 165"));
    v.push(block(xl, 2305.0, 2055.0, &p.cargo));
    v.push(label(xl, 2305.0, 2055.0, "荷物 250"));
    v.push(el("量ったあと"));
    v.push(svg_text(xr + bw / 2.0, base + 50.0, "量ったあと", &type_style("sm").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("右 車両重量"));
    v.push(block(xr, 1810.0, 1500.0, &p.surface));
    v.push(el("車両重量 1,810"));
    v.push(label(xr, 1810.0, 1500.0, "車両重量 1,810"));
    v.push(el("−80"));
    v.push(svg_text(xr - 24.0, ky(1850.0) + 10.0, "−80", &xs, &tf(&p.text).anchor(Anchor::End).tabular()));
    v.push(el("右 人 165"));
    v.push(block(xr, 1975.0, 1810.0, &p.surface));
    v.push(label(xr, 1975.0, 1810.0, "人 165"));
    // 空の箱: 24px 下に描いておき、09b-02「算出される」で shift(0, -24) して上限の線に届く (選んで大きくするのではなく、決まりで算出される最大の値。2026-11-28)
    v.push(el("空の箱"));
    v.push(rect(xr, ly + 24.0, bw, ky(1975.0) - ly - 24.0, RectOpts { stroke: Some(&p.text_muted), sw: Some(t.stroke.dimension), dash: Some("10 8"), ..Default::default() }));
    v.push(svg_text(xr + bw / 2.0, (ly + 24.0 + ky(1975.0)) / 2.0 + 10.0, "最大積載量 = ?", &xs, &tf(&p.text_muted).anchor(Anchor::Middle)));
    // 線の上の左に「車両総重量 = 車 + 人 + 荷物」(薄い字。09b-09 の「全部足す」の前置き)
    v.push(el("車両総重量の札"));
    v.push(svg_text(440.0, ly - 16.0, "車両総重量 = 車 + 人 + 荷物", &xs, &tf(&p.text_muted)));
    // 出典 (09b-02「決まりです」)
    v.push(el("出典 53条"));
    v.push(svg_text(1600.0, base + 85.0, "保安基準 第53条第1項・審査事務規程 7-124 (1)", &xs, &tf(&p.text_muted).anchor(Anchor::End)));
    // 上限の値の蛍光ペン (09b-06「2340から」)・囲み (字の色 3px)
    let wl = measure("上限 2,340kg", &type_style("sm"), false);
    v.push(el("蛍光ペン 上限"));
    v.push(rect(1560.0 - wl - 6.0, ly - 40.0, wl + 12.0, 28.0, RectOpts { fill: Some(&p.cargo), opacity: Some(0.45), rx: Some(2.0), ..Default::default() }));
    let callout = |x: f64, y: f64, w: f64, h: f64| crate::mparts::kit::callout_box(c, x, y, w, h);
    v.push(el("囲み 1810"));
    v.push(callout(xr - 8.0, ky(1810.0) - 8.0, bw + 16.0, ky(1500.0) - ky(1810.0) + 16.0));
    let dx = xr + bw + 230.0;
    v.push(el("365"));
    v.push(line(dx, ky(1975.0), dx, ly, &p.text, t.stroke.dimension, ""));
    v.push(line(dx - 10.0, ky(1975.0), dx + 10.0, ky(1975.0), &p.text, t.stroke.dimension, ""));
    v.push(line(dx - 10.0, ly, dx + 10.0, ly, &p.text, t.stroke.dimension, ""));
    v.push(svg_text(dx + 20.0, (ky(1975.0) + ly) / 2.0 + 10.0, "365", &xs, &tf(&p.text).tabular()));
    v.push(el("50kg 刻み"));
    for i in 0..8 {
        let yy = ky(1975.0 + 50.0 * i as f64);
        v.push(line(dx - 16.0, yy, dx, yy, &p.text_muted, t.stroke.hairline * 2.0, ""));
    }
    v.push(svg_text(dx + 20.0, ky(1975.0) + 40.0, "50kg 刻み", &xs, &tf(&p.text_muted)));
    v.push(el("囲み 365"));
    v.push(callout(dx - 24.0, ly - 10.0, 110.0, ky(1975.0) - ly + 20.0));
    v.push(el("400"));
    v.push(block(xr, 2375.0, 1975.0, &p.alert));
    v.push(svg_text(xr + bw / 2.0, (ky(2375.0) + ky(1975.0)) / 2.0 + 10.0, "400 ×", &xs, &tf(&p.bg).anchor(Anchor::Middle).tabular()));
    v.push(el("350"));
    v.push(block(xr, 2325.0, 1975.0, &p.cargo));
    v.push(label(xr, 2325.0, 1975.0, "荷物 350"));
    v.push(el("365 → 350kg"));
    v.push(svg_text(440.0, base + 120.0, "365 → 350kg (50kg 刻み)・審査事務規程 5-3-9 (16) ②", &xs, &tf(&p.text_muted)));
    // 右の柱の左に、下から上までの括弧 (09b-09「全部足す」)
    let bx = xr - 14.0;
    v.push(el("括弧"));
    v.push(line(bx, ky(1500.0), bx, ky(2325.0), &p.text, t.stroke.dimension, ""));
    v.push(line(bx, ky(1500.0), bx + 8.0, ky(1500.0), &p.text, t.stroke.dimension, ""));
    v.push(line(bx, ky(2325.0), bx + 8.0, ky(2325.0), &p.text, t.stroke.dimension, ""));
    // 09b-10: 「−80」の囲みと、350 の横の札「+100kg」
    v.push(el("囲み −80"));
    v.push(callout(xr - 92.0, ky(1850.0) - 22.0, 72.0, 40.0));
    v.push(el("+100kg"));
    v.push(svg_text(xr + bw + 16.0, (ky(2325.0) + ky(1975.0)) / 2.0 + 50.0, "+100kg", &xs, &tf(&p.text).tabular()));
    v.push(el("2,325kg"));
    // 合計は右の柱の上の端の右 (柱の上は安全域の外・柱の左は「この下に収める」と重なるため、2026-11-27)
    v.push(svg_text(xr + bw + 16.0, ky(2325.0) + 34.0, "2,325kg", &type_style("sm").weight(Weight::Bold), &tf(&p.text).tabular()));
    // 右上の小さな 1〜5 のリスト (場面 7〜11b と同じ。9b-09 のあとにチェック 3)
    v.extend(crate::mparts::s05_08::mini(c, 3));
    Part::body(v.join("\n"))
}
