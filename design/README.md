# design/ — 車の動画のデザイントークンと生成の道具

`tokens.json` に値を書き、そこから SVG・PNG・見本・Fusion のテンプレート (.setting / .drfx) を作る。台本からは声・字幕・Resolve のタイムライン (FCPXML) と、Resolve を通さない MP4 を作る。決まりの意味は `design-guide.md`。

道具は Rust の 1 本 (`design`)。2026-11-22 に bun + TypeScript から移した (理由: SVG → PNG の resvg が元から Rust で、JavaScript から呼ぶ resvg-js の安定版が 2024-03 から止まっている・字体を skrifa で正しく読める・持ち主の denpa-font も Rust)。

```
design/
  tokens.json          値はここだけ (色・字体・格子・線・動き・字幕・間・音・声)
  design-guide.md      人が読むガイド (意味・使い方・良い例と悪い例・サムネ・ずんだもん・出典)
  voice-style.md       読み上げの台本の文体
  kansai/              関西のアクセントの決まりと、型 (TSV) の下書きの道具 (kansai/README.md)。回ごとの型は作品の NN/kansai.tsv
  run.sh               wslc のコンテナで動かす入口
  Dockerfile           道具のイメージ (rust で組み、distroless/cc に design と静的な ffmpeg を入れる)
  Cargo.toml Cargo.lock rust-toolchain.toml
  src/
    main.rs            サブコマンド (build・edit・render・stills・flicker・voice・fonts・derive-colors・upload)
    build.rs           書き出し (下の out/ を作る)
    svg.rs             SVG の部品
    work.rs            作品のフォルダの並びと work.toml
    parts.rs           部品の一覧 (作品の parts/*.toml) を読んで描く
    kit.rs             部品を組む汎用の道具 (parts の kind = "items")
    fusion.rs          Fusion のテンプレート
    derive_colors.rs   色の候補を出典 (マンセル値・写真) から作り、tokens.json に書く
    voice.rs           VOICEVOX で声の聞き比べ・字体を取る
    edit/              台本 → 声・字幕・タイムライン (下の「台本から Resolve の…」)
      mod.rs           流れ (台本 → 声 → 声の大きさ → 間 → 字幕 → 絵 → 字幕を焼く → FCPXML・JSON・readings.md)
      script.rs        台本を読む・subs.rs 字幕 (読み上げの全文)・voicevox.rs 声と WAV・kansai.rs 関西のアクセント・loudness.rs 声の大きさ・readings_extra.rs 読みの直し
      pictures.rs      絵 (部品・写真・仮の PNG)・legibility.rs 字幕が読めるか・overlap.rs 字幕の板と図の重なり
      anim.rs reveal.rs  動きのある絵 (表の行・棒・要素)・図に要素を足していく動き
      music.rs sfx.rs  BGM (コードで作る)・効果音
      timeline.rs      タイムラインのデータ (FCPXML も MP4 もここから)・fcpxml.rs
    render.rs          タイムライン → MP4 (Resolve を通さない)
    flicker.rs         書き出した MP4 のチラつきを調べる
    upload.rs          YouTube に非公開で上げる
    raster.rs          SVG → 画素・PNG (resvg)・base64
    text.rs font.rs    文字の幅 (font.rs は字体の表を skrifa で読む)
    color.rs tokens.rs zip.rs js.rs err.rs   道具 (js.rs は数の書き方を前の TypeScript にそろえる)
  fonts/               BIZ UDPGothic と Klee One (赤ペン) (OFL。./run.sh fonts で Google Fonts から取る)
<作品>/out/           build の書き出し (消して作り直してよい)
    svg/ png/          部品 (1920×1080 の透明な一枚。サムネだけ 1280×720)
    specimen.svg・png  部品の見本 (1 枚)
    palette-*.png      色の候補ごとの見本 (paper・plywood・concrete)
    palettes.svg・png  3 つを並べた一覧
    fusion/            Edit/Titles/*.setting・Edit/Generators/*.setting・doa-templates.drfx
    voice/             声の聞き比べ (speed-1.0.wav など)
```

## 使い方
ホストには何も入れない。Rust と ffmpeg は wslc のコンテナで動かす。`run.sh` が、ソースの中身から名前を決めたイメージ (`kamishibai:rust1.100.1-ffmpeg9.1-<hash>`) を、無ければ作る (ソースを直したら次の実行で作り直す。初回は数分、2 回目からは cargo の cache で 1 分ほど)。Git Bash で:

```sh
cd design
export KAMISHIBAI_WORK=../examples/hello   # 作品のフォルダ (下の「作品の作り方」)
./run.sh fonts        # BIZ UDPGothic と Klee One を fonts/ に取る (初回だけ)
./run.sh build        # <作品>/out/ に書き出す (tokens.json の color.activePalette の色で)
./run.sh build --palette paper  # 色の候補で書き出す (paper・plywood・concrete・provisional)
./run.sh build --fps 30         # タイムラインが 60fps 以外のとき (既定は 60)
./run.sh edit 01      # 台本から声・字幕・FCPXML (下)
./run.sh render 01    # edit と同じものを作り、MP4 も書く (下)
./run.sh check        # cargo fmt --check・cargo clippy (警告も止める)・cargo test
./run.sh derive-colors  # 色の候補を出典から作り直し、tokens.json の color.palettes を書き換える
./run.sh shell        # rust のイメージの中に入る (cargo を手で動かすとき)
```

- 色を選んだら `tokens.json` の `color.activePalette` をその名前に変えて `./run.sh build`
- 色の出典や直し方を変えるときは `src/derive_colors.rs` を直し、`./run.sh derive-colors`
- 部品は作品の `parts/*.toml` に 1 つ足して `./run.sh build` (下の「作品の作り方」)
- 実行のイメージは distroless (`gcr.io/distroless/cc-debian13`。シェルは無い)。cargo の取った crate と target は名前付きボリューム (`kamishibai-cargo`・`kamishibai-target`) に置き、ソースの木には置かない
- 版を上げるときは `run.sh` の `RUST_VERSION`・`Dockerfile` の `ARG RUST`・`rust-toolchain.toml` の 3 か所をそろえる
- 声の聞き比べ (VOICEVOX ENGINE は自動で起こす):
  ```sh
  ./run.sh voice                           # 既定と preset の聞き比べ 2 つ
  ./run.sh voice --speeds 1.0,1.1,1.2,1.3  # 最初の回の場面 1 の最初の 3 文を、話速だけ変えて (<作品>/out/voice/speed-1.0.wav …)
  ./run.sh voice lines.txt                 # 1 行 = 1 つの wav
  ./run.sh voicevox-down                   # 終わったら止める
  ```

### 依存を選んだ記録 (2026-11-22 に Rust に移したときに見直した)
決め方: (a) 要らないか → (b) もう木に入っている crate で足りるか → (c) 自分で書ける小ささか → (d) 残すなら競合と比べる。版はすべて 2026-11-22 に crates.io で最新を確かめた。木の crate は 147 (Cargo.lock)。

| 用途 | 結論 | 理由 |
|---|---|---|
| SVG → PNG | **resvg 0.51.0** (Apache-2.0 OR MIT、2026-12-07) | 本家。system-fonts・memmap-fonts を外し (fontdb だけ入れて FontdbResolver を使う)、字体は fonts/ の 2 つだけを渡す (どこで動かしても同じ絵)。部品の PNG は前の resvg-js 2.6.2 と**画素まで同じ**だった |
| 画素を重ねる・PNG を読む/書く | resvg の中の **tiny-skia 0.12** | 木に入っている。字幕が読めるかの測り・MP4 のコマを重ねるのに使う |
| 字の幅 | **skrifa 0.50.0** (MIT OR Apache-2.0) | resvg 0.51 の中の usvg が字体を読むのに使う版 (resvg より先に上げると 2 つ入る。Renovate で resvg と一緒に上げる)。denpa-font も skrifa。BIZ UDPGothic の主な字で fontkit と同じ値 (`src/font.rs` のテスト) |
| 文字の置き換え・詰め (shaping) | **入れない** | 1 字ずつの送り幅で足りる (前と同じ)。rustybuzz 0.20.1 と ttf-parser 0.25.1 は 2024-11 で止まり、resvg 自身も harfrust・skrifa に移った |
| XML (SVG・FCPXML・.setting) | **自分で書く** (`format!`) | 書くだけで読まない。形が決まっていて、前と 1 バイトも違わない形で書ける。quick-xml 0.42.0 (MIT) は読み書きの両方の道具で、書く順や空白を合わせる手間が増える |
| JSON | **serde 1.0.229 + serde_json 1.0.157** (preserve_order) | tokens.json を型で読み、書き換える (derive-colors) ときも項目の順を保つ。書き出す JSON の数の書き方 (`2` と `2.0`) は前の TypeScript に合わせて `src/js.rs` で書く |
| HTTP (VOICEVOX ENGINE・字体を取る) | **ureq 3.6.0** (MIT OR Apache-2.0、rustls) | 同期で小さい。reqwest 0.13.5 は tokio が要り大きい。minreq 3.0.0 は使う人が少ない。attohttpc 0.32.0 は MPL-2.0 |
| VOICEVOX を直に呼ぶ (CORE) | **使わない** (ENGINE を HTTP で呼ぶまま) | 下の「VOICEVOX CORE を直に呼ばない理由」 |
| WAV | **自分で書く** (`src/edit/voicevox.rs`、16bit PCM の読み書き 60 行ほど) | hound 3.5.1 は 2023-09 から出ていない。声の大きさ (loudnorm) は前と同じく ffmpeg の CLI |
| ffmpeg | 静的に組んだ **mwader/static-ffmpeg 9.1** をイメージに入れる | loudnorm (2 パス) と、render の H.264・AAC |
| zip (.drfx) | **自分で書く** (`src/zip.rs`、無圧縮) | 前と同じ。zip 9.8.1 は圧縮の道具を多く連れてくる。rawzip 0.5.3 は小さいが、無圧縮で書くだけなら 60 行で足りる |
| Markdown の表 | **自分で書く** (`src/edit/script.rs`) | 見出しの名前で列を探し、行の番号を出して止まる形が要る。pulldown-cmark などは行の番号を持たない |
| TOML (作品の work.toml・parts/*.toml。2026-12-08) | **toml 1.2.3** (MIT OR Apache-2.0。parse と serde だけ。書かないので display は外す) | 下の比べ。部品の SVG を ''' の文字列で持つ・表の中の表 (`[episode."01".figures]`)・serde の型で読んで知らない項目で止める、が要る。reveal.toml の小さな読み手 (`src/edit/reveal.rs`) を広げるのは、表と文字列の書き方が多くて割に合わない |
| 正規表現 | **regex 1.13.2** | 台本の読み取り。Unicode の性質 (`\p{M}` など) が使える。先読み・後読みが無いので、その 3 か所は手で書いた。fancy-regex 0.20.2 は先読みを持つが、後戻りの多い作りで要らない |
| NFKC (字幕と文を見比べる) | **unicode-normalization 0.1.26** | 字幕と文の当て方が前と同じになるのに要る。icu_normalizer は大きい |
| base64 (写真を SVG に埋める) | **自分で書く** (`src/raster.rs`、15 行) | 書く向きだけで小さい。base64 0.23.1 は usvg と ureq の中に残る (木の数は同じ) |
| 引数 | **自分で書く** (`src/main.rs`) | `--名前 値` だけ。denpa-font と同じ。clap 4.6.9 は大きい |
| 並べて描く (render) | **std の `thread::scope`** | 同じ形のコマは描き直さないので、描くコマは少ない (01 の 15 分で数百)。rayon は要らない |

SVG → PNG の比べ (2026-11-22):

| | resvg 0.51.0 (使う) | resvg-js 2.6.2 (前) | librsvg (rsvg-convert) | ImageMagick |
|---|---|---|---|---|
| 中身 | 本家 (linebender/resvg) | resvg を N-API で | GNOME (Rust と C) | librsvg か内蔵の MSVG |
| 最後のリリース | 2026-11-11 (活発) | 安定版 2024-03-26 | 活発 | 活発 |
| 呼び方 | 処理の中で同期で | 同じ | 1 枚ごとにプロセス | 1 枚ごとにプロセス |
| 日本語の字体 | ファイルを直接渡せる・システムの字体を読まない | 同じ | fontconfig 経由 (システムに入れる要がある) | fontconfig 経由 |
| 前との差 | 部品・見本・字幕の PNG は画素まで同じ。写真 (JPEG) だけ少し違う (JPEG を開く部品が zune-jpeg に替わった。差は 0〜29/255、平均 0.07 以下) | — | 字の出方が違う | 字の出方が違う |

TOML の読み手の比べ (2026-12-08。スターは GitHub、ダウンロードは crates.io の直近 90 日):

| | toml 1.2.3 (使う) | basic-toml 0.1.10 | toml-span 0.7.2 | taplo 0.14.0 | 自分で書く |
|---|---|---|---|---|---|
| 中身 | toml-rs (TOML 1.1 の本流。cargo も使う) | dtolnay の小さい版 | Embark。位置を持つ | 書式を整える道具の中身 | reveal.rs の読み手を広げる |
| スター・ダウンロード | 1,098・3.7 億 | 83・2,300 万 | 9・760 万 | 2,446・72 万 | — |
| 最後のリリース | 2026-11-25 | 2025-03-03 (**アーカイブ**) | 2026-10-02 | 2025-05-22 | — |
| ライセンス | MIT OR Apache-2.0 | MIT OR Apache-2.0 | MIT OR Apache-2.0 | MIT | — |
| 大きさ | 木に足すのは toml と serde_spanned・toml_datetime・toml_parser・toml_writer・winnow の 6 つ | 少ない | serde は別に書く | 大きい (rowan・LSP 向け) | 小さいが ''' の文字列・入れ子の表・誤りの位置を全部書く |

#### VOICEVOX CORE を直に呼ばない理由 (2026-11-22 に調べた)
持ち主の「通信するんじゃなくて、直に音声合成を動かせないか」の検討。VOICEVOX CORE 0.17.1 (2026-10-22、MIT) の Rust の API を git の依存で呼ぶ形を調べ、**今は ENGINE (HTTP) のままにした**。

| | ENGINE 0.26.2 を HTTP で (使う) | CORE 0.17.1 の Rust の API | CORE の C API を libloading で | 非公式のラッパー |
|---|---|---|---|---|
| 入れ方 | 公式の Docker イメージ | crates.io に無い。git の依存 (タグ 0.17.1)・`load-onnxruntime`。open_jtalk のビルドに cmake と C++ と、ビルド中のネット (git clone) が要る | リリースの zip。FFI を自分で書く | vvcore 0.0.2 (2023-04)・voicevox-dyn 0.3.0 (2023-10) は CORE 0.14 向けで、0.16 から使えない。voicevox-rs 0.4.7 は ENGINE の HTTP の道具 |
| 要るもの | イメージだけ | ONNX Runtime 1.23.2 (VOICEVOX 版)・0.vvm (ずんだもんが入る)・OpenJTalk の辞書 (約 90 MB。ダウンローダーは規約に `y` で同意) | 同じ | — |
| 今と同じ声か | 同じ | **同じ WAV にはならない**: ① 間の長さ (pauseLengthScale 1.2) を CORE は読まない (自分で掛ければ同じ) ② 48kHz は CORE だと同じ点を 2 回並べるだけ (ENGINE は soxr で本当に変換する) ③ ENGINE が入れる既定の辞書 (default.csv) が無い ④ 英単語をカナにする処理 (kanalizer) が無い。crates.io にも無い | 同じ | — |
| ライセンス | ENGINE・モデルとも規約に沿う (クレジット「VOICEVOX:ずんだもん」) | CORE は MIT。ONNX Runtime とモデルは VOICEVOX の規約 (個人の利用は可・クレジット要)。リポジトリに置かない形なら問題ない | 同じ | — |

- 決め方 (持ち主): 直に呼べて・同じ声が出て・ライセンスに問題が無いなら CORE。今は「同じ声」が満たせない (②④ は自分で足す量が大きい) ので ENGINE のまま。`voicevox-up/down` も残る
- 移すときの手順の見込み: CORE を 24kHz で作り、soxr か rubato で 48kHz にする・pause_mora の長さに 1.2 を掛ける・default.csv を UserDict に入れる・英単語の読みを台本の「読みの注意」で補う。そのうえで 01・02 の WAV を ENGINE の声と比べる

## Resolve に入れる
**持ち主が置く** (この道具は Resolve のフォルダに書かない)。

### A. .drfx を 1 つ入れる (おすすめ)
1. Resolve を開き、Fusion ページの **Effects** (Effects Library) を開く
2. `out/fusion/doa-templates.drfx` を、Templates の一覧にドラッグ&ドロップする
   (または下の B のフォルダに .drfx を置く)
3. Resolve を再起動する

### B. .setting をフォルダに置く
`out/fusion/Edit/` の中身を、次のどちらかにそのままの形でコピーする (Titles と Generators の下に置かないと Edit ページに出ない):
- 自分だけ: `C:\Users\y16m\AppData\Roaming\Blackmagic Design\DaVinci Resolve\Support\Fusion\Templates\Edit\`
- 全員: `C:\ProgramData\Blackmagic Design\DaVinci Resolve\Fusion\Templates\Edit\`

置いたら Resolve を再起動。フォルダは Fusion ページの Effects の「…」→ **Show Folder** でも開ける。

### 出る場所
- Edit ページの **Effects** → Toolbox → **Titles** の「Fusion Titles」に `Doa Chapter`・`Doa Lower Third`・`Doa Subtitle`・`Doa Source`・`Doa Count Up`
- **Generators** の「Fusion Generators」に `Doa Highlighter`
- タイムラインに置き、Inspector で文字と色を変える。中を直すときは右クリック → Open in Fusion Page
- 字体 BIZ UDPGothic が Windows に入っていること (Windows 11 には標準で入っている。無ければ `fonts/` の 2 つを入れる)

### PNG の部品
- `out/png/*.png` をメディアプールに入れ、映像の上のトラックに置く。全部 1920×1080 なので位置はそのまま
- `guides.png` は目安。一番上のトラックに置いて確かめ、書き出す前に外す

## 作品の作り方
道具 (`design/`) と作品 (1 つのシリーズ) は分けて置く。作品のフォルダはどこに置いてもよい (リポジトリの外でも)。`KAMISHIBAI_WORK` で渡す (根の下の名前・`../examples/hello` のような相対・`D:\videos\my-series` や `/c/videos/my-series` の絶対)。渡さないと止まる。`run.sh` は作品のフォルダをコンテナの `/work` に置き、FCPXML の絶対パスはホストのパス (`HOST_WORK`) で書く。

```
<作品>/
  work.toml          作品の設定 (無くてよい): 絵の当て方・色の候補の見本の枠
  tokens.json        design/tokens.json に重ねる値 (無くてよい): ルビの言葉・回ごとの BGM や話速・関西のアクセント
  readings.toml      作品で足した読み (無くてよい。[[reading]] surface・reading・found)。台本の「読みの注意」の次、道具の readings_extra.rs の前に当てる
  parts/*.toml       部品の一覧 (名前の順に読む。build が out/ に書き出す)
  NN/                回 NN (2 桁)
    script.md        台本 (場面の表は「# | 場面 | 長さ | 間 | 絵 | 音 | 読み上げ | 字幕」)
    reveal.toml      図に要素を足す決まり (無ければ edit が下書きを書く)。手で書く場面は reveal/*.toml に分けてよい
    kansai.tsv       関西のアクセントの型 (voice.accent が kansai のとき。無ければ標準語)
    motion.md など   動きの計画・コンテ (道具は読まない)
  photos/            写真 (git に入れない。別の場所なら PHOTOS=C:/… で渡す)
  out/               build の書き出し (部品の SVG・PNG・見本・Fusion。git に入れない)
  build/NN/          edit・render の書き出し (git に入れない)
```

新しい作品を始める:

1. 見本を写す: `cp -r examples/hello /c/videos/my-series` (場所と名前は自由)
2. `01/script.md` を書き替える (見本の台本の形のまま)。回を足すときは `02/script.md`
3. 図は `parts/*.toml` に `[[part]]` を足す (id・title・kind)。kind は道具の部品 (`table`・`chart`・`bars`・`flow`・`checklist`・`gag`・`chapter_full` など。値は `src/parts.rs` の頭)、`items` (kit の札・矢印・寸法線・字・四角などを並べる。`src/kit.rs` の `Item`)、`svg` (SVG をそのまま。色は `#{text}` のように palette の役の名前で書く)。`<!--el:名前-->` (items では `{ kit = "el", name = "…" }`) で要素を分けると、読み上げに合わせて 1 つずつ出る
4. 台本の「絵 N」や場面に部品を当てるのは `work.toml` の `[episode."01".figures]`・`[episode."01".scenes]`
5. `cd design` で `KAMISHIBAI_WORK=/c/videos/my-series ./run.sh build`、次に同じ `KAMISHIBAI_WORK` で `./run.sh edit 01` (MP4 も要るなら `render 01`)

work.toml の項目 (どれも無くてよい):

| 項目 | 中身 |
|---|---|
| `[episode."NN".figures]` | 台本の「絵 N」→ 部品の名前の並び |
| `[episode."NN".scenes]` | 場面 → 部品 (当たったら、その場面の絵はこれだけ) |
| `[episode."NN".stand_in]` | 部品がまだ無い「絵 N」の代わりの写真 (名前の一部) |
| `episode."NN".no_corner` | 台本の「右下に「…」」の隅の注を出さない場面 |
| `part_words`・`photo_words`・`variant_words`・`fallback_photo_words` | 絵の列の言葉 (正規表現) → 部品・写真・写真の版 (`[["言葉", "名前"], …]`) |
| `[[palette_sheet]]` | build の色の候補の見本の枠 (title・dark・parts。parts は部品の名前か `{ kind = "subtitle", text = "…" }`) |

見本の作品は `examples/hello/` (1 回・写真なし・部品 5 つ)。

## 台本から Resolve のタイムラインを作る (`./run.sh edit`)
MCP は使わない。台本を読んで、声 (WAV)・字幕 (映像に焼き付ける透明な PNG。控えの SRT も)・タイムライン (FCPXML) を作り、持ち主が Resolve に読み込む。

```sh
./run.sh edit 01      # <作品>/01/script.md → <作品>/build/01/
./run.sh edit 02
./run.sh edit 02 --fps 24   # fps を変えるとき (既定は tokens.json の video.fps)
./run.sh voicevox-down   # 終わったら VOICEVOX のコンテナを止める
```

- VOICEVOX ENGINE (`voicevox/voicevox_engine:cpu-0.26.2`) は `edit` が `kamishibai-voicevox` という名前で自動で起こし、IP で叩く (`--network host` は使えないため)。手で起こすなら `./run.sh voicevox-up`
- 声の設定は `tokens.json` の `voice.preset`。**話速は仮に 1.15** (2026-11-22、持ち主の「もうちょい早いほうが聞き取りやすいかも」。聞き比べは `<作品>/out/voice/speed-*.wav`。選んだら `speedScale` を直して `edit` し直す。声は作り直される)
- 台本は**実行したときのファイル**を読む。台本を直したら、もう一度 `edit` を流すだけ。声は文と設定が同じなら作り直さない (`voice/raw/manifest.json`)
- 写真は `<作品>/photos/` (メタデータを消したコピーを置く) を読み取り専用で置き、1920×1080 の PNG にして build に写す。別の場所なら `PHOTOS=C:/… ./run.sh edit 01`
- 台本の読み方 (`src/edit/script.rs`):
  - 場面の表は、見出しの名前 (`#`・`場面`・`長さ`・`間`・`絵`・`音`・`ナレーション`・`字幕`) で列を探す。列の数が合わない行・番号や長さや間が読めない行は、**行の番号を出して止まる**
  - 間の列: `章 2.0 + 数 0.6×2 + 1.0 (計 4.2)` の形。章 = 場面の頭 (章のカードを出す)・数 = 数字を言った文の後 (大きい間は後ろの文に)・絵 = 「N段目」の区切りの前と最後 (無ければ均等)。文と文の間は `tokens.json` の `pause.betweenSentences` (最初の 30 秒は `hookSentence`)
  - 読み上げ: `。` で文に分け、1 文 = 1 つの WAV。文の頭の【要確認: …】は括弧だけ外す。文の途中の【要確認】は**文ごと外す**。外したものは `readings.md` に出る。2026-11-30 から `？` でも文を切る (`？。` は 1 つの文)。列の名前は「ナレーション」か「読み上げ」
  - **話者 (掛け合い。2026-11-30)**: 読み上げの列の文の頭に `ずんだもん:`・`めたん:` (`四国めたん:` も可)・`持ち主:` と書くと、その文から次の印までがその人の文になる (書いていない場面の頭はずんだもん)。声の名前 (sNN-MM) と絵の列の「n 文目」は、話者の印を除いた文の通しの順。話者の設定は `tokens.json` の `voice.speakers` (鍵 zundamon・metan・owner):
    - `speakerId`・`preset`: VOICEVOX の話者 (スタイル) と、`voice.preset` に重ねる値。四国めたんはノーマル (ID 2)・抑揚 1.0・大きさ 1.0・音高 0 (説明役。前のつっこみ用の「抑揚 0.6・大きさ 0.8」の `pace.rules` は外した)。`pace.rules` の話速・間・スタイルはその上に重なる。関西のアクセントの表は 2 人とも同じく当てる
    - `subtitleColor`: 字幕の字の色 (色の役の名前)。めたんは `cargo` (暗い場面の強調 = `dark_variant` の emphasis と同じ色なので、新しい差し色は足さない)。無い話者 (ずんだもん・持ち主) は板の上の明るい字。字幕に話者名は出さない。板つきの字幕も、字の点ごとに「下の絵に板を重ねた色」と字の色のコントラスト比を測り (`legibility::bad_ratio_plated`。字幕の間に出る V2 の絵ごとに)、3:1 に届かない点が 10% を超える枚は readings.md の「字幕」に**読みにくい字幕**として出る
    - `recorded`: 録った声 (持ち主の肉声)。VOICEVOX で作らず、`build/NN/<recorded>/sNN-MM.wav` (声の名前と同じ。01 は `build/01/voice/owner/s19-08.wav`) があれば ffmpeg で 48kHz・モノラル・16bit にして使う (声の大きさは全体の loudnorm でそろう)。無い間は、字数 × `placeholderSecPerChar` (0.16 秒) + 0.2 秒の仮の無音を置き、字幕はその間に出る。置いたら次の `edit` で入る (edit は `voice/owner/` を消さない)。readings.md の「話者 (声と字幕の色)」に、話者ごとの文の数・秒・字幕の枚数と、録った声があるかが出る
  - **冒頭のクレジット (2026-11-30)**: 台本の「クレジット「声: …」」のすぐ後ろに「「…」」がもう 1 つあれば、2 行にして 5 秒出す (01 は「実話をもとにした再現です。改造と手続きは制作者本人です。」)。台本に何か所かあるときは 2 行のものを使う
  - 読みの注意の表は、読み上げの文の置き換えにする (`1人` → `ひとり` など)。`漢字(かんじ)` のような読み仮名の括弧は仮名だけにする
  - 字幕 (2026-11-23 から、`src/edit/subs.rs` の `sentence_cards`): **読み上げの全文**を出す。1 文 (1 つの WAV) の台本の書き方 (読みの置き換えと読み仮名の括弧の前。文の終わりの「。」は出さない) を、13 字 × 2 行に収まる枚に**読点・文節の切れ目**で分ける (枚の数がいちばん少なく、読点で切れて、長さがそろう分け方。**字数に空白は数えない**)。枚の時刻は、その文の声の聞こえる所 (頭とお尻の無音を除く) を字数の割合で割り振る。同じ文の枚はフェードせずに替え、文の最後の枚は次の声の 0.067 秒前まで (長くても声の後 1 秒) 残す。決まり: 1 秒 6 字まで・1 秒以上 (外れたものは readings.md に出す。止めない)
  - **表記**: 字幕は台本の書き言葉で出す。「表記 → 読み」の対応表は、台本の「読みの注意」・作品の `readings.toml`・道具の `src/edit/readings_extra.rs` (どの作品でも正しい読みだけ) をこの順にまとめたもの (声は表記を読みに置き換えた文)。読み上げの文に読みが直に書いてある所 (イケア・ウェブなど) は、この表を逆に使って字幕を表記 (IKEA・Web) に戻す (`subs::written`)。数の後の単位 (キロ・メートル・センチ・ミリ・平方メートル) は kg・km・m・cm・mm・m² にし (キロは文が距離の話なら km)、4 桁以上の数には 3 桁ごとのカンマを付ける。edit は字幕に対応表の読みが残っていないか数える
  - **ルビ**: `tokens.json` (作品の tokens.json で足す) の `subtitle.ruby.words` の語に、字幕の字の 0.5 倍の字で読みを乗せる (読みは対応表を先に使う)。下の行にルビが付くときは行の間を空ける (下の端は動かさない)。13 字にルビは数えない。SRT には付けない。見本は `out/png/subtitle-ruby-1.png`・`-2.png`・`-dark.png`
  - **読みの点検**: 全文の VOICEVOX の読み (readings.md の仮名) を台本と突き合わせ、読み違いは台本の「読みの注意」か作品の `readings.toml` に足す。どの作品でも正しい読みだけ `readings_extra.rs` に置く。分からないものは readings.md の「読みの置き換え」に**要確認**で出る
  - 台本の「字幕」の列 (要点) は字幕に使わない。`script.json` の場面ごとの `points` に残す (絵の見出し・強調の文字の材料)
  - `edit` は「しゃべっている間に字幕の無い所」と「字幕と声の文の食い違い」を数えて、画面と readings.md の「字幕」に出す (どちらも 0 のはず)
- 絵の当て方は作品の `work.toml` (上の「作品の作り方」): 「絵 N」→ `<作品>/out/png` の部品、写真の番号と言葉 → photos。部品がまだ無い絵は、`stand_in` に代わりの写真があれば写真を置く。それも無い絵は、場面の番号・題・絵の列・絵の説明を書いた**仮の PNG** (文字だけ) にする。部品ができたら work.toml に 1 行足して `edit` し直す
- 冒頭のクレジット: 台本の「冒頭 0〜3 秒、下の隅にクレジット「声: …」」を読み、0〜3 秒に左下に小さく (xs) 出す (V4)。下の絵が暗い (写真を暗くした) ときは地の色の 70%、ほかは薄い字 (`textMuted`)。結果は readings.md の「字幕」の節に出る

### 関西のアクセント (`src/edit/kansai.rs`、2026-11-23 から既定)
- 持ち主「関西弁にしてや」。**言葉は台本のまま、アクセントだけ関西 (京阪式・京都寄りの文末)** にする。VOICEVOX は東京式の型しか持たないので、`audio_query` と `synthesis` の間で、句ごとの型に合わせてモーラの `pitch` と `vowel_length` を書き換える。当て方は `kansai/tools/pattern.ps1` の `Set-Kansai` を写したもの (`kansai/README.md` の「当て方」)
- 設定は `tokens.json` の `voice.accent` (`kansai` / `standard`) と `voice.kansai` (強さと文末)。文末の「です」「ます」の「す」は `sentenceEnd` (`b`・`b2-0`〜`b2-3`)。**`b2-2`** (有声の「す」・0.16 秒・+0.08)。**持ち主が確定** (2026-11-23、見本 `out/voice/kansai/scene01-03.wav` を聞いて「これでよさそう」。聞き比べは `out/voice/kansai/kansai-b2-*.wav`)
- 型は作品の `NN/kansai.tsv` の「型」の列 (句ごと。`H0`・`L3` など)。**道具は読むだけで書かない** (持ち主が耳で直す)
- 型を当てたあとに足す工夫は **`all`** (**持ち主が all に決めた**、2026-11-23。聞き比べの `out/voice/kansai/scene01-03-all.wav` に「2 ええやん」)。`tokens.json` の `voice.kansai.extras` で工夫ごとに外せる: 句の頭の伸ばし 1.2 倍 (内容語の句)・無声の母音を有声に・1 拍の名詞 1.9 倍・句の高さの下がりを半分戻す・読点の前の「〜て・〜から」などと文末の「〜か」の言い方・間 (pauseLengthScale) 1.0・数で始まる句の前の溜め 0.1 秒。元は `kansai/tools/extras.ps1` (`src/edit/kansai.rs` の `apply_extras` に写した)。溜めを入れる数は台本の表記から探す (PowerShell の版は仮名から探していて「ヤクニ」のような外れがあった)。溜めを入れた句は readings.md の「アクセント」に出る
- **C (持ち主が C を選んだ、2026-11-23)**: 低起式の低い拍を、平らに深く (高 − 0.52) 置くのをやめ、句のいちばん高い値 − 0.15 (約 2.6 st) から、だんだん上げる (頭で少し急、中は緩やか、核の手前で残りを一気に。低い拍が 3 つ以上なら 0 → 30% → … → 50%、核で 100%)。文末の「す」の上げは、低起式で「す」が型の「高」に当たる句だけにし、高起式では前の拍と同じ高さにする (有声・0.16 秒はそのまま)。`voice.kansai.extras` の `lowRise` (0.15。null で前の形)・`suRiseLowOnly` (false で前の形)。PowerShell の正本 (`kansai/tools/pattern.ps1`・`variants.ps1` の `all-rise-su`) も同じ。調べた結果は `kansai/ideas-2026-11-23.md`。`01.tsv` の 01-12「コタエマス」は L0 (資料どおり) に戻した
- TSV の句 (`かな` の列) と、今の VOICEVOX の句の分け方が合わない文・TSV に無い文は、**その文だけ標準語のまま作り**、`readings.md` の「アクセント」に一覧を出す (止めない)
- 声の使い直し (`voice/raw/manifest.json`) の鍵に、当て方の値とその文の型が入る。**型を直したら、`<作品>/NN/kansai.tsv` を保存して `./run.sh edit NN` (MP4 も要るなら `./run.sh render NN`)**。型の変わった文だけ作り直す。`draft.ps1` は TSV を全部上書きするので、型を直したあとは流さない
- 声の長さが変わる (文末を伸ばす) ので、タイムライン・字幕の時刻も edit で決まり直る。声の大きさをそろえる段はそのまま通す

### テンポ・ダイジェスト・スマッシュカット・BGM (2026-11-23)
持ち主「AI で解説作ったのにありがちなテンポの悪さとか、目立たないようにしてね」「ダイジェスト入れて」「あえてセリフの途中で切って、笑いを誘う方法あるやん」。結果は `readings.md` の「テンポ (場面ごと)」「スマッシュカット」「ダイジェスト (場面 0)」「BGM」に出る。
- **間** (`tokens.json` の `pause`): 文と文 0.35 秒 (最初の 30 秒は 0.25)・場面の切り替え 0.4 秒 (`sceneChange`)。どれも前の声の聞こえる終わりから次の声の聞こえる頭までの無音。台本の間の列 (章・数・間・切る) だけがその上に足される。合成の頭と尻の無音 (`prePhonemeLength`・`postPhonemeLength`) は 0.1 → 0.05 秒
- **J カット**: 場面の切り替えで、絵を次の声より `pause.jCut` (0.25) 秒先に替える。章のカードのある場面は場面の頭から。スマッシュカットの所だけは、切った瞬間に替える
- **Ken Burns (写真だけ。持ち主、2026-11-23)**: 写真が 2.5 秒以上なら、寄る (1.00→1.04)・引く・左へ・右へ (拡大 1.03・±18px) を順に 1 つ付ける。6 秒を超える写真は、5 秒前後のカットに分けて寄り・引き (全体・左寄り・右寄り・中央寄り) を替える (`timeline::KenBurns`。render は transform だけで描く。FCPXML には拡大だけを書く)。**図・表・字のある絵 (ベクターの部品) には付けず、カットも分けない** (持ち主「説明中の内容をズームしたりして切り替えるのはなんで？」。止めたまま見せ、動かすなら行や部分を 1 つずつ出す形だけ。`motion.kenBurns`)。棒グラフの値が右で切れていたのはズームではみ出したため。build は部品ごとに描いた所の箱と文字の安全域を比べて `out/safe-area.md` に出す
- **字幕の折り目 (持ち主「改行の位置がおかしい」、2026-11-23)**: 枚と行の切れ目は、VOICEVOX の句 (AudioQuery の accent_phrases。kana の / と 、 の区切り) の境目を、字幕の字に当てて使う (`subs::phrase_bounds`。仮名は仮名どうし、漢字・数字・英字は 1 拍以上、記号は 0 拍)。当てられない文と 13 字に収まらない所は前の規則 (読点・助詞の後)。行頭に句読点・小さい仮名・長音・閉じ括弧を置かない。語の途中で折れている所の数 (前の分け方と今) は readings.md の「字幕の折り目」
- **図の中身の動き (持ち主、2026-11-23)**: edit が部品ごとに (表 = `parts::table_of` の行を区間の中の文の頭に合わせて 1 つずつ出し、答えの行の数を数え上げる・棒で比べる = 棒が 0 から伸び、値は伸びきる直前に出る) 動きを付ける。動いている間だけコマごとに SVG を描き (`Still::motion`)、動き終わったら止まった PNG に替える (`anim::push_anim`)。長さは `tokens.json` の `motion.anim`。readings.md の「図の中身の動き」に一覧
- **小数の読み (持ち主、2026-11-23)**: 小数点の前の 1 桁と、小数点のあとを 1 つずつ読む桁の 2・5 は伸ばす (2.6 → にーてんろく、0.25 → れいてんにーごー。`readings_extra::decimal_reading`。台本の読みの表より先に当てる。字幕は表記のまま)。当たった数は readings.md の「小数の読み」
- **小数と単位が 1 句になったとき (2026-11-28、持ち主「約2.3L のアクセントがおかしい」)**: 小数を仮名に書き換えると、VOICEVOX が「約・数・単位」を 1 句 (ヤクニイテンサンリットル) にまとめることがある。TSV にその句の頭と残り (ヤク / ニイテンサンリットル) を別の行で書けば、道具が AudioQuery の句を TSV の境目で 2 つに分けてから型を当てる (`kansai::split_at`。句の間に間は入れない)。`kansai/tools/rules/check.ps1` も同じく分けて比べる。数 + 単位の句の型は、福盛の いちキロ L3・いちダース L3 にならい、低く始めて単位の頭で高く、そのあと下がる形 (2.3 リットル = L7)
- **ダイジェストの見出しと札 (2026-11-28、持ち主「ダイジェストの文字が小さいし、わからん」)**: 場面 0 の絵の列の ① より前に `見出し「この動画で分かること」「下の 1 行」(1.8 秒)` と書くと、地の色の 1 枚の見出しを頭に出す (`pictures::digest_heading`)。カットに `札「税金はいくら」` と書くと、そのカットの間、左上に小さな「ダイジェスト」と札 (lg の Bold) を 2 行で、字幕と同じ板に載せて出す (`pictures::digest_label`。札があるときは、前の左上の小さな「ダイジェスト」は出さない)。声のあるカットの長さは「ひと言 + 0.7 秒・字幕の字数 ÷ 1 秒 6 字 + 0.4 秒・最短 2 秒 (`motion.anim.minVisibleSec`)」のいちばん長いものを、速い BGM の拍に切り上げる
- **最短の表示時間 (2026-11-28、持ち主「これ一瞬しか見えへん」)**: [[cut]] のある場面で、カットの部品の要素が出そろってから次のカットまでが `motion.anim.holdSec` (3 秒) に足りなければ、次のカットを遅らせる (次のカットは 1.5 秒は残す。スマッシュカットの瞬間は動かさない)。場面の最後のカットで足りないときは、足りない秒を `build/NN/hold-extra.json` に書き、次の edit で、次の場面の前の無音 (1 秒まで。次が章のカードなら 2 秒まで。スマッシュカットの間で終わる場面は 0) と、前の場面の絵を次の声の頭を過ぎても残す L カット (1.5 秒まで) に分けて足す。**hold-extra.json を書き直したときは edit をもう一度流す** (edit が「もう一度 edit すると入る」と出す)。結果は readings.md の「出そろってから次の絵までの長さ」
- **短く出て消えるもの (書き出しの前の警告)**: 要素が出てから消える動き (vanish・out) かカットの終わりまでと、カット (図の絵) そのものが `motion.anim.minVisibleSec` (2 秒) より短いものを readings.md の「短く出て消えるもの」に出す。区間の後で言う文の reveal の行は、その区間ではもう動かさない (前は「図と一緒に出す」になっていて、後のカットで出すはずの要素が前のカットで一瞬出て、カットが替わると消えていた。持ち主「アニメーションが一瞬表示された後に消えるカットが何回かある」の原因の 1 つ)。動かさなかった行は「後の文の行をそのカットでは動かさなかった所」
- **台本の書き戻し (2026-11-28)**: チャプターの時刻を台本に書き戻すとき、書く直前に台本を読み直す (前は edit を始めたときの中身で上書きしていて、edit の間に台本を直すと直しが消えた)
- **場面 0 (ダイジェスト)**: 台本の場面 0 の絵の列の「① …(… 1.0 秒) ② …」を読み、カットの長さを BGM の 8 分音符の格子 (BPM 100 なら 0.3 秒) に合わせて 0.8〜1.5 秒にする (`music::snap_cuts`)。絵は各カットの言葉で当てる (「絵 N」の部品・写真。「最後」なら部品の最後の段。当たらなければ前のカットの次の段)。字幕の列の短い字は、カットに順に割り振って板つきの大きな字で出す。最後のカットは「入る (0.9 秒)」の秒だけ場面 1 に重ねながら薄くする。声も字幕も無い。冒頭のクレジットは場面 1 の頭から 3 秒。チャプターの 0:00 は場面 0 から
- **スマッシュカット**: 台本の絵の列の `[切る: 「X」の後 / 次: 絵 / 無音 0.8s]` (型 1・型 2) と `[間: 「X」の後 / 無音 0.6s]` (型 3)、その後ろの「BGM を一瞬止める / 少し下げる / 大きく下げる」を読む (`script::parse_smashes`)。間の列の「切る」「間」は道具が置く (数字の間には数えない)
  - X で終わる文の後に、無音 (前の声の聞こえる終わり → 次の声の聞こえる頭) を指定の秒だけ置く
  - 型 1 (X が「——」で終わる): 絵の列の「声は「…」で作り」の文で声を作り、X の最後の拍の終わり (合成に渡した AudioQuery の拍の長さから計算) の前後 30ms で一番静かな所で切って、切り口に 8ms のフェード。字幕は「X——」のまま、切った瞬間に消す
  - 絵: 切った瞬間に、`[切る: …]` より後ろに書いた絵へ替える (J カットにしない)
  - BGM: 止める = 10ms で 0・大きく下げる = −20dB・少し下げる = −6dB。戻すのは次の声の頭から 0.2 秒。効果音は付けない
  - render のとき、`check/smash-<場面>-<番号>.wav` (前後 2 秒の声と BGM) と `-before.png`・`-after.png` (0.1 秒前と後) を書く
- **BGM** (`src/edit/music.rs`): 外から落とさず、コードで作る (サイン波のパッド・低いキック (1・3 拍目)・ベース・ごく小さなハイハット)。3 曲を章の切れ目で替える (章の番号を 3 つに分ける。替わり目は 2 秒で重ねる)。大きさは作ったあと ffmpeg で測り、声の無い所が声の基準 −8dB (−24 LUFS)、声のある所は −16dB (1.5 秒より短い隙間はつなぐ)、場面 0 は −4dB。上げ下げは 0.3 秒の移動平均。終わりの 2 秒で消す。速さは `audio.music.bpm` (台本に「BPM 96」と書けば台本が先)。A2 に `music/bgm.wav` として置く

### 図に足していく動き・場面のつなぎ・効果音 (`src/edit/reveal.rs`・`src/edit/sfx.rs`、2026-11-23)
- 計画 (絵コンテ) は作品の `NN/motion.md` など。それを `NN/reveal/*.toml` に写す (場面のまとまりごとのファイル)。`NN/reveal.toml` は edit が書く自動の下書き (要素の字を読み上げから探した対応)。手のファイルに出てくる場面は、下書きの行を使わない
- `[[cut]]`: 場面の中の絵の切り替え (文・語の所で、部品か `photo:写真` に替える。in・out で slide・shrink・wipe)。`@smash1` はスマッシュカットの瞬間
- **語の秒のずれ (2026-11-28)**: reveal の `word` は `@end+0.2` (その文の終わりから 0.2 秒あと)、カットの `word` は `@smash1+2.5` (1 つ目のスマッシュカットで切ってから 2.5 秒あと) と書ける。注釈を前振りの文が終わってから出す・型 2 の落ちの画を 2.5 秒見せてから戻る、のに使う。区間の外の文の `@end+秒` でも、その時刻が区間の中ならそこで出す。カットは時刻の順に並べ直す
- **笑いどころの間 (2026-11-28)**: 型 1 の言いかけの字幕は、声に合わせて読点まで → 言いかけまで と伸ばし、「——」は切ったコマで足して無音の間は残す。型 2 の写真は、上に重ねた線ごと 2.5 秒で 4% 寄る (同じ寄りを両方に当てる)。前の場面が間で終わったら、次の場面は J カットせず無音が明けてから絵を替え、次が章のカードならその無音は前の場面に入れる。`pace.rules` の `pauseScale` で文の中の読点の間 (VOICEVOX の pauseLengthScale) を文ごとに替えられる
- `[[reveal]]`: 要素 (部品の SVG の `<!--el:名前-->` から次の印まで) を、文・語の時刻に出す・動かす・消す。形は design-guide §4。`sound` (flip・thud・click) で効果音 (台本の「音」の列のものだけ)
- 章のカードへのつなぎ (地の色の板が横切る wipe) と、章の名前 (左上にずっと) は道具が自動で付ける
- 動きの部品は作品の `parts/*.toml` (kind = "svg" か "items")。足すと build が `<作品>/out/svg`・`out/png` に書き出す
- 一覧は readings.md の「図に足していく要素」「図の中身の動き」(効果音の時刻も)

### 声の大きさ (`src/edit/loudness.rs`)
- VOICEVOX が出したままの WAV は -28 LUFS 前後で、ガイドの目安 (声 -16 LUFS 前後・ピーク -1 dBTP) より 12 dB ほど小さい
- `edit` は、**動画 1 本の全部の文を順に 1 本につないで**、ffmpeg の loudnorm を 2 パスで掛ける (1 パス目で測り、2 パス目に測った値を渡す)。目標は `tokens.json` の `audio.voiceShortTermLufs` (-16 LUFS)・`voiceTruePeakDbtp` (-1.5 dBTP。-1 に余裕を持たせた)・`voiceLra` (11)。掛けたあと、文の長さ (サンプル数) どおりに切り戻して `voice/sNN-MM.wav` に書く。タイムラインの時刻は変わらない
- **全体で 1 つにした理由**: 1 文ずつ掛けると、文ごとに大きさが変わる (短い文ほど測り方がぶれ、「はい」のような短い文が大きくなる)。動画 1 本を 1 つの番組として測れば、VOICEVOX の文ごとの強弱はそのまま残り、全体の大きさだけがそろう。場面ごとにしなかったのは、場面の境で大きさが段になって変わるのを避けるため (声は 1 人・1 つの設定なので、場面で変える理由が無い)
- そのまま上げると、ピークが -1.5 dBTP を超える (VOICEVOX のピークは -3〜-5 dBFS)。そのとき loudnorm は一定の利得 (linear) ではなく、ゆっくり利得を動かしてピークを抑える形 (dynamic) になる。dynamic は目標より少し小さく出やすいので、0.3 LU より外れたら、差の分だけ目標をずらして 1 回だけ掛け直す
- 結果 (前と後) は `readings.md` の「声の大きさ」に出る
- BGM を足したあとの全体の大きさは、Resolve の Fairlight のラウドネスのメーターで見る (design-guide §7・§7.1)

### 字幕を焼き付ける (`src/edit/mod.rs` の「字幕を焼く」・`src/edit/legibility.rs`)
- **YouTube の字幕 (CC) は使わない** (持ち主、2026-11-22)。字幕は 1 枚ずつ透明な PNG に描き、一番上のトラック (V5) に置く。Resolve で字幕の設定をしなくても、書き出すだけで映像に入る
- 描き方は `out/png/subtitle.png` と同じ `svg::subtitle` (`tokens.json` の `subtitle`): BIZ UDPGothic Regular 48px・中央揃え・塊の下の端 y = 936・13 字 × 2 行。**2026-11-23 から行ごとに半透明の角丸の板** (`subtitle.plate`。暗い場面の地を 75%・字は地の色・薄い影。持ち主「字幕の文字には、枠か背景つけて」)。太い縁取りは使わない。板があるときは、下の「写真を暗くする」は 25% に弱め、「字の色を選ぶ」は使わない (`subtitle.plate.enabled = false` で前の形に戻る)
- **写真の上は、写真を暗くして字を載せる** (design-guide §2 の「写真を暗くして字を載せる」): 字幕が載る区間の写真は、地を暗い場面の色 (`darkScene` #1C1F27) にし、写真の上に同じ色を `color.opacity.photoDim` (55%) 重ねた `pictures/photo-*-dim.png` を V2 に置く。字は暗い場面の字の色 (地の色 #F0EDE0) にそろえる。字幕が載らない区間は暗くしない元の `photo-*.png`
- **白い書類の写真は暗くしない**。決め方: 写真の点 (余白の透明な所を除く) のうち、明るく (相対輝度 0.5 以上) 色の薄い (RGB の幅が 0.15 より小さい) 点が **50% 以上**なら書類とみる (`pictures::paper_ratio`)。暗くすると書類 (白い紙) に見えなくなり意味が変わるため。書類の上の字幕は、前と同じく下の絵の点ごとに字の色を選ぶ。どの写真をどちらにしたかは `readings.md` の「写真を暗くして字を載せる」に出る (01 の車検証 73% → 書類。ほかの車の写真は 3〜9% → 暗くした)
- 写真以外 (部品・仮の PNG・背景) の上の字の色は 2 つから選ぶ: ふつうは `text` (#2A2E36)、下が暗い所は地の色。**どちらにするかは、背景 + その時刻の V2 の絵を重ねて描き、字の点ごとにコントラスト比を測って決める** (3:1 に届かない点の少ない方)。1 枚の途中で V2 の絵が替わり、色も替わるときは、替わる所で PNG を分ける (0.5 秒より短い切れ端は、読めなくならない限り隣の色に寄せる)
- どちらの色でも字の 10% 以上が 3:1 に届かない字幕は、`readings.md` の「字幕」に**読みにくい字幕**として出る (2026-11-22 に写真を暗くしてから、01・02 とも 0 件)
- 出と消えは `motion.duration.instant` (0.1 秒) のフェード。FCPXML の不透明度 (`adjust-blend` の `amount`) のキーフレームで書いた (Resolve が静止画で読むかは確かめていない。読まなければフェードなしで出る)

### 書き出すもの (`<作品>/build/NN/`)
| ファイル | 中身 |
|---|---|
| `timeline.fcpxml` | タイムライン (FCPXML 1.11)。V1 背景・V2 絵・V3 章のカード・V4 右下のクレジット・**V5 字幕 (焼き付け)**・A1 ずんだもん・A2 BGM (`music/bgm.wav`。コードで作り、声の下で下げてある) |
| `NN.mp4` | `./run.sh render NN` のときだけ。Resolve を通さずに書いた動画 (下の「MP4 を直接書く」) |
| `subtitles/sub-NNN.png` | **焼き付ける字幕**。1 枚 = 1920×1080 の透明な PNG。V5 に字幕の時刻どおりに置いてある。下が暗い所の字は `sub-NNN-dark.png` |
| `subtitles.srt` | 字幕 (読み上げの全文。焼き付けたものと同じ枚と時刻) の控え。**Resolve には読み込まない** (焼き付けた PNG があるので、読み込むと 2 重になる) |
| `voice/sNN-MM.wav` | 1 文 1 本 (48kHz・モノラル)。NN は場面、MM は文の順。**大きさをそろえたもの** |
| `voice/raw/` | VOICEVOX が出したままの WAV と `manifest.json` (使い直し用。タイムラインには入れない) |
| `pictures/` | 背景・仮の PNG・写真の PNG (`photo-*-dim.png` は暗くしたもの)・部品の写し・章のカード・クレジット |
| `readings.md` | **読みの一覧**: 場面の長さと見積もりの差・外した【要確認】・読みの置き換え・間の置き場所・字幕の注意・写真を暗くしたか・絵の割り当て・無音の具合・全文の読み (VOICEVOX の仮名) |
| `script.json` | 台本を読んだ結果 (場面ごとの読み上げ・字幕・間・章・時刻) |
| `credit.txt` | 概要欄のクレジット (台本の文のまま) |

### Resolve での読み込み (持ち主が行う)
1. Resolve で新しいプロジェクトを作り、**File → Project Settings → Master Settings** で Timeline resolution を 1920×1080、Timeline frame rate を **60** (`readings.md` の頭に書いた fps) にする。fps はクリップを入れた後は変えられないので、**読み込む前に**選ぶ。Playback frame rate も 60 にそろえる
2. **File → Import → Timeline…** (Ctrl+Shift+I) で `<作品>\build\01\timeline.fcpxml` を選ぶ
3. 出てくる窓で「Automatically import source clips into media pool」に印を付けたまま OK。素材は FCPXML の中に `file:///D:/…/<作品>/build/01/...` の絶対パス (run.sh が渡す HOST_WORK)で書いてある
   - 素材が赤 (オフライン) になったら: メディアプールで全部選んで右クリック → **Relink Selected Clips** → `build\01\` を選ぶ
   - build を別の場所に移したら `edit` を流し直す (パスはそのときの場所で書く)
4. 字幕は V5 に PNG で入っている (焼き付け)。**`subtitles.srt` は読み込まない** (読み込むと 2 重になる)。字幕は読み上げの全文なので、直すときは台本のナレーションの列を直して `edit` を流し直す
5. A2 は edit がコードで作った BGM (`music/bgm.wav`。ダッキング済み)。別の曲にするなら差し替える
6. YouTube に上げる書き出し (Deliver): 1920×1080・60fps・H.264 High・12 Mbps 以上・AAC-LC 48kHz ステレオ 384 kbps・Rec.709 (`design-guide.md` §7.1)。Video の設定の下の **Subtitle Settings の「Export Subtitle」(字幕を書き出し) には印を付けない** (字幕は映像に焼き付けてある)。V5 のトラックが有効 (目のしるしが付いている) ことを確かめる

## MP4 を直接書く (`./run.sh render`)
Resolve を通さずに、`edit` と同じタイムライン (`src/edit/timeline.rs`。FCPXML と同じデータ) から `<作品>/build/NN/NN.mp4` を書く。

```sh
./run.sh render 01                    # edit 01 を流してから、01.mp4 を書く
./run.sh render 02 --from 60 --to 90  # 一部だけ (02-part.mp4)。見た目を確かめるとき
./run.sh stills 01 --at 1.5,30,62.4 --small --tag sub   # MP4 を書かずに、その時刻の静止画を build/01/stills/ に (--small = 1/3 に縮めた絵も。--small 0 で切る。2026-11-28)
./run.sh stills 01 --every 0.5 --from 0 --to 12 --tag digest  # 0.5 秒ごと
./run.sh flicker 01                   # 書き出した 01.mp4 をコマごとに調べ、一瞬出て消えた所を build/01/flicker.md と flicker/ に (2026-11-28。窓の長さの fps は --fps、無ければ MP4 の fps)
```

- 1 コマずつ、V1 → V5 を重ねる (resvg の tiny-skia)。字幕のフェードは FCPXML と同じ 0.1 秒の直線。動きのある部品は、タイムラインの `Still::motion` (クリップの頭からの秒 → そのコマの SVG) を resvg で描く口がある (今はまだどの部品も動かない)
- 重ねるものと不透明度が前のコマと同じなら描き直さない。描くコマは CPU の数のスレッドで並べて描く
- 生の画素を ffmpeg にパイプで渡し、design-guide §7.1 (YouTube の推奨) で書く: H.264 High・B フレーム 2・クローズド GOP 30・可変ビットレート 12 Mbps (上限 16)・4:2:0・BT.709・AAC-LC 48kHz ステレオ 384 kbps・ファスト スタート
- 音は A1 (声) と A2 (BGM。コードで作った `music/bgm.wav`) を混ぜる。スマッシュカットの前後 2 秒の音と、0.1 秒前・後の静止画を `check/` に書く
- 速さと大きさの目安 (2026-11-22、12 コアの wslc・話速 1.15): 02 (5:19) は edit を含めて 4 分 52 秒・507 MB、01 (13:16) は 12 分・1.26 GB (平均 12.7 Mbps)。時間のほとんどは x264
- `edit` は `NN.mp4` を消さない (前は build の直下のファイルを全部消していた)。台本を直したら `render` し直す
- **チラつきの検査 (2026-11-28、持ち主「アニメーションが一瞬表示された後に消えるカットが何回かある、バグ？」。`src/flicker.rs`)**: 全部を書いた render のあと、書いた MP4 を ffmpeg で 1 コマずつ 192×108 の白黒に縮めて受け取り、字幕の帯 (下の 30%) を除いて比べる。「出る前のコマ」と「消えたあとのコマ」がほぼ同じ (違う画素 4 以下) なのに、間のコマがどれも前と違う (10 以上)、という `motion.anim.flashMaxSec` (0.75 秒) より短い区間を `build/NN/flicker.md` (時刻・長さ・箱・その時に出ていた絵の名前) と `flicker/NNN-a/b/c.png` (前・中・後) に出す。フェードで出て消える動きや写真の上の札も拾うので、時刻ごとに目で見て、道具のバグ・reveal の設定・意図した動きに分ける
  - 見つかった原因 (2026-11-28、01 の前の MP4 で 16 か所・02 で 2 か所): ① **道具のバグ** (render): 入りのつなぎ (slide・wipe) の付いた止まった絵で、つなぎが終わったあと `place` に 0 コマ目を渡していたので、つなぎの頭 (画面の外) をもう一度当て、絵がそのカットの終わりまで消えていた (カットの頭で絵が出て 0.5 秒ほどで消え、次の動きの絵でまた出る)。つなぎの外は -1 を渡してつなぎを当てないように直した。② **道具のバグ** (edit): 区間 (カット) の後で言う文の reveal の行を、その区間では「図と一緒に出す」にしていた (後で出す要素が前のカットで一瞬出る)。③ **reveal の設定**: 01 の場面 9b の「400 ×」(切り上げた値) が 0.7 秒で消えていた → 1 つ前の文の「刻み」で出すようにした

### GPU (Radeon RX 5700 XT) で速くするか — 2026-11-23 に調べて、**入れない**
持ち主「動画生成に使えるなら、AMD のグラボを使っていいよ」。wslc のコンテナの中で試した (ホストには何も入れない)。

| 道 | 結果 |
|---|---|
| AMF (AMD の Windows のエンコーダー) | Windows のドライバーの道で、Linux のコンテナからは使えない。使うなら Windows の ffmpeg をホストに入れることになり、決まりに合わない |
| ffmpeg の d3d12va (D3D12 の映像のエンコード) | ffmpeg の d3d12va は Windows でしか組めない。コンテナの Linux の ffmpeg には無い |
| Vulkan の映像のエンコード | `--gpus all` でも Vulkan の装置は llvmpipe (CPU) だけ。WSL に AMD の Vulkan のドライバーは無い |
| **VAAPI (Mesa の d3d12 ドライバー → WSL の D3D12 → GPU)** | `wslc run --gpus all` で `/dev/dxg` と `/dev/dri/renderD128` が見え、`LIBVA_DRIVER_NAME=d3d12 GALLIUM_DRIVER=d3d12 MESA_D3D12_DEFAULT_ADAPTER_NAME=AMD LD_LIBRARY_PATH=/usr/lib/wsl/lib` で vainfo に H.264 High・HEVC の EncSlice が出る。Debian 13 の Mesa 25.0.7 では `h264_vaapi` が**どの設定でも落ちた** (Segmentation fault)。Debian sid の Mesa 26.2.6 + ffmpeg 9.0.2 なら動いた |
| 今の道具の ffmpeg (mwader/static-ffmpeg 9.1) | 静的に組んであり、ハードウェアの道 (`-hwaccels`) が 1 つも無い |

動いた VAAPI と x264 の比べ (01 の冒頭 20 秒・1080p60・12 Mbps VBR・上限 16 Mbps・GOP 30):

| | 時間 | B フレーム | SSIM | PSNR |
|---|---|---|---|---|
| x264 (今の設定・preset medium) | 7.5 秒 | 2 | 0.9994 | 59.2 dB |
| VAAPI (d3d12・Mesa 26.2.6) | 4.0 秒 | **0** (`-bf 2` を付けても付かない) | 0.9955 | 50.9 dB |

- エンコードだけなら約 1.9 倍速い。ただし B フレームが付かず (YouTube の推奨 §7.1 は B フレーム 2)、同じビットレートで画質が下がる (PSNR で 8 dB)
- 描く所 (resvg・tiny-skia) は CPU だけで、GPU の描く道を持たない。GPU で速くなるのはエンコードだけ。x264 は 01 の 1 本 (13:30) で約 5 分 (20 秒あたり 7.5 秒から)、render の全体は約 12 分なので、GPU にしても縮むのは 2〜3 分
- 入れるには、実行のイメージを distroless から Debian sid (不安定版) の Mesa・libva・ffmpeg に替え、`--gpus all` で動かすことになる。イメージが大きくなり、sid の版の動きで壊れやすい
- 結論: 縮む時間に対して、画質 (B フレーム・PSNR) と手間 (sid のイメージ) が見合わないので入れない。Debian の安定版の Mesa が 26 になったら、もう一度測る

## 確かめていないこと
- `./run.sh edit` の FCPXML は **Resolve で読み込んで確かめていない** (XML として正しいこと・素材のパスが実在することだけ確かめた)。静止画は `<video>`、声は `<asset-clip>` の lane で重ねている。トラックの並びや静止画の長さがずれたら知らせてほしい
- 字幕の PNG のフェード (不透明度のキーフレーム) を Resolve が読むかは確かめていない。読まなければ、字幕はフェードなしで出て消える (0.1 秒のフェードなので見た目の差は小さい)
- 字幕の字の色は、仮の絵の上で決めている。部品や写真を差し替えたら `edit` を流し直す (色が下の絵で決まり直る)
- `render` の MP4 は YouTube に上げて確かめていない
- `design-guide.md` §13。特に、.setting / .drfx は **Resolve で開いて確かめていない** (無料版・Studio とも)。最初に 1 つずつ置いて、SVG の見本 (`out/png/`) と重ね、大きさと位置がずれたら `tokens.json` の `fusion.textSizeFactor` などを直して build し直す。
