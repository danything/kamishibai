//! 書き出す部品の一覧と中身 (台本 01・02 の値)。新しい部品は、ここに 1 つ足して build する。
use crate::svg::{self, Bar, BigNumber, Cell, Chart, Ctx, Part, Series, Table};

pub struct Scene {
    pub id: &'static str,
    pub title: &'static str,
    pub make: fn(&Ctx) -> Part,
}

/// 表の部品の中身 (edit が行を 1 つずつ出すのにも使う)
pub fn table_of(id: &str) -> Option<Table> {
    Some(match id {
        "table-tax" => tax_table(),
        "table-cost" => {
            // 額は台本 01 の場面 17b の読み上げから読む (検査・登録・ナンバー・重量税・自賠責・合計の順)。読めなければ 2026-11-23 の台本の値
            let a = cost_from_script().unwrap_or_else(|| vec![2600.0, 350.0, 1980.0, 9900.0, 16900.0, 31700.0]);
            Table {
                head: vec!["項目", "円"],
                rows: vec![
                    vec![Cell::S("検査手数料"), Cell::N(a[0])],
                    vec![Cell::S("登録手数料"), Cell::N(a[1])],
                    vec![Cell::S("ナンバー"), Cell::N(a[2])],
                    vec![Cell::S("重量税 (1 年)"), Cell::N(a[3])],
                    vec![Cell::S("自賠責 (貨物・12か月なら)"), Cell::N(a[4])],
                ],
                answer: Some(vec![Cell::S("合計"), Cell::S(Box::leak(format!("約 {}", yen(a[5])).into_boxed_str()))]),
                unit: Some("2026 年 3 月の額 (見込み)。仕切りの材料は不明で、合計に入れていない"),
                y: Some(150.0),
            }
        }
        "table-upkeep" => Table {
            head: vec!["1 年あたり", "乗用 8 人", "貨物 3 人", "差"],
            rows: vec![vec![Cell::S("税の計"), Cell::N(61400.0), Cell::N(17900.0), Cell::S("−43,500")], vec![Cell::S("自賠責 (保険)"), Cell::N(8825.0), Cell::N(16900.0), Cell::S("+8,075")]],
            answer: Some(vec![Cell::S("維持費"), Cell::N(70225.0), Cell::N(34800.0), Cell::S("約 −35,400")]),
            unit: Some("単位: 円 (2026 年 3 月の額)。2028 年度から自動車税は 8,800 円 (乗用なら 51,700 円)"),
            y: Some(150.0),
        },
        "table-bed-cost" => Table {
            head: vec!["材料", "数", "円"],
            rows: vec![
                vec![Cell::S("胴縁 30×40"), Cell::S("8 本ほど"), Cell::S("約 2,600")],
                vec![Cell::S("コンパネ 3×6"), Cell::S("1 枚"), Cell::N(1980.0)],
                vec![Cell::S("ビス"), Cell::S("1 箱"), Cell::S("約 260")],
                vec![Cell::S("5 つ折りのマット"), Cell::S("1 枚"), Cell::N(3499.0)],
            ],
            answer: Some(vec![Cell::S("合計"), Cell::S(""), Cell::S("約 8,400")]),
            unit: Some("2026 年 11 月の値段の目安 (実際に払った額ではない)"),
            y: Some(150.0),
        },
        _ => return None,
    })
}

/// 棒で比べる部品 (01 の絵 5) の中身
pub fn floor_bars() -> Vec<Bar> {
    vec![Bar { label: "荷物の床", value: 2.6, unit: "m²", color: "cargo" }, Bar { label: "人の床", value: 0.36, unit: "m²", color: "people" }]
}

pub fn tax_table() -> Table {
    Table {
        head: vec!["1 年あたり", "乗用 8 人", "貨物 3 人", "差"],
        rows: vec![
            vec![Cell::S("自動車税"), Cell::N(45000.0), Cell::N(8000.0), Cell::S("−37,000")],
            vec![Cell::S("重量税"), Cell::N(16400.0), Cell::N(9900.0), Cell::S("−6,500")],
            // 2026-11-28 持ち主「税ではなく保険って説明いる？最初から一つで計算出せばよくない？」で、自賠責を最初から 3 行目に
            vec![Cell::S("自賠責"), Cell::N(8825.0), Cell::N(16900.0), Cell::S("+8,075")],
        ],
        answer: Some(vec![Cell::S("維持費"), Cell::N(70225.0), Cell::N(34800.0), Cell::S("約 −35,400")]),
        unit: Some("単位: 円 (2026 年 3 月の額)"),
        y: Some(150.0),
    }
}

/// 見本のルビ (tokens.json の subtitle.ruby.words の読みのまま)
fn ruby_words() -> Vec<(String, String)> {
    crate::tokens::tokens().subtitle.ruby.words.iter().map(|(w, r)| (w.clone(), r.as_str().unwrap_or("").to_string())).collect()
}

pub const LEGEND: [(&str, &str); 3] = [("人の床", "people"), ("荷物の床", "cargo"), ("数えない席", "disabled")];

pub const SCENES: &[Scene] = &[
    Scene { id: "background", title: "背景 (地 + ざらつき)", make: |c| Part { bg: true, ..svg::background(c) } },
    Scene { id: "grain", title: "紙のざらつき (重ねる)", make: svg::grain },
    Scene { id: "chapter-corner", title: "章の題 (左上)", make: |c| svg::chapter_corner(c, "02", "条件は 5 つ") },
    Scene { id: "chapter-full", title: "章の題 (全面)", make: |c| svg::chapter_full(c, "04", "なぜ 3 人までか", Some("自動車税は人数で区分が変わる")) },
    Scene { id: "lower-third", title: "ロワーサード", make: |c| svg::lower_third(c, "出典", "国土交通省 自動車の用途等の区分") },
    Scene { id: "subtitle", title: "字幕 (2 行)", make: |c| svg::subtitle(c, "荷物の床が\n人の床より広い") },
    Scene { id: "subtitle-ruby-1", title: "字幕のルビ (1 行)", make: |c| svg::subtitle_ruby(c, "これはNALTECの規程です", &ruby_words()) },
    Scene {
        id: "subtitle-ruby-2", title: "字幕のルビ (2 行・両方の行に)", make: |c| svg::subtitle_ruby(c, "最大積載量と自賠責は\n貨客兼用車でも変わらない", &ruby_words())
    },
    Scene {
        id: "subtitle-ruby-dark",
        title: "字幕のルビ (暗い場面・下の行だけ)",
        make: |c| {
            let d = crate::tokens::dark_variant(c.p);
            let bg = format!("<rect width=\"1920\" height=\"1080\" fill=\"{}\"/>", c.p.dark_scene.clone().unwrap_or(c.p.text.clone()));
            let body = svg::subtitle_ruby(&Ctx { p: &d }, "このデリカ D:5 の\n胴縁は乗車定員に入らない", &ruby_words()).body;
            Part { body: format!("{bg}\n{body}"), ..Default::default() }
        },
    },
    Scene { id: "source-note", title: "出典 (左下)", make: |c| svg::source_note(c, "出典: 国土交通省「自動車の用途等の区分について」") },
    Scene { id: "highlighter", title: "蛍光ペンの強調", make: |c| svg::highlighter(c, "乗車定員の", "上限は書いていない", "") },
    Scene { id: "bubble", title: "吹き出し", make: |c| svg::bubble(c, "2人乗りやないとあかん？", false) },
    Scene { id: "bubble-struck", title: "吹き出し (取り消し)", make: |c| svg::bubble(c, "2人乗りやないとあかん？", true) },
    Scene { id: "callout", title: "注記の枠", make: |c| svg::callout(c, [560.0, 420.0, 520.0, 96.0], "最大積載量 350kg", true) },
    Scene { id: "legend", title: "凡例", make: |c| svg::legend(c, &LEGEND) },
    Scene {
        id: "checklist",
        title: "チェックリスト (条件 5 つ)",
        make: |c| svg::checklist(c, &["荷物の床が 1m² 以上", "荷物の床が人の床より広い", "荷物の重さが人の重さより重い", "出し入れ口が足りる", "人と荷物の間に仕切り"], 3),
    },
    Scene { id: "table-tax", title: "表 (税の比べ)", make: |c| svg::table(c, &tax_table()) },
    Scene { id: "table-cost", title: "表 (かかったお金)", make: |c| svg::table(c, &table_of("table-cost").unwrap()) },
    Scene { id: "table-upkeep", title: "表 (維持費: 税 + 自賠責。01 の絵 8b)", make: |c| svg::table(c, &table_of("table-upkeep").unwrap()) },
    Scene { id: "table-bed-cost", title: "表 (ベッドの材料費の目安。02 の絵 9)", make: |c| svg::table(c, &table_of("table-bed-cost").unwrap()) },
    Scene {
        id: "plate-3",
        title: "横の線画とナンバー枠 (3 ナンバー。01 の絵 1)",
        make: |c| Part {
            body: format!(
                "{}
{}",
                svg::hook_gain_base(c).body,
                svg::hook_gain_class(c, "300").body
            ),
            ..Default::default()
        },
    },
    Scene {
        id: "plate-1",
        title: "横の線画とナンバー枠 (1 ナンバー。01 の絵 1)",
        make: |c| Part {
            body: format!(
                "{}
{}",
                svg::hook_gain_base(c).body,
                svg::hook_gain_class(c, "100").body
            ),
            ..Default::default()
        },
    },
    Scene { id: "seats-8", title: "座席を外す 1 (8 人乗り)", make: |c| svg::seats_remove(c, 0) },
    Scene { id: "seats-5", title: "座席を外す 2 (3 列目を外す)", make: |c| svg::seats_remove(c, 1) },
    Scene { id: "seats-3", title: "座席を外す 3 (3 人)", make: |c| svg::seats_remove(c, 2) },
    Scene { id: "notice-doc", title: "通達の表紙を模した枠 (01 場面 5)", make: svg::notice_doc },
    Scene { id: "fee-tag", title: "高速の料金の札 (01 場面 15 のスマッシュカット)", make: svg::fee_tag },
    Scene { id: "weight-blocks", title: "重さのブロック (01 の絵 6)", make: svg::weight_blocks },
    Scene { id: "m-seats", title: "座席を外す (動き。01 場面 4)", make: svg::m_seats },
    Scene { id: "m-checklist", title: "条件 5 つと小さな絵 (動き。01 場面 6)", make: svg::m_checklist },
    Scene { id: "m-weight", title: "最大積載量の決め方 (動き。01 場面 9b)", make: svg::m_weight },
    Scene { id: "rear-opening", title: "後ろの出し入れ口 (01 場面 11a)", make: svg::rear_opening },
    Scene { id: "partition-top", title: "仕切り (上から。01 の絵 12)", make: |c| svg::partition(c, false) },
    Scene { id: "partition-side", title: "仕切り (横から。01 の絵 12)", make: |c| svg::partition(c, true) },
    Scene { id: "inspection-talk", title: "検査官とのやりとり (01 場面 11c)", make: svg::inspection_talk },
    Scene { id: "bed-exploded", title: "ベッドの分解図 (02 の絵 4)", make: svg::bed_exploded },
    Scene { id: "bed-loading", title: "台を載せる (02 の絵 6)", make: svg::bed_loading },
    Scene { id: "weight-2t", title: "2 トンは切れない (01 場面 10)", make: svg::weight_two_ton },
    Scene { id: "ruler-seats", title: "乗車定員のものさし (01 の絵 7)", make: |c| svg::ruler_seats(c, false) },
    Scene { id: "ruler-tax", title: "乗車定員のものさしと税額 (01 の絵 7)", make: |c| svg::ruler_seats(c, true) },
    Scene { id: "per-person", title: "人数で変わるのは自動車税だけ (01 場面 13)", make: svg::per_person },
    Scene { id: "calendar-yearly", title: "車検が毎年 (01 場面 16)", make: svg::calendar_yearly },
    Scene { id: "todoroku-screen", title: "トドロクの重量分布計算書 (01 の絵 11)", make: svg::todoroku_screen },
    Scene { id: "bed-top", title: "上から見たベッド (02 の絵 7)", make: svg::bed_top },
    Scene { id: "material-dobuchi", title: "材料: 胴縁の断面 (02 の絵 3)", make: |c| svg::materials(c, 0) },
    Scene { id: "material-panel", title: "材料: コンパネ 3×6 (02 の絵 3)", make: |c| svg::materials(c, 1) },
    Scene { id: "material-mat", title: "材料: 5 つ折りのマット (02 の絵 3)", make: |c| svg::materials(c, 2) },
    Scene { id: "material-all", title: "材料を並べる (02 の絵 3)", make: |c| svg::materials(c, 3) },
    Scene { id: "cargo-dims", title: "荷室の右側の寸法 (02 の絵 2)", make: svg::cargo_dims },
    Scene { id: "panel-cut", title: "コンパネの切り方 (02 の絵 5)", make: svg::panel_cut },
    Scene { id: "bed-section", title: "寝たときの断面 (02 の絵 8)", make: svg::bed_section },
    Scene {
        id: "chart",
        title: "グラフの枠 (高速の損益分岐)",
        make: |c| {
            svg::chart(
                c,
                &Chart {
                    x_max: 8000.0,
                    x_step: 2000.0,
                    x_unit: "1 年の高速の距離 (km)",
                    y_max: 60000.0,
                    y_step: 20000.0,
                    y_unit: "高くなる額 (円)",
                    series: vec![Series { label: "休日", per_x: 15.2, color: "text" }, Series { label: "平日", per_x: 6.1, color: "people" }],
                    threshold: Some((35425.0, "安くなる額 35,425")),
                },
            )
        },
    },
    Scene { id: "bar-compare", title: "棒で比べる", make: |c| svg::bar_compare(c, &floor_bars(), Some("約 7 倍")) },
    Scene { id: "flow", title: "流れの図 (手続き)", make: |c| svg::flow(c, &["座席を外す", "事前の書類審査", "予約", "構造等変更検査", "変更登録"], &[1], Some(3)) },
    Scene { id: "floor-plan", title: "床の色分け (上から)", make: svg::floor_plan },
    Scene {
        id: "hook-compare",
        title: "冒頭 3 段目 損 (税+自賠責と高速)",
        make: |c| {
            svg::hook_compare(
                c,
                &BigNumber { label: "税+自賠責", prefix: "年 約", value: "3.5", unit: "万円安く", color: "emphasis" },
                &BigNumber { label: "高速", prefix: "約", value: "1.2", unit: "倍", color: "text" },
                "境目は?",
            )
        },
    },
    Scene {
        id: "hook-gain",
        title: "冒頭 1 段目 得 (横の線画とナンバー枠・税金)",
        make: |c| {
            let parts = [svg::hook_gain_base(c), svg::hook_gain_class(c, "100"), svg::hook_gain_text(c, true), svg::hook_gain_text(c, false)];
            Part { body: parts.map(|p| p.body).join("\n"), ..Default::default() }
        },
    },
    Scene {
        id: "hook-seats", title: "冒頭 2 段目 意外さ (3 席と吹き出し)", make: |c| Part { body: format!("{}\n{}", svg::hook_seats(c).body, svg::hook_bubble(c, true).body), ..Default::default() }
    },
    Scene {
        id: "hook-topics",
        title: "冒頭 4 段目 分かること (4 つの札)",
        make: |c| Part { body: (0..5).map(|i| svg::hook_topic(c, i.min(3), i == 4).body).collect::<Vec<_>>().join("\n"), ..Default::default() },
    },
    Scene { id: "end-screen", title: "終わりの画面 (最後の 20 秒)", make: |c| svg::end_screen(c, "次は、荷室にベッドを作る", false) },
    Scene { id: "guides", title: "目安 (格子・セーフエリア・重なる所)", make: svg::guides },
    Scene { id: "end-screen-guide", title: "終わりの画面 (要素の目安)", make: |c| svg::end_screen(c, "次は、荷室にベッドを作る", true) },
    Scene { id: "thumbnail", title: "サムネイル (1280×720)", make: |c| svg::thumbnail(c, "3人乗り") },
];

/// 台本 01 の場面 17b の読み上げから、費用の額を順に読む (「2600円」「1万6900円」「約3万1700円」)。
/// 表の数を台本に合わせるため (持ち主の答えで台本の数が変わったら、build し直すだけでよい)。読めなければ None
fn cost_from_script() -> Option<Vec<f64>> {
    let text = std::fs::read_to_string(crate::edit::work().join("01-cargo-script.md")).ok()?;
    let row = text.lines().find(|l| l.starts_with("| 17b |"))?;
    let cols: Vec<&str> = row.split('|').map(str::trim).collect();
    // 読み上げの列 (円の額のいちばん多い列)
    let re = regex::Regex::new(r"(?:(\d+)万)?(\d+)?円").unwrap();
    let amounts = |s: &str| -> Vec<f64> {
        re.captures_iter(s)
            .filter_map(|c| {
                let man = c.get(1).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
                let rest = c.get(2).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
                let v = man * 10000.0 + rest;
                (v > 0.0).then_some(v)
            })
            .collect()
    };
    let best = cols.iter().map(|c| amounts(c)).max_by_key(|v| v.len())?;
    (best.len() >= 6).then_some(best)
}

fn yen(v: f64) -> String {
    crate::js::locale(v)
}

/// 部品の一覧の全部 (ここの SCENES と、動きの計画の部品 mparts)
pub fn all() -> Vec<&'static Scene> {
    SCENES.iter().chain(crate::mparts::all()).collect()
}
