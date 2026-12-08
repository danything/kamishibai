//! 車の動画の道具 (1 本のバイナリ)。design/ の根で動かす (run.sh が wslc のコンテナで動かす):
//!
//!   design build [--palette plywood] [--fps 60]     tokens.json から out/ に部品・見本・Fusion のテンプレートを書く
//!   design edit 01 [--script …] [--out …] [--fps …] [--photos …]   台本から声・字幕・FCPXML を <作品>/build/01/ に作る
//!   design render 01 [--from 秒] [--to 秒]           edit と同じものを作り、Resolve を通さずに MP4 (<作品>/build/01/01.mp4) を書く
//!   design stills 01 --at 1.5,30,62.4 | --every 0.5 [--from 秒] [--to 秒] [--tag 名前] [--small 1]   edit と同じものを作り、決めた時刻の静止画を <作品>/build/01/stills/ に書く (small = 1/3 に縮めた絵も)
//!   design flicker 01 [--file …] [--max 0.75] [--fps …]   書き出した MP4 をコマごとに調べ、一瞬出て消えた所を <作品>/build/01/flicker.md に書く
//!   design voice [lines.txt] | voice --speeds 1.0,1.1,1.2,1.3   声の聞き比べ (out/voice/)
//!   design fonts                                    BIZ UDPGothic と Klee One を fonts/ に取る
//!   design derive-colors                            色の候補を出典から作り、tokens.json に書く
//!   design upload auth | upload 01 | upload check 01 | upload update 01 | upload meta 01 | upload delete <ID> [--yes]   YouTube に非公開で上げる・非公開の古い版を消す (src/upload.rs)
mod build;
mod color;
mod derive_colors;
mod edit;
mod err;
mod flicker;
mod font;
mod fusion;
mod js;
mod mparts;
mod raster;
mod render;
mod scenes;
mod svg;
mod text;
mod tokens;
mod upload;
mod voice;
mod work;
mod zip;

use err::{Result, bail};

/// 値を取らない印の引数 (--small)
const FLAGS: &[&str] = &["small"];

/// --名前 値 の形の引数と、それ以外 (位置の引数) に分ける
struct Opts {
    pos: Vec<String>,
    named: Vec<(String, String)>,
}

impl Opts {
    fn parse(args: &[String], names: &[&str]) -> Result<Opts> {
        let mut o = Opts { pos: vec![], named: vec![] };
        let mut it = args.iter().peekable();
        while let Some(a) = it.next() {
            if let Some(n) = a.strip_prefix("--") {
                let (n, v) = match n.split_once('=') {
                    Some((n, v)) => (n.to_string(), v.to_string()),
                    // 印だけの引数 (--small) は、次が 0・1・true・false のときだけ値として取る (位置の引数を食べない)
                    None if FLAGS.contains(&n) => {
                        let v = it.next_if(|x| ["0", "1", "true", "false"].contains(&x.as_str())).cloned().unwrap_or("1".into());
                        (n.to_string(), v)
                    }
                    None => (n.to_string(), it.next().cloned().unwrap_or_default()),
                };
                if !names.contains(&n.as_str()) {
                    bail!("知らない引数: --{n} (使えるのは {})", names.iter().map(|x| format!("--{x}")).collect::<Vec<_>>().join(" "));
                }
                o.named.push((n, v));
            } else {
                o.pos.push(a.clone());
            }
        }
        Ok(o)
    }
    fn get(&self, n: &str) -> Option<String> {
        self.named.iter().rev().find(|x| x.0 == n).map(|x| x.1.clone())
    }
    /// 印 (--small・--small 1・--small=0)。0 と false は付けていないのと同じ
    fn flag(&self, n: &str) -> bool {
        self.get(n).is_some_and(|v| v != "0" && v != "false")
    }
    fn num(&self, n: &str) -> Result<Option<f64>> {
        match self.get(n) {
            None => Ok(None),
            Some(v) => match v.parse::<f64>() {
                Ok(x) => Ok(Some(x)),
                Err(_) => bail!("--{n} は数: {v}"),
            },
        }
    }
}

fn edit_args(o: &Opts) -> Result<edit::Args> {
    Ok(edit::Args { video: o.pos.first().cloned(), script: o.get("script"), out: o.get("out"), fps: o.num("fps")?, photos: o.get("photos") })
}

fn main() {
    if let Err(e) = run() {
        eprintln!("失敗: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().cloned().unwrap_or("build".into());
    let rest = args.get(1..).unwrap_or(&[]).to_vec();
    match cmd.as_str() {
        "build" => {
            let o = Opts::parse(&rest, &["palette", "fps"])?;
            tokens::init(o.num("fps")?)?;
            build::run(o.get("palette").as_deref())
        }
        "edit" => {
            let o = Opts::parse(&rest, &["script", "out", "fps", "photos"])?;
            tokens::init(o.num("fps")?)?;
            edit::run(edit_args(&o)?).map(|_| ())
        }
        "render" => {
            let o = Opts::parse(&rest, &["script", "out", "fps", "photos", "from", "to"])?;
            tokens::init(o.num("fps")?)?;
            let tl = edit::run(edit_args(&o)?)?;
            render::run(&tl, o.num("from")?, o.num("to")?)
        }
        "stills" => {
            let o = Opts::parse(&rest, &["script", "out", "fps", "photos", "at", "tag", "small", "every", "from", "to"])?;
            tokens::init(o.num("fps")?)?;
            let tl = edit::run(edit_args(&o)?)?;
            let mut times: Vec<f64> = o.get("at").map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default();
            // --every 0.5 --from 0 --to 12: その間を 0.5 秒ごと
            if let Some(step) = o.num("every")? {
                let (a, b) = (o.num("from")?.unwrap_or(0.0), o.num("to")?.unwrap_or(tl.total as f64 / tl.fps));
                let mut x = a;
                while x <= b + 1e-9 {
                    times.push(x);
                    x += step.max(0.05);
                }
            }
            let tag = o.get("tag").unwrap_or("still".into());
            render::stills(&tl, &times, &tl.dir.join("stills"), &tag, o.flag("small"))
        }
        "flicker" => {
            let o = Opts::parse(&rest, &["file", "max", "fps"])?;
            tokens::init(o.num("fps")?)?;
            let video = o.pos.first().cloned().unwrap_or("01".into());
            let dir = edit::build_dir(&video);
            let mp4 = o.get("file").map(std::path::PathBuf::from).unwrap_or(dir.join(format!("{video}.mp4")));
            flicker::report(&mp4, &dir, o.num("max")?.unwrap_or(tokens::tokens().motion.anim.flash_max_sec), None, o.num("fps")?).map(|_| ())
        }
        "voice" => {
            let o = Opts::parse(&rest, &["speeds"])?;
            tokens::init(None)?;
            voice::run(o.pos.first().map(|s| s.as_str()), o.get("speeds").as_deref())
        }
        "fonts" => voice::fonts(),
        "upload" => upload::run(&rest),
        "derive-colors" => {
            tokens::init(None)?;
            derive_colors::run()
        }
        "help" | "--help" | "-h" => {
            println!("{}", include_str!("main.rs").lines().take_while(|l| l.starts_with("//!")).map(|l| l.trim_start_matches("//!").trim_start_matches(' ')).collect::<Vec<_>>().join("\n"));
            Ok(())
        }
        _ => bail!("知らないサブコマンド: {cmd} (build・edit・render・stills・flicker・voice・fonts・derive-colors・upload)"),
    }
}

#[cfg(test)]
mod tests {
    use super::Opts;

    fn p(a: &[&str]) -> Opts {
        Opts::parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &["small", "at"]).unwrap()
    }

    #[test]
    fn small_flag() {
        assert!(p(&["01", "--small"]).flag("small"));
        assert!(!p(&["01", "--small", "0"]).flag("small"));
        assert!(!p(&["01", "--small=false"]).flag("small"));
        // 値の無い --small は次の位置の引数を食べない
        let o = p(&["--small", "01", "--at", "3"]);
        assert!(o.flag("small"));
        assert_eq!(o.pos, vec!["01".to_string()]);
        assert_eq!(o.get("at").as_deref(), Some("3"));
    }
}
