#!/usr/bin/env bash
# M3 导出随包依赖获取（scripts/export-pins.json 为唯一版本真相）。
#
# deps/ 是随包物（gitignore）：Pandoc 二进制 + OFL 字体。本脚本幂等：
# 已就位且 SHA 合规则跳过；网络受阻自动走镜像前缀重试。
# 用法：bash scripts/fetch-export-deps.sh [--force]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PINS="$ROOT/scripts/export-pins.json"
FORCE="${1:-}"

get() { # get <url> <dest>
  local url="$1" dest="$2" mirror
  if [ -f "$dest" ]; then return 0; fi
  for mirror in "" "https://ghfast.top/"; do
    echo "  ↓ ${mirror:-官方}${url#https://github.com/}"
    if curl -fSL --retry 2 --max-time 600 -o "$dest" "${mirror}${url}"; then
      return 0
    fi
  done
  echo "下载失败：$url" >&2
  return 1
}

verify() { # verify <file> <sha256>
  local got
  got="$(shasum -a 256 "$1" | awk '{print $1}')"
  if [ "$got" != "$2" ]; then
    echo "SHA 不符：$1（期望 $2，实际 $got）" >&2
    rm -f "$1"
    return 1
  fi
}

json() { "${MIMO_PYTHON:-python3}" -c "
import json,sys
d=json.load(open('$PINS'))
print(eval('d'+sys.argv[1]))
" "$1"; }

PANDOC_VER="$(json "['pandoc']['version']")"
PANDOC_URL="$(json "['pandoc']['url']")"
PANDOC_SHA="$(json "['pandoc']['sha256']")"
PANDOC_EXE="$ROOT/$(json "['pandoc']['exe']")"
FONT_URL="$(json "['fonts']['NotoSansCJKsc-Regular.otf']['url']")"
FONT_SHA="$(json "['fonts']['NotoSansCJKsc-Regular.otf']['sha256']")"

if [ -n "$FORCE" ]; then
  rm -rf "$ROOT/deps/pandoc" "$ROOT/deps/fonts" "$ROOT/deps/.cache"
fi
mkdir -p "$ROOT/deps/.cache" "$ROOT/deps/pandoc" "$ROOT/deps/fonts"

if [ -x "$PANDOC_EXE" ] && "$PANDOC_EXE" --version | head -1 | grep -q "pandoc $PANDOC_VER"; then
  echo "pandoc $PANDOC_VER 已就位"
else
  echo "获取 pandoc $PANDOC_VER …"
  get "$PANDOC_URL" "$ROOT/deps/.cache/pandoc.zip"
  verify "$ROOT/deps/.cache/pandoc.zip" "$PANDOC_SHA"
  rm -rf "$ROOT/deps/pandoc"
  mkdir -p "$ROOT/deps/pandoc"
  unzip -q "$ROOT/deps/.cache/pandoc.zip" -d "$ROOT/deps/pandoc"
  "$PANDOC_EXE" --version | head -1
fi

FONT="$ROOT/deps/fonts/NotoSansCJKsc-Regular.otf"
if [ -f "$FONT" ] && [ "$(shasum -a 256 "$FONT" | awk '{print $1}')" = "$FONT_SHA" ]; then
  echo "字体已就位"
else
  echo "获取字体 …"
  get "$FONT_URL" "$ROOT/deps/.cache/NotoSansCJKsc-Regular.otf"
  verify "$ROOT/deps/.cache/NotoSansCJKsc-Regular.otf" "$FONT_SHA"
  mv "$ROOT/deps/.cache/NotoSansCJKsc-Regular.otf" "$FONT"
fi

echo "导出依赖就绪（deps/，gitignore；版本真相 = scripts/export-pins.json）"
