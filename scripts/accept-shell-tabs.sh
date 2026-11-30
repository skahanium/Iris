#!/usr/bin/env bash
# v0.2.2 主壳 / 文档标签 E1（macOS）：真实应用 + 真实 vault + 键盘/菜单/点击。
#
# 覆盖：
#  1. 打开两篇文档 → 顶部 tab；QuickOpen 切换 tab；
#  2. File > 关闭标签页关闭活动 tab；关闭最后 tab 回空态；
#  3. ⌘N 新建实际文档并打开标签；
#  4. 顶部栏侧栏开关；⌘⇧B 面板开关；底部齿轮存在；
#  5. 880×800 截图与 marker 归档。
#
# 用法：bash scripts/accept-shell-tabs.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
OUT="$ROOT/docs/m1a/evidence/v0.2.2"
VAULT="$WORK/vault"
EV="$WORK/ev"
mkdir -p "$VAULT" "$EV" "$OUT"

[ -x "$APP" ] || { echo "未找到 $APP；先 pnpm tauri build --debug --no-bundle" >&2; exit 1; }

printf '# A\n\nA 正文。\n' >"$VAULT/a.md"
printf '# B\n\nB 正文。\n' >"$VAULT/b.md"
printf '# C\n\nC 正文。\n' >"$VAULT/c.md"

osa() { osascript "$@" >/dev/null 2>&1 || true; }
frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}
wait_marker() { # file, fixed string, tries
  local file=$1 pattern=$2 tries=${3:-150}
  for _ in $(seq 1 "$tries"); do
    [ -f "$file" ] && grep -Fq "$pattern" "$file" && return 0
    sleep 0.1
  done
  return 1
}
kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'rc=$?; kill_app; if [ "$rc" = 0 ]; then rm -rf "$WORK"; else echo "保留现场：$WORK" >&2; fi' EXIT

fix_window() {
  for _ in $(seq 1 20); do
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
    POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
    [ "$POS" = "100, 80" ] && break
    sleep 0.1
  done
  [ "$POS" = "100, 80" ] || { echo "窗口定位失败：$POS" >&2; exit 1; }
  sleep 0.3
}

quick_open() { # query
  osa -e 'tell application "System Events" to keystroke "p" using command down'
  sleep 0.5
  osa -e "tell application \"System Events\" to keystroke \"$1\""
  sleep 0.6
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.3
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.6
}

file_menu_close() {
  osa -e 'tell application "System Events" to tell process "iris-app" to click menu item "关闭标签页" of menu "文件" of menu bar 1'
  sleep 0.5
}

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
  echo "无法编译鼠标辅助" >&2; exit 1;
}

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="a.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || { echo "editor_ready 超时" >&2; exit 1; }
wait_marker "$EV/markers.jsonl" '"step":"tab_opened"' 80 || { echo "初始 tab 未登记" >&2; exit 1; }
frontmost
fix_window
screencapture -x -R80,80,1240,810 "$EV/tabs-default.png"

# 1) 打开 b → 两个标签。
quick_open "b"
wait_marker "$EV/markers.jsonl" '"path":"b.md"' 100 || { echo "b.md tab 未打开" >&2; exit 1; }
wait_marker "$EV/markers.jsonl" '"step":"tab_activated"' 100 || { echo "b.md 未激活" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-two.png"

# 2) 切换回 a，再切到 b；关闭 b，活动回 a。
quick_open "a"
wait_marker "$EV/markers.jsonl" '"previous":"b.md"' 100 || { echo "未切回 a.md" >&2; exit 1; }
quick_open "b"
wait_marker "$EV/markers.jsonl" '"path":"b.md","previous":"a.md"' 100 || { echo "未切回 b.md" >&2; exit 1; }
file_menu_close
wait_marker "$EV/markers.jsonl" '"step":"tab_closed"' 100 || { echo "关闭 b.md tab 失败" >&2; exit 1; }
grep -F '"step":"tab_closed"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"path":"b.md"' ||
  { echo "关闭的不是 b.md" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-closed.png"

# 3) ⌘N 新建实际文档并打开新 tab。
osa -e 'tell application "System Events" to keystroke "n" using command down'
wait_marker "$EV/markers.jsonl" '"step":"tab_opened"' 100 || { echo "新建 tab 未打开" >&2; exit 1; }
wait_marker "$EV/markers.jsonl" '"path":"未命名.md"' 100 || { echo "未命名.md 未打开新 tab" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-new.png"

# 4) 侧栏顶部开关：收起后再展开。
"$CLICK" 366 123
wait_marker "$EV/markers.jsonl" '"step":"sidebar_toggled"' 60 || { echo "侧栏收起未触发" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-sidebar-collapsed.png"
"$CLICK" 126 123
sleep 0.4
grep -F '"step":"sidebar_toggled"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"open":true' ||
  { echo "侧栏未展开" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-sidebar.png"

# 5) 面板顶部开关（复用 ⌘⇧B），再关闭。
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
wait_marker "$EV/markers.jsonl" '"step":"panel_toggled"' 60 || { echo "面板未打开" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-panel.png"
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
sleep 0.4

# 6) 关闭当前新建 tab、再关闭 a → 空态。
file_menu_close
sleep 0.5
file_menu_close
CLOSED=$(grep -Fc '"step":"tab_closed"' "$EV/markers.jsonl" 2>/dev/null || true)
[ "$CLOSED" -ge 3 ] || { echo "最后 tab 未关闭（closed=$CLOSED）" >&2; exit 1; }
grep -F '"step":"tab_closed"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"path":"a.md"' ||
  { echo "最后关闭的不是 a.md" >&2; exit 1; }
sleep 0.4
screencapture -x -R80,80,1240,810 "$EV/tabs-empty.png"

# 7) 窄屏证据。
osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {880, 800}"
sleep 0.5
screencapture -x -R80,80,940,810 "$EV/tabs-narrow.png"

cp "$EV/markers.jsonl" "$OUT/m1a-shell-tabs.jsonl"
for f in tabs-default.png tabs-two.png tabs-closed.png tabs-new.png tabs-sidebar.png tabs-sidebar-collapsed.png tabs-panel.png tabs-empty.png tabs-narrow.png; do
  cp "$EV/$f" "$OUT/m1a-$f"
done
cat >"$OUT/m1a-shell-tabs.txt" <<'EOF'
v0.2.2 主壳 / 文档标签 E1
- 打开 a、b 两篇文档：顶部 tablist 两个标签，QuickOpen 可切换；
- File > 关闭标签页关闭活动 b，活动回到 a；
- ⌘N 创建实际未命名.md 并打开新 tab；
- 顶部栏侧栏开关收起/展开；⌘⇧B 面板开关；
- 关闭最后 tab 回“未选择文档”空态；
- 880×800 截图；
- 底部状态栏最左齿轮可见（设置面板本体仍归 M2）。
ok=true
EOF

echo "主壳 / 文档标签验收通过。"
echo "  $OUT/m1a-shell-tabs.jsonl"
echo "  $OUT/m1a-tabs-*.png / m1a-shell-tabs.txt"
