//! 図に、読み上げに合わせて要素を足していく (持ち主「読み上げ中に、徐々にアニメーションで追加していくみたいな形にはできないの？」、2026-11-23)。
//! - 図 (out/svg/<部品>.svg) を、土台 (枠・軸・線画など) と要素に分ける。要素は `<!--el:名前-->` の印から次の印まで
//!   (印が無い部品は、字 (<text>) の 1 行ずつを要素にし、ほかの行は土台にする)
//! - 要素を出す時刻は、要素の字 (ラベル・数値) が読み上げの文に出てくる所を探して決める (2 字ずつの重なり)。見つからない要素は図が出た時に出す
//! - 対応は `design/reveal/NN.toml` に持つ (台本は書き換えない)。無ければ下書きを書き、あれば読む (手で直せる)
//! - 出入りの形 (Enter): フェード (+ 下から 8px)・線を引く (左から見せる)・数え上げ・伸びる・めくれる・移動 (A → B)・消える。
//!   動いている間だけコマごとに描き、動き終わったら止まった絵にする (hook::push_anim)
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::re;
use crate::js::{num, trim};
use crate::tokens::ease_out;

/// 呼ばれるたびに作らない正規表現 (bbox は render のコマごとに呼ばれる)
static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]+>"));
static TRAILING_ZERO: LazyLock<Regex> = LazyLock::new(|| re(r"(\d+\.\d*?)0+\b"));
static ATTR: LazyLock<Regex> = LazyLock::new(|| re(r#"\b(x|y|x1|x2|y1|y2|cx|cy|width|height)="(-?[0-9.]+)""#));
static POINTS: LazyLock<Regex> = LazyLock::new(|| re(r#"points="([^"]+)""#));
static OPEN_TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[a-zA-Z][^>]*>"));
static TEXT_RUN: LazyLock<Regex> = LazyLock::new(|| re(r">([^<]*)<"));

/// 要素の出入りの形 (design/motion/01.md §1.1 の名前に合わせる)
#[derive(Clone, Debug, PartialEq)]
pub enum Enter {
    /// フェード + 下から rise px
    Fade,
    /// 線を引く (要素の左の端から右の端へ見せる)
    Draw,
    /// 線を引く (上の端から下へ見せる。縦の矢印など)
    DrawDown,
    /// 数え上げ (字の中の数を 0 から)。言う前は出さない
    Count,
    /// 伸びる (要素の下の端から上へ、か左から右へ。横長なら左から、縦長なら下から)
    Grow,
    /// めくれる (縦に 0 → 1。中心は要素の上の辺)
    Flip,
    /// 移動して入る (dx, dy だけ離れた所から、元の位置へ。フェードつき)
    Move(f64, f64),
    /// 消える (透明度 1 → 0)
    Vanish,
    /// 薄くする (透明度 1 → 0.35)。出ている要素に使う
    Dim,
    /// 出ている要素が (dx, dy) だけ動いて、そこに留まる
    Shift(f64, f64),
    /// 出ている要素が (dx, dy) だけ動きながら消える (席が外れる・ブロックが抜けるなど)
    Out(f64, f64),
    /// 出ている要素が (dx, dy) だけ動きながら s 倍になって留まる (縮んで隅に寄る・マッチカット)。拡大の中心は要素の真ん中
    To(f64, f64, f64),
    /// 出ている要素が、下の端を軸に縦だけ s 倍になって留まる (ブロックが縮む・戻る)
    ScaleY(f64),
}

fn args(rest: &str) -> Vec<f64> {
    rest.trim_matches(|c| c == '(' || c == ')' || c == ' ').split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

impl Enter {
    pub fn parse(s: &str) -> Enter {
        let s = trim(s);
        if let Some(rest) = s.strip_prefix("to").or_else(|| s.strip_prefix("corner")) {
            let v = args(rest);
            return Enter::To(v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(1.0));
        }
        if let Some(rest) = s.strip_prefix("sy") {
            return Enter::ScaleY(args(rest).first().copied().unwrap_or(1.0));
        }
        for (pre, mk) in [("move", Enter::Move as fn(f64, f64) -> Enter), ("shift", Enter::Shift), ("out", Enter::Out)] {
            if let Some(rest) = s.strip_prefix(pre) {
                let v = args(rest);
                return mk(v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0));
            }
        }
        match s {
            "draw" => Enter::Draw,
            "draw-down" | "grow-down" => Enter::DrawDown,
            "count" => Enter::Count,
            "grow" => Enter::Grow,
            "flip" => Enter::Flip,
            "vanish" => Enter::Vanish,
            "dim" => Enter::Dim,
            _ => Enter::Fade,
        }
    }
    pub fn name(&self) -> String {
        match self {
            Enter::Fade => "fade".into(),
            Enter::Draw => "draw".into(),
            Enter::DrawDown => "draw-down".into(),
            Enter::Count => "count".into(),
            Enter::Grow => "grow".into(),
            Enter::Flip => "flip".into(),
            Enter::Move(x, y) => format!("move({}, {})", num(*x), num(*y)),
            Enter::Vanish => "vanish".into(),
            Enter::Dim => "dim".into(),
            Enter::Shift(x, y) => format!("shift({}, {})", num(*x), num(*y)),
            Enter::Out(x, y) => format!("out({}, {})", num(*x), num(*y)),
            Enter::To(x, y, s) => format!("to({}, {}, {})", num(*x), num(*y), num(*s)),
            Enter::ScaleY(s) => format!("sy({})", num(*s)),
        }
    }
    /// 要素を出す形か (出す前は見せない)。そうでない形 (消える・薄くする・動く) は、出ている要素に使う
    pub fn enters(&self) -> bool {
        !matches!(self, Enter::Vanish | Enter::Dim | Enter::Shift(..) | Enter::Out(..) | Enter::To(..) | Enter::ScaleY(..))
    }
    /// 長さ (秒)。tokens の motion.anim と motion/01.md §1.1 に合わせる
    pub fn sec(&self, a: &crate::tokens::Anim) -> f64 {
        match self {
            Enter::Count => a.count_up_sec,
            Enter::Grow | Enter::Draw | Enter::DrawDown => a.draw_sec,
            Enter::Flip => 0.4,
            Enter::Move(..) | Enter::Shift(..) | Enter::ScaleY(..) => 0.5,
            Enter::To(..) => 0.6,
            Enter::Out(..) => 0.4,
            Enter::Vanish => 0.2,
            Enter::Fade | Enter::Dim => 0.35,
        }
    }
}

/// 図の要素 (名前と SVG の行)
#[derive(Clone, Debug)]
pub struct Element {
    pub name: String,
    pub svg: String,
}

/// SVG の字の中身 (タグを外し、&amp; などを戻す)
pub fn text_of(line: &str) -> String {
    let re = &*TAG;
    re.replace_all(line, "").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").trim().to_string()
}

/// 部品の SVG (wrap_svg の形) を、土台と要素に分ける
pub fn split(svg: &str) -> (String, Vec<Element>) {
    let lines: Vec<&str> = svg.lines().collect();
    // 頭の <svg …> と終わりの </svg> を外す
    let body: Vec<&str> = lines.iter().copied().filter(|l| !l.starts_with("<svg") && !l.starts_with("</svg")).collect();
    let marked = body.iter().any(|l| l.contains("<!--el:"));
    let mut base = Vec::new();
    let mut els: Vec<Element> = Vec::new();
    if marked {
        for l in body {
            if let Some(i) = l.find("<!--el:") {
                let name = l[i + 7..].split("-->").next().unwrap_or("").to_string();
                els.push(Element { name, svg: String::new() });
                continue;
            }
            match els.last_mut() {
                Some(e) => {
                    e.svg.push_str(l);
                    e.svg.push('\n');
                }
                None => base.push(l),
            }
        }
    } else {
        for l in body {
            let t = text_of(l);
            if l.contains("<text") && !t.is_empty() {
                // 同じ字の行が続く (数と単位を別に書いた) なら 1 つの要素にまとめない (字ごと)
                els.push(Element { name: t, svg: format!("{l}\n") });
            } else {
                base.push(l);
            }
        }
    }
    // 同じ名前が 2 つ以上あれば、2 つ目から「#2」などを付ける (reveal/NN.toml で見分ける)
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for e in els.iter_mut() {
        let n = seen.entry(e.name.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            e.name = format!("{}#{}", e.name, n);
        }
    }
    (base.join("\n"), els)
}

/// 見比べるための字: 漢字・仮名・英数字だけ、全角は半角に、桁区切りのカンマを外す
fn norm(s: &str) -> Vec<char> {
    use unicode_normalization::UnicodeNormalization;
    s.nfkc().filter(|c| c.is_alphanumeric()).collect()
}

/// 要素の字を、文の字の中で探す。2 字ずつの重なりが要素の半分以上なら、その文 (と、文の中の最初に重なった所の割合) を返す。
/// 数だけの要素 (「2,325kg」など) は、数の字の並びが文にあれば当たり
pub fn find_sentence(label: &str, sentences: &[String]) -> Option<(usize, f64)> {
    // 名前の後ろの「#2」(同じ名前の 2 つ目) は外す。小数の終わりの 0 は外す (「2.60」→「2.6」)
    let label = label.split('#').next().unwrap_or(label);
    let label = TRAILING_ZERO.replace_all(label, "$1");
    let l = norm(&label);
    // 1 字の名前 (「前」など) は、文の中の偶然の一致になりやすいので探さない
    if l.len() < 2 {
        return None;
    }
    // まず語そのもの (全体の一致) を探す。無いときだけ 2 字ずつの重なりで探す (前の別の語の 2 字に当たって早く動かないように。motion/01.md §5)
    for (k, s) in sentences.iter().enumerate() {
        let sc = norm(s);
        if sc.len() >= l.len()
            && let Some(i) = sc.windows(l.len()).position(|w| w == l.as_slice())
        {
            return Some((k, i as f64 / sc.len() as f64));
        }
    }
    let grams: Vec<(char, char)> = l.windows(2).map(|w| (w[0], w[1])).collect();
    for (k, s) in sentences.iter().enumerate() {
        let sc = norm(s);
        if sc.is_empty() {
            continue;
        }
        if grams.is_empty() {
            if let Some(i) = sc.iter().position(|c| *c == l[0]) {
                return Some((k, i as f64 / sc.len() as f64));
            }
            continue;
        }
        let mut hit = 0;
        let mut first: Option<usize> = None;
        for g in &grams {
            if let Some(i) = sc.windows(2).position(|w| w[0] == g.0 && w[1] == g.1) {
                hit += 1;
                first = Some(first.map_or(i, |f| f.min(i)));
            }
        }
        let digits: String = l.iter().filter(|c| c.is_ascii_digit()).collect();
        // 数は、数の字の並びそのものの所 (「165」の中の「65」に当てない。前後が数でない所)
        let dv: Vec<char> = digits.chars().collect();
        let num_at = if dv.len() >= 2 {
            sc.windows(dv.len()).enumerate().position(|(i, w)| w == dv.as_slice() && (i == 0 || !sc[i - 1].is_ascii_digit()) && sc.get(i + dv.len()).is_none_or(|c| !c.is_ascii_digit()))
        } else {
            None
        };
        if num_at.is_some() || hit * 2 >= grams.len().max(1) && hit >= 1 {
            let at = num_at.or(first).unwrap_or(0) as f64 / sc.len() as f64;
            return Some((k, at));
        }
    }
    None
}

/// 要素の SVG のおおよその囲み (x0, y0, x1, y1)。x・y・width・height・x1・x2・y1・y2・points の数から取る
pub fn bbox(svg: &str) -> (f64, f64, f64, f64) {
    let attr = &*ATTR;
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    // 要素 (タグ) ごとに x+width・y+height も足す
    let pts_re = &*POINTS;
    let tag_re = &*OPEN_TAG;
    for tag in tag_re.find_iter(svg) {
        let mut a = std::collections::HashMap::new();
        for c in attr.captures_iter(tag.as_str()) {
            a.insert(c[1].to_string(), c[2].parse::<f64>().unwrap_or(0.0));
        }
        let text = tag.as_str().starts_with("<text");
        for k in ["x", "x1", "x2", "cx"] {
            if let Some(v) = a.get(k) {
                xs.push(*v);
                if k == "x" {
                    xs.push(v + a.get("width").copied().unwrap_or(if text { 200.0 } else { 0.0 }));
                }
            }
        }
        for k in ["y", "y1", "y2", "cy"] {
            if let Some(v) = a.get(k) {
                ys.push(*v);
                if k == "y" {
                    ys.push(v + a.get("height").copied().unwrap_or(0.0));
                    if text {
                        ys.push(v - 40.0);
                    }
                }
            }
        }
        if let Some(pts) = pts_re.captures(tag.as_str()) {
            for (i, n) in pts[1].split([',', ' ']).filter_map(|x| x.parse::<f64>().ok()).enumerate() {
                if i % 2 == 0 { xs.push(n) } else { ys.push(n) }
            }
        }
    }
    let mn = |v: &[f64], d: f64| v.iter().copied().fold(f64::INFINITY, f64::min).min(d);
    let mx = |v: &[f64], d: f64| v.iter().copied().fold(f64::NEG_INFINITY, f64::max).max(d);
    if xs.is_empty() || ys.is_empty() {
        return (0.0, 0.0, 1920.0, 1080.0);
    }
    (mn(&xs, f64::INFINITY) - 4.0, mn(&ys, f64::INFINITY) - 4.0, mx(&xs, f64::NEG_INFINITY) + 4.0, mx(&ys, f64::NEG_INFINITY) + 4.0)
}

fn r3(x: f64) -> String {
    num((x * 1000.0).round() / 1000.0)
}

fn clip(id: &str, x: f64, y: f64, w: f64, h: f64, inner: &str) -> String {
    format!("<clipPath id=\"{id}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath><g clip-path=\"url(#{id})\">{inner}</g>", r3(x), r3(y), r3(w.max(0.01)), r3(h.max(0.01)))
}

/// 出す形 (enters() の形) の、進み p の SVG
pub fn element_svg(e: &Element, enter: &Enter, p: f64, rise: f64) -> String {
    if p <= 0.0 {
        return String::new();
    }
    if p >= 1.0 {
        return e.svg.clone();
    }
    let k = ease_out(p);
    let id = format!("c{:x}", (e.name.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)) % 0xffffff));
    match enter {
        Enter::Fade => format!("<g opacity=\"{}\" transform=\"translate(0 {})\">{}</g>", r3(k), r3(rise * (1.0 - k)), e.svg),
        Enter::Draw => {
            let (x0, y0, x1, y1) = bbox(&e.svg);
            clip(&id, x0, y0, (x1 - x0) * k, y1 - y0, &e.svg)
        }
        Enter::DrawDown => {
            let (x0, y0, x1, y1) = bbox(&e.svg);
            clip(&id, x0, y0, x1 - x0, (y1 - y0) * k, &e.svg)
        }
        Enter::Grow => {
            // 縦長なら下から、横長なら左から
            let (x0, y0, x1, y1) = bbox(&e.svg);
            if y1 - y0 > x1 - x0 {
                clip(&id, x0, y1 - (y1 - y0) * k, x1 - x0, (y1 - y0) * k, &e.svg)
            } else {
                clip(&id, x0, y0, (x1 - x0) * k, y1 - y0, &e.svg)
            }
        }
        Enter::Count => {
            // 字の中の数を数え上げる (タグの外の数だけ)。図形も一緒なら、頭の短い間にフェードで出す
            let re = &*TEXT_RUN;
            let s = re.replace_all(&e.svg, |m: &regex::Captures| {
                let t = &m[1];
                let st = t.find(|c: char| c.is_ascii_digit());
                let en = t.rfind(|c: char| c.is_ascii_digit()).map(|i| i + 1);
                match (st, en) {
                    (Some(a), Some(b)) => format!(">{}{}{}<", &t[..a], crate::svg::count_text(&t[a..b], p), &t[b..]),
                    _ => m[0].to_string(),
                }
            });
            format!("<g opacity=\"{}\">{}</g>", r3((p * 4.0).min(1.0)), s)
        }
        Enter::Flip => {
            let (_, y0, _, _) = bbox(&e.svg);
            format!("<g transform=\"translate(0 {}) scale(1 {}) translate(0 {})\">{}</g>", r3(y0), r3(k.max(0.001)), r3(-y0), e.svg)
        }
        Enter::Move(dx, dy) => format!("<g opacity=\"{}\" transform=\"translate({} {})\">{}</g>", r3((k * 2.0).min(1.0)), r3(dx * (1.0 - k)), r3(dy * (1.0 - k)), e.svg),
        _ => e.svg.clone(),
    }
}

/// 出ている要素 (svg) にかける形 (消える・薄くする・動く) の、進み p の SVG
pub fn apply(svg: &str, enter: &Enter, p: f64) -> String {
    if p <= 0.0 || svg.is_empty() {
        return svg.to_string();
    }
    let k = ease_out(p.min(1.0));
    match enter {
        Enter::Vanish => {
            if p >= 1.0 {
                String::new()
            } else {
                format!("<g opacity=\"{}\">{svg}</g>", r3(1.0 - k))
            }
        }
        Enter::Dim => format!("<g opacity=\"{}\">{svg}</g>", r3(1.0 - 0.65 * k)),
        Enter::Shift(dx, dy) => format!("<g transform=\"translate({} {})\">{svg}</g>", r3(dx * k), r3(dy * k)),
        Enter::To(dx, dy, s) => {
            let (x0, y0, x1, y1) = bbox(svg);
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            format!("<g transform=\"translate({} {}) scale({}) translate({} {})\">{svg}</g>", r3(cx + dx * k), r3(cy + dy * k), r3(1.0 + (s - 1.0) * k), r3(-cx), r3(-cy))
        }
        Enter::ScaleY(s) => {
            let (_, _, _, y1) = bbox(svg);
            format!("<g transform=\"translate(0 {}) scale(1 {}) translate(0 {})\">{svg}</g>", r3(y1), r3(1.0 + (s - 1.0) * k), r3(-y1))
        }
        Enter::Out(dx, dy) => {
            if p >= 1.0 {
                String::new()
            } else {
                format!("<g opacity=\"{}\" transform=\"translate({} {})\">{svg}</g>", r3(1.0 - k), r3(dx * k), r3(dy * k))
            }
        }
        _ => svg.to_string(),
    }
}

/// 1 つの要素に、時刻の順の動き (形と進み) を重ねた SVG。最初の動きが「出す形」なら、それまでは見せない
pub fn compose(e: &Element, acts: &[(Enter, f64)], rise: f64) -> String {
    let mut svg = match acts.first() {
        Some((en, _)) if en.enters() => String::new(),
        _ => e.svg.clone(),
    };
    for (en, p) in acts {
        if en.enters() {
            if *p > 0.0 {
                svg = element_svg(e, en, *p, rise);
            }
        } else {
            svg = apply(&svg, en, *p);
        }
    }
    svg
}

/// reveal/NN.toml の 1 行 (場面・部品・要素 → 文の番号・語・出入りの形)
#[derive(Clone, Debug, Default)]
pub struct Rule {
    pub scene: String,
    pub part: String,
    pub element: String,
    /// 場面の中の文の番号 (1 から)。0 なら図が出た時
    pub sentence: usize,
    pub word: Option<String>,
    pub enter: String,
    /// 効果音 (flip・thud・click。台本の「音」の列のものだけ)。動きが止まる所で鳴らす
    pub sound: Option<String>,
}

/// reveal/NN.toml を読む (この道具が書く形だけを読む小さな読み手: [[reveal]] と「名前 = "字" / 数」)
pub fn load(path: &Path) -> Vec<Rule> {
    parse_rules(&read_all(path))
}

/// [[reveal]] の行を読む
pub fn parse_rules(text: &str) -> Vec<Rule> {
    let mut out: Vec<Rule> = Vec::new();
    let mut on = false;
    for line in text.lines() {
        let l = line.split(" #").next().unwrap_or("").trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with("[[") {
            on = l == "[[reveal]]";
            if on {
                out.push(Rule { enter: "fade".into(), ..Default::default() });
            }
            continue;
        }
        let (true, Some((k, v))) = (on, l.split_once('=')) else { continue };
        let (k, v) = (k.trim(), v.trim());
        let sv = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or(v).replace("\\\"", "\"");
        let Some(r) = out.last_mut() else { continue };
        match k {
            "scene" => r.scene = sv,
            "part" => r.part = sv,
            "element" => r.element = sv,
            "sentence" => r.sentence = sv.parse().unwrap_or(0),
            "word" => r.word = Some(sv).filter(|w| !w.is_empty()),
            "enter" => r.enter = sv,
            "sound" => r.sound = Some(sv).filter(|s| !s.is_empty()),
            _ => {}
        }
    }
    out
}

/// 場面のつなぎ ([[trans]]: scene = 場面・kind = slide(+1) / slide(-1) / shrink / wipe・side = in / out・sec = 長さ)
#[derive(Clone, Debug)]
pub struct TransRule {
    pub scene: String,
    pub kind: super::timeline::TransKind,
    /// true = 入り (場面の頭)・false = 抜け (場面の終わり)
    pub entering: bool,
    pub sec: f64,
}

pub fn parse_trans_kind(s: &str) -> super::timeline::TransKind {
    use super::timeline::TransKind;
    let s = trim(s);
    if let Some(rest) = s.strip_prefix("slide") {
        let d: f64 = rest.trim_matches(|c| c == '(' || c == ')' || c == ' ').parse().unwrap_or(1.0);
        return TransKind::Slide(if d < 0.0 { -1.0 } else { 1.0 });
    }
    match s {
        "shrink" => TransKind::Shrink,
        _ => TransKind::Wipe,
    }
}

/// reveal/NN.toml の [[trans]] を読む
pub fn load_trans(path: &Path) -> Vec<TransRule> {
    let text = read_all(path);
    let mut out: Vec<TransRule> = Vec::new();
    let mut on = false;
    for line in text.lines() {
        let l = line.split(" #").next().unwrap_or("").trim();
        if l.starts_with("[[") {
            on = l == "[[trans]]";
            if on {
                out.push(TransRule { scene: String::new(), kind: super::timeline::TransKind::Wipe, entering: true, sec: 0.5 });
            }
            continue;
        }
        let (true, Some((k, v)), Some(r)) = (on, l.split_once('='), out.last_mut()) else { continue };
        let v = v.trim().trim_matches('"');
        match k.trim() {
            "scene" => r.scene = v.to_string(),
            "kind" => r.kind = parse_trans_kind(v),
            "side" => r.entering = v != "out",
            "sec" => r.sec = v.parse().unwrap_or(0.5),
            _ => {}
        }
    }
    out
}

/// reveal/NN.toml の形で書く
pub fn write_rules(rules: &[Rule], video: &str) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\\\""));
    let mut out = format!(
        "# {video} の図に、読み上げに合わせて要素を足す対応 (design/src/edit/reveal.rs)。台本は書き換えない。\n\
         # scene = 場面・part = 部品 (out/svg の名前)・element = 要素 (部品の字か <!--el:名前--> の名前)・\n\
         # sentence = 場面の中の文の番号 (1 から。0 なら図が出た時)・word = 文の中の語 (その語の所から。無くてよい)・\n\
         # enter = 出入りの形 (fade・draw・draw-down・count・grow・flip・move(dx, dy)・vanish・dim・shift(dx, dy)・out(dx, dy)・to(dx, dy, s)・sy(s))・sound = 効果音 (flip・thud・click。台本の音の列のものだけ)\n\
         # 場面の中のカットは [[cut]] (scene・sentence・word・pic・in・out)。手で書く場面は reveal/NN/*.toml に分ける (そこに出る場面は、このファイルの行を使わない)\n\
         # このファイルがあれば edit はこれを読む (無い要素は自動で探す)。消せば、次の edit が下書きを書き直す\n\n"
    );
    for r in rules {
        out.push_str("[[reveal]]\n");
        out.push_str(&format!("scene = {}\npart = {}\nelement = {}\nsentence = {}\n", q(&r.scene), q(&r.part), q(&r.element), r.sentence));
        if let Some(w) = &r.word {
            out.push_str(&format!("word = {}\n", q(w)));
        }
        out.push_str(&format!("enter = {}\n", q(&r.enter)));
        if let Some(s) = &r.sound {
            out.push_str(&format!("sound = {}\n", q(s)));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find() {
        let s = vec!["1つ目。荷物を積む床が、1平方メートル以上あること。".to_string(), "2つ目。荷物の床が、人の座る床より広いこと。".to_string()];
        assert_eq!(find_sentence("荷物の床が人の床より広い", &s).map(|x| x.0), Some(1));
        assert_eq!(find_sentence("車両重量 1,810", &["量ると1810キロ".to_string()]).map(|x| x.0), Some(0));
        assert!(find_sentence("ぜんぜん関係ない", &s).is_none());
    }

    #[test]
    fn rules_roundtrip() {
        let r = vec![Rule { scene: "6".into(), part: "checklist".into(), element: "a \"b\"".into(), sentence: 2, word: Some("床".into()), enter: "fade".into(), sound: None }];
        let back = load_str(&write_rules(&r, "01"));
        assert_eq!(back[0].element, "a \"b\"");
        assert_eq!(back[0].sentence, 2);
    }

    fn load_str(s: &str) -> Vec<Rule> {
        let p = std::env::temp_dir().join("reveal-test.toml");
        std::fs::write(&p, s).unwrap();
        load(&p)
    }
}

/// reveal/NN.toml と、reveal/NN/ の中の *.toml (名前の順) をつないで読む (場面ごとにファイルを分けてよい)
pub fn read_all(path: &Path) -> String {
    let mut text = std::fs::read_to_string(path).unwrap_or_default();
    let dir = path.with_extension("");
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut fs: Vec<std::path::PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
        fs.sort();
        for f in fs {
            text.push('\n');
            text.push_str(&std::fs::read_to_string(&f).unwrap_or_default());
        }
    }
    text
}

/// 場面の中のカット ([[cut]]: scene・sentence・word・pic・in・out)。pic は部品の名前 (out/svg の名前) か「photo:写真の名前の一部」。
/// sentence・word の所から次のカットまで、その絵を出す (最初のカットは場面の頭から)。in・out は場面のつなぎ (slide(+1) など。sec は 0.5)
#[derive(Clone, Debug, Default)]
pub struct CutRule {
    pub scene: String,
    pub sentence: usize,
    pub word: Option<String>,
    pub pic: String,
    pub enter: Option<String>,
    pub exit: Option<String>,
    /// この絵の上に重ねる部品 (写真の上の札・注など。要素の動きは [[reveal]] の part に書く)
    pub over: Option<String>,
}

pub fn load_cuts(path: &Path) -> Vec<CutRule> {
    let text = read_all(path);
    let mut out: Vec<CutRule> = Vec::new();
    let mut on = false;
    for line in text.lines() {
        let l = line.split(" #").next().unwrap_or("").trim();
        if l.starts_with("[[") {
            on = l == "[[cut]]";
            if on {
                out.push(CutRule::default());
            }
            continue;
        }
        let (true, Some((k, v)), Some(r)) = (on, l.split_once('='), out.last_mut()) else { continue };
        let v = v.trim().trim_matches('"').to_string();
        match k.trim() {
            "scene" => r.scene = v,
            "sentence" => r.sentence = v.parse().unwrap_or(0),
            "word" => r.word = Some(v).filter(|w| !w.is_empty()),
            "pic" => r.pic = v,
            "in" => r.enter = Some(v),
            "out" => r.exit = Some(v),
            "over" => r.over = Some(v).filter(|x| !x.is_empty()),
            _ => {}
        }
    }
    out
}
