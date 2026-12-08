//! 声の聞き比べ (VOICEVOX ENGINE) と、字体を取る道具。
//!   voice                  既定と preset の聞き比べ 2 つ (<作品>/out/voice/zundamon-default.wav・zundamon-calm.wav)
//!   voice lines.txt        1 行 = 1 つの wav (<作品>/out/voice/001.wav …)
//!   voice --speeds 1.0,1.2 最初の回の場面 1 の最初の 3 文を、話速だけ変えて (<作品>/out/voice/speed-1.0.wav …)
use serde_json::{Map, Value};
use std::path::Path;

use crate::build::write;
use crate::edit::{script, voicevox};
use crate::err::{Ctx, Result, bail};
use crate::js::{fixed, num};
use crate::tokens::tokens;

pub fn run(file: Option<&str>, speeds: Option<&str>) -> Result<()> {
    let engine = voicevox::wait_engine(120)?;
    let preset = &tokens().voice.preset;
    let dir = crate::work::out().join("voice");
    std::fs::create_dir_all(&dir)?;
    let vf = |n: &str| dir.join(n).to_string_lossy().into_owned();
    if let Some(sp) = speeds {
        // 最初の回の場面 1 の最初の 3 文 (読みの置き換えのあと)
        let Some(first) = crate::work::episodes().into_iter().next() else { bail!("台本のある回が無い") };
        let path = crate::edit::script_of(&first)?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let md = std::fs::read_to_string(&path)?;
        let sc = script::parse_script(&name, &md, None)?;
        let mut used = vec![];
        let three: Vec<String> = sc.scenes[0].sentences.iter().take(3).map(|x| script::apply_readings(&x.text, &sc.readings, &mut used)).collect();
        let text = three.concat();
        for s in sp.split(',') {
            let v: f64 = s.trim().parse().ctx(|| format!("話速が数でない: {s}"))?;
            let mut p: Map<String, Value> = preset.clone();
            p.insert("speedScale".into(), Value::from(v));
            let out = voicevox::synth(&text, &p, Some(voicevox::SAMPLE_RATE))?;
            let f = vf(&format!("speed-{}.wav", fixed(v, if (v * 10.0).fract() == 0.0 { 1 } else { 2 })));
            let w = voicevox::read_wav(&out.wav)?;
            write(&f, &out.wav)?;
            println!("{f} 話速 {} ・{} 秒", num(v), fixed(w.sec, 2));
        }
        println!("文: {text} ({engine})");
        return Ok(());
    }
    if let Some(f) = file {
        let lines: Vec<String> = std::fs::read_to_string(f)?.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        for (i, line) in lines.iter().enumerate() {
            let out = vf(&format!("{:03}.wav", i + 1));
            write(&out, voicevox::synth(line, preset, None)?.wav)?;
            println!("{out} {line}");
        }
    } else {
        let text = "1ナンバーにするなら、2人乗りにしないとだめ。そう思っていないか。実は、3人乗りでも通る。自動車税は、年に8000円になったのだ。";
        write(vf("zundamon-default.wav"), voicevox::synth(text, &Map::new(), None)?.wav)?;
        write(vf("zundamon-calm.wav"), voicevox::synth(text, preset, None)?.wav)?;
        println!("{}・zundamon-calm.wav", vf("zundamon-default.wav"));
    }
    Ok(())
}

/// BIZ UDPGothic と Klee One (どちらも OFL) を Google Fonts のリポジトリから fonts/ に取る。
/// 絵にする (SVG → PNG) ときと、文字の幅を測るときに使う。Klee One は赤ペンの書き込みだけ (2026-11-29)
pub fn fonts() -> Result<()> {
    let g = "https://raw.githubusercontent.com/google/fonts/main/ofl/";
    std::fs::create_dir_all("fonts")?;
    for (dir, f, name) in [
        ("bizudpgothic", "BIZUDPGothic-Regular.ttf", "BIZUDPGothic-Regular.ttf"),
        ("bizudpgothic", "BIZUDPGothic-Bold.ttf", "BIZUDPGothic-Bold.ttf"),
        ("bizudpgothic", "OFL.txt", "OFL.txt"),
        ("kleeone", "KleeOne-SemiBold.ttf", "KleeOne-SemiBold.ttf"),
        ("kleeone", "OFL.txt", "OFL-KleeOne.txt"),
    ] {
        let base = format!("{g}{dir}/");
        let dest = format!("fonts/{name}");
        if Path::new(&dest).exists() {
            println!("ある: {dest}");
            continue;
        }
        let mut res = match ureq::get(format!("{base}{f}")).call() {
            Ok(r) => r,
            Err(e) => bail!("{f}: {e}"),
        };
        let data = res.body_mut().with_config().limit(64 << 20).read_to_vec()?;
        write(&dest, data)?;
        println!("取った: {dest}");
    }
    Ok(())
}
