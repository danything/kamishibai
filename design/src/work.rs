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
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::err::{Result, bail};

/// 作品のフォルダ (KAMISHIBAI_WORK。絶対か、今の場所からの相対)。無ければ None
pub fn try_dir() -> Option<PathBuf> {
    std::env::var("KAMISHIBAI_WORK").ok().filter(|w| !w.is_empty()).map(PathBuf::from)
}

/// 作品のフォルダ。KAMISHIBAI_WORK が無ければ止める
pub fn dir() -> PathBuf {
    try_dir().unwrap_or_else(|| {
        eprintln!("作品のフォルダが無い: KAMISHIBAI_WORK=<作品のフォルダ> で渡す (例: KAMISHIBAI_WORK=../examples/hello ./run.sh build)");
        std::process::exit(2);
    })
}

/// 作品の設定 (work.toml)。どれも無くてよい
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// 回ごとの絵の当て方 ([episode.NN])
    pub episode: BTreeMap<String, Episode>,
    /// 絵の列の言葉 (正規表現) → 部品。絵の番号の無いもの
    pub part_words: Vec<(String, String)>,
    /// 絵の列の言葉 (正規表現) → 写真 (名前の正規表現)。当たった写真を全部置く
    pub photo_words: Vec<(String, String)>,
    /// 写真の版 (名前の -door・-rear など) を、写真の番号の近くの言葉 (正規表現) で選ぶ
    pub variant_words: Vec<(String, String)>,
    /// 絵の列の言葉 → 写真 (名前の一部)。ほかに写真が 1 枚も当たらなかった場面だけ
    pub fallback_photo_words: Vec<(String, String)>,
    /// build の色の候補の見本 (out/palette-*.png) の 2 枚目からの枠
    pub palette_sheet: Vec<Panel>,
}

/// 1 つの回の絵の当て方
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Episode {
    /// 台本の「絵 N」→ 部品 (並べた順に置く)
    pub figures: BTreeMap<String, Vec<String>>,
    /// 場面 → 部品 (当たったら場面の絵はこれだけ)
    pub scenes: BTreeMap<String, Vec<String>>,
    /// 部品がまだ無い「絵 N」の代わりの写真 (名前の一部)
    pub stand_in: BTreeMap<String, String>,
    /// 隅の注 (台本の「隅:」) を出さない場面
    pub no_corner: Vec<String>,
}

/// 色の候補の見本の 1 枠: 部品 (名前か、その場で書く部品) を重ねる。dark なら暗い場面の色で描く
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    /// 枠の題。{darkScene} は palette の暗い場面の色
    pub title: String,
    #[serde(default)]
    pub dark: bool,
    pub parts: Vec<PanelPart>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum PanelPart {
    Id(String),
    Inline(crate::parts::Kind),
}

static CONFIG: OnceLock<Config> = OnceLock::new();

/// 作品の work.toml (無ければ既定)
pub fn config() -> &'static Config {
    CONFIG.get_or_init(|| {
        let p = dir().join("work.toml");
        let Ok(text) = std::fs::read_to_string(&p) else { return Config::default() };
        toml::from_str(&text).unwrap_or_else(|e| {
            eprintln!("{}: {e}", p.display());
            std::process::exit(2);
        })
    })
}

/// 回 NN の絵の当て方 (無ければ空)
pub fn episode_config(nn: &str) -> &'static Episode {
    static EMPTY: OnceLock<Episode> = OnceLock::new();
    config().episode.get(nn).unwrap_or_else(|| EMPTY.get_or_init(Episode::default))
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
    let mut v: Vec<String> =
        std::fs::read_dir(&d).map(|it| it.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| d.join(n).join("script.md").is_file()).collect()).unwrap_or_default();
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

/// 作品で足した読み (readings.toml の [[reading]])。台本の表の次、道具の readings_extra.rs の前に当てる
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub surface: String,
    pub reading: String,
    /// 見つけた所のメモ (readings.md に出す)
    #[serde(default)]
    pub found: String,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Readings {
    reading: Vec<Reading>,
}

/// 作品の readings.toml (無ければ空)
pub fn readings() -> &'static [Reading] {
    static R: OnceLock<Readings> = OnceLock::new();
    &R.get_or_init(|| {
        let p = dir().join("readings.toml");
        let Ok(text) = std::fs::read_to_string(&p) else { return Readings::default() };
        toml::from_str(&text).unwrap_or_else(|e| {
            eprintln!("{}: {e}", p.display());
            std::process::exit(2);
        })
    })
    .reading
}
