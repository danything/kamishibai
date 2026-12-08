//! 台本 (delica/NN-*-script.md) の Markdown を読み、場面ごとの読み上げ・字幕・間・章にする。
//! 表は見出しの名前で列を探す (列の順が変わっても読める)。読めない行は止めて、行の番号と中身を知らせる。
use regex::Regex;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

use super::re;
use crate::js::{is_space, len16, trim};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum PauseKind {
    Chapter,
    Number,
    Picture,
    /// スマッシュカットの無音 (間の列の「切る」= 型 1・型 2) と間 (「間」= 型 3)。置き場所は絵の列の [切る: …]・[間: …]
    Smash,
}

/// スマッシュカットの BGM の扱い (絵の列の「BGM を一瞬止める」「少し下げる」「大きく下げる」)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SmashBgm {
    Stop,
    Low,
    Soft,
}

/// 絵の列の [切る: 「X」の後 / 次: 絵 / 無音 0.8s] (cut = true。型 1・型 2) と [間: 「X」の後 / 無音 0.6s] (型 3)
#[derive(Clone, Debug)]
pub struct Smash {
    pub cut: bool,
    /// 「X」の中 (この文の後で切る・間を置く)。「「X」の後」の形でなければ None
    pub after: Option<String>,
    /// 次の絵の説明 (切るとき)
    pub next: Option<String>,
    pub silence: f64,
    pub bgm: SmashBgm,
    /// 型 1 で、声を続きまで作る文 (絵の列の「声は「…」で作り」)。字幕は切った所まで
    pub voice_full: Option<String>,
    /// 絵の列の中の位置 (この前の絵は切る前、後ろの絵は切ったあと)
    pub at: usize,
}

/// 場面 0 のダイジェスト: 「① …(… 1.0 秒) ② …」のカットと、最後に場面 1 へ入る重ね (「入る (0.9 秒)」)
#[derive(Clone, Debug)]
pub struct Digest {
    pub cuts: Vec<(String, f64)>,
    /// カットごとの声の切り抜き「切り抜き: 1-05「…」」(場面・文の番号・ひと言)。無いカットは声なし
    pub clips: Vec<Option<(String, usize, String)>>,
    pub xfade: f64,
    /// 絵の字 (字幕の列の「 / 」で分けた短い字)
    pub words: Vec<String>,
    /// カットごとの札 (何の話か。「札「税金はいくら」」。2026-11-28)。無いカットは札なし
    pub labels: Vec<Option<String>>,
    /// 頭の見出し (「見出し「この動画で分かること」「…」(1.2 秒)」。見出し・下の 1 行・秒)。① より前に書く
    pub heading: Option<(String, Option<String>, f64)>,
}

/// 絵の列から [切る: …] と [間: …] を読む
pub fn parse_smashes(picture: &str) -> Vec<Smash> {
    static R: LazyLock<Regex> = LazyLock::new(|| re(r"\[(切る|間)\s*[:：]\s*([^\]]*)\]\s*(BGM\s*を\s*([^。|\]]*))?"));
    static AFTER: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*「([^」]*)」\s*の後"));
    static NEXT: LazyLock<Regex> = LazyLock::new(|| re(r"次\s*[:：]\s*(.+)"));
    static SIL: LazyLock<Regex> = LazyLock::new(|| re(r"無音\s*([0-9.]+)\s*s"));
    static FULL: LazyLock<Regex> = LazyLock::new(|| re(r"声は「([^」]+)」で作"));
    let mut out = Vec::new();
    for m in R.captures_iter(picture) {
        let body = &m[2];
        let parts: Vec<&str> = body.split(" / ").collect();
        let after = parts.first().and_then(|p| AFTER.captures(p)).map(|c| c[1].to_string());
        let next = parts.iter().find_map(|p| NEXT.captures(p).map(|c| trim(&c[1]).to_string()));
        let silence = SIL.captures(body).map(|c| js_number(&c[1])).filter(|x| x.is_finite()).unwrap_or(if &m[1] == "切る" { 0.8 } else { 0.6 });
        let how = m.get(4).map(|x| x.as_str()).unwrap_or("");
        let bgm = if how.contains("止め") {
            SmashBgm::Stop
        } else if how.contains("大きく") {
            SmashBgm::Low
        } else if &m[1] == "切る" {
            SmashBgm::Stop
        } else {
            SmashBgm::Soft
        };
        let rest = &picture[m.get(0).unwrap().end()..];
        let voice_full = FULL.captures(rest.split('[').next().unwrap_or("")).map(|c| c[1].to_string());
        out.push(Smash { cut: &m[1] == "切る", after, next, silence, bgm, voice_full, at: m.get(0).unwrap().start() });
    }
    out
}

/// 場面 0 のダイジェストのカット (丸数字の順。カットの長さは、その中の最後の「N 秒」)
pub fn parse_digest(picture: &str, cards: &[String]) -> Option<Digest> {
    static SEC: LazyLock<Regex> = LazyLock::new(|| re(r"([0-9]+(?:\.[0-9]+)?)\s*秒"));
    static XF: LazyLock<Regex> = LazyLock::new(|| re(r"入る\s*[(（]\s*([0-9.]+)\s*秒"));
    if !picture.contains("ダイジェスト") {
        return None;
    }
    let marks: Vec<char> = "①②③④⑤⑥⑦⑧⑨⑩⑪⑫".chars().collect();
    // 丸数字の最初の出どころを順に
    let mut pos: Vec<usize> = Vec::new();
    for m in &marks {
        let from = pos.last().copied().unwrap_or(0);
        match picture[from..].find(*m) {
            Some(i) => pos.push(from + i),
            None => break,
        }
    }
    // 声の切り抜き: 「切り抜き: 1-05「3人乗りで通っています」」= 場面 1 の 5 番目の文から、そのひと言
    static CLIP: LazyLock<Regex> = LazyLock::new(|| re(r"切り抜き\s*[:：]\s*([0-9]+[a-z]?)-([0-9]+)\s*「([^」]+)」"));
    let mut cuts = Vec::new();
    let mut clips = Vec::new();
    // 札: 「札「税金はいくら」」
    static LABEL: LazyLock<Regex> = LazyLock::new(|| re(r"札\s*「([^」]+)」"));
    let mut labels = Vec::new();
    for (k, &p) in pos.iter().enumerate() {
        // 最後のカットは、括弧の外の「。」まで
        let close = |from: usize| {
            let mut depth = 0i32;
            for (i, ch) in picture[from..].char_indices() {
                match ch {
                    '(' | '（' => depth += 1,
                    ')' | '）' => depth -= 1,
                    '。' if depth <= 0 => return from + i,
                    _ => {}
                }
            }
            picture.len()
        };
        let end = pos.get(k + 1).copied().unwrap_or_else(|| close(p));
        let seg = &picture[p + marks[k].len_utf8()..end];
        let Some(sec) = SEC.captures_iter(seg).last().map(|c| js_number(&c[1])) else { continue };
        cuts.push((trim(seg).to_string(), sec));
        labels.push(LABEL.captures(seg).map(|c| c[1].to_string()));
        clips.push(CLIP.captures(seg).and_then(|c| c[2].parse::<usize>().ok().map(|n| (c[1].to_string(), n, c[3].to_string()))));
    }
    if cuts.is_empty() {
        return None;
    }
    let xfade = XF.captures(picture).map(|c| js_number(&c[1])).filter(|x| x.is_finite()).unwrap_or(0.5);
    let words = cards.iter().filter(|c| !c.starts_with('—') && !c.starts_with('-')).cloned().collect();
    // 見出し (① より前に書く): 見出し「この動画で分かること」「下の 1 行」(1.2 秒)
    static HEAD: LazyLock<Regex> = LazyLock::new(|| re(r"見出し\s*「([^」]+)」(?:\s*「([^」]+)」)?\s*[(（]\s*([0-9.]+)\s*秒"));
    let head_area = &picture[..pos.first().copied().unwrap_or(picture.len())];
    let heading = HEAD.captures(head_area).map(|c| (c[1].to_string(), c.get(2).map(|x| x.as_str().to_string()), js_number(&c[3])));
    Some(Digest { cuts, clips, xfade, words, labels, heading })
}

#[derive(Clone, Serialize, Debug)]
pub struct Pause {
    pub kind: PauseKind,
    pub sec: f64,
}

#[derive(Clone, Debug)]
pub struct Sentence {
    /// 台本の文のまま (字幕と見比べる用)
    pub text: String,
    /// VOICEVOX に渡す文 (読みの置き換えのあと)
    pub speak: String,
    /// 話す人 (読み上げの列の「ずんだもん:」「めたん:」「持ち主:」。書いていなければ前の文と同じ、場面の頭は既定の声 = ずんだもん)。
    /// tokens.json の voice.speakers の鍵 (zundamon・metan・owner)。2026-11-30 (掛け合いの台本)
    pub speaker: String,
}

/// 読み上げの列の話者の印 (文の頭の「名前:」) → voice.speakers の鍵
pub const SPEAKERS: [(&str, &str); 4] = [("ずんだもん", "zundamon"), ("四国めたん", "metan"), ("めたん", "metan"), ("持ち主", "owner")];
pub const DEFAULT_SPEAKER: &str = "zundamon";

/// 読み上げの列を話者の印で区切る (「ずんだもん: …。めたん: …。」→ [(zundamon, …), (metan, …)])。
/// 印の無い頭の部分は既定の話者。印は文の頭 (列の頭・。・？・！・空白の後) にあるものだけを見る
pub fn split_speakers(narration: &str) -> Vec<(String, String)> {
    static MARK: LazyLock<Regex> = LazyLock::new(|| re(r"(^|[。？！\s])\s*(ずんだもん|四国めたん|めたん|持ち主)\s*[:：]\s*"));
    let mut out: Vec<(String, String)> = Vec::new();
    let mut cur = DEFAULT_SPEAKER.to_string();
    let mut from = 0;
    for m in MARK.captures_iter(narration) {
        // 印の前の「。」などは前の部分に残す
        let cut = m.get(1).unwrap().end();
        let head = &narration[from..cut.max(from)];
        if !trim(head).is_empty() {
            out.push((cur.clone(), head.to_string()));
        }
        let name = m.get(2).unwrap().as_str();
        cur = SPEAKERS.iter().find(|(n, _)| *n == name).map(|(_, k)| k.to_string()).unwrap_or(DEFAULT_SPEAKER.into());
        from = m.get(0).unwrap().end();
    }
    let rest = &narration[from..];
    if !trim(rest).is_empty() {
        out.push((cur, rest.to_string()));
    }
    out
}

#[derive(Clone, Serialize, Debug)]
pub struct Chapter {
    pub no: String,
    pub title: String,
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub id: String,
    pub title: String,
    /// 台本の見積もり (秒)
    pub estimate: f64,
    pub pauses: Vec<Pause>,
    pub picture: String,
    pub sentences: Vec<Sentence>,
    pub cards: Vec<String>,
    pub chapter: Option<Chapter>,
    /// 右下のクレジットなど (絵の列の「右下に「…」」)
    pub corner: Option<String>,
    /// スマッシュカット (絵の列の [切る: …]・[間: …])
    pub smashes: Vec<Smash>,
    /// 場面 0 のダイジェスト
    pub digest: Option<Digest>,
}

#[derive(Clone, Serialize, Debug)]
pub struct Excluded {
    pub scene: String,
    pub text: String,
    pub why: String,
}

#[derive(Clone, Debug)]
pub struct Reading {
    pub surface: String,
    pub reading: String,
}

#[derive(Clone, Debug)]
pub struct Skipped {
    pub surface: String,
    pub reading: String,
    pub why: String,
}

pub struct Script {
    pub title: String,
    pub scenes: Vec<Scene>,
    pub readings: Vec<Reading>,
    pub reading_skipped: Vec<Skipped>,
    pub drawings: BTreeMap<String, String>,
    pub excluded: Vec<Excluded>,
    pub warnings: Vec<String>,
    pub credit: Option<String>,
}

/// 台本が読めない (行の番号つき)
#[derive(Debug)]
pub struct ScriptError(pub String);

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ScriptError {}

macro_rules! fail {
    ($($t:tt)*) => {
        return Err(ScriptError(format!($($t)*)))
    };
}

struct Row {
    cells: Vec<String>,
    line: usize,
}

struct Table {
    header: Vec<String>,
    rows: Vec<Row>,
    line: usize,
}

/// 表の行をセルに分ける。セルの中の `\|` は区切りにしない
fn split_row(l: &str) -> Vec<String> {
    let t = trim(l);
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut prev = '\0';
    for ch in t.chars() {
        if ch == '|' && prev != '\\' {
            cells.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
        prev = ch;
    }
    cells.push(cur);
    cells.into_iter().map(|c| trim(&c).replace("\\|", "|")).collect()
}

static SEP: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*\|(\s*:?-{3,}:?\s*\|)+\s*$"));

/// Markdown の表を全部取る
fn tables(md: &str) -> Vec<Table> {
    let lines: Vec<&str> = md.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        let next = lines.get(i + 1).copied().unwrap_or("");
        if trim(l).starts_with('|') && SEP.is_match(next) {
            let mut t = Table { header: split_row(l), rows: vec![], line: i + 1 };
            i += 2;
            while i < lines.len() && trim(lines[i]).starts_with('|') {
                t.rows.push(Row { cells: split_row(lines[i]), line: i + 1 });
                i += 1;
            }
            out.push(t);
        } else {
            i += 1;
        }
    }
    out
}

fn find_table<'a>(all: &'a [Table], need: &[&str]) -> Option<&'a Table> {
    all.iter().find(|t| need.iter().all(|n| t.header.iter().any(|h| h.starts_with(n))))
}

fn col(t: &Table, name: &str) -> Result<usize, ScriptError> {
    match t.header.iter().position(|h| h.starts_with(name)) {
        Some(i) => Ok(i),
        None => fail!("表 ({} 行目) に「{name}」の列が無い: {}", t.line, t.header.join(" | ")),
    }
}

/// 「0:35」→ 35
fn mmss(s: &str) -> Option<f64> {
    static R: LazyLock<Regex> = LazyLock::new(|| re(r"^([0-9]+):([0-9]{2})$"));
    let m = R.captures(s)?;
    Some(m[1].parse::<f64>().ok()? * 60.0 + m[2].parse::<f64>().ok()?)
}

fn is_dash_only(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| matches!(c, '—' | '–' | '-'))
}

/// JavaScript の Number() で数にする (読めなければ NaN)
fn js_number(s: &str) -> f64 {
    let t = trim(s);
    if t.is_empty() {
        return 0.0;
    }
    t.parse().unwrap_or(f64::NAN)
}

/// 「章 2.0 + 数 0.6×2 + 1.0 (計 4.2)」→ [{chapter,2},{number,0.6},{number,0.6},{number,1.0}]
pub fn parse_pauses(cell: &str) -> Result<(Vec<Pause>, Option<f64>), ScriptError> {
    static TOTAL: LazyLock<Regex> = LazyLock::new(|| re(r"[(（]\s*計\s*([0-9.]+)\s*[)）]"));
    static PAREN: LazyLock<Regex> = LazyLock::new(|| re(r"[(（][^)）]*[)）]"));
    static TERM: LazyLock<Regex> = LazyLock::new(|| re(r"^(章|数|絵|間|切る)?\s*([0-9.]+)\s*(?:[×x*]\s*([0-9]+))?$"));
    let c = trim(cell);
    if c.is_empty() || is_dash_only(c) {
        return Ok((vec![], None));
    }
    let total = TOTAL.captures(c).map(|m| js_number(&m[1]));
    let body = PAREN.replace_all(c, "");
    let body = trim(&body);
    // 「— (BGM だけ。絵 9.0 秒)」(場面 0 のダイジェスト): 間は無い
    if body.is_empty() || is_dash_only(body) {
        return Ok((vec![], total));
    }
    let mut pauses = Vec::new();
    let mut kind = None;
    for term in body.split('+').map(trim) {
        let Some(m) = TERM.captures(term) else { fail!("間の書き方が読めない: 「{term}」 (セル: {cell})") };
        if let Some(k) = m.get(1) {
            kind = Some(match k.as_str() {
                "章" => PauseKind::Chapter,
                "数" => PauseKind::Number,
                // スマッシュカットの間 (型 3) と無音 (型 1・型 2)。置き場所は絵の列の [切る: …]・[間: …]
                "間" | "切る" => PauseKind::Smash,
                _ => PauseKind::Picture,
            });
        }
        let Some(kd) = kind else { fail!("間の種類 (章・数・絵) が無い: 「{term}」 (セル: {cell})") };
        let n = m.get(3).map(|x| js_number(x.as_str())).unwrap_or(1.0);
        let mut i = 0.0;
        while i < n {
            pauses.push(Pause { kind: kd, sec: js_number(&m[2]) });
            i += 1.0;
        }
    }
    Ok((pauses, total))
}

static TODO: LazyLock<Regex> = LazyLock::new(|| re(r"【要確認[^】]*】"));

/// 読み上げの文を文に分け、【要確認】を外す。
/// - 文の頭にある【要確認: …】(前が文の始まり・。・】) は、その括弧だけを外す
/// - 文の途中にある【要確認】は、その文ごと外す (「約【要確認】円」は読めないため)
fn split_sentences(scene: &str, narration: &str, excluded: &mut Vec<Excluded>) -> Vec<String> {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| re(r"(^|。|】)\s*(【要確認[^】]*】)"));
    static AGAIN: LazyLock<Regex> = LazyLock::new(|| re(r"\x00\s*(【要確認[^】]*】)"));
    // 「？」でも文を切る (掛け合いの台本は「…いける？」のように「？」で終わる文がある。2026-11-30)。「？。」は 1 つの文
    static SENT: LazyLock<Regex> = LazyLock::new(|| re(r"[^。？]+(?:[。？]+)?"));
    let why = "単独の【要確認】(括弧だけ外した)";
    let marked = HEAD.replace_all(narration, |m: &regex::Captures| {
        excluded.push(Excluded { scene: scene.into(), text: m[2].into(), why: why.into() });
        format!("{}\x00", &m[1])
    });
    // 外した括弧が続く場合 (】の直後の【) にも対応するため、もう一度
    let marked2 = AGAIN.replace_all(&marked, |m: &regex::Captures| {
        excluded.push(Excluded { scene: scene.into(), text: m[1].into(), why: why.into() });
        "\x00".to_string()
    });
    let mut out = Vec::new();
    for chunk in marked2.split('\x00') {
        for s in SENT.find_iter(chunk) {
            let t = trim(s.as_str());
            if t.is_empty() || t.chars().all(|c| matches!(c, '。' | '？')) {
                continue;
            }
            if TODO.is_match(t) {
                excluded.push(Excluded { scene: scene.into(), text: t.into(), why: "文の途中に【要確認】(文ごと外した)".into() });
                continue;
            }
            out.push(t.to_string());
        }
    }
    out
}

/// 「胴縁(どうぶち)」「JAS(ジャス)」→ 読み仮名だけにする
fn inline_ruby(s: &str) -> String {
    static R: LazyLock<Regex> = LazyLock::new(|| re(r"[一-龠々〆ヶA-Za-z]+[(（]([ぁ-んァ-ヶー]+)[)）]"));
    R.replace_all(s, "$1").into_owned()
}

/// 「胴縁(どうぶち)」「JAS(ジャス)」→ 書き方だけにする (字幕は台本の表記で出す)
pub fn strip_ruby(s: &str) -> String {
    static R: LazyLock<Regex> = LazyLock::new(|| re(r"([一-龠々〆ヶA-Za-z]+)[(（][ぁ-んァ-ヶー]+[)）]"));
    R.replace_all(s, "$1").into_owned()
}

/// 書き方の空白を詰める (台本の地の文は「1 ナンバー」、読み上げは「1ナンバー」)
fn squeeze(s: &str) -> String {
    static WS: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));
    let one: Vec<char> = WS.replace_all(s, " ").chars().collect();
    let mut out = String::new();
    for (i, &c) in one.iter().enumerate() {
        if c == ' ' {
            let prev = if i > 0 { Some(one[i - 1]) } else { None };
            let next = one.get(i + 1).copied();
            let non_ascii = |x: Option<char>| x.is_some_and(|c| !c.is_ascii());
            let non_space = |x: Option<char>| x.is_some_and(|c| !is_space(c));
            if (non_ascii(prev) && non_space(next)) || (non_space(prev) && non_ascii(next)) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn split_slash(s: &str) -> Vec<String> {
    static R: LazyLock<Regex> = LazyLock::new(|| re(r"\s+/\s+"));
    R.split(s).map(String::from).collect()
}

fn parse_readings(t: Option<&Table>, warnings: &mut Vec<String>) -> Result<(Vec<Reading>, Vec<Skipped>), ScriptError> {
    static NOTE: LazyLock<Regex> = LazyLock::new(|| re(r"\s*[(（]|。"));
    static KANA: LazyLock<Regex> = LazyLock::new(|| re(r"^[ぁ-んァ-ヶー一-龠々・]+$"));
    static WS: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));
    let mut readings = Vec::new();
    let mut skipped = Vec::new();
    let Some(t) = t else {
        warnings.push("「読みの注意」の表が無い".into());
        return Ok((readings, skipped));
    };
    let (iw, ir) = (col(t, "書き方")?, col(t, "読み")?);
    for r in &t.rows {
        let w = r.cells.get(iw).cloned().unwrap_or_default();
        let rd = r.cells.get(ir).cloned().unwrap_or_default();
        let (ws, rs) = (split_slash(&w), split_slash(&rd));
        if ws.len() != rs.len() {
            skipped.push(Skipped { surface: w, reading: rd, why: "書き方と読みの / の数が合わない".into() });
            continue;
        }
        for (sw, rk) in ws.iter().zip(&rs) {
            let surface = squeeze(trim(sw));
            // 読みの後ろの説明 (「 (…)」「。…」) を外す
            let first = NOTE.split(rk).next().unwrap_or("");
            let reading = WS.replace_all(trim(first), "").into_owned();
            let skip = |why: &str| Skipped { surface: surface.clone(), reading: rk.clone(), why: why.into() };
            if surface.contains('〜') {
                skipped.push(skip("語尾の注意 (置き換えではない)"));
            } else if reading.is_empty() || reading == surface {
                skipped.push(skip("読みが書き方と同じ"));
            } else if !KANA.is_match(&reading) {
                skipped.push(skip("読みが仮名でない"));
            } else {
                readings.push(Reading { surface, reading });
            }
        }
    }
    // 長い書き方を先に (JavaScript の文字列の長さ = UTF-16。並べ替えは安定)
    readings.sort_by_key(|r| std::cmp::Reverse(len16(&r.surface)));
    Ok((readings, skipped))
}

/// 読みの置き換え。used に「書き方 → 読み」ごとの数を足す (書いた順を保つ)
pub fn apply_readings(s: &str, readings: &[Reading], used: &mut Vec<(String, usize)>) -> String {
    let mut out = inline_ruby(s);
    for r in readings {
        if !out.contains(&r.surface) {
            continue;
        }
        let n = out.matches(&r.surface).count();
        let key = format!("{} → {}", r.surface, r.reading);
        match used.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 += n,
            None => used.push((key, n)),
        }
        out = out.replace(&r.surface, &r.reading);
    }
    out
}

/// 字幕の列 (要点。字幕には使わず script.json の points に残す): 「 / 」で 1 枚ずつ、<br> で行を分ける
fn parse_cards(cell: &str) -> Vec<String> {
    static BR: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<br\s*/?>"));
    split_slash(cell).iter().map(|c| trim(&BR.replace_all(c, "\n")).to_string()).filter(|c| !c.is_empty()).collect()
}

/// 「## 描くもの」の番号つきの項目 (絵 N の説明)
fn parse_drawings(md: &str) -> BTreeMap<String, String> {
    static ITEM: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^([0-9]+)\.\s+(.+)$"));
    let mut out = BTreeMap::new();
    // md.split(/^## /m) の「描くもの」で始まる節
    let mut secs = vec![];
    let mut start = 0;
    for (i, _) in md.match_indices("## ") {
        if i == 0 || md.as_bytes()[i - 1] == b'\n' {
            secs.push(&md[start..i]);
            start = i + 3;
        }
    }
    secs.push(&md[start..]);
    if let Some(sec) = secs.iter().find(|s| s.starts_with("描くもの")) {
        for m in ITEM.captures_iter(sec) {
            let v = m[2].strip_suffix('\r').unwrap_or(&m[2]).replace("**", "");
            out.insert(m[1].to_string(), v);
        }
    }
    out
}

/// 概要欄のクレジット (```…```)
pub fn parse_credit(md: &str) -> Option<String> {
    static R: LazyLock<Regex> = LazyLock::new(|| re(r"概要欄のクレジット[^\n]*\n\s*```[^\n]*\n((?s:.)*?)```"));
    let m = R.captures(md)?;
    Some(m[1].split('\n').map(trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"))
}

pub fn parse_script(file: &str, md: &str, fallback_credit: Option<String>) -> Result<Script, ScriptError> {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^#\s+(.+)$"));
    static TITLE_TAIL: LazyLock<Regex> = LazyLock::new(|| re(r"\s*\(台本[^)]*\)\s*$"));
    static ID: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9]+[a-z]?$"));
    static NO: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9]+$"));
    static FIRST: LazyLock<Regex> = LazyLock::new(|| re(r"[〜~～\-–,、]"));
    static CARD: LazyLock<Regex> = LazyLock::new(|| re(r"章のカード「\s*([0-9]+)\s+([^」]+)」"));
    static CORNER: LazyLock<Regex> = LazyLock::new(|| re(r"右下に「([^」]+)」"));
    let mut warnings = Vec::new();
    let mut excluded = Vec::new();
    let all = tables(md);
    let raw_title = TITLE.captures(md).map(|m| m[1].strip_suffix('\r').unwrap_or(&m[1]).to_string()).unwrap_or(file.into());
    let title = TITLE_TAIL.replace(&raw_title, "").into_owned();

    // 読み上げの列は「ナレーション」か「読み上げ」(掛け合いの台本は「読み上げ」。2026-11-30)
    let found = find_table(&all, &["#", "場面", "長さ", "間", "ナレーション", "字幕"])
        .map(|t| (t, "ナレーション"))
        .or_else(|| find_table(&all, &["#", "場面", "長さ", "間", "読み上げ", "字幕"]).map(|t| (t, "読み上げ")));
    let Some((t, nar_name)) = found else {
        fail!("{file}: 場面の表 (# | 場面 | 長さ | 間 | … | ナレーション (か 読み上げ) | 字幕) が見つからない")
    };
    let (c_id, c_title, c_len, c_pause) = (col(t, "#")?, col(t, "場面")?, col(t, "長さ")?, col(t, "間")?);
    let (c_pic, _c_sound, c_nar, c_sub) = (col(t, "絵")?, col(t, "音")?, col(t, nar_name)?, col(t, "字幕")?);

    let mut chapters: Vec<(String, String, String)> = Vec::new();
    if let Some(ct) = find_table(&all, &["章", "題", "場面"]) {
        let (a, b, c) = (col(ct, "章")?, col(ct, "題")?, col(ct, "場面")?);
        for r in &ct.rows {
            let no = r.cells.get(a).cloned().unwrap_or_default();
            if !NO.is_match(&no) {
                continue; // 「—」(はじめに) はカードなし
            }
            let cell = r.cells.get(c).cloned().unwrap_or_default();
            let first = trim(FIRST.split(&cell).next().unwrap_or("")).to_string();
            chapters.push((no, r.cells.get(b).cloned().unwrap_or_default(), first));
        }
    } else {
        warnings.push("章の表が無い (章のカードは絵の列の「章のカード「…」」だけから取る)".into());
    }

    let (readings, reading_skipped) = parse_readings(find_table(&all, &["書き方", "読み"]), &mut warnings)?;

    let mut scenes: Vec<Scene> = Vec::new();
    for r in &t.rows {
        let wh = format!("{file} {} 行目", r.line);
        if r.cells.len() != t.header.len() {
            fail!("{wh}: 列の数が {} (見出しは {})。セルの中に | があるかもしれない\n{}", r.cells.len(), t.header.len(), r.cells.join(" | "));
        }
        let id = r.cells[c_id].clone();
        if !ID.is_match(&id) {
            fail!("{wh}: 場面の番号が読めない: 「{id}」");
        }
        let Some(estimate) = mmss(&r.cells[c_len]) else { fail!("{wh}: 長さが m:ss でない: 「{}」", r.cells[c_len]) };
        let (pauses, total) = parse_pauses(&r.cells[c_pause]).map_err(|e| ScriptError(format!("{wh}: {e}")))?;
        let sum = crate::js::round(pauses.iter().fold(0.0, |s, p| s + p.sec) * 10.0) / 10.0;
        if let Some(tt) = total
            && (sum - tt).abs() > 0.05
        {
            warnings.push(format!("場面 {id}: 間の合計 {} 秒が (計 {}) と合わない", crate::js::num(sum), crate::js::num(tt)));
        }
        let picture = r.cells[c_pic].clone();
        let narration = r.cells[c_nar].clone();
        if narration.is_empty() || is_dash_only(&narration) {
            warnings.push(format!("場面 {id}: 読み上げが空"));
        }
        // 「—」だけの読み上げ (場面 0 のダイジェスト) は声なし
        let sentences = if is_dash_only(trim(&narration)) {
            vec![]
        } else {
            let mut out = Vec::new();
            for (speaker, part) in split_speakers(&narration) {
                for text in split_sentences(&id, &part, &mut excluded) {
                    out.push(Sentence { speak: text.clone(), text, speaker: speaker.clone() });
                }
            }
            out
        };
        let cards = parse_cards(&r.cells[c_sub]);
        if cards.is_empty() {
            warnings.push(format!("場面 {id}: 字幕が空"));
        }

        let cm = CARD.captures(&picture);
        let from_table = chapters.iter().find(|c| c.2 == id);
        let chapter = if let Some(m) = &cm {
            Some(Chapter { no: m[1].into(), title: trim(&m[2]).into() })
        } else {
            from_table.map(|c| Chapter { no: c.0.clone(), title: c.1.clone() })
        };
        if let (Some(m), Some(ft)) = (&cm, from_table)
            && (m[1] != ft.0 || trim(&m[2]) != ft.1)
        {
            warnings.push(format!("場面 {id}: 章のカードが絵の列 ({} {}) と章の表 ({} {}) で違う。絵の列を使う", &m[1], &m[2], ft.0, ft.1));
        }
        let has_chapter_pause = pauses.iter().any(|p| p.kind == PauseKind::Chapter);
        if chapter.is_some() && !has_chapter_pause {
            warnings.push(format!("場面 {id}: 章のカードがあるのに、間の列に「章」が無い"));
        }
        if chapter.is_none() && has_chapter_pause {
            warnings.push(format!("場面 {id}: 間の列に「章」があるのに、章のカードが無い"));
        }
        let corner = CORNER.captures(&picture).map(|m| m[1].to_string());
        let smashes = parse_smashes(&picture);
        let digest = parse_digest(&picture, &cards);
        scenes.push(Scene { id, title: r.cells[c_title].clone(), estimate, pauses, picture, sentences, cards, chapter, corner, smashes, digest });
    }
    if scenes.is_empty() {
        fail!("{file}: 場面の表に行が無い");
    }
    for c in &chapters {
        if !scenes.iter().any(|s| s.id == c.2) {
            warnings.push(format!("章 {} の最初の場面 {} が場面の表に無い", c.0, c.2));
        }
    }
    Ok(Script {
        title,
        scenes,
        readings,
        reading_skipped,
        drawings: parse_drawings(md),
        excluded,
        warnings,
        credit: parse_credit(md).or(fallback_credit),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses() {
        let (p, t) = parse_pauses("章 2.0 + 数 0.6×2 + 1.0 (計 4.2)").unwrap();
        assert_eq!(p.len(), 4);
        assert_eq!(p[0].kind, PauseKind::Chapter);
        assert_eq!(p[3].kind, PauseKind::Number);
        assert_eq!(p[3].sec, 1.0);
        assert_eq!(t, Some(4.2));
        assert!(parse_pauses("—").unwrap().0.is_empty());
        assert!(parse_pauses("2.0").is_err());
    }

    #[test]
    fn squeeze_spaces() {
        assert_eq!(squeeze("1 ナンバー"), "1ナンバー");
        assert_eq!(squeeze("a  b"), "a b");
    }

    #[test]
    fn sentences() {
        let mut ex = vec![];
        let s = split_sentences("1", "【要確認: 額】これは文。約【要確認】円です。次。", &mut ex);
        assert_eq!(s, vec!["これは文。", "次。"]);
        assert_eq!(ex.len(), 2);
    }

    #[test]
    fn speakers() {
        let v = split_speakers("ずんだもん: でも、いける？めたん: いける。ここからは。 持ち主: 売りました。");
        assert_eq!(v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["zundamon", "metan", "owner"]);
        assert_eq!(trim(&v[0].1), "でも、いける？");
        assert_eq!(trim(&v[1].1), "いける。ここからは。");
        assert_eq!(split_speakers("印の無い文。")[0].0, "zundamon");
        let mut ex = vec![];
        assert_eq!(split_sentences("1", "でも、いける？いける。逆ちゃう？。", &mut ex), vec!["でも、いける？", "いける。", "逆ちゃう？。"]);
    }

    #[test]
    fn cells() {
        assert_eq!(split_row("| a | b \\| c |"), vec!["a", "b | c"]);
    }

    #[test]
    fn smashes() {
        let s = parse_smashes("絵 9。[切る: 「これで、高速代も安く——」の後 / 次: 料金の札 (絵 9 の頭) / 無音 0.8s] BGM を一瞬止める。声は「これで、高速代も安くなります」で作り、… [間: 「合計で、約8400円です」の後 / 無音 0.6s] BGM を少し下げる");
        assert_eq!(s.len(), 2);
        assert!(s[0].cut);
        assert_eq!(s[0].after.as_deref(), Some("これで、高速代も安く——"));
        assert_eq!(s[0].silence, 0.8);
        assert_eq!(s[0].bgm, SmashBgm::Stop);
        assert_eq!(s[0].voice_full.as_deref(), Some("これで、高速代も安くなります"));
        assert!(s[0].next.as_deref().unwrap().starts_with("料金の札"));
        assert!(!s[1].cut);
        assert_eq!(s[1].bgm, SmashBgm::Soft);
        assert!(s[1].voice_full.is_none());
    }

    #[test]
    fn digest() {
        let d = parse_digest("ダイジェスト。切る: ① ナンバー枠 (絵 1。1.0 秒) ② 1 に替わる (1.2 秒) ③ 差の行 (絵 8a。1.5 秒)。③ を薄くしながら、場面 1 に入る (0.9 秒)", &["3 → 1".into(), "— (字幕なし)".into()]).unwrap();
        assert_eq!(d.cuts.len(), 3);
        assert_eq!(d.cuts[1].1, 1.2);
        assert_eq!(d.xfade, 0.9);
        assert_eq!(d.words, vec!["3 → 1".to_string()]);
        assert!(d.heading.is_none());
        let d = parse_digest("ダイジェスト。見出し「この動画で分かること」「1 ナンバーにした話」(1.5 秒)。カット: ① 札「税金はいくら」(切り抜き: 1-02「税金は」。絵 1。2.0 秒) ② 高速 (1.0 秒)", &[]).unwrap();
        assert_eq!(d.heading, Some(("この動画で分かること".into(), Some("1 ナンバーにした話".into()), 1.5)));
        assert_eq!(d.labels, vec![Some("税金はいくら".to_string()), None]);
        assert_eq!(d.cuts.len(), 2);
    }
}
