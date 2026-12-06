#!/usr/bin/env bash
# S0 / R1 验收（macOS）：真实应用 + 测试钩子 + 真实键盘事件 + 磁盘校验。
#
# 覆盖：
#   1. 普通模式徽记 / 源码模式原文，切换不写盘；
#   2. Enter 拆分：前块保留 ID；
#   3. Backspace 合并：保留前块 ID、删除后块 ID；
#   4. 保存后磁盘文本与规则一致；
#   5. E1 证据：markers.jsonl + 两张截图 + 磁盘校验报告。
#
# 用法：bash scripts/accept-s0.sh
# 需要：macOS、辅助功能权限（System Events 键盘事件）、可用的 screencapture。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-s0)"
mkdir -p "$VAULT" "$EV" "$OUT"

DOC="$VAULT/s0.md"
PREFIX="# 方法 ^h3k9m

我们提出了一种基于注意力的序列建模方法。 ^a1b2c

"
printf '%s' "${PREFIX}alpha beta ^d4e5f" >"$DOC"

wait_marker() { # file, fixed string, tries(0.1s)
  local file=$1 pattern=$2 tries=${3:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$file" ] && grep -Fq "$pattern" "$file"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

wait_file() { # path, expected, tries
  local path=$1 expected=$2 tries=${3:-30}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$path" ] && [ "$(cat "$path")" = "$expected" ]; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

osa() { osascript "$@" >/dev/null 2>&1 || true; }

key() { osa -e "tell application \"System Events\" to key code $1"; }
key_cmd() { osa -e "tell application \"System Events\" to key code $1 using command down"; }

kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; rm -rf "$WORK"' EXIT

if [ ! -x "$APP" ]; then
  echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2
  exit 1
fi

# 命令面板执行：输入命令 ID 片段后回车；首次回车可能被 WebView 吞掉，重试一次。
palette_run() { # query, expected marker
  local query=$1 marker=$2
  osa -e 'tell application "System Events" to keystroke "k" using command down'
  sleep 0.4
  osa -e "tell application \"System Events\" to keystroke \"$query\""
  sleep 0.6
  osa -e 'tell application "System Events" to key code 36'
  if wait_marker "$EV/markers.jsonl" "$marker" 15; then
    return 0
  fi
  osa -e 'tell application "System Events" to key code 36'
  wait_marker "$EV/markers.jsonl" "$marker" 20
}

echo "启动应用…"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="s0.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!

wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || {
  echo "失败：editor_ready 超时" >&2
  kill_app
  exit 1
}
wait_marker "$EV/markers.jsonl" '"step":"block_get"' 100 || {
  echo "失败：block_get 未返回（只读块查询）" >&2
  kill_app
  exit 1
}

# 固定窗口位置，便于截图区域可复现。
osa -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true'
sleep 0.3
osa -e 'tell application "System Events" to tell process "iris-app" to set position of window 1 to {80, 80}'
osa -e 'tell application "System Events" to tell process "iris-app" to set size of window 1 to {1200, 800}'
sleep 0.3

# 普通模式截图（等打开 toast 消失，光标回文首）。
sleep 2.6
key_cmd 126
sleep 0.2
screencapture -x -R80,80,1200,800 "$EV/normal.png"

echo "切换源码模式…"
palette_run "togglesource" '"mode":"source"' || {
  echo "失败：未进入源码模式" >&2
  kill_app
  exit 1
}
sleep 2.6 # 等 toast 消失
screencapture -x -R80,80,1200,800 "$EV/source.png"

echo "切回普通模式…"
palette_run "togglesource" '"mode":"normal"' || {
  echo "失败：未切回普通模式" >&2
  kill_app
  exit 1
}

# 键盘操作前把焦点交还编辑器（点正文区域），然后定位到文末。
osa -e 'tell application "System Events" to click at {800, 400}'
sleep 0.3
key_cmd 125
sleep 0.2
# 文末 ID 是 atomic range：第一次左移跳过整个 ID，再左移 5 次到 "beta" 前。
for _ in $(seq 1 6); do
  key 123
done
sleep 0.2
key 36
sleep 0.6

SPLIT="${PREFIX}alpha ^d4e5f

beta"
key_cmd 1
if ! wait_file "$DOC" "$SPLIT" 50; then
  echo "失败：Enter 拆分后磁盘文本不符" >&2
  echo "实际：$(cat "$DOC")" >&2
  od -An -c "$DOC" >&2
  printf '%s' "$SPLIT" | od -An -c >&2
  kill_app
  exit 1
fi
grep -F '"step":"doc_saved"' "$EV/markers.jsonl" | tail -1

# 光标应在新块开头；Cmd+Left 再保险一次，然后 Backspace 合并两个段落。
key_cmd 123
sleep 0.2
key 51
sleep 0.6
MERGED="${PREFIX}alpha beta ^d4e5f"
key_cmd 1
if ! wait_file "$DOC" "$MERGED" 50; then
  echo "失败：Backspace 合并后磁盘文本不符" >&2
  echo "实际：$(cat "$DOC")" >&2
  od -An -c "$DOC" >&2
  printf '%s' "$MERGED" | od -An -c >&2
  kill_app
  exit 1
fi

# 保存 / 索引证据
wait_marker "$EV/markers.jsonl" '"step":"doc_saved"' 30 || true

# 重开：验证保存后的文档可重新索引，合并块 ID 在索引里仍 effective。
kill_app
mv "$EV/markers.jsonl" "$EV/markers-run1.jsonl"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="s0.md" \
IRIS_TEST_BLOCK="#1/¶3" IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app-reopen.log" 2>&1 &
APP_PID=$!
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || {
  echo "失败：重开后 editor_ready 超时" >&2
  kill_app
  exit 1
}
wait_marker "$EV/markers.jsonl" '"block_id":"d4e5f"' 100 || {
  echo "失败：重开后块查询未返回 d4e5f" >&2
  cat "$EV/markers.jsonl" >&2
  kill_app
  exit 1
}
kill_app
cat "$EV/markers-run1.jsonl" "$EV/markers.jsonl" >"$EV/markers-all.jsonl"

cat >"$EV/disk-check.txt" <<EOF
S0 / R1 磁盘校验（真实应用，E1）
doc=s0.md
after-split:
$(printf '%s' "$SPLIT" | od -An -c | sed -e 's/[[:space:]]*$//')
after-merge:
$(printf '%s' "$MERGED" | od -An -c | sed -e 's/[[:space:]]*$//')
reopen_block_get=#1/¶3 d4e5f
ok=true
EOF

trap - EXIT

cp "$EV/markers-all.jsonl" "$OUT/m1a-s0-r1.jsonl"
cp "$EV/normal.png" "$OUT/m1a-s0-normal.png"
cp "$EV/source.png" "$OUT/m1a-s0-source.png"
cp "$EV/disk-check.txt" "$OUT/m1a-s0-r1-disk.txt"

echo "S0 验收通过。"
echo "Evidence:"
echo "  $OUT/m1a-s0-r1.jsonl"
echo "  $OUT/m1a-s0-normal.png"
echo "  $OUT/m1a-s0-source.png"
echo "  $OUT/m1a-s0-r1-disk.txt"
rm -rf "$WORK"
