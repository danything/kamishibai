//! 作品 (1 つのシリーズ) のフォルダの並び。道具 (design/) とは別に置き、KAMISHIBAI_WORK で渡す (run.sh が /work に置く)。
//!
//! ```text
//! <作品>/
//!   work.toml          作品の設定 (無ければ既定)。絵の当て方など
//!   tokens.json        道具の tokens.json に重ねる値 (無くてよい)。回ごとの BGM・話速の決まり・ルビの言葉など
//!   parts/*.toml       部品の一覧 (名前の順に読む)
//!   NN/script.md       回 NN の台本。同じフォルダに reveal.toml・reveal/・kansai.tsv・motion.md など
//!   photos/            写真 (git に入れない)
//!   out/               build の書き出し (部品の SVG・PNG・見本・Fusion)
//!   build/NN/          edit・render の書き出し
//! ```
use std::path::{Path, PathBuf};

use crate::err::{Result, bail};

/// 作品のフォルダ。KAMISHIBAI_WORK (絶対か、今の場所からの相対) が無ければ止める
pub fn dir() -> PathBuf {
    match std::env::var("KAMISHIBAI_WORK").ok().filter(|w| !w.is_empty()) {
        Some(w) => PathBuf::from(w),
        None => {
            eprintln!("作品のフォルダが無い: KAMISHIBAI_WORK=<作品のフォルダ> で渡す (例: KAMISHIBAI_WORK=examples/hello ./run.sh build)");
            std::process::exit(2);
        }
    }
}

/// 回 NN のフォルダ (台本・reveal・kansai.tsv などを置く所)
pub fn episode(nn: &str) -> PathBuf {
    dir().join(nn)
}

/// 回 NN の書き出し先 (build/NN)
pub fn build(nn: &str) -> PathBuf {
    dir().join("build").join(nn)
}

/// build の書き出し先 (部品の SVG・PNG・見本・Fusion のテンプレート)
pub fn out() -> PathBuf {
    dir().join("out")
}

/// 回 NN の台本 (NN/script.md)
pub fn script(nn: &str) -> Result<PathBuf> {
    let p = episode(nn).join("script.md");
    if !p.exists() {
        bail!("{} が無い", p.display());
    }
    Ok(p)
}

/// 台本のある回の番号 (名前の順)
pub fn episodes() -> Vec<String> {
    let d = dir();
    let mut v: Vec<String> = std::fs::read_dir(&d)
        .map(|it| it.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| d.join(n).join("script.md").is_file()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// 台本のパスから回の番号 (NN/script.md のフォルダの名前)
pub fn episode_of(script: &Path) -> String {
    script.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// 書き出しの文に出す台本の名前 (作品のフォルダからの相対: 01/script.md)
pub fn script_label(script: &Path) -> String {
    format!("{}/{}", episode_of(script), script.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}
