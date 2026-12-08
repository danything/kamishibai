//! SVG の部品。どれも 1920×1080 の透明な一枚に、置く場所に置いて書く
//! (Resolve は解像度の違う静止画を拡大して合わせるので、全画面の大きさにそろえる)。
//! 色・字体・線・角はすべて tokens.json から。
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

pub fn wrap_svg(part: &Part, with_bg: Option<&Palette>) -> String {
    let pw = part.width.unwrap_or(w());
    let ph = part.height.unwrap_or(h());
    let bg = match with_bg {
        Some(p) if !part.bg => format!("<rect width=\"{}\" height=\"{}\" fill=\"{}\"/>", num(pw), num(ph), p.bg),
        _ => String::new(),
    };
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{bg}{}\n</svg>\n", part.body, w = num(pw), h = num(ph))
}

// ---- 要素の区切り。部品の中を <!--el:名前--> で分け、reveal (NN/reveal.toml) で出す時刻と形を決める ----

pub(crate) fn el(name: &str) -> String {
    format!("<!--el:{name}-->")
}
