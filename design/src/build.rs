//! tokens.json から、SVG・PNG・見本・色の候補の一覧・Fusion のテンプレートを out/ に書き出す。
//! 使い方: ./run.sh build [--palette plywood] [--fps 30]
use std::fs;
use std::path::Path;

use crate::color::{blend, contrast};
use crate::err::{Ctx, Result};
use crate::fusion::TEMPLATES;
use crate::js::{fixed, num, round};
use crate::raster::{png, png_width};
use crate::scenes::{LEGEND, tax_table};
use crate::svg::{self, wrap_svg};
use crate::text::{TextOpts, svg_text};
use crate::tokens::{Palette, dark_variant, palette, palette_names, tokens, type_style};
use crate::zip::zip;

const CELL_W: f64 = 960.0;
const CELL_H: f64 = 540.0;
const CAP: f64 = 64.0;
const GAP: f64 = 32.0;

/// 前の書き出しをフォルダごと消す (書くときに write がフォルダを作り直す)
pub fn clean(dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    fs::remove_dir_all(dir).ctx(|| format!("{} を消せない", dir.display()))
}

pub fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> Result<()> {
    let p = path.as_ref();
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).ctx(|| format!("{} を作れない", d.display()))?;
    }
    fs::write(p, data).ctx(|| format!("{} に書けない", p.display()))
}

fn frame(x: f64, y: f64, inner: &str, w: f64, h: f64, bg: Option<&Palette>) -> String {
    format!(
        "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" preserveAspectRatio=\"xMidYMid meet\">{}{inner}</svg>",
        num(x),
        num(y),
        num(CELL_W),
        num(CELL_H),
        num(w),
        num(h),
        bg.map(|b| format!("<rect width=\"{}\" height=\"{}\" fill=\"{}\"/>", num(w), num(h), b.bg)).unwrap_or_default()
    )
}

fn svg_doc(w: f64, h: f64, parts: &[String]) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{}\n</svg>\n", parts.join("\n"), w = num(w), h = num(h))
}

fn specimen(pal: &Palette) -> String {
    let t = tokens();
    let (vw, vh) = (t.video.width, t.video.height);
    let c = svg::Ctx { p: pal };
    let header = 200.0;
    let cols = 2usize;
    let rows = crate::scenes::all().len().div_ceil(cols) as f64;
    let sheet_w = cols as f64 * CELL_W + (cols as f64 + 1.0) * GAP;
    let sheet_h = header + rows * (CELL_H + CAP + GAP) + GAP;
    let sheet_bg = if pal.dark { "#0E0F10" } else { "#F4F2EC" };
    let ink = if pal.dark { "#D8D6D0" } else { "#2A2C33" };
    let mut parts = vec![format!("<rect width=\"{}\" height=\"{}\" fill=\"{sheet_bg}\"/>", num(sheet_w), num(sheet_h))];
    parts.push(svg_text(GAP, 80.0, &format!("部品の見本 — {}", pal.label), &type_style("lg"), &TextOpts::fill(ink)));
    parts.push(svg_text(
        GAP,
        140.0,
        &format!("tokens.json v{} ・ {} ・ {}×{} ・ {}fps ・ {}", t.meta.version, t.font.family, num(vw), num(vh), num(t.video.fps), t.meta.updated),
        &type_style("sm"),
        &TextOpts::fill(ink).opacity(0.7),
    ));
    for (i, s) in crate::scenes::all().into_iter().enumerate() {
        let part = (s.make)(&c);
        let x = GAP + (i % cols) as f64 * (CELL_W + GAP);
        let y = header + (i / cols) as f64 * (CELL_H + CAP + GAP);
        parts.push(svg_text(x, y + 40.0, &format!("{} — {}", s.id, s.title), &type_style("sm"), &TextOpts::fill(ink)));
        parts.push(frame(x, y + CAP, &part.body, part.width.unwrap_or(vw), part.height.unwrap_or(vh), if part.bg { None } else { Some(pal) }));
    }
    svg_doc(sheet_w, sheet_h, &parts)
}

/// 色の候補の見本 (候補ごとに 1 枚): 色の帯とコントラスト / 章のカード / 床の色分け / 税金の表 / 字幕 / 暗い場面
fn candidate_sheet(pal: &Palette) -> String {
    let t = tokens();
    let (vw, vh) = (t.video.width, t.video.height);
    let c = svg::Ctx { p: pal };
    let header = 200.0;
    let sheet_w = 2.0 * CELL_W + 3.0 * GAP;
    let row_h = CAP + CELL_H + GAP;
    let sheet_h = header + 3.0 * row_h + GAP;
    let ink = "#24262B";
    let xs22 = type_style("xs").size(22.0);
    let mut parts = vec![format!("<rect width=\"{}\" height=\"{}\" fill=\"#FAFAF8\"/>", num(sheet_w), num(sheet_h))];
    parts.push(svg_text(GAP, 76.0, &pal.label, &type_style("lg"), &TextOpts::fill(ink)));
    parts.push(svg_text(GAP, 132.0, &pal.source, &xs22, &TextOpts::fill(ink).opacity(0.75)));
    parts.push(svg_text(GAP, 168.0, &format!("palette: {} ・ {} ・ 1 枠 = 1920×1080 を半分に縮めた", pal.name, t.font.family), &xs22, &TextOpts::fill(ink).opacity(0.55)));
    let at = |i: usize| (GAP + (i % 2) as f64 * (CELL_W + GAP), header + (i / 2) as f64 * row_h);
    let panel = |parts: &mut Vec<String>, i: usize, title: &str, body: &str| {
        let (x, y) = at(i);
        parts.push(svg_text(x, y + 40.0, title, &type_style("sm"), &TextOpts::fill(ink)));
        parts.push(frame(x, y + CAP, body, vw, vh, None));
    };

    // 1. 色の帯とコントラスト
    {
        let (x, y) = at(0);
        parts.push(svg_text(x, y + 40.0, "色の帯とコントラスト比 (WCAG)", &type_style("sm"), &TextOpts::fill(ink)));
        let roles = ["bg", "surface", "text", "textMuted", "people", "cargo", "emphasis", "alert", "darkScene"];
        let sw = CELL_W / 9.0;
        let lab = type_style("xs").size(16.0).tracking(0.0);
        for (j, role) in roles.iter().enumerate() {
            let xx = x + j as f64 * sw;
            let hex = pal.role(role).unwrap_or("#000000");
            parts.push(format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"130\" rx=\"4\" fill=\"{hex}\" stroke=\"#00000022\"/>", num(xx), num(y + CAP), num(sw - 6.0)));
            parts.push(svg_text(xx, y + CAP + 156.0, role, &lab, &TextOpts::fill(ink)));
            parts.push(svg_text(xx, y + CAP + 180.0, hex, &lab, &TextOpts::fill(ink).opacity(0.65)));
        }
        let hair = blend(&pal.text, &pal.bg, t.color.opacity.grid_line);
        let rows: Vec<(String, f64, f64)> = vec![
            ("文字 text / 地".into(), contrast(&pal.text, &pal.bg), 7.0),
            ("薄い文字 textMuted / 地".into(), contrast(&pal.text_muted, &pal.bg), 4.5),
            ("強調の数字 emphasis / 地".into(), contrast(&pal.emphasis, &pal.bg), 4.5),
            ("× alert / 地".into(), contrast(&pal.alert, &pal.bg), 3.0),
            ("寸法線 1.5px (text) / 地".into(), contrast(&pal.text, &pal.bg), 3.0),
            (format!("方眼 1px (text {}%) / 地", num(round(t.color.opacity.grid_line * 100.0))), contrast(&hair, &pal.bg), 3.0),
            ("人の床 people / 地 (面)".into(), contrast(&pal.people, &pal.bg), 3.0),
            ("荷物の床 cargo / 地 (面)".into(), contrast(&pal.cargo, &pal.bg), 3.0),
            ("文字 / 荷物の床".into(), contrast(&pal.text, &pal.cargo), 4.5),
            ("地の色の字 / 暗い場面".into(), contrast(&pal.bg, pal.dark_scene.as_deref().unwrap_or(&pal.text)), 7.0),
        ];
        let ts = type_style("xs").size(22.0).tracking(0.0);
        for (k, (label, v, need)) in rows.iter().enumerate() {
            let yy = y + CAP + 222.0 + k as f64 * 28.0;
            let ok = v >= need;
            parts.push(svg_text(x, yy, label, &ts, &TextOpts::fill(ink)));
            parts.push(svg_text(x + 560.0, yy, &fixed(*v, 2), &ts, &TextOpts::fill(ink).anchor(crate::text::Anchor::End).tabular()));
            parts.push(svg_text(
                x + 580.0,
                yy,
                &format!("{} 目安 {}", if ok { "○" } else { "△" }, num(*need)),
                &ts,
                &TextOpts::fill(if ok { ink } else { "#9A4A10" }).opacity(if ok { 0.6 } else { 1.0 }),
            ));
        }
        parts.push(svg_text(x, y + CAP + 506.0, "目安: 本文 7・小さな字 4.5・線と面 3 (WCAG 1.4.11 の非テキストの 3:1)", &ts, &TextOpts::fill(ink).opacity(0.6)));
        parts.push(svg_text(x, y + CAP + 534.0, "△ の面は色の差だけで見分けない (縁の線・文字を足す)。方眼は補助なので 3 に届かなくてよい", &ts, &TextOpts::fill(ink).opacity(0.6)));
    }
    // 2. 章のカード
    panel(&mut parts, 1, "章のカード", &svg::chapter_full(&c, "04", "なぜ 3 人までか", Some("自動車税は人数で区分が変わる")).body);
    // 3. 床の色分け
    let leg = svg::legend(&c, &LEGEND);
    panel(&mut parts, 2, "床の色分け (人の床・荷物の床・仕切り)", &format!("{}{}{}", svg::background(&c).body, svg::floor_plan(&c).body, leg.body));
    // 4. 税金の表
    panel(&mut parts, 3, "税金の表", &format!("{}{}", svg::background(&c).body, svg::table(&c, &tax_table()).body));
    // 5. 字幕
    panel(
        &mut parts,
        4,
        "字幕・ロワーサード・出典",
        &format!(
            "{}{}{}{}",
            svg::background(&c).body,
            svg::chapter_corner(&c, "02", "条件は 5 つ").body,
            svg::lower_third(&c, "出典", "国土交通省 自動車の用途等の区分").body,
            svg::subtitle(&c, "荷物の床が\n人の床より広い").body
        ),
    );
    // 6. 暗い場面 (写真を暗くして字を載せる所)
    let dv = dark_variant(pal);
    let d = svg::Ctx { p: &dv };
    panel(
        &mut parts,
        5,
        &format!("暗い場面 (地 darkScene {})", pal.dark_scene.as_deref().unwrap_or("—")),
        &format!(
            "{}{}{}{}",
            svg::background(&d).body,
            svg::bubble(&d, "2人乗りやないとあかん？", true).body,
            svg::subtitle(&d, "1ナンバーは\n2人乗りでなくても通る").body,
            svg::source_note(&d, "写真: 2026 年 3 月").body
        ),
    );
    svg_doc(sheet_w, sheet_h, &parts)
}

fn affinity_md(p: &Palette) -> String {
    let t = tokens();
    let rgb = |hex: &str| [1, 3, 5].iter().map(|&i| i64::from_str_radix(hex.get(i..i + 2).unwrap_or(""), 16).map(|v| v.to_string()).unwrap_or("NaN".into())).collect::<Vec<_>>().join(", ");
    let o = &t.color.opacity;
    let st = &t.stroke;
    let dark = dark_variant(p);
    let pct = |v: f64| format!("{}%", num(round(v * 100.0)));
    let ds = p.dark_scene.clone().unwrap_or_default();
    let rows: Vec<(&str, &str, &str, String)> = vec![
        ("地", &p.bg, "bg", "画面の枠の中の地 (全場面)".into()),
        ("面", &p.surface, "surface", "表・吹き出し・箱の地".into()),
        ("字", &p.text, "text", format!("文字・寸法線 ({}px)・車の線画 ({}px)", num(st.dimension), num(st.car_line))),
        ("薄い字", &p.text_muted, "textMuted", "ラベル・出典・軸の目盛り".into()),
        ("人の床", &p.people, "people", "人の床・比べの相手 (面)".into()),
        ("荷物の床", &p.cargo, "cargo", format!("荷物の床 (面)・蛍光ペン (不透明度 {})", pct(o.highlighter))),
        ("仕切り", &p.text, "text", format!("ワイヤーネットの仕切り: {}px の破線 (6 / 5)。「仕切り」の字も同じ色", num(st.car_line))),
        ("座席 (数える)", &p.text, "text", format!("線だけ {}px (下の床の色が見えるように塗らない)", num(st.dimension))),
        ("数えない席", &p.text_muted, "textMuted", format!("前の 2 席など: 面を不透明度 {} で", pct(o.disabled))),
        ("強調", &p.emphasis, "emphasis", format!("強調の数字・章の番号・注記の枠 ({}px)", num(st.emphasis))),
        ("×", &p.alert, "alert", "上限を超えた・× だけ (1 本で数回まで)".into()),
        ("暗い場面", &ds, "darkScene", format!("写真を暗くして字を載せる場面の地。その場面の字は {}・薄い字は {}・強調は {}", dark.text, dark.text_muted, dark.emphasis)),
        ("方眼・補助線", &p.text, "text", format!("1px・不透明度 {}", pct(o.grid_line))),
    ];
    let code = |s: &str| format!("`{s}`");
    let mut md = vec![
        format!("# Affinity のコンテのキットの色 ({})", p.label),
        String::new(),
        format!("- {} が tokens.json から書き出す (手で直さない)。palette: {}・tokens v{}", code("./run.sh build"), code(&p.name), t.meta.version),
        "- コンテは紙に印刷しない前提。**画面の枠の中は動画と同じ色**にする。枠の外 (コンテの台紙・メモ) は自由".into(),
        "- 色は sRGB。Affinity の文書の色空間も sRGB (RGB/8) にする".into(),
        format!("- 字体は BIZ UDPGothic (Regular / Bold)。角はすべて {}px", num(t.radius.all)),
        String::new(),
        "| キットの役 | 色 | RGB | トークン | 使い方 |".into(),
        "|---|---|---|---|---|".into(),
    ];
    for (role, hex, tok, use_) in &rows {
        md.push(format!("| {role} | {} | {} | {} | {use_} |", code(hex), rgb(hex), code(tok)));
    }
    md.extend([
        String::new(),
        "## 決まり".into(),
        "- 差し色 (人の床・荷物の床・強調・×) は 1 つの画面に 2 つまで".into(),
        format!("- 荷物の床は地との明るさの差が小さい (コントラスト比 {})。床には数字 (2.60 m²) と凡例を必ず添える", fixed(contrast(&p.cargo, &p.bg), 2)),
        "- 文字に縁取り・影・帯を付けない".into(),
        format!(
            "- 地とのコントラスト比: 字 {}・薄い字 {}・強調 {}・× {}",
            fixed(contrast(&p.text, &p.bg), 2),
            fixed(contrast(&p.text_muted, &p.bg), 2),
            fixed(contrast(&p.emphasis, &p.bg), 2),
            fixed(contrast(&p.alert, &p.bg), 2)
        ),
        format!("- 見本: {}・{}。部品の SVG ({}) は Affinity に読み込める (字体が要る)", code(&format!("out/palette-{}.png", p.name)), code("out/specimen.png"), code("out/svg/")),
        String::new(),
    ]);
    md.join("\n")
}

pub fn run(palette_name: Option<&str>) -> Result<()> {
    let p = palette(palette_name)?;
    let t = tokens();
    let out_dir = crate::work::out();
    let out = out_dir.as_path();
    for d in ["svg", "png", "fusion"] {
        clean(&out.join(d))?;
    }

    // ---- 部品 ---------------------------------------------------------------
    let c = svg::Ctx { p: &p };
    // 描いた所 (透明でない点) の外接の箱が、文字の安全域 (tokens の safeArea.title) の外に出ている部品を数える
    // (持ち主「棒グラフの数字が右で切れている」、2026-11-23)。地を全面に塗る部品 (背景・目安・サムネなど) は数えない
    let (sx, sy) = (t.safe_area.title.x, t.safe_area.title.y);
    let mut outside: Vec<String> = Vec::new();
    for s in crate::scenes::all() {
        let file = wrap_svg(&(s.make)(&c), None);
        write(out.join(format!("svg/{}.svg", s.id)), &file)?;
        let pm = crate::raster::render(&file, None)?;
        write(out.join(format!("png/{}.png", s.id)), pm.encode_png().map_err(|e| format!("PNG に書けない: {e}"))?)?;
        let (w, h) = (pm.width() as f64, pm.height() as f64);
        let full = ["background", "grain", "guides", "thumbnail", "subtitle-ruby-dark", "end-screen-guide", "chapter-full", "end-screen"].contains(&s.id);
        if let Some((x0, y0, x1, y1)) = crate::edit::pictures::pixmap_box(&pm)
            && !full
            && w == t.video.width
            && (x0 < sx || y0 < sy || x1 > w - sx || y1 > h - sy)
        {
            outside.push(format!("{} ({}): 描いた所 x {}〜{}・y {}〜{} (安全域 x {}〜{}・y {}〜{})", s.id, s.title, x0, x1, y0, y1, sx, w - sx, sy, h - sy));
        }
    }
    println!("部品: {} 個 ({})", crate::scenes::all().len(), p.name);
    if outside.is_empty() {
        println!("部品の安全域: どの部品も文字の安全域の内側");
    } else {
        println!("部品の安全域: 外に出ている部品 {} 個 (out/safe-area.md)", outside.len());
    }
    write(
        out.join("safe-area.md"),
        format!(
            "# 文字の安全域の外に出ている部品 (build が書く)\n\n{}\n",
            if outside.is_empty() { "- なし".to_string() } else { outside.iter().map(|o| format!("- {o}")).collect::<Vec<_>>().join("\n") }
        ),
    )?;

    // ---- 見本 (部品の一覧を 1 枚に) ------------------------------------------
    let spec = specimen(&p);
    write(out.join("specimen.svg"), &spec)?;
    write(out.join("specimen.png"), png(&spec)?)?;
    println!("見本: out/specimen.svg・png");

    // ---- 色の候補の見本 -------------------------------------------------------
    let names = palette_names();
    let candidates: Vec<&str> = ["paper", "plywood", "concrete"].into_iter().filter(|n| names.iter().any(|x| x == n)).collect();
    let mut sheets = Vec::new();
    let re = regex::Regex::new(r#"width="(\d+)" height="(\d+)""#).unwrap();
    for n in &candidates {
        let sv = candidate_sheet(&palette(Some(n))?);
        write(out.join(format!("palette-{n}.svg")), &sv)?;
        write(out.join(format!("palette-{n}.png")), png(&sv)?)?;
        let m = re.captures(&sv).ctx(|| "見本の大きさが読めない".into())?;
        let (w, h): (f64, f64) = (m[1].parse()?, m[2].parse()?);
        sheets.push((sv, w, h));
    }
    // 3 枚を横に並べた一覧 (半分の大きさ)
    {
        let sw: f64 = sheets.iter().fold(0.0, |s, x| s + x.1 / 2.0);
        let sh = sheets.iter().map(|x| x.2 / 2.0).fold(f64::NEG_INFINITY, f64::max);
        let mut x = 0.0;
        let inner: Vec<String> = sheets
            .iter()
            .map(|(sv, w, h)| {
                let start = sv.find('>').map(|i| i + 1).unwrap_or(0);
                let body = sv[start..].trim_end().trim_end_matches("</svg>");
                let o = format!("<svg x=\"{}\" y=\"0\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">{body}</svg>", num(x), num(w / 2.0), num(h / 2.0), num(*w), num(*h));
                x += w / 2.0;
                o
            })
            .collect();
        let all = svg_doc(sw, sh, &[inner.join("\n")]);
        write(out.join("palettes.svg"), &all)?;
        write(out.join("palettes.png"), png(&all)?)?;
    }
    println!("色の候補: out/palette-{{{}}}.png・out/palettes.png", candidates.join(","));

    // ---- Affinity のコンテのキットに渡す色の対応表 ------------------------------
    write(out.join("affinity-colors.md"), affinity_md(&p))?;
    println!("Affinity の色の表: out/affinity-colors.md");

    // ---- Fusion のテンプレート -------------------------------------------------
    let icons = [
        ("Doa Chapter", "chapter-corner"),
        ("Doa Lower Third", "lower-third"),
        ("Doa Subtitle", "subtitle"),
        ("Doa Source", "source-note"),
        ("Doa Count Up", "bar-compare"),
        ("Doa Highlighter", "highlighter"),
    ];
    let mut files = Vec::new();
    for (path, make) in TEMPLATES {
        let text = make(&p);
        write(out.join("fusion").join(path), &text)?;
        files.push((path.to_string(), text.into_bytes()));
        // アイコン: 同じ名前の .png (推奨 104×58。2 倍で作る)
        let base = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".setting");
        if let Some(scene) = icons.iter().find(|(n, _)| *n == base).and_then(|(_, id)| crate::scenes::all().into_iter().find(|s| s.id == *id)) {
            let icon = png_width(&wrap_svg(&(scene.make)(&c), Some(&p)), 208)?;
            let icon_path = path.replace(".setting", ".png");
            write(out.join("fusion").join(&icon_path), &icon)?;
            files.push((icon_path, icon));
        }
    }
    write(out.join("fusion/doa-templates.drfx"), zip(&files))?;
    println!("Fusion: {} 個 + doa-templates.drfx ({}・{}fps)", TEMPLATES.len(), p.name, num(t.video.fps));
    Ok(())
}
