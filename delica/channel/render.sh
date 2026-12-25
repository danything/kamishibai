#!/usr/bin/env bash
# channel/ の SVG を PNG にする。ホストには何も入れず、wslc の rust のコンテナで resvg の CLI を動かす。
# resvg は名前付きボリューム kamishibai-channel-resvg に入れてある (無いか版が違えば組む)。版は道具の design/Cargo.toml の resvg と同じ。字体は design/fonts の BIZ UDPGothic だけ。
# 使い方 (Git Bash): ./render.sh
set -euo pipefail
export MSYS_NO_PATHCONV=1
HERE="$(cd "$(dirname "$0")" && pwd -W 2>/dev/null || pwd)"
FONTS="$(cd "$(dirname "$0")/../../design/fonts" && pwd -W 2>/dev/null || pwd)"
IMAGE="rust:$(sed -n 's/^channel = "\(.*\)"/\1/p' "$(dirname "$0")/../../design/rust-toolchain.toml")-trixie"
RESVG="$(grep -o '^resvg = { version = "[0-9.]*"' "$(dirname "$0")/../../design/Cargo.toml" | grep -o '[0-9][0-9.]*')"
wslc run --rm -i \
  -v "${HERE}:/c" -v "${FONTS}:/fonts:ro" \
  -v kamishibai-cargo:/usr/local/cargo/registry \
  -v kamishibai-channel-resvg:/out \
  -e RESVG="$RESVG" \
  -w /c "$IMAGE" bash -euo pipefail -c '
  /out/bin/resvg --version 2>/dev/null | grep -qw "$RESVG" || cargo install resvg --version "$RESVG" --locked --force --root /out
  R="/out/bin/resvg --skip-system-fonts --use-font-file /fonts/BIZUDPGothic-Regular.ttf --use-font-file /fonts/BIZUDPGothic-Bold.ttf"
  $R profile.svg profile.png
  $R watermark.svg watermark.png
  $R banner.svg banner.png
  $R --resources-dir /c banner-check.svg banner-check.png
  /out/bin/resvg --version
'
ls -l "$(dirname "$0")"/*.png
