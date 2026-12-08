//! 01 の動きの計画 (design/motion/01.md) の部品 (場面 s00_03)。要素は el("名前") で分け、design/reveal/01/s00_03.toml で出す時刻と形を決める
//! - 場面 1 (つかみ): m-1-hook-a (段 ① 得 → ② 意外さ。corner は要素の to で) と m-1-hook-b (段 ③ 損 → ④ 分かること)。間は slide
//! - 場面 2 (言葉をそろえる): 車検証の写真のカットのあと、「用途」で描いた欄の m-2-cert に替える (写真の上には重ねられないため)
//! - 場面 3 (車の紹介): m-3-car (線画・札・座席のアイコン) と m-3-cards (3 枚のカード)。間は slide
use super::kit::*;
use crate::scenes::Scene;
use crate::svg::{delica_side, plate_parts, seats_top};

pub const PARTS: &[Scene] = &[
    Scene { id: "m-1-hook-a", title: "つかみ ① 得 → ② 意外さ (動き。01 場面 1)", make: m_1_hook_a },
    Scene { id: "m-1-hook-b", title: "つかみ ③ 損 → ④ 分かること (動き。01 場面 1)", make: m_1_hook_b },
    Scene { id: "m-2-cert", title: "用途の欄と小さなナンバー (動き。01 場面 2)", make: m_2_cert },
    Scene { id: "m-3-car", title: "車の紹介: 線画・札・座席 (動き。01 場面 3)", make: m_3_car },
    Scene { id: "m-3-cards", title: "書類・写真・絵の 3 枚 (動き。01 場面 3)", make: m_3_cards },
];

/// 見えない枠 (要素の囲み = 動きの中心をそろえるため。reveal::bbox は rect の x・y・幅・高さを読む)
fn frame(x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { fill: Some("none"), ..Default::default() })
}

/// 字の札の、字の行の下半分に引く蛍光ペン (札 tag と同じ寸法で)
fn tag_highlight(c: &Ctx, x: f64, y: f64, text: &str, size: &str) -> String {
    let s = type_style(size);
    let m = metrics(&s);
    let base = y + 14.0 + m.cap_height + 4.0;
    highlighter(c, x + 24.0 - 4.0, base - m.cap_height * 0.45, measure(text, &s, false) + 8.0, m.cap_height * 0.55)
}

// ---- 場面 1 つかみ -------------------------------------------------------------

/// 段 ①・② の線画とナンバー枠を、左下へ寄せる時の中心 (線画の見えない枠の真ん中)。
/// ナンバー枠と分類番号の見えない枠もこの点を中心にするので、reveal の to(-261, 202, 0.4) で同じ点を軸に縮む
const HOOK_C: (f64, f64) = (555.0, 490.0);

/// 01 場面 1 の ① 得 と ② 意外さ。線画とナンバー枠は corner で左下に寄せ (to)、右に上からの座席の図を出す
pub fn m_1_hook_a(c: &Ctx) -> Part {
    let p = c.p;
    let (cx, cy) = HOOK_C;
    // ナンバー枠・分類番号の見えない枠 (HOOK_C を中心に、枠の全部を含む)
    let plate_frame = || frame(cx - 965.0, 170.0, 1930.0, (cy - 170.0) * 2.0);
    let (px, py, ps) = (1040.0, 170.0, 1.45);
    let mut v = vec![el("線画"), frame(cx - 435.0, cy - 170.0, 870.0, 340.0), delica_side(c, 150.0, 650.0, 0.17)];
    v.push(el("ナンバー枠"));
    v.push(plate_frame());
    v.push(plate_parts(c, px, py, ps, true, None));
    v.push(el("分類 300"));
    v.push(plate_parts(c, px, py, ps, false, Some("300")));
    v.push(el("分類 100"));
    v.push(plate_frame());
    v.push(plate_parts(c, px, py, ps, false, Some("100")));
    // 維持費 年 約3.5万円安く (2026-11-28 持ち主「税ではなく保険って説明いる？最初から一つで計算出せばよくない？」で、
    // 税金だけの数と自賠責の小さな字をやめ、維持費の 1 つの数にした)
    let big = type_style("xl").size(84.0).weight(Weight::Bold);
    let (x, y) = (1040.0, 586.0);
    v.push(el("維持費"));
    v.push(svg_text(x, 490.0, "維持費 (税+自賠責)", &type_style("md").weight(Weight::Bold), &tf(&p.emphasis)));
    v.push(el("維持費 値"));
    v.push(svg_text(x, y, "年 約3.5万円安く", &big, &tf(&p.emphasis)));
    // 2 文目 (座席を外して貨物に): 座席の図は右に (左下は寄せた線画の場所)。
    // 2026-11-29: 冒頭の「2人乗りやないとあかん」と「業者に頼まず」をやめたので、吹き出し・取り消し線・「3人乗りで通った」・
    // 業者の注釈は外した (業者の注釈は場面 17b の合計のあとへ。2人乗りの思い込みは場面 5 で扱う)
    v.push(el("座席"));
    v.push(seats_top(c, 750.0, 400.0, 0.2));
    Part { body: v.join("\n"), ..Default::default() }
}

/// 01 場面 1 の ③ 損 と ④ 分かること。物差しと左の 3.5 は出来上がった形で入り、右の 1.2 を数え上げる
pub fn m_1_hook_b(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (ls, ps, ns, us) = (type_style("sm"), type_style("md"), type_style("xxl"), type_style("sm"));
    let (x0, x1, ruler_y) = (240.0, 1680.0, 640.0);
    let hair = t.stroke.hairline * 2.0;
    // 左右の大きな数 (見出し・前の字・数・単位・物差しの上の印)
    let big = |cx: f64, label: &str, prefix: &str, value: &str, unit: &str, fill: &str| -> String {
        let (wp, wv, wu) = (measure(prefix, &ps, false), measure(value, &ns, false), measure(unit, &us, false));
        let gap = 12.0;
        let sx = cx - (wp + gap + wv + gap + wu) / 2.0;
        let base = 300.0 + 40.0 + metrics(&ns).cap_height + 24.0;
        [
            svg_text(cx, 300.0, label, &ls, &tf(&p.text_muted).anchor(Anchor::Middle)),
            svg_text(sx, base, prefix, &ps, &tf(&p.text_muted)),
            svg_text(sx + wp + gap + wv, base, value, &ns, &tf(fill).anchor(Anchor::End)),
            svg_text(sx + wp + gap + wv + gap, base, unit, &us, &tf(&p.text_muted)),
            rect(cx - 10.0, ruler_y - 10.0, 20.0, 20.0, RectOpts { fill: Some(fill), rx: Some(10.0), ..Default::default() }),
        ]
        .join("\n")
    };
    let mut v = Vec::new();
    v.push(el("物差しと左"));
    v.push(line(x0, ruler_y, x1, ruler_y, &p.text_muted, hair, ""));
    for i in 0..=12 {
        let x = x0 + (x1 - x0) * i as f64 / 12.0;
        v.push(line(x, ruler_y, x, ruler_y + 16.0, &p.text_muted, hair, ""));
    }
    v.push(big(600.0, "維持費", "年 約", "3.5", "万円安く", &p.emphasis));
    v.push(el("右 1.2"));
    v.push(big(1320.0, "高速", "約", "1.2", "倍", &p.text));
    let mx = 960.0;
    v.push(el("境目は?"));
    v.push(svg_text(mx, ruler_y - 84.0, "境目は?", &ls, &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("破線"));
    v.push(line(mx, ruler_y - 64.0, mx, ruler_y + 24.0, &p.text_muted, hair, " stroke-dasharray=\"8 8\""));
    // ④ 問い (2026-11-29: 目次の札 4 枚「条件・手続き・費用・損益の境目」は、読み上げの目次の文と一緒に外した。ダイジェストと重なる)
    let qs = type_style("md");
    v.push(el("なぜ 3 人?"));
    v.push(svg_text(960.0, 580.0, "なぜ 3 人?", &qs, &tf(&p.text).anchor(Anchor::Middle)));
    // 「4 人なら?」は 2026-11-29 に外した (冒頭で「4人なら何が変わるのか」を言わなくなった。答えは場面 12 で一緒に分かる)
    Part { body: v.join("\n"), ..Default::default() }
}

// ---- 場面 2 言葉をそろえる ---------------------------------------------------------

/// 01 場面 2: 車検証の「用途」の欄を描いた枠 (cert-field。乗用 → 貨物をめくる)・小さなナンバー (plate-mini。300 → 100)・
/// 「乗用 → 貨物」の行から右へ矢印、先に「自動車税の区分」の札と蛍光ペン
pub fn m_2_cert(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (fx, fy, fw, fh, lw) = (400.0, 300.0, 640.0, 140.0, 160.0);
    let mut v = vec![
        rect(fx, fy, fw, fh, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(t.stroke.dimension), rx: Some(t.radius.all), ..Default::default() }),
        line(fx + lw, fy, fx + lw, fy + fh, &p.text, t.stroke.dimension, ""),
        svg_text(fx + lw / 2.0, fy + fh / 2.0 + metrics(&type_style("sm")).cap_height / 2.0, "用途", &type_style("sm"), &tf(&p.text_muted).anchor(Anchor::Middle)),
    ];
    v.push(el("囲み"));
    // 囲みは字の色 (計画 §1.6: 囲みに強調の紺は使わない)
    v.push(rect(fx - 16.0, fy - 16.0, fw + 32.0, fh + 32.0, RectOpts { stroke: Some(&p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() }));
    let vs = type_style("lg");
    let vy = fy + fh / 2.0 + metrics(&vs).cap_height / 2.0;
    let vx = fx + lw + (fw - lw) / 2.0;
    v.push(el("乗用"));
    v.push(svg_text(vx, vy, "乗用", &vs, &tf(&p.text).anchor(Anchor::Middle)));
    v.push(el("貨物"));
    v.push(svg_text(vx, vy, "貨物", &vs, &tf(&p.text).anchor(Anchor::Middle)));
    // 小さなナンバー (新しい部品なので分類番号も字の色。計画 §1.6)
    let (px, py, ps) = (1140.0, 304.0, 0.8);
    let (pw, ph) = (330.0 * ps, 165.0 * ps);
    let class_style = type_style("lg").size(0.19 * ph).weight(Weight::Bold).tracking(0.04);
    let class_no = |n: &str| svg_text(px + pw * 0.5, py + ph * 0.3, n, &class_style, &tf(&p.text).tabular());
    v.push(el("ナンバー"));
    v.push(plate_parts(c, px, py, ps, true, None));
    v.push(el("ナンバー 300"));
    v.push(class_no("300"));
    v.push(el("ナンバー 100"));
    v.push(class_no("100"));
    let ry = 520.0;
    let (row, rw, rh) = tag(c, fx, ry, "乗用 → 貨物", "md", &p.text);
    v.push(el("乗用 → 貨物"));
    v.push(row);
    let (ax0, ax1) = (fx + rw + 30.0, fx + rw + 150.0);
    v.push(el("矢印"));
    v.push(arrow(ax0, ry + rh / 2.0, ax1, ry + rh / 2.0, &p.text, t.stroke.rule));
    let kx = ax1 + 24.0;
    v.push(el("札 自動車税の区分"));
    v.push(tag(c, kx, ry, "自動車税の区分", "md", &p.text).0);
    v.push(el("蛍光ペン"));
    v.push(tag_highlight(c, kx, ry, "自動車税の区分", "md"));
    Part { body: v.join("\n"), ..Default::default() }
}

// ---- 場面 3 車の紹介 -------------------------------------------------------------

/// 横から見た小さな座席 (seat-icon)。(x, y) は 60×64 の枠の左上
fn seat_icon(c: &Ctx, x: f64, y: f64) -> String {
    let p = c.p;
    let sw = tokens().stroke.rule;
    let o = || RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(sw), rx: Some(4.0), ..Default::default() };
    format!("{}\n{}", rect(x + 10.0, y + 6.0, 14.0, 44.0, o()), rect(x + 10.0, y + 38.0, 42.0, 14.0, o()))
}

/// 01 場面 3: 横の線画 (ナンバーは初めから 300)・spec-tags 3 枚・座席のアイコン 8 つ (外した 5 つは点線の枠が残る) (「手放しました」の札は 2026-11-30 に外した)
pub fn m_3_car(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let mut v = Vec::new();
    // 座席の点線の枠 (土台。アイコンが抜けると見える)
    let (sx, sy, step) = (150.0, 610.0, 100.0);
    for i in 0..8 {
        v.push(rect(sx + step * i as f64, sy, 60.0, 64.0, RectOpts { stroke: Some(&p.text_muted), sw: Some(t.stroke.dimension), dash: Some("6 6"), ..Default::default() }));
    }
    v.push(el("線画"));
    v.push(frame(120.0, 230.0, 870.0, 340.0));
    v.push(delica_side(c, 150.0, 560.0, 0.17));
    let (px, py, ps) = (1040.0, 170.0, 1.2);
    v.push(el("ナンバー枠"));
    v.push(plate_parts(c, px, py, ps, true, None));
    v.push(el("分類 300"));
    v.push(plate_parts(c, px, py, ps, false, Some("300")));
    v.push(el("分類 100"));
    v.push(plate_parts(c, px, py, ps, false, Some("100")));
    for (i, s) in ["三菱 デリカ D:5", "ディーゼル", "約2.3L"].iter().enumerate() {
        v.push(el(&format!("札 {s}")));
        v.push(tag(c, 1040.0, 410.0 + 80.0 * i as f64, s, "sm", &p.text).0);
    }
    for i in 0..8 {
        v.push(el(&format!("席 {}", i + 1)));
        v.push(seat_icon(c, sx + step * i as f64, sy));
    }
    // 「手放しました」の札は 2026-11-30 に外した (掛け合いの台本では、車を手放したことは場面 19 の最後に持ち主の肉声で言う)
    Part { body: v.join("\n"), ..Default::default() }
}

/// 01 場面 3 の終わり: 書類・写真・絵の 3 枚のカード (写真は部品に載せられないので、描いた印で表す) と、右下の画面の注釈
pub fn m_3_cards(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let (cw, ch, gap, cy) = (400.0, 300.0, 140.0, 250.0);
    let x0 = (1920.0 - (cw * 3.0 + gap * 2.0)) / 2.0;
    let card = |i: usize| rect(x0 + (cw + gap) * i as f64, cy, cw, ch, RectOpts { fill: Some(&p.surface), rx: Some(t.radius.all), ..Default::default() });
    let label = |i: usize, s: &str| svg_text(x0 + (cw + gap) * i as f64 + cw / 2.0, cy + ch + 64.0, s, &type_style("sm"), &tf(&p.text).anchor(Anchor::Middle));
    let thin = t.stroke.dimension;
    let mut v = Vec::new();
    // 1 枚目 書類: 紙の枠と行
    v.push(el("カード 書類"));
    v.push(card(0));
    let (dx, dy) = (x0 + 110.0, cy + 40.0);
    v.push(rect(dx, dy, 180.0, 220.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(thin), ..Default::default() }));
    for k in 0..6 {
        let y = dy + 36.0 + 32.0 * k as f64;
        v.push(line(dx + 24.0, y, dx + if k % 2 == 0 { 156.0 } else { 120.0 }, y, &p.text_muted, thin, ""));
    }
    v.push(label(0, "書類"));
    // 2 枚目 写真: 写真の枠の印 (山と丸)
    let x1 = x0 + cw + gap;
    v.push(el("カード 写真"));
    v.push(card(1));
    let (fx, fy, fw, fh) = (x1 + 80.0, cy + 60.0, 240.0, 180.0);
    v.push(rect(fx, fy, fw, fh, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(t.stroke.rule), ..Default::default() }));
    v.push(format!(
        "<polyline points=\"{},{} {},{} {},{} {},{} {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"/>",
        fx + 20.0,
        fy + fh - 24.0,
        fx + 90.0,
        fy + 80.0,
        fx + 140.0,
        fy + 130.0,
        fx + 175.0,
        fy + 100.0,
        fx + fw - 20.0,
        fy + fh - 24.0,
        p.text,
        t.stroke.rule
    ));
    v.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"18\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>", fx + fw - 56.0, fy + 48.0, p.text, t.stroke.rule));
    v.push(label(1, "写真"));
    // 3 枚目 絵: 小さな横の線画
    let x2 = x0 + (cw + gap) * 2.0;
    v.push(el("カード 絵"));
    v.push(card(2));
    v.push(delica_side(c, x2 + 35.0, cy + 230.0, 0.07));
    v.push(label(2, "描き起こした絵"));
    Part { body: v.join("\n"), ..Default::default() }
}
