//! 02 の動きの計画 (design/motion/02.md) の部品。要素は el("名前") で分け、design/reveal/02/v02.toml で出す時刻と形を決める。
//! 上からの図・斜めの分解図の形は、svg.rs の 02 の部品 (bed_top・bed_exploded) もここの関数を使う (形を 1 つにそろえる)
#![allow(clippy::too_many_arguments, clippy::vec_init_then_push)]
use super::kit::*;
use crate::js::num;
use crate::scenes::Scene;
use crate::tokens::Palette;

pub const PARTS: &[Scene] = &[
    Scene { id: "m2-1-exploded", title: "ベッドの分解図を組む (暗い場面。02 場面 1)", make: m2_1_exploded },
    Scene { id: "m2-2-card", title: "前の動画の札 (写真の上に重ねる層。02 場面 2)", make: m2_2_card },
    Scene { id: "m2-2-top", title: "上から見た荷室とベッド (02 場面 2・3)", make: m2_2_top },
    Scene { id: "m2-4-material", title: "材料 3 つ (02 場面 4)", make: m2_4_material },
    Scene { id: "m2-5-top", title: "荷室の右側を測る (上から。02 場面 5 の前半)", make: m2_5_top },
    Scene { id: "m2-5-side", title: "台の高さとタイヤハウス (横から。02 場面 5 の後半)", make: m2_5_side },
    Scene { id: "m2-6-build", title: "組み方 3 段 (02 場面 6a・6b)", make: m2_6_build },
    Scene { id: "m2-7-cut", title: "コンパネの切り方 (02 場面 7)", make: m2_7_cut },
    Scene { id: "m2-11-joke", title: "写真の上の注釈「と、作り直す 1 回」(02 場面 11。2026-11-28)", make: m2_11_joke },
    Scene { id: "m2-8-load", title: "台を後ろのドアから入れる (上から。02 場面 8)", make: m2_8_load },
    Scene { id: "m2-8-dates", title: "検査の前とあと (上から。02 場面 8)", make: m2_8_dates },
    Scene { id: "m2-9-section", title: "寝たときの断面 (02 場面 9)", make: m2_9_section },
    Scene { id: "m2-10-cost", title: "材料費の表と費用の柱 (02 場面 10)", make: m2_10_cost },
    Scene { id: "m2-8-photo1", title: "完成の写真に台の縁の囲み (重ねる層。02 場面 8 の 08-01)", make: m2_8_photo1 },
    Scene { id: "m2-8-photo2", title: "段違いの写真に縁の線 (重ねる層。02 場面 8 の 08-04)", make: m2_8_photo2 },
    Scene { id: "m2-8-photo3", title: "1 月 17 日の写真に日付と継ぎ目 (重ねる層。02 場面 8 の 08-05)", make: m2_8_photo3 },
    Scene { id: "m2-8-photo4", title: "3 月 8 日の写真に日付と札 (重ねる層。02 場面 8 の 08-05。2026-11-29)", make: m2_8_photo4 },
    Scene { id: "m2-8-photo5", title: "完成の写真に 3 月 16 日と札 (重ねる層。02 場面 8 の 08-07。2026-11-29)", make: m2_8_photo5 },
    Scene { id: "m2-11-notes", title: "まとめの字・囲み・札 (完成の写真に重ねる層。02 場面 11)", make: m2_11_notes },
];

// ---- 小さな道具 ----------------------------------------------------------------

fn f1(x: f64) -> String {
    num((x * 10.0).round() / 10.0)
}

fn pts(p: &[(f64, f64)]) -> String {
    p.iter().map(|(x, y)| format!("{},{}", f1(*x), f1(*y))).collect::<Vec<_>>().join(" ")
}

fn polygon(p: &[(f64, f64)], fill: &str, stroke: &str, sw: f64, extra: &str) -> String {
    format!("<polygon points=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{extra}/>", pts(p), num(sw))
}

fn polyline(p: &[(f64, f64)], stroke: &str, sw: f64, extra: &str) -> String {
    format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{extra}/>", pts(p), num(sw))
}

/// 字 (size は "xs"・"sm"・"md"・"lg")
fn text(x: f64, y: f64, s: &str, size: &str, bold: bool, fill: &str, a: Anchor) -> String {
    let st = if bold { type_style(size).weight(Weight::Bold) } else { type_style(size) };
    svg_text(x, y, s, &st, &tf(fill).anchor(a))
}

/// 数のある字 (数字を等幅の枠に置く)
fn ntext(x: f64, y: f64, s: &str, size: &str, bold: bool, fill: &str, a: Anchor) -> String {
    let st = if bold { type_style(size).weight(Weight::Bold) } else { type_style(size) };
    svg_text(x, y, s, &st, &tf(fill).anchor(a).tabular())
}

fn opa(o: f64) -> String {
    format!(" opacity=\"{}\"", num(o))
}

/// 45° の斜線 (箱の中だけ)
fn hatch(x: f64, y: f64, w: f64, h: f64, step: f64, color: &str, sw: f64, o: f64) -> String {
    let mut v = Vec::new();
    let mut d = -h + step / 2.0;
    while d < w {
        let s0 = (-d).max(0.0);
        let s1 = h.min(w - d);
        if s1 > s0 {
            v.push(line(x + d + s0, y + h - s0, x + d + s1, y + h - s1, color, sw, &opa(o)));
        }
        d += step;
    }
    v.join("\n")
}

/// 点の網 (タイヤハウス)
fn dots(x: f64, y: f64, w: f64, h: f64, step: f64, color: &str) -> String {
    let mut v = Vec::new();
    let mut yy = y + step / 2.0;
    while yy < y + h {
        let mut xx = x + step / 2.0;
        while xx < x + w {
            v.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"2\" fill=\"{color}\"/>", f1(xx), f1(yy)));
            xx += step;
        }
        yy += step;
    }
    v.join("\n")
}

/// 破線の箱
fn dash_box(x: f64, y: f64, w: f64, h: f64, color: &str, sw: f64) -> String {
    rect(x, y, w, h, RectOpts { stroke: Some(color), sw: Some(sw), dash: Some("12 8"), ..Default::default() })
}

/// 囲み (callout の枠だけ。02 は全部字の色 3px)
fn callout_box(c: &Ctx, x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { stroke: Some(&c.p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() })
}

/// 横の寸法線 (値なしなら label は "")。1.5px・端は 20px の線
fn dim_h(c: &Ctx, color: &str, x1: f64, x2: f64, y: f64, label: &str) -> String {
    let sw = tokens().stroke.dimension;
    let mut v = vec![line(x1, y, x2, y, color, sw, ""), line(x1, y - 10.0, x1, y + 10.0, color, sw, ""), line(x2, y - 10.0, x2, y + 10.0, color, sw, "")];
    if !label.is_empty() {
        v.push(ntext((x1 + x2) / 2.0, y - 14.0, label, "xs", false, &c.p.text, Anchor::Middle));
    }
    v.join("\n")
}

/// 縦の寸法線 (線だけ)
fn dim_v_line(color: &str, x: f64, y1: f64, y2: f64) -> String {
    let sw = tokens().stroke.dimension;
    [line(x, y1, x, y2, color, sw, ""), line(x - 10.0, y1, x + 10.0, y1, color, sw, ""), line(x - 10.0, y2, x + 10.0, y2, color, sw, "")].join("\n")
}

/// 両端の矢印 (横か縦)
fn arrow2(color: &str, x1: f64, y1: f64, x2: f64, y2: f64) -> String {
    let (mx, my) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
    format!("{}\n{}", arrow(mx, my, x1, y1, color, 3.0), arrow(mx, my, x2, y2, color, 3.0))
}

/// 笑いどころの大きい一枚 (2026-11-29、持ち主「画面内で文字でちょろっと出してもわからん」)。
/// 画面の真ん中に、地の色の板と字の色の枠、xl の太字。行は上から。字幕 (下の帯) にかからない高さに置く。
/// on_photo なら写真の上 (暗い板に地の色の字)
fn gag_card(c: &Ctx, lines: &[&str], on_photo: bool) -> String {
    let p = c.p;
    // 短い一言 (4 字まで) は 1.5 倍 (144px) にして、図の上の札ではなくネタの一枚だと分かるように
    let short = lines.iter().all(|l| l.chars().count() <= 4);
    let base = type_style("xl").weight(Weight::Bold);
    let big = base.size * 1.5;
    let st = if short { base.size(big) } else { base };
    let lh = st.size * 1.35;
    let w = lines.iter().map(|l| measure(l, &st, false)).fold(0.0, f64::max) + 120.0;
    let h = lh * lines.len() as f64 + 80.0;
    let (x, y) = (960.0 - w / 2.0, 430.0 - h / 2.0);
    let dark = p.dark_scene.clone().unwrap_or_else(|| p.text.clone());
    let (plate, fg) = if on_photo { (dark.as_str(), p.bg.as_str()) } else { (p.bg.as_str(), p.text.as_str()) };
    let mut v = vec![
        rect(x, y, w, h, RectOpts { fill: Some(plate), opacity: Some(if on_photo { 0.85 } else { 0.97 }), rx: Some(6.0), ..Default::default() }),
        rect(x, y, w, h, RectOpts { stroke: Some(fg), sw: Some(3.0), rx: Some(6.0), ..Default::default() }),
    ];
    for (i, l) in lines.iter().enumerate() {
        v.push(svg_text(960.0, y + 40.0 + lh * (i as f64 + 0.78), l, &st, &tf(fg).anchor(Anchor::Middle)));
    }
    v.join("\n")
}

/// マットの灰 (薄い字の色 50%) の面と枠
fn mat_rect(p: &Palette, x: f64, y: f64, w: f64, h: f64) -> String {
    format!(
        "{}\n{}",
        rect(x, y, w, h, RectOpts { fill: Some(&p.text_muted), opacity: Some(0.5), rx: Some(2.0), ..Default::default() }),
        rect(x, y, w, h, RectOpts { stroke: Some(&p.text), sw: Some(1.5), rx: Some(2.0), ..Default::default() })
    )
}

// ---- 上から見た荷室 (前が右・上が車の左。mm は前の端から / 左の側面から) ---------------------

const BED_F: f64 = 1860.0;
const BED_M: f64 = 2810.0;
const BED_B: f64 = 3760.0;
const BED_L: f64 = 895.0;
const BED_R: f64 = 1695.0;
const ROW2_F: f64 = 1862.5;
const ROW2_B: f64 = 2317.5;
const CARGO_B: f64 = 4450.0;
const CAB_F: f64 = 700.0;
const IN_L: f64 = 100.0;
const IN_R: f64 = 1695.0;
const TIRE_F: f64 = 3400.0;
const TIRE_B: f64 = 4100.0;
const TIRE_L: f64 = 1480.0;
const MAT_F: f64 = 1880.0;
const MAT_B: f64 = 3730.0;

#[derive(Clone, Copy)]
struct Top {
    x0: f64,
    y0: f64,
    k: f64,
}

impl Top {
    fn len(self) -> f64 {
        4730.0 * self.k
    }
    fn wid(self) -> f64 {
        1795.0 * self.k
    }
    fn x(self, mm: f64) -> f64 {
        self.x0 + self.len() - mm * self.k
    }
    fn y(self, mm: f64) -> f64 {
        self.y0 + mm * self.k
    }
    /// 前の端から a〜b (a < b)・左から l〜r の箱 (x, y, w, h)
    fn bx(self, a: f64, b: f64, l: f64, r: f64) -> (f64, f64, f64, f64) {
        (self.x(b), self.y(l), (b - a) * self.k, (r - l) * self.k)
    }
    fn p(self, a: f64, l: f64) -> (f64, f64) {
        (self.x(a), self.y(l))
    }
}

fn top_outline(p: &Palette, t: Top) -> String {
    rect(t.x0, t.y0, t.len(), t.wid(), RectOpts { stroke: Some(&p.text), sw: Some(tokens().stroke.car_line), rx: Some(48.0 * t.k / 0.2), ..Default::default() })
}

fn top_front(p: &Palette, t: Top) -> String {
    let (x, y) = (t.x0 + t.len(), t.y0 + t.wid() / 2.0);
    format!("{}\n{}", arrow(x + 30.0, y, x + 100.0, y, &p.text_muted, 1.5), text(x + 65.0, y - 24.0, "前", "xs", false, &p.text_muted, Anchor::Middle))
}

fn seat(p: &Palette, t: Top, front: f64, left: f64, w_mm: f64, kept: bool) -> String {
    let (x, y, w, h) = t.bx(front, front + 455.0, left, left + w_mm);
    if kept {
        rect(x, y, w, h, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), ..Default::default() })
    } else {
        rect(x, y, w, h, RectOpts { stroke: Some(&p.text_muted), sw: Some(1.5), dash: Some("10 8"), ..Default::default() })
    }
}

/// 残した席 (前の 2 席と 2 列目の左)
fn seats_kept(p: &Palette, t: Top) -> String {
    [seat(p, t, 1150.0, 160.0, 510.0, true), seat(p, t, 1150.0, 1795.0 - 160.0 - 510.0, 510.0, true), seat(p, t, ROW2_F, 140.0, 475.0, true)].join("\n")
}

/// 外した 5 席の破線の影
fn seats_shadow(p: &Palette, t: Top) -> String {
    let mut v = Vec::new();
    for l in [660.0, 1180.0] {
        v.push(seat(p, t, ROW2_F, l, 475.0, false));
    }
    for l in [140.0, 660.0, 1180.0] {
        v.push(seat(p, t, 2900.0, l, 475.0, false));
    }
    v.join("\n")
}

fn floor_poly(t: Top, pts_mm: &[(f64, f64)]) -> Vec<(f64, f64)> {
    pts_mm.iter().map(|(a, l)| t.p(*a, *l)).collect()
}

/// 人の床 (前の席のあたりと、残した 2 列目の左の席)
fn floor_people(p: &Palette, t: Top, o: f64) -> String {
    let q = floor_poly(t, &[(CAB_F, IN_L), (ROW2_B, IN_L), (ROW2_B, 640.0), (ROW2_F, 640.0), (ROW2_F, IN_R), (CAB_F, IN_R)]);
    polygon(&q, &p.people, "none", 0.0, &opa(o))
}

/// 荷物の床 (2 列目から後ろ。残した席を除く)
fn floor_cargo(p: &Palette, t: Top, o: f64) -> String {
    let q = floor_poly(t, &[(ROW2_B, IN_L), (CARGO_B, IN_L), (CARGO_B, IN_R), (ROW2_F, IN_R), (ROW2_F, 640.0), (ROW2_B, 640.0)]);
    polygon(&q, &p.cargo, "none", 0.0, &opa(o))
}

/// 床の右側の細長い破線の枠
fn right_strip(p: &Palette, t: Top) -> String {
    let (x, y, w, h) = t.bx(ROW2_F, CARGO_B, BED_L, BED_R);
    dash_box(x, y, w, h, &p.text, 2.0)
}

/// 台 (斜線・天板の継ぎ目の細い線)
fn bed_hatched(p: &Palette, t: Top) -> String {
    let (x, y, w, h) = t.bx(BED_F, BED_B, BED_L, BED_R);
    [
        hatch(x, y, w, h, (14.0 * t.k / 0.2).max(5.0), &p.text, 1.5, 0.6),
        rect(x, y, w, h, RectOpts { stroke: Some(&p.text), sw: Some(if t.k < 0.1 { 1.5 } else { 3.0 }), ..Default::default() }),
        line(t.x(BED_M), y, t.x(BED_M), y + h, &p.text, 1.5, ""),
    ]
    .join("\n")
}

fn tirehouse(p: &Palette, t: Top) -> String {
    let (x, y, w, h) = t.bx(TIRE_F, TIRE_B, TIRE_L, IN_R);
    format!("{}\n{}", rect(x, y, w, h, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(1.5), ..Default::default() }), dots(x, y, w, h, 9.0, &p.text_muted))
}

fn partition_line(p: &Palette, t: Top) -> String {
    let y = t.y(655.0);
    line(t.x(ROW2_F + 600.0), y, t.x(ROW2_F - 100.0), y, &p.text, 3.0, " stroke-dasharray=\"8 6\"")
}

/// 上から見たマット (灰・5 面の折り目)
fn mat_top(p: &Palette, t: Top) -> String {
    let (x, y, w, h) = t.bx(MAT_F, MAT_B, BED_L + 10.0, BED_R - 10.0);
    let mut v = vec![mat_rect(p, x, y, w, h)];
    for i in 1..5 {
        let xx = x + w * i as f64 / 5.0;
        v.push(line(xx, y, xx, y + h, &p.text, 1.0, ""));
    }
    v.join("\n")
}

// ---- 斜めの分解図 (場面 1 と part-bed-exploded) ----------------------------------------

/// 板の形 (上の面の平行四辺形・前の面・右の面)。y は上の面の奥の辺
fn slab2d(x: f64, y: f64, w: f64, dh: f64, th: f64, sk: f64, fill: &str, stroke: &str, extra: &str) -> String {
    [
        polygon(&[(x + sk, y), (x + w + sk, y), (x + w, y + dh), (x, y + dh)], fill, stroke, 1.5, extra),
        polygon(&[(x, y + dh), (x + w, y + dh), (x + w, y + dh + th), (x, y + dh + th)], fill, stroke, 1.5, extra),
        polygon(&[(x + w, y + dh), (x + w + sk, y), (x + w + sk, y + th), (x + w, y + dh + th)], fill, stroke, 1.5, extra),
    ]
    .join("\n")
}

/// 分解図 (枠と脚・コンパネ 2 枚・マット・段の矢印)。ys = (マットの y, コンパネの y, 枠の y)
fn exploded(p: &Palette, x0: f64, w0: f64, ys: (f64, f64, f64), arrows: bool) -> Vec<String> {
    let (dh, sk) = (90.0, 80.0);
    let (ym, yp, yf) = ys;
    let mut v = vec![el("枠と脚")];
    // 脚 6 本 (奥 3 を先に描く)
    for u in [0.02, 0.5, 0.98] {
        let x = x0 + u * w0 + sk;
        v.push(line(x, yf + 2.0, x, yf + 104.0, &p.text, 5.0, ""));
    }
    for (u0, u1) in [(0.0, 0.494), (0.506, 1.0)] {
        // はしご形の枠 (前と後ろの 2 つを突き合わせ)
        v.push(line(x0 + u0 * w0 + sk, yf, x0 + u1 * w0 + sk, yf, &p.text, 3.0, ""));
        for u in [u0 + 0.012, (u0 + u1) / 2.0, u1 - 0.012] {
            v.push(line(x0 + u * w0 + sk, yf, x0 + u * w0, yf + dh, &p.text, 3.0, ""));
        }
        v.push(rect(x0 + u0 * w0, yf + dh, (u1 - u0) * w0, 14.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(1.5), rx: Some(0.0), ..Default::default() }));
    }
    for u in [0.02, 0.5, 0.98] {
        let x = x0 + u * w0;
        v.push(line(x, yf + dh + 14.0, x, yf + dh + 104.0, &p.text, 5.0, ""));
    }
    v.push(el("コンパネ"));
    v.push(slab2d(x0, yp, w0 * 0.495, dh, 12.0, sk, &p.cargo, &p.text, ""));
    v.push(slab2d(x0 + w0 * 0.495 + 6.0, yp, w0 * 0.505 - 6.0, dh, 12.0, sk, &p.cargo, &p.text, ""));
    v.push(el("マット"));
    v.push(slab2d(x0, ym, w0, dh, 30.0, sk, &p.text_muted, &p.text, &opa(0.75)));
    for i in 1..5 {
        let xx = x0 + w0 * i as f64 / 5.0;
        v.push(line(xx + sk, ym, xx, ym + dh, &p.text, 1.0, ""));
        v.push(line(xx, ym + dh, xx, ym + dh + 30.0, &p.text, 1.0, ""));
    }
    if arrows {
        v.push(el("段の矢印"));
        let cx = x0 + w0 / 2.0 + sk / 2.0;
        v.push(arrow(cx, ym + dh + 42.0, cx, yp - 12.0, &p.text_muted, 1.5));
        v.push(arrow(cx, yp + dh + 24.0, cx, yf - 12.0, &p.text_muted, 1.5));
    }
    v
}

/// part-bed-exploded (02 の絵 4。§6 の 3・4 で直した形: 脚 6 本・枠は前後 2 つ・マットは灰・右の札なし)
pub(crate) fn bed_exploded_static(c: &Ctx) -> Part {
    part(exploded(c.p, 420.0, 760.0, (170.0, 360.0, 560.0), true))
}

/// 場面 1: 暗い場面 (地は暗い場面の色・線と字は地の色) で分解図を組み、見出し・材料・費用・日数を足す
fn m2_1_exploded(c: &Ctx) -> Part {
    let d = crate::tokens::dark_variant(c.p);
    let p = &d;
    let bg = c.p.dark_scene.clone().unwrap_or_else(|| c.p.text.clone());
    let mut v = vec![format!("<rect width=\"1920\" height=\"1080\" fill=\"{bg}\"/>")];
    // 組んだときの y: 枠 560・コンパネ 548・マット 518 (分けて置くのは 340・150。寄るのは 208・368)
    v.extend(exploded(p, 640.0, 640.0, (150.0, 340.0, 560.0), true));
    v.push(el("見出し"));
    v.push(text(120.0, 190.0, "1ナンバーのまま", "lg", true, &p.text, Anchor::Start));
    v.push(el("札 胴縁"));
    v.push(text(560.0, 724.0, "胴縁", "sm", false, &p.text, Anchor::End));
    v.push(line(572.0, 714.0, 646.0, 714.0, &p.text, 1.5, ""));
    v.push(el("札 コンパネ"));
    v.push(text(560.0, 600.0, "コンパネ", "sm", false, &p.text, Anchor::End));
    v.push(line(572.0, 590.0, 646.0, 644.0, &p.text, 1.5, ""));
    v.push(el("材料費"));
    v.push(text(1440.0, 300.0, "材料費", "sm", false, &p.text_muted, Anchor::Start));
    v.push(el("約 8,400 円"));
    v.push(ntext(1440.0, 380.0, "約 8,400 円", "lg", true, &p.text, Anchor::Start));
    v.push(text(1440.0, 425.0, "今の値段の目安", "xs", false, &p.text_muted, Anchor::Start));
    v.push(el("作業 丸 1 日"));
    v.push(ntext(1440.0, 520.0, "作業 丸 1 日", "md", false, &p.text, Anchor::Start));
    part(v)
}

/// 場面 2: 写真 (163248-rear) の上に重ねる層。右上の 01 の札 (サムネイルは 35%)・上に「デリカ D:5」・下に「3 人乗りの 1 ナンバー」
fn m2_2_card(c: &Ctx) -> Part {
    let p = c.p;
    let (x, y, w, h) = (1420.0, 190.0, 360.0, 203.0);
    let mut v = vec![el("札")];
    v.push(rect(x, y, w, h, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(2.0), rx: Some(4.0), ..Default::default() }));
    v.push(format!("<g opacity=\"0.35\">\n{}\n</g>", crate::svg::delica_side(c, x + 70.0, y + 170.0, 0.05)));
    v.push(text(x + 20.0, y + 44.0, "前の動画 (01)", "xs", false, &p.text, Anchor::Start));
    v.push(el("デリカ D:5"));
    v.push(text(x, y - 24.0, "デリカ D:5", "sm", true, &p.bg, Anchor::Start));
    v.push(el("3 人乗りの 1 ナンバー"));
    v.push(ntext(x, y + h + 48.0, "3 人乗りの 1 ナンバー", "sm", false, &p.bg, Anchor::Start));
    part(v)
}

const T23: Top = Top { x0: 300.0, y0: 230.0, k: 0.26 };

/// 場面 2・3: 上から見た荷室 (席が外れ・床の色・右側の枠・台・囲み・凡例・仕切り)
fn m2_2_top(c: &Ctx) -> Part {
    let p = c.p;
    let t = T23;
    let mut v = vec![top_outline(p, t), top_front(p, t)];
    v.push(el("荷室の色"));
    v.push(floor_cargo(p, t, 0.45));
    v.push(el("人の床"));
    v.push(floor_people(p, t, 0.8));
    v.push(el("荷物の床"));
    v.push(floor_cargo(p, t, 0.8));
    v.push(el("席"));
    v.push(seats_kept(p, t));
    v.push(seats_shadow(p, t));
    v.push(el("3列目の席"));
    for l in [140.0, 660.0, 1180.0] {
        v.push(seat(p, t, 2900.0, l, 475.0, true));
    }
    v.push(el("2列目 右の席"));
    for l in [660.0, 1180.0] {
        v.push(seat(p, t, ROW2_F, l, 475.0, true));
    }
    v.push(el("右側の枠"));
    v.push(right_strip(p, t));
    v.push(el("台"));
    v.push(bed_hatched(p, t));
    v.push(el("ベッド (台)"));
    v.push(text(t.x(BED_M), t.y(1480.0) + 12.0, "ベッド (台)", "sm", true, &p.text, Anchor::Middle));
    let pad = 12.0;
    v.push(el("囲み 2列目の右"));
    let (x, y, w, h) = t.bx(ROW2_F, ROW2_B, 660.0, 1655.0);
    v.push(callout_box(c, x - pad, y - pad, w + pad * 2.0, h + pad * 2.0));
    v.push(el("後ろへの矢印"));
    v.push(arrow(t.x(2150.0), t.y(1060.0), t.x(3650.0), t.y(1060.0), &p.text, 3.0));
    v.push(el("空き"));
    let ya = t.y(1295.0);
    v.push(dim_h(c, &p.text_muted, t.x(CARGO_B), t.x(BED_B), ya, ""));
    v.push(text((t.x(CARGO_B) + t.x(BED_B)) / 2.0, ya - 16.0, "空き", "xs", false, &p.text_muted, Anchor::Middle));
    v.push(el("左の枠"));
    let (x, y, w, h) = t.bx(ROW2_B + 40.0, CARGO_B, IN_L + 40.0, 615.0);
    v.push(dash_box(x, y, w, h, &p.text, 2.0));
    v.push(el("台なし"));
    v.push(text(x + w / 2.0, y + h / 2.0 + 10.0, "台なし", "xs", false, &p.text_muted, Anchor::Middle));
    v.push(el("仕切り"));
    v.push(partition_line(p, t));
    v.push(el("そのまま"));
    v.push(text(t.x(ROW2_F - 100.0) + 4.0, t.y(655.0) + 32.0, "そのまま", "xs", false, &p.text, Anchor::Start));
    let lx = 1590.0;
    v.push(el("凡例 荷物の床"));
    v.push(rect(lx, 222.0, 36.0, 36.0, RectOpts { fill: Some(&p.cargo), ..Default::default() }));
    v.push(text(lx + 52.0, 252.0, "荷物の床", "sm", false, &p.text, Anchor::Start));
    v.push(el("凡例 人の床"));
    v.push(rect(lx, 282.0, 36.0, 36.0, RectOpts { fill: Some(&p.people), ..Default::default() }));
    v.push(text(lx + 52.0, 312.0, "人の床", "sm", false, &p.text, Anchor::Start));
    v.push(el("固定しない"));
    v.push(text(t.x(BED_M), t.y0 + t.wid() + 56.0, "固定しない (載せるだけ)", "sm", false, &p.text, Anchor::Middle));
    part(v)
}

/// part-bed-top (02 の絵 7。§6 の 6 で直した形: 床の色・右側・台は斜線・仕切り・タイヤハウス・「台なし」・「固定しない」は台の横)
pub(crate) fn bed_top_static(c: &Ctx) -> Part {
    let p = c.p;
    let t = Top { x0: 400.0, y0: 300.0, k: 0.2 };
    let (x, y, w, h) = t.bx(ROW2_B + 40.0, CARGO_B, IN_L + 40.0, 615.0);
    part(vec![
        top_outline(p, t),
        top_front(p, t),
        floor_people(p, t, 0.8),
        floor_cargo(p, t, 0.8),
        seats_kept(p, t),
        seats_shadow(p, t),
        tirehouse(p, t),
        bed_hatched(p, t),
        text(t.x(BED_M), t.y(1480.0) + 12.0, "ベッド (台)", "sm", true, &p.text, Anchor::Middle),
        dash_box(x, y, w, h, &p.text, 2.0),
        text(x + w / 2.0, y + h / 2.0 + 10.0, "台なし", "xs", false, &p.text_muted, Anchor::Middle),
        partition_line(p, t),
        text(t.x(BED_M), t.y0 + t.wid() + 56.0, "固定しない (載せるだけ)", "sm", false, &p.text, Anchor::Middle),
    ])
}

/// 場面 4: 材料 3 つ (35% の影 → 100% の層・寸法・JAS・IKEA・5 面に広がるマット)
fn m2_4_material(c: &Ctx) -> Part {
    let p = c.p;
    let (dx, dy) = (170.0, 300.0); // 胴縁の断面 (5px/mm)
    let (px, py, pw, ph) = (620.0, 300.0, 546.0, 273.0); // コンパネ (0.3px/mm)
    let (mx, my, fw, mh) = (1250.0, 340.0, 104.0, 160.0); // マット
    let wood = |x: f64, y: f64, w: f64, h: f64, rx: f64| rect(x, y, w, h, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(3.0), rx: Some(rx), ..Default::default() });
    let folded = || {
        let mut s = vec![mat_rect(p, mx, my, fw, mh)];
        for i in 1..4 {
            let yy = my + 8.0 * i as f64;
            s.push(line(mx + 6.0, yy, mx + fw - 6.0, yy, &p.text, 1.0, ""));
        }
        s.join("\n")
    };
    let shadow = |inner: String| format!("<g opacity=\"0.35\">\n{inner}\n</g>");
    let mut v = Vec::new();
    v.push(el("影 胴縁"));
    v.push(shadow(wood(dx, dy, 150.0, 200.0, 18.0)));
    v.push(el("影 コンパネ"));
    v.push(shadow(wood(px, py, pw, ph, 2.0)));
    v.push(el("影 マット"));
    v.push(shadow(folded()));
    v.push(el("胴縁"));
    v.push(wood(dx, dy, 150.0, 200.0, 18.0));
    v.push(text(dx - 20.0, 560.0, "胴縁 (角を落とす)", "sm", false, &p.text, Anchor::Start));
    v.push(el("四角い角"));
    v.push(rect(dx, dy, 150.0, 200.0, RectOpts { stroke: Some(&p.text_muted), sw: Some(2.0), rx: Some(0.0), dash: Some("8 6"), ..Default::default() }));
    v.push(el("寸法 30"));
    v.push(dim_h(c, &p.text, dx, dx + 150.0, dy - 30.0, "30"));
    v.push(el("寸法 40"));
    v.push(dim_v_line(&p.text, dx + 190.0, dy, dy + 200.0));
    v.push(ntext(dx + 206.0, dy + 110.0, "40", "xs", false, &p.text, Anchor::Start));
    v.push(el("丸い角の囲み"));
    v.push(rect(dx - 26.0, dy - 26.0, 80.0, 80.0, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(40.0), ..Default::default() }));
    v.push(el("傷つけにくい"));
    v.push(text(dx, 610.0, "手や内装を傷つけにくい", "xs", false, &p.text, Anchor::Start));
    v.push(el("コンパネ"));
    v.push(wood(px, py, pw, ph, 2.0));
    v.push(text(px + pw / 2.0, 640.0, "コンパネを 1 枚", "sm", false, &p.text, Anchor::Middle));
    v.push(el("JAS"));
    v.push(rect(px + pw / 2.0 - 56.0, py + ph / 2.0 - 34.0, 112.0, 60.0, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(14.0), ..Default::default() }));
    v.push(text(px + pw / 2.0, py + ph / 2.0 + 10.0, "JAS", "sm", true, &p.text, Anchor::Middle));
    v.push(el("3×6"));
    v.push(ntext(px + 20.0, py + 50.0, "3×6", "sm", true, &p.text, Anchor::Start));
    v.push(el("約 90cm"));
    v.push(dim_v_line(&p.text, px - 30.0, py, py + ph));
    v.push(ntext(px - 46.0, py + ph / 2.0 + 10.0, "約 90cm", "xs", false, &p.text, Anchor::End));
    v.push(el("約 180cm"));
    v.push(dim_h(c, &p.text, px, px + pw, py - 30.0, "約 180cm"));
    v.push(el("マット"));
    v.push(folded());
    v.push(el("IKEA"));
    v.push(text(mx + fw / 2.0, 560.0, "IKEA", "sm", true, &p.text, Anchor::Middle));
    for i in 0..5 {
        v.push(el(&format!("マット 面{}", i + 1)));
        v.push(mat_rect(p, mx + i as f64 * fw, my, fw, mh));
    }
    v.push(el("木の 2 つの囲み"));
    v.push(callout_box(c, 130.0, 220.0, 1066.0, 450.0));
    v.push(el("ホームセンターで買える"));
    v.push(text(663.0, 730.0, "ホームセンターで買える", "sm", false, &p.text, Anchor::Middle));
    part(v)
}

/// 場面 5 前半: 上から見た荷室で、右側の枠・長さと幅の矢印・タイヤハウス・寸法・マット
fn m2_5_top(c: &Ctx) -> Part {
    let p = c.p;
    let t = T23;
    let mut v = vec![top_outline(p, t), top_front(p, t), seats_kept(p, t), seats_shadow(p, t)];
    let (yl, xw) = (t.y(1000.0), t.x(2450.0));
    v.push(el("右側の枠"));
    v.push(right_strip(p, t));
    v.push(el("タイヤハウス"));
    v.push(tirehouse(p, t));
    v.push(el("マット"));
    v.push(mat_top(p, t));
    v.push(el("長さの矢印"));
    v.push(arrow2(&p.text, t.x(MAT_B), yl, t.x(MAT_F), yl));
    v.push(el("幅の矢印"));
    v.push(arrow2(&p.text, xw, t.y(BED_L), xw, t.y(BED_R)));
    v.push(el("幅の寸法線"));
    v.push(dim_v_line(&p.text, xw, t.y(BED_L), t.y(BED_R)));
    v.push(el("約 80cm"));
    v.push(ntext(xw + 16.0, t.y(1400.0), "約 80cm", "xs", false, &p.text, Anchor::Start));
    v.push(text(xw + 16.0, t.y(1400.0) + 36.0, "写真からの目安", "xs", false, &p.text_muted, Anchor::Start));
    v.push(el("長さの寸法"));
    v.push(dim_h(c, &p.text, t.x(MAT_B), t.x(MAT_F), yl, "約 185cm"));
    part(v)
}

/// 場面 5 後半: 上からの図 (1 つの要素。縮んで左下に寄る) と、横からの台・高さ・ペール缶・タイヤハウス
fn m2_5_side(c: &Ctx) -> Part {
    let p = c.p;
    let t = T23;
    let (yl, xw) = (t.y(1000.0), t.x(2450.0));
    let mut v = vec![el("見取り図")];
    v.push(top_outline(p, t));
    v.push(seats_kept(p, t));
    v.push(seats_shadow(p, t));
    v.push(right_strip(p, t));
    v.push(tirehouse(p, t));
    v.push(mat_top(p, t));
    v.push(dim_v_line(&p.text, xw, t.y(BED_L), t.y(BED_R)));
    v.push(ntext(xw + 16.0, t.y(1400.0), "約 80cm", "xs", false, &p.text, Anchor::Start));
    v.push(dim_h(c, &p.text, t.x(MAT_B), t.x(MAT_F), yl, "約 185cm"));
    // 横からの図 (前が左・後ろが右。0.42px/mm)
    let k = 0.42;
    let (x0, floor) = (820.0, 640.0);
    let top = floor - 400.0 * k;
    v.push(el("床と台"));
    v.push(line(x0 - 40.0, floor, 1800.0, floor, &p.text, 3.0, ""));
    v.push(rect(x0, top - 18.0, 1900.0 * k, 18.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(1.5), rx: Some(0.0), ..Default::default() }));
    for mm in [40.0, 900.0, 1700.0] {
        v.push(rect(x0 + mm * k, top, 10.0, 400.0 * k, RectOpts { fill: Some(&p.text), rx: Some(0.0), ..Default::default() }));
    }
    v.push(el("高さの寸法線"));
    v.push(dim_v_line(&p.text, x0 - 40.0, top, floor));
    v.push(el("約 40cm"));
    v.push(ntext(x0 - 56.0, (top + floor) / 2.0 + 10.0, "約 40cm", "xs", false, &p.text, Anchor::End));
    v.push(el("ペール缶"));
    let (cx, cw, ch) = (x0 + 300.0 * k, 300.0 * k, 350.0 * k);
    v.push(rect(cx, floor - ch, cw, ch, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), ..Default::default() }));
    v.push(ntext(cx + cw / 2.0, floor - ch / 2.0 + 10.0, "20L", "xs", false, &p.text, Anchor::Middle));
    v.push(el("すき間"));
    v.push(line(cx + cw / 2.0, top + 2.0, cx + cw / 2.0, floor - ch - 2.0, &p.text, 2.0, " stroke-dasharray=\"4 4\""));
    v.push(el("タイヤハウス"));
    let (a, b) = (x0 + 1600.0 * k, x0 + 2300.0 * k);
    let r = (b - a) / 2.0;
    v.push(format!("<path d=\"M{},{} A{} {} 0 0 1 {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\"/>", f1(a), f1(floor), f1(r), f1(r), f1(b), f1(floor), p.text_muted));
    v.push(text((a + b) / 2.0, floor + 44.0, "タイヤハウス", "xs", false, &p.text_muted, Anchor::Middle));
    v.push(el("囲み 前半分"));
    v.push(callout_box(c, a - 12.0, top - 30.0, x0 + 1900.0 * k - a + 24.0, floor - top + 42.0));
    part(v)
}

// ---- 場面 6a・6b・7 の斜めの図 (組み上がっていく形) -------------------------------------

const BX: f64 = 560.0;
const BL: f64 = 840.0;
const BY: f64 = 380.0;
const BDH: f64 = 110.0;
const BDX: f64 = 100.0;
const LEG: f64 = 130.0;

/// 斜めの図の点 (u = 長さの割合・前が左、v = 奥行きの割合・0 が手前、z = 枠の上の面からの高さ px)
fn q(u: f64, v: f64, z: f64) -> (f64, f64) {
    (BX + u * BL + v * BDX, BY + BDH - v * BDH - z)
}

/// 箱 (u0〜u1・v0〜v1・下の高さ z・厚み th)。上・前・右の面
fn slab(u0: f64, u1: f64, v0: f64, v1: f64, z: f64, th: f64, fill: &str, stroke: &str, extra: &str) -> String {
    let zt = z + th;
    [
        polygon(&[q(u0, v1, zt), q(u1, v1, zt), q(u1, v0, zt), q(u0, v0, zt)], fill, stroke, 1.5, extra),
        polygon(&[q(u0, v0, zt), q(u1, v0, zt), q(u1, v0, z), q(u0, v0, z)], fill, stroke, 1.5, extra),
        polygon(&[q(u1, v0, zt), q(u1, v1, zt), q(u1, v1, z), q(u1, v0, z)], fill, stroke, 1.5, extra),
    ]
    .join("\n")
}

const RUNGS: [f64; 6] = [0.012, 0.25, 0.482, 0.518, 0.75, 0.988];

/// コンパネ 2 枚 (突き合わせた形)。apart なら後ろの板を右へ 8px 離す
fn panels(p: &Palette, apart: bool) -> (String, String) {
    let front = slab(0.0, 0.497, 0.0, 1.0, 0.0, 12.0, &p.cargo, &p.text, "");
    let back = slab(0.497, 1.0, 0.0, 1.0, 0.0, 12.0, &p.cargo, &p.text, "");
    (front, if apart { format!("<g transform=\"translate(8 0)\">\n{back}\n</g>") } else { back })
}

fn seam(p: &Palette) -> String {
    let (a, b, f) = (q(0.497, 0.0, 12.0), q(0.497, 1.0, 12.0), q(0.497, 0.0, 0.0));
    format!("{}\n{}", line(a.0, a.1, b.0, b.1, &p.text, 2.0, ""), line(a.0, a.1, f.0, f.1, &p.text, 2.0, ""))
}

/// 場面 6a・6b: 手順の 3 行・枠・横の材・脚・ビス・小さな図・コンパネ・たわみ・マット・塗装なし・台の下
fn m2_6_build(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = Vec::new();
    // 手順の 3 行 (35% の影と 100% の層)
    let rows = [("①", "骨組み"), ("②", "床板"), ("③", "マット")];
    let ry = |i: usize| 330.0 + i as f64 * 80.0;
    for (i, (n, s)) in rows.iter().enumerate() {
        v.push(el(&format!("影 {n}")));
        v.push(format!("<g opacity=\"0.35\">\n{}\n{}\n</g>", text(120.0, ry(i), n, "md", true, &p.text, Anchor::Start), text(180.0, ry(i), s, "md", false, &p.text, Anchor::Start)));
    }
    for (i, (n, s)) in rows.iter().enumerate() {
        v.push(el(&format!("{n} {s}")));
        v.push(text(120.0, ry(i), n, "md", true, &p.emphasis, Anchor::Start));
        v.push(text(180.0, ry(i), s, "md", false, &p.text, Anchor::Start));
    }
    v.push(el("手順の囲み"));
    v.push(callout_box(c, 104.0, ry(0) - 50.0, 290.0, 68.0));
    let fl = BY + BDH + 14.0 + LEG;
    // 奥の脚 (枠より先に描く)
    for (i, u) in [0.02, 0.5, 0.98].iter().enumerate() {
        v.push(el(&format!("脚 奥{}", i + 1)));
        let (x, y) = q(*u, 0.94, -14.0);
        v.push(rect(x - 4.0, y, 8.0, LEG, RectOpts { fill: Some(&p.text), rx: Some(0.0), ..Default::default() }));
    }
    let wood = |u0: f64, u1: f64, v0: f64, v1: f64| slab(u0, u1, v0, v1, -14.0, 14.0, &p.cargo, &p.text, "");
    v.push(el("桁 前の枠"));
    v.push(wood(0.0, 0.494, 0.88, 1.0));
    v.push(wood(0.0, 0.494, 0.0, 0.12));
    v.push(el("桁 後ろの枠"));
    v.push(wood(0.506, 1.0, 0.88, 1.0));
    v.push(wood(0.506, 1.0, 0.0, 0.12));
    for (i, u) in RUNGS.iter().enumerate() {
        v.push(el(&format!("横の材 {}", i + 1)));
        v.push(wood(u - 0.012, u + 0.012, 0.12, 0.88));
    }
    v.push(el("はしご形の枠"));
    v.push(text(BX, fl + 50.0, "はしご形の枠", "sm", false, &p.text, Anchor::Start));
    for (i, u) in [0.02, 0.5, 0.98].iter().enumerate() {
        v.push(el(&format!("脚 前{}", i + 1)));
        let (x, y) = q(*u, 0.06, -14.0);
        v.push(rect(x - 4.0, y, 8.0, LEG, RectOpts { fill: Some(&p.text), rx: Some(0.0), ..Default::default() }));
    }
    v.push(el("脚 6 本ほど"));
    v.push(ntext(BX + BL + 30.0, fl - 20.0, "脚 6 本ほど", "sm", false, &p.text, Anchor::Start));
    v.push(el("ビス"));
    for u in RUNGS {
        for vv in [0.06, 0.94] {
            let (x, y) = q(u, vv, 0.0);
            v.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"5\" fill=\"{}\"/>", f1(x), f1(y), p.emphasis));
        }
    }
    // 小さな図 (上から見た後ろの端。左が後ろ・下が車の右)
    v.push(el("小さな図"));
    let (ix, iy) = (1540.0, 250.0);
    v.push(rect(ix, iy, 260.0, 200.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text_muted), sw: Some(1.5), ..Default::default() }));
    v.push(line(ix + 10.0, iy + 160.0, ix + 250.0, iy + 160.0, &p.text_muted, 2.0, ""));
    v.push(rect(ix + 30.0, iy + 124.0, 110.0, 36.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(1.5), rx: Some(0.0), ..Default::default() }));
    v.push(dots(ix + 30.0, iy + 124.0, 110.0, 36.0, 9.0, &p.text_muted));
    v.push(rect(ix + 85.0, iy + 50.0, 165.0, 110.0, RectOpts { stroke: Some(&p.text), sw: Some(2.0), rx: Some(0.0), ..Default::default() }));
    v.push(rect(ix + 94.0, iy + 58.0, 12.0, 12.0, RectOpts { fill: Some(&p.text), rx: Some(0.0), ..Default::default() }));
    v.push(text(ix + 130.0, iy + 192.0, "タイヤハウス", "xs", false, &p.text_muted, Anchor::Middle));
    v.push(el("小さな図 脚"));
    v.push(rect(ix + 94.0, iy + 136.0, 12.0, 12.0, RectOpts { fill: Some(&p.text), rx: Some(0.0), ..Default::default() }));
    // コンパネ
    let (front, back) = panels(p, true);
    v.push(el("コンパネ 前"));
    v.push(front);
    v.push(el("コンパネ 後ろ"));
    v.push(back);
    v.push(el("継ぎ目"));
    v.push(seam(p));
    v.push(el("たわみ"));
    let sag: Vec<(f64, f64)> = (0..=10)
        .map(|i| {
            let s = i as f64 / 10.0;
            let (x, y) = q(0.518 + (0.75 - 0.518) * s, 0.0, 0.0);
            (x, y + 18.0 * (std::f64::consts::PI * s).sin())
        })
        .collect();
    v.push(polyline(&sag, &p.text, 2.0, " stroke-dasharray=\"8 6\""));
    v.push(el("間の括弧"));
    v.push(dim_h(c, &p.text, q(0.518, 0.0, 0.0).0, q(0.75, 0.0, 0.0).0, BY + BDH + 40.0, ""));
    v.push(el("コンパネ 戻し"));
    let (f2, b2) = panels(p, false);
    v.push(f2);
    v.push(b2);
    v.push(seam(p));
    v.push(el("マット たたみ"));
    v.push(slab(0.0, 0.2, 0.0, 1.0, 12.0, 40.0, &p.text_muted, &p.text, &opa(0.75)));
    for i in 0..5 {
        v.push(el(&format!("マット 面{}", i + 1)));
        let u0 = i as f64 * 0.2;
        v.push(slab(u0, u0 + 0.2, 0.0, 1.0, 12.0, 10.0, &p.text_muted, &p.text, &opa(0.75)));
    }
    v.push(el("台の下"));
    v.push(rect(BX, BY + BDH + 14.0, BL, LEG, RectOpts { fill: Some(&p.cargo), opacity: Some(0.45), rx: Some(0.0), ..Default::default() }));
    v.push(el("塗装なし"));
    let lx = BX + 0.4 * BL;
    v.push(line(lx, BY + BDH + 8.0, lx, 680.0, &p.text, 1.5, ""));
    v.push(text(lx + 12.0, 708.0, "塗装なし", "sm", false, &p.text, Anchor::Start));
    v.push(el("ペール缶"));
    let px = BX + 0.62 * BL;
    v.push(rect(px, fl - 100.0, 76.0, 100.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), ..Default::default() }));
    v.push(rect(px, fl - 106.0, 76.0, 14.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), rx: Some(7.0), ..Default::default() }));
    v.push(text(px + 38.0, fl + 44.0, "荷物置き", "xs", false, &p.text, Anchor::Middle));
    part(v)
}

/// 場面 7: 斜めの 2 枚 → 長方形の 1 枚 (3×6)・前後に切る・幅を切る・ジグソー・図面の枠
fn m2_7_cut(c: &Ctx) -> Part {
    let p = c.p;
    let (x, y, k) = (500.0, 240.0, 0.45);
    let (w, h) = (1820.0 * k, 910.0 * k);
    let mx = x + w / 2.0;
    let cut_y = y + 800.0 * k;
    let mut v = vec![el("斜めの 2 枚")];
    let (f, b) = panels(p, false);
    v.push(f);
    v.push(b);
    v.push(seam(p));
    let half = |x0: f64, x1: f64, open_x: f64, closed_x: f64| {
        format!(
            "{}\n{}",
            rect(x0, y, x1 - x0, h, RectOpts { fill: Some(&p.cargo), rx: Some(0.0), ..Default::default() }),
            polyline(&[(open_x, y), (closed_x, y), (closed_x, y + h), (open_x, y + h)], &p.text, 3.0, "")
        )
    };
    v.push(el("前の板"));
    v.push(half(x, mx, mx, x));
    v.push(el("後ろの板"));
    v.push(half(mx, x + w, mx, x + w));
    v.push(el("切り落とし帯"));
    v.push(rect(x, cut_y, w, y + h - cut_y, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(2.0), rx: Some(0.0), ..Default::default() }));
    v.push(el("元の幅"));
    v.push(ntext(x + w + 40.0, y + h, "元の幅 約 90cm", "xs", false, &p.text_muted, Anchor::Start));
    v.push(el("長さを切る線"));
    v.push(line(mx, y - 20.0, mx, y + h + 20.0, &p.text, 2.0, " stroke-dasharray=\"14 10\""));
    v.push(el("字 前"));
    v.push(text((x + mx) / 2.0, y + 180.0, "前", "md", true, &p.text, Anchor::Middle));
    v.push(el("字 後ろ"));
    v.push(text((mx + x + w) / 2.0, y + 180.0, "後ろ", "md", true, &p.text, Anchor::Middle));
    v.push(el("2 枚で 約 180cm"));
    v.push(dim_h(c, &p.text, x, x + w, y - 44.0, ""));
    v.push(ntext(x + w / 4.0, y - 58.0, "2 枚で 約 180cm", "xs", false, &p.text, Anchor::Middle));
    v.push(el("幅を切る線"));
    v.push(line(x - 20.0, cut_y, x + w + 20.0, cut_y, &p.text, 2.0, " stroke-dasharray=\"14 10\""));
    v.push(el("約 80cm"));
    v.push(dim_v_line(&p.text, x + w + 40.0, y, cut_y));
    v.push(ntext(x + w + 56.0, y + 170.0, "約 80cm", "xs", false, &p.text, Anchor::Start));
    v.push(text(x + w + 56.0, y + 206.0, "目安", "xs", false, &p.text_muted, Anchor::Start));
    v.push(el("ジグソー"));
    v.push(rect(mx - 18.0, y - 84.0, 36.0, 20.0, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(6.0), ..Default::default() }));
    v.push(rect(mx - 40.0, y - 64.0, 80.0, 34.0, RectOpts { fill: Some(&p.text), rx: Some(8.0), ..Default::default() }));
    v.push(line(mx, y - 30.0, mx, y + 2.0, &p.text, 3.0, ""));
    v.push(el("図面の枠"));
    let (l, r, tp, bt, s) = (440.0, 1540.0, 150.0, 700.0, 40.0);
    for (cx, cy, dx, dy) in [(l, tp, 1.0, 1.0), (r, tp, -1.0, 1.0), (l, bt, 1.0, -1.0), (r, bt, -1.0, -1.0)] {
        v.push(polyline(&[(cx + dx * s, cy), (cx, cy), (cx, cy + dy * s)], &p.text, 2.0, ""));
    }
    v.push(el("切り落とし"));
    v.push(text(x + 20.0, cut_y + 46.0, "切り落とし", "xs", false, &p.text, Anchor::Start));
    part(v)
}

// ---- 場面 8 の上からの図 (床の色分けは描かない) ---------------------------------------

const T8: Top = Top { x0: 760.0, y0: 260.0, k: 0.2 };

fn load_base(p: &Palette) -> Vec<String> {
    let t = T8;
    let (x, y, w, h) = (t.x0 - 120.0, t.y0 + 30.0, 120.0, t.wid() - 60.0);
    vec![
        top_outline(p, t),
        top_front(p, t),
        seats_kept(p, t),
        seats_shadow(p, t),
        partition_line(p, t),
        tirehouse(p, t),
        rect(x, y, w, h, RectOpts { stroke: Some(&p.text_muted), sw: Some(1.5), dash: Some("6 6"), ..Default::default() }),
        text(x + w / 2.0, t.y0 + t.wid() + 40.0, "後ろのドア", "xs", false, &p.text_muted, Anchor::Middle),
    ]
}

/// 台 (塗り・斜線・番号)
fn dai(p: &Palette, x: f64, no: &str) -> String {
    let (y, w, h) = (T8.y(BED_L), 950.0 * T8.k, 800.0 * T8.k);
    [
        rect(x, y, w, h, RectOpts { fill: Some(&p.cargo), rx: Some(0.0), ..Default::default() }),
        hatch(x, y, w, h, 14.0, &p.text, 1.5, 0.5),
        rect(x, y, w, h, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(0.0), ..Default::default() }),
        text(x + w / 2.0, y + h / 2.0 + 12.0, no, "md", true, &p.text, Anchor::Middle),
    ]
    .join("\n")
}

fn dai_shadow(p: &Palette, x: f64) -> String {
    let (y, w, h) = (T8.y(BED_L), 950.0 * T8.k, 800.0 * T8.k);
    rect(x, y, w, h, RectOpts { stroke: Some(&p.text_muted), sw: Some(1.5), rx: Some(0.0), dash: Some("10 8"), ..Default::default() })
}

/// 場面 8: 台 2 つを後ろのドアから入れる (台①は x 500 → 830 → 1144、台②は 280 → 954)
fn m2_8_load(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = load_base(p);
    let y = T8.y(BED_L);
    v.push(el("台①"));
    v.push(dai(p, 500.0, "①"));
    v.push(el("台②"));
    v.push(dai(p, 280.0, "②"));
    v.push(el("囲み 台①"));
    v.push(callout_box(c, 490.0, y - 10.0, 210.0, 180.0));
    v.push(el("囲み 継ぎ目"));
    v.push(callout_box(c, T8.x(BED_M) - 10.0, y - 10.0, 20.0, 180.0));
    part(v)
}

/// 場面 8: 検査の前 (台が無い) とあと (戻った)・すぐに下ろせる
fn m2_8_dates(c: &Ctx) -> Part {
    let p = c.p;
    let (xf, xb) = (T8.x(BED_M), T8.x(BED_B));
    let mut v = load_base(p);
    v.push(dai_shadow(p, xf));
    v.push(dai_shadow(p, xb));
    v.push(el("台① 塗り"));
    v.push(dai(p, xf, "①"));
    v.push(el("台② 塗り"));
    v.push(dai(p, xb, "②"));
    v.push(el("3/8 検査の前"));
    v.push(ntext(T8.x0, 220.0, "3/8 検査の前", "sm", false, &p.text, Anchor::Start));
    v.push(el("3/16 検査のあと"));
    v.push(ntext(T8.x0 + 420.0, 220.0, "3/16 検査のあと", "sm", true, &p.text, Anchor::Start));
    part(v)
}

/// 場面 9: 寝たときの断面 (床・天井・台・マット・タイヤハウス)・人の形・長さ・1 人用の小さな図・頭の上の空き・注釈
fn m2_9_section(c: &Ctx) -> Part {
    let p = c.p;
    let k = 0.42;
    let (x0, floor) = (620.0, 690.0);
    let top = floor - 400.0 * k;
    let roof = floor - 1300.0 * k;
    let mat_y = top - 18.0 - 20.0;
    let mut v = vec![el("断面")];
    v.push(line(x0 - 40.0, floor, x0 + 2000.0 * k, floor, &p.text, 3.0, ""));
    v.push(line(x0 - 40.0, roof, x0 + 2000.0 * k, roof, &p.text, 3.0, ""));
    let (a, b) = (x0 + 1600.0 * k, x0 + 2300.0 * k);
    let r = (b - a) / 2.0;
    v.push(format!("<path d=\"M{},{} A{} {} 0 0 1 {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\"/>", f1(a), f1(floor), f1(r), f1(r), f1(b), f1(floor), p.text_muted));
    // 板は 2 枚で約 180cm、マット (約 185cm) が少しはみ出す (2026-11-28)
    v.push(rect(x0, top - 18.0, 1800.0 * k, 18.0, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(1.5), rx: Some(0.0), ..Default::default() }));
    for mm in [40.0, 900.0, 1700.0] {
        v.push(rect(x0 + mm * k, top, 10.0, 400.0 * k, RectOpts { fill: Some(&p.text), rx: Some(0.0), ..Default::default() }));
    }
    v.push(mat_rect(p, x0 + 8.0, mat_y, 1850.0 * k, 20.0));
    v.push(el("人"));
    v.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"30\" fill=\"{}\"/>", f1(x0 + 50.0), f1(mat_y - 32.0), p.text_muted));
    v.push(rect(x0 + 90.0, mat_y - 46.0, 1700.0 * k - 90.0, 30.0, RectOpts { fill: Some(&p.text_muted), rx: Some(15.0), ..Default::default() }));
    v.push(el("長さの寸法線"));
    v.push(dim_h(c, &p.text, x0 + 8.0, x0 + 8.0 + 1850.0 * k, roof + 110.0, ""));
    v.push(el("約 185cm"));
    v.push(ntext(x0 + 8.0 + 925.0 * k, roof + 96.0, "約 185cm", "xs", false, &p.text, Anchor::Middle));
    v.push(el("小さな図"));
    let t = Top { x0: 120.0, y0: 610.0, k: 0.075 };
    v.push(top_outline(p, t));
    v.push(bed_hatched(p, t));
    v.push(el("1 人用"));
    let (bx, by, bw, bh) = t.bx(BED_F, BED_B, BED_L, BED_R);
    v.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"8\" fill=\"{}\"/>", f1(bx + bw - 14.0), f1(by + bh / 2.0), p.text_muted));
    v.push(rect(bx + 14.0, by + bh / 2.0 - 5.0, bw - 34.0, 10.0, RectOpts { fill: Some(&p.text_muted), rx: Some(5.0), ..Default::default() }));
    v.push(text(t.x0, t.y0 - 16.0, "1 人用", "sm", true, &p.text, Anchor::Start));
    v.push(el("空きの寸法線"));
    v.push(dim_v_line(&p.text, x0 - 30.0, roof, mat_y));
    v.push(el("座れるくらいの空き"));
    v.push(text(x0 - 46.0, (roof + mat_y) / 2.0, "座れるくらいの空き", "sm", false, &p.text, Anchor::End));
    // 型 3 の間に、マットの厚みの寸法線を 1 回だけ (2026-11-28、話の流れのレビュー。起き上がる動きは
    // 「座れるくらいの空き」と食い違うので外した)。厚さは台本の材料の表の PLUFSIG 185×78×3.0cm
    v.push(el("マットの厚み"));
    let xr = x0 + 8.0 + 1850.0 * k + 26.0;
    v.push(dim_v_line(&p.text, xr, mat_y, mat_y + 20.0));
    v.push(ntext(xr + 18.0, mat_y + 18.0, "厚さ 約 3cm", "sm", false, &p.text, Anchor::Start));
    part(v)
}

/// 場面 8 (08-05): 3 月 8 日の写真 (164802。検査の前で、台は降ろしてある) の上に、日付と札 (2026-11-29)
fn m2_8_photo4(c: &Ctx) -> Part {
    let fg = &c.p.bg;
    let dark = c.p.dark_scene.clone().unwrap_or_else(|| c.p.text.clone());
    part(vec![
        el("3月8日"),
        rect(1380.0, 150.0, 420.0, 150.0, RectOpts { fill: Some(&dark), opacity: Some(0.75), rx: Some(4.0), ..Default::default() }),
        ntext(1410.0, 210.0, "3月8日", "md", true, fg, Anchor::Start),
        text(1410.0, 270.0, "検査の前・台なし", "sm", false, fg, Anchor::Start),
    ])
}

/// 場面 8 (08-07): 完成の写真 (163343) の上に、日付と札 (検査のあとに積んだ。2026-11-29)
fn m2_8_photo5(c: &Ctx) -> Part {
    let fg = &c.p.bg;
    let dark = c.p.dark_scene.clone().unwrap_or_else(|| c.p.text.clone());
    part(vec![
        el("3月16日"),
        rect(1380.0, 150.0, 420.0, 150.0, RectOpts { fill: Some(&dark), opacity: Some(0.75), rx: Some(4.0), ..Default::default() }),
        ntext(1410.0, 210.0, "3月16日", "md", true, fg, Anchor::Start),
        text(1410.0, 270.0, "検査のあと・荷物", "sm", false, fg, Anchor::Start),
    ])
}

/// 場面 10: 材料費の表 (行の名前と値を別の要素に)・費用の柱 (4 つの区切りを下から積む)・合計・注 (前半と後ろ半分)
fn m2_10_cost(c: &Ctx) -> Part {
    let p = c.p;
    let (cn, cq, cv) = (560.0, 1100.0, 1700.0);
    let row = |i: usize| 320.0 + i as f64 * 70.0;
    let (bx, bw, bb, kk) = (220.0, 120.0, 640.0, 480.0 / 8400.0);
    let mut v = vec![el("見出し")];
    v.push(text(cn, 240.0, "材料", "sm", false, &p.text_muted, Anchor::Start));
    v.push(text(cq, 240.0, "数", "sm", false, &p.text_muted, Anchor::Start));
    v.push(text(cv, 240.0, "円", "sm", false, &p.text_muted, Anchor::End));
    v.push(line(cn, 262.0, cv, 262.0, &p.text, 1.5, ""));
    v.push(rect(bx, bb - 480.0, bw, 480.0, RectOpts { stroke: Some(&p.text_muted), sw: Some(1.5), rx: Some(0.0), ..Default::default() }));
    let items = [
        ("胴縁", "胴縁 30×40", "8 本ほど", "約 2,600", 2600.0, 0),
        ("コンパネ", "コンパネ 3×6", "1 枚", "1,980", 1980.0, 0),
        ("ビス", "ビス", "1 箱", "約 260", 260.0, 1),
        ("マット", "5 つ折りのマット", "1 枚", "3,499", 3499.0, 2),
    ];
    let mut acc = 0.0;
    for (i, (key, name, qty, val, yen, kind)) in items.iter().enumerate() {
        v.push(el(&format!("{key} 名前")));
        v.push(ntext(cn, row(i), name, "md", false, &p.text, Anchor::Start));
        v.push(ntext(cq, row(i), qty, "md", false, &p.text, Anchor::Start));
        v.push(el(&format!("{key} 値")));
        v.push(ntext(cv, row(i), val, "md", false, &p.text, Anchor::End));
        v.push(el(&format!("柱 {key}")));
        let hh = yen * kk;
        let y = bb - acc - hh;
        let (fill, o) = match kind {
            0 => (p.cargo.as_str(), 1.0),
            1 => (p.text.as_str(), 1.0),
            _ => (p.text_muted.as_str(), 0.5),
        };
        v.push(rect(bx, y, bw, hh, RectOpts { fill: Some(fill), opacity: Some(o), rx: Some(0.0), ..Default::default() }));
        v.push(line(bx, y, bx + bw, y, &p.bg, 2.0, ""));
        acc += hh;
    }
    v.push(el("合計の線"));
    v.push(line(cn, row(3) + 36.0, cv, row(3) + 36.0, &p.text, 2.0, ""));
    v.push(el("柱の括弧"));
    v.push(dim_v_line(&p.text, bx + bw + 30.0, bb - acc, bb));
    v.push(el("合計"));
    v.push(text(cn, row(4) + 30.0, "合計", "md", true, &p.text, Anchor::Start));
    v.push(ntext(cv, row(4) + 30.0, "約 8,400", "md", true, &p.emphasis, Anchor::End));
    v.push(el("注 目安"));
    v.push(ntext(cn, 700.0, "2026 年 11 月の値段の目安", "xs", false, &p.text_muted, Anchor::Start));
    v.push(el("注 払った額ではない"));
    v.push(text(cn + measure("2026 年 11 月の値段の目安 ", &type_style("xs"), true), 700.0, "(実際に払った額ではない)", "xs", false, &p.text_muted, Anchor::Start));
    part(v)
}

/// 場面 11: 完成の写真 (163334) の上に重ねる層 (暗い写真の上なので地の色の字と線)。
/// 左下の「約 8,400 円」「+ 丸 1 日」・台の縁の囲みと「胴縁 + コンパネ」・上の真ん中の見出し・下向きの矢印・右の札
fn m2_11_notes(c: &Ctx) -> Part {
    let p = c.p;
    let fg = &p.bg;
    let dark = p.dark_scene.clone().unwrap_or_else(|| p.text.clone());
    let lg = type_style("lg").weight(Weight::Bold);
    let (pre, main) = ("固定しない = ", "1ナンバーのまま");
    let (wp, wm) = (measure(pre, &lg, false), measure(main, &lg, false));
    let x = 960.0 - (wp + wm) / 2.0;
    let card = |y: f64, s: &str| {
        format!(
            "{}\n{}\n{}",
            rect(1420.0, y, 360.0, 84.0, RectOpts { fill: Some(&dark), opacity: Some(0.8), rx: Some(4.0), ..Default::default() }),
            rect(1420.0, y, 360.0, 84.0, RectOpts { stroke: Some(fg), sw: Some(2.0), rx: Some(4.0), ..Default::default() }),
            text(1450.0, y + 54.0, s, "sm", false, fg, Anchor::Start)
        )
    };
    let md_b = type_style("md").weight(Weight::Bold);
    let sum_w = measure("約 8,400 円 + 丸 1 日", &md_b, true) + 48.0;
    part(vec![
        // 上の帯: 左上の章の名前と右上のクレジット (薄い字) が写真に溶けないよう、地の色を薄く敷く (2026-11-29 の見直し)
        rect(0.0, 0.0, 1920.0, 168.0, RectOpts { fill: Some(fg), opacity: Some(0.85), ..Default::default() }),
        el("約 8,400 円"),
        // 白い字の下に暗い板 (写真の明るい所で字が沈まないように。2026-11-29 の見直し)
        rect(96.0, 690.0, sum_w, 70.0, RectOpts { fill: Some(&dark), opacity: Some(0.7), rx: Some(4.0), ..Default::default() }),
        ntext(120.0, 740.0, "約 8,400 円", "md", true, fg, Anchor::Start),
        el("+ 丸 1 日"),
        ntext(120.0 + measure("約 8,400 円 ", &md_b, true), 740.0, "+ 丸 1 日", "md", false, fg, Anchor::Start),
        // 場面 1 の「あとで1回、天板を直してます」の天丼。2026-11-29 から、つっこみの声 + 真ん中の大きい一枚
        el("ネタ 作り直し"),
        gag_card(c, &["+ 直す 1 回"], true),
        el("囲み 台の縁"),
        rect(415.0, 676.0, 962.0, 56.0, RectOpts { stroke: Some(fg), sw: Some(3.0), rx: Some(4.0), ..Default::default() }),
        el("胴縁 + コンパネ"),
        text(1400.0, 716.0, "胴縁 + コンパネ", "sm", false, fg, Anchor::Start),
        el("1ナンバーのまま"),
        text(x + wp, 200.0, main, "lg", true, fg, Anchor::Start),
        el("固定しない ="),
        text(x, 200.0, pre, "lg", true, fg, Anchor::Start),
        el("載せる矢印"),
        arrow(1170.0, 250.0, 1170.0, 372.0, fg, 3.0),
        el("札 前の動画 (01)"),
        card(360.0, "前の動画 (01)"),
        el("札 ブログ"),
        card(470.0, "ブログ"),
        el("概要欄から"),
        text(1420.0, 334.0, "概要欄から", "xs", false, fg, Anchor::Start),
    ])
}

/// 場面 8 (08-01): 完成の写真 (163343。後ろから) の上に、前の台と後ろの台の縁の囲み (地の色 3px)
fn m2_8_photo1(c: &Ctx) -> Part {
    let fg = &c.p.bg;
    part(vec![
        el("囲み 前の台"),
        rect(912.0, 452.0, 330.0, 84.0, RectOpts { stroke: Some(fg), sw: Some(3.0), rx: Some(4.0), ..Default::default() }),
        el("囲み 後ろの台"),
        rect(912.0, 542.0, 446.0, 120.0, RectOpts { stroke: Some(fg), sw: Some(3.0), rx: Some(4.0), ..Default::default() }),
    ])
}

/// 場面 8 (08-04): 段違いの写真 (195748) の上に、上の板と下の板の縁をなぞる線 (地の色 3px) と「段違い」
fn m2_8_photo2(c: &Ctx) -> Part {
    let fg = &c.p.bg;
    part(vec![
        el("上の板の縁"),
        line(345.0, 252.0, 1365.0, 322.0, fg, 3.0, " stroke-linecap=\"round\""),
        el("下の板の縁"),
        line(470.0, 490.0, 1675.0, 372.0, fg, 3.0, " stroke-linecap=\"round\""),
        // 2026-11-29: 札は赤ペンの訂正 (白い字の「突き合わせ」を赤い線で消し、下に手書きで「段違い」)。持ち主「訂正を赤ペンで書いて捨てるの海外ぽいかもね」
        el("突き合わせ"),
        dim_v_line(fg, 1250.0, 318.0, 410.0),
        text(1230.0, 376.0, "突き合わせ", "sm", true, fg, Anchor::End),
        el("消し線"),
        pen_strike(1230.0 - measure("突き合わせ", &type_style("sm").weight(Weight::Bold), false) - 10.0, 362.0, 1240.0),
        el("段違い"),
        pen_text(1230.0, 440.0, "段違い", 56.0, "end"),
    ])
}

/// 場面 8 (08-05): 1 月 17 日の写真 (164729) の上に、右上の日付と、天板の縁 (継ぎ目の段) をなぞる線
fn m2_8_photo3(c: &Ctx) -> Part {
    let fg = &c.p.bg;
    part(vec![
        el("1月17日"),
        ntext(1420.0, 200.0, "1月17日", "md", true, fg, Anchor::Start),
        el("天板の継ぎ目"),
        polyline(&[(560.0, 372.0), (735.0, 432.0), (1365.0, 612.0)], fg, 3.0, " stroke-linecap=\"round\""),
    ])
}

/// 02 場面 11: 写真の上の注釈 (場面 1 の「あとで1回、天板を直してます」の天丼。2026-11-28)
fn m2_11_joke(c: &Ctx) -> Part {
    part(vec![el("注釈"), crate::svg::joke_note_on_photo(c, &["※ と、作り直す 1 回"])])
}
