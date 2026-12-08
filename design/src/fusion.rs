//! DaVinci Resolve の Fusion のテンプレート (.setting) を書き出す。
//! 書き方は Resolve に付いてくる例 (Templates.drfx の Edit/Titles/Clean and Simple Lower Third.setting・
//! Fade On.setting、Support/Developer/Fusion Templates/README.txt) に合わせた。
//!
//! 決め:
//! - 道具は Text+・Background・RectangleMask・Merge・Transform・XYPath・BezierSpline・KeyStretcher だけ
//!   (無料版で使えるもの。ResolveFX は使わない)
//! - 入りと出の秒数は tokens の値で固定。クリップを伸ばしても、間 (待ち) だけが伸びる (KeyStretcher)
//! - 座標は 0〜1 (左下が原点)。Text+ の Size は画像の幅に対する割合 (マニュアルの Text+ の節)
use crate::color::hex_to_rgb;
use crate::js::{num, round as jround};
use crate::tokens::{Palette, bezier, frames, tokens};

fn w() -> f64 {
    tokens().video.width
}
fn h() -> f64 {
    tokens().video.height
}
fn round(n: f64, d: i32) -> f64 {
    let k = 10f64.powi(d);
    jround(n * k) / k
}
/// Text+ の Size: 字の大きさ (px) ÷ 画像の幅。sizeFactor は Resolve で測って直すための係数
fn text_size(px: f64) -> f64 {
    round((px / w()) * tokens().fusion.text_size_factor, 5)
}
fn nx(px: f64) -> f64 {
    round(px / w(), 5)
}
fn ny(px_from_top: f64) -> f64 {
    round(1.0 - px_from_top / h(), 5)
}
fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}
fn sec(name: &str) -> f64 {
    let d = &tokens().motion.duration;
    match name {
        "instant" => d.instant,
        "exit" => d.exit,
        "enter" => d.enter,
        "stroke" => d.stroke,
        "build" => d.build,
        _ => panic!("motion.duration に {name} が無い"),
    }
}

// ---- アニメーションの曲線 -------------------------------------------------------

/// ease は次のキーまでの曲線
#[derive(Clone, Copy)]
struct Key {
    t: f64,
    v: f64,
    ease: Option<[f64; 4]>,
}

fn k(t: f64, v: f64) -> Key {
    Key { t, v, ease: None }
}
fn ke(t: f64, v: f64, e: &str) -> Key {
    Key { t, v, ease: Some(bezier(e)) }
}

/// BezierSpline のキー。区間ごとに CSS の cubic-bezier を Fusion のハンドル (LH/RH) に直す
fn spline(name: &str, keys: &[Key]) -> String {
    let mut lines = Vec::new();
    for (i, kk) in keys.iter().enumerate() {
        let mut parts = vec![num(round(kk.v, 5))];
        if i > 0 {
            let prev = keys[i - 1];
            let e = prev.ease.unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let (dt, dv) = (kk.t - prev.t, kk.v - prev.v);
            parts.push(format!("LH = {{ {}, {} }}", num(round(prev.t + e[2] * dt, 4)), num(round(prev.v + e[3] * dv, 5))));
        }
        if let Some(next) = keys.get(i + 1) {
            let e = kk.ease.unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let (dt, dv) = (next.t - kk.t, next.v - kk.v);
            parts.push(format!("RH = {{ {}, {} }}", num(round(kk.t + e[0] * dt, 4)), num(round(kk.v + e[1] * dv, 5))));
            if kk.ease.is_none() {
                parts.push("Flags = { Linear = true }".into());
            }
        }
        lines.push(format!("\t\t\t\t\t\t[{}] = {{ {} }}", num(kk.t), parts.join(", ")));
    }
    format!(
        "\t\t\t\t{name} = BezierSpline {{\n\t\t\t\t\tSplineColor = {{ Red = 225, Green = 255, Blue = 0 }},\n\t\t\t\t\tNameSet = true,\n\t\t\t\t\tKeyFrames = {{\n{}\n\t\t\t\t\t}}\n\t\t\t\t}},",
        lines.join(",\n")
    )
}

/// 時間の割り付け。out_start は出の始まり (フレーム)
struct Timing {
    len: f64,
    out_start: f64,
}

fn timing(hold_sec: f64) -> Timing {
    let len = frames(sec("build") + hold_sec + sec("exit")) + 10.0;
    Timing { len, out_start: len - frames(sec("exit")) }
}

/// 不透明度: start から enter の秒数で 0→1、終わりに exit の秒数で 1→0
fn opacity_keys(start: f64, t: &Timing, enter_sec: f64) -> Vec<Key> {
    vec![ke(start, 0.0, "enter"), k(start + frames(enter_sec), 1.0), ke(t.out_start, 1.0, "exit"), k(t.len, 0.0)]
}

/// 下から上がる: Y を translateY px 下から元の位置へ
fn rise_keys(start: f64, y: f64) -> Vec<Key> {
    let dy = tokens().motion.enter.translate_y / h();
    vec![ke(start, round(y - dy, 5), "enter"), k(start + frames(sec("enter")), y)]
}

// ---- 道具 -------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Center,
    Right,
}

struct TextPlus<'a> {
    name: &'a str,
    text: &'a str,
    px: f64,
    bold: bool,
    color: &'a str,
    /// em
    tracking: f64,
    line_height: Option<f64>,
    align: Align,
    opacity_spline: Option<&'a str>,
    extra: Vec<String>,
    user_controls: Option<String>,
    /// Text+ の Center (左下が原点の 0〜1)
    center: [f64; 2],
    /// StyledText の式 (数え上げ)
    expression: Option<String>,
}

fn text_plus(o: TextPlus) -> String {
    let [r, g, b] = hex_to_rgb(o.color);
    let ha = match o.align {
        Align::Left => -1,
        Align::Right => 1,
        Align::Center => 0,
    };
    let mut inputs = vec![
        format!("Center = Input {{ Value = {{ {}, {} }}, }}", num(o.center[0]), num(o.center[1])),
        format!("Width = Input {{ Value = {}, }}", num(w())),
        format!("Height = Input {{ Value = {}, }}", num(h())),
        "UseFrameFormatSettings = Input { Value = 1, }".into(),
        match &o.expression {
            Some(e) => format!("StyledText = Input {{ Value = {}, Expression = {}, }}", q(o.text), q(e)),
            None => format!("StyledText = Input {{ Value = {}, }}", q(o.text)),
        },
        format!("Font = Input {{ Value = {}, }}", q(&tokens().font.family)),
        format!("Style = Input {{ Value = {}, }}", q(if o.bold { "Bold" } else { "Regular" })),
        format!("Size = Input {{ Value = {}, }}", num(text_size(o.px))),
        // 字間: Text+ の CharacterSpacing は 1 が普通。tracking (em) を足す
        format!("CharacterSpacing = Input {{ Value = {}, }}", num(round(1.0 + o.tracking, 4))),
        format!("LineSpacing = Input {{ Value = {}, }}", num(round(o.line_height.unwrap_or(1.2) / 1.2, 4))),
        format!("HorizontalLeftCenterRight = Input {{ Value = {ha}, }}"),
        "HorizontalJustificationNew = Input { Value = 3, }".into(),
        "VerticalJustificationNew = Input { Value = 3, }".into(),
        format!("Red1 = Input {{ Value = {}, }}", num(round(r, 5))),
        format!("Green1 = Input {{ Value = {}, }}", num(round(g, 5))),
        format!("Blue1 = Input {{ Value = {}, }}", num(round(b, 5))),
    ];
    if let Some(s) = o.opacity_spline {
        inputs.push(format!("Opacity1 = Input {{ SourceOp = {}, Source = \"Value\", }}", q(s)));
    }
    inputs.extend(o.extra);
    let body: Vec<String> = inputs.iter().map(|l| format!("\t\t\t\t\t\t{l},")).collect();
    format!(
        "\t\t\t\t{} = TextPlus {{\n\t\t\t\t\tNameSet = true,\n\t\t\t\t\tInputs = {{\n{}\n\t\t\t\t\t}},{}\n\t\t\t\t}},",
        o.name,
        body.join("\n"),
        o.user_controls.map(|u| format!("\n\t\t\t\t\tUserControls = ordered() {{ {u} }},")).unwrap_or_default()
    )
}

/// Transform: Center を XYPath (X 固定・Y を曲線) で動かす
fn riser(name: &str, input: &str, x: f64, y_spline: &str) -> String {
    format!(
        "\t\t\t\t{name}Path = XYPath {{\n\t\t\t\t\tShowKeyPoints = false,\n\t\t\t\t\tDrawMode = \"ModifyOnly\",\n\t\t\t\t\tInputs = {{\n\t\t\t\t\t\tX = Input {{ Value = {}, }},\n\t\t\t\t\t\tY = Input {{ SourceOp = {}, Source = \"Value\", }},\n\t\t\t\t\t}},\n\t\t\t\t}},\n\t\t\t\t{name} = Transform {{\n\t\t\t\t\tNameSet = true,\n\t\t\t\t\tInputs = {{\n\t\t\t\t\t\tCenter = Input {{ SourceOp = {}, Source = \"Value\", }},\n\t\t\t\t\t\tInput = Input {{ SourceOp = {}, Source = \"Output\", }},\n\t\t\t\t\t}},\n\t\t\t\t}},",
        num(x),
        q(y_spline),
        q(&format!("{name}Path")),
        q(input)
    )
}

enum Val<'a> {
    N(f64),
    Op(&'a str),
}

impl Val<'_> {
    fn input(&self) -> String {
        match self {
            Val::N(v) => format!("Value = {},", num(*v)),
            Val::Op(s) => format!("SourceOp = {}, Source = \"Value\",", q(s)),
        }
    }
}

struct Shape<'a> {
    name: &'a str,
    color: &'a str,
    /// 中心 (値か、XYPath の名前)
    center: Val<'a>,
    cy: f64,
    w: Val<'a>,
    h: f64,
    radius_px: f64,
}

/// 色の面 (Background) を角丸の四角 (RectangleMask) で切る。幅と中心は曲線でも値でも
fn shape(o: Shape) -> String {
    let [r, g, b] = hex_to_rgb(o.color);
    // Width・Height は画像の幅に対する割合【推】。CornerRadius は 0〜1 (短い辺の半分に対する割合【推】)
    let h_norm = round(o.h / w(), 5);
    let corner = round((o.radius_px / (o.h / 2.0)).min(1.0), 4);
    let center = match o.center {
        Val::N(cx) => format!("Center = Input {{ Value = {{ {}, {} }}, }},", num(cx), num(o.cy)),
        Val::Op(s) => format!("Center = Input {{ SourceOp = {}, Source = \"Value\", }},", q(s)),
    };
    format!(
        "\t\t\t\t{n}Mask = RectangleMask {{\n\t\t\t\t\tInputs = {{\n\t\t\t\t\t\tMaskWidth = Input {{ Value = {W}, }},\n\t\t\t\t\t\tMaskHeight = Input {{ Value = {H}, }},\n\t\t\t\t\t\tPixelAspect = Input {{ Value = {{ 1, 1 }}, }},\n\t\t\t\t\t\tClippingMode = Input {{ Value = FuID {{ \"None\" }}, }},\n\t\t\t\t\t\t{center}\n\t\t\t\t\t\tWidth = Input {{ {} }},\n\t\t\t\t\t\tHeight = Input {{ Value = {}, }},\n\t\t\t\t\t\tCornerRadius = Input {{ Value = {}, }},\n\t\t\t\t\t}},\n\t\t\t\t}},\n\t\t\t\t{n} = Background {{\n\t\t\t\t\tNameSet = true,\n\t\t\t\t\tInputs = {{\n\t\t\t\t\t\tEffectMask = Input {{ SourceOp = {}, Source = \"Mask\", }},\n\t\t\t\t\t\tWidth = Input {{ Value = {W}, }},\n\t\t\t\t\t\tHeight = Input {{ Value = {H}, }},\n\t\t\t\t\t\tUseFrameFormatSettings = Input {{ Value = 1, }},\n\t\t\t\t\t\tTopLeftRed = Input {{ Value = {}, }},\n\t\t\t\t\t\tTopLeftGreen = Input {{ Value = {}, }},\n\t\t\t\t\t\tTopLeftBlue = Input {{ Value = {}, }},\n\t\t\t\t\t}},\n\t\t\t\t}},",
        o.w.input(),
        num(h_norm),
        num(corner),
        q(&format!("{}Mask", o.name)),
        num(round(r, 5)),
        num(round(g, 5)),
        num(round(b, 5)),
        n = o.name,
        W = num(w()),
        H = num(h()),
    )
}

fn merge(name: &str, bg: &str, fg: &str, blend: Option<Val>) -> String {
    let b = match blend {
        None => String::new(),
        Some(v) => format!("\n\t\t\t\t\t\tBlend = Input {{ {} }},", v.input()),
    };
    format!(
        "\t\t\t\t{name} = Merge {{\n\t\t\t\t\tInputs = {{\n\t\t\t\t\t\tBackground = Input {{ SourceOp = {}, Source = \"Output\", }},\n\t\t\t\t\t\tForeground = Input {{ SourceOp = {}, Source = \"Output\", }},\n\t\t\t\t\t\tPerformDepthMerge = Input {{ Value = 0, }},{b}\n\t\t\t\t\t}},\n\t\t\t\t}},",
        q(bg),
        q(fg)
    )
}

/// 入りと出を固定し、間だけ伸ばす (Clean and Simple Lower Third と同じ形)
fn stretcher(input: &str, start_frame: f64, end_frame: f64, source_end: f64) -> String {
    format!(
        "\t\t\t\tStretch = KeyStretcher {{\n\t\t\t\t\tInputs = {{\n\t\t\t\t\t\tKeyframes = Input {{ SourceOp = {}, Source = \"Output\", }},\n\t\t\t\t\t\tSourceEnd = Input {{ Value = {}, }},\n\t\t\t\t\t\tStretchStart = Input {{ Value = {}, }},\n\t\t\t\t\t\tStretchEnd = Input {{ Value = {}, }},\n\t\t\t\t\t}},\n\t\t\t\t}},",
        q(input),
        num(source_end),
        num(start_frame),
        num(end_frame)
    )
}

/// 透明な土台 (Merge の一番下に敷く)
fn blank() -> String {
    format!(
        "\t\t\t\tCanvas = Background {{\n\t\t\t\t\tNameSet = true,\n\t\t\t\t\tInputs = {{\n\t\t\t\t\t\tWidth = Input {{ Value = {}, }},\n\t\t\t\t\t\tHeight = Input {{ Value = {}, }},\n\t\t\t\t\t\tUseFrameFormatSettings = Input {{ Value = 1, }},\n\t\t\t\t\t\tTopLeftAlpha = Input {{ Value = 0, }},\n\t\t\t\t\t}},\n\t\t\t\t}},",
        num(w()),
        num(h())
    )
}

/// XYPath (X を曲線、Y を値で)
fn xy_path(name: &str, x_spline: &str, y: f64) -> String {
    format!(
        "\t\t\t\t{name} = XYPath {{\n\t\t\t\t\tShowKeyPoints = false,\n\t\t\t\t\tDrawMode = \"ModifyOnly\",\n\t\t\t\t\tInputs = {{\n\t\t\t\t\t\tX = Input {{ SourceOp = {}, Source = \"Value\", }},\n\t\t\t\t\t\tY = Input {{ Value = {}, }},\n\t\t\t\t\t}},\n\t\t\t\t}},",
        q(x_spline),
        num(y)
    )
}

struct Exposed<'a> {
    op: &'a str,
    source: &'a str,
    name: Option<&'a str>,
    group: Option<u32>,
    def: Option<f64>,
}

fn ex<'a>(op: &'a str, source: &'a str, name: Option<&'a str>) -> Exposed<'a> {
    Exposed { op, source, name, group: None, def: None }
}

fn group(name: &str, exposed: &[Exposed], output: &str, tools: &[String]) -> String {
    let ins: Vec<String> = exposed
        .iter()
        .enumerate()
        .map(|(i, e)| {
            format!(
                "\t\t\t\tInput{} = InstanceInput {{\n\t\t\t\t\tSourceOp = {},\n\t\t\t\t\tSource = {},{}{}{}\n\t\t\t\t}},",
                i + 1,
                q(e.op),
                q(e.source),
                e.name.map(|n| format!("\n\t\t\t\t\tName = {},", q(n))).unwrap_or_default(),
                e.group.map(|g| format!("\n\t\t\t\t\tControlGroup = {g},")).unwrap_or_default(),
                e.def.map(|d| format!("\n\t\t\t\t\tDefault = {},", num(d))).unwrap_or_default()
            )
        })
        .collect();
    format!(
        "{{\n\tTools = ordered() {{\n\t\t{name} = GroupOperator {{\n\t\t\tCtrlWZoom = false,\n\t\t\tInputs = ordered() {{\n{}\n\t\t\t}},\n\t\t\tOutputs = {{\n\t\t\t\tMainOutput1 = InstanceOutput {{\n\t\t\t\t\tSourceOp = {},\n\t\t\t\t\tSource = \"Result\",\n\t\t\t\t}}\n\t\t\t}},\n\t\t\tViewInfo = GroupInfo {{ Pos = {{ 0, 0 }} }},\n\t\t\tTools = ordered() {{\n{}\n\t\t\t}},\n\t\t}}\n\t}},\n\tActiveTool = {}\n}}\n",
        ins.join("\n"),
        q(output),
        tools.join("\n"),
        q(name)
    )
}

fn text_inputs<'a>(op: &'a str, label: &'a str) -> Vec<Exposed<'a>> {
    vec![ex(op, "StyledText", Some(label))]
}

fn color_inputs<'a>(op: &'a str, label: &'a str, hex: &str, g: u32) -> Vec<Exposed<'a>> {
    let [r, gg, b] = hex_to_rgb(hex);
    vec![
        Exposed { op, source: "Red1", name: Some(label), group: Some(g), def: Some(round(r, 5)) },
        Exposed { op, source: "Green1", name: None, group: Some(g), def: Some(round(gg, 5)) },
        Exposed { op, source: "Blue1", name: None, group: Some(g), def: Some(round(b, 5)) },
    ]
}

#[allow(clippy::too_many_arguments)]
fn tp<'a>(name: &'a str, text: &'a str, px: f64, bold: bool, color: &'a str, tracking: f64, align: Align, opacity: &'a str, center: [f64; 2]) -> TextPlus<'a> {
    TextPlus { name, text, px, bold, color, tracking, line_height: None, align, opacity_spline: Some(opacity), extra: vec![], user_controls: None, center, expression: None }
}

// ---- テンプレート ----------------------------------------------------------------

/// 章の題 (左上): 線が引かれ → 数字と題が textDelay (0.13 秒) 遅れて下から出る
pub fn chapter_title(p: &Palette) -> String {
    let tk = tokens();
    let t = timing(1.75);
    let d = frames(tk.motion.text_delay);
    let step = frames(tk.motion.text_step);
    let x = tk.grid.margin;
    let numst = tk.font.scale.sm;
    let ttl = tk.font.scale.lg;
    // svg.rs の chapter_corner と同じ位置 (字の中心で合わせる)
    let num_y = ny(120.0 + numst.size * 0.38);
    let rule_y = ny(120.0 + numst.size * 0.77 + 20.0);
    let title_y = ny(120.0 + numst.size * 0.77 + 40.0 + ttl.size * 0.38);
    let rule_w = 48.0;
    let rule_frames = frames(sec("stroke"));
    let tools = vec![
        blank(),
        spline("RuleWidth", &[ke(0.0, 0.0, "move"), k(rule_frames, nx(rule_w))]),
        spline("RuleCenterX", &[ke(0.0, nx(x), "move"), k(rule_frames, nx(x + rule_w / 2.0))]),
        spline("RuleOpacity", &opacity_keys(0.0, &t, sec("instant"))),
        shape(Shape { name: "Rule", color: &p.text_muted, center: Val::Op("RulePath"), cy: rule_y, w: Val::Op("RuleWidth"), h: tk.stroke.rule, radius_px: 0.0 }),
        xy_path("RulePath", "RuleCenterX", rule_y),
        spline("NumberOpacity", &opacity_keys(d, &t, sec("enter"))),
        text_plus(tp("Number", "02", numst.size, true, &p.emphasis, 0.08, Align::Left, "NumberOpacity", [nx(x), num_y])),
        spline("NumberY", &rise_keys(d, 0.5)),
        riser("NumberMove", "Number", 0.5, "NumberY"),
        spline("TitleOpacity", &opacity_keys(d + step, &t, sec("enter"))),
        text_plus(tp("Title", "条件は 5 つ", ttl.size, true, &p.text, ttl.tracking, Align::Left, "TitleOpacity", [nx(x), title_y])),
        spline("TitleY", &rise_keys(d + step, 0.5)),
        riser("TitleMove", "Title", 0.5, "TitleY"),
        merge("MergeRule", "Canvas", "Rule", Some(Val::Op("RuleOpacity"))),
        merge("MergeNumber", "MergeRule", "NumberMove", None),
        merge("MergeTitle", "MergeNumber", "TitleMove", None),
        stretcher("MergeTitle", frames(sec("build")) + d + 2.0 * step, t.out_start, t.len),
    ];
    let mut exposed = text_inputs("Number", "番号");
    exposed.extend(text_inputs("Title", "題"));
    exposed.extend(color_inputs("Number", "番号の色", &p.emphasis, 3));
    exposed.extend(color_inputs("Title", "題の色", &p.text, 4));
    group("DoaChapterTitle", &exposed, "Stretch", &tools)
}

/// ロワーサード: 縦の線が下から伸び → 上の段 (ラベル) と主の文字が出る
pub fn lower_third(p: &Palette) -> String {
    let tk = tokens();
    let t = timing(3.0);
    let d = frames(tk.motion.text_delay);
    let step = frames(tk.motion.text_step);
    let x = tk.grid.margin;
    let lab = tk.font.scale.sm;
    let main = tk.font.scale.lg;
    let bottom = 760.0;
    let main_y = ny(bottom - main.size * 0.12 - main.size * 0.38);
    let lab_y = ny(bottom - main.size * 0.12 - main.size * 0.77 - 20.0 - lab.size * 0.38);
    let bar_top = bottom - main.size * 0.89 - 20.0 - lab.size * 0.77 - 4.0;
    let bar_h = bottom - bar_top;
    let bar_frames = frames(sec("stroke"));
    let bar_cy = ny(bar_top + bar_h / 2.0);
    let tools = vec![
        blank(),
        spline("BarOpacity", &opacity_keys(0.0, &t, sec("stroke"))),
        shape(Shape { name: "Bar", color: &p.emphasis, center: Val::N(nx(x + tk.stroke.emphasis / 2.0)), cy: bar_cy, w: Val::N(round(tk.stroke.emphasis / w(), 5)), h: bar_h, radius_px: 0.0 }),
        spline("LabelOpacity", &opacity_keys(d, &t, sec("enter"))),
        text_plus(tp("Label", "出典", lab.size, false, &p.text_muted, lab.tracking, Align::Left, "LabelOpacity", [nx(x + 28.0), lab_y])),
        spline("LabelY", &rise_keys(d, 0.5)),
        riser("LabelMove", "Label", 0.5, "LabelY"),
        spline("MainOpacity", &opacity_keys(d + step, &t, sec("enter"))),
        text_plus(tp("Main", "国土交通省 自動車の用途等の区分について", main.size, true, &p.text, main.tracking, Align::Left, "MainOpacity", [nx(x + 28.0), main_y])),
        spline("MainY", &rise_keys(d + step, 0.5)),
        riser("MainMove", "Main", 0.5, "MainY"),
        merge("MergeBar", "Canvas", "Bar", Some(Val::Op("BarOpacity"))),
        merge("MergeLabel", "MergeBar", "LabelMove", None),
        merge("MergeMain", "MergeLabel", "MainMove", None),
        stretcher("MergeMain", bar_frames.max(frames(sec("enter")) + d + step) + step, t.out_start, t.len),
    ];
    let mut exposed = text_inputs("Label", "上の段");
    exposed.extend(text_inputs("Main", "主"));
    exposed.extend(color_inputs("Main", "主の色", &p.text, 3));
    group("DoaLowerThird", &exposed, "Stretch", &tools)
}

/// 字幕: 下の中央。0.1 秒で出て 0.1 秒で消える。2 行までは改行で。字は字幕の大きさ (subtitle.size)。
/// 板 (subtitle.plate) があれば、見本の文の行ごとに角丸の板を敷き、字は板の上の明るい色にする (edit の字幕と同じ置き方)。
/// 板の幅は見本の文に合わせてあるので、文を替えたら板の幅 (Plate1・Plate2 の Width) も直す
pub fn subtitle(p: &Palette) -> String {
    let len = frames(3.0);
    let in_f = frames(sec("instant"));
    let s = crate::tokens::sub_style();
    let sample = ["荷物の床が", "人の床より広い"];
    let (bases, above, below) = crate::svg::subtitle_rows(sample.len());
    let m = crate::text::metrics(&s);
    // Text+ の中心: 1 行目の字の上の端と最後の行の字の下の端の真ん中【推】
    let cy = ny((bases[0] - s.size * 0.88 + bases[bases.len() - 1] + m.descent) / 2.0);
    let plate = crate::tokens::sub_plate();
    let fg = if plate.is_some() { crate::tokens::dark_variant(p).text } else { p.text.clone() };
    let mut tools = vec![spline("SubOpacity", &[k(0.0, 0.0), k(in_f, 1.0), k(len - in_f, 1.0), k(len, 0.0)])];
    let text = text_plus(TextPlus { line_height: Some(s.line_height), ..tp("Sub", &sample.join("\n"), s.size, false, &fg, s.tracking, Align::Center, "SubOpacity", [0.5, cy]) });
    let out = match plate {
        Some(pl) => {
            let fill = p.dark_scene.clone().unwrap_or(p.text.clone());
            tools.push(blank());
            tools.push(spline("PlateOpacity", &[k(0.0, 0.0), k(in_f, pl.opacity), k(len - in_f, pl.opacity), k(len, 0.0)]));
            let mut below_node = "Canvas".to_string();
            for (i, line) in sample.iter().enumerate() {
                let name = format!("Plate{}", i + 1);
                let lw = crate::text::measure(line, &s, false) + pl.pad_x_em * s.size * 2.0;
                let (y0, y1) = (bases[i] - above, bases[i] + below);
                tools.push(shape(Shape { name: &name, color: &fill, center: Val::N(0.5), cy: ny((y0 + y1) / 2.0), w: Val::N(round(lw / w(), 5)), h: y1 - y0, radius_px: pl.radius_em * s.size }));
                let merged = format!("MergePlate{}", i + 1);
                tools.push(merge(&merged, &below_node, &name, Some(Val::Op("PlateOpacity"))));
                below_node = merged;
            }
            tools.push(text);
            tools.push(merge("MergeSub", &below_node, "Sub", None));
            "MergeSub"
        }
        None => {
            tools.push(text);
            "Sub"
        }
    };
    tools.push(stretcher(out, in_f + 1.0, len - in_f, len));
    let mut exposed = text_inputs("Sub", "字幕");
    exposed.push(Exposed { op: "Sub", source: "Size", name: Some("大きさ"), group: None, def: Some(text_size(s.size)) });
    exposed.extend(color_inputs("Sub", "色", &fg, 3));
    group("DoaSubtitle", &exposed, "Stretch", &tools)
}

/// 出典 (左下に小さく)
pub fn source_note(p: &Palette) -> String {
    let tk = tokens();
    let t = timing(4.0);
    let s = tk.font.scale.xs;
    let y = ny(tk.subtitle.position.bottom - s.size * 0.12 - s.size * 0.38);
    let tools = vec![
        spline("NoteOpacity", &opacity_keys(0.0, &t, sec("enter"))),
        text_plus(tp("Note", "出典: 国土交通省", s.size, false, &p.text_muted, s.tracking, Align::Left, "NoteOpacity", [round(nx(tk.grid.margin), 5), y])),
        stretcher("Note", frames(sec("enter")) + 1.0, t.out_start, t.len),
    ];
    group("DoaSourceNote", &text_inputs("Note", "出典"), "Stretch", &tools)
}

/// 数字のカウントアップ: From から To へ build の秒数 ×2 で数え、単位を小さく右に添える。
/// 表の中では使わない (references.md §7)。結論の数字を 1 つ見せるときだけ
pub fn count_up(p: &Palette) -> String {
    let tk = tokens();
    let t = timing(3.0);
    let big = tk.font.scale.xxl;
    let unit_px = jround(big.size * tk.font.unit_ratio);
    let count_frames = frames(sec("build") * 2.0);
    let cy = 0.5;
    let anchor_x = 0.5; // 数字の右の端 = 画面の中央 + 少し右
    // 3 桁ごとにカンマ。Lua の文字列の関数を式の中で使う【未確認: Resolve で式が通るか】
    let expr = r#"Text((((string.format("%d", math.floor(From + (To - From) * Progress + 0.5))):reverse():gsub("(%d%d%d)", "%1,")):reverse():gsub("^,", "")))"#;
    let uc = [
        r#"From = { LINKID_DataType = "Number", INPID_InputControl = "SliderControl", INP_Default = 0, INP_MinScale = 0, INP_MaxScale = 100000, INP_Integer = true, LINKS_Name = "From", ICS_ControlPage = "Controls", }"#,
        r#"To = { LINKID_DataType = "Number", INPID_InputControl = "SliderControl", INP_Default = 35425, INP_MinScale = 0, INP_MaxScale = 100000, INP_Integer = true, LINKS_Name = "To", ICS_ControlPage = "Controls", }"#,
        r#"Progress = { LINKID_DataType = "Number", INPID_InputControl = "SliderControl", INP_Default = 0, INP_MinScale = 0, INP_MaxScale = 1, LINKS_Name = "Progress", ICS_ControlPage = "Controls", }"#,
    ]
    .join(", ");
    // 単位は数字の右の端から 16px 右・ベースラインをそろえる (大きさの差の分だけ下げる)
    let unit_dy = ((big.size - unit_px) * 0.38) / h();
    let tools = vec![
        blank(),
        spline("CountProgress", &[ke(0.0, 0.0, "enter"), k(count_frames, 1.0)]),
        spline("CountOpacity", &opacity_keys(0.0, &t, sec("enter"))),
        text_plus(TextPlus {
            extra: vec!["From = Input { Value = 0, }".into(), "To = Input { Value = 35425, }".into(), "Progress = Input { SourceOp = \"CountProgress\", Source = \"Value\", }".into()],
            user_controls: Some(uc),
            expression: Some(expr.into()),
            ..tp("Count", "35,425", big.size, true, &p.emphasis, 0.0, Align::Right, "CountOpacity", [anchor_x, cy])
        }),
        spline("UnitOpacity", &opacity_keys(frames(tk.motion.text_delay), &t, sec("enter"))),
        text_plus(tp("Unit", "円", unit_px, false, &p.text_muted, 0.0, Align::Left, "UnitOpacity", [round(anchor_x + 16.0 / w(), 5), round(cy - unit_dy, 5)])),
        merge("MergeCount", "Canvas", "Count", None),
        merge("MergeUnit", "MergeCount", "Unit", None),
        stretcher("MergeUnit", count_frames + 1.0, t.out_start, t.len),
    ];
    let mut exposed = vec![ex("Count", "From", Some("From")), ex("Count", "To", Some("To"))];
    exposed.extend(text_inputs("Unit", "単位"));
    exposed.extend(color_inputs("Count", "数字の色", &p.emphasis, 4));
    exposed.push(ex("Count", "Center", Some("数字の右の端")));
    group("DoaCountUp", &exposed, "Stretch", &tools)
}

/// 蛍光ペン (ジェネレーター): 左から右へ stroke の秒数で引かれる帯。位置と幅は Inspector で
pub fn highlighter(p: &Palette) -> String {
    let tk = tokens();
    let t = timing(3.0);
    let f = frames(sec("stroke"));
    let (left, width) = (0.3, 0.4); // 画像の幅に対する割合
    let h_px = jround(tk.font.scale.lg.size * 0.55);
    let hl = tk.color.opacity.highlighter;
    let tools = vec![
        blank(),
        spline("PenWidth", &[ke(0.0, 0.0, "move"), k(f, width)]),
        spline("PenX", &[ke(0.0, left, "move"), k(f, left + width / 2.0)]),
        spline("PenOpacity", &[k(0.0, hl), ke(t.out_start, hl, "exit"), k(t.len, 0.0)]),
        xy_path("PenPath", "PenX", 0.5),
        shape(Shape { name: "Pen", color: &p.cargo, center: Val::Op("PenPath"), cy: 0.5, w: Val::Op("PenWidth"), h: h_px, radius_px: 0.0 }),
        merge("MergePen", "Canvas", "Pen", Some(Val::Op("PenOpacity"))),
        stretcher("MergePen", f + 1.0, t.out_start, t.len),
    ];
    group(
        "DoaHighlighter",
        &[
            Exposed { op: "Pen", source: "TopLeftRed", name: Some("色"), group: Some(1), def: None },
            Exposed { op: "Pen", source: "TopLeftGreen", name: None, group: Some(1), def: None },
            Exposed { op: "Pen", source: "TopLeftBlue", name: None, group: Some(1), def: None },
            ex("PenMask", "Height", Some("太さ")),
        ],
        "Stretch",
        &tools,
    )
}

pub type Template = (&'static str, fn(&Palette) -> String);
pub const TEMPLATES: &[Template] = &[
    ("Edit/Titles/Doa Chapter.setting", chapter_title),
    ("Edit/Titles/Doa Lower Third.setting", lower_third),
    ("Edit/Titles/Doa Subtitle.setting", subtitle),
    ("Edit/Titles/Doa Source.setting", source_note),
    ("Edit/Titles/Doa Count Up.setting", count_up),
    ("Edit/Generators/Doa Highlighter.setting", highlighter),
];
