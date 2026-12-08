//! 01 の動きの計画 (design/motion/01.md) の部品 (場面 s09_11)。要素は el("名前") で分け、design/reveal/01/s09_11.toml で出す時刻と形を決める
//! 場面 9a・10・11a・11b・11c。床の図・隅のリスト・表紙の枠・囲み・チェックは s05_08 の道具を使う
use super::kit::*;
use super::s05_08::*;
use crate::edit::reveal;
use crate::js::num;
use crate::scenes::Scene;
use crate::svg::bubble_at;

pub const PARTS: &[Scene] = &[
    Scene { id: "m-9a-seat", title: "2 列目の 1 人 55kg (動き。01 場面 9a の頭)", make: m_9a_seat },
    Scene { id: "m-9a-calc", title: "事前の計算 250kg → 350kg の描き起こし (動き。01 場面 9a の後半)", make: m_9a_calc },
    Scene { id: "m-10-weight", title: "2 トンは切れない (9b の図に足す。動き。01 場面 10)", make: m_10_weight },
    Scene { id: "m-11a-rear", title: "出し入れ口 (後ろから見た線画とドア。動き。01 場面 11a)", make: m_11a_rear },
    Scene { id: "m-11b-net", title: "仕切りのワイヤーネットと床の金具 (描き起こし。動き。01 場面 11b)", make: m_11b_net },
    Scene { id: "m-11b-top", title: "仕切りの位置 (上から。動き。01 場面 11b)", make: m_11b_top },
    Scene { id: "m-11b-side", title: "背もたれが仕切りの代わり (横から。動き。01 場面 11b)", make: m_11b_side },
    Scene { id: "m-11c-talk", title: "検査官とのやりとり (レガシィのときの話。動き。01 場面 11c)", make: m_11c_talk },
    Scene { id: "m-11c-docs", title: "法令・通達・規程 (動き。01 場面 11c の後半)", make: m_11c_docs },
];

// ---- 場面 9a ----

/// 8b の終わりの床の図 (残した席のほか)
fn floor_rest(c: &Ctx) -> String {
    [
        fp_outline(c),
        fp_frames_row2(c),
        dimmed(&fp_front(c)),
        fp_not_counted(c),
        fp_cargo_room(c),
        fp_cargo_removed(c),
        fp_cargo_outline(c),
        fp_cargo_legend(c),
        fp_260(c),
        fp_line(c),
        fp_line_label(c),
        fp_dim_2000(c),
        fp_dim_1300(c),
        fp_bar_people(c),
        fp_bar_cargo(c),
        fp_wagon(c),
    ]
    .join("\n")
}

fn m_9a_seat(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = vec![el("床のほか"), floor_rest(c)];
    v.push(el("席"));
    v.push(fp_seat(c));
    v.push(fp_people_under(c));
    v.push(fp_people_front(c));
    v.push(fp_unit_036(c));
    v.push(fp_036(c));
    v.extend(mini(c, 2));
    v.push(el("囲み 席"));
    v.push(fp_callout_seat(c));
    v.push(el("人 55kg"));
    v.push(tag(c, 1440.0, 260.0, "人 55kg", "sm", &p.text).0);
    part(v)
}

/// 写真の手書き「最大積載量 350kg」を描き起こした板と、事前の計算 250kg → +100kg ?
fn m_9a_calc(c: &Ctx) -> Part {
    let p = c.p;
    let (bx, by, bw, bh) = (980.0, 320.0, 660.0, 150.0);
    let mut v = vec![
        rect(bx, by, bw, bh, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() }),
        svg_text(bx + 32.0, by + 48.0, "後ろのドアの手書き", &type_style("xs"), &tf(&p.text_muted)),
        svg_text(bx + 32.0, by + 118.0, "最大積載量 350kg", &type_style("lg"), &tf(&p.text)),
    ];
    v.extend(mini(c, 2));
    v.push(el("事前の計算"));
    v.push(tag(c, 300.0, 300.0, "事前の計算", "sm", &p.text).0);
    v.push(el("250kg"));
    v.push(svg_text(324.0, 450.0, "250kg", &type_style("lg"), &tf(&p.text)));
    v.push(el("矢印"));
    v.push(arrow(570.0, 425.0, 960.0, 405.0, &p.text, 3.0));
    v.push(el("+100kg ?"));
    v.push(svg_text(770.0, 380.0, "+100kg ?", &type_style("sm"), &tf(&p.text).anchor(Anchor::Middle)));
    part(v)
}

// ---- 場面 10 (m-weight と同じ位置・大きさ。9b の終わりの形から足す) ----
// 2026-11-28 の台本: 最大積載量は決まりで算出される最大の値なので、車を軽くしても積める重さが増えるだけ。
// 2,325kg に積み上がった右の柱が 2,000kg の線を越える形を見せる (荷物を 100kg にした絵はやめた)

// 2026-11-28: m-weight (svg.rs) と同じく 640 → 610・0.62 → 0.56 (字幕を 60px にしたため)
const BASE: f64 = 610.0;
const WK: f64 = 0.56;
const FROM: f64 = 1500.0;
const BW: f64 = 240.0;
const XR: f64 = 1040.0;
/// 軽い車の例えで、ブロックが下がる量 (px)
const DROP: f64 = 40.0;

fn ky(kg: f64) -> f64 {
    BASE - (kg - FROM) * WK
}

fn block(c: &Ctx, x: f64, top: f64, bot: f64, fill: &str) -> String {
    rect(x, ky(top), BW, ky(bot) - ky(top), RectOpts { fill: Some(fill), stroke: Some(&c.p.text), sw: Some(2.0), rx: Some(0.0), ..Default::default() })
}

fn blabel(c: &Ctx, x: f64, top: f64, bot: f64, s: &str) -> String {
    svg_text(x + BW + 16.0, (ky(top) + ky(bot)) / 2.0 + 10.0, s, &type_style("xs"), &tf(&c.p.text).tabular())
}

/// 右の柱の横の括弧 (下から 2,325kg まで)
fn bracket(c: &Ctx) -> String {
    let d = tokens().stroke.dimension;
    let x = XR + BW + 8.0;
    [line(x, ky(2325.0), x, BASE, &c.p.text, d, ""), line(x - 8.0, ky(2325.0), x, ky(2325.0), &c.p.text, d, ""), line(x - 8.0, BASE, x, BASE, &c.p.text, d, "")].join("\n")
}

fn total_2325(c: &Ctx) -> String {
    svg_text(XR + BW + 16.0, ky(2325.0) + 34.0, "2,325kg", &type_style("sm").weight(Weight::Bold), &tf(&c.p.text).tabular())
}

fn m_10_weight(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let xs = type_style("xs");
    let ly = ky(2340.0);
    let mut v = vec![line(440.0, BASE, 1600.0, BASE, &p.text, t.stroke.rule, ""), svg_text(1600.0, BASE + 50.0, "1,500kg より下は省略", &xs, &tf(&p.text_muted).anchor(Anchor::End))];
    // ---- 残すもの (9b の終わりの形) ----
    v.push(el("上限"));
    v.push(line(440.0, ly, 1560.0, ly, &p.text, t.stroke.dimension, " stroke-dasharray=\"10 8\""));
    v.push(svg_text(1560.0, ly - 16.0, "上限 2,340kg", &type_style("sm"), &tf(&p.text).anchor(Anchor::End).tabular()));
    for i in 0..3 {
        let ax = 780.0 + i as f64 * 20.0;
        v.push(arrow(ax, ly + 8.0, ax, ly + 44.0, &p.text, t.stroke.dimension));
    }
    v.push(svg_text(846.0, ly + 36.0, "この下に", &xs, &tf(&p.text)));
    v.push(svg_text(846.0, ly + 68.0, "収める", &xs, &tf(&p.text)));
    v.push(el("総重量の札"));
    v.push(svg_text(440.0, ly - 16.0, "車両総重量 = 車 + 人 + 荷物", &xs, &tf(&p.text_muted)));
    v.push(el("量ったあと"));
    v.push(svg_text(XR + BW / 2.0, BASE + 50.0, "量ったあと", &type_style("sm").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("右 車両重量"));
    v.push(block(c, XR, 1810.0, 1500.0, &p.surface));
    v.push(blabel(c, XR, 1810.0, 1500.0, "車両重量 1,810"));
    v.push(el("右 人 165"));
    v.push(block(c, XR, 1975.0, 1810.0, &p.surface));
    v.push(blabel(c, XR, 1975.0, 1810.0, "人 165"));
    v.push(el("350"));
    v.push(block(c, XR, 2325.0, 1975.0, &p.cargo));
    v.push(blabel(c, XR, 2325.0, 1975.0, "荷物 350"));
    // ---- 9b で足したもの (10-02 でまとめて消す。1 つの要素) ----
    // 9b の終わりの形を、m-weight の要素そのものから取る (位置と形をそろえるため。2026-11-28)。
    // 9b の中で消えたもの (囲み 1810・囲み 365・空の箱・400) は入れない
    let mw = crate::svg::wrap_svg(&crate::svg::m_weight(c), None);
    let (_, mels) = reveal::split(&mw);
    let keep = ["事前の計算", "左 車両重量", "車両重量 1,890", "左 人と荷物", "蛍光ペン 上限", "−80", "囲み −80", "365", "50kg 刻み", "365 → 350kg", "出典 53条", "括弧", "2,325kg", "+100kg"];
    let d: Vec<String> = mels.iter().filter(|e| keep.contains(&e.name.as_str())).map(|e| e.svg.clone()).collect();
    v.push(el("9b で足した所"));
    v.push(d.join("\n"));
    v.extend(mini(c, 3));
    // ---- 2t の線 (part-weight-2t と同じ破線) と札 ----
    let y2 = ky(2000.0);
    v.push(el("2t の線"));
    v.push(line(440.0, y2, 1290.0, y2, &p.text, t.stroke.dimension, " stroke-dasharray=\"10 8\""));
    v.push(svg_text(430.0, y2 + 10.0, "2,000kg", &xs, &tf(&p.text).anchor(Anchor::End).tabular()));
    v.push(el("2t の札"));
    v.push(rect(130.0, y2 + 30.0, 290.0, 100.0, RectOpts { fill: Some(&p.surface), rx: Some(4.0), ..Default::default() }));
    v.push(svg_text(150.0, y2 + 70.0, "2t 以下 →", &xs, &tf(&p.text)));
    v.push(svg_text(150.0, y2 + 110.0, "重量税が安い", &xs, &tf(&p.text)));
    // ---- 10-02・10-03 の囲みと札 ----
    v.push(el("囲み 車両重量"));
    v.push(callout_box(c, XR - 12.0, ky(1810.0) - 12.0, BW + 24.0, ky(1500.0) - ky(1810.0) + 24.0));
    v.push(el("囲み 荷物"));
    v.push(callout_box(c, XR - 12.0, ky(2325.0) - 8.0, BW + 24.0, ky(1975.0) - ky(2325.0) + 16.0));
    v.push(el("最大の値"));
    v.push(tag(c, 560.0, 205.0, "最大積載量 = 最大の値", "xs", &p.text).0);
    // ---- weight-variant (軽い車の例え。数は出さない) ----
    // 軽い車のブロック (点線の縁)。人と荷物はその分 (DROP) 下がる
    v.push(el("軽い車"));
    v.push(rect(
        XR,
        ky(1810.0) + DROP,
        BW,
        BASE - ky(1810.0) - DROP,
        RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), rx: Some(0.0), dash: Some("10 8"), ..Default::default() },
    ));
    v.push(svg_text(XR + BW + 16.0, (ky(1810.0) + DROP + BASE) / 2.0 + 10.0, "車が軽いと", &xs, &tf(&p.text_muted)));
    // 上限の線まで伸びた荷物のブロック (下がった人のブロックの上から上限の線まで)
    v.push(el("伸びた荷物"));
    v.push(rect(XR, ly, BW, ky(1975.0) + DROP - ly, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(2.0), rx: Some(0.0), ..Default::default() }));
    v.push(svg_text(XR + BW + 16.0, (ly + ky(1975.0) + DROP) / 2.0 + 10.0, "積める重さが増える", &xs, &tf(&p.text)));
    v.push(el("囲み 上限の線"));
    v.push(callout_box(c, 430.0, ly - 14.0, 1140.0, 28.0));
    // 例えのあとに戻す元の柱 (1,810・165・350)
    v.push(el("元の柱"));
    v.push(block(c, XR, 1810.0, 1500.0, &p.surface));
    v.push(blabel(c, XR, 1810.0, 1500.0, "車両重量 1,810"));
    v.push(block(c, XR, 1975.0, 1810.0, &p.surface));
    v.push(blabel(c, XR, 1975.0, 1810.0, "人 165"));
    v.push(block(c, XR, 2325.0, 1975.0, &p.cargo));
    v.push(blabel(c, XR, 2325.0, 1975.0, "荷物 350"));
    // ---- 10-04 ----
    v.push(el("括弧"));
    v.push(bracket(c));
    v.push(el("2,325kg"));
    v.push(total_2325(c));
    v.push(el("囲み 2t より上"));
    v.push(callout_box(c, XR - 12.0, ky(2325.0) - 8.0, BW + 24.0, y2 - ky(2325.0) + 8.0));
    v.push(el("超える"));
    v.push(svg_text(XR - 20.0, y2 - 14.0, "超える", &type_style("sm"), &tf(&p.text).anchor(Anchor::End)));
    v.push(el("割り切る"));
    v.push(tag(c, 480.0, 520.0, "2t 以下は無理 → 割り切る", "xs", &p.text).0);
    // 9b の「+100kg」の天丼 (2026-11-28。型 3 の間に 1 回だけ)
    v.push(el("+100kg 天丼"));
    v.push(tag(c, 150.0, 200.0, "+100kg", "md", &p.emphasis).0);
    part(v)
}

// ---- 場面 11a (後ろから見た線画。0.3px/mm) ----

const RK: f64 = 0.3;
const RCX: f64 = 760.0;
const RG: f64 = 740.0;
const OW: f64 = 1300.0 * RK;
const OH: f64 = 1100.0 * RK;
const OF: f64 = 600.0 * RK;
const OX0: f64 = RCX - OW / 2.0;
const OY0: f64 = RG - OF - OH;

/// 口の下の横の寸法線「約 1.3m」
fn rear_dim_w(color: &str) -> String {
    let d = tokens().stroke.dimension;
    let yb = RG - OF + 40.0;
    [
        line(OX0, yb, OX0 + OW, yb, color, d, ""),
        line(OX0, yb - 10.0, OX0, yb + 10.0, color, d, ""),
        line(OX0 + OW, yb - 10.0, OX0 + OW, yb + 10.0, color, d, ""),
        svg_text(RCX, yb + 40.0, "約 1.3m", &type_style("xs"), &tf(color).anchor(Anchor::Middle)),
    ]
    .join("\n")
}

/// 口の横の縦の寸法線「約 1m」
fn rear_dim_h(color: &str) -> String {
    let d = tokens().stroke.dimension;
    let xr = OX0 + OW + 34.0;
    [
        line(xr, OY0, xr, OY0 + OH, color, d, ""),
        line(xr - 10.0, OY0, xr + 10.0, OY0, color, d, ""),
        line(xr - 10.0, OY0 + OH, xr + 10.0, OY0 + OH, color, d, ""),
        svg_text(xr + 16.0, OY0 + OH / 2.0 + 10.0, "約 1m", &type_style("xs"), &tf(color)),
    ]
    .join("\n")
}

fn m_11a_rear(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (bw, bh) = (1795.0 * RK, 1870.0 * RK);
    let x0 = RCX - bw / 2.0;
    let mut v = vec![
        line(x0 - 60.0, RG, x0 + bw + 60.0, RG, &p.text_muted, 2.0, ""),
        rect(x0, RG - bh, bw, bh - 120.0 * RK, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.car_line), rx: Some(40.0), ..Default::default() }),
    ];
    // タイヤ (車体の下) と、口の横のテールランプ
    for dx in [260.0, 1535.0] {
        v.push(rect(x0 + dx * RK - 110.0 * RK, RG - 120.0 * RK, 220.0 * RK, 120.0 * RK, RectOpts { fill: Some(&p.text), rx: Some(4.0), ..Default::default() }));
    }
    for dx in [70.0, 1605.0] {
        v.push(rect(x0 + dx * RK, RG - 1150.0 * RK, 120.0 * RK, 300.0 * RK, RectOpts { stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(4.0), ..Default::default() }));
    }
    // 開いた口 (1,300 × 1,100mm。床は地面から約 600mm)
    v.push(rect(OX0, OY0, OW, OH, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(16.0), ..Default::default() }));
    v.extend(mini(c, 4));
    // 荷室の高さ (口の奥。薄い字。ドアの板より下に描く)
    v.push(el("荷室の高さ"));
    v.push(dim_v_left(OX0 - 40.0, RG - OF - 1250.0 * RK, RG - OF, "荷室の高さ", &p.text_muted));
    // 跳ね上げのドアの板 (rear-door)
    v.push(el("ドア"));
    v.push(rect(OX0 - 8.0, OY0 - 8.0, OW + 16.0, OH + 16.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.car_line), rx: Some(16.0), ..Default::default() }));
    v.push(line(RCX - 40.0, OY0 + OH - 30.0, RCX + 40.0, OY0 + OH - 30.0, &p.text, 4.0, " stroke-linecap=\"round\""));
    v.push(el("写真からの目安"));
    v.push(svg_text(1250.0, 700.0, "寸法は写真からの目安", &type_style("xs"), &tf(&p.text_muted)));
    v.push(el("囲み 口"));
    v.push(callout_box(c, OX0 - 14.0, OY0 - 14.0, OW + 28.0, OH + 28.0));
    v.push(el("幅 1.3m"));
    v.push(rear_dim_w(&p.text));
    v.push(el("高さ 1m"));
    v.push(rear_dim_h(&p.text));
    v.push(el("800 の四角"));
    let s = 800.0 * RK;
    v.push(rect(RCX - s / 2.0, RG - OF - s - 6.0, s, s, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(4.0), dash: Some("12 8"), ..Default::default() }));
    v.push(svg_text(RCX, RG - OF - s / 2.0 + 4.0, "800mm", &type_style("xs"), &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("口の寸法 紺"));
    v.push(rear_dim_w(&p.emphasis));
    v.push(rear_dim_h(&p.emphasis));
    v.push(el("測るのは口"));
    v.push(tag(c, 1250.0, 300.0, "測るのは「口」の高さ", "sm", &p.text).0);
    part(v)
}

// ---- 場面 11b ----

// ネット (前から見た形。4px/cm、60×120cm)
const NX: f64 = 760.0;
const NY: f64 = 200.0;
const NW: f64 = 240.0;
const NH: f64 = 480.0;

fn m_11b_net(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let mut v = vec![line(560.0, NY + NH, 1160.0, NY + NH, &p.text, t.stroke.car_line, "")];
    let mut x = NX + 30.0;
    while x < NX + NW - 1.0 {
        v.push(line(x, NY, x, NY + NH, &p.text_muted, 1.5, ""));
        x += 30.0;
    }
    let mut y = NY + 30.0;
    while y < NY + NH - 1.0 {
        v.push(line(NX, y, NX + NW, y, &p.text_muted, 1.5, ""));
        y += 30.0;
    }
    v.push(rect(NX, NY, NW, NH, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() }));
    v.push(svg_text(NX, NY + NH + 50.0, "白いワイヤーネット", &type_style("xs"), &tf(&p.text_muted)));
    v.extend(mini(c, 4));
    v.push(el("約 60cm"));
    v.push(dim_h(c, NX, NX + NW, NY - 26.0, "約 60cm"));
    v.push(el("約 120cm"));
    v.push(dim_v(c, NX + NW + 36.0, NY, NY + NH, "約 120cm"));
    v.push(el("囲み 下の端"));
    v.push(callout_box(c, NX - 24.0, NY + NH - 44.0, 80.0, 64.0));
    // 丸い拡大の枠 (bracket-detail): 床・床の金具・小さな金具・ネットの線
    let (cx, cy, r) = (1360.0, 470.0, 150.0);
    v.push(el("拡大"));
    v.push(line(NX + 56.0, NY + NH - 12.0, cx - r, cy + 20.0, &p.text_muted, 1.5, ""));
    v.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"3\"/>", num(cx), num(cy), num(r), p.surface, p.text));
    v.push(line(cx - 130.0, cy + 70.0, cx + 130.0, cy + 70.0, &p.text, 3.0, ""));
    v.push(rect(cx - 90.0, cy + 50.0, 120.0, 20.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(2.0), rx: Some(2.0), ..Default::default() }));
    v.push(rect(cx - 40.0, cy - 10.0, 80.0, 60.0, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(2.0), ..Default::default() }));
    v.push(line(cx + 40.0, cy - 120.0, cx + 40.0, cy + 50.0, &p.text_muted, 3.0, ""));
    v.push(svg_text(cx + r + 20.0, cy + 70.0, "床の金具", &type_style("xs"), &tf(&p.text)));
    // 2026-11-29 (持ち主「ボルトで留めたとか言わんでええ。適当でも通るんやから」): ボルトと「小さな金具」の字は外した
    part(v)
}

const PART_Y_MM: f64 = 690.0;

/// 上から見た仕切り (残した席の右横。人の床の長さに沿う)
fn partition_line(color: &str) -> String {
    line(xf(SEAT_FRONT + 455.0) - 6.0, yf(PART_Y_MM), xf(SEAT_FRONT - 250.0) + 6.0, yf(PART_Y_MM), color, 4.0, " stroke-dasharray=\"10 6\"")
}

fn m_11b_top(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = vec![fp_outline(c), fp_frames_row2(c), fp_frames_row3(c), fp_front(c), fp_seat(c)];
    v.extend(mini(c, 4));
    v.push(el("仕切り"));
    v.push(partition_line(&p.text));
    v.push(el("荷物の箱"));
    v.push(fp_boxes(c));
    v.push(el("仕切り 紺"));
    v.push(partition_line(&p.emphasis));
    v.push(el("1 枚だけ"));
    v.push(svg_text(X0, Y0 + WID + 90.0, "仕切りは席の横の 1 枚だけ", &type_style("md"), &tf(&p.text)));
    part(v)
}

fn m_11b_side(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (gx, floor) = (560.0, 700.0);
    let top = floor - 470.0;
    let mut v = vec![
        line(gx - 100.0, floor, gx + 900.0, floor, &p.text, t.stroke.car_line, ""),
        rect(gx, floor - 200.0, 260.0, 60.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(12.0), ..Default::default() }),
        rect(gx + 220.0, top, 60.0, 330.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.rule), rx: Some(12.0), ..Default::default() }),
        line(gx + 100.0, floor - 140.0, gx + 100.0, floor, &p.text, t.stroke.rule, ""),
        svg_text(gx, floor + 30.0, "席 (横から)", &type_style("xs"), &tf(&p.text_muted)),
    ];
    v.extend(mini(c, 5));
    v.push(el("囲み 背もたれ"));
    v.push(callout_box(c, gx + 208.0, top - 12.0, 84.0, 354.0));
    v.push(el("通達"));
    v.push(doc_cover(c, 130.0, 540.0, 180.0, 210.0, "通達", None, "xs", None));
    v.push(el("500kg 以下"));
    v.push(tag(c, 900.0, 250.0, "最大積載量 500kg 以下なら", "sm", &p.text).0);
    v.push(el("この車 350kg"));
    v.push(tag(c, 900.0, 330.0, "この車 350kg", "sm", &p.text).0);
    v.push(el("守る矢印"));
    v.push(arrow(1400.0, 470.0, gx + 296.0, 470.0, &p.text, 3.0));
    v.push(el("高さの線"));
    v.push(line(gx + 180.0, top, gx + 900.0, top, &p.text, t.stroke.dimension, " stroke-dasharray=\"12 8\""));
    v.push(el("積載はこの高さまで"));
    v.push(svg_text(gx + 900.0, top - 20.0, "積載はこの高さまで", &type_style("sm"), &tf(&p.text).anchor(Anchor::End)));
    for (i, hh) in [200.0, 280.0, 160.0].iter().enumerate() {
        let x = gx + 340.0 + i as f64 * 180.0;
        v.push(el(&format!("箱 {}", i + 1)));
        v.push(rect(x, floor - hh, 160.0, *hh, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(2.0), rx: Some(4.0), ..Default::default() }));
    }
    part(v)
}

// ---- 場面 11c (前の車 (レガシィ) のときの話。線画は薄い字の色・デリカの絵と人は描かない) ----

fn m_11c_talk(c: &Ctx) -> Part {
    let p = c.p;
    let m = &p.text_muted;
    let md = type_style("md");
    let mm = metrics(&md);
    let mut v = vec![el("レーン")];
    v.push(line(200.0, 600.0, 1700.0, 600.0, m, 3.0, ""));
    v.push(line(200.0, 720.0, 1700.0, 720.0, m, 3.0, ""));
    for y in [560.0, 724.0] {
        v.push(rect(1080.0, y, 40.0, 36.0, RectOpts { stroke: Some(m), sw: Some(3.0), rx: Some(4.0), ..Default::default() }));
    }
    v.push(line(1100.0, 560.0, 1100.0, 520.0, m, 3.0, ""));
    v.push(line(1100.0, 520.0, 1180.0, 520.0, m, 3.0, ""));
    v.push(svg_text(220.0, 668.0, "検査のレーン", &type_style("xs"), &tf(m)));
    // 札 (レーンの図の上の中央)
    let s = type_style("sm");
    let tw = measure("前の車 (レガシィ) のときの話", &s, false) + 48.0;
    v.push(el("レガシィの札"));
    v.push(tag(c, 960.0 - tw / 2.0, 140.0, "前の車 (レガシィ) のときの話", "sm", m).0);
    // 2026-11-29: 2 文目 (100均の金網を曲げて、倒した座席の下に差し込んだだけ) の間、レーンが空のまま 10 秒ほど止まっていたので、
    // レーンの中に倒した座席と、その下に差し込んだ金網 (格子) を描く
    v.push(el("金網"));
    let (gx, gy, gw, gh) = (620.0, 612.0, 150.0, 96.0);
    for k in 0..=5 {
        let x = gx + gw * k as f64 / 5.0;
        v.push(line(x, gy, x, gy + gh, &p.text, 2.0, ""));
    }
    for k in 0..=3 {
        let y = gy + gh * k as f64 / 3.0;
        v.push(line(gx, y, gx + gw, y, &p.text, 2.0, ""));
    }
    v.push(rect(gx + gw - 30.0, gy + gh - 40.0, 230.0, 40.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), rx: Some(6.0), ..Default::default() }));
    v.push(svg_text(gx, 770.0, "金網を、倒した座席の下に差し込んだだけ", &type_style("xs"), &tf(&p.text)));
    // 検査官の吹き出し
    let (b1x, b1y) = (300.0, 260.0);
    v.push(el("吹き出し 検査官"));
    v.push(bubble_at(c, b1x, b1y, "ボルトで留めていない", false));
    v.push(el("ラベル 検査官"));
    v.push(svg_text(b1x, b1y - 16.0, "検査官", &type_style("xs"), &tf(m)));
    v.push(el("蛍光ペン"));
    let hx = b1x + 40.0 + measure("ボルトで", &md, false) + md.tracking * md.size;
    let base = b1y + 28.0 + mm.cap_height + 4.0;
    v.push(highlighter(c, hx - 4.0, base - mm.cap_height * 0.55, measure("留めていない", &md, false) + 8.0, mm.cap_height * 0.55 + 10.0));
    v.push(el("決まりに書いてへん"));
    v.push(tag(c, 300.0, 440.0, "留め方は決まりに書いてへん", "sm", &p.text).0);
    // 返しの吹き出し (2 行)
    let (b2x, b2y) = (1000.0, 250.0);
    // 2026-11-29: 返しは実際に言ったこと (ブログ truck.md) のまま。ボルトを良い留め方として持ち上げない言い方にした
    let (l1, l2) = ("ボルトで留めても", "回せば外れる");
    let bw = measure(l1, &md, false).max(measure(l2, &md, false)) + 80.0;
    let lh = md.size * 1.45;
    let bh = mm.cap_height + mm.descent + 56.0 + 8.0 + lh;
    v.push(el("吹き出し 返し"));
    v.push(rect(b2x, b2y, bw, bh, RectOpts { fill: Some(&p.surface), ..Default::default() }));
    v.push(format!("<path d=\"M{},{} L{},{} L{},{} Z\" fill=\"{}\"/>", num(b2x + 56.0), num(b2y + bh - 1.0), num(b2x + 56.0), num(b2y + bh + 28.0), num(b2x + 92.0), num(b2y + bh - 1.0), p.surface));
    v.push(svg_text(b2x + 40.0, b2y + 28.0 + mm.cap_height + 4.0, l1, &md, &tf(&p.text)));
    v.push(el("2 行目"));
    v.push(svg_text(b2x + 40.0, b2y + 28.0 + mm.cap_height + 4.0 + lh, l2, &md, &tf(&p.text)));
    v.push(el("ラベル 制作者"));
    v.push(svg_text(b2x, b2y - 16.0, "制作者", &type_style("xs"), &tf(m)));
    v.push(el("通った"));
    v.push(tick(c, 1500.0, 630.0));
    v.push(svg_text(1550.0, 664.0, "通った", &type_style("sm"), &tf(&p.text)));
    part(v)
}

fn m_11c_docs(c: &Ctx) -> Part {
    let p = c.p;
    let (y, w, h) = (170.0, 340.0, 420.0);
    let xs = [300.0, 700.0, 1100.0];
    let names = [("法令", "法令"), ("通達", "通達"), ("規程", "審査事務規程")];
    let mut v = Vec::new();
    for (i, (n, title)) in names.iter().enumerate() {
        v.push(el(&format!("枠 {n}")));
        v.push(doc_cover(c, xs[i], y, w, h, title, None, "sm", Some(3)));
    }
    for (i, (n, _)) in names.iter().enumerate() {
        v.push(el(&format!("蛍光ペン {n}")));
        v.push(highlighter(c, xs[i] + 34.0, doc_row_y(y, 3) - 14.0, w - 68.0, 28.0));
    }
    v.push(el("矢印"));
    v.push(arrow(470.0, 650.0, 1290.0, 650.0, &p.text, 3.0));
    v.push(el("根拠"));
    v.push(tag(c, 1310.0, 620.0, "根拠", "sm", &p.text).0);
    v.push(el("根拠を示して返す"));
    v.push(svg_text(1310.0, 740.0, "根拠を示して返す", &type_style("sm"), &tf(&p.text)));
    part(v)
}
