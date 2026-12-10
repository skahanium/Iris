#!/usr/bin/env bash
# M3 导出随包依赖获取（scripts/export-pins.json 为唯一版本真相）。
#
# deps/ 是随包物（gitignore）：Pandoc 二进制 + OFL 字体。本脚本幂等：
#   - 已就位必须同时满足：完整性标记（zip sha256 + 解包后 exe sha256）相符、
#     exe 首行精确等于 `pandoc <pin 版本>`；任一不符即重取（不认「看起来在」）；
#   - 下载一律先落临时名再原子改名，半截文件不会冒充已就位；
#   - 网络受阻自动走镜像前缀重试。
# 用法：bash scripts/fetch-export-deps.sh [--force | --check | --self-test | --help]
#   --force      丢弃 deps/pandoc、deps/fonts、deps/.cache 后重取
#   --check      只校验已就位状态（不联网）；缺失或校验失败 exit 1
#   --self-test  在临时骨架上验证「就位判定」本身（不联网、不碰真实 deps/）
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PINS="$ROOT/scripts/export-pins.json"
PY="${MIMO_PYTHON:-python3}"

usage() {
  cat <<'EOF'
用法：bash scripts/fetch-export-deps.sh [--force | --check | --self-test | --help]
  --force      丢弃 deps/pandoc、deps/fonts、deps/.cache 后重取
  --check      只校验已就位状态（不联网）；缺失或校验失败 exit 1
  --self-test  在临时骨架上验证「就位判定」本身（不联网、不碰真实 deps/）
  --help       显示本帮助
版本真相：scripts/export-pins.json（Pandoc 版本/URL/SHA、字体 URL/SHA）
EOF
}

MODE="install"
case "${1:-}" in
  "") ;;
  --force) MODE="force" ;;
  --check) MODE="check" ;;
  --self-test) MODE="self-test" ;;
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

# json <以 / 分隔的键路径>：标量键访问，输出裸值（不带引号）。直接键访问，不 eval、
# 不把路径内插进源码。容器键必须用 json_keys —— v0.11.4 之前本函数对容器也用
# `print(node)`，输出的是 **Python repr**（单引号 dict）；调用方再 `json.load` 解析
# 必然失败，且被 `2>/dev/null || true` 吞掉，于是「一个字体都没装」也报「字体已就位」。
# 这里对容器直接硬失败，让同类误用不可能再静默通过。
json() {
  "$PY" - "$PINS" "$1" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    node = json.load(fh)
for key in sys.argv[2].split("/"):
    node = node[key]
if isinstance(node, (dict, list)):
    sys.exit(f"json(): 键路径 {sys.argv[2]!r} 指向容器，请改用 json_keys")
print(node)
PY
}

# json_keys <键路径>：容器键的顶层键名，每行一个。单个进程直接出键名，
# 不再经过「序列化成某种格式再解析回来」这条会静默失败的路。
json_keys() {
  "$PY" - "$PINS" "$1" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    node = json.load(fh)
for key in sys.argv[2].split("/"):
    node = node[key]
if not isinstance(node, dict):
    sys.exit(f"json_keys(): 键路径 {sys.argv[2]!r} 不是对象")
print("\n".join(node.keys()))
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

# download <url> <目标>：稳定临时名 + 断点续传 + 原子改名。
download() {
  local url="$1" dest="$2"
  local tmp mirror attempt before after
  # v0.11.5：**稳定临时名 + 断点续传**。此前是 `$dest.part.$$` 且每次尝试前
  # `rm -f "$tmp"`、失败后也 `rm -f "$tmp"`，curl 用 `--retry 2`（重试 = 从头再来）——
  # 随包字体 25 MB 在慢链路上（实测 ghfast.top 约 30 KB/s）必然撞 `--max-time 600`
  # （25 MB / 30 KB/s ≈ 830 s），于是每次都归零重来，永远下不完。v0.11.4 收口当天
  # 就撞上了：20.98/25.1 MB 处超时，重试归零。
  #
  # 续传的正确性由 `verify` 的 SHA 校验兜底——拼接错乱的文件不会通过 SHA，
  # `verify` 会删掉它（不留可疑产物）。
  tmp="$dest.part"
  for mirror in "" "https://ghfast.top/"; do
    for attempt in 1 2 3; do
      before=0
      [ -f "$tmp" ] && before="$(wc -c <"$tmp" | tr -d ' ')"
      echo "  ↓ ${mirror:-官方}${url#https://github.com/}（第 ${attempt} 次，已落 ${before} 字节）"
      # `-C -` 续传；`--speed-limit/--speed-time` 用「停滞」而非墙钟上限判失败
      # （慢链路需要更长的墙钟，停滞才是真失败）。
      if curl -fSL -C - --connect-timeout 30 --speed-limit 1024 --speed-time 60 \
              --max-time 1800 -o "$tmp" "${mirror}${url}"; then
        mv -f "$tmp" "$dest"
        return 0
      fi
      after=0
      [ -f "$tmp" ] && after="$(wc -c <"$tmp" | tr -d ' ')"
      # 一点都没推进 → 多半是服务器不支持 Range（curl 报 does not support resume）
      # 或该镜像不可用：清零，下一轮从头来。有推进则保留部分文件供续传。
      if [ "$after" -le "$before" ]; then
        rm -f "$tmp"
      fi
    done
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

# 遍历 fonts 键名（顶层 JSON 对象的键）。v0.11.4：改用 json_keys 直接取键名——
# 此前是 `json fonts` 出 Python repr 再 `json.load` 解析回来，解析必然失败且被
# `|| true` 吞掉，FONT_KEYS 恒空（见 json() 的注释）。
FONT_KEYS="$(json_keys fonts)"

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
  # 所有声明的字体都就位且 SHA 匹配才算 ready。
  # 空 FONT_KEYS 必须判失败：pins 里一个字体都没声明（或键名取不到）时，
  # 「没有可校验的字体」不等于「字体已就位」——v0.11.4 之前空循环后直接 return 0，
  # 正是这条让 `--check` 在 deps/ 根本不存在时报「字体已就位（SHA 校验通过）」。
  [ -n "$FONT_KEYS" ] || return 1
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

# self_test：在临时骨架上验证「就位判定」本身，不联网、不碰真实 deps/。
# 夹具只断言**字体那一行**的措辞——`--check` 的退出码同时受 pandoc 影响，
# 用退出码无法把字体判定单独隔离出来。
self_test() {
  local tmp self="$ROOT/scripts/fetch-export-deps.sh"
  local failed=0
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  mkdir -p "$tmp/scripts"
  cp "$self" "$tmp/scripts/fetch-export-deps.sh"

  # run_case <说明> <期望字体行包含的关键字>
  run_case() {
    local label="$1" want="$2" got
    got="$(bash "$tmp/scripts/fetch-export-deps.sh" --check 2>&1 || true)"
    if printf '%s' "$got" | grep -q "$want"; then
      echo "自检通过：${label}（${want}）"
    else
      echo "自检失败：${label}（期望含「${want}」）" >&2
      printf '%s\n' "$got" | sed 's/^/    /' >&2
      failed=1
    fi
  }

  # 夹具 1（fail-open 回归）：pins 声明了一款字体，deps/fonts 下没有文件。
  # v0.11.4 之前：json() 对容器输出 Python repr → json.load 失败被 `|| true` 吞掉
  # → FONT_KEYS 空 → font_ready 空循环 return 0 → 报「字体已就位」。这条夹具钉住它。
  cat >"$tmp/scripts/export-pins.json" <<'JSON'
{
  "pandoc": {
    "version": "9.99",
    "asset": "probe.zip",
    "url": "https://example.invalid/probe.zip",
    "sha256": "0",
    "exe": "deps/pandoc/bin/pandoc"
  },
  "typst": { "crate": "0.0.0" },
  "fonts": {
    "Probe.ttf": {
      "url": "https://example.invalid/Probe.ttf",
      "sha256": "0000",
      "license": "OFL-1.1"
    }
  }
}
JSON
  rm -rf "$tmp/deps"
  run_case "声明字体但文件缺失必须报未就位（fail-open 回归）" "字体未就位"

  # 夹具 2：字体文件就位且 SHA 相符 → 就位。
  mkdir -p "$tmp/deps/fonts"
  printf 'probe' >"$tmp/deps/fonts/Probe.ttf"
  local sha
  sha="$(sha256_of "$tmp/deps/fonts/Probe.ttf")"
  "$PY" - "$tmp/scripts/export-pins.json" "$sha" <<'PY'
import json, sys
path, sha = sys.argv[1], sys.argv[2]
with open(path, encoding="utf-8") as fh:
    pins = json.load(fh)
pins["fonts"]["Probe.ttf"]["sha256"] = sha
with open(path, "w", encoding="utf-8") as fh:
    json.dump(pins, fh, ensure_ascii=False, indent=2)
PY
  run_case "字体就位且 SHA 相符" "字体已就位"

  # 夹具 3：字体内容被篡改（SHA 不符）→ 必须报未就位。铁律 8 的完整性校验真的在跑。
  printf 'tampered' >"$tmp/deps/fonts/Probe.ttf"
  run_case "字体被篡改（SHA 不符）必须报未就位" "字体未就位"

  # 夹具 4：pins 的 fonts 是空对象 → 没有可校验的字体，不能冒充就位。
  "$PY" - "$tmp/scripts/export-pins.json" <<'PY'
import json, sys
path = sys.argv[1]
with open(path, encoding="utf-8") as fh:
    pins = json.load(fh)
pins["fonts"] = {}
with open(path, "w", encoding="utf-8") as fh:
    json.dump(pins, fh, ensure_ascii=False, indent=2)
PY
  rm -rf "$tmp/deps"
  run_case "fonts 为空对象必须报未就位" "字体未就位"

  # —— download() 断点续传（v0.11.5）——
  # 假 curl：第一次写 5 字节后失败（模拟慢链路超时），第二次**追加** 5 字节后成功。
  # 修复前每次尝试前 `rm -f "$tmp"` → 第二次会覆盖成只有后半段（BBBBB）。
  mkdir -p "$tmp/bin"
  cat >"$tmp/bin/curl" <<'SH'
#!/usr/bin/env bash
out=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift 2 ;;
    *) shift ;;
  esac
done
state="${CURL_FAKE_STATE:?}"
n=$(cat "$state" 2>/dev/null || echo 0)
n=$((n + 1))
echo "$n" >"$state"
if [ "$n" -eq 1 ]; then
  printf 'AAAAA' >"$out"
  exit 28
fi
printf 'BBBBB' >>"$out"
exit 0
SH
  chmod +x "$tmp/bin/curl"
  echo 0 >"$tmp/curl-state"
  local dl_out="$tmp/dl-target.bin" dl_rc=0
  (
    export CURL_FAKE_STATE="$tmp/curl-state"
    PATH="$tmp/bin:$PATH"
    download "https://github.com/probe/probe.bin" "$dl_out"
  ) >/dev/null 2>&1 || dl_rc=$?
  if [ "$dl_rc" -ne 0 ]; then
    echo "自检失败：download() 应当成功（假 curl 第二次返回 0）" >&2
    failed=1
  elif [ "$(cat "$dl_out" 2>/dev/null)" = "AAAAABBBBB" ]; then
    echo "自检通过：download() 失败后续传（AAAAABBBBB，非从头重来的 BBBBB）"
  else
    echo "自检失败：download() 未续传，得到「$(cat "$dl_out" 2>/dev/null)」（期望 AAAAABBBBB）" >&2
    failed=1
  fi

  if [ "$failed" -ne 0 ]; then
    trap - EXIT
    rm -rf "$tmp"
    echo "导出依赖脚本自检失败" >&2
    exit 1
  fi
  # tmp 是 self_test 的局部变量，函数返回后 EXIT trap 再引用它会在 set -u 下报
  # unbound variable——先摘 trap 再清理（与 check-boundaries.sh 同形）。
  trap - EXIT
  rm -rf "$tmp"
  echo "导出依赖脚本自检全部通过"
}

if [ "$MODE" = "self-test" ]; then
  self_test
  exit $?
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
