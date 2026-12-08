# kamishibai

YouTube の動画 (ずんだもんと四国めたんの掛け合い・ベクターの絵) を台本から作る道具。台本 (Markdown) から声 (VOICEVOX)・字幕・絵を作り、Resolve のタイムライン (FCPXML) か MP4 に書き出す。

道具と作品 (1 つのシリーズ) は分けて置く。作品のフォルダはどこに置いてもよく、`KAMISHIBAI_WORK` で渡す。

```
design/      道具 (Rust の 1 本。wslc のコンテナで動かす)。入口は design/README.md
  tokens.json        色・字体・動き・声などの値 (作品の tokens.json で上書きできる)
  design-guide.md    見た目の決まり
  run.sh             入口 (build・edit・render・check など)
examples/hello/  見本の作品 (1 回・写真なし)。新しい作品はこれを写して始める
<作品>/      work.toml・tokens.json・parts/*.toml (部品)・NN/script.md (台本)・photos/・out/・build/NN/
```

```sh
cd design
export KAMISHIBAI_WORK=../examples/hello   # 作品のフォルダ (根の下の名前・相対・D:\… や /c/… の絶対)
./run.sh build      # 部品・見本・Fusion のテンプレートを <作品>/out/ に
./run.sh edit 01    # 台本から声・字幕・FCPXML を <作品>/build/01/ に
./run.sh render 01  # MP4 も書く
./run.sh voicevox-down
```

作品の並びと work.toml・部品の書き方は design/README.md の「作品の作り方」。

ホストには何も入れない (Rust・ffmpeg・VOICEVOX はコンテナ)。書き出し (`out/`・`build/`)・字体・写真と書類 (`photos/`・`private/`。個人の情報) は git に入れない (`.gitignore`)。
