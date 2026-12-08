//! 色の候補を、実物の出典 (マンセル値・写真で測った値) から作り、tokens.json の color.palettes に書く。
//! 使い方: ./run.sh derive-colors  (tokens.json を書き換える)
//! 出典と測り方は design-guide.md §1.2。ここで決めるのは「出典の色」と「画面向けの直し方」だけ。
//! 2026-11-22 持ち主: 明るい地を基本にする (紙・図面・書類のような下地に、くすませた色を載せる)。
//!   暗い場面 (写真を暗くして字を載せる所) の地は darkScene の 1 色だけ。
use serde_json::{Map, Value};

use crate::color::{blend, contrast, hex_to_oklch, mix, oklch_to_hex, Lch};
use crate::err::{Ctx, Result};
use crate::js::{fixed, json, num, round};
use crate::tokens::TOKENS_PATH;

/// マンセル値 → sRGB は munsell.js 1.1.7 (MPL-2.0) の munsellToHex で一度だけ計算して固定した (2026-11-22)。
/// 新しいマンセル値を足すときは、計算してここに足す (依存には入れない。一度だけ):
///   wslc run --rm oven/bun:1 sh -c 'cd /tmp && bun add munsell@latest >/dev/null && bun -e "import {munsellToHex as m} from \"munsell\"; console.log(m(\"5Y 9.2/0.9\").toUpperCase())"'
const MUNSELL_HEX: &[(&str, &str)] = &[
    ("5Y 9.2/0.9", "#EDE9DA"),
    ("2.5Y 8.6/1.2", "#DFD7C7"),
    ("7.5PB 2.4/7", "#2F3567"),
    ("7.5PB 6.4/5", "#959CBF"),
    ("7.5Y 8/12", "#DFCA00"),
    ("8.75R 5/12", "#CE5034"),
    ("2.5PB 4.5/10", "#0072AF"),
];

#[derive(Clone, Copy)]
enum Src {
    Munsell(&'static str, &'static str),
    Photo(&'static str, &'static str),
}

impl Src {
    fn hex(&self) -> Result<String> {
        match self {
            Src::Munsell(m, _) => MUNSELL_HEX.iter().find(|x| x.0 == *m).map(|x| x.1.to_string()).ctx(|| format!("マンセル {m} の sRGB が MUNSELL_HEX に無い")),
            Src::Photo(h, _) => Ok(h.to_uppercase()),
        }
    }
}

/// 出典の色 → 画面の色。l は OKLCH の明るさを決め打ち、c は彩度の倍率、h は色相のずらし (度)
#[derive(Clone, Copy)]
struct Spec {
    src: Src,
    l: Option<f64>,
    c: Option<f64>,
    h: Option<f64>,
}

fn sp(src: Src, l: Option<f64>, c: Option<f64>, h: Option<f64>) -> Spec {
    Spec { src, l, c, h }
}

fn derive(s: &Spec) -> Result<String> {
    let base = hex_to_oklch(&s.src.hex()?);
    Ok(oklch_to_hex(Lch { l: s.l.unwrap_or(base.l), c: base.c * s.c.unwrap_or(1.0), h: base.h + s.h.unwrap_or(0.0) }))
}

const ROLES: [&str; 8] = ["bg", "surface", "text", "people", "cargo", "emphasis", "alert", "darkScene"];

struct PaletteSpec {
    name: &'static str,
    label: &'static str,
    source: &'static str,
    theme: &'static str,
    roles: [Spec; 8],
    muted_mix: f64,
}

// 写真は持ち主のデリカ (2026-01-05・03-08・03-16 に撮ったもの) を 800px に縮め、範囲の平均を取った値
const ASPHALT: &str = "#484F56"; // side.png 日なたの駐車場の舗装
const CURB: &str = "#8E8A7E"; // 20260316_163248 縁石のコンクリートの上の面
const FLOOR_MAT: &str = "#343841"; // 20260316_163334 荷室の床のマット
const PLYWOOD: &str = "#E1DCC8"; // 20260105_141422 コンパネの上の面
const BATTEN: &str = "#CDB68D"; // 20260316_163334 胴縁 (ベッドの脚)
const MAT_BLUE: &str = "#4177E4"; // 20260316_163334 マットの濃い青
const TAIL_LAMP: &str = "#BE2136"; // 20260316_163248 テールランプのレンズ

fn palettes() -> Vec<PaletteSpec> {
    use Src::{Munsell as M, Photo as P};
    vec![
        PaletteSpec {
            name: "paper",
            label: "A 青焼きの図面",
            source: "青焼き (ジアゾ) の白地に青紫の線、製図の赤鉛筆、黄の蛍光ペン。地と線のマンセル値は公の値が無く【推】。黄と赤は JIS Z 9103:2018 の安全色",
            theme: "light",
            roles: [
                sp(M("5Y 9.2/0.9", "ジアゾの感光紙 (少し黄ばんだ白)【推】"), None, None, None),
                sp(M("2.5Y 8.6/1.2", "トレーシングペーパーの重なり【推】"), None, None, None),
                sp(M("7.5PB 2.4/7", "ジアゾの線の青紫【推】"), None, None, None),
                sp(M("7.5PB 6.4/5", "線と同じ青紫を薄く塗った面【推】"), Some(0.7), Some(0.9), None),
                sp(M("7.5Y 8/12", "安全色の黄 (蛍光ペン)"), Some(0.88), Some(0.75), Some(-8.0)),
                sp(M("8.75R 5/12", "安全色の赤を濃く (製図の赤鉛筆の数字)"), Some(0.47), Some(0.8), Some(4.0)),
                sp(M("8.75R 5/12", "安全色の赤 (赤鉛筆の ×)"), Some(0.55), Some(0.9), None),
                sp(M("7.5PB 2.4/7", "線の青紫をさらに暗く"), Some(0.24), Some(0.55), None),
            ],
            muted_mix: 0.27,
        },
        PaletteSpec {
            name: "plywood",
            label: "B コンパネと荷室",
            source: "持ち主のデリカの写真で測った色: 地はコンパネの面、字は荷室の床のマット、人の床はマットの青、荷物の床は胴縁の木、× はテールランプ。明るさと彩度だけ直した",
            theme: "light",
            roles: [
                sp(P(PLYWOOD, "コンパネの面 (写真)"), Some(0.945), Some(0.65), None),
                sp(P(PLYWOOD, "コンパネの面 (写真)"), Some(0.895), Some(0.9), None),
                sp(P(FLOOR_MAT, "荷室の床のマット (写真)"), Some(0.3), None, None),
                sp(P(MAT_BLUE, "マットの濃い青 (写真)"), Some(0.64), Some(0.55), None),
                sp(P(BATTEN, "胴縁の木 (写真)"), Some(0.77), Some(1.45), None),
                sp(P(MAT_BLUE, "マットの濃い青 (写真)"), Some(0.44), Some(0.7), None),
                sp(P(TAIL_LAMP, "テールランプのレンズ (写真)"), Some(0.52), Some(0.85), None),
                sp(P(FLOOR_MAT, "荷室の床のマット (写真)"), Some(0.24), None, None),
            ],
            muted_mix: 0.33,
        },
        PaletteSpec {
            name: "concrete",
            label: "C 縁石と安全色",
            source: "地は写真の縁石のコンクリート、字は舗装、差し色は JIS Z 9103:2018 の安全色 (青 2.5PB 4.5/10・黄 7.5Y 8/12・赤 8.75R 5/12。標識の青・黄・赤に当たる)",
            theme: "light",
            roles: [
                sp(P(CURB, "縁石のコンクリート (写真)"), Some(0.945), Some(0.5), None),
                sp(P(CURB, "縁石のコンクリート (写真)"), Some(0.895), Some(0.6), None),
                sp(P(ASPHALT, "舗装 (写真)"), Some(0.29), Some(0.55), None),
                sp(M("2.5PB 4.5/10", "安全色の青 (案内標識の青)"), Some(0.62), Some(0.6), None),
                sp(M("7.5Y 8/12", "安全色の黄 (警戒標識・黄色の区画線)"), Some(0.86), Some(0.85), Some(-6.0)),
                sp(M("2.5PB 4.5/10", "安全色の青を濃く (数字)"), Some(0.43), Some(0.75), None),
                sp(M("8.75R 5/12", "安全色の赤 (規制標識)"), Some(0.54), Some(0.85), None),
                sp(P(ASPHALT, "舗装 (写真)"), Some(0.25), Some(0.45), None),
            ],
            muted_mix: 0.36,
        },
    ]
}

pub fn run() -> Result<()> {
    let mut tokens: Value = serde_json::from_str(&std::fs::read_to_string(TOKENS_PATH)?)?;
    let grid_opacity = tokens["color"]["opacity"]["gridLine"].as_f64().unwrap_or(0.4);
    let mut fresh = Map::new();
    if let Some(p) = tokens["color"]["palettes"].get("provisional") {
        fresh.insert("provisional".into(), p.clone());
    }
    for p in palettes() {
        let mut out: Vec<(String, String)> = Vec::new();
        let mut sources = Map::new();
        for (role, spec) in ROLES.iter().zip(&p.roles) {
            out.push((role.to_string(), derive(spec)?));
            let how: Vec<String> = [
                spec.l.map(|l| format!("明るさ L={}", num(l))),
                spec.c.filter(|&c| c != 1.0).map(|c| format!("彩度 ×{}", num(c))),
                spec.h.filter(|&h| h != 0.0).map(|h| format!("色相 {}{}°", if h > 0.0 { "+" } else { "" }, num(h))),
            ]
            .into_iter()
            .flatten()
            .collect();
            let (kind, note) = match spec.src {
                Src::Munsell(m, n) => (format!("マンセル {m}"), n),
                Src::Photo(h, n) => (format!("写真 {h}"), n),
            };
            let how = if how.is_empty() { String::new() } else { format!(" → {}", how.join("・")) };
            sources.insert(role.to_string(), format!("{kind} ({note}) → {}{how}", spec.src.hex()?).into());
        }
        let get = |k: &str| out.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
        let muted = mix(&get("text"), &get("bg"), p.muted_mix);
        out.push(("textMuted".into(), muted));
        sources.insert("textMuted".into(), format!("text に bg を {} 混ぜた", num(p.muted_mix)).into());
        let get = |k: &str| out.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
        // 細い線: 方眼・補助線は text を gridLine の不透明度で重ねた色
        let hairline = blend(&get("text"), &get("bg"), grid_opacity);
        let checks: Vec<(String, f64)> = vec![
            ("text/bg".into(), contrast(&get("text"), &get("bg"))),
            ("textMuted/bg".into(), contrast(&get("textMuted"), &get("bg"))),
            ("emphasis/bg".into(), contrast(&get("emphasis"), &get("bg"))),
            ("alert/bg".into(), contrast(&get("alert"), &get("bg"))),
            ("text/surface".into(), contrast(&get("text"), &get("surface"))),
            ("text/cargo".into(), contrast(&get("text"), &get("cargo"))),
            ("text/people".into(), contrast(&get("text"), &get("people"))),
            ("people/bg".into(), contrast(&get("people"), &get("bg"))),
            ("cargo/bg".into(), contrast(&get("cargo"), &get("bg"))),
            (format!("hairline({})/bg", num(grid_opacity)), contrast(&hairline, &get("bg"))),
            ("bg/darkScene".into(), contrast(&get("bg"), &get("darkScene"))),
        ];
        println!("\n{} {}", p.name, p.label);
        for (k, v) in &out {
            println!("  {k:<10} {v}  {}", sources.get(k).and_then(|s| s.as_str()).unwrap_or(""));
        }
        for (k, v) in &checks {
            println!("  {k:<20} {}", fixed(*v, 2));
        }
        let mut o = Map::new();
        o.insert("label".into(), p.label.into());
        o.insert("source".into(), p.source.into());
        o.insert("theme".into(), p.theme.into());
        for (k, v) in out {
            o.insert(k, v.into());
        }
        o.insert("sources".into(), Value::Object(sources));
        o.insert("contrast".into(), Value::Object(checks.into_iter().map(|(k, v)| (k, Value::from(round(v * 100.0) / 100.0))).collect()));
        fresh.insert(p.name.into(), Value::Object(o));
    }
    tokens["color"]["palettes"] = Value::Object(fresh);
    std::fs::write(TOKENS_PATH, json(&tokens, 2) + "\n")?;
    println!("\ntokens.json の color.palettes を書き換えた");
    Ok(())
}
