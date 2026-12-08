//! 01 の動きの計画 (design/motion/01.md) の部品 (場面 s17_19)。要素は el("名前") で分け、design/reveal/01/s17_19.toml で出す時刻と形を決める
//!
//! 図を縮めて隅に寄せる (corner)・まとめて消す・まとめて薄くする所は、要素が多いと道具が 0.1 秒ずつずらしてしまう。
//! そこで、前の絵の最後の形を 1 つの要素にした部品へカットで替え (見た目は同じ絵)、その要素を 1 回だけ動かす。
use super::kit::*;
use crate::edit::reveal::{self, Enter};
use crate::scenes::{Scene, table_of};

pub const PARTS: &[Scene] = &[
    Scene { id: "m-17-pile", title: "書類の山 (01 場面 17 のスマッシュカット。描き起こし。写真の doc-pile の代わり)", make: m17_pile },
    Scene { id: "m-17-pen", title: "書類の山の写真に赤ペン (「単純」を消して「書類は多め」。重ねる層。01 場面 17。2026-11-29)", make: m17_pen },
    Scene { id: "m-17-intro", title: "手続き: 構造変更・古い情報・2025年4月 (動き。01 場面 17 の 1〜5 文)", make: m17_intro },
    Scene { id: "m-17-flow-a", title: "手続きの流れ図 (切る前。01 場面 17 の 6〜7 文)", make: m17_flow_a },
    Scene { id: "m-17-flow", title: "手続きの流れ図 (切ったあと。01 場面 17 の 8〜11 文)", make: m17_flow },
    Scene { id: "m-17-route", title: "道のりと 15 日の帯 (01 場面 17 の 12〜14 文)", make: m17_route },
    Scene { id: "m-17-flow2", title: "流れ図の出し直し・予約と座席の入れ替え (01 場面 17 の 15 文)", make: m17_flow2 },
    Scene { id: "m-17-etc", title: "ETC の再セットアップ (01 場面 17 の 16〜17 文)", make: m17_etc },
    Scene { id: "m-17-toll", title: "料金所の前にセットアップ (01 場面 17 の 18 文)", make: m17_toll },
    Scene { id: "m-17-booking", title: "検査の予約の枠 (01 場面 17 の 19〜20 文)", make: m17_booking },
    Scene { id: "m-17b-cost", title: "かかったお金の表 (01 場面 17b の 1〜9 文)", make: m17b_cost },
    Scene { id: "m-17b-tax", title: "自動車税の年度の帯 (01 場面 17b の 10〜14 文)", make: m17b_tax },
    Scene { id: "m-18-ledger", title: "トドロクの台帳 (デモの値。01 場面 18 の 1〜4 文)", make: m18_ledger },
    Scene { id: "m-18-screen", title: "トドロクの重量分布計算書 (デモの値。01 場面 18 の 5〜8 文)", make: m18_screen },
    Scene { id: "m-19-sum", title: "まとめの 4 マス (01 場面 19 の 1〜7 文)", make: m19_sum },
    Scene { id: "m-19-note", title: "場面 5 の注釈の回収 (写真の上に重ねる。白い字と薄い板。01 場面 19。2026-11-28)", make: m19_note },
    Scene { id: "m-19-check", title: "決まりは変わる・最新を確かめる (01 場面 19 の 8〜9 文)", make: m19_check },
    Scene { id: "m-19-next", title: "次の動画: ベッド (01 場面 19 の 10 文)", make: m19_next },
    Scene {
        id: "m-19-end-screen", title: "終わりの画面 (01 場面 19 の最後。2026-11-29 に「※ 硬いです」の注釈は大きい一枚 m-g-katai に移した)", make: m19_end_screen
    },
];

// ---- 組み立ての道具 ------------------------------------------------------------

/// 部品の中身: (要素の名前。None は土台, SVG)
type Els = Vec<(Option<String>, String)>;

fn put(v: &mut Els, name: &str, svg: String) {
    v.push((Some(name.to_string()), svg));
}

fn base(v: &mut Els, svg: String) {
    v.push((None, svg));
}

/// 印つきの部品にする (土台を先に、要素を後に)
fn part(v: &Els) -> Part {
    let mut out: Vec<String> = v.iter().filter(|(n, _)| n.is_none()).map(|(_, s)| s.clone()).collect();
    for (n, s) in v.iter().filter(|(n, _)| n.is_some()) {
        out.push(el(n.as_deref().unwrap_or("")));
        out.push(s.clone());
    }
    Part { body: out.join("\n"), ..Default::default() }
}

/// 最後の形を印なしの 1 枚に (f で要素ごとに直す。空を返せば消えた要素)
fn flat(v: &Els, f: impl Fn(&str, &str) -> String) -> String {
    let mut out: Vec<String> = v.iter().filter(|(n, _)| n.is_none()).map(|(_, s)| s.clone()).collect();
    for (n, s) in v.iter().filter(|(n, _)| n.is_some()) {
        let s2 = f(n.as_deref().unwrap_or(""), s);
        if !s2.is_empty() {
            out.push(s2);
        }
    }
    out.join("\n")
}

fn dimmed(s: &str) -> String {
    format!("<g opacity=\"0.35\">{s}</g>")
}

fn moved(s: &str, dx: f64, dy: f64) -> String {
    format!("<g transform=\"translate({dx} {dy})\">{s}</g>")
}

fn txt_a(x: f64, y: f64, s: &str, size: &str, fill: &str, a: Anchor) -> String {
    svg_text(x, y, s, &type_style(size), &tf(fill).anchor(a))
}

fn bold(x: f64, y: f64, s: &str, size: &str, fill: &str, a: Anchor) -> String {
    svg_text(x, y, s, &type_style(size).weight(Weight::Bold), &tf(fill).anchor(a))
}

/// 真ん中を cx に置いた札。返すのは (SVG, 左の x, 幅, 高さ)
fn tag_c(c: &Ctx, cx: f64, y: f64, text: &str, size: &str) -> (String, f64, f64, f64) {
    let w = measure(text, &type_style(size), false) + 48.0;
    let (s, w, h) = tag(c, cx - w / 2.0, y, text, size, &c.p.text);
    (s, cx - w / 2.0, w, h)
}

/// 囲みの枠を、中身の (x0, y0, x1, y1) の外に pad だけ広げて
fn box_around(c: &Ctx, x0: f64, y0: f64, x1: f64, y1: f64, pad: f64) -> String {
    callout_box(c, x0 - pad, y0 - pad, x1 - x0 + pad * 2.0, y1 - y0 + pad * 2.0)
}

/// 囲み (callout)。計画 §1.6 で全部字の色 (3px・角 4px)。紺は使わない
fn callout_box(c: &Ctx, x: f64, y: f64, w: f64, h: f64) -> String {
    rect(x, y, w, h, RectOpts { stroke: Some(&c.p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() })
}

/// 字の色の下線 (2px)。人の床の青と紺が出ている画面で、蛍光ペンの代わりに使う (計画 §1.6)
fn underline(c: &Ctx, x: f64, y: f64, w: f64) -> String {
    line(x, y, x + w, y, &c.p.text, 2.0, "")
}

// ---- 小さな絵 (car-icon・plate-mini・inspection-site・doc-icon・scale-icon など) --------------

/// 車のアイコン (横から見た線画。前が右。幅 200・高さ 96)。plate は小さなナンバー札の分類番号
fn car(c: &Ctx, x: f64, g: f64, plate: Option<&str>) -> String {
    let p = c.p;
    let sw = tokens().stroke.rule;
    let mut v = vec![format!(
        "<path d=\"M{},{} L{},{} Q{},{} {},{} L{},{} L{},{} L{},{} L{},{} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-linejoin=\"round\"/>",
        x + 6.0,
        g - 22.0,
        x + 6.0,
        g - 80.0,
        x + 8.0,
        g - 96.0,
        x + 26.0,
        g - 96.0,
        x + 140.0,
        g - 96.0,
        x + 176.0,
        g - 62.0,
        x + 196.0,
        g - 54.0,
        x + 198.0,
        g - 22.0,
        p.surface,
        p.text
    )];
    for (a, b) in [(22.0, 70.0), (80.0, 130.0)] {
        v.push(rect(x + a, g - 86.0, b - a, 22.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(1.5), rx: Some(3.0), ..Default::default() }));
    }
    v.push(format!("<polygon points=\"{},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>", x + 140.0, g - 86.0, x + 164.0, g - 64.0, x + 140.0, g - 64.0, p.bg, p.text));
    for cx in [46.0, 156.0] {
        v.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"18\" fill=\"{}\"/><circle cx=\"{}\" cy=\"{}\" r=\"7\" fill=\"{}\"/>", x + cx, g - 18.0, p.text, x + cx, g - 18.0, p.surface));
    }
    if let Some(n) = plate {
        v.push(plate_mini(c, x + 70.0, g - 58.0, 72.0, n));
    }
    v.join("\n")
}

/// 小さなナンバー札 (plate-mini)。枠と分類番号
fn plate_mini(c: &Ctx, x: f64, y: f64, w: f64, n: &str) -> String {
    format!("{}\n{}", plate_frame(c, x, y, w), plate_no(c, x, y, w, n))
}

fn plate_frame(c: &Ctx, x: f64, y: f64, w: f64) -> String {
    rect(x, y, w, w * 0.5, RectOpts { fill: Some(&c.p.surface), stroke: Some(&c.p.text), sw: Some(2.0), rx: Some(4.0), ..Default::default() })
}

fn plate_no(c: &Ctx, x: f64, y: f64, w: f64, n: &str) -> String {
    let size = if w < 100.0 { "xs" } else { "sm" };
    let s = type_style(size).weight(Weight::Bold);
    svg_text(x + w / 2.0, y + w * 0.25 + s.size * 0.36, n, &s, &tf(&c.p.emphasis).anchor(Anchor::Middle))
}

/// 検査場の建物の線画 (名前は書かない)。幅 300
fn site(c: &Ctx, x: f64, g: f64) -> String {
    let p = c.p;
    let sw = tokens().stroke.rule;
    let mut v = vec![
        format!(
            "<polyline points=\"{},{} {},{} {},{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-linejoin=\"round\"/>",
            x - 16.0,
            g - 150.0,
            x + 150.0,
            g - 200.0,
            x + 316.0,
            g - 150.0,
            p.text
        ),
        rect(x, g - 150.0, 300.0, 150.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(sw), rx: Some(0.0), ..Default::default() }),
        rect(x + 60.0, g - 112.0, 180.0, 112.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(1.5), rx: Some(0.0), ..Default::default() }),
    ];
    for i in 1..4 {
        let yy = g - 112.0 + i as f64 * 28.0;
        v.push(line(x + 60.0, yy, x + 240.0, yy, &p.text_muted, 1.5, ""));
    }
    v.push(txt_a(x + 150.0, g + 40.0, "検査場", "xs", &p.text_muted, Anchor::Middle));
    v.join("\n")
}

/// 小さな書類のアイコン (doc-icon)。(x, y) は左上、40×52
fn doc_icon(c: &Ctx, x: f64, y: f64) -> String {
    let p = c.p;
    let mut v = vec![rect(x, y, 40.0, 52.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), rx: Some(3.0), ..Default::default() })];
    for i in 0..3 {
        let yy = y + 14.0 + i as f64 * 10.0;
        v.push(line(x + 8.0, yy, x + 32.0, yy, &p.text_muted, 1.5, ""));
    }
    v.join("\n")
}

/// 小さな量りのアイコン (scale-icon)。(cx, g) は台の真ん中と下の端
fn scale_icon(c: &Ctx, cx: f64, g: f64) -> String {
    let p = c.p;
    format!(
        "{}\n{}\n<circle cx=\"{cx}\" cy=\"{}\" r=\"20\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/>\n{}",
        rect(cx - 50.0, g - 14.0, 100.0, 14.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), rx: Some(3.0), ..Default::default() }),
        line(cx, g - 14.0, cx, g - 26.0, &p.text, 2.0, ""),
        g - 46.0,
        p.surface,
        p.text,
        line(cx, g - 46.0, cx + 10.0, g - 58.0, &p.text, 2.0, "")
    )
}

/// 家の印 (家の形の五角形)
fn house(c: &Ctx, cx: f64, g: f64) -> String {
    let p = c.p;
    format!(
        "<polygon points=\"{},{} {},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"3\" stroke-linejoin=\"round\"/>\n{}",
        cx - 40.0,
        g,
        cx - 40.0,
        g - 50.0,
        cx,
        g - 84.0,
        cx + 40.0,
        g - 50.0,
        cx + 40.0,
        g,
        p.surface,
        p.text,
        txt_a(cx, g + 40.0, "家", "xs", &p.text_muted, Anchor::Middle)
    )
}

/// 表紙を模した枠 (doc-cover)。題は 1〜2 行
fn doc_cover(c: &Ctx, x: f64, y: f64, w: f64, h: f64, title: &[&str], sub: Option<&str>) -> String {
    let p = c.p;
    let mut v = vec![rect(x, y, w, h, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(2.0), ..Default::default() })];
    let mut yy = y + 80.0;
    for t in title {
        v.push(bold(x + w / 2.0, yy, t, "md", &p.text, Anchor::Middle));
        yy += 64.0;
    }
    if let Some(s) = sub {
        v.push(txt_a(x + w / 2.0, yy + 6.0, s, "sm", &p.text, Anchor::Middle));
        yy += 50.0;
    }
    for i in 0..4 {
        let ly = yy + 10.0 + i as f64 * 26.0;
        if ly > y + h - 20.0 {
            break;
        }
        v.push(line(x + 40.0, ly, x + w - 40.0, ly, &p.text_muted, 1.5, ""));
    }
    v.join("\n")
}

// ---- 場面 17: 手続きの流れ ------------------------------------------------------

/// 17 の 1〜5 文: 見出し・車と検査場・古い情報のカード・札
fn intro_els(c: &Ctx) -> Els {
    let p = c.p;
    let mut v = Els::new();
    let (h, _, _, _) = tag_c(c, 960.0, 170.0, "構造変更", "md");
    put(&mut v, "見出し", h);
    put(&mut v, "車", car(c, 160.0, 450.0, Some("300")));
    put(&mut v, "検査場", site(c, 880.0, 450.0));
    // 古い情報のカード (薄い字のメモ)
    let (cx, cy, cw, ch) = (1300.0, 270.0, 480.0, 190.0);
    let ss = type_style("md");
    let card = [
        rect(cx, cy, cw, ch, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(1.5), dash: Some("8 6"), ..Default::default() }),
        txt(cx + 32.0, cy + 52.0, "古い情報", "xs", &p.text_muted),
        svg_text(cx + 32.0, cy + 128.0, "事前の審査が要る", &ss, &tf(&p.text_muted)),
    ];
    put(&mut v, "古い情報のカード", card.join("\n"));
    let tw = measure("事前の審査が要る", &ss, false);
    put(&mut v, "カードの蛍光ペン", highlighter(c, cx + 28.0, cy + 108.0, tw + 8.0, 28.0));
    // 下の段の札
    let (t1, w1, _) = tag(c, 160.0, 560.0, "2025年4月〜", "md", &p.text);
    put(&mut v, "2025年4月〜", t1);
    let x2 = 160.0 + w1 + 80.0;
    let (t2, w2, h2) = tag(c, x2, 560.0, "乗用車 →", "md", &p.text);
    put(&mut v, "乗用車 →", t2);
    let (t3, w3, _) = tag(c, x2 + w2 + 16.0, 560.0, "3.5t 以下の貨物", "md", &p.text);
    put(&mut v, "3.5t 以下の貨物", t3);
    put(&mut v, "札の囲み", box_around(c, x2, 560.0, x2 + w2 + 16.0 + w3, 560.0 + h2, 14.0));
    put(&mut v, "カードの取り消し線", strike(c, cx + 24.0, cy + 112.0, cx + 40.0 + tw));
    v
}

fn m17_intro(c: &Ctx) -> Part {
    part(&intro_els(c))
}

const FX0: f64 = 130.0;
// 2026-11-28: 箱を 6 つにした (検査場の機械で車検証の QR を読む箱を足した。適合性の書面は「求められることがある」ので箱にせず注記) ので狭く
const FW: f64 = 250.0;
const FG: f64 = 30.0;
const FY: f64 = 400.0;
const FH: f64 = 120.0;

fn fx(i: usize) -> f64 {
    FX0 + i as f64 * (FW + FG)
}

fn steps(i: usize) -> &'static [&'static str] {
    [&["事前の", "書類審査"][..], &["予約"], &["座席を外す・", "仕切り"], &["機械で QR・", "書類が出る"], &["構造等", "変更検査"], &["変更登録"]][i]
}

/// 流れ図の箱。bright = 明るい (強調の紺の枠)、そうでなければ薄い。x は左の端
fn flow_box(c: &Ctx, i: usize, x: f64, bright: bool) -> String {
    let p = c.p;
    let lines = steps(i);
    let mut v = vec![rect(x, FY, FW, FH, RectOpts { fill: Some(&p.surface), stroke: if bright { Some(&p.text) } else { None }, sw: Some(3.0), ..Default::default() })];
    let n = lines.len() as f64;
    for (k, l) in lines.iter().enumerate() {
        let y = FY + FH / 2.0 + 13.0 + (k as f64 - (n - 1.0) / 2.0) * 46.0;
        v.push(txt_a(x + FW / 2.0, y, l, "sm", &p.text, Anchor::Middle));
    }
    let s = v.join("\n");
    if bright { s } else { dimmed(&s) }
}

fn flow_dim_all(c: &Ctx) -> String {
    (0..6).map(|i| flow_box(c, i, fx(i), false)).collect::<Vec<_>>().join("\n")
}

fn flow_strike(c: &Ctx) -> String {
    strike(c, fx(0) + 22.0, FY + FH / 2.0, fx(0) + FW - 22.0)
}

fn flow_arrows(c: &Ctx) -> String {
    (0..5).map(|i| arrow(fx(i) + FW + 4.0, FY + FH / 2.0, fx(i + 1) - 4.0, FY + FH / 2.0, &c.p.text_muted, tokens().stroke.dimension)).collect::<Vec<_>>().join("\n")
}

const PLATE_X: f64 = 130.0 + 4.0 * 340.0 + 90.0;
const PLATE_Y: f64 = 560.0;

/// 17 の 8〜11 文の流れ図 (切ったあと)
fn flow_els(c: &Ctx) -> Els {
    let p = c.p;
    let mut v = Els::new();
    base(&mut v, plate_frame(c, PLATE_X, PLATE_Y, 120.0));
    put(&mut v, "箱", flow_dim_all(c));
    put(&mut v, "取り消し線", flow_strike(c));
    put(&mut v, "矢印", flow_arrows(c));
    put(&mut v, "明 座席", flow_box(c, 2, fx(2), true));
    put(&mut v, "明 QR", flow_box(c, 3, fx(3), true));
    put(&mut v, "書類", format!("{}\n{}", doc_icon(c, fx(3) + FW / 2.0 - 60.0, FY + FH + 34.0), txt(fx(3) + FW / 2.0 - 8.0, FY + FH + 72.0, "記入済み", "xs", &p.text_muted)));
    put(&mut v, "明 予約", flow_box(c, 1, fx(1), true));
    // 適合性の書面は必須ではない (持ち主「出さなかったときもある」、2026-11-28) ので、箱にせず予約の下に注記
    put(&mut v, "明 書面", txt(fx(1), FY + FH + 150.0, "※ 当日、基準に合うと示す書面を求められることがある", "xs", &p.text_muted));
    put(&mut v, "明 検査", flow_box(c, 4, fx(4), true));
    put(&mut v, "量り", scale_icon(c, fx(4) + FW / 2.0, FY + FH + 96.0));
    put(&mut v, "明 登録", flow_box(c, 5, fx(5), true));
    put(&mut v, "ナンバー 300", plate_no(c, PLATE_X, PLATE_Y, 120.0, "300"));
    put(&mut v, "ナンバー 100", plate_no(c, PLATE_X, PLATE_Y, 120.0, "100"));
    put(&mut v, "検査の囲み", box_around(c, fx(4), FY, fx(4) + FW, FY + FH, 10.0));
    let (t, _, _, th) = tag_c(c, fx(4) + FW / 2.0, 230.0, "2026年3月16日", "sm");
    put(&mut v, "検査の日", t);
    put(&mut v, "検査の日の矢印", arrow(fx(4) + FW / 2.0, 230.0 + th + 6.0, fx(4) + FW / 2.0, FY - 16.0, &p.text, tokens().stroke.dimension));
    v
}

/// 流れ図の最後の形 (17-11 の後)
fn flow_final(c: &Ctx) -> String {
    flat(&flow_els(c), |n, s| if n == "ナンバー 300" { String::new() } else { s.to_string() })
}

fn m17_flow_a(c: &Ctx) -> Part {
    let intro = flat(&intro_els(c), |n, s| if n == "古い情報のカード" || n == "カードの蛍光ペン" { dimmed(s) } else { s.to_string() });
    let mut v = Els::new();
    put(&mut v, "前の絵", intro);
    put(&mut v, "箱", flow_dim_all(c));
    put(&mut v, "取り消し線", flow_strike(c));
    put(&mut v, "矢印", flow_arrows(c));
    part(&v)
}

fn m17_flow(c: &Ctx) -> Part {
    part(&flow_els(c))
}

/// 左下に寄せる流れ図: (dx, dy, 倍率)。reveal/01/s17_19.toml の to(dx, dy, s) と同じ値 (テストで寄せる先を確かめる)
const FLOW_CORNER: (f64, f64, f64) = (-535.0, 234.0, 0.35); // 2026-11-29: 流れ図の高さが変わって真ん中が (965, 450) になったので、寄せる先 (430, 684) に合わせ直した

fn corner(svg: &str, k: (f64, f64, f64)) -> String {
    reveal::apply(svg, &Enter::To(k.0, k.1, k.2), 1.0)
}

const ROAD_Y: f64 = 560.0;

fn route_els(c: &Ctx) -> Els {
    let p = c.p;
    let mut v = Els::new();
    put(&mut v, "流れ図", flow_final(c));
    put(&mut v, "家と検査場", format!("{}\n{}", house(c, 250.0, ROAD_Y), site(c, 1500.0, ROAD_Y)));
    put(&mut v, "道", line(300.0, ROAD_Y, 1490.0, ROAD_Y, &p.text, 3.0, ""));
    put(&mut v, "車", car(c, 320.0, ROAD_Y - 4.0, Some("300")));
    let (t, tx, tw, th) = tag_c(c, 900.0, ROAD_Y + 30.0, "仮ナンバー", "sm");
    put(&mut v, "仮ナンバー", t);
    put(&mut v, "仮ナンバーの取り消し線", strike(c, tx + 16.0, ROAD_Y + 30.0 + th / 2.0, tx + tw - 16.0));
    // 15 マスの日の帯 (day-strip)
    let (sx, sy, cw) = (780.0, 210.0, 60.0); // 上半分 (字幕と左下の流れ図に重ねない)
    let mut strip = Vec::new();
    for i in 0..15 {
        strip.push(rect(sx + i as f64 * cw + 2.0, sy, cw - 4.0, 56.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(1.5), rx: Some(3.0), ..Default::default() }));
    }
    strip.push(txt_a(sx - 20.0, sy + 40.0, "改造", "sm", &p.text, Anchor::End));
    put(&mut v, "日の帯", strip.join("\n"));
    let bx1 = sx + 15.0 * cw;
    put(
        &mut v,
        "括弧",
        [
            line(sx, sy - 24.0, bx1, sy - 24.0, &p.text, 1.5, ""),
            line(sx, sy - 24.0, sx, sy - 8.0, &p.text, 1.5, ""),
            line(bx1, sy - 24.0, bx1, sy - 8.0, &p.text, 1.5, ""),
            txt_a((sx + bx1) / 2.0, sy - 38.0, "15 日以内", "sm", &p.text, Anchor::Middle),
        ]
        .join("\n"),
    );
    put(&mut v, "検査", bold(bx1 + 18.0, sy + 40.0, "検査", "sm", &p.text, Anchor::Start));
    put(&mut v, "67条", txt_a(bx1, sy + 110.0, "道路運送車両法 67条", "xs", &p.text_muted, Anchor::End));
    v
}

fn m17_route(c: &Ctx) -> Part {
    part(&route_els(c))
}

fn m17_flow2(c: &Ctx) -> Part {
    let route = flat(&route_els(c), |n, s| match n {
        "流れ図" => corner(s, FLOW_CORNER),
        "車" => moved(s, 1000.0, 0.0),
        _ => s.to_string(),
    });
    let mut v = Els::new();
    put(&mut v, "前の絵", route);
    let rest = [flow_box(c, 0, fx(0), false), flow_strike(c), flow_box(c, 3, fx(3), true), flow_box(c, 4, fx(4), true), flow_box(c, 5, fx(5), true), flow_arrows(c)];
    put(&mut v, "流れ図", rest.join("\n"));
    put(&mut v, "箱 座席", flow_box(c, 2, fx(2), true));
    put(&mut v, "箱 予約", flow_box(c, 1, fx(1), true));
    part(&v)
}

fn m17_etc(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = Els::new();
    // ETC の車載器の線画 (etc-unit)
    let (ux, uy) = (200.0, 270.0);
    base(
        &mut v,
        [
            rect(ux, uy, 440.0, 170.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), rx: Some(16.0), ..Default::default() }),
            rect(ux + 40.0, uy + 112.0, 300.0, 14.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(1.5), rx: Some(3.0), ..Default::default() }),
            format!("<circle cx=\"{}\" cy=\"{}\" r=\"10\" fill=\"{}\"/>", ux + 390.0, uy + 50.0, p.people),
            txt(ux + 40.0, uy + 70.0, "ETC 車載器", "sm", &p.text),
            line(ux + 440.0, uy + 85.0, 860.0, uy + 85.0, &p.text_muted, 1.5, " stroke-dasharray=\"8 6\""),
        ]
        .join("\n"),
    );
    // ナンバーの枠 (300 → 100)
    let (px, py, k) = (880.0, 270.0, 1.0);
    base(&mut v, crate::svg::plate_parts(c, px, py, k, true, None));
    put(&mut v, "300", crate::svg::plate_parts(c, px, py, k, false, Some("300")));
    put(&mut v, "100", crate::svg::plate_parts(c, px, py, k, false, Some("100")));
    let (t, w, h) = tag(c, ux, 560.0, "再セットアップ", "md", &p.text);
    put(&mut v, "再セットアップ", t);
    put(&mut v, "再セットアップの囲み", box_around(c, ux, 560.0, ux + w, 560.0 + h, 14.0));
    put(&mut v, "利用規程", doc_cover(c, 1320.0, 230.0, 440.0, 500.0, &["ETCシステム", "利用規程"], Some("第4条3項")));
    part(&v)
}

/// 料金所の線画 (tollgate。真横から)。x は屋根の柱の左
fn tollgate(c: &Ctx, x: f64, g: f64) -> String {
    let p = c.p;
    [
        rect(x - 40.0, g - 300.0, 420.0, 36.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() }),
        line(x, g - 264.0, x, g, &p.text, 3.0, ""),
        line(x + 340.0, g - 264.0, x + 340.0, g, &p.text, 3.0, ""),
        rect(x + 120.0, g - 170.0, 100.0, 170.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() }),
        rect(x + 136.0, g - 150.0, 68.0, 50.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(1.5), rx: Some(3.0), ..Default::default() }),
        line(x + 120.0, g - 90.0, x - 60.0, g - 90.0, &p.text, 6.0, ""),
        txt_a(x + 170.0, g - 316.0, "ETC", "sm", &p.text, Anchor::Middle),
    ]
    .join("\n")
}

fn m17_toll(c: &Ctx) -> Part {
    let p = c.p;
    let g = 520.0;
    let mut v = Els::new();
    base(&mut v, format!("{}\n{}", line(140.0, g, 1780.0, g, &p.text_muted, 3.0, ""), tollgate(c, 1180.0, g)));
    put(&mut v, "車", car(c, 200.0, g - 2.0, Some("100")));
    let (t, w, h) = tag(c, 200.0, 590.0, "ETC で乗る前に、セットアップ店に頼む", "md", &p.text);
    put(&mut v, "セットアップ店", t);
    put(&mut v, "チェック", check(c, 200.0 + w + 24.0, 590.0 + h / 2.0 - 20.0));
    part(&v)
}

fn m17_booking(c: &Ctx) -> Part {
    let p = c.p;
    let (x0, y0, cw, ch) = (600.0, 300.0, 220.0, 100.0);
    let days = ["当日", "翌日", "2 日後", "3 日後", "4 日後"];
    let rounds = ["1R", "2R", "3R", "4R"];
    let mut v = Els::new();
    let mut b = vec![txt(x0, 220.0, "検査の予約", "sm", &p.text)];
    for (j, d) in days.iter().enumerate() {
        b.push(txt_a(x0 + (j as f64 + 0.5) * cw, y0 - 20.0, d, "xs", &p.text_muted, Anchor::Middle));
    }
    for (i, r) in rounds.iter().enumerate() {
        b.push(txt_a(x0 - 24.0, y0 + (i as f64 + 0.5) * ch + 10.0, r, "xs", &p.text_muted, Anchor::End));
        for j in 0..days.len() {
            b.push(rect(x0 + j as f64 * cw + 4.0, y0 + i as f64 * ch + 4.0, cw - 8.0, ch - 8.0, RectOpts { stroke: Some(&p.text_muted), sw: Some(1.5), ..Default::default() }));
        }
    }
    base(&mut v, b.join("\n"));
    let full = |i: usize, j: usize| {
        format!(
            "{}\n{}",
            rect(x0 + j as f64 * cw + 4.0, y0 + i as f64 * ch + 4.0, cw - 8.0, ch - 8.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text_muted), sw: Some(1.5), ..Default::default() }),
            txt_a(x0 + (j as f64 + 0.5) * cw, y0 + (i as f64 + 0.5) * ch + 12.0, "満", "sm", &p.text_muted, Anchor::Middle)
        )
    };
    put(&mut v, "満 当日の朝", full(0, 0));
    for (j, d) in days.iter().enumerate() {
        let cells: Vec<String> = (0..rounds.len()).filter(|&i| !(i == 0 && j == 0)).map(|i| full(i, j)).collect();
        put(&mut v, &format!("満 {d}"), cells.join("\n"));
    }
    put(&mut v, "当日の囲み", box_around(c, x0 + 4.0, y0 + 4.0, x0 + cw - 4.0, y0 + ch * 4.0 - 4.0, 6.0));
    put(
        &mut v,
        "空き",
        format!(
            "{}\n{}",
            rect(x0 + 4.0, y0 + 4.0, cw - 8.0, ch - 8.0, RectOpts { fill: Some(&p.people), stroke: Some(&p.text), sw: Some(1.5), ..Default::default() }),
            bold(x0 + cw / 2.0, y0 + ch / 2.0 + 12.0, "空き", "sm", &p.text, Anchor::Middle)
        ),
    );
    put(&mut v, "空きのチェック", check(c, x0 + cw - 56.0, y0 + ch / 2.0 - 20.0));
    part(&v)
}

// ---- 場面 17b: かかったお金 ------------------------------------------------------

/// 費用の表 (額は scenes.rs の table_of("table-cost") から。台本の数を読む)
fn cost_els(c: &Ctx) -> Els {
    let p = c.p;
    let tb = table_of("table-cost").expect("table-cost");
    let (x0, y0, pw) = (400.0, 148.0, 1120.0);
    let (lx, rx) = (x0 + 48.0, x0 + pw - 48.0);
    let mut v = Els::new();
    base(&mut v, rect(x0, y0, pw, 502.0, RectOpts { fill: Some(&p.surface), ..Default::default() }));
    put(
        &mut v,
        "見出し",
        [
            txt(lx, y0 + 60.0, tb.head[0], "sm", &p.text_muted),
            txt_a(rx, y0 + 60.0, tb.head[1], "sm", &p.text_muted, Anchor::End),
            line(lx, y0 + 80.0, rx, y0 + 80.0, &p.text_muted, tokens().stroke.hairline, ""),
        ]
        .join("\n"),
    );
    put(&mut v, "2026年3月の額", txt_a(x0 + pw, y0 + 538.0, "2026 年 3 月の額", "xs", &p.text_muted, Anchor::End));
    let names = ["検査手数料", "登録手数料", "ナンバー", "重量税", "自賠責"];
    let grid = tokens().color.opacity.grid_line;
    for (k, row) in tb.rows.iter().enumerate() {
        let top = y0 + 88.0 + 64.0 * k as f64;
        let by = top + 44.0;
        let label = if k == 4 { "自賠責 (貨物に入り直し)".to_string() } else { cell_text(&row[0]) };
        let lab = txt(lx, by, &label, "md", &p.text);
        let val = format!(
            "{}\n{}",
            svg_text(rx, by, &cell_text(&row[1]), &type_style("md"), &tf(&p.text).anchor(Anchor::End).tabular()),
            line(lx, top + 60.0, rx, top + 60.0, &p.text, tokens().stroke.hairline, &format!(" opacity=\"{grid}\""))
        );
        match k {
            // 登録とナンバーは行ごと 1 つ
            1 | 2 => put(&mut v, &format!("{} 行", names[k]), format!("{lab}\n{val}")),
            _ => {
                put(&mut v, names[k], lab);
                if k == 4 {
                    let w = measure(&label, &type_style("md"), false);
                    put(&mut v, "12か月なら", txt(lx + w + 20.0, by, "12か月なら", "sm", &p.text_muted));
                }
                put(&mut v, &format!("{} 額", names[k]), val);
            }
        }
    }
    let ay = y0 + 88.0 + 64.0 * 5.0;
    let an = tb.answer.as_ref().expect("答えの行");
    let total = cell_text(&an[1]);
    put(&mut v, "合計", format!("{}\n{}", line(lx, ay, rx, ay, &p.text, tokens().stroke.rule, ""), bold(lx, ay + 64.0, &cell_text(&an[0]), "lg", &p.text, Anchor::Start)));
    // 数え上げは字の中の数を順に替えるので、1 字ずつの枠 (tabular) にしない
    put(&mut v, "合計 額", bold(rx, ay + 64.0, &total, "lg", &p.emphasis, Anchor::End));
    let tw = measure(&total, &type_style("lg").weight(Weight::Bold), false);
    put(&mut v, "合計の蛍光ペン", highlighter(c, rx - tw - 8.0, ay + 36.0, tw + 16.0, 34.0));
    put(&mut v, "仕切りの材料", txt(lx, y0 + 592.0, "仕切りの材料", "sm", &p.text_muted));
    put(&mut v, "数千円", txt_a(rx, y0 + 592.0, "数千円 (見込み)", "sm", &p.text_muted, Anchor::End));
    v
}

fn m17b_cost(c: &Ctx) -> Part {
    part(&cost_els(c))
}

/// 左下に寄せる表: (dx, dy, 倍率)。reveal/01/s17_19.toml の to(dx, dy, s) と同じ値
#[cfg_attr(not(test), allow(dead_code))] // 値は toml に書く。ここではテストで寄せる先を確かめるだけ
const TABLE_CORNER: (f64, f64, f64) = (-646.0, 184.0, 0.4);

fn m17b_tax(c: &Ctx) -> Part {
    let p = c.p;
    let els = cost_els(c);
    let mut v = Els::new();
    put(&mut v, "表", flat(&els, |n, s| if n.starts_with("注釈") { String::new() } else { s.to_string() }));
    let (t, _, _, _) = tag_c(c, 1180.0, 160.0, "自動車税", "md");
    put(&mut v, "自動車税", t);
    // 年度の帯 (fy-bar): 4 月 → 3 月の 12 マス
    let (bx, by, mw, bh) = (660.0, 420.0, 70.0, 60.0);
    let bx1 = bx + 12.0 * mw;
    let mut bar = vec![rect(bx, by, 12.0 * mw, bh, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() })];
    for i in 1..12 {
        bar.push(line(bx + i as f64 * mw, by + 8.0, bx + i as f64 * mw, by + bh - 8.0, &p.text_muted, 1.5, ""));
    }
    bar.push(txt_a(bx + mw / 2.0, by + bh + 40.0, "4月", "xs", &p.text_muted, Anchor::Middle));
    bar.push(txt_a(bx1 - mw / 2.0, by + bh + 40.0, "3月", "xs", &p.text_muted, Anchor::Middle));
    bar.push(txt_a(bx + 6.0 * mw, by + bh + 40.0, "今の年度", "xs", &p.text_muted, Anchor::Middle));
    put(&mut v, "年度の帯", bar.join("\n"));
    let mx = bx1 - mw / 2.0;
    put(
        &mut v,
        "用途を変えた月",
        format!(
            "<polygon points=\"{},{} {},{} {},{}\" fill=\"{}\"/>\n{}",
            mx - 12.0,
            by - 26.0,
            mx + 12.0,
            by - 26.0,
            mx,
            by - 6.0,
            p.emphasis,
            txt_a(bx1, by - 40.0, "用途を変えた月", "xs", &p.emphasis, Anchor::End)
        ),
    );
    put(&mut v, "精算なし", tag(c, 1060.0, 250.0, "精算なし", "sm", &p.text).0);
    // 2026-11-29: 矢印 (x 940) が「円」の字に重なっていたので、字は矢印の左で右揃えにした
    put(&mut v, "乗用 45,000円", format!("{}\n{}", txt_a(916.0, 330.0, "乗用 45,000 円", "sm", &p.text, Anchor::End), arrow(940.0, by - 10.0, 940.0, 270.0, &p.text, 3.0)));
    put(&mut v, "戻りの取り消し線", strike(c, 900.0, 340.0, 980.0));
    put(&mut v, "4月1日の線", line(bx1, by - 20.0, bx1, by + bh + 80.0, &p.text, 3.0, ""));
    put(&mut v, "4月1日の矢印", arrow(bx1 - 10.0, 700.0, bx1 - 320.0, 700.0, &p.emphasis, 3.0));
    put(&mut v, "4月1日より前に", tag(c, bx1 - 330.0, 600.0, "4月1日より前に", "sm", &p.text).0);
    put(
        &mut v,
        "次の年度",
        [
            rect(bx1 + 10.0, by, 1790.0 - bx1 - 10.0, bh, RectOpts { fill: Some(&p.cargo), stroke: Some(&p.text), sw: Some(3.0), rx: Some(4.0), ..Default::default() }),
            txt_a((bx1 + 1790.0) / 2.0, by + bh + 40.0, "次の年度", "xs", &p.text_muted, Anchor::Middle),
        ]
        .join("\n"),
    );
    put(&mut v, "貨物 8,000円", txt(bx1 + 24.0, by + 42.0, "貨物 8,000円", "sm", &p.text));
    part(&v)
}

// ---- 場面 18: トドロク ---------------------------------------------------------

fn m18_ledger(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = Els::new();
    put(&mut v, "流れ図 小", format!("<g transform=\"translate(960 450) scale(0.5) translate(-960 -423)\">{}</g>", flow_final(c)));
    let (x, y, sw, sh) = (240.0, 150.0, 1440.0, 600.0);
    put(
        &mut v,
        "画面",
        [
            rect(x, y, sw, sh, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(1.5), ..Default::default() }),
            rect(x, y, sw, 64.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(1.5), ..Default::default() }),
            txt(x + 40.0, y + 116.0, "工程", "xs", &p.text_muted),
            txt(x + 520.0, y + 116.0, "窓口", "xs", &p.text_muted),
            txt(x + 800.0, y + 116.0, "持ち物", "xs", &p.text_muted),
            txt(x + 1260.0, y + 116.0, "現金", "xs", &p.text_muted),
            line(x + 32.0, y + 132.0, x + sw - 32.0, y + 132.0, &p.text_muted, 1.5, ""),
        ]
        .join("\n"),
    );
    put(&mut v, "トドロク", format!("{}\n{}", bold(x + 32.0, y + 44.0, "トドロク", "sm", &p.text, Anchor::Start), txt(x + 220.0, y + 44.0, "tk.doany.io", "sm", &p.text_muted)));
    let rows = [
        ("仕入れ", "—", "—", false),
        ("検査の予約", "予約のサイト", "—", false),
        ("座席を外す・仕切り", "—", "—", false),
        ("受付機で書類を出す", "検査場", "車検証 (QR)", false),
        ("構造等変更検査", "検査場", "車検証・諸元表", true),
        ("変更登録", "運輸支局", "申請書・手数料納付書", true),
        ("販売", "—", "—", false),
    ];
    let rh = 60.0;
    for (i, (a, b, cc, cash)) in rows.iter().enumerate() {
        let by = y + 180.0 + i as f64 * rh;
        let mut r = vec![
            txt(x + 40.0, by, &format!("{}. {a}", i + 1), "sm", &p.text),
            txt(x + 520.0, by, b, "sm", &p.text),
            txt(x + 800.0, by, cc, "sm", &p.text),
            line(x + 32.0, by + 18.0, x + sw - 32.0, by + 18.0, &p.text_muted, 1.0, " opacity=\"0.4\""),
        ];
        if *cash {
            r.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"20\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/>", x + 1290.0, by - 12.0, p.cargo, p.text));
            r.push(txt_a(x + 1290.0, by - 2.0, "¥", "xs", &p.text, Anchor::Middle));
        }
        put(&mut v, &format!("工程 {}", i + 1), r.join("\n"));
    }
    put(&mut v, "持ち物の囲み", box_around(c, x + 800.0, y + 90.0, x + 1220.0, y + 180.0 + 6.0 * rh + 18.0, 10.0));
    let cy = y + 180.0 + 4.0 * rh - 12.0;
    put(&mut v, "現金の囲み", box_around(c, x + 1290.0 - 24.0, cy - 24.0, x + 1290.0 + 24.0, cy + 24.0 + rh, 10.0));
    part(&v)
}

fn m18_screen(c: &Ctx) -> Part {
    let p = c.p;
    let body = crate::svg::todoroku_screen(c).body;
    let mut v = Els::new();
    let mut named: Vec<(&str, Vec<String>)> = ["前軸", "後軸", "座席の位置", "車両総重量", "上限", "ログイン", "判定"].iter().map(|n| (*n, Vec::new())).collect();
    for l in body.lines() {
        let t = reveal::text_of(l);
        let k = if t.contains("1,140") {
            Some(0)
        } else if t.contains("1,185") {
            Some(1)
        } else if t.contains("2 列目") {
            Some(2)
        } else if t.contains("無料") {
            Some(5)
        } else if t.contains("2,340") || t.contains("最大の総重量") {
            Some(3)
        } else if t.contains("積める重さ") || t.contains("350") {
            Some(4)
        } else if t.contains("判定") || t == "OK" {
            Some(6)
        } else {
            None
        };
        // 2026-11-29: 軸の重さ・車両総重量・積める重さの数は画面に出さない (持ち主の決まり: 車両総重量などの転記値は有料の値なので、絵に数値を出さない)。欄は「— kg」にする
        let l = ["1,140 kg", "1,185 kg", "2,340 kg", "350 kg"].iter().fold(l.to_string(), |s, n| s.replace(n, "— kg"));
        match k {
            Some(i) => named[i].1.push(l.clone()),
            None => base(&mut v, l),
        }
    }
    for (n, ls) in named {
        put(&mut v, n, ls.join("\n"));
    }
    let uw = measure("tk.doany.io/tools/weight", &type_style("sm"), false);
    put(&mut v, "URL の蛍光ペン", highlighter(c, 388.0, 180.0, uw + 8.0, 24.0));
    put(&mut v, "URL への矢印", arrow(200.0, 182.0, 376.0, 182.0, &p.text, 3.0));
    part(&v)
}

// ---- 場面 19: まとめ ------------------------------------------------------------

/// 4 マス目のグラフ (part-chart の小さな版) の目盛り: 距離 km → x、額 円 → y
fn chart_x(km: f64) -> f64 {
    1060.0 + km * 0.085
}
fn chart_y(yen: f64) -> f64 {
    // 2026-11-28: 軸の下の字が字幕の板 (y 745 から) に入らないよう 712 → 682
    682.0 - yen * (200.0 / 60000.0)
}

fn sum_els(c: &Ctx) -> Els {
    let p = c.p;
    let mut v = Els::new();
    // 1 マス目: 絵 1 (横の線画とナンバー 100) と取り消しの吹き出し
    base(&mut v, crate::svg::delica_side(c, 170.0, 430.0, 0.08));
    base(&mut v, crate::svg::plate_parts(c, 600.0, 300.0, 0.5, true, Some("100")));
    let bs = type_style("sm");
    let bt = "2人乗りやないとあかん？";
    let bw = measure(bt, &bs, false) + 48.0;
    put(
        &mut v,
        "吹き出し",
        format!(
            "{}\n<path d=\"M210,226 L210,252 L240,226 Z\" fill=\"{}\"/>\n{}\n{}",
            rect(170.0, 160.0, bw, 66.0, RectOpts { fill: Some(&p.surface), ..Default::default() }),
            p.surface,
            svg_text(194.0, 206.0, bt, &bs, &tf(&p.text).opacity(tokens().color.opacity.disabled)),
            strike(c, 188.0, 193.0, 170.0 + bw - 18.0)
        ),
    );
    // 2 マス目: 乗車定員の物差し
    let (rx0, ry, rc) = (1030.0, 300.0, 90.0);
    let mut ruler = vec![];
    for n in 1..=8 {
        let x = rx0 + (n - 1) as f64 * rc;
        ruler.push(rect(x + 3.0, ry, rc - 6.0, 70.0, RectOpts { fill: Some(&p.surface), rx: Some(4.0), ..Default::default() }));
        ruler.push(txt_a(x + rc / 2.0, ry + 48.0, &n.to_string(), "sm", &p.text, Anchor::Middle));
    }
    ruler.push(line(rx0 + rc * 3.0, ry - 30.0, rx0 + rc * 3.0, ry + 100.0, &p.text, 3.0, ""));
    ruler.push(txt_a(rx0 + rc * 5.5, ry + 120.0, "乗車定員 (人)", "xs", &p.text_muted, Anchor::Middle));
    put(&mut v, "物差し", ruler.join("\n"));
    put(&mut v, "トラック", bold(rx0 + rc * 1.5, ry - 24.0, "トラック", "sm", &p.text, Anchor::Middle));
    let blue: Vec<String> = (4..=8)
        .map(|n| {
            let x = rx0 + (n - 1) as f64 * rc;
            format!(
                "{}\n{}",
                rect(x + 3.0, ry, rc - 6.0, 70.0, RectOpts { fill: Some(&p.people), rx: Some(4.0), ..Default::default() }),
                txt_a(x + rc / 2.0, ry + 48.0, &n.to_string(), "sm", &p.text, Anchor::Middle)
            )
        })
        .collect();
    put(&mut v, "4〜8 人", blue.join("\n"));
    put(&mut v, "上向きの矢印", format!("{}\n{}", arrow(rx0 + rc * 5.5, ry - 12.0, rx0 + rc * 5.5, 180.0, &p.text, 3.0), txt(rx0 + rc * 5.5 + 24.0, 220.0, "税が上がる", "xs", &p.text)));
    // 3 マス目: 税と維持費
    put(&mut v, "3 マス目の枠", callout_box(c, 150.0, 480.0, 780.0, 250.0));
    // 2026-11-28: 税だけの数をやめ、維持費 (税+自賠責) の 1 つの数に
    put(&mut v, "維持費", txt(200.0, 560.0, "維持費 (税+自賠責)", "sm", &p.text));
    put(&mut v, "約 −35,400円", bold(200.0, 650.0, "年 約 −35,400円", "lg", &p.text, Anchor::Start));
    let w2 = measure("年 約 −35,400円", &type_style("lg").weight(Weight::Bold), false);
    put(&mut v, "金額の下線", underline(c, 196.0, 666.0, w2 + 8.0));
    // 4 マス目: 高速の境目のグラフ (小さな版)
    let th = 35425.0;
    let axes = [
        line(chart_x(0.0), chart_y(0.0), chart_x(8000.0), chart_y(0.0), &p.text, 1.5, ""),
        line(chart_x(0.0), chart_y(0.0), chart_x(0.0), chart_y(60000.0), &p.text, 1.5, ""),
        line(chart_x(0.0), chart_y(th), chart_x(8000.0), chart_y(th), &p.text_muted, 1.5, " stroke-dasharray=\"8 6\""),
        txt_a(chart_x(8000.0), chart_y(th) + 34.0, "安くなる額", "xs", &p.text_muted, Anchor::End),
        txt_a(chart_x(0.0), chart_y(0.0) + 36.0, "高速の距離 (km/年)", "xs", &p.text_muted, Anchor::Start),
    ];
    base(&mut v, axes.join("\n"));
    let wk = th / 6.1;
    let hd = th / 15.2;
    // 面 (面の色) は軸と境目の破線の上に塗るので、その 2 本を面の上に引き直す
    put(
        &mut v,
        "面",
        [
            rect(chart_x(0.0), chart_y(60000.0), chart_x(wk) - chart_x(0.0), chart_y(0.0) - chart_y(60000.0), RectOpts { fill: Some(&p.surface), rx: Some(0.0), ..Default::default() }),
            line(chart_x(0.0), chart_y(0.0), chart_x(0.0), chart_y(60000.0), &p.text, 1.5, ""),
            line(chart_x(0.0), chart_y(th), chart_x(wk), chart_y(th), &p.text_muted, 1.5, " stroke-dasharray=\"8 6\""),
        ]
        .join("\n"),
    );
    put(
        &mut v,
        "平日の線",
        format!(
            "{}\n{}",
            line(chart_x(0.0), chart_y(0.0), chart_x(8000.0), chart_y(8000.0 * 6.1), &p.emphasis, 3.0, ""),
            txt_a(chart_x(8000.0), chart_y(8000.0 * 6.1) - 14.0, "平日", "xs", &p.emphasis, Anchor::End)
        ),
    );
    put(
        &mut v,
        "5,800km",
        format!("<circle cx=\"{}\" cy=\"{}\" r=\"9\" fill=\"{}\"/>\n{}", chart_x(wk), chart_y(th), p.emphasis, txt_a(chart_x(wk), chart_y(0.0) + 36.0, "5,800km", "xs", &p.emphasis, Anchor::Middle)),
    );
    // 札は面 (面の色) の上に出るので、地の色の札にする
    let vw = measure("やる価値あり", &type_style("xs"), false) + 32.0;
    put(
        &mut v,
        "やる価値あり",
        format!(
            "{}\n{}",
            rect(chart_x(0.0) + 20.0, 494.0, vw, 48.0, RectOpts { fill: Some(&p.bg), stroke: Some(&p.text), sw: Some(1.5), rx: Some(4.0), ..Default::default() }),
            txt(chart_x(0.0) + 36.0, 528.0, "やる価値あり", "xs", &p.text)
        ),
    );
    put(
        &mut v,
        "休日の線",
        format!(
            "{}\n{}",
            line(chart_x(0.0), chart_y(0.0), chart_x(60000.0 / 15.2), chart_y(60000.0), &p.text_muted, 3.0, ""),
            txt(chart_x(60000.0 / 15.2) + 12.0, chart_y(60000.0) + 28.0, "休日", "xs", &p.text_muted)
        ),
    );
    put(&mut v, "左向きの矢印", arrow(chart_x(wk) - 16.0, chart_y(th) + 24.0, chart_x(hd) + 8.0, chart_y(th) + 24.0, &p.emphasis, 3.0));
    let tx = chart_x(4200.0);
    put(&mut v, "三角の印", format!("<polygon points=\"{},{} {},{} {},{}\" fill=\"{}\"/>", tx - 12.0, chart_y(0.0) - 2.0, tx + 12.0, chart_y(0.0) - 2.0, tx, chart_y(0.0) - 22.0, p.emphasis));
    v
}

fn m19_sum(c: &Ctx) -> Part {
    part(&sum_els(c))
}

/// 場面 5 の注釈の回収「※ 何回読んでも、書いてへん」を、写真の上でも読める形 (白い字と薄い板) で。要素は「注釈」1 つ (2026-11-28)
fn m19_note(c: &Ctx) -> Part {
    let p = c.p;
    let s = type_style("sm");
    let lines = ["※ 何回読んでも、", "書いてへん"];
    let w = lines.iter().map(|l| crate::text::measure(l, &s, false)).fold(0.0, f64::max) + 40.0;
    let (x1, y0, h) = (1824.0, 600.0, 36.0 * 1.4 * 2.0 + 28.0);
    let plate = p.dark_scene.clone().unwrap_or(p.text.clone());
    let mut body = format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{plate}\" opacity=\"0.55\"/>", x1 - w, y0, w, h);
    for (i, l) in lines.iter().enumerate() {
        body.push('\n');
        body.push_str(&txt_a(x1 - 20.0, y0 + 14.0 + 36.0 + i as f64 * 36.0 * 1.4, l, "sm", &p.bg, Anchor::End));
    }
    let mut v = Els::new();
    put(&mut v, "注釈", body);
    part(&v)
}

fn m19_check(c: &Ctx) -> Part {
    let mut v = Els::new();
    put(&mut v, "4マス", flat(&sum_els(c), |n, s| if n == "注釈" { String::new() } else { s.to_string() }));
    put(&mut v, "決まりや料金は変わる", tag_c(c, 960.0, 160.0, "決まりや料金は変わる", "md").0);
    put(&mut v, "手続きの前に", tag_c(c, 960.0, 260.0, "手続きの前に、最新を確かめる", "md").0);
    let (y, w, h) = (380.0, 340.0, 300.0);
    put(&mut v, "法令", doc_cover(c, 380.0, y, w, h, &["法令"], None));
    put(&mut v, "通達", doc_cover(c, 790.0, y, w, h, &["通達"], None));
    put(&mut v, "審査事務規程", doc_cover(c, 1200.0, y, w, h, &["ナルテックの", "審査事務規程"], None));
    put(&mut v, "3 枚の下線", underline(c, 380.0, y + h + 16.0, 1160.0));
    part(&v)
}

fn m19_next(c: &Ctx) -> Part {
    let p = c.p;
    let mut v = Els::new();
    // 2026-11-29: 分解図の中の要素の印 (<!--el:…-->) と改行のせいで、edit が要素を分けたときに <g> が途中で切れて読めなかった (今まではこの部品にカットが無かった)。
    // 印を外して 1 行にまとめ、土台 1 つにする
    let bed: String = crate::svg::bed_exploded(c).body.lines().filter(|l| !l.trim_start().starts_with("<!--el:")).collect::<Vec<_>>().join("");
    base(&mut v, format!("<g transform=\"translate(330 210) scale(0.72)\">{bed}</g>"));
    put(&mut v, "次は、荷室にベッドを作る", bold(960.0, 200.0, "次は、荷室にベッドを作る", "md", &p.text, Anchor::Middle));
    put(&mut v, "VOICEVOX", txt_a(crate::svg::w() - margin(), crate::svg::h() - 144.0, &tokens().voice.credit, "xs", &p.text_muted, Anchor::End));
    part(&v)
}

/// 書類の山の写真 (doc-pile) に重ねる赤ペンの訂正 (2026-11-29、持ち主「訂正を赤ペンで書いて捨てるの海外ぽいかもね」)。
/// 左上の暗い所に白い字の「単純」 → 赤い消し線 → 右に手書きで「書類は多め」 (枚数は言い切らない)
fn m17_pen(c: &Ctx) -> Part {
    let p = c.p;
    let st = type_style("lg").weight(Weight::Bold);
    let (x, y) = (90.0, 70.0); // 左上の章の札 (y 105〜145) より上
    let w = measure("単純", &st, false);
    let mut v = Els::new();
    put(&mut v, "単純", bold(x, y, "単純", "lg", &p.bg, Anchor::Start));
    put(&mut v, "消し線", pen_strike(x - 12.0, y - 22.0, x + w + 12.0));
    put(&mut v, "書き直し", pen_text(x + w + 40.0, y + 4.0, "書類は多め", 60.0, "start"));
    part(&v)
}

/// 書類の山 (スマッシュカットの絵。字の無い紙を少しずつずらして重ねる。写真の doc-pile が無いので描き起こした、2026-11-27)
fn m17_pile(c: &Ctx) -> Part {
    let p = c.p;
    let t = tokens();
    let mut v = Vec::new();
    for i in 0..9 {
        let k = i as f64;
        // 一番下の紙の下の端は y 740 (字幕の板の上。2026-11-28 に字幕を 60px にしたので 120 上げた)
        let (x, y) = (700.0 + (k * 37.0 % 60.0) - 30.0, 440.0 - k * 34.0);
        let skew = if i % 2 == 0 { -2.0 } else { 1.5 };
        let mut sheet = rect(x, y, 520.0, 300.0, RectOpts { fill: Some(&p.surface), stroke: Some(&p.text), sw: Some(t.stroke.hairline * 2.0), rx: Some(4.0), ..Default::default() });
        for j in 0..4 {
            let ly = y + 60.0 + j as f64 * 48.0;
            sheet.push('\n');
            sheet.push_str(&line(x + 50.0, ly, x + 50.0 + if j == 3 { 220.0 } else { 420.0 }, ly, &p.text_muted, 6.0, " opacity=\"0.4\""));
        }
        v.push(format!("<g transform=\"rotate({skew} {} {})\">{sheet}</g>", x + 260.0, y + 150.0));
    }
    Part { body: v.join("\n"), ..Default::default() }
}
/// 終わりの画面 (svg::end_screen と同じ。2026-11-29 に「※ 硬いです」の注釈は大きい一枚 m-g-katai に移した)。名前に end-screen を含めて、道具が終わりの画面と分かるように
fn m19_end_screen(c: &Ctx) -> Part {
    let es = crate::svg::end_screen(c, "次は、荷室にベッドを作る", false);
    let mut v = Els::new();
    base(&mut v, es.body.clone());
    let mut out = part(&v);
    out.bg = es.bg;
    out.width = es.width;
    out.height = es.height;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center(svg: &str) -> (f64, f64) {
        let (x0, y0, x1, y1) = reveal::bbox(svg);
        ((x0 + x1) / 2.0, (y0 + y1) / 2.0)
    }

    /// 左下に寄せる先 (真ん中) が、決めた所に来るか (toml の to(dx, dy, s) と同じ値)
    #[test]
    fn corners() {
        crate::tokens::init(None).unwrap(); // tokens.json (cargo test は design/ で動く)
        let pal = crate::tokens::palette(None).unwrap();
        let c = Ctx { p: &pal };
        let (cx, cy) = center(&flow_final(&c));
        let want = (430.0, 684.0);
        assert!((cx + FLOW_CORNER.0 - want.0).abs() < 2.0 && (cy + FLOW_CORNER.1 - want.1).abs() < 2.0, "流れ図の真ん中 ({cx}, {cy}) → dx {} dy {}", want.0 - cx, want.1 - cy);
        let tb = flat(&cost_els(&c), |n, s| if n.starts_with("注釈") { String::new() } else { s.to_string() });
        let (cx, cy) = center(&tb);
        let want = (372.0, 628.0);
        assert!((cx + TABLE_CORNER.0 - want.0).abs() < 2.0 && (cy + TABLE_CORNER.1 - want.1).abs() < 2.0, "表の真ん中 ({cx}, {cy}) → dx {} dy {}", want.0 - cx, want.1 - cy);
    }
}
