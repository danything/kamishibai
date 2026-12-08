//! 台本の「読みの注意」に無いが、VOICEVOX 0.26.2 が読み違えたもの (書き出して readings.md の仮名で見つけた)。
//! 台本の表に足したら、ここからは消してよい (台本の表が先に当たる)。
//!
//! この表と台本の「読みの注意」をまとめたものが「表記 → 読み」の対応表になる。声は読み (surface を reading に
//! 置き換えた文)、字幕は表記 (読み上げの文に読みが直に書いてある所を、reading から surface に戻した文) を使う。

pub struct Extra {
    pub surface: &'static str,
    pub reading: &'static str,
    pub found: &'static str,
}

pub const EXTRA_READINGS: &[Extra] = &[
    Extra { surface: "扱い", reading: "あつかい", found: "01 場面 12「トラックの扱いで」が「トラックノコイデ」" },
    Extra { surface: "立てて", reading: "たてて", found: "01 場面 11「境目として立てています」が「サカイメトシテダテテイマス」" },
    Extra { surface: "荷物置き", reading: "にもつおき", found: "02 場面 6・11「荷物置き」が「ニモノオキ」" },
    Extra { surface: "台の", reading: "だいの", found: "02 場面 5・6「台の高さ」「台の上」が「タイノ」(ほかの文は「ダイ」)" },
    // 2026-11-23 の全文の点検 (持ち主「年が、とし、と読まれている」)
    // 持ち主「『毎年』が『まいねん』って読みになってる」(2026-11-23): 毎年は まいとし。「年に → ねんに」が「毎年に」に当たらないよう、長い語で先に当てる
    // 2026-11-28 の持ち主の頼み (場面 15 のスマッシュカット「NEXCO、ふんさ——」)
    // 2026-11-28 持ち主「『最大の値』が『さいだいのね』になっている」。値段 (ねだん) には当てない (長い語だけに当てる)
    Extra {
        surface: "最大の値", reading: "さいだいのあたい", found: "01 場面 9b「算出される最大の値にする決まりです」・場面 10「最大の値にするんで」がサイダイノネ"
    },
    Extra { surface: "NEXCO", reading: "ネクスコ", found: "01 場面 15「NEXCO、ふんさ——」" },
    Extra {
        surface: "毎年に", reading: "まいとしに", found: "01 場面 16「車検が毎年になること」が「年に → ねんに」で「マイネンニ」になっていた (持ち主の指摘)"
    },
    Extra { surface: "年に", reading: "ねんに", found: "01 場面 1・12・14・14b・15・19「年に8000円」など 10 か所が「トシニ」" },
    Extra { surface: "年8000", reading: "ねん8000", found: "01 場面 12「この差の年8000円」が「トシハッセン」(2026-11-23 の書き直しのあと)" },
    Extra { surface: "年5800", reading: "ねん5800", found: "01 場面 19「平日に年5800キロも」が「トシゴセン」(2026-11-23 の書き直しのあと。前は年6000)" },
    Extra { surface: "車検証", reading: "しゃけんしょう", found: "01 場面 2「車検証には」が「クルマケンショオ」" },
    Extra { surface: "出し入れ口", reading: "だしいれぐち", found: "01 場面 6・11「出し入れ口」が「ダシイレコオ」" },
    Extra { surface: "描き起こした", reading: "かきおこした", found: "01 場面 3「描き起こした絵」が「エガキオコシタ」" },
    Extra { surface: "辺を", reading: "へんを", found: "02 場面 7「1220ミリの辺を」が「アタリオ」" },
    Extra { surface: "1箱", reading: "ひとはこ", found: "02 場面 10「ビスが1箱で」が「ヒトパコ」" },
    Extra { surface: "前半分", reading: "まえはんぶん", found: "02 場面 5「タイヤハウスの、前半分の上」が「ゼンハンブン」" },
    // 字幕の表記 (読み上げの文に、読ませるためのカタカナが直に書いてある所を、字幕では元の表記に戻す)
    Extra { surface: "D:5", reading: "ディーファイブ", found: "字幕の表記: 02 の台本の「読みの注意」に無い (01 には「デリカ D:5」がある)" },
    Extra { surface: "IKEA", reading: "イケア", found: "字幕の表記: 02 場面 4・10 の「イケア」" },
    Extra { surface: "Web", reading: "ウェブ", found: "字幕の表記: 01 場面 17 の「ウェブで再セットアップ」(コンテは Web)" },
    // 2026-11-23 にこちらで決めた読み (自動車の型式は、国交省の書き方でも「かたしき」)
    Extra {
        surface: "型式", reading: "かたしき", found: "01 場面 9b「同じ型式の仕様のなかで」が「ケイシキ」。自動車の型式は国交省の書き方でも「かたしき」"
    },
    Extra { surface: "床板", reading: "ゆかいた", found: "02 場面 4・6「床板」が「トコイタ」" },
    // 持ち主の指摘 (2026-11-23): 「3人乗りで通っています」が「カヨッテイマス」。この動画の「通る」は全部「検査に通る」
    Extra {
        surface: "通っ", reading: "とおっ", found: "01 場面 1「3人乗りで通っています」などが「カヨッ」(持ち主の指摘)。通って・通った・通っています をまとめて"
    },
    Extra {
        surface: "開いた口", reading: "あいたくち", found: "01 場面 11a「開いた口」が「ヒライタクチ」。慣用の言い方で「あいたくち」(持ち主、2026-11-23)"
    },
    // 持ち主の答え (2026-11-23): PLUFSIG は「ペルフスィッグ」。字幕のルビにも使う
    Extra { surface: "PLUFSIG", reading: "ペルフスィッグ", found: "持ち主の答え (2026-11-23)。今の読み上げの文には出てこない (字幕のルビ用)" },
    // 丁寧な関西弁に書き直す (2026-11-23、持ち主)。形容詞のウ音便は、VOICEVOX が「タカウ」のように字のまま読みやすいので、先に読みを当てておく。
    // 字幕は台本の表記 (高う) のまま出る (読みは 3 字以上なので、字幕の表記に戻す表にも入る)
    Extra { surface: "高う", reading: "たこう", found: "関西弁のウ音便 (高く → 高う)。VOICEVOX は「タカウ」と読みやすい" },
    Extra { surface: "安う", reading: "やすう", found: "関西弁のウ音便 (安く → 安う)" },
    Extra { surface: "早う", reading: "はよう", found: "関西弁のウ音便 (早く → 早う)" },
    Extra { surface: "長う", reading: "なごう", found: "関西弁のウ音便 (長く → 長う)" },
    Extra { surface: "広う", reading: "ひろう", found: "関西弁のウ音便 (広く → 広う)" },
    Extra { surface: "良う", reading: "よう", found: "関西弁のウ音便 (良く → 良う)" },
];

/// 読みが分からず、持ち主に聞きたいもの (VOICEVOX の読みのままにしてある)
pub const UNSURE: &[(&str, &str)] = &[];

/// 小数の読みの規則 (持ち主「2.6L も『にてん』って聞こえる。話すときは『にーてんロク』じゃない？」、2026-11-23)。
/// 小数点の前の 1 桁の数と、小数点のあとを 1 つずつ読む桁の「2」と「5」は伸ばして読む (ニー・ゴー)。例: 2.6 → にーてんろく、
/// 5.5 → ごおてんごお、0.25 → れいてんにいごお。2 か 5 を含む小数だけを仮名に書き換え、ほかの小数は VOICEVOX の読みのまま。
/// 「2人」「5年」のような助数詞の付く整数は変えない。台本の「読みの注意」の表 (語ごとの読み) より先に当てる。
/// 返すのは (書き換えた文, 当たった数の一覧)
pub fn decimal_reading(s: &str) -> (String, Vec<String>) {
    use regex::Regex;
    use std::sync::LazyLock;
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^0-9.,])([0-9])\.([0-9]+)").unwrap());
    let name = |d: char, long: bool| -> &'static str {
        match d {
            '0' => "れい",
            '1' => "いち",
            '2' => {
                if long {
                    "にー"
                } else {
                    "に"
                }
            }
            '3' => "さん",
            '4' => "よん",
            '5' => {
                if long {
                    "ごー"
                } else {
                    "ご"
                }
            }
            '6' => "ろく",
            '7' => "なな",
            '8' => "はち",
            _ => "きゅう",
        }
    };
    let mut hits = Vec::new();
    let out = R
        .replace_all(s, |m: &regex::Captures| {
            let (int, dec) = (m[2].chars().next().unwrap_or('0'), &m[3]);
            if !(int == '2' || int == '5' || dec.contains(['2', '5'])) {
                return m[0].to_string();
            }
            // 小数点の前は「いっ・はっ」の促音にする (1.2 → いってん)
            let head = match int {
                '1' => "いっ".to_string(),
                '8' => "はっ".to_string(),
                d => name(d, true).to_string(),
            };
            let tail: String = dec.chars().map(|d| name(d, true)).collect();
            let kana = format!("{head}てん{tail}");
            hits.push(format!("{}.{dec} → {kana}", &m[2]));
            format!("{}{kana}", &m[1])
        })
        .into_owned();
    (out, hits)
}

#[cfg(test)]
mod tests {
    #[test]
    fn decimals() {
        assert_eq!(super::decimal_reading("約2.6平方メートル").0, "約にーてんろく平方メートル");
        assert_eq!(super::decimal_reading("5.5と0.25と1.3").0, "ごーてんごーとれいてんにーごーと1.3");
        assert_eq!(super::decimal_reading("1.2倍").0, "いってんにー倍");
        assert_eq!(super::decimal_reading("2人で5年").0, "2人で5年");
    }
}
