//! 台本の「読みの注意」に無いが、VOICEVOX 0.26.2 が読み違える語のうち、どの作品でも正しい読み (道具の側の表)。
//! 作品に固有の読み (固有名詞・その作品の文脈でしか正しくない読み) と見つけた所のメモは、作品の readings.toml に書く。
//! 当てる順: 台本の表 → 作品の readings.toml → この表 (同じ語は先のものだけ)。
//!
//! この表と台本の「読みの注意」をまとめたものが「表記 → 読み」の対応表になる。声は読み (surface を reading に
//! 置き換えた文)、字幕は表記 (読み上げの文に読みが直に書いてある所を、reading から surface に戻した文) を使う。

pub struct Extra {
    pub surface: &'static str,
    pub reading: &'static str,
    /// 何をどう読み違えるか
    pub found: &'static str,
}

pub const EXTRA_READINGS: &[Extra] = &[
    Extra { surface: "扱い", reading: "あつかい", found: "「の扱いで」を「ノコイデ」と読む" },
    Extra { surface: "荷物置き", reading: "にもつおき", found: "「ニモノオキ」と読む" },
    Extra { surface: "最大の値", reading: "さいだいのあたい", found: "「サイダイノネ」と読む。値段 (ねだん) に当たらないよう長い語で" },
    Extra { surface: "毎年に", reading: "まいとしに", found: "「マイネンニ」と読む" },
    Extra { surface: "車検証", reading: "しゃけんしょう", found: "「クルマケンショオ」と読む" },
    Extra { surface: "出し入れ口", reading: "だしいれぐち", found: "「ダシイレコオ」と読む" },
    Extra { surface: "描き起こした", reading: "かきおこした", found: "「エガキオコシタ」と読む" },
    Extra { surface: "1箱", reading: "ひとはこ", found: "「ヒトパコ」と読む" },
    Extra { surface: "床板", reading: "ゆかいた", found: "「トコイタ」と読む" },
    Extra { surface: "開いた口", reading: "あいたくち", found: "「ヒライタクチ」と読む (慣用の言い方は「あいたくち」)" },
    // 字幕の表記 (読み上げの文に、読ませるためのカタカナが直に書いてある所を、字幕では元の表記に戻す)
    Extra { surface: "IKEA", reading: "イケア", found: "字幕の表記" },
    Extra { surface: "Web", reading: "ウェブ", found: "字幕の表記" },
    Extra { surface: "NEXCO", reading: "ネクスコ", found: "英字のまま読む" },
    // 関西弁の形容詞のウ音便。VOICEVOX は「タカウ」のように字のまま読みやすいので、先に読みを当てる。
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
