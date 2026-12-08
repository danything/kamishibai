# kamishibai

YouTube の車の動画 (ずんだもんと四国めたんの掛け合い・ベクターの絵) を台本から作る道具。台本 (Markdown) から声 (VOICEVOX)・字幕・絵を作り、Resolve のタイムライン (FCPXML) か MP4 に書き出す。

```
design/      道具 (Rust の 1 本。wslc のコンテナで動かす)。入口は design/README.md
  tokens.json        色・字体・動き・声などの値
  design-guide.md    見た目の決まり
  run.sh             入口 (build・edit・render・check など)
delica/      回ごとの台本とコンテ (01 1 ナンバー・02 ベッド)。書き出しは delica/build/<番号>/
references.md  参考にしたチャンネルと型
```

```sh
cd design
./run.sh build      # 部品・見本・Fusion のテンプレートを design/out/ に
./run.sh edit 01    # 台本から声・字幕・FCPXML を delica/build/01/ に
./run.sh render 01  # MP4 も書く
```

作品 (1 シリーズ) は根の下の 1 フォルダに `NN-<名前>-script.md`・`storyboard-photos/`・`build/NN/` の並びで置き、`KAMISHIBAI_WORK=<フォルダ名>` で選ぶ (既定は `delica`)。詳しくは design/README.md の「作品の置き方」。

ホストには何も入れない (Rust・ffmpeg・VOICEVOX はコンテナ)。書き出し・字体・写真と書類 (個人の情報) は git に入れない (`.gitignore`)。
