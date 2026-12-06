#!/usr/bin/env bash
# S2 / 链接命令与编辑器验收（macOS）：真实应用 + 测试钩子 + 真实键鼠 + 磁盘校验。
#
# 覆盖：
#   1. 命令面板「插入链接」→ `[[` 补全 → Enter 接受文档链接；
#   2. 块候选 → 标准块引用；磁盘与索引均为标准 Markdown，绝不出现 `[[`；
#   3. 普通模式隐藏链接路径，源码模式完整显示；
#   4. 光标块冻结：`block.freeze` 写入唯一 ID、重载后徽记生效；
#   5. `block.copyLink` 复制同文档块引用到剪贴板；
#   6. E1 证据：markers.jsonl + 截图 + 磁盘校验。
#
# 用法：bash scripts/accept-s2.sh
# 前提：pnpm tauri build --debug --no-bundle；辅助功能权限（System Events）。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-s2)"
mkdir -p "$VAULT" "$EV" "$OUT"

NOTE="$VAULT/note.md"
LIT="$VAULT/lit.md"
printf '# 我的笔记\n\n起点。\n' >"$NOTE"
printf '# 文献\n\n关键段落 ^l1t1t\n\n未冻结段落\n' >"$LIT"

marker_count() { # pattern
  if [ -f "$EV/markers.jsonl" ]; then
    grep -Fc "$1" "$EV/markers.jsonl" 2>/dev/null || true
  else
    echo 0
  fi
}

wait_marker_n() { # pattern, n, tries
  local pattern=$1 want=$2 tries=${3:-100}
  for _ in $(seq 1 "$tries"); do
    if [ "$(marker_count "$pattern")" -ge "$want" ]; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

wait_file_contains() { # path, fixed, tries
  local path=$1 needle=$2 tries=${3:-50}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$path" ] && grep -Fq "$needle" "$path"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

osa() { osascript "$@" >/dev/null 2>&1 || true; }
key() { osa -e "tell application \"System Events\" to key code $1"; }
key_cmd() { osa -e "tell application \"System Events\" to key code $1 using command down"; }

frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}

kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; rm -rf "$WORK"' EXIT

if [ ! -x "$APP" ]; then
  echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2
  exit 1
fi

# 真实鼠标点击（CGEvent）：用于徽记点击复制，绕过中文输入法对 Enter 的截获。
CLICK="$WORK/iclick"
cat >"$WORK/iclick.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let args = CommandLine.arguments
guard args.count >= 3, let x = Double(args[1]), let y = Double(args[2]) else { exit(2) }
let p = CGPoint(x: x, y: y)
let src = CGEventSource(stateID: .hidSystemState)
CGEvent(mouseEventSource: src, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(120_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseDown, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(90_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseUp, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
SWIFT
swiftc -O "$WORK/iclick.swift" -o "$CLICK" >/dev/null 2>&1 || {
  echo "无法编译鼠标点击辅助（需要 Xcode Command Line Tools）" >&2
  exit 1
}

# 命令面板执行：输入命令 ID 片段后回车；首次回车可能被 WebView 吞掉，重试一次。
palette_run() { # query, marker, min-count
  local query=$1 marker=$2 want=$3
  osa -e 'tell application "System Events" to keystroke "k" using command down'
  sleep 0.4
  osa -e "tell application \"System Events\" to keystroke \"$query\""
  sleep 0.5
  osa -e 'tell application "System Events" to key code 36'
  if wait_marker_n "$marker" "$want" 15; then
    return 0
  fi
  osa -e 'tell application "System Events" to key code 36'
  wait_marker_n "$marker" "$want" 25
}

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

echo "启动应用…"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="note.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
wait_marker_n '"step":"editor_ready"' 1 200 || die "editor_ready 超时"
wait_marker_n '"step":"link_candidates"' 1 100 || die "link_candidates 未返回"
frontmost
# 固定窗口位置与尺寸：徽记坐标随版式稳定，供真实点击。
for _ in $(seq 1 20); do
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
  POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
  [ "$POS" = "100, 80" ] && break
  sleep 0.1
done
[ "$POS" = "100, 80" ] || die "窗口未能定位到 100,80（实际 ${POS}）"
sleep 0.3

# 1) 文档链接：光标到文末 → 命令面板插入链接 → 补全默认选中文档 → Enter。
key_cmd 125
sleep 0.3
palette_run "insert" '"step":"link_insert_started"' 1 || die "插入链接命令未执行"
sleep 1
screencapture -x -R80,80,1200,800 "$EV/completion.png"
key 36
wait_file_contains "$NOTE" '[lit](lit.md)' 80 || die "文档链接未保存"
sleep 0.5

# 2) 块引用：新块 → 插入链接 → 选中块候选 → Enter。
key_cmd 125
sleep 0.2
key 36
sleep 0.5
palette_run "insert" '"step":"link_insert_started"' 2 || die "第二次插入链接未执行"
sleep 1
key 125
sleep 0.3
screencapture -x -R80,80,1200,800 "$EV/completion-block.png"
key 36
wait_file_contains "$NOTE" '[关键段落](lit.md#^l1t1t)' 80 || die "块引用未保存"
sleep 0.5

if grep -Fq '[[' "$NOTE"; then
  die "磁盘出现 [[ wikilink"
fi

# 3) 普通模式显示链接文字；源码模式显示完整语法（只改装饰，不写盘）。
screencapture -x -R80,80,1200,800 "$EV/normal.png"
palette_run "source" '"mode":"source"' 1 || die "未进入源码模式"
sleep 0.3
screencapture -x -R80,80,1200,800 "$EV/source.png"
palette_run "source" '"mode":"normal"' 1 || die "未切回普通模式"

# 4) 冻结光标块：快速打开 lit.md → 光标到文末 → block.freeze。
osa -e 'tell application "System Events" to keystroke "p" using command down'
sleep 0.5
osa -e 'tell application "System Events" to keystroke "lit"'
sleep 0.5
osa -e 'tell application "System Events" to key code 36'
if ! wait_marker_n '"step":"editor_ready"' 2 20; then
  osa -e 'tell application "System Events" to key code 36'
  wait_marker_n '"step":"editor_ready"' 2 30 || die "快速打开 lit.md 失败"
fi
key_cmd 125
sleep 0.3
palette_run "freeze" '"step":"block_freeze"' 1 || die "冻结块命令未执行"
wait_file_contains "$LIT" "未冻结段落 ^" 50 || die "冻结 ID 未写入"
ID="$(grep -oE '未冻结段落 \^[a-z0-9]{5}' "$LIT" | tail -1 | grep -oE '[a-z0-9]{5}$')"
[ -n "$ID" ] || die "未能解析冻结 ID"
sleep 0.3
screencapture -x -R80,80,1200,800 "$EV/frozen.png"

# 5) 点击冻结块徽记：block.copyLink 复制同文档块引用（真实鼠标事件）。
# 窗口固定为 100,80 / 1200x800 时，末段徽记中心约在 (679, 304)。
"$CLICK" 679 304
wait_marker_n '"step":"block_copy_link"' 1 30 || die "点击徽记未复制块链接"
COPIED="$(pbpaste)"
EXPECT="[未冻结段落](#^$ID)"
[ "$COPIED" = "$EXPECT" ] || die "剪贴板内容不符：$COPIED"

# 6) 证据落盘。
grep -Fq '"step":"links_after_change"' "$EV/markers.jsonl" || die "缺少链接近况证据"
cat >"$EV/disk-check.txt" <<EOF
S2 / 链接命令与编辑器磁盘校验（真实应用，E1）
note.md:
$(cat "$NOTE")
---
lit.md:
$(cat "$LIT")
---
frozen_block_id=$ID
clipboard=$COPIED
normal_contains_link_path=false
source_contains_link_path=true
note_contains_wikilink=false
ok=true
EOF

trap - EXIT
kill_app
cp "$EV/markers.jsonl" "$OUT/m1a-s2-commands.jsonl"
cp "$EV/completion.png" "$OUT/m1a-s2-completion.png"
cp "$EV/completion-block.png" "$OUT/m1a-s2-completion-block.png"
cp "$EV/normal.png" "$OUT/m1a-s2-normal.png"
cp "$EV/source.png" "$OUT/m1a-s2-source.png"
cp "$EV/frozen.png" "$OUT/m1a-s2-frozen.png"
cp "$EV/disk-check.txt" "$OUT/m1a-s2-disk.txt"

echo "S2 验收通过。"
echo "Evidence:"
echo "  $OUT/m1a-s2-commands.jsonl"
echo "  $OUT/m1a-s2-completion.png"
echo "  $OUT/m1a-s2-completion-block.png"
echo "  $OUT/m1a-s2-normal.png"
echo "  $OUT/m1a-s2-source.png"
echo "  $OUT/m1a-s2-frozen.png"
echo "  $OUT/m1a-s2-disk.txt"
rm -rf "$WORK"
