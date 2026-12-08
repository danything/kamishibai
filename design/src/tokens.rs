//! tokens.json を読み、型と小さな道具を付けて渡す。
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::err::{Ctx, Result};

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    pub meta: Meta,
    pub video: Video,
    pub color: Color,
    pub font: Font,
    pub grid: Grid,
    pub radius: Radius,
    pub stroke: Stroke,
    pub arrow: Arrow,
    pub safe_area: SafeArea,
    pub youtube: Youtube,
    pub motion: Motion,
    pub subtitle: Subtitle,
    pub pause: Pauses,
    pub audio: Audio,
    pub voice: Voice,
    #[serde(default)]
    pub fusion: Fusion,
    /// 間と話す速さと声のスタイルを段落 (場面) ごとに替える決まり (2026-11-28、持ち主の決定)
    #[serde(default)]
    pub pace: Pace,
}

/// 間と話す速さ (2026-11-28、持ち主の決定。前は「間は 0.6 秒以下」「話速 1.15 一律」)
#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Pace {
    /// 大事な数字のあと (台本の「数」の間) の最短 (秒)
    pub number_pause: f64,
    /// 章の頭 (台本の「章」の間) の最短 (秒)
    pub chapter_pause: f64,
    /// スマッシュカットの型 1 (言いかけ) の文の前に置く間 (秒)
    pub pre_smash: f64,
    /// 場面・文ごとの決まり (上から順に、当たったものを重ねる)
    pub rules: Vec<PaceRule>,
    /// 出るときに紙の音を鳴らす絵 (書類・通達の枠。2026-11-28、持ち主の決定)
    pub paper_pics: Vec<String>,
    /// ごく薄い環境音を敷く場面 (動画の番号 → 場面。検査場・ガレージ)
    pub ambient: std::collections::BTreeMap<String, Vec<String>>,
    /// 章のカードの題の下に出す、残りの問いの行き先 (動画の番号 → 章の番号 → 字)
    pub chapter_notes: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PaceRule {
    /// 動画の番号 (01・02)
    pub video: String,
    /// 場面 (空なら全部)
    pub scenes: Vec<String>,
    /// 文に含む字 (台本の書き方。無ければ場面の文の全部)
    pub contains: Option<String>,
    /// 話す速さ (voice.preset の speedScale を替える)
    pub speed_scale: Option<f64>,
    /// VOICEVOX の話者 (スタイル) の ID (voice.speakerId を替える)
    pub speaker: Option<u32>,
    /// 文と文の間 (秒。並べ立ての所を詰める)
    pub between: Option<f64>,
    /// 文の中の読点の間の倍率 (VOICEVOX の pauseLengthScale。言いかけの「、」を詰める)
    pub pause_scale: Option<f64>,
    /// 抑揚の倍率 (VOICEVOX の intonationScale。つっこみをぼそっと言わせる。2026-11-29)
    pub intonation_scale: Option<f64>,
    /// 声の大きさの倍率 (VOICEVOX の volumeScale。同じ)
    pub volume_scale: Option<f64>,
}

impl Pace {
    /// その文に当たる決まりを重ねたもの: (話す速さ, 話者, 文の前の間)
    pub fn for_sentence(&self, video: &str, scene: &str, text: &str) -> (Option<f64>, Option<u32>, Option<f64>) {
        let mut out = (None, None, None);
        for r in self.rules.iter().filter(|r| r.video == video && (r.scenes.is_empty() || r.scenes.iter().any(|s| s == scene)) && r.contains.as_deref().is_none_or(|c| text.contains(c))) {
            out.0 = r.speed_scale.or(out.0);
            out.1 = r.speaker.or(out.1);
            out.2 = r.between.or(out.2);
        }
        out
    }
}

#[derive(Deserialize, Clone)]
pub struct Meta {
    pub version: String,
    pub updated: String,
}

#[derive(Deserialize, Clone)]
pub struct Video {
    pub width: f64,
    pub height: f64,
    pub fps: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Color {
    pub active_palette: String,
    /// 書いた順のまま (serde_json の preserve_order)
    pub palettes: serde_json::Map<String, serde_json::Value>,
    pub opacity: Opacity,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Opacity {
    pub grain: f64,
    pub grid_line: f64,
    pub highlighter: f64,
    pub disabled: f64,
    pub photo_dim: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Font {
    pub family: String,
    pub weights: Weights,
    pub digit_cell_em: f64,
    pub scale: Scale,
    pub unit_ratio: f64,
}

#[derive(Deserialize, Clone)]
pub struct Weights {
    pub regular: f64,
    pub bold: f64,
}

#[derive(Deserialize, Clone)]
pub struct Scale {
    pub xs: TypeStyle,
    pub sm: TypeStyle,
    pub md: TypeStyle,
    pub lg: TypeStyle,
    pub xl: TypeStyle,
    pub xxl: TypeStyle,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Weight {
    Regular,
    Bold,
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TypeStyle {
    pub size: f64,
    pub weight: Weight,
    pub line_height: f64,
    pub tracking: f64,
}

impl TypeStyle {
    pub fn size(mut self, v: f64) -> Self {
        self.size = v;
        self
    }
    pub fn weight(mut self, v: Weight) -> Self {
        self.weight = v;
        self
    }
    pub fn tracking(mut self, v: f64) -> Self {
        self.tracking = v;
        self
    }
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Grid {
    pub columns: f64,
    pub gutter: f64,
    pub margin: f64,
    pub column_width: f64,
}

#[derive(Deserialize, Clone)]
pub struct Radius {
    pub all: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Stroke {
    pub hairline: f64,
    pub dimension: f64,
    pub rule: f64,
    pub car_line: f64,
    pub emphasis: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Arrow {
    pub head_length: f64,
    pub head_angle: f64,
}

#[derive(Deserialize, Clone)]
pub struct SafeArea {
    pub action: Inset,
    pub title: Inset,
}

#[derive(Deserialize, Clone)]
pub struct Inset {
    pub x: f64,
    pub y: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Youtube {
    pub controls: Zone,
    pub top_bar: Zone,
    pub watermark: Zone,
    pub end_screen: EndScreen,
}

#[derive(Deserialize, Clone)]
pub struct Zone {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Deserialize, Clone)]
pub struct EndScreen {
    /// 書いた順のまま (video1・video2・subscribe)
    pub layout: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Motion {
    pub duration: Durations,
    pub text_delay: f64,
    pub text_step: f64,
    pub easing: BTreeMap<String, Easing>,
    pub enter: Enter,
    /// 図の中身の動き (持ち主「数字とか図とかを出すのを、アニメーションにでけへんの？」、2026-11-23)
    #[serde(default)]
    pub anim: Anim,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Durations {
    pub instant: f64,
    pub exit: f64,
    pub enter: f64,
    pub stroke: f64,
    pub build: f64,
}

#[derive(Deserialize, Clone)]
pub struct Easing {
    pub bezier: [f64; 4],
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Enter {
    pub translate_y: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Subtitle {
    pub style: String,
    pub max_lines: usize,
    pub max_chars_per_line: usize,
    pub min_seconds: f64,
    pub chars_per_second: f64,
    pub gap_seconds: f64,
    pub position: SubPosition,
    #[serde(default)]
    pub ruby: Ruby,
    /// 行ごとの板 (半透明の角丸)。無いか enabled = false なら、前の形 (板なし・下の絵で字の色を選ぶ)
    #[serde(default)]
    pub plate: Option<SubPlate>,
    /// 字幕だけの字の大きさ (px)。無ければ style の大きさ (2026-11-28 に 48 から大きくした。持ち主「字幕の文字、もうちょい大きくできる？」。今の値は tokens.json)
    #[serde(default)]
    pub size: Option<f64>,
}

/// 字幕の板。大きさは字の大きさ (em) に対する割合
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SubPlate {
    pub enabled: bool,
    /// 板の不透明度 (色は暗い場面の地 darkScene)
    pub opacity: f64,
    pub radius_em: f64,
    pub pad_x_em: f64,
    pub pad_y_em: f64,
    /// 字の薄い影 (ぼかしの px と不透明度。0 なら付けない)
    pub shadow_blur: f64,
    pub shadow_opacity: f64,
}

/// 字幕に板を付けるか
pub fn sub_plate() -> Option<&'static SubPlate> {
    tokens().subtitle.plate.as_ref().filter(|p| p.enabled)
}

/// 字幕のルビ (ふりがな)。words は「語 → 読み」。読みは、台本の「読みの注意」と readings_extra.rs の対応表に
/// その語があれば対応表を先に使い、無ければここの読みを使う
#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Ruby {
    /// 字幕の字に対する大きさ
    pub scale: f64,
    /// 字の上の端とルビの間 (px)
    pub gap: f64,
    pub words: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize, Clone)]
pub struct SubPosition {
    pub x: f64,
    pub bottom: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Pauses {
    pub between_sentences: PauseDefault,
    pub hook_sentence: PauseDefault,
    /// 場面の切り替え (前の声が止まってから次の声まで。章のカードの無い場面)
    pub scene_change: PauseDefault,
    /// 場面の切り替えで、絵を声より先に替える秒 (J カット。負なら声の後 = L カット)
    pub j_cut: f64,
}

#[derive(Deserialize, Clone)]
pub struct PauseDefault {
    pub default: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Audio {
    pub voice_short_term_lufs: f64,
    pub voice_true_peak_dbtp: f64,
    pub voice_lra: f64,
    pub music: Music,
}

/// BGM (edit/music.rs がコードで作る)。dB は声の基準 (voiceShortTermLufs) からの差
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Music {
    pub bpm: f64,
    pub under_voice_db: f64,
    pub in_pause_db: f64,
    pub digest_db: f64,
    pub ramp_sec: f64,
    pub back_sec: f64,
    /// 流す所に入る・抜けるのにかける秒
    pub fade_sec: f64,
    /// 章のカードの前後に流す秒
    pub chapter_pad_sec: f64,
    /// 動画ごとの、BGM を流す場面 (章のカードの前後・場面 0 のほかに)
    pub play: BTreeMap<String, Vec<String>>,
    /// 場面 0 の BGM: "none" (無し) か "fast" (速い曲)。環境の DIGEST_BGM が先
    pub digest_mode: String,
    pub fast_bpm: f64,
    /// 場面 0 の声の下 (場面 0 の大きさからの dB)
    pub digest_duck_db: f64,
    /// 説明の章に薄く敷く場面 (動画の番号 → 場面)。声より bedUnderVoiceDb 下。スマッシュカット・大事な数字のあとの間では止める (2026-11-28、持ち主の決定)
    #[serde(default)]
    pub bed: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub bed_under_voice_db: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    pub speaker_id: u32,
    /// 書いた順のまま (声の使い直しの鍵に入るため)
    pub preset: serde_json::Map<String, serde_json::Value>,
    pub credit: String,
    /// アクセント: "kansai" (京阪式の型を当てる) か "standard" (VOICEVOX のまま)
    #[serde(default = "standard")]
    pub accent: String,
    pub kansai: Option<Kansai>,
    /// 話者ごとの声と字幕の色 (台本の読み上げの列の「ずんだもん:」「めたん:」「持ち主:」。鍵は zundamon・metan・owner。2026-11-30)
    #[serde(default)]
    pub speakers: BTreeMap<String, Speaker>,
}

/// 話者 1 人の設定
#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Speaker {
    /// readings.md に出す名前 (字幕には出さない)
    pub name: String,
    /// VOICEVOX の話者 (スタイル) の ID。無ければ voice.speakerId。録った声の話者には要らない
    pub speaker_id: Option<u32>,
    /// voice.preset に重ねる値 (抑揚・大きさ・音高など)
    pub preset: serde_json::Map<String, serde_json::Value>,
    /// 字幕の字の色 (色の役の名前。palettes の bg・cargo など。字幕の暗い板の上の色)。無ければ板の上の明るい字 (地の色)
    pub subtitle_color: Option<String>,
    /// 録った声を使う (VOICEVOX で作らない)。build/NN/ からのフォルダ (例 voice/owner)。ファイルは sNN-MM.wav (声の名前と同じ)
    pub recorded: Option<String>,
    /// 録った声がまだ無いときの仮の無音の長さ (1 字あたりの秒。前後に 0.1 秒ずつ足す)
    pub placeholder_sec_per_char: Option<f64>,
}

impl Voice {
    /// 話者の設定 (鍵が無ければ空の設定 = 既定の声)
    pub fn speaker(&self, key: &str) -> Speaker {
        self.speakers.get(key).cloned().unwrap_or_default()
    }
}

fn standard() -> String {
    "standard".into()
}

/// 関西 (京阪式) のアクセントの当て方 (kansai/README.md の「当て方」)。pitch は AudioQuery の対数の値
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Kansai {
    /// 高と低の差
    pub range: f64,
    /// 下がり目のあとに、さらに下げる幅
    pub drop: f64,
    /// これより下には下げない
    pub floor: f64,
    /// 低起式の低い拍を 1 拍ごとに上げる幅
    pub low_step: f64,
    /// 高い拍が続くときに 1 拍ごとに下げる幅
    pub high_step: f64,
    /// 下がり目の拍を伸ばす倍率
    pub nucleus: f64,
    /// 文の終わり・「〜が、」の最後の有声の拍を伸ばす倍率と、上げる幅
    pub fin: f64,
    pub fin_up: f64,
    /// 文の終わりの「です」「ます」の「す」の扱い (sentenceEnds の名前)
    pub sentence_end: String,
    pub sentence_ends: BTreeMap<String, Option<SentenceEnd>>,
    /// 型を当てたあとに足す工夫 (持ち主が all に決めた、2026-11-23)
    #[serde(default)]
    pub extras: KansaiExtras,
}

/// 関西の工夫 (kansai/tools/extras.ps1)。外すときは数を null、真偽を false にする
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct KansaiExtras {
    pub head: Option<f64>,
    #[serde(default)]
    pub devoice: bool,
    pub onemora: Option<f64>,
    pub downstep: Option<f64>,
    #[serde(default)]
    pub endx: bool,
    pub tame: Option<f64>,
    /// 低起式の低い拍を浅く (句の高 − low_rise) から、だんだん上げる (持ち主が C を選んだ、2026-11-23)。None なら前の形 (高 − range で平ら)
    #[serde(default)]
    pub low_rise: Option<f64>,
    /// 文末の「す」の上げを、低起式で「す」が型の「高」に当たる句だけにする (高起式は前の拍と同じ高さ。C)
    #[serde(default)]
    pub su_rise_low_only: bool,
    /// 関西のときだけ上書きする声の設定 (pauseLengthScale など)
    #[serde(default)]
    pub preset: serde_json::Map<String, serde_json::Value>,
}

/// 京都寄りの文末: 「す」を有声にして伸ばし上げる (voiced)、または無声のまま s を伸ばす (cons)。len は秒 (話速を掛ける前)
#[derive(Deserialize, Clone, Debug)]
pub struct SentenceEnd {
    pub voiced: bool,
    #[serde(default)]
    pub len: f64,
    #[serde(default)]
    pub up: f64,
    #[serde(default)]
    pub cons: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Fusion {
    #[serde(default = "one")]
    pub text_size_factor: f64,
}

impl Default for Fusion {
    fn default() -> Self {
        Self { text_size_factor: 1.0 }
    }
}

fn one() -> f64 {
    1.0
}

pub const TOKENS_PATH: &str = "tokens.json";
static TOKENS: OnceLock<Tokens> = OnceLock::new();

/// 読み込んで、fps を差し替える (build・edit の --fps)
pub fn init(fps: Option<f64>) -> Result<()> {
    let text = std::fs::read_to_string(TOKENS_PATH).ctx(|| format!("{TOKENS_PATH} を読めない"))?;
    let mut v: serde_json::Value = serde_json::from_str(&text).ctx(|| format!("{TOKENS_PATH} の形が違う"))?;
    // 作品の tokens.json (あれば) を重ねる: 回ごとの BGM・話速の決まり・ルビの言葉など、作品の値
    if let Some(w) = std::env::var_os("KAMISHIBAI_WORK").filter(|w| !w.is_empty()) {
        let p = std::path::Path::new(&w).join("tokens.json");
        if p.exists() {
            let over: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).ctx(|| format!("{} を読めない", p.display()))?).ctx(|| format!("{} の形が違う", p.display()))?;
            overlay(&mut v, over);
        }
    }
    let mut t: Tokens = serde_json::from_value(v).ctx(|| format!("{TOKENS_PATH} と作品の tokens.json を重ねた形が違う"))?;
    if let Some(f) = fps {
        t.video.fps = f;
    }
    let _ = TOKENS.set(t);
    Ok(())
}

/// 表 (object) は項目ごとに重ね、ほか (数・字・並び) は over で替える
fn overlay(base: &mut serde_json::Value, over: serde_json::Value) {
    match (base, over) {
        (serde_json::Value::Object(b), serde_json::Value::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(x) => overlay(x, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

pub fn tokens() -> &'static Tokens {
    TOKENS.get().expect("tokens::init を先に呼ぶ")
}

// ---- 色の候補 ------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Palette {
    pub name: String,
    pub label: String,
    pub source: String,
    pub dark: bool,
    pub bg: String,
    pub surface: String,
    pub text: String,
    pub text_muted: String,
    pub people: String,
    pub cargo: String,
    pub emphasis: String,
    pub alert: String,
    /// 暗い場面 (写真を暗くして字を載せる所) の地。その場面だけで使う
    pub dark_scene: Option<String>,
}

impl Palette {
    /// 暗い場面の地。darkScene の無い候補は、暗い theme なら地 (bg。もう暗い)、明るい theme なら字の色 (text) を使う
    pub fn dark_scene_or(&self) -> String {
        match &self.dark_scene {
            Some(d) => d.clone(),
            None if self.dark => self.bg.clone(),
            None => self.text.clone(),
        }
    }

    /// 役の名前 (tokens.json の名前) で色を引く
    pub fn role(&self, role: &str) -> Option<&str> {
        Some(match role {
            "bg" => &self.bg,
            "surface" => &self.surface,
            "text" => &self.text,
            "textMuted" => &self.text_muted,
            "people" => &self.people,
            "cargo" => &self.cargo,
            "emphasis" => &self.emphasis,
            "alert" => &self.alert,
            "darkScene" => return self.dark_scene.as_deref(),
            _ => return None,
        })
    }
}

pub fn palette(name: Option<&str>) -> Result<Palette> {
    let t = tokens();
    let n = name.unwrap_or(&t.color.active_palette);
    let Some(p) = t.color.palettes.get(n) else {
        let names: Vec<&str> = t.color.palettes.keys().map(|s| s.as_str()).collect();
        crate::err::bail!("palette が無い: {n} (あるのは {})", names.join(", "));
    };
    let s = |k: &str| p.get(k).and_then(|v| v.as_str()).map(String::from);
    let need = |k: &str| s(k).ctx(|| format!("palette {n} に {k} が無い"));
    Ok(Palette {
        name: n.into(),
        label: need("label")?,
        source: need("source")?,
        dark: s("theme").as_deref() == Some("dark"),
        bg: need("bg")?,
        surface: need("surface")?,
        text: need("text")?,
        text_muted: need("textMuted")?,
        people: need("people")?,
        cargo: need("cargo")?,
        emphasis: need("emphasis")?,
        alert: need("alert")?,
        dark_scene: s("darkScene"),
    })
}

pub fn palette_names() -> Vec<String> {
    tokens().color.palettes.keys().cloned().collect()
}

/// 暗い場面の色: 地を darkScene に、字を bg に。差し色は明るい地のときより明るい側を使う。
/// darkScene の無い暗い theme の候補はそのまま (もう暗い場面の色)。無い明るい候補は字の色を地にする (dark_scene_or)
pub fn dark_variant(p: &Palette) -> Palette {
    if p.dark_scene.is_none() && p.dark {
        return p.clone();
    }
    let ds = &p.dark_scene_or();
    Palette { dark: true, bg: ds.clone(), surface: mix_hex(ds, &p.bg, 0.12), text: p.bg.clone(), text_muted: mix_hex(&p.bg, ds, 0.4), emphasis: p.cargo.clone(), ..p.clone() }
}

fn mix_hex(a: &str, b: &str, t: f64) -> String {
    let ch = |h: &str, i: usize| i64::from_str_radix(&h[1 + i * 2..3 + i * 2], 16).unwrap_or(0) as f64;
    let v: Vec<String> = (0..3).map(|i| format!("{:02X}", crate::js::round(ch(a, i) + (ch(b, i) - ch(a, i)) * t) as i64)).collect();
    format!("#{}", v.join(""))
}

pub fn type_style(name: &str) -> TypeStyle {
    let s = &tokens().font.scale;
    match name {
        "xs" => s.xs,
        "sm" => s.sm,
        "md" => s.md,
        "lg" => s.lg,
        "xl" => s.xl,
        "xxl" => s.xxl,
        _ => panic!("字の大きさの名前が無い: {name}"),
    }
}

pub fn font_weight(w: Weight) -> f64 {
    let t = &tokens().font.weights;
    match w {
        Weight::Regular => t.regular,
        Weight::Bold => t.bold,
    }
}

pub fn frames(sec: f64) -> f64 {
    crate::js::round(sec * tokens().video.fps)
}

pub fn bezier(name: &str) -> [f64; 4] {
    tokens().motion.easing.get(name).map(|e| e.bezier).unwrap_or([0.0, 0.0, 1.0, 1.0])
}

/// 図の中身の動きの長さ (秒)。動画はコマごとに描くので、透明度と transform のほかに、線を引く・数え上げる・棒が伸びるも使う
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Anim {
    /// 数え上げ (0 から最後の値まで。ease-out)
    pub count_up_sec: f64,
    /// 棒が 0 から伸びる
    pub bar_grow_sec: f64,
    /// 線を引く (stroke-dashoffset)
    pub draw_sec: f64,
    /// 表の行が出る (フェード + 上から rowRise px)
    pub row_sec: f64,
    pub row_rise: f64,
    /// 順に出すもの・近い時刻の動きのずらし (同時に動くのは 2 つまで)
    pub stagger_sec: f64,
    /// 章のカードへのつなぎ (地の色の板が横切る)
    pub wipe_sec: f64,
    /// 図の要素が出そろってから、次の絵に替わるまでの最短 (秒)
    pub hold_sec: f64,
    /// 数字・表・グラフ・注釈が出てから消えるまで (替わるまで) の最短 (秒)。これより短いものは edit が警告する (2026-11-28)
    pub min_visible_sec: f64,
    /// 書き出した MP4 で「一瞬出て消えた」とみる長さの上限 (秒。src/flicker.rs)
    pub flash_max_sec: f64,
}

impl Default for Anim {
    fn default() -> Self {
        Anim { count_up_sec: 0.7, bar_grow_sec: 0.6, draw_sec: 0.6, row_sec: 0.3, row_rise: 8.0, stagger_sec: 0.1, wipe_sec: 0.5, hold_sec: 3.0, min_visible_sec: 2.0, flash_max_sec: 0.75 }
    }
}

/// ease-out (3 乗)
pub fn ease_out(p: f64) -> f64 {
    let p = p.clamp(0.0, 1.0);
    1.0 - (1.0 - p).powi(3)
}

/// 字幕の字の形 (subtitle.style に、subtitle.size があれば大きさだけ替える)
pub fn sub_style() -> TypeStyle {
    let t = tokens();
    let s = type_style(&t.subtitle.style);
    match t.subtitle.size {
        Some(px) => s.size(px),
        None => s,
    }
}
