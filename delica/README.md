# delica — デリカ D:5 の動画 (作品)

kamishibai の作品のフォルダ (並びは `design/README.md` の「作品の作り方」)。01 は 3 人乗りの 1 ナンバー、02 は荷室のベッド。

```sh
cd design
KAMISHIBAI_WORK=../delica ./run.sh build     # 部品 → delica/out/
KAMISHIBAI_WORK=../delica ./run.sh edit 01   # 01/script.md → delica/build/01/
```

```
work.toml            絵の当て方 (台本の「絵 N」・場面 → 部品)・色の候補の見本の枠
tokens.json          道具の tokens.json に重ねる値 (関西のアクセント・ルビの言葉・回ごとの BGM・話速の決まり・紙の音の絵)
readings.toml        この作品で足した読み (固有名詞・この文脈でだけ正しい読み) と見つけた所のメモ
notes.md             道具の文書から移した、この作品に固有の例と記録
parts/               部品の一覧。00-catalog は回をまたぐ部品、01-〜05- は 01 の動きの計画の場面ごと、06-gags は 01 の大きい一枚、07-v02 は 02
NN/                  回ごと: script.md・reveal.toml と reveal/ (図に要素を足す決まり)・motion.md (動きの計画)・kansai.tsv (アクセントの型)・コンテ
channel/             チャンネルのアイコン・バナー・透かし (render.sh で PNG に)
references.md        参考にしたチャンネルと型
photo-findings.md    写真から読んだこと
photos/              写真 (git に入れない)
private/doc-pile/    書類の写真の元 (git に入れない。photos/doc-pile.jpg の元)
```

- 写真 `photos/` は、メタデータを消したコピー。2026-11-27 に、Desktop のフォルダが無くなったので、build に残っていた加工済みの 1920×1080 の PNG から JPEG に戻して作った。01-hoan・01-todoke・163248-door-zoom など、使っていなかった写真は入っていない
- parts/ の svg の部品は、2026-12-08 に道具の Rust のコード (`src/mparts/`・`src/svg.rs` の車の絵) から書き出したもの。色は `#{役の名前}` なので palette を替えても描ける。直すときは SVG を直に直す (形を大きく変えるなら kind = "items" の kit で描き直す)
