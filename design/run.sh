#!/usr/bin/env bash
# design/ を wslc のコンテナで動かす。ホストには何も入れない (Rust も ffmpeg もコンテナの中)。
# 使い方 (Git Bash)。<作品> は KAMISHIBAI_WORK (既定 delica):
#   ./run.sh build [--palette plywood] [--fps 60]   部品・見本・Fusion のテンプレートを out/ に
#   ./run.sh edit 01 | 02                          台本から声・字幕・FCPXML を ../<作品>/build/<番号>/ に (VOICEVOX は自動で起こす)
#   ./run.sh render 01 | 02                        edit と同じものを作り、MP4 (../<作品>/build/<番号>/<番号>.mp4) も書く
#   ./run.sh stills 01 --at 1.5,30 --small 1        edit と同じものを作り、決めた時刻の静止画を ../<作品>/build/<番号>/stills/ に (1/3 の絵も)
#   ./run.sh flicker 01                            書き出した MP4 をコマごとに調べ、一瞬出て消えた所を flicker.md に
#   ./run.sh voice [lines.txt] | voice --speeds 1.0,1.1,1.2,1.3   声の聞き比べ (out/voice/)
#   ./run.sh fonts | derive-colors
#   ./run.sh check                                 cargo fmt --check・cargo clippy・cargo test (rust のイメージで)
#   ./run.sh shell                                 rust のイメージの中に入る (cargo を手で動かすとき)
#   ./run.sh upload auth | upload 01 | upload check 01 | upload update 01 | upload meta 01 | upload delete <ID> [--yes]   YouTube に非公開で上げる・非公開の古い版を消す (秘密は ~/.secrets/youtube)
#   ./run.sh voicevox-up | voicevox-down
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd -W 2>/dev/null || pwd)"
ROOT="$(cd "$(dirname "$0")/.." && pwd -W 2>/dev/null || pwd)"   # リポジトリの根 (作品のフォルダはここの下)
# 作品のフォルダ (台本 NN-*-script.md・写真 storyboard-photos/・書き出し build/)。リポジトリの根からの相対
WORK="${KAMISHIBAI_WORK:-delica}"
# 写真 (個人の情報。git に入れない)。既定は <作品>/storyboard-photos。別の場所なら PHOTOS=C:/… で渡す
PHOTOS="${PHOTOS:-$(cd "$HERE/../$WORK/storyboard-photos" 2>/dev/null && (pwd -W 2>/dev/null || pwd) || echo "")}"
# 版を上げたら、ここと Dockerfile の ARG と rust-toolchain.toml をそろえる
RUST_VERSION="1.100.1"
FFMPEG_VERSION="9.1"
RUST_IMAGE="rust:${RUST_VERSION}-trixie"
VOICEVOX_IMAGE="voicevox/voicevox_engine:cpu-0.26.2"
VOICEVOX_NAME="kamishibai-voicevox"
# Git Bash がパスを書き換えないように
export MSYS_NO_PATHCONV=1

# 道具のイメージの名前: 版 + 中身 (Rust のソース・Cargo・Dockerfile) の hash。中身が変わったら作り直す
src_hash() {
  (cd "$(dirname "$0")" && cat Cargo.toml Cargo.lock rust-toolchain.toml Dockerfile $(find src -name '*.rs' | sort)) | sha256sum | cut -c1-12
}
IMAGE="kamishibai:rust${RUST_VERSION}-ffmpeg${FFMPEG_VERSION}-$(src_hash)"

ensure_image() {
  wslc image inspect "$IMAGE" >/dev/null 2>&1 && return
  echo "イメージを作る: $IMAGE" >&2
  wslc build -t "$IMAGE" --build-arg "RUST=${RUST_VERSION}" --build-arg "FFMPEG=${FFMPEG_VERSION}" "$HERE" >&2
  # 古い中身のイメージは消す (wslc の image ls は --format に表と JSON しか無いので、表の 1・2 列目を読む)
  for old in $(wslc image ls 2>/dev/null | awk '$1 == "kamishibai" { print $1 ":" $2 }' | grep -vx "$IMAGE"); do
    wslc image rm "$old" >/dev/null 2>&1 || true
  done
}

# リポジトリの根を /y に置き、design/ を作業の場所にする (../<作品> を読めるように)
run() {
  wslc run --rm -i \
    -v "${ROOT}:/y" \
    ${PHOTOS:+-v "${PHOTOS}:/photos:ro"} \
    -w /y/design \
    -e HOST_ROOT="${ROOT}" -e KAMISHIBAI_WORK="../${WORK}" \
    ${VOICEVOX_URL:+-e VOICEVOX_URL=$VOICEVOX_URL} \
    ${DUMP_QUERY:+-e DUMP_QUERY=$DUMP_QUERY} \
    ${DIGEST_BGM:+-e DIGEST_BGM=$DIGEST_BGM} \
    ${NO_CHAPTER_WRITE:+-e NO_CHAPTER_WRITE=$NO_CHAPTER_WRITE} \
    "$IMAGE" "$@"
}

# rust のイメージで cargo を動かす (取った crate と target は名前付きボリューム。ソースの木には置かない)
rust() {
  wslc run --rm -i \
    -v "${HERE}:/w" \
    -v kamishibai-cargo:/usr/local/cargo/registry \
    -v kamishibai-target:/target \
    -e CARGO_TARGET_DIR=/target \
    -w /w \
    "$RUST_IMAGE" "$@"
}

# VOICEVOX ENGINE を別のコンテナで起こし、その IP を VOICEVOX_URL にする (--network host は使えない)
voicevox_up() {
  if ! wslc ps 2>/dev/null | grep -q " ${VOICEVOX_NAME}\$"; then
    wslc rm -f "$VOICEVOX_NAME" >/dev/null 2>&1 || true
    wslc run -d --name "$VOICEVOX_NAME" "$VOICEVOX_IMAGE" >/dev/null
  fi
  local ip
  ip="$(wslc inspect "$VOICEVOX_NAME" | grep -o '"IPAddress": *"[0-9.]*"' | grep -o '[0-9.]\{7,\}' | head -1)"
  [ -n "$ip" ] || { echo "VOICEVOX の IP が取れない" >&2; exit 1; }
  export VOICEVOX_URL="http://${ip}:50021"
  echo "VOICEVOX: $VOICEVOX_URL ($VOICEVOX_IMAGE)" >&2
}

cmd="${1:-build}"; shift || true
case "$cmd" in
  build|fonts|derive-colors) ensure_image; run "$cmd" "$@" ;;
  edit|render|stills)
    [ -n "$PHOTOS" ] || echo "注意: ../${WORK}/storyboard-photos が無い (PHOTOS も渡していない)。写真は仮の絵になる" >&2
    ensure_image
    [ -n "${VOICEVOX_URL:-}" ] || voicevox_up
    run "$cmd" "$@" ;;
  voice)
    ensure_image
    [ -n "${VOICEVOX_URL:-}" ] || voicevox_up
    run voice "$@" ;;
  upload)
    # 秘密 (クライアントの JSON・トークン) はリポジトリの外の ~/.secrets/youtube。許可の受け口は 127.0.0.1 にだけ出す
    SECRETS="${YOUTUBE_SECRETS:-$(cd ~/.secrets/youtube 2>/dev/null && (pwd -W 2>/dev/null || pwd) || echo "")}"
    [ -n "$SECRETS" ] || { echo "~/.secrets/youtube が無い" >&2; exit 1; }
    PORT="${YOUTUBE_OAUTH_PORT:-8765}"
    ensure_image
    wslc run --rm -i \
      -v "${ROOT}:/y" -v "${SECRETS}:/secrets" \
      -p "127.0.0.1:${PORT}:${PORT}" \
      -e YOUTUBE_SECRETS=/secrets -e YOUTUBE_OAUTH_PORT="${PORT}" -e KAMISHIBAI_WORK="../${WORK}" \
      -w /y/design "$IMAGE" upload "$@" ;;
  flicker) ensure_image; run flicker "$@" ;;
  image)   ensure_image; echo "$IMAGE" ;;
  check)   rust sh -c "cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked --release" ;;
  shell)   rust bash "$@" ;;
  voicevox-up)   voicevox_up; echo "$VOICEVOX_URL" ;;
  voicevox-down) wslc rm -f "$VOICEVOX_NAME" ;;
  *) echo "unknown: $cmd" >&2; exit 2 ;;
esac
