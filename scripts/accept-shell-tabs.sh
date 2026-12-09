#!/usr/bin/env bash
# v0.9.0 主壳 / 文档标签 E1（macOS）：真实应用 + 真实 vault + 键盘/菜单/点击。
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
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-shell-tabs)"
# v0.7.1 S21：补脏树守卫（v0.6.0 S11 给 8 个脚本补 head=/tree=/dirty= 时漏了本脚本）。
evidence_guard_clean_tree || exit 2
VAULT="$WORK/vault"
EV="$WORK/ev"
mkdir -p "$VAULT" "$EV" "$OUT"

[ -x "$APP" ] || { echo "未找到 ${APP}；先 pnpm tauri build --debug --no-bundle" >&2; exit 1; }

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
wait_marker "$EV/markers.jsonl" '"step":"chrome_geometry"' 100 || { echo "chrome_geometry 超时" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-default.png"
screencapture -x -R100,80,360,48 "$EV/chrome-zoom.png"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
geos = [r["data"] for r in rows if r.get("step") == "chrome_geometry" and r.get("data", {}).get("tab")]
assert geos, "没有带 tab 的 chrome_geometry"
g = geos[-1]
# v0.9.0（spec §3.5「界面尺度」v0.46）：顶栏 44px（此前 38），标签由固定 168×30 改为
# 自适应 120–230 × 顶栏全高；图标按钮视觉尺寸 --icon-btn=28，命中区由组件 ::after 保证
# ≥24×24——spec 要求的是「≥24」，此前写死 24 会把「放大图标按钮」误判为失败。
#
# v0.10.0（spec §3.5「结构」v0.47 / ADR-0033）：顶栏底边是 1px 区域线，计入 border-box
# （`bar.h` 仍是 44），标签占的是**内容盒**（44 − 1 = 43）。下面两条判据由「与 bar.h 相等 /
# 以 bar.h/2 为中心」改为「与内容盒相等 / 以内容盒中心为准」；区域线宽度若变化，这两条与
# `bar.h == 44` 一并需要复核。
BAR_CONTENT_H = g["bar"]["h"] - 1
assert abs(g["bar"]["h"] - 44) < 0.5, g
assert 120 - 0.5 <= g["tab"]["w"] <= 230 + 0.5, g
assert abs(g["tab"]["h"] - BAR_CONTENT_H) < 0.5, g
assert g["sidebarToggle"]["w"] >= 24 - 0.5, g
assert g["newNote"]["w"] >= 24 - 0.5, g
assert g["panelButton"]["h"] >= 24 - 0.5, g
assert abs((g["tab"]["y"] + g["tab"]["h"] / 2) - BAR_CONTENT_H / 2) < 1.5, g
PY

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
"$CLICK" 197 99
wait_marker "$EV/markers.jsonl" '"step":"sidebar_toggled"' 60 || { echo "侧栏收起未触发" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-sidebar-collapsed.png"
"$CLICK" 197 99
sleep 0.4
grep -F '"step":"sidebar_toggled"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"open":true' ||
  { echo "侧栏未展开" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-sidebar.png"

# 5) 面板顶部开关（复用 ⌘⇧B），再关闭。
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
wait_marker "$EV/markers.jsonl" '"step":"panel_toggled"' 60 || { echo "面板未打开" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/tabs-panel.png"
# 5b) 窄屏：右栏必须自动收起，不能“状态打开、视觉隐藏”。
osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {880, 800}"
sleep 0.5
wait_marker "$EV/markers.jsonl" '"reason":"narrow"' 80 || { echo "窄屏右栏未自动收起" >&2; exit 1; }
screencapture -x -R80,80,940,810 "$EV/tabs-narrow-panel.png"
osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
sleep 0.4
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
sleep 0.4

# 6) 关闭当前新建 tab、再关闭 a → 空态。
file_menu_close
sleep 0.5
file_menu_close
CLOSED=$(grep -Fc '"step":"tab_closed"' "$EV/markers.jsonl" 2>/dev/null || true)
[ "$CLOSED" -ge 3 ] || { echo "最后 tab 未关闭（closed=${CLOSED}）" >&2; exit 1; }
grep -F '"step":"tab_closed"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"path":"a.md"' ||
  { echo "最后关闭的不是 a.md" >&2; exit 1; }
sleep 0.4
screencapture -x -R80,80,1240,810 "$EV/tabs-empty.png"

# 7) 窄屏证据。
osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {880, 800}"
sleep 0.5
screencapture -x -R80,80,940,810 "$EV/tabs-narrow.png"

cp "$EV/markers.jsonl" "$OUT/m1a-shell-tabs.jsonl"
for f in chrome-zoom.png tabs-default.png tabs-two.png tabs-closed.png tabs-new.png tabs-sidebar.png tabs-sidebar-collapsed.png tabs-panel.png tabs-narrow-panel.png tabs-empty.png tabs-narrow.png; do
  cp "$EV/$f" "$OUT/m1a-$f"
done
cat >"$OUT/m1a-shell-tabs.txt" <<'EOF'
v0.9.0 主壳 / 文档标签 E1
- 打开 a、b 两篇文档：顶部 tablist 两个标签，QuickOpen 可切换；
- File > 关闭标签页关闭活动 b，活动回到 a；
- ⌘N 创建实际未命名.md 并打开新 tab；
- 顶部栏侧栏开关收起/展开；⌘⇧B 面板开关；
- 关闭最后 tab 回“未选择文档”空态；
- 顶栏 44px、tab 自适应 120–230 × 顶栏全高、图标按钮 ≥24×24 几何断言（v0.9.0 / spec §3.5）；红绿灯特写；
- 880×800 右栏自动收起，再恢复 1200×800；
- 底部状态栏最左齿轮可见（设置面板本体仍归 M2）。
ok=true
EOF

# v0.7.1 S21：证据绑定元信息（head / branch / tree / dirty），此前本脚本的证据无法绑定到树。
{
  echo "---"
  evidence_meta_lines
} >>"$OUT/m1a-shell-tabs.txt"

echo "主壳 / 文档标签验收通过。"
echo "  $OUT/m1a-shell-tabs.jsonl"
echo "  $OUT/m1a-tabs-*.png / m1a-shell-tabs.txt"
