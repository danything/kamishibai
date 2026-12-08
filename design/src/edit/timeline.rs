//! 台本から作ったタイムライン (場面・時刻・絵・字幕・章のカード・声)。FCPXML (fcpxml.rs) も MP4 (render.rs) も、このデータから作る。
//! 時刻はすべてフレームの整数。
use std::path::PathBuf;
use std::sync::Arc;

/// 動きのある部品: クリップの頭からの秒を受け取り、そのコマの SVG (1920×1080) を返す。
/// render はこれを 1 コマずつ resvg で描く (フェード・すっと上がる・線が引かれる・数え上がる)。
/// FCPXML には動きを書けないので、file の PNG (止まった形) を置く
pub type Motion = Arc<dyn Fn(f64) -> String + Send + Sync>;

/// 映像のトラック。V1 は背景 (spine)、V2〜V5 は上に重ねる (FCPXML の lane 1〜4)
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Track {
    /// V2: 絵 (部品・写真・仮の PNG)
    Picture = 1,
    /// V3: 章のカード
    Chapter = 2,
    /// V4: 隅の小さな文字 (注・クレジット・ダイジェストの字)
    Corner = 3,
    /// V5: 焼き付ける字幕
    Subtitle = 4,
}

/// 音のトラック (FCPXML の lane -1・-2・-3)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AudioTrack {
    /// A1: 声 (話者は何人でもここ)
    Voice = -1,
    /// A3: 効果音
    Effect = -3,
    /// A2: BGM の置き場
    Music = -2,
}

/// 静止画 (1920×1080 の PNG)。fade_in・fade_out はフレーム数 (0 なら付けない)
#[derive(Clone)]
pub struct Still {
    pub file: PathBuf,
    pub name: String,
    pub track: Track,
    pub start: i64,
    pub dur: i64,
    pub fade_in: i64,
    pub fade_out: i64,
    /// 動き (無ければ file の PNG のまま)
    pub motion: Option<Motion>,
    /// Ken Burns (ゆっくり寄る・引く・横に動く)。止まった絵が長いときだけ。transform だけで描く
    pub kb: Option<KenBurns>,
    /// 場面のつなぎ (入り・抜け)。スライド・縮んで隅に寄る・ワイプ
    pub trans: Option<Trans>,
}

/// 場面のつなぎの形
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransKind {
    /// 横から入る (入り) / 横へ出る (抜け)。+1 = 右から入る・右へ出る、-1 = 左
    Slide(f64),
    /// 縮んで右上の隅に寄る (抜け) / 隅から大きくなる (入り)
    Shrink,
    /// 左から見せる (入り) / 左から消す (抜け)
    Wipe,
}

/// 場面のつなぎ: 入り (クリップの頭の enter コマ) と抜け (終わりの exit コマ)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trans {
    pub kind: TransKind,
    pub enter: Option<i64>,
    pub exit: Option<i64>,
}

impl Trans {
    /// クリップの中のコマ t (頭から) の、(拡大, 横の位置, 縦の位置, 見せる幅の割合)。つなぎの外なら None
    pub fn at(&self, t: i64, dur: i64, w: f64, h: f64) -> Option<(f64, f64, f64, f64)> {
        let q = match (self.enter, self.exit) {
            // q は「消えている割合」(入り: 1 → 0、抜け: 0 → 1)
            (Some(n), _) if t < n => 1.0 - crate::tokens::ease_out(t as f64 / n as f64),
            (_, Some(n)) if t >= dur - n => crate::tokens::ease_out((t - (dur - n)) as f64 / n as f64),
            _ => return None,
        };
        Some(match self.kind {
            TransKind::Slide(dir) => (1.0, dir * w * q, 0.0, 1.0),
            TransKind::Shrink => (1.0 - 0.7 * q, (w * 0.35) * q, -(h * 0.35) * q, 1.0),
            TransKind::Wipe => (1.0, 0.0, 0.0, 1.0 - q),
        })
    }
}

/// クリップの頭から終わりまでに、拡大を s0 → s1、横の位置を dx0 → dx1 (px) に直線で動かす。真ん中を中心に拡大する
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KenBurns {
    pub s0: f64,
    pub s1: f64,
    pub dx0: f64,
    pub dx1: f64,
}

impl KenBurns {
    /// u (0..1) の所の (拡大, 横の位置)
    pub fn at(&self, u: f64) -> (f64, f64) {
        let u = u.clamp(0.0, 1.0);
        (self.s0 + (self.s1 - self.s0) * u, self.dx0 + (self.dx1 - self.dx0) * u)
    }
}

/// 確かめ用に書き出す所 (スマッシュカットの前後など): 名前・時刻 (フレーム)
#[derive(Clone, Debug)]
pub struct Check {
    pub name: String,
    pub frame: i64,
}

#[derive(Clone, Debug)]
pub struct Audio {
    pub file: PathBuf,
    pub name: String,
    pub track: AudioTrack,
    pub start: i64,
    pub dur: i64,
    pub samples: usize,
    pub rate: u32,
}

#[derive(Clone)]
pub struct Timeline {
    /// 動画の番号 (01)
    pub video: String,
    /// 書き出し先 (delica/build/01)
    pub dir: PathBuf,
    pub name: String,
    pub event: String,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    /// 全体の長さ (フレーム)
    pub total: i64,
    /// V1 の背景
    pub background: PathBuf,
    pub stills: Vec<Still>,
    pub audio: Vec<Audio>,
    /// render が前後 2 秒の音と静止画を書き出す所 (build/NN/check/)
    pub checks: Vec<Check>,
}

impl Still {
    /// その時刻 (フレーム) の不透明度 (0..1)。出ていなければ None。フェードは直線
    pub fn opacity_at(&self, f: i64) -> Option<f64> {
        if f < self.start || f >= self.start + self.dur {
            return None;
        }
        let t = f - self.start;
        let fi = self.fade_in.min(self.dur);
        let fo = self.fade_out.min(self.dur - fi);
        let mut o = 1.0;
        if fi > 0 && t < fi {
            o = t as f64 / fi as f64;
        }
        if fo > 0 && t > self.dur - fo {
            o = (self.dur - t) as f64 / fo as f64;
        }
        Some(o)
    }
}
