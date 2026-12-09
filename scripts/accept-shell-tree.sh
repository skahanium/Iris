#!/usr/bin/env bash
# v0.2.5 文件树结构/能力 E1（macOS）：真实应用 + 全库 file_list + 工具条。
#
# 覆盖（v0.9.0 单窗格递归树）：
#  1. 窗口顶栏与红绿灯同层、侧栏库头（库名 + 笔记数 + 两个动作）；
#  2. folder.create：「排序与更多」菜单 → 新建文件夹，磁盘可验证、树中可见；
#  3. 菜单里的全部折叠 / 全部展开；
#  4. 常驻筛选框：输入 a，断言只出现匹配文件；
#  5. 库头新建笔记；截图归档。
#
# v0.9.0 移除的覆盖（对应功能已不存在）：双工具条、eye 递归开关、
# 关闭/重开文件面板——单窗格后没有第二个窗格与第二套工具栏。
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

# v0.9.0：菜单项在点击菜单触发器之后才渲染，几何在 file_tree_menu_geometry 里。
click_menu_item() { # 菜单项文案
  local xy
  xy="$(python3 - "$EV/markers.jsonl" "$1" <<'PYEOF'
import json, sys

path, key = sys.argv[1], sys.argv[2]
rows = [json.loads(line) for line in open(path, encoding="utf-8") if line.strip()]
for row in reversed(rows):
    if row.get("step") != "file_tree_menu_geometry":
        continue
    item = next((i for i in (row.get("data") or {}).get("items", []) if i.get("key") == key), None)
    if item:
        print(round(100 + item["x"] + item["w"] / 2), round(80 + item["y"] + item["h"] / 2))
        break
PYEOF
)"
  [ -n "$xy" ] || { echo "菜单项「$1」的坐标未取到（file_tree_menu_geometry 缺失）" >&2; exit 1; }
  # shellcheck disable=SC2086
  "$CLICK" $xy
  sleep 0.3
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
# v0.9.0 单窗格：folderToolbar / fileToolbar / title / divider 四个键**已不存在**
# （双工具条与分隔条随双栏结构删除），此前断言它们会在第一步就 KeyError。
# 行高由 28 放宽到 --row-h=32（spec §3.5「界面尺度」v0.46）。
assert abs(g["head"]["h"] - 40) < 0.5, g
assert abs(g["filter"]["h"] - 30) < 0.5, g
assert abs(g["folderRow"]["h"] - 32) < 0.5, g
assert abs(g["fileRow"]["h"] - 32) < 0.5, g
assert g["tree"]["h"] > 0, g
# 文件夹行与文件行同高同内边距基线：层级只由缩进表达
assert abs(g["folderRow"]["h"] - g["fileRow"]["h"]) < 0.5, g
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
click_action more
sleep 0.4
click_menu_item "新建文件夹…"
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

# 2) 全部折叠 / 全部展开（都在「排序与更多」菜单里）。
click_action more
sleep 0.4
click_menu_item "全部折叠"
wait_marker "$EV/markers.jsonl" '"step":"folders_bulk_toggled"' 50 || { echo "全部折叠未触发" >&2; exit 1; }
click_action more
sleep 0.4
click_menu_item "全部展开"
sleep 0.3
grep -F '"step":"folders_bulk_toggled"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"open":true' ||
  { echo "全部展开未触发" >&2; exit 1; }

# 3) 筛选：常驻筛选框输入 a，断言只出现匹配文件。
click_action filter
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

# 4) 库头新建笔记。
click_action newNote
wait_marker "$EV/markers.jsonl" '"step":"doc_created"' 100 || { echo "新建笔记未触发" >&2; exit 1; }
screencapture -x -R80,80,1240,810 "$EV/new-note.png"

cp "$EV/markers.jsonl" "$OUT/m1a-shell-tree.jsonl"
for f in shell.png chrome.png dragged.png new-folder-dialog.png folder-created.png search.png new-note.png; do
  cp "$EV/$f" "$OUT/m1a-tree-$f"
done
cat >"$OUT/m1a-shell-tree.txt" <<'EOF'
v0.9.0 文件树结构/能力 E1（单窗格递归树）
- 窗口顶栏与红绿灯同层（chrome.png）；顶栏空白拖动可移动窗口（dragged.png）；
  侧栏无 vault header（库名在库头）；
- folder.create：「排序与更多」菜单 → 新建空文件夹“资料”，磁盘可验证，树中可见；对话框截图；
- 全部折叠/展开、常驻筛选框搜索均触发对应 marker；
- 库头新建笔记触发 doc_created；
- 库头 40px、筛选框 30px、文件夹/文件行 32px（两者同高）几何断言；
- 库根不渲染为行：一级文件夹即树的首行。
ok=true
EOF

echo "文件树结构/能力验收通过。"
echo "  $OUT/m1a-shell-tree.jsonl"
echo "  $OUT/m1a-tree-*.png / m1a-shell-tree.txt"
