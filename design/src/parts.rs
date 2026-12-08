//! 部品の一覧。作品の parts/*.toml (名前の順) の [[part]] を読む。build が <作品>/out/svg・png に書き出し、
//! 台本の絵の当て方 (work.toml) と reveal の [[cut]] の pic で名前 (id) を使う。
//!
//! [[part]] は id・title と kind。kind ごとの値:
//! - 道具の部品: background・grain・chapter_corner (no・text)・chapter_full (no・text・sub)・lower_third (label・text)・
//!   subtitle (text)・subtitle_ruby (text・dark)・source_note (text)・highlighter (before・mark・after)・bubble (text・struck)・
//!   callout (box・label・to_right)・legend (items)・checklist (items・checked)・table (head・rows・answer・unit・y・from_script)・
//!   chart (x_max・x_step・x_unit・y_max・y_step・y_unit・series・threshold)・bars (bars・note)・flow (steps・crossed・active)・
//!   guides・end_screen (text・guide)・gag (lines)
//! - items: kit の描くもの (src/kit.rs の Item) を並べる
//! - svg: SVG をそのまま (width・height・bg)。色は `#{役の名前}` (bg・surface・text・textMuted・people・cargo・emphasis・alert・
//!   darkScene) と、色から作る `#{darkSurface}`・`#{darkTextMuted}` (暗い場面)・`#{onCargo}` (荷物の床の上の字) で書く。
//!   palette を替えると、その色で描く。`<!--el:名前-->` が要素の区切り (reveal)
use serde::Deserialize;
use std::sync::OnceLock;

use crate::err::{Ctx as _, Result, bail};
use crate::svg::{self, Bar, Cell, Chart, Ctx, Part, Series, Table};
use crate::tokens::Palette;

fn d_true() -> bool {
    true
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct SeriesSpec {
    pub label: String,
    pub per_x: f64,
    pub color: String,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct BarSpec {
    pub label: String,
    pub value: f64,
    pub unit: String,
    pub color: String,
}

/// 表のセル (数は 3 桁ごとの , を付ける。字の中の {1} は from_script の 1 つ目の額)
#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum CellSpec {
    N(f64),
    S(String),
}

/// 表の数を台本の読み上げから読む: 回 episode の場面 scene の行の、円の額のいちばん多い列。読めなければ fallback
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct FromScript {
    pub episode: String,
    pub scene: String,
    pub fallback: Vec<f64>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Kind {
    Svg {
        svg: String,
        width: Option<f64>,
        height: Option<f64>,
        #[serde(default)]
        bg: bool,
    },
    Items {
        items: Vec<crate::kit::Item>,
    },
    Background,
    Grain,
    ChapterCorner {
        no: String,
        text: String,
    },
    ChapterFull {
        no: String,
        text: String,
        sub: Option<String>,
    },
    LowerThird {
        label: String,
        text: String,
    },
    Subtitle {
        text: String,
    },
    SubtitleRuby {
        text: String,
        #[serde(default)]
        dark: bool,
    },
    SourceNote {
        text: String,
    },
    Highlighter {
        before: String,
        mark: String,
        #[serde(default)]
        after: String,
    },
    Bubble {
        text: String,
        #[serde(default)]
        struck: bool,
    },
    Callout {
        #[serde(rename = "box")]
        bx: [f64; 4],
        label: String,
        #[serde(default = "d_true")]
        to_right: bool,
    },
    Legend {
        items: Vec<(String, String)>,
    },
    Checklist {
        items: Vec<String>,
        #[serde(default)]
        checked: usize,
    },
    Table {
        head: Vec<String>,
        rows: Vec<Vec<CellSpec>>,
        answer: Option<Vec<CellSpec>>,
        unit: Option<String>,
        y: Option<f64>,
        from_script: Option<FromScript>,
    },
    Chart {
        x_max: f64,
        x_step: f64,
        x_unit: String,
        y_max: f64,
        y_step: f64,
        y_unit: String,
        series: Vec<SeriesSpec>,
        threshold: Option<(f64, String)>,
    },
    Bars {
        bars: Vec<BarSpec>,
        note: Option<String>,
    },
    Flow {
        steps: Vec<String>,
        #[serde(default)]
        crossed: Vec<usize>,
        active: Option<usize>,
    },
    Guides,
    EndScreen {
        text: String,
        #[serde(default)]
        guide: bool,
    },
    Gag {
        lines: Vec<String>,
    },
}

#[derive(Deserialize, Clone, Debug)]
pub struct Spec {
    pub id: String,
    pub title: String,
    #[serde(flatten)]
    pub kind: Kind,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    part: Vec<Spec>,
}

static ALL: OnceLock<Vec<Spec>> = OnceLock::new();

/// 作品の部品の一覧 (parts/*.toml の名前の順・ファイルの中の順)。parts/ が無ければ空
pub fn all() -> &'static [Spec] {
    ALL.get_or_init(|| {
        load(&crate::work::dir().join("parts")).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(2);
        })
    })
}

pub fn load(dir: &std::path::Path) -> Result<Vec<Spec>> {
    let mut files: Vec<std::path::PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect(),
        Err(_) => return Ok(vec![]),
    };
    files.sort();
    let mut out: Vec<Spec> = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).ctx(|| format!("{} を読めない", f.display()))?;
        let file: File = toml::from_str(&text).map_err(|e| format!("{}: {e}", f.display()))?;
        for s in file.part {
            if out.iter().any(|o| o.id == s.id) {
                bail!("{}: 部品の名前が 2 つある: {}", f.display(), s.id);
            }
            out.push(s);
        }
    }
    Ok(out)
}

pub fn find(id: &str) -> Option<&'static Spec> {
    all().iter().find(|s| s.id == id)
}

/// 地を全面に塗る部品 (build の安全域の数えから外す)
pub fn is_full(k: &Kind) -> bool {
    matches!(k, Kind::Background | Kind::Grain | Kind::Guides | Kind::ChapterFull { .. } | Kind::EndScreen { .. } | Kind::SubtitleRuby { dark: true, .. })
}

/// svg の `#{役の名前}` を palette の色にする
pub fn fill(t: &str, p: &Palette) -> String {
    if !t.contains("#{") {
        return t.to_string();
    }
    let hex = |v: &str| v.trim_start_matches('#').to_string();
    let d = crate::tokens::dark_variant(p);
    let on_cargo = if crate::color::contrast(&p.cargo, &p.bg) > crate::color::contrast(&p.cargo, &p.text) { &p.bg } else { &p.text };
    let roles: [(&str, String); 12] = [
        ("bg", hex(&p.bg)),
        ("surface", hex(&p.surface)),
        ("textMuted", hex(&p.text_muted)),
        ("text", hex(&p.text)),
        ("people", hex(&p.people)),
        ("cargo", hex(&p.cargo)),
        ("emphasis", hex(&p.emphasis)),
        ("alert", hex(&p.alert)),
        ("darkScene", hex(p.dark_scene.as_deref().unwrap_or(&p.text))),
        ("darkSurface", hex(&d.surface)),
        ("darkTextMuted", hex(&d.text_muted)),
        ("onCargo", hex(on_cargo)),
    ];
    let mut s = t.to_string();
    for (k, v) in roles {
        s = s.replace(&format!("{{{k}}}"), &v);
    }
    s
}

fn ruby_words() -> Vec<(String, String)> {
    crate::tokens::tokens().subtitle.ruby.words.iter().map(|(w, r)| (w.clone(), r.as_str().unwrap_or("").to_string())).collect()
}

/// 部品を描く
pub fn make(s: &'static Spec, c: &Ctx) -> Part {
    make_kind(&s.kind, c)
}

pub fn make_kind(k: &'static Kind, c: &Ctx) -> Part {
    match k {
        Kind::Svg { svg, width, height, bg } => Part { body: fill(svg, c.p), width: *width, height: *height, bg: *bg },
        Kind::Items { items } => Part { body: items.iter().map(|i| i.draw(c)).collect::<Vec<_>>().join("\n"), ..Default::default() },
        Kind::Background => Part { bg: true, ..svg::background(c) },
        Kind::Grain => svg::grain(c),
        Kind::ChapterCorner { no, text } => svg::chapter_corner(c, no, text),
        Kind::ChapterFull { no, text, sub } => svg::chapter_full(c, no, text, sub.as_deref()),
        Kind::LowerThird { label, text } => svg::lower_third(c, label, text),
        Kind::Subtitle { text } => svg::subtitle(c, text),
        Kind::SubtitleRuby { text, dark: false } => svg::subtitle_ruby(c, text, &ruby_words()),
        Kind::SubtitleRuby { text, dark: true } => {
            let d = crate::tokens::dark_variant(c.p);
            let bg = format!("<rect width=\"1920\" height=\"1080\" fill=\"{}\"/>", c.p.dark_scene.clone().unwrap_or(c.p.text.clone()));
            let body = svg::subtitle_ruby(&Ctx { p: &d }, text, &ruby_words()).body;
            Part { body: format!("{bg}\n{body}"), ..Default::default() }
        }
        Kind::SourceNote { text } => svg::source_note(c, text),
        Kind::Highlighter { before, mark, after } => svg::highlighter(c, before, mark, after),
        Kind::Bubble { text, struck } => svg::bubble(c, text, *struck),
        Kind::Callout { bx, label, to_right } => svg::callout(c, *bx, label, *to_right),
        Kind::Legend { items } => svg::legend(c, &items.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>()),
        Kind::Checklist { items, checked } => svg::checklist(c, &items.iter().map(String::as_str).collect::<Vec<_>>(), *checked),
        Kind::Table { .. } => svg::table(c, &table(k).unwrap_or_else(|e| panic!("{e}"))),
        Kind::Chart { x_max, x_step, x_unit, y_max, y_step, y_unit, series, threshold } => svg::chart(
            c,
            &Chart {
                x_max: *x_max,
                x_step: *x_step,
                x_unit,
                y_max: *y_max,
                y_step: *y_step,
                y_unit,
                series: series.iter().map(|s| Series { label: &s.label, per_x: s.per_x, color: &s.color }).collect(),
                threshold: threshold.as_ref().map(|(v, l)| (*v, l.as_str())),
            },
        ),
        Kind::Bars { bars, note } => svg::bar_compare(c, &bars_of_kind(bars), note.as_deref()),
        Kind::Flow { steps, crossed, active } => svg::flow(c, &steps.iter().map(String::as_str).collect::<Vec<_>>(), crossed, *active),
        Kind::Guides => svg::guides(c),
        Kind::EndScreen { text, guide } => svg::end_screen(c, text, *guide),
        Kind::Gag { lines } => crate::kit::gag_card(c, &lines.iter().map(String::as_str).collect::<Vec<_>>()),
    }
}

fn bars_of_kind(bars: &'static [BarSpec]) -> Vec<Bar> {
    bars.iter().map(|b| Bar { label: &b.label, value: b.value, unit: &b.unit, color: &b.color }).collect()
}

/// 表の部品の中身 (edit が行を 1 つずつ出すのにも使う)
pub fn table_of(id: &str) -> Option<Table> {
    find(id).and_then(|s| table(&s.kind).ok())
}

/// 棒で比べる部品の中身 (edit が棒を伸ばすのに使う)
pub fn bars_of(id: &str) -> Option<(Vec<Bar>, Option<&'static str>)> {
    match &find(id)?.kind {
        Kind::Bars { bars, note } => Some((bars_of_kind(bars), note.as_deref())),
        _ => None,
    }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn table(k: &'static Kind) -> Result<Table> {
    let Kind::Table { head, rows, answer, unit, y, from_script } = k else { bail!("表でない") };
    let amounts: Vec<f64> = match from_script {
        Some(f) => {
            let need = rows.iter().chain(answer.iter()).flatten().filter_map(|c| if let CellSpec::S(s) = c { max_slot(s) } else { None }).max().unwrap_or(0);
            amounts_from_script(&f.episode, &f.scene, need).unwrap_or_else(|| f.fallback.clone())
        }
        None => vec![],
    };
    let cell = |c: &'static CellSpec| -> Result<Cell> {
        Ok(match c {
            CellSpec::N(n) => Cell::N(*n),
            CellSpec::S(s) if !s.contains('{') => Cell::S(s),
            CellSpec::S(s) => {
                // 「{3}」だけなら数のセル、字の中なら 3 桁ごとの , を付けた額にする
                let re = regex::Regex::new(r"\{(\d+)\}").unwrap();
                let at = |i: &str| -> Result<f64> {
                    let i: usize = i.parse()?;
                    amounts.get(i.wrapping_sub(1)).copied().ctx(|| format!("表の {{{i}}} の額が無い (from_script か fallback)"))
                };
                if let Some(m) = re.captures(s).filter(|m| m[0].len() == s.len()) {
                    Cell::N(at(&m[1])?)
                } else {
                    let mut out = s.clone();
                    for m in re.captures_iter(s) {
                        out = out.replace(&m[0], &crate::js::locale(at(&m[1])?));
                    }
                    Cell::S(leak(out))
                }
            }
        })
    };
    Ok(Table {
        head: head.iter().map(String::as_str).collect(),
        rows: rows.iter().map(|r| r.iter().map(&cell).collect::<Result<Vec<_>>>()).collect::<Result<Vec<_>>>()?,
        answer: answer.as_ref().map(|a| a.iter().map(&cell).collect::<Result<Vec<_>>>()).transpose()?,
        unit: unit.as_deref(),
        y: *y,
    })
}

fn max_slot(s: &str) -> Option<usize> {
    regex::Regex::new(r"\{(\d+)\}").unwrap().captures_iter(s).filter_map(|m| m[1].parse().ok()).max()
}

/// 台本の場面の行の読み上げから、円の額を順に読む (「2600円」「1万6900円」「約3万1700円」)。
/// 表の数を台本に合わせるため (台本の数が変わったら、build し直すだけでよい)。need 個に足りなければ None
fn amounts_from_script(episode: &str, scene: &str, need: usize) -> Option<Vec<f64>> {
    let text = std::fs::read_to_string(crate::work::try_dir()?.join(episode).join("script.md")).ok()?;
    let row = text.lines().find(|l| l.starts_with(&format!("| {scene} |")))?;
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
    (best.len() >= need).then_some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(t: &str) -> &'static Spec {
        let f: File = toml::from_str(t).unwrap();
        Box::leak(Box::new(f.part.into_iter().next().unwrap()))
    }

    /// 大きい一枚は字幕の帯 (上の端 y ≒ 800) にかからない
    #[test]
    fn gag_stays_above_subtitles() {
        crate::tokens::init(None).unwrap();
        let pal = crate::tokens::palette(None).unwrap();
        let c = Ctx { p: &pal };
        for lines in [&["ヤフオクで", "売りました"][..], &["業者に頼むと", "浮いた税金が", "消えます"], &["カインズのネットの", "値段は、覚えてません"]] {
            let body = crate::kit::gag_card(&c, lines).body;
            let ys: Vec<f64> = body.split("y=\"").skip(1).filter_map(|s| s.split('"').next()?.parse::<f64>().ok()).collect();
            assert!(ys.iter().all(|&y| y < 780.0), "{lines:?} の字か線が字幕の帯にかかる: {ys:?}");
        }
    }

    /// svg の色の役は palette の色になり、ほかの字は変えない
    #[test]
    fn svg_roles() {
        crate::tokens::init(None).unwrap();
        let pal = crate::tokens::palette(None).unwrap();
        let s = spec("[[part]]\nid = \"a\"\ntitle = \"a\"\nkind = \"svg\"\nsvg = '''<rect fill=\"#{text}\" stroke=\"#{textMuted}\"/>{x}'''\n");
        let body = make(s, &Ctx { p: &pal }).body;
        assert_eq!(body, format!("<rect fill=\"{}\" stroke=\"{}\"/>{{x}}", pal.text, pal.text_muted));
    }

    /// 表の {n} は from_script の額 (読めなければ fallback)
    #[test]
    fn table_slots() {
        crate::tokens::init(None).unwrap();
        let s = spec(
            "[[part]]\nid = \"t\"\ntitle = \"t\"\nkind = \"table\"\nhead = [\"a\", \"b\"]\nrows = [[\"x\", \"{1}\"]]\nanswer = [\"計\", \"約 {2}\"]\nfrom_script = { episode = \"no-such\", scene = \"1\", fallback = [2600, 31700] }\n",
        );
        let t = table(&s.kind).unwrap();
        assert!(matches!(t.rows[0][1], Cell::N(v) if v == 2600.0));
        assert!(matches!(t.answer.as_ref().unwrap()[1], Cell::S("約 31,700")));
    }

    /// kit の描くもの (items) は TOML の 1 行で書ける
    #[test]
    fn items_parse() {
        crate::tokens::init(None).unwrap();
        let pal = crate::tokens::palette(None).unwrap();
        let s = spec(
            "[[part]]\nid = \"i\"\ntitle = \"i\"\nkind = \"items\"\nitems = [\n  { kit = \"el\", name = \"札\" },\n  { kit = \"tag\", x = 100, y = 100, text = \"札\" },\n  { kit = \"arrow\", x1 = 0, y1 = 0, x2 = 100, y2 = 0 },\n]\n",
        );
        let body = make(s, &Ctx { p: &pal }).body;
        assert!(body.starts_with("<!--el:札-->\n<rect"), "{body}");
        assert!(body.contains("<polyline"));
    }
}
