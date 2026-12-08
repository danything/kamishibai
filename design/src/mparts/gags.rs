//! 01 の笑いどころの大きい一枚 (2026-11-29、持ち主「笑いの要素が弱いかも。画面内で文字でちょろっと出してもわからん」)。
//! 隅の小さい注釈 (joke_note・screen_note) の代わりに、声で淡々と言ったあとの間に、画面の真ん中に大きく出す。
//! 事実は持ち主の答えの範囲だけ (作らない)。reveal/01/*.toml の [[cut]] の pic で使う
use super::kit::*;
use crate::scenes::Scene;

pub const PARTS: &[Scene] = &[
    Scene { id: "m-g-yafuoku", title: "大きい一枚「ヤフオクで売りました」(01 場面 3)", make: |c| gag_card(c, &["ヤフオクで", "売りました"]) },
    Scene { id: "m-g-cainz", title: "大きい一枚「近所のカインズで買ったもんです。値段は、あとで」(01 場面 11b)", make: |c| gag_card(c, &["近所のカインズで", "買ったもんです", "値段は、あとで"]) },
    Scene { id: "m-g-iutemiru", title: "大きい一枚「言うてみるもんやな」(01 場面 11c。2026-11-30 に掛け合いの台本に合わせた)", make: |c| gag_card(c, &["言うてみる", "もんやな"]) },
    Scene { id: "m-g-noseru", title: "大きい一枚「乗せる人がおらん」(01 場面 12)", make: |c| gag_card(c, &["どうせ", "乗せる人がおらん"]) },
    Scene { id: "m-g-gyosha", title: "大きい一枚「業者に頼むと、浮いた税金が消えます」(01 場面 17)", make: |c| gag_card(c, &["業者に頼むと", "浮いた税金が", "消えます"]) },
    Scene { id: "m-g-nedan", title: "大きい一枚「カインズのネットの値段は、覚えてません」(01 場面 17b)", make: |c| gag_card(c, &["カインズのネットの", "値段は、覚えてません"]) },
    Scene { id: "m-g-katai", title: "大きい一枚「寝心地は、硬いです」(01 場面 19)", make: |c| gag_card(c, &["寝心地は、", "硬いです"]) },
];

/// 大きい一枚: 地の色の上に、太字の大きな字を真ん中に。下に強調の紺の短い線を 1 本 (札でも図でもないと分かるように)。
/// 字は xl (96px) の太字。いちばん長い行が 1600px を超えるときだけ縮める。要素は 1 つ (「一枚」) で、カットと一緒に出る
pub fn gag_card(c: &Ctx, lines: &[&str]) -> Part {
    let p = c.p;
    let mut s = type_style("xl").weight(Weight::Bold);
    let widest = lines.iter().map(|l| measure(l, &s, false)).fold(0.0, f64::max);
    if widest > 1600.0 {
        s = s.size(s.size * 1600.0 / widest);
    }
    let lh = s.size * 1.35;
    let n = lines.len() as f64;
    // 字幕 (下の端 y = 936) にかからないよう、塊の真ん中を y = 450 に置く
    let top = 450.0 - (n * lh) / 2.0 + s.size * 0.85;
    let mut v = vec![el("一枚")];
    for (i, l) in lines.iter().enumerate() {
        v.push(svg_text(960.0, top + i as f64 * lh, l, &s, &tf(&p.text).anchor(Anchor::Middle)));
    }
    let under = top + (n - 1.0) * lh + s.size * 0.45;
    v.push(line(960.0 - 80.0, under, 960.0 + 80.0, under, &p.emphasis, 6.0, ""));
    Part { body: v.join("\n"), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 大きい一枚は字幕の帯 (上の端 y ≒ 800) にかからない
    #[test]
    fn stays_above_subtitles() {
        for sc in PARTS {
            crate::tokens::init(None).unwrap();
            let pal = crate::tokens::palette(None).unwrap();
            let c = Ctx { p: &pal };
            let body = (sc.make)(&c).body;
            let ys: Vec<f64> = body
                .split("y=\"")
                .skip(1)
                .filter_map(|s| s.split('"').next()?.parse::<f64>().ok())
                .collect();
            assert!(ys.iter().all(|&y| y < 780.0), "{} の字か線が字幕の帯にかかる: {ys:?}", sc.id);
        }
    }
}
