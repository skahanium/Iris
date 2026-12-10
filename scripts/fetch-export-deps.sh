#!/usr/bin/env bash
# M3 导出随包依赖获取（scripts/export-pins.json 为唯一版本真相）。
#
# deps/ 是随包物（gitignore）：Pandoc 二进制 + OFL 字体。本脚本幂等：
#   - 已就位必须同时满足：完整性标记（zip sha256 + 解包后 exe sha256）相符、
#     exe 首行精确等于 `pandoc <pin 版本>`；任一不符即重取（不认「看起来在」）；
#   - 下载一律先落临时名再原子改名，半截文件不会冒充已就位；
#   - 网络受阻自动走镜像前缀重试。
# 用法：bash scripts/fetch-export-deps.sh [--force | --check | --help]
#   --force  丢弃 deps/pandoc、deps/fonts、deps/.cache 后重取
#   --check  只校验已就位状态（不联网）；缺失或校验失败 exit 1
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PINS="$ROOT/scripts/export-pins.json"
PY="${MIMO_PYTHON:-python3}"

usage() {
  cat <<'EOF'
用法：bash scripts/fetch-export-deps.sh [--force | --check | --help]
  --force  丢弃 deps/pandoc、deps/fonts、deps/.cache 后重取
  --check  只校验已就位状态（不联网）；缺失或校验失败 exit 1
  --help   显示本帮助
版本真相：scripts/export-pins.json（Pandoc 版本/URL/SHA、字体 URL/SHA）
EOF
}

MODE="install"
case "${1:-}" in
  "") ;;
  --force) MODE="force" ;;
  --check) MODE="check" ;;
  -h | --help)
    usage
    exit 0
    ;;
  *)
    echo "未知参数：$1" >&2
    usage >&2
    exit 2
    ;;
esac

# json <以 / 分隔的键路径>：直接键访问，不 eval、不把路径内插进源码。
json() {
  "$PY" - "$PINS" "$1" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    node = json.load(fh)
for key in sys.argv[2].split("/"):
    node = node[key]
print(node)
PY
}

sha256_of() { shasum -a 256 "$1" | awk '{print $1}'; }

# verify <文件> <期望 sha256>：不符则删除该文件并返回 1（不留可疑产物）。
verify() {
  local got
  got="$(sha256_of "$1")"
  if [ "$got" != "$2" ]; then
    echo "SHA 不符：$1（期望 $2，实际 ${got}）" >&2
    rm -f "$1"
    return 1
  fi
}

# download <url> <目标>：临时名 + 原子改名。
download() {
  local url="$1" dest="$2" tmp mirror
  tmp="$dest.part.$$"
  rm -f "$tmp"
  for mirror in "" "https://ghfast.top/"; do
    echo "  ↓ ${mirror:-官方}${url#https://github.com/}"
    if curl -fSL --retry 2 --max-time 600 -o "$tmp" "${mirror}${url}"; then
      mv -f "$tmp" "$dest"
      return 0
    fi
    rm -f "$tmp"
  done
  echo "下载失败：$url" >&2
  return 1
}

# ensure_cached <url> <缓存文件> <sha256>：缓存存在且 SHA 相符则复用，否则重下。
ensure_cached() {
  local url="$1" cache="$2" sha="$3"
  if [ -f "$cache" ] && [ "$(sha256_of "$cache")" = "$sha" ]; then
    echo "  复用缓存：$cache"
    return 0
  fi
  rm -f "$cache"
  download "$url" "$cache"
  verify "$cache" "$sha"
}

PANDOC_VER="$(json pandoc/version)"
PANDOC_URL="$(json pandoc/url)"
PANDOC_SHA="$(json pandoc/sha256)"
PANDOC_EXE_REL="$(json pandoc/exe)"
PANDOC_EXE="$ROOT/$PANDOC_EXE_REL"
# v0.11.0：fonts 从 export-pins.json 的 fonts 键遍历（支持多字体）
MARK="$ROOT/deps/pandoc/.iris-integrity"

# 遍历 fonts 键名（顶层 JSON 对象的键）
FONTS_JSON="$(json fonts)"
FONT_KEYS="$(printf '%s' "$FONTS_JSON" | python3 -c "import sys,json; print('\n'.join(json.load(sys.stdin).keys()))" 2>/dev/null || true)"

# 已就位判定：完整性标记 + exe SHA + 首行精确版本，三者全中才算就位。
pandoc_ready() {
  [ -x "$PANDOC_EXE" ] || return 1
  [ -f "$MARK" ] || return 1
  local ver zip_sha exe_sha
  ver="$(sed -n 's/^version=//p' "$MARK")"
  zip_sha="$(sed -n 's/^zip_sha256=//p' "$MARK")"
  exe_sha="$(sed -n 's/^exe_sha256=//p' "$MARK")"
  [ "$ver" = "$PANDOC_VER" ] || return 1
  [ "$zip_sha" = "$PANDOC_SHA" ] || return 1
  [ -n "$exe_sha" ] || return 1
  [ "$(sha256_of "$PANDOC_EXE")" = "$exe_sha" ] || return 1
  [ "$("$PANDOC_EXE" --version 2>/dev/null | head -1)" = "pandoc $PANDOC_VER" ] || return 1
}

font_ready() {
  # 所有声明的字体都就位且 SHA 匹配才算 ready
  local key f sha
  for key in $FONT_KEYS; do
    f="$ROOT/deps/fonts/$key"
    sha="$(json "fonts/$key/sha256")"
    [ -f "$f" ] || return 1
    [ -n "$sha" ] || return 1
    [ "$(sha256_of "$f")" = "$sha" ] || return 1
  done
  return 0
}

if [ "$MODE" = "check" ]; then
  rc=0
  if pandoc_ready; then
    echo "pandoc $PANDOC_VER 已就位（完整性标记 + exe SHA + 首行版本校验通过）"
  else
    echo "pandoc 未就位或校验失败：$PANDOC_EXE" >&2
    rc=1
  fi
  if font_ready; then
    echo "字体已就位（SHA 校验通过）"
  else
    echo "字体未就位或 SHA 不符：$ROOT/deps/fonts/" >&2
    rc=1
  fi
  exit "$rc"
fi

if [ "$MODE" = "force" ]; then
  rm -rf "$ROOT/deps/pandoc" "$ROOT/deps/pandoc.old" "$ROOT/deps/fonts" "$ROOT/deps/.cache"
fi
mkdir -p "$ROOT/deps/.cache" "$ROOT/deps/pandoc" "$ROOT/deps/fonts"

if pandoc_ready; then
  echo "pandoc $PANDOC_VER 已就位（完整性标记 + exe SHA + 首行版本校验通过）"
else
  echo "获取 pandoc $PANDOC_VER …"
  ZIP="$ROOT/deps/.cache/pandoc.zip"
  ensure_cached "$PANDOC_URL" "$ZIP" "$PANDOC_SHA"
  STAGE="$ROOT/deps/pandoc.stage.$$"
  rm -rf "$STAGE"
  mkdir -p "$STAGE"
  unzip -q "$ZIP" -d "$STAGE"
  STAGE_EXE="$STAGE/${PANDOC_EXE_REL#deps/pandoc/}"
  if [ ! -x "$STAGE_EXE" ]; then
    echo "解包结果缺少可执行文件：$STAGE_EXE" >&2
    rm -rf "$STAGE"
    exit 1
  fi
  FIRST_LINE="$("$STAGE_EXE" --version 2>/dev/null | head -1 || true)"
  if [ "$FIRST_LINE" != "pandoc $PANDOC_VER" ]; then
    echo "Pandoc 版本不符：期望首行「pandoc ${PANDOC_VER}」，实际「${FIRST_LINE}」" >&2
    rm -rf "$STAGE"
    exit 1
  fi
  {
    echo "version=$PANDOC_VER"
    echo "zip_sha256=$PANDOC_SHA"
    echo "exe_sha256=$(sha256_of "$STAGE_EXE")"
  } >"$STAGE/.iris-integrity"
  # 先落临时目录、校验通过后再整体换入：失败不会留下半截 deps/pandoc。
  rm -rf "$ROOT/deps/pandoc.old"
  if [ -d "$ROOT/deps/pandoc" ]; then
    mv "$ROOT/deps/pandoc" "$ROOT/deps/pandoc.old"
  fi
  mv "$STAGE" "$ROOT/deps/pandoc"
  rm -rf "$ROOT/deps/pandoc.old"
  if ! pandoc_ready; then
    echo "换入后校验失败：$PANDOC_EXE" >&2
    exit 1
  fi
  echo "$FIRST_LINE"
fi

if font_ready; then
  echo "字体已就位（SHA 校验通过）"
else
  for key in $FONT_KEYS; do
    f="$ROOT/deps/fonts/$key"
    if [ -f "$f" ] && [ "$(sha256_of "$f")" = "$(json "fonts/$key/sha256")" ]; then
      continue
    fi
    echo "获取字体 $key …"
    url="$(json "fonts/$key/url")"
    sha="$(json "fonts/$key/sha256")"
    cache="$ROOT/deps/.cache/$key"
    ensure_cached "$url" "$cache" "$sha"
    mv -f "$cache" "$f"
    [ "$(sha256_of "$f")" = "$sha" ] || {
      echo "字体换入后 SHA 校验失败：$f" >&2
      exit 1
    }
  done
  font_ready || {
    echo "字体就位校验失败" >&2
    exit 1
  }
fi

echo "导出依赖就绪（deps/，gitignore；版本真相 = scripts/export-pins.json）"
