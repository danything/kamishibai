#!/usr/bin/env bash
# channel/ の SVG を PNG にする。ホストには何も入れず、wslc の rust のコンテナで resvg の CLI を動かす。
# resvg は名前付きボリューム kamishibai-channel-resvg に入れてある (無ければ組む)。字体は ../fonts の BIZ UDPGothic だけ。
# 使い方 (Git Bash): ./render.sh
set -euo pipefail
export MSYS_NO_PATHCONV=1
HERE="$(cd "$(dirname "$0")" && pwd -W 2>/dev/null || pwd)"
FONTS="$(cd "$(dirname "$0")/../fonts" && pwd -W 2>/dev/null || pwd)"
IMAGE="rust:1.100.0-trixie"
wslc run --rm -i \
  -v "${HERE}:/c" -v "${FONTS}:/fonts:ro" \
  -v kamishibai-cargo:/usr/local/cargo/registry \
  -v kamishibai-channel-resvg:/out \
  -w /c "$IMAGE" bash -euo pipefail -c '
  [ -x /out/bin/resvg ] || cargo install resvg --locked --root /out
  R="/out/bin/resvg --skip-system-fonts --use-font-file /fonts/BIZUDPGothic-Regular.ttf --use-font-file /fonts/BIZUDPGothic-Bold.ttf"
  $R profile.svg profile.png
  $R watermark.svg watermark.png
  $R banner.svg banner.png
  $R --resources-dir /c banner-check.svg banner-check.png
  /out/bin/resvg --version
'
ls -l "$(dirname "$0")"/*.png
