//! 関西 (京阪式) のアクセント。言葉は台本のまま、kansai/NN.tsv の句ごとの型で、AudioQuery のモーラの
//! pitch と vowel_length を書き換えてから合成する (VOICEVOX は東京式の型しか持たないため)。
//! 当て方は kansai/tools/pattern.ps1 の Set-Kansai を写したもの (値は tokens.json の voice.kansai)。
//! TSV は持ち主が耳で直すので、道具は読むだけで書かない。
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

use crate::err::{Ctx, Result, bail};
use crate::tokens::Kansai;

/// 1 句 (TSV の 1 行)
#[derive(Clone, Debug)]
pub struct Phrase {
    /// VOICEVOX の発音 (ー は母音で書いてある)
    pub kana: String,
    /// 京阪式の型 (H0・L3 …)
    pub kind: String,
}

/// 文 (「01-03」= 場面 01 の 3 番目の文) → 句の並び
pub type Table = HashMap<String, Vec<Phrase>>;

/// 声のファイルの名前 (s01-03.wav・s14b-02.wav) → TSV の鍵 (01-03・14b-02)
pub fn key(name: &str) -> String {
    name.trim_start_matches('s').trim_end_matches(".wav").to_string()
}

/// 動画の TSV (kansai/01.tsv) を読む (読むだけ)。返すのは表と読んだファイルの名前。
/// 台本が変わったときは 01.tsv の行を直す (2026-11-23 に 01.tsv・02.tsv を新しい台本で作り直した。
/// それより前の差し替えの下書き 01-changed-2026-11-23.tsv は古いので読まない)
pub fn load_all(dir: &Path, video: &str) -> Result<(Table, Vec<String>)> {
    let name = format!("{video}.tsv");
    Ok((load(&dir.join(&name))?, vec![name]))
}

/// TSV を読む。列は見出しの名前で探す (場面・文・句・かな・型)
pub fn load(path: &Path) -> Result<Table> {
    let text = std::fs::read_to_string(path).ctx(|| format!("{} を読めない", path.display()))?;
    let mut lines = text.lines();
    let Some(head) = lines.next() else { bail!("{}: 空", path.display()) };
    let head: Vec<&str> = head.trim_start_matches('\u{feff}').split('\t').collect();
    let col = |n: &str| head.iter().position(|h| h.trim() == n).ctx(|| format!("{}: 「{n}」の列が無い", path.display()));
    let (cs, cn, cp, ck, ct) = (col("場面")?, col("文")?, col("句")?, col("かな")?, col("型")?);
    // 文の全文 (読み上げの字) の列があれば、全文でも引けるようにする (文を途中に足して番号がずれても、型が合うように。2026-11-28)
    let cfull = col("文の全文").ok();
    let mut rows: HashMap<String, Vec<(usize, Phrase)>> = HashMap::new();
    let mut owners: HashMap<String, String> = HashMap::new();
    let mut full_of: HashMap<String, String> = HashMap::new();
    for (i, l) in lines.enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = l.split('\t').collect();
        let get = |k: usize| c.get(k).map(|s| s.trim()).unwrap_or("");
        let Ok(p) = get(cp).parse::<usize>() else { bail!("{} {} 行目: 句の番号が読めない: {}", path.display(), i + 2, get(cp)) };
        let ph = Phrase { kana: get(ck).into(), kind: get(ct).into() };
        // 同じ全文の文が 2 つあれば、最初の文の行だけを全文の鍵に入れる (句が二重にならないように)
        // 全文は文の最初の句の行にだけ書いてあるので、同じ文のほかの句の行にも引き継ぐ
        let num = format!("{}-{}", get(cs), get(cn));
        if let Some(f) = cfull.map(get).filter(|f| !f.is_empty()) {
            full_of.insert(num.clone(), full_key(f));
        }
        if let Some(fk) = full_of.get(&num).cloned() {
            let owner = owners.entry(fk.clone()).or_insert_with(|| num.clone());
            if *owner == num {
                rows.entry(fk).or_default().push((p, ph.clone()));
            }
        }
        rows.entry(format!("{}-{}", get(cs), get(cn))).or_default().push((p, ph));
    }
    Ok(rows
        .into_iter()
        .map(|(k, mut v)| {
            v.sort_by_key(|x| x.0);
            (k, v.into_iter().map(|x| x.1).collect())
        })
        .collect())
}

/// 型 → モーラごとの高低。H = 高・L = 低起式の低い所・D = 下がり目のあとの低い所
/// (H0 = 高高高高・H2 = 高高低低・L0 = 低低低高・L3 = 低低高低)
pub fn pattern(kind: &str, n: usize) -> Option<Vec<char>> {
    let reg = kind.chars().next()?;
    let k: usize = kind.get(1..)?.parse().ok()?;
    if reg != 'H' && reg != 'L' {
        return None;
    }
    Some(
        (1..=n)
            .map(|i| {
                if reg == 'H' {
                    if k == 0 || i <= k { 'H' } else { 'D' }
                } else if k == 0 || k > n {
                    if i == n { 'H' } else { 'L' }
                } else if i < k {
                    'L'
                } else if i == k {
                    'H'
                } else {
                    'D'
                }
            })
            .collect(),
    )
}

fn f(m: &Value, k: &str) -> f64 {
    m.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

fn set(m: &mut Value, k: &str, v: f64) {
    m[k] = json!(v);
}

fn moras(ap: &Value) -> &[Value] {
    ap.get("moras").and_then(|m| m.as_array()).map(|v| v.as_slice()).unwrap_or(&[])
}

/// AudioQuery の句ごとの発音 (モーラの text をつないだもの)
pub fn phrases_kana(q: &Value) -> Vec<String> {
    q.get("accent_phrases")
        .and_then(|a| a.as_array())
        .map(|a| a.iter().map(|ap| moras(ap).iter().filter_map(|m| m.get("text").and_then(|t| t.as_str())).collect::<String>()).collect())
        .unwrap_or_default()
}

/// 拍の数 (小さい ャュョァィゥェォヮ は前の拍に付く)
fn moras_count(k: &str) -> usize {
    k.chars().filter(|c| !"ャュョァィゥェォヮ".contains(*c)).count()
}

/// TSV の句が今の VOICEVOX の句と合うか。合わなければ Err(理由)。
/// 読みを直して (トシニ → ネンニ) かなが違っても、句の数が同じなら、型をそのまま当てて Ok(Some(違い))
/// (kansai/tools/synth.ps1 と同じ扱い。拍の数が違う句は、型を今の拍の数で読み直す)
pub fn check(q: &Value, rows: Option<&Vec<Phrase>>) -> std::result::Result<Option<String>, String> {
    let Some(rows) = rows else { return Err("TSV に無い文".into()) };
    let now = phrases_kana(q);
    let tsv: Vec<&str> = rows.iter().map(|r| r.kana.as_str()).collect();
    let mut note = None;
    if now != tsv {
        let diff: Vec<String> = now.iter().zip(&tsv).filter(|(a, b)| a != *b).map(|(a, b)| format!("{b} → {a}{}", if moras_count(a) != moras_count(b) { " (拍の数が違う)" } else { "" })).collect();
        if now.len() != tsv.len() {
            return Err(format!("句が合わない (今: {} / TSV: {})", now.join("/"), tsv.join("/")));
        }
        note = Some(format!("読みが TSV と違う ({})。句の数が同じなので、TSV の型をそのまま当てた", diff.join("・")));
    }
    for r in rows {
        if pattern(&r.kind, 1).is_none() {
            return Err(format!("型が読めない: {}", r.kind));
        }
    }
    Ok(note)
}

/// 京阪式の型を当てる。q は書き換える AudioQuery、orig は標準語のままの AudioQuery (高さの基準)。
/// check を通った文だけに使う
pub fn apply(q: &mut Value, orig: &Value, rows: &[Phrase], v: &Kansai) -> Result<()> {
    let su = v.sentence_ends.get(&v.sentence_end).ctx(|| format!("voice.kansai.sentenceEnds に「{}」が無い", v.sentence_end))?.clone();
    let n_p = q["accent_phrases"].as_array().map(|a| a.len()).unwrap_or(0);
    for j in 0..n_p {
        let op = &orig["accent_phrases"][j];
        let voiced: Vec<f64> = moras(op).iter().map(|m| f(m, "pitch")).filter(|&p| p > 0.0).collect();
        if voiced.is_empty() {
            continue;
        }
        let hi = voiced.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let lo = hi - v.range;
        let ap = &mut q["accent_phrases"][j];
        let n = moras(ap).len();
        let pat = pattern(&rows[j].kind, n).ctx(|| format!("型が読めない: {}", rows[j].kind))?;
        let mut low_run = 0.0;
        let n_low = pat.iter().filter(|&&c| c == 'L').count();
        for i in 0..n {
            let m = &mut ap["moras"][i];
            if f(m, "pitch") <= 0.0 {
                continue;
            }
            let p = match pat[i] {
                'H' => hi - v.high_step * i as f64, // 高い所が続くときは、わずかに下がっていく
                'L' => {
                    let p = match v.extras.low_rise {
                        // C (持ち主が選んだ、2026-11-23): 浅く (頭 = 高 − low_rise) から、だんだん上がる。
                        // 頭で少し急、中は緩やか、核の手前で残りを一気に (中井 2010)。低い拍が 3 つ以上なら 0 → 30% → … → 50%
                        Some(rise) => {
                            let fr = if low_run == 0.0 {
                                0.0
                            } else if n_low <= 2 {
                                0.4
                            } else {
                                0.3 + 0.2 * (low_run - 1.0) / (n_low as f64 - 2.0)
                            };
                            (hi - rise) + rise * fr
                        }
                        None => lo + v.low_step * low_run, // 低起式の低い所は少しずつ上がる
                    };
                    low_run += 1.0;
                    p
                }
                _ => (lo - v.drop).max(v.floor), // 下がり目のあと。floor より下は声がつぶれやすい
            };
            set(m, "pitch", p);
            if pat[i] == 'H' && pat.get(i + 1) == Some(&'D') {
                let l = f(m, "vowel_length") * v.nucleus; // 下がり目の拍を少し長く
                set(m, "vowel_length", l);
            }
        }
        let is_end = j == n_p - 1;
        let text: String = moras(ap).iter().filter_map(|m| m.get("text").and_then(|t| t.as_str())).collect();
        let has_pause = ap.get("pause_mora").is_some_and(|p| !p.is_null());
        let is_cont = !is_end && has_pause && (text.ends_with("ガ") || text.ends_with("ケド"));
        if !(is_end || is_cont) || n == 0 {
            continue;
        }
        let Some(last_v) = (0..n).rev().find(|&i| f(&ap["moras"][i], "pitch") > 0.0) else { continue };
        let last_text = ap["moras"][n - 1].get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
        let before_text = if n >= 2 { ap["moras"][n - 2].get("text").and_then(|t| t.as_str()).unwrap_or("").to_string() } else { String::new() };
        let ends_su = is_end && last_text == "ス" && n >= 2 && (before_text == "マ" || before_text == "デ");
        match (&su, ends_su) {
            (Some(s), true) => {
                // 京都寄りの文末: 「です」「ます」の「す」を伸ばして少し上げる
                let b = n - 2;
                let bl = f(&ap["moras"][b], "vowel_length") * 1.15;
                set(&mut ap["moras"][b], "vowel_length", bl);
                if s.voiced {
                    let bp = f(&ap["moras"][b], "pitch");
                    let last = &mut ap["moras"][n - 1];
                    last["vowel"] = json!("u");
                    set(last, "vowel_length", s.len);
                    set(last, "pitch", bp + s.up);
                    // C: 上げは、低起式で「す」が型の「高」に当たるときだけ。高起式は前の拍と同じ高さ
                    if v.extras.su_rise_low_only && !(rows[j].kind.starts_with('L') && pat[n - 1] == 'H') {
                        set(last, "pitch", bp);
                    }
                } else {
                    let last = &mut ap["moras"][n - 1];
                    let cl = f(last, "consonant_length") * s.cons;
                    set(last, "consonant_length", cl);
                    let before = &mut ap["moras"][b];
                    let bl = f(before, "vowel_length") * (v.fin / 1.15);
                    set(before, "vowel_length", bl);
                    let bp = f(before, "pitch") + v.fin_up;
                    set(before, "pitch", bp);
                }
            }
            _ => {
                // 東京式のように下げきらず、最後の有声の拍を伸ばして少し上げる
                let m = &mut ap["moras"][last_v];
                let l = f(m, "vowel_length") * v.fin;
                set(m, "vowel_length", l);
                if pat[last_v] != 'D' {
                    let p = f(m, "pitch") + v.fin_up;
                    set(m, "pitch", p);
                }
            }
        }
    }
    Ok(())
}

// ---- 型を当てたあとの工夫 (kansai/tools/extras.ps1 の Set-Extras を写したもの) -------------------------

/// 助詞・付属だけの句 (句の頭を伸ばさない)
const FUNC_PHRASES: &[&str] = &[
    "ノ",
    "ガ",
    "ワ",
    "オ",
    "ニ",
    "モ",
    "ト",
    "デ",
    "カ",
    "ヤ",
    "ダ",
    "ナ",
    "ノダ",
    "ナノダ",
    "ノカ",
    "ノワ",
    "ノガ",
    "ノデ",
    "ノニ",
    "ノオ",
    "ナノ",
    "デス",
    "デシタ",
    "イル",
    "イマス",
    "イマシタ",
    "イマセン",
    "イナイ",
    "イテ",
    "アル",
    "アリマス",
    "シマウ",
    "オク",
    "ミル",
    "クダサイ",
    "コト",
    "ダケ",
    "ホド",
    "クライ",
    "ナド",
];
/// 1 拍の名詞 (絵・木・手・目・葉・日・差・毛・身・世・巣・湯・輪)
const ONE_MORA: &[&str] = &["エ", "キ", "テ", "メ", "ハ", "ヒ", "サ", "ケ", "ミ", "ヨ", "ス", "ユ", "ワ"];
const ONE_MORA_TAIL: &[&str] = &["ガ", "オ", "ワ", "ニ", "モ", "ノ", "デ", "ト", "エ", "ニワ", "ニモ", "デモ", "デワ", "カラ", "マデ", "ダケ"];
const VOICELESS: &[&str] = &["k", "ky", "s", "sh", "t", "ch", "ts", "h", "hy", "f", "p", "py"];

/// 数で始まる句か (extras.ps1 の NumHead。「サン」は後ろが「セ」でないときだけ)
fn num_head(k: &str) -> bool {
    const HEADS: &[&str] =
        &["ヤク", "イチ", "ニセン", "ニヒャク", "ニマン", "ニジュウ", "ヨン", "ゴセン", "ゴヒャク", "ゴマン", "ゴジュウ", "ロク", "ナナ", "ハチ", "キュウ", "ジュウ", "ヒャク", "セン", "マン"];
    HEADS.iter().any(|h| k.starts_with(h)) || (k.starts_with("サン") && !k[("サン".len())..].starts_with('セ'))
}

/// 台本の表記の中の数 (頭の数字と、前に「約」があるか)。「3万5千円」の 5 のような続きは数えない
fn numbers_in(text: &str) -> Vec<(char, bool)> {
    let a: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    for i in 0..a.len() {
        if !a[i].is_ascii_digit() {
            continue;
        }
        let prev = if i > 0 { Some(a[i - 1]) } else { None };
        if prev.is_some_and(|p| p.is_ascii_digit() || ".,万千百".contains(p)) {
            continue;
        }
        out.push((a[i], prev == Some('約')));
    }
    out
}

/// 数の頭の数字と、句の仮名の頭が合うか (「約」があれば「ヤク」の後ろで見る)
fn number_fits(k: &str, digit: char, yaku: bool) -> bool {
    let rest = if yaku {
        match k.strip_prefix("ヤク") {
            Some(r) => r,
            None => return false,
        }
    } else {
        if k.starts_with("ヤク") {
            return false;
        }
        k
    };
    let heads: &[&str] = match digit {
        '1' => &["イチ", "イッ", "ジュ", "ヒャ", "セン", "ヒト"],
        '2' => &["ニ"],
        '3' => &["サン"],
        '4' => &["ヨン", "ヨ", "シ"],
        '5' => &["ゴ"],
        '6' => &["ロク", "ロッ"],
        '7' => &["ナナ", "シチ"],
        '8' => &["ハチ", "ハッ"],
        '9' => &["キュウ", "ク"],
        _ => &["レエ", "ゼロ"],
    };
    heads.iter().any(|h| rest.starts_with(h))
}

/// 型を当てたあとの工夫。text は台本の表記の文 (溜めを入れる数を探す)。返すのは溜めを入れた句の仮名
pub fn apply_extras(q: &mut Value, orig: &Value, x: &crate::tokens::KansaiExtras, text: &str) -> Vec<String> {
    let mut tamed = Vec::new();
    let n_p = q["accent_phrases"].as_array().map(|a| a.len()).unwrap_or(0);
    let max_voiced = |ap: &Value| moras(ap).iter().map(|m| f(m, "pitch")).filter(|&p| p > 0.0).fold(None, |a: Option<f64>, p| Some(a.map_or(p, |a| a.max(p))));
    // 3. 句の高さが、文の最初の句より下がった分を戻す
    if let Some(ds) = x.downstep
        && n_p > 0
        && let Some(hi0) = max_voiced(&orig["accent_phrases"][0])
    {
        for j in 1..n_p {
            let Some(hij) = max_voiced(&orig["accent_phrases"][j]) else { continue };
            if hij >= hi0 {
                continue;
            }
            let d = (hi0 - hij) * ds;
            let n = moras(&q["accent_phrases"][j]).len();
            for i in 0..n {
                let m = &mut q["accent_phrases"][j]["moras"][i];
                let p = f(m, "pitch");
                if p > 0.0 {
                    set(m, "pitch", p + d);
                }
            }
        }
    }
    // 1. 無声の母音を有声にし、高さは同じ句の前後の有声の拍でつなぐ
    if x.devoice {
        for j in 0..n_p {
            let n = moras(&q["accent_phrases"][j]).len();
            for i in 0..n {
                let v = q["accent_phrases"][j]["moras"][i].get("vowel").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !(v.len() == 1 && "AIUEO".contains(v.as_str())) {
                    continue;
                }
                let ms = moras(&q["accent_phrases"][j]);
                let pv = if i > 0 { ms[..i].iter().rev().map(|m| f(m, "pitch")).find(|&p| p > 0.0) } else { None };
                let nv = ms[i + 1..].iter().map(|m| f(m, "pitch")).find(|&p| p > 0.0);
                let ps: Vec<f64> = pv.into_iter().chain(nv).collect();
                let p = if ps.is_empty() { 5.8 } else { ps.iter().sum::<f64>() / ps.len() as f64 };
                let m = &mut q["accent_phrases"][j]["moras"][i];
                m["vowel"] = json!(v.to_lowercase());
                set(m, "pitch", p);
                let l = f(m, "vowel_length").max(0.06);
                set(m, "vowel_length", l);
            }
        }
    }
    let nums = numbers_in(text);
    let mut cursor = 0usize;
    let kana_of = |q: &Value, j: usize| moras(&q["accent_phrases"][j]).iter().filter_map(|m| m.get("text").and_then(|t| t.as_str())).collect::<String>();
    for j in 0..n_p {
        let k = kana_of(q, j);
        let prev_k = if j > 0 { kana_of(q, j - 1) } else { String::new() };
        let n = moras(&q["accent_phrases"][j]).len();
        // 句の頭を伸ばす (内容語の句だけ。「〜て」のあとの「いる・ある・しまう・おく・みる・くる」は付属とみる)
        if let Some(h) = x.head
            && !FUNC_PHRASES.contains(&k.as_str())
            && n >= 2
        {
            let prev_te = j > 0 && (prev_k.ends_with('テ') || prev_k.ends_with('デ'));
            let aux = ["イ", "ア", "シマ", "オ", "ミ", "ク"].iter().any(|p| k.starts_with(p));
            if !(prev_te && aux) {
                let first = &mut q["accent_phrases"][j]["moras"][0];
                let cl = f(first, "consonant_length");
                if f(first, "pitch") > 0.0 {
                    let vl = f(first, "vowel_length") * h;
                    set(first, "vowel_length", vl);
                    let c = first.get("consonant").and_then(|c| c.as_str()).unwrap_or("");
                    if VOICELESS.contains(&c) && cl != 0.0 {
                        set(first, "consonant_length", cl * (1.0 + (h - 1.0) / 2.0));
                    }
                } else if cl != 0.0 {
                    set(first, "consonant_length", cl * h);
                }
            }
        }
        // 1 拍の名詞 + 助詞の、名詞の母音を伸ばす (「絵ぇで」)
        if let Some(om) = x.onemora
            && n >= 2
        {
            let first_t = q["accent_phrases"][j]["moras"][0].get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
            let tail: String = k.chars().skip(1).collect();
            if ONE_MORA.contains(&first_t.as_str()) && ONE_MORA_TAIL.contains(&tail.as_str()) {
                let first = &mut q["accent_phrases"][j]["moras"][0];
                let vl = f(first, "vowel_length") * om;
                set(first, "vowel_length", vl);
            }
        }
        // 文中・文末の言い方
        if x.endx {
            let is_end = j == n_p - 1;
            let has_pause = q["accent_phrases"][j].get("pause_mora").is_some_and(|p| !p.is_null());
            let last_v = (0..n).rev().find(|&i| f(&q["accent_phrases"][j]["moras"][i], "pitch") > 0.0);
            let ends = ["テ", "デ", "ネ", "ヨ", "カラ", "ノデ", "ト", "シ", "タラ", "バ"].iter().any(|e| k.ends_with(e));
            if let Some(lv) = last_v
                && !is_end
                && has_pause
                && ends
            {
                let m = &mut q["accent_phrases"][j]["moras"][lv];
                let (l, p) = (f(m, "vowel_length") * 1.25, f(m, "pitch") + 0.03);
                set(m, "vowel_length", l);
                set(m, "pitch", p);
            }
            if last_v.is_some() && is_end && k.ends_with('カ') && f(&q["accent_phrases"][j]["moras"][n - 1], "pitch") > 0.0 {
                let bp = f(&q["accent_phrases"][j]["moras"][n.saturating_sub(2)], "pitch");
                let m = &mut q["accent_phrases"][j]["moras"][n - 1];
                let l = f(m, "vowel_length") * 1.3;
                set(m, "pitch", bp + 0.08);
                set(m, "vowel_length", l);
            }
        }
        // 数で始まる句の前の溜め。数は台本の表記から探し、句の仮名の頭がその数の読みと合うときだけ
        // (仮名だけで探すと「ヤクニ」のような外れがある)。数の続き (約3万 / 5千円) と、前に読点の間がある句には入れない
        if num_head(&k) && !(j > 0 && num_head(&prev_k)) {
            let hit = (cursor..nums.len().min(cursor + 4)).find(|&e| number_fits(&k, nums[e].0, nums[e].1));
            if let Some(e) = hit {
                cursor = e + 1;
                if let Some(t) = x.tame
                    && j > 0
                    && q["accent_phrases"][j - 1].get("pause_mora").is_none_or(|p| p.is_null())
                {
                    q["accent_phrases"][j - 1]["pause_mora"] = json!({"text": "、", "consonant": null, "consonant_length": null, "vowel": "pau", "vowel_length": t, "pitch": 0});
                    tamed.push(k.clone());
                }
            }
        }
    }
    tamed
}

/// 使い直しの鍵に入れる、当て方の値と句の型 (TSV を直したら作り直すため)
pub fn cache_key(v: &Kansai, rows: Option<&Vec<Phrase>>) -> String {
    let rows = rows.map(|r| r.iter().map(|p| format!("{}:{}", p.kana, p.kind)).collect::<Vec<_>>().join("/")).unwrap_or_default();
    format!(
        "kansai {} {} {} {} {} {} {} {} {} {:?} {:?} {rows}",
        v.range,
        v.drop,
        v.floor,
        v.low_step,
        v.high_step,
        v.nucleus,
        v.fin,
        v.fin_up,
        v.sentence_end,
        v.sentence_ends.get(&v.sentence_end),
        v.extras
    )
}

/// 全文で引くときの鍵 (空白と「。」を外す。TSV の全文は文末の「。」が無いことがある)
pub fn full_key(text: &str) -> String {
    format!("全文:{}", text.chars().filter(|c| !c.is_whitespace() && *c != '。').collect::<String>())
}

/// 文の型を引く: 読み上げの全文が TSV にあればそれ、無ければ番号 (s15-03.wav → 15-03)
pub fn lookup<'a>(tb: &'a Table, name: &str, speak: &str) -> Option<&'a Vec<Phrase>> {
    tb.get(&full_key(speak)).or_else(|| tb.get(&key(name)))
}

/// VOICEVOX が 1 語を 2 つの句に分けたとき (「ネクスコ」→「ネ」「クスコ」。クスコが辞書の語のため)、
/// TSV の句のかなが隣り合う 2 句をつないだものと同じなら、AudioQuery の 2 句を 1 句にまとめる (2026-11-28)。
/// q と orig (高さの基準) の両方を同じようにまとめる
pub fn merge_split(q: &mut Value, orig: &mut Value, rows: &[Phrase]) {
    let mut j = 0;
    let mut k = 0;
    while k < rows.len() {
        let now = phrases_kana(q);
        if j >= now.len() {
            break;
        }
        if now[j] != rows[k].kana && now[j].len() > rows[k].kana.len() && now[j].starts_with(&rows[k].kana) {
            // 逆に、VOICEVOX が 2 語を 1 句にまとめたとき (「ヤクニイテンサンリットル」→ TSV「ヤク」「ニイテンサンリットル」。
            // 小数を仮名に書き換えると、約と数と単位が 1 句になる。2026-11-28 持ち主「約2.3L のアクセントがおかしい」)、
            // TSV の句の境目で AudioQuery の句を 2 つに分ける (句の間に間は入れない)
            split_at(q, j, &rows[k].kana);
            split_at(orig, j, &rows[k].kana);
        } else if j + 1 < now.len() && now[j] != rows[k].kana && format!("{}{}", now[j], now[j + 1]) == rows[k].kana {
            for v in [&mut *q, &mut *orig] {
                let Some(aps) = v.get_mut("accent_phrases").and_then(|a| a.as_array_mut()) else { continue };
                if j + 1 >= aps.len() {
                    continue;
                }
                let next = aps.remove(j + 1);
                let ap = &mut aps[j];
                if let (Some(m), Some(nm)) = (ap.get_mut("moras").and_then(|m| m.as_array_mut()), next.get("moras").and_then(|m| m.as_array())) {
                    m.extend(nm.iter().cloned());
                }
                if let Some(pm) = next.get("pause_mora") {
                    ap["pause_mora"] = pm.clone();
                }
            }
        }
        j += 1;
        k += 1;
    }
}

/// AudioQuery の j 番目の句を、頭の拍がちょうど head (かな) になる所で 2 つの句に分ける。境目が拍に合わなければ何もしない。
/// 前の句は間なし・疑問なし、後ろの句は元の句の間と疑問を引き継ぐ。accent (東京の核) は句の中に収める (型は TSV で当て直す)
fn split_at(v: &mut Value, j: usize, head: &str) {
    let Some(aps) = v.get_mut("accent_phrases").and_then(|a| a.as_array_mut()) else { return };
    let Some(ap) = aps.get(j) else { return };
    let ms = moras(ap);
    let mut acc = String::new();
    let mut cut = None;
    for (i, m) in ms.iter().enumerate() {
        acc.push_str(m.get("text").and_then(|t| t.as_str()).unwrap_or(""));
        if acc == head {
            cut = Some(i + 1);
            break;
        }
        if acc.len() >= head.len() {
            break;
        }
    }
    let Some(c) = cut.filter(|&c| c < ms.len()) else { return };
    let accent = ap.get("accent").and_then(|a| a.as_u64()).unwrap_or(1) as usize;
    let mut first = ap.clone();
    let mut second = ap.clone();
    first["moras"] = Value::Array(ms[..c].to_vec());
    first["accent"] = json!(accent.clamp(1, c));
    first["pause_mora"] = Value::Null;
    first["is_interrogative"] = json!(false);
    second["moras"] = Value::Array(ms[c..].to_vec());
    second["accent"] = json!(accent.saturating_sub(c).clamp(1, ms.len() - c));
    aps[j] = first;
    aps.insert(j + 1, second);
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        let s = |k: &str, n: usize| pattern(k, n).unwrap().into_iter().collect::<String>();
        assert_eq!(s("H0", 4), "HHHH");
        assert_eq!(s("H2", 4), "HHDD");
        assert_eq!(s("L0", 4), "LLLH");
        assert_eq!(s("L3", 4), "LLHD");
        assert_eq!(s("L5", 4), "LLLH");
        assert!(pattern("X1", 3).is_none());
        assert_eq!(key("s14b-02.wav"), "14b-02");
    }

    #[test]
    fn split_one_phrase() {
        let m = |t: &str| json!({"text": t, "pitch": 5.5, "vowel_length": 0.1});
        let mut q = json!({"accent_phrases": [
            {"moras": [m("ハ"), m("イ")], "accent": 1, "pause_mora": {"text": "、"}},
            {"moras": [m("ヤ"), m("ク"), m("ニ"), m("イ"), m("テ"), m("ン")], "accent": 5, "pause_mora": null, "is_interrogative": false}
        ]});
        let mut o = q.clone();
        let row = |k: &str| Phrase { kana: k.into(), kind: "H0".into() };
        merge_split(&mut q, &mut o, &[row("ハイ"), row("ヤク"), row("ニイテン")]);
        assert_eq!(phrases_kana(&q), vec!["ハイ", "ヤク", "ニイテン"]);
        assert_eq!(phrases_kana(&o), vec!["ハイ", "ヤク", "ニイテン"]);
        assert_eq!(q["accent_phrases"][2]["accent"], json!(3));
        assert!(q["accent_phrases"][1]["pause_mora"].is_null());
    }
}
