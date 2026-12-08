//! 01 の動きの計画 (design/motion/01.md) の部品 (場面 s12_16)。要素は el("名前") で分け、design/reveal/01/s12_16.toml で出す時刻と形を決める
//! 場面 12 (なぜ 3 人)・13 (人数で変わるのは自動車税)・14 (税の表)・14b (維持費の表と年の線)・15 (高速)・16 (車検が毎年)
#![allow(clippy::needless_range_loop, clippy::vec_init_then_push)] // 表の行と列は番号で読むほうが分かりやすい・要素の印 (el) を順に足す形にそろえる
use super::kit::*;
use crate::scenes::Scene;
use crate::svg::{Cell, Table};

pub const PARTS: &[Scene] = &[
    Scene { id: "m-12-ruler", title: "なぜ 3 人 (問い・乗車定員のものさし・税の帯・税額。動き。01 場面 12)", make: m12_ruler },
    Scene { id: "m-13-per-person", title: "人数で変わるのは自動車税だけ (動き。01 場面 13)", make: m13_per_person },
    Scene { id: "m-14-tax", title: "税だけで比べる表 (動き。01 場面 14)", make: m14_tax },
    Scene { id: "m-14b-upkeep", title: "維持費の表 (税 + 自賠責。動き。01 場面 14b)", make: m14b_upkeep },
    Scene { id: "m-14b-timeline", title: "年の線 (11 年を超えて自動車税が上がる。動き。01 場面 14b)", make: m14b_timeline },
    Scene { id: "m-15-toll", title: "料金所へ向かう車 (スマッシュカットの前。01 場面 15)", make: m15_toll },
    Scene { id: "m-15-fee", title: "高速代 約 1.2 倍と区分の札・お金の山 (動き。01 場面 15)", make: m15_fee },
    Scene { id: "m-15-class", title: "5 ナンバーの大きさとデリカの比べ (2 段。動き。01 場面 15)", make: m15_class },
    Scene { id: "m-15-chart", title: "高速の境目のグラフ (動き。01 場面 15)", make: m15_chart },
    Scene { id: "m-16-ahead", title: "高速の境目のグラフ + 毎年の車検・少し手前 (01 場面 16 の最後の文。2026-11-29)", make: m16_ahead },
    Scene { id: "m-16-calendar", title: "車検が毎年 (カレンダー・2,600 円の札・棒 2 本。動き。01 場面 16)", make: m16_calendar },
];

// ---- 小さな道具 (このファイルだけ) ----

fn txt_mid(x: f64, y: f64, s: &str, size: &str, fill: &str) -> String {
    svg_text(x, y, s, &type_style(size), &tf(fill).anchor(Anchor::Middle))
}

/// 札の幅 (kit::tag と同じ)
fn tag_w(text: &str, size: &str) -> f64 {
    measure(text, &type_style(size), false) + 48.0
}

/// 札の高さ (kit::tag と同じ)
fn tag_h(size: &str) -> f64 {
    metrics(&type_style(size)).cap_height + 28.0 + 8.0
}

/// 真ん中 cx に置く札 (tag-generic)
fn ctag(c: &Ctx, cx: f64, y: f64, text: &str, size: &str, fg: &str) -> String {
    tag(c, cx - tag_w(text, size) / 2.0, y, text, size, fg).0
}

fn circle(cx: f64, cy: f64, r: f64, fill: &str, stroke: &str, sw: f64) -> String {
    format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"/>")
}

/// 囲み (callout。3px・字の色・角 4px。§1.6 で囲みは全部字の色)
fn box_t(c: &Ctx, x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { stroke: Some(&c.p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() })
}

/// 小さなカレンダー (calendar-mini。毎年の印)。(x, y) は左上、s は一辺
fn calendar_mini(c: &Ctx, x: f64, y: f64, s: f64) -> String {
    let p = c.p;
    format!(
        "{}\n{}\n{}",
        rect(x, y, s, s, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(2.0), ..Default::default() }),
        rect(x, y, s, s * 0.26, RectOpts { fill: Some(&p.text), ..Default::default() }),
        circle(x + s / 2.0, y + s * 0.62, s * 0.22, "none", &p.emphasis, 3.0)
    )
}

/// お金のアイコンの山 (coin-stack。面の色の平たい板を重ねる)。cx・下の端 base・枚数 n
fn coins(c: &Ctx, cx: f64, base: f64, n: usize, w: f64, h: f64) -> String {
    let p = c.p;
    (0..n)
        .map(|i| rect(cx - w / 2.0, base - (i + 1) as f64 * h, w, h, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), rx: Some(h / 2.0), ..Default::default() }))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 前から見た車のアイコン (car-icon)。cx・地面 ground・幅 w・高さ h
fn car_front(c: &Ctx, cx: f64, ground: f64, w: f64, h: f64) -> String {
    let p = c.p;
    let tire_h = h * 0.16;
    let body_top = ground - h;
    let x0 = cx - w / 2.0;
    let mut v = Vec::new();
    for tx in [x0 + w * 0.08, x0 + w * 0.76] {
        v.push(rect(tx, ground - tire_h, w * 0.16, tire_h, RectOpts { fill: Some(&p.text), rx: Some(4.0), ..Default::default() }));
    }
    v.push(rect(x0, body_top, w, h - tire_h, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), rx: Some(10.0), ..Default::default() }));
    // 前の窓
    v.push(rect(x0 + w * 0.12, body_top + h * 0.1, w * 0.76, h * 0.3, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(6.0), ..Default::default() }));
    // 灯
    for lx in [x0 + w * 0.1, x0 + w * 0.76] {
        v.push(rect(lx, body_top + h * 0.55, w * 0.14, h * 0.08, RectOpts { stroke: Some(&p.text), sw: Some(2.0), rx: Some(3.0), ..Default::default() }));
    }
    v.join("\n")
}

/// 小さなナンバー札 (plate-mini)。(x, y) は左上
fn plate_mini(c: &Ctx, x: f64, y: f64, no: &str) -> String {
    let p = c.p;
    let s = type_style("md").weight(Weight::Bold);
    format!(
        "{}\n{}",
        rect(x, y, 160.0, 80.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(3.0), rx: Some(8.0), ..Default::default() }),
        svg_text(x + 80.0, y + 40.0 + metrics(&s).cap_height / 2.0, no, &s, &tf(&p.text).anchor(Anchor::Middle).tabular())
    )
}

// ---- 表 (scenes.rs の table_of の値を読む。寸法は svg::table_anim と同じ) ----

struct Geo {
    x0: f64,
    y0: f64,
    w: f64,
    h: f64,
    widths: Vec<f64>,
}

const PAD: f64 = 48.0;
const HEAD_H: f64 = 64.0;
const ROW_H: f64 = 84.0;
const ANS_H: f64 = 112.0;
const COL_GAP: f64 = 72.0;

impl Geo {
    fn new(a: &Table, y0: f64) -> Geo {
        let (hs, bs, ans) = (type_style("sm"), type_style("md"), type_style("lg"));
        let cols = a.head.len();
        let get = |row: &[Cell], i: usize| row.get(i).map(cell_text).unwrap_or_default();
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
        let tw = widths.iter().sum::<f64>() + COL_GAP * (cols as f64 - 1.0);
        let w = tw + PAD * 2.0;
        let h = PAD + HEAD_H + ROW_H * a.rows.len() as f64 + if a.answer.is_some() { ANS_H } else { 0.0 } + PAD - 16.0;
        Geo { x0: (1920.0 - w) / 2.0, y0, w, h, widths }
    }
    fn col_x(&self, i: usize) -> f64 {
        self.x0 + PAD + self.widths[..i].iter().sum::<f64>() + COL_GAP * i as f64
    }
    /// 列の右の端 (数は右揃え)
    fn right(&self, i: usize) -> f64 {
        self.col_x(i) + self.widths[i]
    }
    fn head_base(&self) -> f64 {
        self.y0 + PAD + metrics(&type_style("sm")).cap_height
    }
    fn row_top(&self, k: usize) -> f64 {
        self.y0 + PAD + HEAD_H + ROW_H * k as f64
    }
    fn row_base(&self, k: usize) -> f64 {
        self.row_top(k) + ROW_H / 2.0 + metrics(&type_style("md")).cap_height / 2.0 - 8.0
    }
    fn ans_base(&self, rows: usize) -> f64 {
        self.row_top(rows) + ANS_H / 2.0 + metrics(&type_style("lg")).cap_height / 2.0
    }
    /// 行の字 (列 i)。0 列目は左揃え、ほかは右揃え
    fn text(&self, i: usize, y: f64, v: &str, size: &str, fill: &str, bold: bool) -> String {
        let mut s = type_style(size);
        if bold {
            s = s.weight(Weight::Bold);
        }
        if i > 0 {
            svg_text(self.right(i), y, v, &s, &tf(fill).anchor(Anchor::End).tabular())
        } else {
            svg_text(self.col_x(0), y, v, &s, &tf(fill))
        }
    }
    /// 枠と見出しの行・見出しの下の線・単位
    fn frame(&self, c: &Ctx, a: &Table) -> String {
        let p = c.p;
        let mut v = vec![rect(self.x0, self.y0, self.w, self.h, RectOpts { fill: Some(&p.surface), ..Default::default() })];
        for (i, hd) in a.head.iter().enumerate() {
            v.push(self.text(i, self.head_base(), hd, "sm", &p.text_muted, false));
        }
        let y = self.y0 + PAD + HEAD_H - 16.0;
        v.push(line(self.x0 + PAD, y, self.x0 + self.w - PAD, y, &p.text_muted, tokens().stroke.hairline, ""));
        if let Some(u) = a.unit {
            v.push(svg_text(self.x0 + self.w, self.y0 + self.h + 44.0, u, &type_style("xs"), &tf(&p.text_muted).anchor(Anchor::End)));
        }
        v.join("\n")
    }
    /// 行の下の細い線 (行 k)
    fn row_rule(&self, c: &Ctx, k: usize) -> String {
        let t = tokens();
        let y = self.row_top(k + 1) - 8.0;
        line(self.x0 + PAD, y, self.x0 + self.w - PAD, y, &c.p.text, t.stroke.hairline, &format!(" opacity=\"{}\"", t.color.opacity.grid_line))
    }
    /// 答えの行の上の線
    fn ans_rule(&self, c: &Ctx, rows: usize) -> String {
        let y = self.row_top(rows);
        line(self.x0 + PAD, y, self.x0 + self.w - PAD, y, &c.p.text, tokens().stroke.rule, "")
    }
    /// 見出しの下線 (列 i の右の端から幅 w)
    fn head_underline(&self, c: &Ctx, i: usize, w: f64) -> String {
        let y = self.head_base() + 12.0;
        line(self.right(i) - w, y, self.right(i), y, &c.p.text, 3.0, "")
    }
    /// 答えの行の数の後ろの蛍光ペン (列 i、字の下半分)
    fn ans_highlight(&self, c: &Ctx, rows: usize, i: usize, v: &str) -> String {
        let s = type_style("lg").weight(Weight::Bold);
        let w = measure(v, &s, true);
        let cap = metrics(&s).cap_height;
        highlighter(c, self.right(i) - w - 8.0, self.ans_base(rows) - cap * 0.5, w + 16.0, cap * 0.5 + 10.0)
    }
}

// ---- 場面 12 ----

/// 01 場面 12: 場面 1 の問い (右上の隅から真ん中へ戻る) → 乗車定員のものさし・税の帯・税額
pub fn m12_ruler(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let mut v = Vec::new();
    // 問い (場面 1 の m-1-hook-b と同じ字と位置: md・字の色・y 580 / 660)。真ん中の位置に描き、reveal で to(600, -420, 0.4) をかけて
    // 右上の隅 (中心 1560, 190) に置いてから、to(-1500, 1050, 2.5) で真ん中へ戻す (2 つの to は打ち消し合う)。
    // 囲み (bbox) の中心を (960, 610) に固めるため、見えない枠を入れる
    let q = |three: &str| -> String {
        let s = type_style("md");
        let gap = measure("な ぜ", &s, false) - measure("なぜ", &s, false);
        let (w1, w3, w4) = (measure("なぜ", &s, false), measure("3", &s, false), measure("人?", &s, false));
        let left = 960.0 - (w1 + gap + w3 + gap + w4) / 2.0;
        [
            rect(660.0, 520.0, 600.0, 180.0, RectOpts::default()),
            svg_text(left, 580.0, "なぜ", &s, &tf(&p.text)),
            svg_text(left + w1 + gap, 580.0, "3", &s, &tf(three)),
            svg_text(left + w1 + gap + w3 + gap, 580.0, "人?", &s, &tf(&p.text)),
            // 「4 人なら?」は 2026-11-29 に外した (場面 1 で言わなくなった)。見えない枠はそのままにして、隅の位置を変えない
        ]
        .join("\n")
    };
    v.push(el("問い"));
    v.push(q(&p.text));
    v.push(el("問い 紺"));
    v.push(q(&p.emphasis));
    let (x0, cell, cy0, ch) = (320.0, 160.0, 360.0, 110.0);
    let cx = |n: usize| x0 + (n as f64 - 0.5) * cell;
    let ms = type_style("md");
    let cell_svg = |n: usize, fill: &str, stroke: Option<&str>| {
        let x = x0 + (n - 1) as f64 * cell;
        format!(
            "{}\n{}",
            rect(x + 4.0, cy0, cell - 8.0, ch, RectOpts { fill: Some(fill), stroke, sw: Some(1.5), ..Default::default() }),
            svg_text(cx(n), cy0 + ch / 2.0 + metrics(&ms).cap_height / 2.0, &format!("{n} 人"), &ms, &tf(&p.text).anchor(Anchor::Middle).tabular())
        )
    };
    for n in 1..=8 {
        v.push(el(&format!("マス {n}")));
        v.push(cell_svg(n, &p.surface, Some(&p.text_muted)));
    }
    for n in 4..=8 {
        v.push(el(&format!("青 {n}")));
        v.push(cell_svg(n, &p.people, None));
    }
    let bold = type_style("md").weight(Weight::Bold);
    v.push(el("貨客兼用"));
    v.push(svg_text(cx(6), 330.0, "貨客兼用", &bold, &tf(&p.text).anchor(Anchor::Middle)));
    v.push(line(x0 + cell * 3.0, 290.0, x0 + cell * 3.0, cy0 + ch + 10.0, &p.text, t.stroke.rule, ""));
    v.push(el("囲み 4-8"));
    v.push(box_t(c, x0 + cell * 3.0 - 4.0, cy0 - 12.0, cell * 5.0 + 8.0, ch + 24.0));
    // 税の帯 (tax-bands)
    let sm = type_style("sm");
    let band = |x: f64, y: f64, w: f64, label: &str| {
        format!(
            "{}\n{}",
            rect(x, y, w, 50.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(1.5), ..Default::default() }),
            svg_text(x + w / 2.0, y + 25.0 + metrics(&sm).cap_height / 2.0, label, &sm, &tf(&p.text).anchor(Anchor::Middle))
        )
    };
    v.push(el("積載量の税"));
    v.push(band(x0 + 4.0, 495.0, cell * 8.0 - 8.0, "積載量の税"));
    v.push(el("排気量の税"));
    v.push(band(x0 + cell * 3.0 + 4.0, 560.0, cell * 5.0 - 8.0, "排気量の税"));
    v.push(el("囲み 1-3"));
    v.push(box_t(c, x0 - 4.0, cy0 - 12.0, cell * 3.0 + 8.0, ch + 24.0));
    v.push(el("トラック"));
    v.push(svg_text(cx(2), 330.0, "トラック", &bold, &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("排気量 なし"));
    v.push(rect(x0 + 4.0, 560.0, cell * 3.0 - 8.0, 50.0, RectOpts { stroke: Some(&p.text_muted), sw: Some(1.5), dash: Some("10 8"), ..Default::default() }));
    v.push(strike(c, x0 + 24.0, 585.0, x0 + cell * 3.0 - 24.0));
    // 税額 (下線は字の色。蛍光ペンだと差し色が 3 つになる。§1.6)
    let ns = type_style("lg").weight(Weight::Bold);
    let vb = 705.0;
    let (w8, w16) = (measure("8,000 円", &ns, true), measure("16,000 円", &ns, true));
    let cap = metrics(&ns).cap_height;
    v.push(el("下線 1-3"));
    v.push(line(cx(2) - w8 / 2.0, vb + 14.0, cx(2) + w8 / 2.0, vb + 14.0, &p.text, 2.0, ""));
    v.push(el("下線 4-8"));
    v.push(line(cx(6) - w16 / 2.0, vb + 14.0, cx(6) + w16 / 2.0, vb + 14.0, &p.text, 2.0, ""));
    v.push(el("8,000 円"));
    v.push(svg_text(cx(2), vb, "8,000 円", &ns, &tf(&p.emphasis).anchor(Anchor::Middle).tabular()));
    v.push(el("16,000 円"));
    v.push(svg_text(cx(6), vb, "16,000 円", &ns, &tf(&p.text).anchor(Anchor::Middle).tabular()));
    v.push(el("×2"));
    let (ax1, ax2) = (cx(2) + w8 / 2.0 + 24.0, cx(6) - w16 / 2.0 - 24.0);
    v.push(arrow(ax1, vb - cap / 2.0, ax2, vb - cap / 2.0, &p.text, 3.0));
    v.push(svg_text((ax1 + ax2) / 2.0, vb - cap / 2.0 - 18.0, "×2", &type_style("sm").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("囲み 3-4"));
    v.push(box_t(c, x0 + cell * 2.0 - 4.0, cy0 - 18.0, cell * 2.0 + 8.0, ch + 36.0));
    // 12-10「席が1つ増えるだけで。」のあとの型 3 の間 (2026-11-28、笑いどころの間の決まり): 画を止め、無音の頭で本体のものさしの
    // 4 人目の箱を 1 回だけ明るくする (前の右下の小さな席と棒・注釈は外した)
    v.push(el("光 4"));
    v.push(rect(x0 + cell * 3.0 + 4.0, cy0, cell - 8.0, ch, RectOpts { fill: Some(&p.bg), opacity: Some(0.45), ..Default::default() }));
    // 12-11 投稿主の理由 (2026-11-28 持ち主「どうせ乗せる人がおらん投稿主は 3 人乗りにしました、って入れといて」)。4 人目の箱の下に小さな札
    v.push(el("乗せる人がおらん"));
    v.push(tag(c, x0 + cell * 5.0 + 30.0, cy0 - 190.0, "乗せる人がおらん", "sm", &p.text_muted).0);
    Part { body: v.join("\n"), ..Default::default() }
}

// ---- 場面 13 ----

/// 01 場面 13: 重量税・高速・自賠責は人数で変わらない。人数で変わるのは自動車税
pub fn m13_per_person(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = Vec::new();
    let cx = |i: usize| 480.0 + i as f64 * 480.0;
    for (i, (name, why)) in [("重量税", "車両総重量で決まる"), ("高速", "1ナンバーかどうか")].iter().enumerate() {
        v.push(el(name));
        v.push(ctag(c, cx(i), 220.0, name, "md", &p.text));
        v.push(el(why));
        v.push(txt_mid(cx(i), 360.0, why, "sm", &p.text_muted));
    }
    // 自賠責は札と理由を一緒に出す (13-03「自賠責も、人数では変わりません」で出す。2026-11-28)
    v.push(el("自賠責"));
    v.push(ctag(c, cx(2), 220.0, "自賠責", "md", &p.text));
    v.push(txt_mid(cx(2), 360.0, "用途で決まる", "sm", &p.text_muted));
    for i in 0..3 {
        v.push(el(&format!("変わらない {}", i + 1)));
        v.push(txt_mid(cx(i), 420.0, "人数では変わらない", "xs", &p.text_muted));
    }
    v.push(el("人数で変わるのは 自動車税"));
    let s = type_style("md").weight(Weight::Bold);
    let w = measure("人数で変わるのは 自動車税", &s, false) + 64.0;
    v.push(rect(960.0 - w / 2.0, 540.0, w, 96.0, RectOpts { fill: Some(&p.surface), ..Default::default() }));
    v.push(svg_text(960.0, 588.0 + metrics(&s).cap_height / 2.0, "人数で変わるのは 自動車税", &s, &tf(&p.emphasis).anchor(Anchor::Middle)));
    Part { body: v.join("\n"), ..Default::default() }
}

// ---- 場面 14 ----

/// 01 場面 14: 維持費の表 (自動車税・重量税・自賠責の 3 行。2026-11-28 に 14 と 14b の表を 1 つにした)。
/// 値は scenes.rs の table-tax から読む。乗用の列 → 貨物の列 → 差の順に出す
pub fn m14_tax(c: &Ctx) -> Part {
    let p = c.p;
    let a = crate::scenes::table_of("table-tax").expect("table-tax");
    let g = Geo::new(&a, a.y.unwrap_or(150.0));
    let n = a.rows.len();
    let ans = a.answer.clone().unwrap_or_default();
    let mut v = Vec::new();
    v.push(el("枠と見出し"));
    v.push(g.frame(c, &a));
    for k in 0..n {
        v.push(g.row_rule(c, k));
    }
    v.push(el("下線"));
    v.push(g.head_underline(c, 1, measure(a.head[1], &type_style("sm"), false)));
    for (k, row) in a.rows.iter().enumerate() {
        for (i, cell) in row.iter().enumerate().take(3) {
            // 同じ字の札がほかの行と重ならないよう、行の名前は「名前」、値はそのままの字で
            let name = if i == 0 { format!("{} 名前", cell_text(cell)) } else { cell_text(cell) };
            v.push(el(&name));
            v.push(g.text(i, g.row_base(k), &cell_text(cell), "md", &p.text, false));
        }
    }
    // 自賠責だけ貨物が高い: 貨物の列の上向きの矢印と、車検が毎年 12 か月のカレンダー
    v.push(el("上向きの矢印"));
    let ax = g.right(2) + 36.0;
    v.push(arrow(ax, g.row_top(2) + ROW_H - 18.0, ax, g.row_top(2) + 6.0, &p.text, 3.0));
    v.push(el("カレンダー"));
    let cs = 56.0;
    let calx = g.right(2) - 300.0;
    v.push(calendar_mini(c, calx, g.y0 - 76.0, cs));
    v.push(el("12か月"));
    v.push(txt(calx + cs + 16.0, g.y0 - 36.0, "車検が毎年 12か月", "xs", &p.text));
    v.push(el("差 3 行"));
    for (k, row) in a.rows.iter().enumerate() {
        v.push(g.text(3, g.row_base(k), &cell_text(&row[3]), "md", &p.text, false));
    }
    v.push(el("答えの線 維持費"));
    v.push(g.ans_rule(c, n));
    v.push(g.text(0, g.ans_base(n), &cell_text(&ans[0]), "lg", &p.text, true));
    for (i, cell) in ans.iter().enumerate().take(3).skip(1) {
        v.push(el(&format!("答え {}", cell_text(cell))));
        v.push(g.text(i, g.ans_base(n), &cell_text(cell), "lg", &p.emphasis, true));
    }
    let d = cell_text(&ans[3]);
    v.push(el("蛍光ペン 差"));
    v.push(g.ans_highlight(c, n, 3, &d));
    v.push(el(&format!("答え {d}")));
    v.push(g.text(3, g.ans_base(n), &d, "lg", &p.emphasis, true));
    Part { body: v.join("\n"), ..Default::default() }
}

// ---- 場面 14b ----

/// 01 場面 14b: 維持費の表 (税の計 + 自賠責)。値は scenes.rs の table-upkeep から読む。数え上げは答えの行の差だけ
pub fn m14b_upkeep(c: &Ctx) -> Part {
    let p = c.p;
    let a = crate::scenes::table_of("table-upkeep").expect("table-upkeep");
    let g = Geo::new(&a, 260.0);
    let n = a.rows.len();
    let ans = a.answer.clone().unwrap_or_default();
    let mut v = vec![g.frame(c, &a), g.row_rule(c, 0), g.row_rule(c, 1)];
    // 蛍光ペン (行の名前の後ろ。字より先に描く)
    let s = type_style("md");
    let cap = metrics(&s).cap_height;
    v.push(el("蛍光ペン 行の名前"));
    for k in 0..n {
        let w = measure(&cell_text(&a.rows[k][0]), &s, false);
        v.push(highlighter(c, g.col_x(0) - 8.0, g.row_base(k) - cap * 0.5, w + 16.0, cap * 0.5 + 10.0));
    }
    v.push(el("税の計 行"));
    for i in 0..=2 {
        v.push(g.text(i, g.row_base(0), &cell_text(&a.rows[0][i]), "md", &p.text, false));
    }
    let r1 = &a.rows[1];
    v.push(el(&cell_text(&r1[0])));
    v.push(g.text(0, g.row_base(1), &cell_text(&r1[0]), "md", &p.text, false));
    v.push(el("税ではない"));
    v.push(tag(c, g.x0, g.y0 - 80.0, "自賠責は 税ではない (保険)", "sm", &p.text).0);
    v.push(el("下線"));
    v.push(g.head_underline(c, 2, measure(a.head[2], &type_style("sm"), false)));
    v.push(el("上向きの矢印"));
    let ax = g.right(2) - 40.0;
    v.push(arrow(ax, g.row_top(1) + ROW_H - 18.0, ax, g.row_top(1) + 6.0, &p.text, 3.0));
    v.push(el(&cell_text(&r1[1])));
    v.push(g.text(1, g.row_base(1), &cell_text(&r1[1]), "md", &p.text, false));
    v.push(el("カレンダー"));
    let cs = 56.0;
    let calx = g.right(2) - 300.0;
    v.push(calendar_mini(c, calx, g.y0 - 76.0, cs));
    v.push(el("12か月"));
    v.push(txt(calx + cs + 16.0, g.y0 - 36.0, "車検が毎年 12か月", "xs", &p.text));
    v.push(el(&cell_text(&r1[2])));
    v.push(g.text(2, g.row_base(1), &cell_text(&r1[2]), "md", &p.text, false));
    v.push(el("答えの線 維持費"));
    v.push(g.ans_rule(c, n));
    v.push(g.text(0, g.ans_base(n), &cell_text(&ans[0]), "lg", &p.text, true));
    for (i, cell) in ans.iter().enumerate().take(3).skip(1) {
        v.push(el(&format!("答え {}", cell_text(cell))));
        v.push(g.text(i, g.ans_base(n), &cell_text(cell), "lg", &p.emphasis, true));
    }
    v.push(el("差 2 行"));
    for k in 0..n {
        v.push(g.text(3, g.row_base(k), &cell_text(&a.rows[k][3]), "md", &p.text, false));
    }
    let d = cell_text(&ans[3]);
    v.push(el("蛍光ペン 差"));
    v.push(g.ans_highlight(c, n, 3, &d));
    v.push(el(&format!("答え {d}")));
    v.push(g.text(3, g.ans_base(n), &d, "lg", &p.emphasis, true));
    Part { body: v.join("\n"), ..Default::default() }
}

/// 01 場面 14b の後半: 年の線 (初めての登録 → 2027 年 7 月で 11 年 → 2028 年度から自動車税が上がる)
pub fn m14b_timeline(c: &Ctx) -> Part {
    let p = c.p;
    let (l, rr, y) = (300.0, 1640.0, 270.0);
    let (x27, x28) = (1100.0, 1240.0);
    let mut v = Vec::new();
    // 前のカットの終わりの表 (m-14b-upkeep の出し切った形) を 1 つの要素にし、reveal の corner で左下へ縮めて寄せる。
    // 囲みの中心を (980, 475) に固める見えない枠を入れる (corner の dx・dy はこの中心から決めた)
    v.push(el("表"));
    v.push(rect(-40.0, 150.0, 2040.0, 650.0, RectOpts::default()));
    v.push(m14_tax(c).body.lines().filter(|l| !l.contains("<!--el:")).collect::<Vec<_>>().join("\n"));
    v.push(el("年の線"));
    v.push(line(l, y, rr, y, &p.text, 3.0, ""));
    v.push(el("2027年7月"));
    v.push(line(x27, y - 16.0, x27, y + 16.0, &p.text, 3.0, ""));
    v.push(txt_mid(x27, y + 56.0, "2027年7月", "sm", &p.text));
    v.push(el("初めての登録"));
    v.push(circle(l, y, 10.0, &p.text, &p.text, 0.0));
    v.push(txt(l - 10.0, y + 56.0, "初めての登録", "sm", &p.text));
    v.push(el("11年"));
    let by = y - 50.0;
    v.push(line(l, by, x27, by, &p.text, 1.5, ""));
    v.push(line(l, by, l, by + 20.0, &p.text, 1.5, ""));
    v.push(line(x27, by, x27, by + 20.0, &p.text, 1.5, ""));
    v.push(svg_text((l + x27) / 2.0, by - 16.0, "11年", &type_style("md").weight(Weight::Bold), &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("2028年度〜"));
    v.push(rect(x28, y - 8.0, rr - x28, 16.0, RectOpts { fill: Some(&p.emphasis), rx: Some(4.0), ..Default::default() }));
    v.push(txt(x28, y - 30.0, "2028年度〜", "sm", &p.emphasis));
    for (name, yy, fg) in [("貨物 8,000 円", 330.0, &p.text), ("貨物 8,800 円", 330.0, &p.text), ("乗用 45,000 円", 425.0, &p.text_muted), ("乗用 51,700 円", 425.0, &p.text_muted)] {
        v.push(el(name));
        v.push(tag(c, x28, yy, name, "md", fg).0);
    }
    Part { body: v.join("\n"), ..Default::default() }
}

// ---- 場面 15 ----

/// 料金所の線画 (tollgate。真横から)。x は屋根の左
fn tollgate(c: &Ctx, x: f64, ground: f64) -> String {
    let p = c.p;
    [
        rect(x, ground - 270.0, 360.0, 34.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), ..Default::default() }),
        line(x + 24.0, ground - 236.0, x + 24.0, ground, &p.text, 3.0, ""),
        line(x + 336.0, ground - 236.0, x + 336.0, ground, &p.text, 3.0, ""),
        rect(x + 80.0, ground - 190.0, 100.0, 190.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), ..Default::default() }),
        rect(x + 100.0, ground - 160.0, 60.0, 50.0, RectOpts { stroke: Some(&p.text), sw: Some(2.0), ..Default::default() }),
        // 開閉バー
        line(x + 180.0, ground - 90.0, x + 320.0, ground - 90.0, &p.text, 6.0, ""),
    ]
    .join("\n")
}

/// 01 場面 15 の頭: 料金所と車 (「安うなります」と思わせる絵)。車は「高速代」で料金所へ進む
pub fn m15_toll(c: &Ctx) -> Part {
    let p = c.p;
    let ground = 640.0;
    let mut v = vec![line(160.0, ground, 1760.0, ground, &p.text_muted, 3.0, "")];
    v.push(el("料金所"));
    v.push(tollgate(c, 1220.0, ground));
    v.push(el("車"));
    v.push(crate::svg::delica_side(c, 200.0, ground, 0.07));
    Part { body: v.join("\n"), ..Default::default() }
}

/// 01 場面 15 のスマッシュカットの次: 高速代 約 1.2 倍・区分の札 (普通車 → 中型車)・お金の山 2 つ
pub fn m15_fee(c: &Ctx) -> Part {
    let p = c.p;
    let big = type_style("xxl").weight(Weight::Bold);
    let cx = 700.0;
    let mut v = vec![
        svg_text(cx, 260.0, "高速代", &type_style("lg"), &tf(&p.text).anchor(Anchor::Middle)),
        svg_text(cx - 30.0, 450.0, "約1.2", &big, &tf(&p.text).anchor(Anchor::Middle).tabular()),
        svg_text(cx - 30.0 + measure("約1.2", &big, true) / 2.0 + 8.0, 450.0, "倍", &type_style("lg"), &tf(&p.text)),
    ];
    v.push(el("普通車"));
    v.push(ctag(c, cx, 520.0, "高速: 普通車", "md", &p.text));
    v.push(el("中型車"));
    v.push(ctag(c, cx, 520.0, "高速: 中型車", "md", &p.text));
    let base = 640.0;
    v.push(el("山 1.0"));
    v.push(coins(c, 1250.0, base, 10, 160.0, 20.0));
    v.push(txt_mid(1250.0, base + 56.0, "普通車 1.0", "sm", &p.text));
    v.push(txt_mid(1500.0, base + 56.0, "中型車", "sm", &p.text));
    v.push(el("山 1.2"));
    v.push(coins(c, 1500.0, base, 12, 160.0, 20.0));
    Part { body: v.join("\n"), ..Default::default() }
}

/// 01 場面 15: 2 段の比べ (5 ナンバーの大きさ → 4 ナンバー → 普通車 / デリカ (幅 1.7m 超え) → 1 ナンバー → 中型車)
pub fn m15_class(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (r1, r2) = (290.0, 560.0);
    let ix = 330.0;
    let mut v = vec![line(160.0, 425.0, 1760.0, 425.0, &p.text_muted, t.stroke.hairline, &format!(" opacity=\"{}\"", t.color.opacity.grid_line))];
    let row = |v: &mut Vec<String>, cy: f64, plate_no: &str, plate_label: &str, b: &str, fg: &str, n: usize| {
        v.push(el(&format!("矢印 {n}a")));
        v.push(arrow(470.0, cy, 600.0, cy, &p.text, 3.0));
        v.push(el(plate_label));
        v.push(plate_mini(c, 620.0, cy - 40.0, plate_no));
        v.push(txt_mid(700.0, cy + 84.0, plate_label, "sm", &p.text));
        v.push(el(&format!("矢印 {n}b")));
        v.push(arrow(820.0, cy, 950.0, cy, &p.text, 3.0));
        v.push(el(b));
        v.push(tag(c, 970.0, cy - tag_h("md") / 2.0, b, "md", fg).0);
    };
    v.push(el("小さな車"));
    v.push(car_front(c, ix, r1 + 50.0, 120.0, 100.0));
    v.push(txt_mid(ix, r1 + 92.0, "5ナンバーの大きさ", "xs", &p.text));
    row(&mut v, r1, "400", "4ナンバー", "高速: 普通車", &p.text, 1);
    v.push(el("デリカ"));
    v.push(car_front(c, ix, r2 + 75.0, 190.0, 150.0));
    v.push(txt_mid(ix, r2 - 92.0, "デリカ", "sm", &p.text));
    v.push(el("幅 1.7m 超え"));
    let dy = r2 + 100.0;
    v.push(line(ix - 95.0, dy, ix + 95.0, dy, &p.text, 1.5, ""));
    v.push(line(ix - 95.0, dy - 10.0, ix - 95.0, dy + 10.0, &p.text, 1.5, ""));
    v.push(line(ix + 95.0, dy - 10.0, ix + 95.0, dy + 10.0, &p.text, 1.5, ""));
    v.push(txt_mid(ix, dy + 44.0, "幅 1.7m 超え", "xs", &p.text));
    row(&mut v, r2, "100", "1ナンバー", "高速: 中型車", &p.text, 2);
    Part { body: v.join("\n"), ..Default::default() }
}

/// 01 場面 15: 高速の境目のグラフ (維持費の差 約 35,400 円 ÷ 高速の料金の差)。平日と休日の線・境目の点と区間
pub fn m15_chart(c: &Ctx) -> Part {
    chart_15(c, false)
}

/// 01 場面 16 の最後の文: 場面 15 のグラフに、毎年の車検の印と「少し手前」の矢印を足したもの (2026-11-29。前は m-15-chart に入っていて、場面 15 の頭から見えていた)
pub fn m16_ahead(c: &Ctx) -> Part {
    chart_15(c, true)
}

fn chart_15(c: &Ctx, ahead: bool) -> Part {
    let p = c.p;
    let t = tokens();
    let (l, rr, top, b) = (340.0, 1560.0, 220.0, 640.0);
    let (x_max, y_max) = (8000.0, 60000.0);
    let xf = |v: f64| l + (rr - l) * v / x_max;
    let yf = |v: f64| b - (b - top) * v / y_max;
    let xs = type_style("xs");
    let mut v = Vec::new();
    // 軸 (目盛りは薄い字)
    for k in 0..=3 {
        let y = k as f64 * 20000.0;
        v.push(line(l, yf(y), rr, yf(y), &p.text, t.stroke.hairline, &format!(" opacity=\"{}\"", t.color.opacity.grid_line)));
        v.push(svg_text(l - 20.0, yf(y) + metrics(&xs).cap_height / 2.0, &crate::js::locale(y), &xs, &tf(&p.text_muted).anchor(Anchor::End).tabular()));
    }
    for k in 0..=4 {
        let x = k as f64 * 2000.0;
        v.push(svg_text(xf(x), b + 44.0, &crate::js::locale(x), &xs, &tf(&p.text_muted).anchor(Anchor::Middle).tabular()));
    }
    v.push(line(l, b, rr, b, &p.text_muted, t.stroke.dimension, ""));
    v.push(svg_text(rr, b + 90.0, "1 年の高速の距離 (km)", &xs, &tf(&p.text_muted).anchor(Anchor::End)));
    v.push(svg_text(l - 60.0, top - 40.0, "高速で高くなる額 (円)", &xs, &tf(&p.text_muted)));
    let th = 35425.0; // 維持費の差 (台本の「約3万5400円」。線の高さは計画どおり 35,425)
    let (wk, hd) = (6.1, 15.2); // 1 km あたりの料金の差 (平日・休日。scenes.rs の chart と同じ)
    let (xw, xh) = (th / wk, th / hd);
    v.push(el("元が取れない側"));
    v.push(rect(xf(3100.0), top, rr - xf(3100.0), b - top, RectOpts { fill: Some(&p.surface), opacity: Some(0.85), rx: Some(0.0), ..Default::default() }));
    v.push(svg_text(xf(3100.0) + 90.0, 540.0, "休日なら 元が取れない", &xs, &tf(&p.text_muted)));
    v.push(el("破線 35,400"));
    v.push(line(l, yf(th), rr, yf(th), &p.emphasis, t.stroke.dimension, " stroke-dasharray=\"10 8\""));
    v.push(el("値 35,400"));
    v.push(svg_text(l - 20.0, yf(th) + 14.0, "約 35,400", &type_style("sm").weight(Weight::Bold), &tf(&p.emphasis).anchor(Anchor::End).tabular()));
    v.push(svg_text(l - 20.0, yf(th) + 50.0, "維持費の差", &xs, &tf(&p.emphasis).anchor(Anchor::End)));
    v.push(el("÷ 高速の料金の差"));
    v.push(tag(c, l + 16.0, 236.0, "÷ 高速の料金の差", "xs", &p.text).0);
    v.push(el("平日の線"));
    v.push(line(xf(0.0), yf(0.0), xf(x_max), yf(x_max * wk), &p.emphasis, t.stroke.car_line, " stroke-linecap=\"round\""));
    v.push(svg_text(xf(x_max) + 16.0, yf(x_max * wk) + 12.0, "平日", &type_style("sm"), &tf(&p.emphasis)));
    v.push(el("平日の点"));
    v.push(circle(xf(xw), yf(th), 9.0, &p.emphasis, &p.emphasis, 0.0));
    let bracket = |x1: f64, x2: f64, label: &str| {
        let by = b - 28.0;
        [
            line(xf(x1), by, xf(x2), by, &p.text, 1.5, ""),
            line(xf(x1), by - 10.0, xf(x1), by + 10.0, &p.text, 1.5, ""),
            line(xf(x2), by - 10.0, xf(x2), by + 10.0, &p.text, 1.5, ""),
            svg_text((xf(x1) + xf(x2)) / 2.0, by - 22.0, label, &xs, &tf(&p.text).anchor(Anchor::Middle).tabular()),
        ]
        .join("\n")
    };
    v.push(el("平日の区間"));
    v.push(bracket(5800.0, 7900.0, "5,800〜7,900km 弱"));
    v.push(el("休日割引"));
    v.push(tag(c, 1180.0, 222.0, "休日割引", "sm", &p.text).0);
    v.push(el("対象外"));
    v.push(strike(c, 1196.0, 222.0 + tag_h("sm") / 2.0, 1180.0 + tag_w("休日割引", "sm") - 16.0));
    v.push(txt(1180.0, 322.0, "中型車は対象外", "xs", &p.text));
    v.push(el("休日の線"));
    let xe = y_max / hd;
    v.push(line(xf(0.0), yf(0.0), xf(xe), yf(y_max), &p.text, t.stroke.car_line, " stroke-linecap=\"round\""));
    v.push(svg_text(xf(xe) + 16.0, yf(y_max) + 30.0, "休日", &type_style("sm"), &tf(&p.text)));
    v.push(el("休日の点"));
    v.push(circle(xf(xh), yf(th), 9.0, &p.text, &p.text, 0.0));
    v.push(el("休日の区間"));
    v.push(bracket(2300.0, 3100.0, "2,300〜3,100km"));
    if ahead {
        v.push(el("カレンダー"));
        v.push(calendar_mini(c, 1640.0, 150.0, 70.0));
        v.push(txt_mid(1675.0, 262.0, "毎年の車検", "xs", &p.text));
        v.push(el("少し手前"));
        for px in [xf(xw), xf(xh)] {
            v.push(arrow(px - 16.0, yf(th) - 28.0, px - 106.0, yf(th) - 28.0, &p.text, 3.0));
            v.push(svg_text(px - 110.0, yf(th) - 44.0, "少し手前", &xs, &tf(&p.text).anchor(Anchor::End)));
        }
    }
    Part { body: v.join("\n"), ..Default::default() }
}

// ---- 場面 16 ----

/// 01 場面 16: 車検が毎年 (年の札が 1 枚ずつめくれる)・持込の手数料 1 回 2,600 円 (札が少しだけ縮む)・棒 2 本
pub fn m16_calendar(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let mut v = Vec::new();
    let (cx0, step, cw) = (240.0, 300.0, 260.0);
    let card_cx = |i: usize| cx0 + i as f64 * step + cw / 2.0;
    for (i, year) in ["2026", "2027", "2028", "2029"].iter().enumerate() {
        let x = cx0 + i as f64 * step;
        v.push(el(year));
        v.push(rect(x, 170.0, cw, 240.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(2.0), ..Default::default() }));
        v.push(rect(x, 170.0, cw, 56.0, RectOpts { fill: Some(&p.text), ..Default::default() }));
        v.push(svg_text(card_cx(i), 209.0, year, &type_style("sm").weight(Weight::Bold), &tf(&p.bg).anchor(Anchor::Middle).tabular()));
        v.push(circle(card_cx(i), 318.0, 54.0, "none", &p.emphasis, t.stroke.emphasis));
        v.push(svg_text(card_cx(i), 331.0, "車検", &type_style("sm"), &tf(&p.emphasis).anchor(Anchor::Middle)));
    }
    let ms = type_style("md").weight(Weight::Bold);
    v.push(el("持込の手数料"));
    v.push(svg_text(240.0, 550.0, "持込の手数料 (1 回)", &ms, &tf(&p.text)));
    // 毎年の印の横の札 (16-03 で少しだけ縮む)
    v.push(el("2,600 円"));
    let cap = metrics(&ms).cap_height;
    let tw = measure("2,600 円", &ms, true) + 48.0;
    let tx = cx0 + 3.0 * step + cw + 30.0;
    v.push(rect(tx, 318.0 - cap / 2.0 - 18.0, tw, cap + 36.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), ..Default::default() }));
    v.push(svg_text(tx + 24.0, 318.0 + cap / 2.0, "2,600 円", &ms, &tf(&p.text).tabular()));
    for i in 0..4 {
        v.push(el(&format!("お金 {}", i + 1)));
        v.push(circle(card_cx(i), 452.0, 20.0, &p.surface, &p.text, 2.0));
        v.push(txt_mid(card_cx(i), 462.0, "円", "xs", &p.text));
    }
    // 棒 2 本 (bar-mini。字の色)。35,400 を 1000px に
    let (bx, k) = (720.0, 1000.0 / 35400.0);
    let ss = type_style("sm");
    v.push(el("棒 35,400"));
    v.push(rect(bx, 600.0, 35400.0 * k, 40.0, RectOpts { fill: Some(&p.text), ..Default::default() }));
    v.push(svg_text(bx + 35400.0 * k - 16.0, 633.0, "35,400", &ss, &tf(&p.bg).anchor(Anchor::End).tabular()));
    v.push(el("棒 2,600"));
    v.push(rect(bx, 670.0, 2600.0 * k, 40.0, RectOpts { fill: Some(&p.text_muted), ..Default::default() }));
    v.push(svg_text(bx + 2600.0 * k + 16.0, 703.0, "2,600", &ss, &tf(&p.text).tabular()));
    v.push(el("ラベル 1"));
    v.push(txt(240.0, 633.0, "維持費の差 (年)", "sm", &p.text));
    v.push(el("ラベル 2"));
    v.push(txt(240.0, 703.0, "車検の手数料 (1 回)", "sm", &p.text));
    Part { body: v.join("\n"), ..Default::default() }
}
