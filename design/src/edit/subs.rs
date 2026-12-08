//! 字幕: 読み上げの 1 文を 13 字 × 2 行の枚に分けて折り、SRT にする (時刻は edit が声から決める)。
use unicode_normalization::UnicodeNormalization;

use crate::js::{fixed, is_space, pad, round, trim};
pub use crate::svg::chars;
use crate::tokens::tokens;

fn max() -> usize {
    tokens().subtitle.max_chars_per_line
}
fn lines_max() -> usize {
    tokens().subtitle.max_lines
}

fn kanji(c: char) -> bool {
    ('一'..='龠').contains(&c)
}

/// 折る場所の良さ (大きいほど良い)。i は「i 字目の前で折る」
fn break_score(a: &[char], i: usize) -> f64 {
    let prev = if i > 0 { a.get(i - 1).copied() } else { None };
    let next = a.get(i).copied();
    let is = |c: Option<char>, f: &dyn Fn(char) -> bool| c.is_some_and(f);
    let alnum = |c: char| c.is_ascii_digit() || c == ',' || c == '.' || c.is_ascii_alphabetic();
    if is(prev, &is_space) || is(next, &is_space) {
        return 5.0;
    }
    // 英数字の間のコロン・スラッシュ (D:5・km/h) は語の中なので折らない
    if is(prev, &|c| ":/".contains(c)) && is(next, &|c| c.is_ascii_alphanumeric()) && i >= 2 && a[i - 2].is_ascii_alphanumeric() {
        return -10.0;
    }
    if is(prev, &|c| "、。・:：/".contains(c)) {
        return 5.0;
    }
    if is(next, &|c| "→=+＞>（(「".contains(c)) {
        return 4.0;
    }
    if is(prev, &|c| ")）」".contains(c)) {
        return 4.0;
    }
    let hira = |c: char| ('ぁ'..='ん').contains(&c);
    if let Some(p) = prev
        && "はがをにでともへや".contains(p)
        && !is(next, &|c| c.is_ascii_alphanumeric())
    {
        if let Some(n) = next
            && hira(n)
        {
            // 助詞に見えて語の中の仮名 (下がり・そのもの・です・取りにくい・ときは・はず・もう・でも) は切らない
            // 助詞が 2 つ続く所 (との・では・には・にも) も切らない
            let inside = "のはも".contains(n)
                || match p {
                    'が' => "らりるれろっ".contains(n),
                    'も' => "のう".contains(n),
                    'で' => "すしきも".contains(n),
                    'に' => "くけか".contains(n),
                    'と' => "きこいし".contains(n), // 「という」「として」も語の中 (2026-11-29、「用途と / いう」で折れていた)
                    'は' => "ず".contains(n),
                    'や' => "す".contains(n),
                    _ => false,
                };
            // 後ろが仮名で続く助詞は、漢字・片仮名が続く助詞より弱い切れ目にする
            return if inside { 0.0 } else { 2.0 };
        }
        return 3.0;
    }
    if is(prev, &alnum) && is(next, &alnum) {
        return -10.0; // 数字や英字の途中では折らない
    }
    // 2026-11-29: 「年に約3 / 万5400円」で折れていた。数字の後ろの万・千・百・億は数の続き
    if is(prev, &|c| c.is_ascii_digit()) && is(next, &|c| "万千百億".contains(c)) {
        return -10.0;
    }
    if is(prev, &hira) && is(next, &|c| c.is_ascii_digit()) {
        return 2.0; // 「から 3100」「年に 2300」
    }
    // 数と単位の後 (「3万5400円 | 下がりました」「1.2倍 | になります」)
    if i >= 2 && a[i - 2].is_ascii_digit() && is(prev, &|c| "円年倍台枚本回個分秒月日歳割".contains(c)) && !is(next, &|c| c.is_ascii_alphanumeric() || "万千百".contains(c)) {
        return 2.0;
    }
    if is(prev, &|c| ('ぁ'..='ん').contains(&c)) && is(next, &|c| kanji(c) || ('ァ'..='ヶ').contains(&c)) {
        return 2.0;
    }
    // 漢字どうし・片仮名どうしの間は語の中 (「構造等変更検 / 査」「貨客兼 / 用車」、2026-11-29)。数と単位の後 (上) より後に見る
    let kata = |c: char| ('ァ'..='ヶ').contains(&c) || c == 'ー';
    if (is(prev, &kanji) && is(next, &kanji)) || (is(prev, &kata) && is(next, &kata)) {
        return -3.0;
    }
    // 漢字の後ろの送り仮名 (「公開 / されている」) は少しだけ避ける
    if is(prev, &kanji) && is(next, &hira) {
        return -0.5;
    }
    0.0
}

fn join(a: &[char]) -> String {
    a.iter().collect()
}

/// 1 行に収まらない文を、良い場所で 2 つに分ける
fn split_best(s: &str, max_left: usize, max_right: usize) -> Option<(String, String)> {
    let a: Vec<char> = s.chars().collect();
    let mut best: Option<(usize, f64)> = None;
    for i in 1..a.len() {
        let (left, right) = (join(&a[..i]), join(&a[i..]));
        let (left, right) = (trim(&left), trim(&right));
        if chars(left) > max_left || chars(right) > max_right || left.is_empty() || right.is_empty() {
            continue;
        }
        // 行頭の禁則 (句読点・小さい仮名・長音・閉じ括弧) を守る (2026-11-29、ダイジェストで 2 行目が「、」で始まっていた)
        if right.chars().next().is_some_and(|c| KINSOKU.contains(c)) {
            continue;
        }
        let balance = -(chars(left) as f64 - chars(right) as f64).abs() / 4.0;
        let score = break_score(&a, i) + balance;
        if best.is_none_or(|b| score > b.1) {
            best = Some((i, score));
        }
    }
    let (i, _) = best?;
    Some((trim(&join(&a[..i])).to_string(), trim(&join(&a[i..])).to_string()))
}

pub struct Wrapped {
    pub lines: Vec<String>,
    pub ok: bool,
}

/// 1 枚を行に折る。台本に <br> (改行) があればそれを使う
pub fn wrap_card(text: &str) -> Wrapped {
    if text.contains('\n') {
        let lines: Vec<String> = text.split('\n').map(|l| trim(l).to_string()).filter(|l| !l.is_empty()).collect();
        let ok = lines.len() <= lines_max() && lines.iter().all(|l| chars(l) <= max());
        return Wrapped { lines, ok };
    }
    if chars(text) <= max() {
        return Wrapped { lines: vec![trim(text).to_string()], ok: true };
    }
    if let Some((l, r)) = split_best(text, max(), max()) {
        return Wrapped { lines: vec![l, r], ok: true };
    }
    Wrapped { lines: vec![text.to_string()], ok: false }
}

/// 2 行に収まらない 1 枚を、収まる枚数に分ける (頭から、2 行に収まるいちばん良い所で切っていく)
pub fn split_card(text: &str) -> Vec<String> {
    if wrap_card(text).ok {
        return vec![text.to_string()];
    }
    let a: Vec<char> = text.replace('\n', " ").chars().collect();
    let mut best: Option<(usize, f64)> = None;
    for i in 1..a.len() {
        let (left, right) = (join(&a[..i]), join(&a[i..]));
        let (left, right) = (trim(&left), trim(&right));
        if left.is_empty() || right.is_empty() || !wrap_card(left).ok {
            continue;
        }
        let next = if a[i] == ' ' { a.get(i + 1).copied() } else { Some(a[i]) };
        let circled = next.is_some_and(|c| ('①'..='⑳').contains(&c));
        let score = break_score(&a, i) + if circled { 6.0 } else { 0.0 } + (chars(left) as f64 / (max() * lines_max()) as f64) * 2.0;
        if best.is_none_or(|b| score > b.1) {
            best = Some((i, score));
        }
    }
    let Some((i, _)) = best else { return vec![text.to_string()] };
    let mut out = vec![trim(&join(&a[..i])).to_string()];
    out.extend(split_card(trim(&join(&a[i..]))));
    out
}

// ---- 読み上げの全文の字幕 ---------------------------------------------------------

/// 字幕に出す文: 台本の書き方のまま (読みの置き換えの前)。読み仮名の括弧 (胴縁(どうぶち)) は外し、
/// 文の終わりの「。」は出さない
pub fn display_text(text: &str) -> String {
    let s = super::script::strip_ruby(text);
    trim(trim(&s).trim_end_matches(['。', '、'])).to_string()
}

/// 字幕の表記: 読み上げの文に、読ませるための書き方が直に書いてある所 (ディーファイブ・ナルテック・イケア) を、
/// 対応表 (読み → 表記。長い読みから) で表記に戻す。数の後の単位のカタカナ (キロ・メートル・センチ・ミリ・
/// 平方メートル) は記号 (kg・km・m・cm・mm・m²) にし、4 桁以上の数には 3 桁ごとのカンマを付ける (台本の字幕の列と同じ書き方)。
/// キロは、文が距離の話 (高速・走る・年に・境目) なら km、ほかは kg
pub fn written(text: &str, notation: &[(String, String)]) -> String {
    use regex::Regex;
    use std::sync::LazyLock;
    static UNIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([0-9][0-9.]*)(平方メートル|キロ|メートル|センチ|ミリ)").unwrap());
    static TIMES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([0-9](?:mm|cm|m))かける([0-9])").unwrap());
    static BIG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^0-9.,万千])([0-9]{4,})(kg|km|mm|cm|m²|m|円)").unwrap());
    let mut s = super::script::strip_ruby(text);
    for (reading, surface) in notation {
        // 表の読みは空白を詰めてある (「デリカ ディーファイブ」→「デリカディーファイブ」) ので、字の間の空白は無視して当てる
        let pat: Vec<String> = reading.chars().filter(|c| !c.is_whitespace()).map(|c| regex::escape(&c.to_string())).collect();
        if let Ok(r) = Regex::new(&pat.join(r"\s?")) {
            s = r.replace_all(&s, regex::NoExpand(surface)).into_owned();
        }
    }
    // 片仮名と英字の間は空白で区切る (「デリカD:5」→「デリカ D:5」。表の書き方は空白を詰めてある)
    static KATA_LATIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([ァ-ヶー])([A-Za-z])").unwrap());
    s = KATA_LATIN.replace_all(&s, "$1 $2").into_owned();
    let km = ["高速", "走", "年に", "年5800", "境目", "距離"].iter().any(|w| text.contains(w));
    s = UNIT
        .replace_all(&s, |m: &regex::Captures| {
            let u = match &m[2] {
                "平方メートル" => "m²",
                "キロ" if km => "km",
                "キロ" => "kg",
                "メートル" => "m",
                "センチ" => "cm",
                _ => "mm",
            };
            format!("{}{u}", &m[1])
        })
        .into_owned();
    s = TIMES.replace_all(&s, "$1×$2").into_owned();
    s = BIG
        .replace_all(&s, |m: &regex::Captures| {
            let d: Vec<char> = m[2].chars().collect();
            let mut out = String::new();
            for (i, c) in d.iter().enumerate() {
                if i > 0 && (d.len() - i).is_multiple_of(3) {
                    out.push(',');
                }
                out.push(*c);
            }
            format!("{}{out}{}", &m[1], &m[3])
        })
        .into_owned();
    s
}

/// 行頭に置かない字 (禁則): 句読点・小さい仮名・長音・閉じ括弧
const KINSOKU: &str = "、。，．,.!?！？ゃゅょっぁぃぅぇぉゎャュョッァィゥェォヮヵヶーー)）」』】〕]";

/// 字幕の字 (display_text の字) ごとに、「この字の前で折ってよい文節の切れ目か」を、VOICEVOX の句 (accent_phrases) の
/// 境目から決める。kana は AudioQuery の kana (句は / と 、 で区切り、' と _ は印)。表記の字と読みの仮名を、
/// 仮名は仮名どうし (は→ワ・へ→エ・を→オ・う→オ・い→エ・ー→母音 のゆれを許す)、漢字・数字・英字は 1 拍以上の何か、
/// 記号は 0 拍として当てる。当てられなければ None (今の規則に任せる)
pub fn phrase_bounds(display: &str, kana: &str) -> Option<Vec<bool>> {
    let a: Vec<char> = display.chars().collect();
    let phrases: Vec<String> = kana.split(['/', '、']).map(|p| p.chars().filter(|c| !"'_".contains(*c)).collect()).collect();
    let flat: String = phrases.concat();
    let mut ends = std::collections::HashSet::new();
    let mut acc = 0usize;
    for p in &phrases {
        acc += p.chars().count();
        ends.insert(acc);
    }
    let kata = |c: char| if ('ぁ'..='ゖ').contains(&c) { char::from_u32(c as u32 + 0x60).unwrap_or(c) } else { c };
    let mut pat = String::from("^");
    for &c in &a {
        let k = kata(c);
        let alt = match k {
            'ハ' => "(ハ|ワ)".to_string(),
            'ヘ' => "(ヘ|エ)".to_string(),
            'ヲ' => "(ヲ|オ)".to_string(),
            'ウ' => "(ウ|オ|ー)".to_string(),
            'イ' => "(イ|エ|ー)".to_string(),
            'ヂ' => "(ヂ|ジ)".to_string(),
            'ヅ' => "(ヅ|ズ)".to_string(),
            'ー' => "(ー|ア|イ|ウ|エ|オ)".to_string(),
            k if ('ァ'..='ヶ').contains(&k) => format!("({})", regex::escape(&k.to_string())),
            k if k.is_alphanumeric() => "(.+?)".to_string(),
            _ => "()".to_string(),
        };
        pat.push_str(&alt);
    }
    pat.push_str(".*$");
    let re = regex::Regex::new(&pat).ok()?;
    let m = re.captures(&flat)?;
    let mut out = vec![false; a.len() + 1];
    for (i, item) in out.iter_mut().enumerate().take(a.len()).skip(1) {
        // i 字目の前 = i-1 字目の当てた所の終わり
        let end = m.get(i).map(|g| flat[..g.end()].chars().count()).unwrap_or(0);
        // 英数字と英数字・数の記号 (. , × : /) の間は、句の境目に当たっても語の中なので折らない (「60cm」「1.3m」「D:5」)
        let word = |c: char| c.is_ascii_alphanumeric() || ".,×:/²%".contains(c);
        let inside = word(a[i - 1]) && word(a[i]);
        *item = ends.contains(&end) && !KINSOKU.contains(a[i]) && !inside;
    }
    Some(out)
}

/// 字幕の枚と行の切れ目のうち、文節 (句) の切れ目でも読点・空白の後でもない所 (語の途中で折れている所)
pub fn bad_breaks(display: &str, bounds: &[bool], cards: &[String]) -> Vec<String> {
    let a: Vec<char> = display.chars().collect();
    let mut out = Vec::new();
    let mut cur = 0usize;
    let lines: Vec<&str> = cards.iter().flat_map(|c| c.split('\n')).collect();
    for (li, line) in lines.iter().enumerate() {
        let lc: Vec<char> = line.chars().collect();
        // 行の頭を探す (空白・読点を飛ばす)
        while cur < a.len() && lc.first().is_some_and(|f| a[cur] != *f) {
            cur += 1;
        }
        cur += lc.len();
        if li + 1 == lines.len() || cur >= a.len() {
            continue;
        }
        let ok = bounds.get(cur).copied().unwrap_or(false) || "、。 ".contains(a[cur.saturating_sub(1)]) || "、。 ".contains(a[cur]);
        if !ok {
            let s0 = cur.saturating_sub(6);
            let s1 = (cur + 6).min(a.len());
            out.push(format!("{} / {}", join(&a[s0..cur]), join(&a[cur..s1])));
        }
    }
    out
}

/// 枚の文を 1〜2 行に折る。行の切れ目も読点・文節の切れ目 (強さ 2 以上) だけにし、行の終わりの読点は出さない。
/// 折れなければ None
fn fold_lines(card: &str) -> Option<String> {
    let t = trim(card);
    if chars(t) <= max() {
        return Some(t.to_string());
    }
    let a: Vec<char> = t.chars().collect();
    let mut best: Option<(String, f64)> = None;
    for i in 1..a.len() {
        let sc = break_score(&a, i);
        if sc < 2.0 {
            continue;
        }
        let (l, r) = (join(&a[..i]), join(&a[i..]));
        let (l, r) = (trim(trim(&l).trim_end_matches('、')), trim(&r));
        if l.is_empty() || r.is_empty() || chars(l) > max() || chars(r) > max() {
            continue;
        }
        let score = sc - (chars(l) as f64 - chars(r) as f64).abs() / 4.0;
        if best.as_ref().is_none_or(|b| score > b.1) {
            best = Some((format!("{l}\n{r}"), score));
        }
    }
    best.map(|b| b.0)
}

/// 1 文を、13 字 × 2 行に収まる枚に分ける。枚の切れ目も行の切れ目も、読点・文節の切れ目 (助詞の後・仮名から漢字へ)
/// だけにし、句の途中では切らない。枚の数がいちばん少なく、その中で読点で切れて、長さがそろう分け方を選ぶ (動的計画法)。
/// 返す枚は、2 行なら改行で行を分けてある
pub fn sentence_cards(text: &str) -> Vec<String> {
    sentence_cards_b(text, None)
}

/// sentence_cards に、文節 (VOICEVOX の句) の切れ目 (phrase_bounds) を足したもの。bounds があれば、枚と行の切れ目は
/// 句の切れ目か読点・空白の後だけにする (13 字に収まらなければ、今の規則に落とす)。行頭の禁則も守る
pub fn sentence_cards_b(text: &str, bounds: Option<&[bool]>) -> Vec<String> {
    let s = display_text(text);
    let a: Vec<char> = s.chars().collect();
    let n = a.len();
    let Some(bd) = bounds.filter(|b| b.len() == n + 1) else { return sentence_cards_old(text) };
    if n == 0 {
        return vec![];
    }
    // i 字目の前で折る強さ (折れない所は負)
    let score = |i: usize| -> f64 {
        if i == 0 || i >= n {
            return 5.0;
        }
        if KINSOKU.contains(a[i]) {
            return -1.0;
        }
        let b = break_score(&a, i);
        // 句の切れ目は 3。前の規則でも良い所 (助詞の後・読点) はさらに上げる (「や / ないと」のような弱い切れ目より先に選ぶ)
        // ただし数の途中 (「3 / 万5400円」など、break_score が -5 以下) は句の切れ目でも折らない (2026-11-29、場面 1 で「年に約3 / 万5400円」と折れていた)
        if bd[i] && b > -5.0 {
            3.0 + 0.5 * b.max(0.0)
        } else if b >= 5.0 {
            b
        } else {
            -1.0
        }
    };
    let clean = |i: usize, j: usize| trim(trim(&join(&a[i..j])).trim_end_matches('、')).to_string();
    let fold = |i: usize, j: usize| -> Option<String> {
        let t = clean(i, j);
        if chars(&t) <= max() {
            return Some(t);
        }
        let mut best: Option<(String, f64)> = None;
        for k in i + 1..j {
            let sc = score(k);
            if sc < 2.0 {
                continue;
            }
            let (l, r) = (clean(i, k), clean(k, j));
            if l.is_empty() || r.is_empty() || chars(&l) > max() || chars(&r) > max() {
                continue;
            }
            let v = sc - (chars(&l) as f64 - chars(&r) as f64).abs() / 4.0;
            if best.as_ref().is_none_or(|b| v > b.1) {
                best = Some((format!("{l}\n{r}"), v));
            }
        }
        best.map(|b| b.0)
    };
    if let Some(one) = fold(0, n) {
        return vec![one];
    }
    let mut cand: Vec<(usize, f64)> = vec![(0, 5.0)];
    for i in 1..n {
        let sc = score(i);
        if sc >= 2.0 {
            cand.push((i, sc));
        }
    }
    cand.push((n, 5.0));
    let total = chars(&s) as f64;
    let per = (max() * lines_max()) as f64;
    let target = total / (total / per).ceil().max(1.0);
    let m = cand.len();
    let mut best: Vec<Option<(f64, usize)>> = vec![None; m];
    best[0] = Some((0.0, 0));
    for k in 1..m {
        for p in 0..k {
            let Some((c0, _)) = best[p] else { continue };
            let card = clean(cand[p].0, cand[k].0);
            if card.is_empty() || fold(cand[p].0, cand[k].0).is_none() {
                continue;
            }
            let len = chars(&card) as f64;
            // 枚の終わりが、読点のあとの「〜の」の切れ端 (6 字まで、か「〜の〜の」と名詞が続くもの) だと、
            // 「並行輸入車の | 審査の決まりで」のように名詞句が 2 枚に割れる (2026-12-02)。枚の数が同じなら避ける (重み 60。枚を 1 枚
            // 増やすほどは重くしない。行の折り目はそのまま)。ほかの所で割るほうが悪いときは残る: 17b「その年度の | 乗用の…」。
            // 「12か月分の」・「いちばん重い仕様の」は読点のあと 7 字以上で「の」が 1 つなので、もともと数えない
            let (from, to) = (cand[p].0, cand[k].0);
            let tail: Vec<char> = a[from..to].iter().rev().take_while(|&&c| c != '、').copied().collect();
            let after_comma = !tail.is_empty() && tail.len() < to - from;
            let no_cut = if k < m - 1 && after_comma && a[to - 1] == 'の' && (tail.len() <= 6 || tail[1..].contains(&'の')) { 60.0 } else { 0.0 };
            let cost = c0 + 1000.0 + (5.0 - cand[k].1) * 40.0 + (len - target).powi(2) + if len < 5.0 { 300.0 } else { 0.0 } + no_cut;
            if best[k].is_none_or(|b| cost < b.0) {
                best[k] = Some((cost, p));
            }
        }
    }
    if best[m - 1].is_none() {
        return sentence_cards_old(text);
    }
    let mut cuts = vec![m - 1];
    while *cuts.last().unwrap() != 0 {
        let k = *cuts.last().unwrap();
        cuts.push(best[k].unwrap().1);
    }
    cuts.reverse();
    cuts.windows(2).map(|w| fold(cand[w[0]].0, cand[w[1]].0).unwrap_or_default()).collect()
}

/// 前の分け方 (読点・助詞の後・仮名から漢字へ)。文節の切れ目が分からないときに使う
fn sentence_cards_old(text: &str) -> Vec<String> {
    let s = display_text(text);
    let a: Vec<char> = s.chars().collect();
    let n = a.len();
    if n == 0 {
        return vec![];
    }
    let clean = |i: usize, j: usize| trim(trim(&join(&a[i..j])).trim_end_matches('、')).to_string();
    if let Some(one) = fold_lines(&clean(0, n)) {
        return vec![one];
    }
    // 切れ目の候補 (i 字目の前)。強さ: 読点・空白 5、括弧 4、助詞の後 3、仮名から漢字 2
    let mut cand: Vec<(usize, f64)> = vec![(0, 5.0)];
    for i in 1..n {
        let sc = break_score(&a, i);
        if sc >= 2.0 {
            cand.push((i, sc));
        }
    }
    cand.push((n, 5.0));
    let total = chars(&s) as f64;
    let per = (max() * lines_max()) as f64;
    let cards = (total / per).ceil().max(1.0);
    let target = total / cards;
    // best[k] = 候補 k までを分けたときの (費用, 前の候補)
    let m = cand.len();
    let mut best: Vec<Option<(f64, usize)>> = vec![None; m];
    best[0] = Some((0.0, 0));
    for k in 1..m {
        for p in 0..k {
            let Some((c0, _)) = best[p] else { continue };
            let card = clean(cand[p].0, cand[k].0);
            if card.is_empty() || fold_lines(&card).is_none() {
                continue;
            }
            let len = chars(&card) as f64;
            let cost = c0 + 1000.0 + (5.0 - cand[k].1) * 40.0 + (len - target).powi(2) + if len < 5.0 { 300.0 } else { 0.0 };
            if best[k].is_none_or(|b| cost < b.0) {
                best[k] = Some((cost, p));
            }
        }
    }
    if best[m - 1].is_none() {
        // 文節の切れ目だけでは収まらない (長い英数字など): 前の分け方 (どこでも切る) に任せる
        return split_card(&clean(0, n));
    }
    let mut cuts = vec![m - 1];
    while *cuts.last().unwrap() != 0 {
        let k = *cuts.last().unwrap();
        cuts.push(best[k].unwrap().1);
    }
    cuts.reverse();
    cuts.windows(2).map(|w| fold_lines(&clean(cand[w[0]].0, cand[w[1]].0)).unwrap_or_default()).collect()
}

// ---- 文に当てる ---------------------------------------------------------------

/// 見比べる形: NFKC・空白と記号を外す・3 桁ごとのカンマを外す
pub fn norm(s: &str) -> Vec<char> {
    let n: Vec<char> = s.nfkc().collect();
    let mut out = Vec::new();
    for (i, &c) in n.iter().enumerate() {
        // 3 桁ごとのカンマ (数字の間) を外す
        if c == ',' && i > 0 && n[i - 1].is_ascii_digit() && n.len() >= i + 4 && n[i + 1..i + 4].iter().all(|d| d.is_ascii_digit()) {
            continue;
        }
        if is_space(c) || "、。・「」『』()（）/:：=→+-−〜~".contains(c) {
            continue;
        }
        out.push(c);
    }
    out
}

#[derive(Clone, Debug)]
pub struct Sub {
    pub start: i64,
    pub end: i64,
    pub lines: Vec<String>,
    pub scene: String,
    /// 同じ文の前の枚から続けて出す (フェードせずに替える)
    pub cut_in: bool,
    /// 同じ文の次の枚にそのまま替わる (フェードしない)
    pub cut_out: bool,
    /// 話す人 (tokens の voice.speakers の鍵。字幕の色を決める。2026-11-30)
    pub speaker: String,
}

fn ts(frames: i64, fps: f64) -> String {
    let ms = round((frames as f64 / fps) * 1000.0) as i64;
    let (h, m, s) = (ms / 3600000, (ms / 60000) % 60, (ms / 1000) % 60);
    format!("{}:{}:{},{}", pad(h, 2, '0'), pad(m, 2, '0'), pad(s, 2, '0'), pad(ms % 1000, 3, '0'))
}

pub fn srt(subs: &[Sub], fps: f64) -> String {
    subs.iter().enumerate().map(|(i, s)| format!("{}\n{} --> {}\n{}\n", i + 1, ts(s.start, fps), ts(s.end, fps), s.lines.join("\n"))).collect::<Vec<_>>().join("\n")
}

/// 字幕の決まりを満たすか (13 字 × 2 行・1 秒以上・1 秒の字数 subtitle.charsPerSecond まで)
pub fn check_sub(s: &Sub, fps: f64) -> Vec<String> {
    let t = &tokens().subtitle;
    let mut out = Vec::new();
    let sec = (s.end - s.start) as f64 / fps;
    if s.lines.len() > lines_max() {
        out.push(format!("{} 行", s.lines.len()));
    }
    for l in &s.lines {
        if chars(l) > max() {
            out.push(format!("1 行 {} 字: {l}", chars(l)));
        }
    }
    if sec < t.min_seconds - 1e-6 {
        out.push(format!("{} 秒 (1 秒より短い)", fixed(sec, 2)));
    }
    let n = chars(&s.lines.join("")) as f64;
    if n / sec > t.chars_per_second + 1e-6 {
        out.push(format!("1 秒 {} 字 ({} 字 / {} 秒)", fixed(n / sec, 1), n, fixed(sec, 2)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrase_breaks() {
        crate::tokens::init(None).unwrap(); // tokens.json (cargo test は design/ で動く)
        // 持ち主の指摘「外した場所とも / との荷室」: 句の切れ目は「場所と | もとの」
        let d = "外した場所ともとの荷室を合わせて";
        let bd = phrase_bounds(d, "ハズシタ'バショト/モ'トノ/ニ'シツオ/アワセテ").unwrap();
        assert!(bd[6] && !bd[5] && !bd[7]);
        // 行に折るなら句の切れ目で
        let cards = sentence_cards_b(
            "外した場所ともとの荷室を合わせて、長さ2メートル、幅1.3メートル",
            Some(
                &phrase_bounds(
                    &display_text("外した場所ともとの荷室を合わせて、長さ2メートル、幅1.3メートル"),
                    "ハズシタ'バショト/モ'トノ/ニ'シツオ/アワセテ、ナ'ガサ/ニメ'エトル、ハ'バ/イッテンサンメ'エトル",
                )
                .unwrap(),
            ),
        );
        assert!(!cards.join("|").contains("とも\n"), "{cards:?}");
        assert!(!cards.join("|").contains("とも|"), "{cards:?}");
    }

    #[test]
    fn no_card_cut_after_short_no() {
        crate::tokens::init(None).unwrap();
        // 08b-03 (2026-12-02): 「並行輸入車の | 審査の決まりで」と、名詞句を 2 枚に割らない
        let t = "車検証が箱型の車でも、並行輸入車の審査の決まりでステーションワゴンに分けられる車は、同じ扱いです。";
        let kana = "シャケン'/ショオガ'/ハコガタノ'/クルマデモ'、ヘエコオユニュウシャ'ノ/シ'ンサノ/キマリデ'/_ステエションワ'ゴンニ/ワケラレ'ル/クルマワ'、オナジ'/ア_ツカイデ'_ス";
        let cards = sentence_cards_b(t, Some(&phrase_bounds(&display_text(t), kana).unwrap()));
        assert!(cards.len() >= 2, "{cards:?}");
        assert!(!cards.iter().any(|c| c.ends_with("並行輸入車の")), "{cards:?}");
    }

    #[test]
    fn no_break_inside_numbers() {
        crate::tokens::init(None).unwrap();
        // 場面 1: 句の切れ目が「約3 | 万5400円」にあっても、数の途中では折らない (2026-11-29)
        let t = "維持費は、税と自賠責を合わせて、年に約3万5400円安うなりました";
        let d: Vec<char> = display_text(t).chars().collect();
        // 句の切れ目: 読点の後と「万」の前 (VOICEVOX が「約3 / 万5400円」と句を分けた形)
        let bd: Vec<bool> = (0..=d.len()).map(|i| i == 0 || i == d.len() || (i < d.len() && (d[i] == '万' || d[i - 1] == '、'))).collect();
        let cards = sentence_cards_b(t, Some(&bd));
        assert!(!cards.iter().any(|c| c.contains("3\n万") || c.starts_with('万')), "{cards:?}");
    }

    #[test]
    fn counts_without_spaces() {
        assert_eq!(chars("税だけ: 乗用 61,400円"), 13);
        assert_eq!(chars("③ 荷物の重さ > 人の重さ"), 11);
    }

    #[test]
    fn full_sentence_cards() {
        crate::tokens::init(None).unwrap(); // tokens.json (cargo test は design/ で動く)
        // 短い文は 1 枚。「。」は出さない
        assert_eq!(sentence_cards("まず、言葉をそろえます。"), vec!["まず、言葉をそろえます"]);
        // 読み仮名の括弧は外す (字幕は台本の書き方)
        assert_eq!(display_text("胴縁(どうぶち)を付けます。"), "胴縁を付けます");
        // 長い文は 13 字 × 2 行に収まる枚に、読点・文節の切れ目で分ける。行の切れ目も文節の切れ目だけ
        let s = "税と自賠責を合わせた維持費は、年に約3万5千円下がりました。";
        let c = sentence_cards(s);
        assert_eq!(c.len(), 2, "{c:?}");
        assert_eq!(c[0], "税と自賠責を\n合わせた維持費は");
        let ok = |c: &[String]| c.iter().all(|x| wrap_card(x).ok && x.split('\n').all(|l| !l.starts_with('、') && !l.ends_with('、')));
        assert!(ok(&c), "{c:?}");
        // 行の頭に読点を置かない (「ディーファイブは」で折り、行の終わりの読点は出さない)
        assert_eq!(sentence_cards("このデリカ ディーファイブは、3人乗りの1ナンバーです。"), vec!["このデリカ ディーファイブは\n3人乗りの1ナンバーです"]);
        // 語の途中 (下が|りました・節|約) では折らない
        let c = sentence_cards("と思わなくもないですが、節約のために飲み込みましょう。");
        assert!(ok(&c) && c.iter().all(|x| !x.contains("節\n")), "{c:?}");
        let c = sentence_cards(s);
        assert!(c.iter().all(|x| !x.contains("下が\n")), "{c:?}");
        let c = sentence_cards("持ち主は、3ナンバーのデリカ D:5を、自分で1ナンバーにしました。");
        assert!(c.iter().all(|x| !x.contains("D:\n") && !x.ends_with("D:")), "{c:?}");
        let c = sentence_cards("休日によく乗るなら、年に2300キロから3100キロで、元が取れなくなります。");
        assert!(ok(&c) && c.iter().all(|x| !x.contains("か\nら")), "{c:?}");
        let long = "同じ車でも、用途が変わると、税金の区分が変わるし、高速道路の料金の区分も変わるので、どこで元が取れなくなるかを計算したのだ。";
        let c = sentence_cards(long);
        assert!(c.len() >= 3 && ok(&c), "{c:?}");
    }

    #[test]
    fn norm_drops_thousands() {
        assert_eq!(norm("1,890kg → 250kg").iter().collect::<String>(), "1890kg250kg");
    }
}
