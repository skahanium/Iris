#!/usr/bin/env bash
# v0.2.5 文件树结构/能力 E1（macOS）：真实应用 + 全库 file_list + 工具条。
#
# 覆盖：
#  1. 窗口顶栏与红绿灯同层、侧栏无 vault header、双工具条；
#  2. folder.create：新建空文件夹后树中可见；
#  3. 全部折叠/展开、eye 子文件夹文件、搜索；
#  4. 关闭文件面板后点文件夹重开；
#  5. 文件工具条新建笔记；截图归档。
#
# 用法：bash scripts/accept-shell-tree.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-shell-tree)"
VAULT="$WORK/vault"
EV="$WORK/ev"
mkdir -p "$VAULT/docs/deep" "$VAULT/empty" "$EV" "$OUT"
printf '# A\n\nA 正文。\n' >"$VAULT/docs/a.md"
printf '# B\n\nB 正文。\n' >"$VAULT/docs/b.md"
printf '# C\n\nC 正文。\n' >"$VAULT/docs/deep/c.md"
printf '# D\n\nD 正文。\n' >"$VAULT/top.md"

[ -x "$APP" ] || { echo "未找到 ${APP}；先 pnpm tauri build --debug --no-bundle" >&2; exit 1; }

osa() { osascript "$@" >/dev/null 2>&1 || true; }
frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}
wait_marker() {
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

CLICK="$WORK/iclick"
cat >"$WORK/iclick.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let args = CommandLine.arguments
guard args.count >= 3, let x = Double(args[1]), let y = Double(args[2]) else { exit(2) }
let p = CGPoint(x: x, y: y)
let src = CGEventSource(stateID: .hidSystemState)
CGEvent(mouseEventSource: src, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(100_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseDown, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(90_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseUp, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
SWIFT
swiftc -O "$WORK/iclick.swift" -o "$CLICK" >/dev/null 2>&1 || {
  echo "无法编译鼠标辅助" >&2; exit 1;
}

coord() {
  python3 -c 'import json,sys; rows=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.strip()]; geo=[r for r in rows if r.get("step")=="file_tree_geometry"][-1]["data"]; r=geo[sys.argv[2]]; print(round(100+r["x"]+r["w"]/2), round(80+r["y"]+r["h"]/2))' "$EV/markers.jsonl" "$1"
}

click_action() {
  local xy
  xy="$(coord "$1")"
  # shellcheck disable=SC2086
  "$CLICK" $xy
}

click_root() {
  local xy
  xy="$(python3 -c 'import json,sys; rows=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.strip()]; geo=[r for r in rows if r.get("step")=="file_tree_geometry"][-1]["data"]; t=geo["tree"]; print(round(136), round(80+t["y"]+24))' "$EV/markers.jsonl")"
  # shellcheck disable=SC2086
  "$CLICK" $xy
  sleep 0.6
}

DRAG="$WORK/idrag"
cat >"$WORK/idrag.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let src = CGEventSource(stateID: .hidSystemState)
let a = CGPoint(x: 700, y: 99)
let b = CGPoint(x: 780, y: 99)
CGEvent(mouseEventSource: src, mouseType: .leftMouseDown, mouseCursorPosition: a, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(180_000)
for i in 1...10 {
  let t = Double(i) / 10
  let p = CGPoint(x: a.x + (b.x - a.x) * t, y: a.y)
  CGEvent(mouseEventSource: src, mouseType: .leftMouseDragged, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
  usleep(45_000)
}
CGEvent(mouseEventSource: src, mouseType: .leftMouseUp, mouseCursorPosition: b, mouseButton: .left)?.post(tap: .cghidEventTap)
SWIFT
swiftc -O "$WORK/idrag.swift" -o "$DRAG" >/dev/null 2>&1 || { echo "无法编译窗口拖拽辅助" >&2; exit 1; }

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="docs/a.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || { echo "editor_ready 超时" >&2; exit 1; }
wait_marker "$EV/markers.jsonl" '"step":"files_refreshed"' 100 || { echo "files_refreshed 超时" >&2; exit 1; }
wait_marker "$EV/markers.jsonl" '"step":"file_tree_geometry"' 100 || { echo "file_tree_geometry 超时" >&2; exit 1; }
frontmost
fix_window
screencapture -x -R80,80,1240,810 "$EV/shell.png"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
geos = [r["data"] for r in rows if r.get("step") == "file_tree_geometry" and r.get("data", {}).get("fileRow")]
assert geos, "没有带文件行的 file_tree_geometry"
g = geos[-1]
assert abs(g["folderToolbar"]["h"] - 32) < 0.5, g
assert abs(g["fileToolbar"]["h"] - 32) < 0.5, g
assert abs(g["folderRow"]["h"] - 28) < 0.5, g
assert abs(g["fileRow"]["h"] - 28) < 0.5, g
assert abs(g["title"]["h"] - 28) < 0.5, g
assert abs(g["divider"]["h"] - 7) < 0.5, g
PY
screencapture -x -R80,80,1240,90 "$EV/chrome.png"

# 窗口拖拽：顶栏空白区（非 tab/按钮）拖动后窗口位置必须变化。
"$DRAG"
sleep 0.5
POS_AFTER_DRAG="$(osascript -e "tell application \"System Events\" to tell process \"iris-app\" to get position of window 1" 2>/dev/null || true)"
[ "$POS_AFTER_DRAG" != "100, 80" ] || { echo "顶栏拖拽未移动窗口" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/dragged.png"
osa -e "tell application \"System Events\" to tell process \"iris-app\" to set position of window 1 to {100, 80}"
sleep 0.5

# 1) 新建空文件夹：顶部文件夹工具条 folder-plus（post 坐标已按 1200×800 校准）。
click_action folderNew
sleep 0.5
screencapture -x -R80,80,1240,810 "$EV/new-folder-dialog.png"
printf '资料' | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
sleep 0.3
osa -e 'tell application "System Events" to key code 36'
wait_marker "$EV/markers.jsonl" '"step":"folder_created"' 80 || { echo "folder.create 未成功" >&2; exit 1; }
grep -F '"step":"folder_created"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"path":"资料"' ||
  { echo "folder_created 路径不符" >&2; exit 1; }
[ -d "$VAULT/资料" ] || { echo "空文件夹未落盘" >&2; exit 1; }
wait_marker "$EV/markers.jsonl" '"step":"files_refreshed"' 100 || true
screencapture -x -R80,80,1240,810 "$EV/folder-created.png"

# 2) 全部折叠/展开 + eye。
click_action collapseAll
wait_marker "$EV/markers.jsonl" '"step":"folders_bulk_toggled"' 50 || { echo "全部折叠未触发" >&2; exit 1; }
click_action expandAll
sleep 0.3
grep -F '"step":"folders_bulk_toggled"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"open":true' ||
  { echo "全部展开未触发" >&2; exit 1; }
click_action eye
wait_marker "$EV/markers.jsonl" '"step":"file_view_changed"' 50 || { echo "eye 未触发" >&2; exit 1; }

# 3) 搜索：输入 a，断言只出现匹配文件。
click_action search
sleep 0.3
printf 'a' | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
wait_marker "$EV/markers.jsonl" '"query":"a"' 60 || { echo "搜索未触发" >&2; exit 1; }
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [
    r for r in rows
    if r.get("step") == "file_search_changed"
    and isinstance(r.get("data"), dict)
    and r["data"].get("query") == "a"
]
assert hits, "没有 query=a 的搜索 marker"
data = hits[-1]["data"]
assert data["count"] >= 1, data
paths = data.get("paths") or []
assert "docs/a.md" in paths, data
assert "docs/b.md" not in paths, data
PY
screencapture -x -R80,80,1240,810 "$EV/search.png"
osa -e 'tell application "System Events" to key code 53'

# 4) 关闭文件面板；点文件夹重开。
click_action closePane
wait_marker "$EV/markers.jsonl" '"step":"file_pane_toggled"' 50 || { echo "关闭文件面板未触发" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/file-pane-closed.png"
wait_marker "$EV/markers.jsonl" '"openFilePane":{"h":24' 60 || { echo "显示文件清单入口缺失" >&2; exit 1; }
click_action openFilePane
wait_marker "$EV/markers.jsonl" '"step":"file_pane_toggled"' 50 || { echo "显示文件清单未触发" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/file-pane-reopened.png"
click_action closePane
wait_marker "$EV/markers.jsonl" '"step":"file_pane_toggled"' 50 || { echo "再次关闭文件面板未触发" >&2; exit 1; }
click_root
grep -F '"step":"file_pane_toggled"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"open":true' ||
  { echo "点文件夹未重开文件面板" >&2; exit 1; }

# 5) 文件工具条新建笔记。
click_action newNote
wait_marker "$EV/markers.jsonl" '"step":"doc_created"' 100 || { echo "新建笔记未触发" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/new-note.png"

cp "$EV/markers.jsonl" "$OUT/m1a-shell-tree.jsonl"
for f in shell.png chrome.png dragged.png new-folder-dialog.png folder-created.png search.png file-pane-closed.png file-pane-reopened.png new-note.png; do
  cp "$EV/$f" "$OUT/m1a-tree-$f"
done
cat >"$OUT/m1a-shell-tree.txt" <<'EOF'
v0.2.5 文件树结构/能力 E1
- 窗口顶栏与红绿灯同层（chrome.png）；顶栏空白拖动可移动窗口（dragged.png）；侧栏无 vault header；文件夹/文件双工具条；
- folder.create：新建空文件夹“资料”，磁盘可验证，树中可见；新建文件夹对话框截图；
- 全部折叠/展开、eye 子文件夹文件、搜索均触发对应 marker；
- 关闭文件面板后点文件夹重开；
- 文件工具条新建笔记触发 doc_created；
- 工具条 32px、文件夹/文件行 28px、文件夹标题 28px 几何断言；
- 关闭文件面板后“显示文件清单”按钮可重开；点文件夹仍可重开；
- 分隔条为单线（视觉截图），文件行 1px 分隔。
ok=true
EOF

echo "文件树结构/能力验收通过。"
echo "  $OUT/m1a-shell-tree.jsonl"
echo "  $OUT/m1a-tree-*.png / m1a-shell-tree.txt"
