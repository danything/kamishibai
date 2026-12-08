//! 01 の動きの計画 (design/motion/01.md) の部品 (場面 s05_08)。要素は el("名前") で分け、design/reveal/01/s05_08.toml で出す時刻と形を決める
//! 場面 5・7・8a・8b。床の図 (上から見た図)・隅のリスト (checklist-mini)・表紙の枠 (doc-cover) の道具は s09_11 も使う
use super::kit::*;
use crate::js::num;
use crate::scenes::Scene;
use crate::svg::bubble_at;

pub const PARTS: &[Scene] = &[
    Scene { id: "m-5-myth", title: "思い込みをほどく: 吹き出しと通達の表紙 (動き。01 場面 5)", make: m_5_myth },
    Scene { id: "m-5-corner", title: "通達と吹き出しが左下に寄り、条件の箱が出る (動き。01 場面 5 の終わり)", make: m_5_corner },
    Scene { id: "m-7-floor", title: "前の席は数えない (動き。01 場面 7)", make: m_7_floor },
    Scene { id: "m-8a-floor", title: "人の床 0.36m² (動き。01 場面 8a)", make: m_8a_floor },
    Scene { id: "m-8b-floor", title: "荷物の床に数える所 (動き。01 場面 8b の前半)", make: m_8b_floor },
    Scene { id: "m-8b-naltec", title: "床の図が左下に寄り、NALTEC の規程の枠 (動き。01 場面 8b の中)", make: m_8b_naltec },
    Scene { id: "m-8b-cargo", title: "荷物の床 2.60m² と棒 (動き。01 場面 8b の後半)", make: m_8b_cargo },
];

/// 見えない四角 (要素の囲み (reveal の bbox) を決めるためだけ)。to() で図ごと縮めるときに中心をそろえる
pub(crate) fn guard(x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { fill: Some("none"), rx: Some(0.0), ..Default::default() })
}

/// 囲み (callout。§1.6 で全部字の色・3px・角 4px)
pub(crate) fn boxl(c: &Ctx, x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { stroke: Some(&c.p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() })
}

/// チェック (12fps の手書き風の線。字の色。床の 2 色と並んでも差し色を増やさない)。(x, y) は 40px の箱の左上
pub(crate) fn tick(c: &Ctx, x: f64, y: f64) -> String {
    format!(
        "<polyline points=\"{},{} {},{} {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"4\" stroke-linecap=\"square\"/>",
        num(x + 8.0),
        num(y + 21.0),
        num(x + 17.0),
        num(y + 31.0),
        num(x + 34.0),
        num(y + 9.0),
        c.p.text
    )
}

/// 薄くした形 (前の場面で dim にした所を、次の場面の頭から同じ濃さで描く)
pub(crate) fn dimmed(s: &str) -> String {
    format!("<g opacity=\"0.35\">\n{s}\n</g>")
}

// ---- 隅の小さなリスト (checklist-mini。場面 7〜11b で同じ位置・同じ形) ----

const MINI_X: f64 = 1740.0;
const MINI_Y: f64 = 140.0;
const MINI_ROW: f64 = 56.0;

/// 右上の小さな 1〜5 のリスト。要素「リスト」(番号と箱) と「チェック 1」〜「チェック upto」
pub(crate) fn mini(c: &Ctx, upto: usize) -> Vec<String> {
    let p = c.p;
    let t = tokens();
    let mut v = vec![el("リスト")];
    for i in 0..5 {
        let y = MINI_Y + i as f64 * MINI_ROW;
        v.push(rect(MINI_X, y, 40.0, 40.0, RectOpts { stroke: Some(&p.text_muted), sw: Some(t.stroke.rule), ..Default::default() }));
        v.push(svg_text(MINI_X - 14.0, y + 30.0, &format!("{}", i + 1), &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::End)));
    }
    for i in 0..upto.min(5) {
        v.push(el(&format!("チェック {}", i + 1)));
        v.push(tick(c, MINI_X, MINI_Y + i as f64 * MINI_ROW));
    }
    v
}

// ---- 上から見た床の図 (前が右。0.22px/mm。寸法は外観図の値) ----

pub(crate) const K: f64 = 0.22;
pub(crate) const X0: f64 = 300.0;
pub(crate) const Y0: f64 = 220.0;
pub(crate) const LEN: f64 = 4730.0 * K;
pub(crate) const WID: f64 = 1795.0 * K;

/// 前の端から mm
pub(crate) fn xf(mm: f64) -> f64 {
    X0 + LEN - mm * K
}
/// 左の側面から mm (上が車の左)
pub(crate) fn yf(mm: f64) -> f64 {
    Y0 + mm * K
}

/// 席 (前の端 front・左 left・幅 w の mm)。dash なら外した席の点線の枠
fn seat_rect(c: &Ctx, front: f64, left: f64, w: f64, fill: &str, dash: bool) -> String {
    let p = c.p;
    let t = tokens();
    rect(
        xf(front + 455.0),
        yf(left),
        455.0 * K,
        w * K,
        RectOpts {
            fill: Some(fill),
            stroke: Some(if dash { &p.text_muted } else { &p.text }),
            sw: Some(if dash { t.stroke.dimension } else { t.stroke.rule }),
            rx: Some(4.0),
            dash: if dash { Some("10 8") } else { None },
            ..Default::default()
        },
    )
}

pub(crate) const SEAT_FRONT: f64 = 1862.5; // 残した 2 列目の左の席の前の端
const BAND_FRONT: f64 = 1612.5; // 前 25cm の帯の前の端

/// 車体の外形と「前」の矢印
pub(crate) fn fp_outline(c: &Ctx) -> String {
    let p = c.p;
    let t = tokens();
    [
        rect(X0, Y0, LEN, WID, RectOpts { stroke: Some(&p.text), sw: Some(t.stroke.car_line), rx: Some(44.0), ..Default::default() }),
        arrow(X0 + LEN + 30.0, Y0 + WID / 2.0, X0 + LEN + 100.0, Y0 + WID / 2.0, &p.text_muted, t.stroke.dimension),
        svg_text(X0 + LEN + 65.0, Y0 + WID / 2.0 - 24.0, "前", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)),
    ]
    .join("\n")
}

/// 外した 2 列目の右と中央 (点線の枠)
pub(crate) fn fp_frames_row2(c: &Ctx) -> String {
    [seat_rect(c, SEAT_FRONT, 700.0, 475.0, "none", true), seat_rect(c, SEAT_FRONT, 1200.0, 475.0, "none", true)].join("\n")
}

/// 外した 3 列目 (点線の枠)
pub(crate) fn fp_frames_row3(c: &Ctx) -> String {
    [160.0, 680.0, 1200.0].iter().map(|l| seat_rect(c, 2900.0, *l, 475.0, "none", true)).collect::<Vec<_>>().join("\n")
}

/// 前の 2 席
pub(crate) fn fp_front(c: &Ctx) -> String {
    [seat_rect(c, 1150.0, 160.0, 510.0, &c.p.surface, false), seat_rect(c, 1150.0, 1125.0, 510.0, &c.p.surface, false)].join("\n")
}

pub(crate) fn fp_not_counted(c: &Ctx) -> String {
    svg_text(xf(1150.0 + 227.5), Y0 + WID + 40.0, "数えない", &type_style("xs"), &tf(&c.p.text_muted).anchor(Anchor::Middle))
}

/// 残した席 (2 列目の左)
pub(crate) fn fp_seat(c: &Ctx) -> String {
    seat_rect(c, SEAT_FRONT, 160.0, 510.0, &c.p.surface, false)
}

/// 運転席の後ろの縦の破線 (floor-line)
pub(crate) fn fp_line(c: &Ctx) -> String {
    let x = xf(1625.0);
    line(x, Y0 + 10.0, x, Y0 + WID - 10.0, &c.p.text, 3.0, " stroke-dasharray=\"10 8\"")
}

pub(crate) fn fp_line_label(c: &Ctx) -> String {
    svg_text(xf(1625.0) - 8.0, Y0 - 70.0, "人の場所はここから", &type_style("sm"), &tf(&c.p.text).anchor(Anchor::End))
}

/// 席の真下の人の床 (青) と、その上の席の線
pub(crate) fn fp_people_under(c: &Ctx) -> String {
    let p = c.p;
    [
        rect(xf(SEAT_FRONT + 455.0), yf(160.0), 455.0 * K, 510.0 * K, RectOpts { fill: Some(&p.people), rx: Some(4.0), ..Default::default() }),
        seat_rect(c, SEAT_FRONT, 160.0, 510.0, "none", false),
    ]
    .join("\n")
}

/// 前 25cm の帯と寸法「250」
pub(crate) fn fp_people_front(c: &Ctx) -> String {
    let p = c.p;
    [
        rect(xf(SEAT_FRONT), yf(160.0), 250.0 * K, 510.0 * K, RectOpts { fill: Some(&p.people), rx: Some(0.0), ..Default::default() }),
        dim_h(c, xf(SEAT_FRONT), xf(BAND_FRONT), Y0 - 22.0, "250"),
    ]
    .join("\n")
}

pub(crate) fn fp_callout_seat(c: &Ctx) -> String {
    boxl(c, xf(SEAT_FRONT + 455.0) - 10.0, yf(160.0) - 10.0, 455.0 * K + 20.0, 510.0 * K + 20.0)
}

/// 縦の寸法線 (値は線の左)
pub(crate) fn dim_v_left(x: f64, y1: f64, y2: f64, label: &str, color: &str) -> String {
    let d = tokens().stroke.dimension;
    [
        line(x, y1, x, y2, color, d, ""),
        line(x - 10.0, y1, x + 10.0, y1, color, d, ""),
        line(x - 10.0, y2, x + 10.0, y2, color, d, ""),
        svg_text(x - 16.0, (y1 + y2) / 2.0 + 10.0, label, &type_style("xs"), &tf(color).anchor(Anchor::End)),
    ]
    .join("\n")
}

pub(crate) fn fp_dim_510(c: &Ctx) -> String {
    dim_v_left(xf(SEAT_FRONT + 455.0) - 22.0, yf(160.0), yf(670.0), "510", &c.p.text)
}

pub(crate) fn fp_dim_455(c: &Ctx) -> String {
    dim_h(c, xf(SEAT_FRONT + 455.0), xf(SEAT_FRONT), Y0 - 22.0, "455")
}

fn people_cx() -> f64 {
    (xf(SEAT_FRONT + 455.0) + xf(BAND_FRONT)) / 2.0
}

pub(crate) fn fp_unit_036(c: &Ctx) -> String {
    svg_text(people_cx(), yf(415.0) + 34.0, "m²", &type_style("xs"), &tf(&c.p.text).anchor(Anchor::Middle))
}

pub(crate) fn fp_036(c: &Ctx) -> String {
    svg_text(people_cx(), yf(415.0) + 2.0, "0.36", &type_style("sm").weight(Weight::Bold), &tf(&c.p.text).anchor(Anchor::Middle))
}

// 棒 (人の床 0.36・荷物の床 2.60)。1m² = 270px
const BAR_X: f64 = 440.0;
const BAR_K: f64 = 270.0;

pub(crate) fn fp_bar_people(c: &Ctx) -> String {
    let p = c.p;
    let xs = type_style("xs");
    let y = 676.0;
    [
        svg_text(X0, y + 22.0, "人の床", &xs, &tf(&p.text)),
        rect(BAR_X, y, 0.36 * BAR_K, 26.0, RectOpts { fill: Some(&p.people), rx: Some(0.0), ..Default::default() }),
        svg_text(BAR_X + 0.36 * BAR_K + 14.0, y + 22.0, "0.36", &xs, &tf(&p.text)),
    ]
    .join("\n")
}

pub(crate) fn fp_bar_cargo(c: &Ctx) -> String {
    let p = c.p;
    let xs = type_style("xs");
    let y = 720.0;
    let x1 = BAR_X + 2.6 * BAR_K;
    [
        svg_text(X0, y + 22.0, "荷物の床", &xs, &tf(&p.text)),
        rect(BAR_X, y, 2.6 * BAR_K, 26.0, RectOpts { fill: Some(&p.cargo), rx: Some(0.0), ..Default::default() }),
        svg_text(x1 + 14.0, y + 22.0, "2.60", &xs, &tf(&p.text)),
        svg_text(x1 + 100.0, y + 24.0, "約 7 倍", &type_style("sm").weight(Weight::Bold), &tf(&p.text)),
    ]
    .join("\n")
}

/// 荷物の箱 (cargo-box。上から見た形) 2 つ。残した席の横 (外した 2 列目の右と中央の所)
pub(crate) fn fp_boxes(c: &Ctx) -> String {
    let p = c.p;
    let t = tokens();
    [720.0, 1220.0]
        .iter()
        .map(|l| rect(xf(2300.0), yf(*l), 420.0 * K, 440.0 * K, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(4.0), ..Default::default() }))
        .collect::<Vec<_>>()
        .join("\n")
}

// 荷物の床: 2,000×1,300mm (後ろの端 4,350mm から)。外した所 (2,350〜3,400) ともとの荷室 (3,400〜4,350)
const C_REAR: f64 = 4350.0;
const C_MID: f64 = 3400.0;
const C_FRONT: f64 = 2350.0;
const C_LEFT: f64 = 248.0;
const C_RIGHT: f64 = 1548.0;

pub(crate) fn fp_cargo_outline(c: &Ctx) -> String {
    rect(xf(C_REAR), yf(C_LEFT), (C_REAR - C_FRONT) * K, (C_RIGHT - C_LEFT) * K, RectOpts { stroke: Some(&c.p.text), sw: Some(3.0), rx: Some(4.0), dash: Some("12 8"), ..Default::default() })
}

pub(crate) fn fp_cargo_removed(c: &Ctx) -> String {
    rect(xf(C_MID), yf(C_LEFT), (C_MID - C_FRONT) * K, (C_RIGHT - C_LEFT) * K, RectOpts { fill: Some(&c.p.cargo), rx: Some(0.0), ..Default::default() })
}

pub(crate) fn fp_cargo_room(c: &Ctx) -> String {
    rect(xf(C_REAR), yf(C_LEFT), (C_REAR - C_MID) * K, (C_RIGHT - C_LEFT) * K, RectOpts { fill: Some(&c.p.cargo), rx: Some(0.0), ..Default::default() })
}

pub(crate) fn fp_cargo_legend(c: &Ctx) -> String {
    svg_text((xf(C_MID) + xf(C_FRONT)) / 2.0, yf(C_RIGHT) - 22.0, "荷物の床", &type_style("xs"), &tf(&c.p.text).anchor(Anchor::Middle))
}

pub(crate) fn fp_dim_2000(c: &Ctx) -> String {
    dim_h(c, xf(C_REAR), xf(C_FRONT), Y0 + WID + 44.0, "2,000")
}

pub(crate) fn fp_dim_1300(c: &Ctx) -> String {
    dim_v_left(xf(C_REAR) - 30.0, yf(C_LEFT), yf(C_RIGHT), "1,300", &c.p.text)
}

fn cargo_cx() -> f64 {
    (xf(C_REAR) + xf(C_FRONT)) / 2.0
}

pub(crate) fn fp_260(c: &Ctx) -> String {
    [
        svg_text(cargo_cx(), yf(900.0) + 30.0, "2.60", &type_style("lg"), &tf(&c.p.text).anchor(Anchor::Middle)),
        svg_text(cargo_cx(), yf(900.0) + 70.0, "m²", &type_style("xs"), &tf(&c.p.text).anchor(Anchor::Middle)),
    ]
    .join("\n")
}

/// 札「車体: ステーションワゴン」
pub(crate) fn fp_wagon(c: &Ctx) -> String {
    tag(c, 1370.0, 480.0, "車体: ステーションワゴン", "xs", &c.p.text).0
}

/// 8b の 08b-03 の後の床の図 (8b の切り替えで使う)。寸法と囲みは 8a の終わりと同じく薄くした形
pub(crate) fn fp_after_8b03(c: &Ctx) -> Vec<String> {
    vec![
        fp_outline(c),
        fp_frames_row2(c),
        dimmed(&fp_front(c)),
        fp_not_counted(c),
        fp_cargo_removed(c),
        fp_cargo_outline(c),
        fp_cargo_legend(c),
        fp_seat(c),
        fp_people_under(c),
        fp_people_front(c),
        fp_unit_036(c),
        fp_036(c),
        fp_line(c),
        fp_line_label(c),
        dimmed(&[fp_dim_510(c), fp_dim_455(c), fp_callout_seat(c)].join("\n")),
        fp_bar_people(c),
        fp_wagon(c),
    ]
}

// ---- 表紙を模した枠 (doc-cover。part-notice-doc を土台に字を替える) ----

/// 枠と題と本文の線。skip の行 (0 から) は線を引かない (蛍光ペンの行に使う)
#[allow(clippy::too_many_arguments)]
pub(crate) fn doc_cover(c: &Ctx, x: f64, y: f64, w: f64, h: f64, title: &str, sub: Option<&str>, title_size: &str, skip: Option<usize>) -> String {
    let p = c.p;
    let t = tokens();
    let mut v = vec![rect(x, y, w, h, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(t.stroke.rule), rx: Some(4.0), ..Default::default() })];
    v.push(svg_text(x + w / 2.0, y + 64.0, title, &type_style(title_size).weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    if let Some(s) = sub {
        v.push(svg_text(x + w / 2.0, y + 104.0, s, &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)));
    }
    let mut ly = y + 150.0;
    let mut i = 0;
    while ly < y + h - 30.0 {
        if Some(i) != skip {
            let lw = if i % 4 == 3 { (w - 80.0) * 0.55 } else { w - 80.0 };
            v.push(line(x + 40.0, ly, x + 40.0 + lw, ly, &p.text_muted, 6.0, &format!(" opacity=\"{}\"", num(t.color.opacity.grid_line))));
        }
        ly += 40.0;
        i += 1;
    }
    v.join("\n")
}

/// 枠の row 行目の線の y
pub(crate) fn doc_row_y(y: f64, row: usize) -> f64 {
    y + 150.0 + row as f64 * 40.0
}

// ---- 場面 5 ----

const B5_TEXT: &str = "2人乗りやないとあかん？";
const B5_X: f64 = 680.0;
const B5_Y: f64 = 300.0;
const B5_SHIFT: f64 = -560.0;
// 2026-11-29 (持ち主「どこにも書いてへんのですは別に笑えへん…書かれてないのにこういう決まりだって言ってる…是正したい」):
// 通達の表紙と虫めがねをやめ、読んだ決まり 5 つを積んだ札と、検索の窓「2人まで」→「0 件」にした。出どころは「ネット」
const D5_ROW_TEXT: &str = "荷物と人の場所の決まり";

/// 読んだ決まり (名前と、その中身の短い説明)。読み上げの順
const LAWS: [(&str, &str); 5] = [
    ("法律", "道路運送車両法"),
    ("政令", "施行令"),
    ("省令", "保安基準・施行規則"),
    ("通達", "用途等の区分"),
    ("審査事務規程", "NALTEC"),
];
/// 札の積み (x, 一番上の y, 幅, 高さ, 間隔)
const LAW_X: f64 = 800.0;
const LAW_Y: f64 = 170.0;
const LAW_W: f64 = 540.0;
const LAW_H: f64 = 76.0;
const LAW_STEP: f64 = 92.0;
/// 検索の窓 (x, y, 幅, 高さ)
const SEARCH: (f64, f64, f64, f64) = (1420.0, 200.0, 380.0, 84.0);
/// 「書いてあるのは」の行の y (札の積みの下)
const ROW_Y: f64 = 690.0;

fn b5_size() -> (f64, f64) {
    let s = type_style("md");
    let m = metrics(&s);
    (measure(B5_TEXT, &s, false) + 80.0, m.cap_height + m.descent + 56.0 + 8.0)
}

fn b5_said(c: &Ctx, dx: f64) -> String {
    let (_, bh) = b5_size();
    svg_text(B5_X + dx, B5_Y + bh + 70.0, "よう聞く話", &type_style("xs"), &tf(&c.p.text_muted))
}

/// 出どころ (「ネットです。」で出す。吹き出しの下、「よく言われる」のさらに下)
fn b5_source(c: &Ctx) -> String {
    let (_, bh) = b5_size();
    svg_text(B5_X + B5_SHIFT, B5_Y + bh + 170.0, "出どころ: ネット", &type_style("md").weight(Weight::Bold), &tf(&c.p.text))
}

/// 吹き出しの取り消し線 (左へ寄った後の位置)
fn b5_strike(c: &Ctx) -> String {
    let m = metrics(&type_style("md"));
    let (bw, _) = b5_size();
    let x = B5_X + B5_SHIFT;
    let y = B5_Y + 28.0 + m.cap_height + 4.0 - m.cap_height * 0.4;
    line(x + 34.0, y, x + bw - 34.0, y, &c.p.text, 3.0, "")
}

/// 決まりの札 1 枚 (表紙の枠と同じ面の色・線)
fn law_card(c: &Ctx, i: usize) -> String {
    let p = c.p;
    let t = tokens();
    let (name, what) = LAWS[i];
    let y = LAW_Y + i as f64 * LAW_STEP;
    let sm = type_style("sm").weight(Weight::Bold);
    let m = metrics(&sm);
    let base = y + LAW_H / 2.0 + m.cap_height / 2.0;
    [
        rect(LAW_X, y, LAW_W, LAW_H, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(t.stroke.rule), rx: Some(4.0), ..Default::default() }),
        svg_text(LAW_X + 28.0, base, name, &sm, &tf(&p.text)),
        svg_text(LAW_X + LAW_W - 84.0, base, what, &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::End)),
    ]
    .join("\n")
}

/// 読んだ印 (5 枚の札の右端にチェック)
fn law_ticks(c: &Ctx) -> String {
    (0..LAWS.len()).map(|i| tick(c, LAW_X + LAW_W - 64.0, LAW_Y + i as f64 * LAW_STEP + (LAW_H - 40.0) / 2.0)).collect::<Vec<_>>().join("\n")
}

/// 検索の窓「2人まで」(小さい虫めがねつき)
fn search_box(c: &Ctx) -> String {
    let p = c.p;
    let t = tokens();
    let (x, y, w, h) = SEARCH;
    let sm = type_style("sm");
    let m = metrics(&sm);
    let (gx, gy) = (x + 40.0, y + h / 2.0 - 4.0);
    [
        rect(x, y, w, h, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(4.0), ..Default::default() }),
        format!("<circle cx=\"{}\" cy=\"{}\" r=\"14\" fill=\"none\" stroke=\"{}\" stroke-width=\"3\"/>", num(gx), num(gy), p.text_muted),
        line(gx + 10.0, gy + 10.0, gx + 22.0, gy + 22.0, &p.text_muted, 4.0, " stroke-linecap=\"round\""),
        svg_text(x + 84.0, y + h / 2.0 + m.cap_height / 2.0, "「2人まで」", &sm, &tf(&p.text)),
    ]
    .join("\n")
}

/// 検索の結果「0 件」
fn search_result(c: &Ctx) -> String {
    let p = c.p;
    let (x, y, w, h) = SEARCH;
    [
        svg_text(x + w / 2.0, y + h + 56.0, "検索の結果", &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::Middle)),
        svg_text(x + w / 2.0, y + h + 170.0, "0 件", &type_style("xl").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)),
    ]
    .join("\n")
}

fn d5_square(dx: f64, fill: &str) -> String {
    rect(LAW_X + dx, ROW_Y - 14.0, 24.0, 24.0, RectOpts { fill: Some(fill), rx: Some(2.0), ..Default::default() })
}

fn d5_row_text(c: &Ctx) -> String {
    svg_text(LAW_X + 100.0, ROW_Y + 10.0, D5_ROW_TEXT, &type_style("xs"), &tf(&c.p.text))
}

fn d5_highlight(c: &Ctx) -> String {
    highlighter(c, LAW_X + 94.0, ROW_Y - 18.0, measure(D5_ROW_TEXT, &type_style("xs"), false) + 12.0, 36.0)
}

fn m_5_myth(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = vec![el("吹き出し"), bubble_at(c, B5_X, B5_Y, B5_TEXT, false)];
    v.push(el("よく言われる"));
    v.push(b5_said(c, 0.0));
    for (i, (name, _)) in LAWS.iter().enumerate() {
        v.push(el(&format!("札 {name}")));
        v.push(law_card(c, i));
    }
    v.push(el("読んだ印"));
    v.push(law_ticks(c));
    v.push(el("検索の窓"));
    v.push(search_box(c));
    v.push(el("0 件"));
    v.push(search_result(c));
    v.push(el("出どころ"));
    v.push(b5_source(c));
    v.push(el("取り消し線"));
    v.push(b5_strike(c));
    v.push(el("荷物の床の四角"));
    v.push(d5_square(36.0, &p.cargo));
    v.push(el("人の床の四角"));
    v.push(d5_square(66.0, &p.people));
    v.push(el("書いてある決まり"));
    v.push(d5_row_text(c));
    v.push(el("蛍光ペン"));
    v.push(d5_highlight(c));
    part(v)
}

/// m-5-myth の 05-10 の終わりの形を 1 つの要素にしたもの (縮んで左下に寄る) と、条件の 5 つの箱 (m-checklist と同じ位置)
fn m_5_corner(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    // 見えない枠 x 110〜1810・y 140〜750 → 中心 (960, 445)
    let mut v = vec![el("まとめ"), guard(110.0, 140.0, 1700.0, 610.0)];
    v.push(bubble_at(c, B5_X + B5_SHIFT, B5_Y, B5_TEXT, false));
    v.push(b5_said(c, B5_SHIFT));
    for i in 0..LAWS.len() {
        v.push(law_card(c, i));
    }
    v.push(law_ticks(c));
    v.push(search_box(c));
    v.push(search_result(c));
    v.push(b5_source(c));
    v.push(b5_strike(c));
    v.push(d5_square(36.0, &p.cargo));
    v.push(d5_square(66.0, &p.people));
    v.push(d5_highlight(c));
    v.push(d5_row_text(c));
    v.push(el("条件の箱"));
    let x = margin() + t.grid.column_width + t.grid.gutter;
    for i in 0..5 {
        v.push(rect(x, 220.0 + i as f64 * 120.0, 40.0, 40.0, RectOpts { stroke: Some(&p.text_muted), sw: Some(t.stroke.rule), ..Default::default() }));
    }
    part(v)
}

// ---- 場面 7 ----

fn tag_row2(c: &Ctx) -> String {
    tag(c, 560.0, 630.0, "2列目の左 1 席", "sm", &c.p.text).0
}

fn m_7_floor(c: &Ctx) -> Part {
    let mut v = vec![el("床の図"), fp_outline(c), fp_frames_row2(c), fp_frames_row3(c), fp_seat(c)];
    v.push(el("前の席"));
    v.push(fp_front(c));
    v.extend(mini(c, 0));
    v.push(el("破線"));
    v.push(fp_line(c));
    v.push(el("人の場所はここから"));
    v.push(fp_line_label(c));
    v.push(el("数えない"));
    v.push(fp_not_counted(c));
    v.push(el("囲み"));
    v.push(fp_callout_seat(c));
    v.push(el("札 2列目の左"));
    v.push(tag_row2(c));
    part(v)
}

// ---- 場面 8a ----

fn m_8a_floor(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = vec![el("床の図"), fp_outline(c), fp_frames_row2(c), fp_frames_row3(c), fp_seat(c), fp_line(c), fp_line_label(c)];
    v.push(el("前の席"));
    v.push(dimmed(&fp_front(c)));
    v.push(fp_not_counted(c));
    v.extend(mini(c, 0));
    v.push(el("囲み 7"));
    v.push(fp_callout_seat(c));
    v.push(el("札 2列目の左"));
    v.push(tag_row2(c));
    v.push(el("問い"));
    v.push(tag(c, 1370.0, 480.0, "どう比べる?", "sm", &p.text).0);
    v.push(el("荷物の箱"));
    v.push(fp_boxes(c));
    v.push(el("人の床 真下"));
    v.push(fp_people_under(c));
    v.push(el("前 25cm"));
    v.push(fp_people_front(c));
    v.push(el("囲み 席"));
    v.push(fp_callout_seat(c));
    v.push(el("幅 510"));
    v.push(fp_dim_510(c));
    v.push(el("奥行き 455"));
    v.push(fp_dim_455(c));
    v.push(el("m²"));
    v.push(fp_unit_036(c));
    v.push(el("0.36"));
    v.push(fp_036(c));
    v.push(el("棒 人の床"));
    v.push(fp_bar_people(c));
    part(v)
}

// ---- 場面 8b ----

fn m_8b_floor(c: &Ctx) -> Part {
    let mut v = vec![el("床の図"), fp_outline(c), fp_frames_row2(c), dimmed(&fp_front(c)), fp_not_counted(c)];
    v.push(el("3列目の枠"));
    v.push(fp_frames_row3(c));
    v.push(el("外した場所の床"));
    v.push(fp_cargo_removed(c));
    v.push(el("荷物の床の外形"));
    v.push(fp_cargo_outline(c));
    v.push(el("凡例 荷物の床"));
    v.push(fp_cargo_legend(c));
    v.push(el("人の床"));
    v.push(fp_seat(c));
    v.push(fp_people_under(c));
    v.push(fp_people_front(c));
    v.push(fp_unit_036(c));
    v.push(fp_036(c));
    v.push(fp_line(c));
    v.push(fp_line_label(c));
    v.push(dimmed(&[fp_dim_510(c), fp_dim_455(c), fp_callout_seat(c)].join("\n")));
    v.push(fp_bar_people(c));
    v.extend(mini(c, 0));
    v.push(el("荷物の箱"));
    v.push(fp_boxes(c));
    v.push(el("ステーションワゴン"));
    v.push(fp_wagon(c));
    // 2026-11-29 (持ち主「因果関係が逆」): 規程がステーションワゴンを「座席を外すか格納して貨物にできる形」と決め、並行輸入の要領 (別添3 6.2.10.) でステーションワゴンに分けられる箱型も同じ扱い、を先に言う (2026-12-02 に 08b-03 の文を替えた。札は台本では「別添3 並行輸入自動車審査要領 6.2.10.」だが、全文は画面の右の安全域を越えるので短くした)
    v.push(el("札 4-17-1(2)"));
    v.push(tag(c, 1370.0, 580.0, "審査事務規程 4-17-1(2)", "xs", &c.p.text).0);
    v.push(el("札 別添3 6.2.10."));
    v.push(tag(c, 1370.0, 660.0, "別添3 6.2.10.", "xs", &c.p.text).0);
    part(v)
}

const DN: (f64, f64, f64, f64) = (700.0, 150.0, 540.0, 550.0);
const DN_ROW: usize = 7;
const DN_SOURCE: &str = "出典: NALTEC 審査事務規程 4-17";

fn m_8b_naltec(c: &Ctx) -> Part {
    let p = c.p;
    let (x, y, w, h) = DN;
    // 見えない枠 x 280〜1800・y 130〜760 → 中心 (1040, 445)。0.35 倍で左下 (x 120〜652・y 540〜760) へ
    let mut v = vec![el("床の図"), guard(280.0, 130.0, 1520.0, 630.0)];
    v.extend(fp_after_8b03(c));
    v.extend(mini(c, 0));
    v.push(el("規程の枠"));
    v.push(doc_cover(c, x, y, w, h, "審査事務規程", Some("(NALTEC)"), "sm", Some(DN_ROW)));
    let ry = doc_row_y(y, DN_ROW);
    v.push(el("該当の行"));
    v.push(highlighter(c, x + 34.0, ry - 18.0, w - 68.0, 36.0));
    v.push(svg_text(x + 40.0, ry + 10.0, "座席を外した床 → 荷物の床", &type_style("xs"), &tf(&p.text)));
    v.push(svg_text(x, y + h + 30.0, DN_SOURCE, &type_style("xs"), &tf(&p.text_muted)));
    v.push(el("囲み 4-17"));
    v.push(boxl(c, x + 26.0, ry - 26.0, w - 52.0, 52.0));
    v.push(el("独立行政法人"));
    v.push(tag(c, x + w + 30.0, 480.0, "独立行政法人 (NALTEC)", "xs", &p.text).0);
    v.push(el("?"));
    v.push(svg_text(x + measure(DN_SOURCE, &type_style("xs"), false) + 24.0, y + h + 34.0, "?", &type_style("md"), &tf(&p.text_muted)));
    part(v)
}

fn m_8b_cargo(c: &Ctx) -> Part {
    let mut v = vec![el("床の図")];
    v.extend(fp_after_8b03(c));
    v.extend(mini(c, 2));
    v.push(el("もとの荷室"));
    v.push(fp_cargo_room(c));
    v.push(fp_cargo_outline(c));
    v.push(el("長さ 2,000"));
    v.push(fp_dim_2000(c));
    v.push(el("幅 1,300"));
    v.push(fp_dim_1300(c));
    v.push(el("2.60"));
    v.push(fp_260(c));
    v.push(el("棒 荷物の床"));
    v.push(fp_bar_cargo(c));
    part(v)
}
