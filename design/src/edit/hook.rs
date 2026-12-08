//! 01 の場面 1 (つかみ) の絵 (台本の「描くもの」15。4 段): 得 → 意外さ → 損 → 分かること。
//! 段と段の中の字を、読み上げの文の時刻に合わせて出す。絵は重ねる透明な PNG。
//! 図の中身の動き (持ち主「数字とか図とかを出すのを、アニメーションにでけへんの？」、2026-11-23): 大事な数は、読み上げで言う所から
//! 0 → 最後の値に数え上げ、物差しは左から引く。動き終わったら止める (止まった PNG に替える)。長さは tokens の motion.anim。
//! 文の頭の言葉で段の切り替えを探す。見つからない文があれば None を返し、ふつうの当て方 (場面を等分) に戻す。
use std::path::Path;
use std::sync::Arc;

use super::timeline::{Still, Track};
use crate::build::write;
use crate::err::Result;
use crate::raster::png;
use crate::svg::{self, Ctx, Part};
use crate::tokens::{Palette, palette, tokens};

/// 文 (台本の書き方)・声の聞こえる所の頭と終わり (フレーム)
pub struct Spoken<'a> {
    pub text: &'a str,
    pub a: i64,
    pub b: i64,
}

/// 動きの進み (0..1) の組を受けて絵を返す
pub type Gen = Arc<dyn Fn(&Ctx, &[f64]) -> Part + Send + Sync>;

/// 動きのある絵を置く。anims は (動きの始まり = a からのフレーム, 長さの秒) の組。
/// a から最初の動きまでは進み 0 の絵、動いている間はコマごとに描き (Still の motion)、動き終わったら進み 1 の止まった絵にする
#[allow(clippy::too_many_arguments)]
pub fn push_anim(out: &mut Vec<Still>, out_dir: &Path, pal: &Palette, name: &str, draw: Gen, a: i64, b: i64, anims: &[(i64, f64)], fade_in: i64, fps: f64) -> Result<()> {
    if b <= a {
        return Ok(());
    }
    let c = Ctx { p: pal };
    let n = anims.len();
    let still = |file: &str, prog: Vec<f64>| -> Result<std::path::PathBuf> {
        let f = out_dir.join(format!("pictures/{file}.png"));
        write(&f, png(&svg::wrap_svg(&draw(&c, &prog), None))?)?;
        Ok(f)
    };
    let label = if name.starts_with("hook-") { format!("絵 15 {name}") } else { name.to_string() };
    if n == 0 {
        let f = still(name, vec![])?;
        out.push(Still { file: f, name: label, track: Track::Picture, start: a, dur: b - a, fade_in, fade_out: 0, motion: None, kb: None, trans: None });
        return Ok(());
    }
    // 動いている区間 (重なる動きはまとめる)。その間だけコマごとに描き、間は止まった絵 (その時の進み) にする
    let len_f = |len: f64| (len * fps).round().max(1.0) as i64;
    let mut wins: Vec<(i64, i64)> = anims.iter().map(|(s, len)| ((*s).clamp(0, b - a), (s + len_f(*len)).clamp(0, b - a))).filter(|w| w.1 > w.0).collect();
    wins.sort();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for w in wins {
        match merged.last_mut() {
            Some(m) if w.0 <= m.1 => m.1 = m.1.max(w.1),
            _ => merged.push(w),
        }
    }
    let prog_at = |rel: i64| -> Vec<f64> { anims.iter().map(|(s, len)| ((rel - s) as f64 / len_f(*len) as f64).clamp(0.0, 1.0)).collect() };
    let mut cursor = 0i64;
    let mut k = 0usize;
    let mut first_still = true;
    let mut push = |out: &mut Vec<Still>, file: std::path::PathBuf, s: i64, e: i64, motion: Option<super::timeline::Motion>| {
        out.push(Still { file, name: label.clone(), track: Track::Picture, start: a + s, dur: e - s, fade_in: if first_still { fade_in } else { 0 }, fade_out: 0, motion, kb: None, trans: None });
        first_still = false;
    };
    for (ws, we) in merged {
        if ws > cursor {
            let f = still(&format!("{name}-s{k}"), prog_at(cursor))?;
            k += 1;
            push(out, f, cursor, ws, None);
        }
        let (pal2, draw2, anims2) = (pal.clone(), draw.clone(), anims.to_vec());
        let motion: super::timeline::Motion = Arc::new(move |t: f64| {
            let c = Ctx { p: &pal2 };
            // t はこの区間 (ws から) の秒
            let now = ws as f64 / fps + t;
            let prog: Vec<f64> = anims2.iter().map(|(s, len)| ((now - *s as f64 / fps) / len.max(1e-3)).clamp(0.0, 1.0)).collect();
            svg::wrap_svg(&draw2(&c, &prog), None)
        });
        let f = still(&format!("{name}-s{k}"), prog_at(we))?;
        k += 1;
        push(out, f, ws, we, Some(motion));
        cursor = we;
    }
    if b - a > cursor {
        let f = still(name, prog_at(b - a))?;
        push(out, f, cursor, b - a, None);
    }
    Ok(())
}

/// 場面 1 の絵の列が「絵 15 を 4 つの段で」なら、段ごとの絵を作って並べる。from・to は場面の絵の区間 (フレーム)
#[allow(clippy::too_many_arguments)]
pub fn layers(video: &str, scene_id: &str, picture: &str, spoken: &[Spoken], from: i64, to: i64, out_dir: &Path, fps: f64) -> Result<Option<Vec<Still>>> {
    if video != "01" || scene_id != "1" || !picture.contains("絵 15") {
        return Ok(None);
    }
    let find = |head: &str| spoken.iter().position(|s| s.text.starts_with(head));
    let keys = ["税金は", "自賠責は", "しかも", "3人乗りで通", "その代わり", "通る条件", "それと"];
    let at: Vec<usize> = match keys.iter().map(|k| find(k)).collect::<Option<Vec<_>>>() {
        Some(v) => v,
        None => return Ok(None),
    };
    let [tax, jibai, shikamo, passed, sono, topics, sorekara] = at[..] else { return Ok(None) };
    let f = |s: f64| crate::js::round(s * fps) as i64;
    // 段の切り替えは声より 0.25 秒先 (J カット)。段の中の字は文の頭に出す
    let lead = f(0.25);
    let start_of = |i: usize| (spoken[i].a - lead).max(from);
    let (s2, s3, s4) = (start_of(shikamo), start_of(sono), start_of(topics));
    let fade = f(tokens().motion.duration.enter);
    let anim = tokens().motion.anim.clone();
    let p = palette(None)?;
    let mut out: Vec<Still> = Vec::new();
    // 止まった絵
    let fixed = |g: fn(&Ctx) -> Part| -> Gen { Arc::new(move |c, _| g(c)) };
    let at_char = |s: &Spoken, w: &str| -> i64 {
        let ch: Vec<char> = s.text.chars().collect();
        let wc: Vec<char> = w.chars().collect();
        let i = (0..ch.len()).find(|&i| ch[i..].starts_with(&wc)).unwrap_or(0);
        s.a + ((s.b - s.a) as f64 * i as f64 / ch.len().max(1) as f64) as i64
    };
    // 1 段目 得: 横の線画とナンバー枠。分類番号は最初の文の「1ナンバー」のあたり (文の 6 割) で 3 → 1
    let first = &spoken[0];
    let swap = first.a + (first.b - first.a) * 6 / 10;
    push_anim(&mut out, out_dir, &p, "hook-1-base", fixed(svg::hook_gain_base), from, s2, &[], 0, fps)?;
    push_anim(&mut out, out_dir, &p, "hook-1-class-3", Arc::new(|c, _| svg::hook_gain_class(c, "300")), from, swap + f(0.2), &[], 0, fps)?;
    push_anim(&mut out, out_dir, &p, "hook-1-class-1", Arc::new(|c, _| svg::hook_gain_class(c, "100")), swap, s2, &[], f(0.2), fps)?;
    // 「税金 年4万円以上安く」の 4 は、読み上げで「4万」と言う所から 0 → 4 に数え上げる。「税金」「年」「万円以上安く」は最初から出す
    let tax_a = start_of(tax).max(from);
    let tax_count = at_char(&spoken[tax], "4万").clamp(tax_a, s2);
    push_anim(
        &mut out,
        out_dir,
        &p,
        "hook-1-tax",
        Arc::new(|c, t| svg::hook_gain_text_anim(c, true, t.first().copied().unwrap_or(1.0))),
        tax_a,
        s2,
        &[(tax_count - tax_a, anim.count_up_sec)],
        fade,
        fps,
    )?;
    push_anim(&mut out, out_dir, &p, "hook-1-jibai", Arc::new(|c, _| svg::hook_gain_text(c, false)), start_of(jibai).max(from), s2, &[], fade, fps)?;
    // 2 段目 意外さ: 3 席の図と吹き出し。「3人乗りで通っています」で取り消し線と「3人乗りで通った」
    let sp = start_of(passed).max(s2);
    push_anim(&mut out, out_dir, &p, "hook-2-seats", fixed(svg::hook_seats), s2, s3, &[], 0, fps)?;
    push_anim(&mut out, out_dir, &p, "hook-2-bubble", Arc::new(|c, _| svg::hook_bubble(c, false)), s2, sp, &[], 0, fps)?;
    push_anim(&mut out, out_dir, &p, "hook-2-struck", Arc::new(|c, _| svg::hook_bubble(c, true)), sp, s3, &[], f(0.2), fps)?;
    // 3 段目 損: 物差しの上に 税+自賠責 → 高速 1.2 倍 → 両方と「境目は?」を別のカットで (持ち主、2026-11-23)。
    // 高速は「その代わり」の文の半ば、両方と問いは次の文 (どこで元が取れへんようになるか) の頭から。
    // 物差しは左から引き (drawSec)、3.5 と 1.2 はそれぞれのカットの頭から数え上げる (countUpSec)
    let lb = svg::BigNumber { label: "税+自賠責", prefix: "年 約", value: "3.5", unit: "万円安く", color: "emphasis" };
    let rb = svg::BigNumber { label: "高速", prefix: "約", value: "1.2", unit: "倍", color: "text" };
    let so = &spoken[sono];
    let t_right = (so.a + (so.b - so.a) * 45 / 100).clamp(s3 + f(1.5), s4);
    let t_both = spoken.get(sono + 1).map(|x| x.a - lead).unwrap_or(s4).clamp(t_right + f(1.5), s4);
    let (l1, r1) = (lb.clone(), rb.clone());
    push_anim(
        &mut out,
        out_dir,
        &p,
        "hook-3-left",
        Arc::new(move |c, t| svg::hook_compare_anim(c, &l1, &r1, "境目は?", [true, false, false], [t.first().copied().unwrap_or(1.0), t.get(1).copied().unwrap_or(1.0), 1.0])),
        s3,
        t_right,
        &[(0, anim.draw_sec), (0, anim.count_up_sec)],
        0,
        fps,
    )?;
    let (l2, r2) = (lb.clone(), rb.clone());
    push_anim(
        &mut out,
        out_dir,
        &p,
        "hook-3-right",
        Arc::new(move |c, t| svg::hook_compare_anim(c, &l2, &r2, "境目は?", [false, true, false], [1.0, 1.0, t.first().copied().unwrap_or(1.0)])),
        t_right,
        t_both,
        &[(0, anim.count_up_sec)],
        0,
        fps,
    )?;
    let (l3, r3) = (lb, rb);
    push_anim(&mut out, out_dir, &p, "hook-3-compare", Arc::new(move |c, _| svg::hook_compare(c, &l3, &r3, "境目は?")), t_both, s4, &[], 0, fps)?;
    // 4 段目 分かること: 「通る条件、手続き、かかったお金、損益の境目」の言葉の位置で札を 1 つずつ
    let tp = &spoken[topics];
    let chars: Vec<char> = tp.text.chars().collect();
    let pos = |w: &str| -> f64 {
        let wc: Vec<char> = w.chars().collect();
        let i = (0..chars.len()).find(|&i| chars[i..].starts_with(&wc)).unwrap_or(0);
        i as f64 / chars.len().max(1) as f64
    };
    for (i, w) in ["条件", "手続き", "お金", "損益"].iter().enumerate() {
        let a = if i == 0 { s4 } else { tp.a + ((tp.b - tp.a) as f64 * pos(w)) as i64 };
        push_anim(&mut out, out_dir, &p, &format!("hook-4-topic-{}", i + 1), Arc::new(move |c, _| svg::hook_topic(c, i, false)), a, to, &[], if i == 0 { 0 } else { fade }, fps)?;
    }
    push_anim(&mut out, out_dir, &p, "hook-4-question", Arc::new(|c, _| svg::hook_topic(c, 0, true)), start_of(sorekara).max(s4), to, &[], fade, fps)?;
    Ok(Some(out))
}
