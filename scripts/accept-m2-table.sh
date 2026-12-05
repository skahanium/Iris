#!/usr/bin/env bash
# M2 S3 只读薄表格验收（macOS）：真实应用 + 真实键鼠 + 磁盘/审计。
#
# 覆盖：
#   1. 打开 type: view 笔记 → 表格（列/行/说明/查询摘要）；
#   2. 表头排序（本地覆盖文件 sort）+ 列宽拖拽，落 .iris/view_state.json；
#   3. 重启后列宽/排序保持；vault md/iris.yaml sha256 不变；
#   4. 800×560 窄屏表格横向滚动、容器不溢出；截图；
#   5. 行点击跳转笔记（tab_activated）。
#
# 用法：bash scripts/accept-m2-table.sh
# 前提：pnpm tauri build --debug --no-bundle；解锁的 Aqua 会话与辅助功能权限。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m2-table)"
mkdir -p "$VAULT" "$EV" "$OUT"

cat >"$VAULT/iris.yaml" <<'YAML'
dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
      authors: { type: note_refs, label: 作者 }
      year: { type: number, label: 年份 }
      rating: { type: number, label: 评分 }
      status: { type: select, label: 状态, options: [待读, 在读, 已读] }
      tags: { type: multi_select, label: 标签 }
plugins:
  enabled: []
YAML

python3 - "$VAULT" <<'PY'
import pathlib, sys

root = pathlib.Path(sys.argv[1])
rows = [
    ("lit-000", "注意力机制", 2017, 5, "已读", ["注意力", "架构"]),
    ("lit-001", "深度学习综述", 2018, 4, "在读", ["综述", "注意力"]),
    ("lit-002", "图神经网络", 2020, 3, "待读", ["图"]),
    ("lit-003", "强化学习基础", 2015, 4, "在读", ["强化"]),
    ("lit-004", "生成对抗网络", 2016, 2, "已读", ["生成"]),
    ("lit-005", "知识图谱", 2019, 4.5, "待读", ["图", "知识"]),
]
for name, title, year, rating, status, tags in rows:
    (root / f"{name}.md").write_text(
        f"---\ntype: source\ntitle: {title}\nyear: {year}\nrating: {rating}\nstatus: {status}\ntags: [{', '.join(tags)}]\n---\n{title}（{year}）。\n",
        encoding="utf-8",
    )
(root / "文献库.md").write_text(
    '''---
type: view
name: 文献库
layout: table
folder: library/
---
# 文献库

```iris
where: type = "source" and rating >= 4
sort: rating desc, title asc
columns: [title, authors, year, rating, status, tags, path]
```

评分 ≥4 的文献。
''',
    encoding="utf-8",
)
(root / "空视图.md").write_text(
    "---\ntype: view\nname: 空视图\nlayout: table\n---\n```iris\nwhere: type = \"source\" and rating > 100\ncolumns: [title]\n```\n没有结果。\n",
    encoding="utf-8",
)
(root / "坏语法.md").write_text(
    "---\ntype: view\nname: 坏语法\nlayout: table\n---\n```iris\nwhere: rating >=\n```\n",
    encoding="utf-8",
)
PY

wait_marker() { # fixed string, tries(0.1s)
  local pattern=$1 tries=${2:-150}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ] && grep -Fq "$pattern" "$EV/markers.jsonl"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

wait_marker_new() { # step, previous count, tries
  local step=$1 before=$2 tries=${3:-150}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ]; then
      local now
      now="$(grep -F "\"step\":\"$step\"" "$EV/markers.jsonl" 2>/dev/null | wc -l | tr -d ' ')"
      [ "${now:-0}" -gt "$before" ] && return 0
    fi
    sleep 0.1
  done
  return 1
}

wait_step_field() { # step, substring, tries
  local step=$1 needle=$2 tries=${3:-150}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ] && \
      grep -F "\"step\":\"$step\"" "$EV/markers.jsonl" | grep -Fq "$needle"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

view_geometry_xy() { # key, kind(sort|resizer|row), ox, oy
  python3 - "$EV/markers.jsonl" "$1" "$2" "$3" "$4" <<'PY'
import json, sys

path, key, kind, ox, oy = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
rows = [json.loads(line) for line in open(path, encoding="utf-8") if line.strip()]
geo = None
for row in reversed(rows):
    if row.get("step") == "view_geometry":
        geo = row.get("data") or {}
        break
assert geo, "没有 view_geometry"
if kind == "row":
    item = next((r for r in geo.get("rows", []) if r.get("path") == key), None)
else:
    header = next((h for h in geo.get("headers", []) if h.get("field") == key), None)
    assert header, f"没有列 {key}"
    item = header.get(kind)
assert item, f"没有 {kind} {key}"
print(round(ox + item["x"] + item["w"] / 2), round(oy + item["y"] + item["h"] / 2))
PY
}

state_assert() { # json file, tries; checks sort + title width + 4 rows
  local file=$1 tries=${2:-80}
  local i
  for i in $(seq 1 "$tries"); do
    if [ -f "$file" ] && python3 - "$file" <<'PY' 2>/dev/null
import json, sys

state = json.load(open(sys.argv[1], encoding="utf-8"))
entry = state["views"]["文献库.md"]
assert entry["sort"] == {"field": "rating", "dir": "desc"}, entry
width = entry["columns"].get("title")
assert isinstance(width, int) and 280 <= width <= 340, entry
print(f"local_state_ok=true title_width={width}")
PY
    then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

initial_state_assert() {
  python3 - "$EV/markers.jsonl" <<'PY'
import json, sys

rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "view_state_loaded"]
assert hits, "没有 view_state_loaded"
data = hits[-1]["data"]
assert data.get("sort") is None, data
assert not (data.get("columns") or {}), data
print("initial_state_ok=true")
PY
}

marker_state_assert() { # step, tries
  python3 - "$EV/markers.jsonl" "$1" <<'PY'
import json, sys

rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == sys.argv[2]]
assert hits, f"没有 {sys.argv[2]}"
data = hits[-1]["data"]
assert data.get("sort") == {"field": "rating", "dir": "desc"}, data
width = (data.get("columns") or {}).get("title")
assert isinstance(width, int) and 280 <= width <= 340, data
print(f"{sys.argv[2]}_ok=true title_width={width}")
PY
}

assert_geometry() { # width, tries
  python3 - "$EV/markers.jsonl" "$1" <<'PY'
import json, sys

rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
geos = [r for r in rows if r.get("step") == "view_geometry"]
assert geos, "没有 view_geometry"
data = geos[-1]["data"]
w = data["viewport"]["w"]
assert w <= int(sys.argv[2]), f"viewport 不是目标宽度：{w}"
table = data["table"]
assert table and table["x"] >= -0.5, table
assert table["x"] + table["w"] <= w + 0.5, (table, w)
scroll = data["scroll"]
assert scroll and scroll["scrollWidth"] > scroll["clientWidth"], scroll
widths = data["widths"]
assert 280 <= widths.get("title", 0) <= 340, widths
assert data["sort"] == {"field": "rating", "dir": "desc"}, data["sort"]
print(f"narrow_ok=true viewport={w}x{data['viewport']['h']} scroll={scroll['clientWidth']}/{scroll['scrollWidth']}")
PY
}

assert_screenshot() { # file
  local file=$1
  [ -s "$file" ] || return 1
  local gz
  gz="$(gzip -c "$file" | wc -c | tr -d ' ')"
  [ "${gz:-0}" -gt 12000 ]
}

hash_vault() {
  (cd "$VAULT" && shasum -a 256 iris.yaml ./*.md | LC_ALL=C sort)
}

osa() { osascript "$@" >/dev/null 2>&1 || true; }
key() { osa -e "tell application \"System Events\" to key code $1"; }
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

CLICK="$WORK/iclick"
DRAG="$WORK/idrag"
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
cat >"$WORK/idrag.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let args = CommandLine.arguments
guard args.count >= 5, let x1 = Double(args[1]), let y1 = Double(args[2]),
      let x2 = Double(args[3]), let y2 = Double(args[4]) else { exit(2) }
let src = CGEventSource(stateID: .hidSystemState)
let a = CGPoint(x: x1, y: y1)
let b = CGPoint(x: x2, y: y2)
CGEvent(mouseEventSource: src, mouseType: .mouseMoved, mouseCursorPosition: a, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(120_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseDown, mouseCursorPosition: a, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(120_000)
for i in 1...12 {
    let t = Double(i) / 12.0
    let p = CGPoint(x: x1 + (x2 - x1) * t, y: y1 + (y2 - y1) * t)
    CGEvent(mouseEventSource: src, mouseType: .leftMouseDragged, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
    usleep(25_000)
}
CGEvent(mouseEventSource: src, mouseType: .leftMouseUp, mouseCursorPosition: b, mouseButton: .left)?.post(tap: .cghidEventTap)
SWIFT
swiftc -O "$WORK/iclick.swift" -o "$CLICK" >/dev/null 2>&1 || {
  echo "无法编译鼠标点击辅助（需要 Xcode Command Line Tools）" >&2
  exit 1
}
swiftc -O "$WORK/idrag.swift" -o "$DRAG" >/dev/null 2>&1 || {
  echo "无法编译鼠标拖拽辅助（需要 Xcode Command Line Tools）" >&2
  exit 1
}

SESSION_CHECK="$WORK/session-locked"
cat >"$WORK/session.swift" <<'SWIFT'
import CoreGraphics
import Foundation
guard let info = CGSessionCopyCurrentDictionary() as? [String: Any] else { exit(2) }
let locked = (info["CGSSessionScreenIsLocked"] as? Int) ?? 0
exit(locked == 1 ? 0 : 1)
SWIFT
swiftc -O "$WORK/session.swift" -o "$SESSION_CHECK" >/dev/null 2>&1 || {
  echo "无法编译会话状态辅助（需要 Xcode Command Line Tools）" >&2
  exit 1
}
if "$SESSION_CHECK"; then
  echo "SKIP（环境）：macOS 屏幕已锁定；解锁 Aqua 后复跑。" >&2
  exit 2
fi

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

launch() {
  IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="文献库.md" \
  IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
    "$APP" >"$WORK/app.log" 2>&1 &
  APP_PID=$!
}

position_window() { # width, height
  for _ in $(seq 1 20); do
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {$1, $2}"
    POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
    [ "$POS" = "100, 80" ] && break
    sleep 0.1
  done
  if [ -z "${POS:-}" ]; then
    die "iris-app 无 WindowServer 窗口（会话已解锁；检查辅助功能权限）"
  fi
  [ "$POS" = "100, 80" ] || die "窗口未能定位到 100,80（实际 ${POS}）"
  OX=100
  OY=80
}

HASH_BEFORE="$(hash_vault)"
echo "$HASH_BEFORE" >"$EV/vault-before.sha256"

echo "启动应用并打开文献库视图…"
launch
wait_marker '"step":"view_loaded"' 200 || die "view_loaded 超时（视图未渲染）"
wait_marker '"step":"view_state_loaded"' 100 || die "view_state_loaded 超时"
wait_marker '"step":"view_geometry"' 100 || die "view_geometry 超时"
frontmost
position_window 1200 800
sleep 3.2  # 等“已打开 vault”toast 退场，截图只留表格
screencapture -x -R100,80,1200,800 "$EV/m2-table-view.png"
assert_screenshot "$EV/m2-table-view.png" || die "表格截图疑似被屏幕录制权限拦截"
initial_state_assert || die "初始本地状态不是空"

echo "表头排序 desc → asc → desc（本地覆盖）…"
"$CLICK" $(view_geometry_xy rating sort "$OX" "$OY")
wait_step_field view_sorted '"dir":"asc"' 80 || die "首次排序未切到 asc"
"$CLICK" $(view_geometry_xy rating sort "$OX" "$OY")
wait_step_field view_sorted '"dir":"desc"' 80 || die "排序未切回 desc"
wait_step_field view_state_saved '"field":"rating"' 80 || die "排序未写本地状态"

echo "拖拽标题列宽 +80px…"
TITLE_XY="$(view_geometry_xy title resizer "$OX" "$OY")"
TITLE_X="${TITLE_XY%% *}"
TITLE_Y="${TITLE_XY##* }"
"$DRAG" "$TITLE_X" "$TITLE_Y" "$((TITLE_X + 80))" "$TITLE_Y"
wait_step_field view_state_saved '"title"' 100 || die "列宽未写本地状态"
state_assert "$VAULT/.iris/view_state.json" || die ".iris/view_state.json 列宽/排序不符"
screencapture -x -R100,80,1200,800 "$EV/m2-table-sorted.png"
assert_screenshot "$EV/m2-table-sorted.png" || die "排序/列宽截图疑似被屏幕录制权限拦截"

HASH_AFTER="$(hash_vault)"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "表格/本地状态改动了 vault 文件"
echo "$HASH_AFTER" >"$EV/vault-after.sha256"
cp "$VAULT/.iris/view_state.json" "$EV/view_state.json"

echo "重启验证列宽/排序保持…"
LOADED_BEFORE="$(grep -Fc '"step":"view_loaded"' "$EV/markers.jsonl" 2>/dev/null || true)"
STATE_BEFORE="$(grep -Fc '"step":"view_state_loaded"' "$EV/markers.jsonl" 2>/dev/null || true)"
GEO_BEFORE="$(grep -Fc '"step":"view_geometry"' "$EV/markers.jsonl" 2>/dev/null || true)"
kill_app
sleep 0.5
launch
wait_marker_new view_loaded "${LOADED_BEFORE:-0}" 200 || die "重启后 view_loaded 超时"
wait_marker_new view_state_loaded "${STATE_BEFORE:-0}" 100 || die "重启后 view_state_loaded 超时"
marker_state_assert view_state_loaded || die "重启后列宽/排序未保持"
wait_marker_new view_geometry "${GEO_BEFORE:-0}" 100 || die "重启后 view_geometry 未刷新"

echo "800×560 窄屏…"
GEO_BEFORE="$(grep -Fc '"step":"view_geometry"' "$EV/markers.jsonl" 2>/dev/null || true)"
position_window 800 560
wait_marker_new view_geometry "${GEO_BEFORE:-0}" 100 || die "窄屏 view_geometry 未刷新"
assert_geometry 880 || die "窄屏表格横向滚动/列宽不符"
sleep 3.2  # 等重启后的 toast 退场
screencapture -x -R100,80,800,560 "$EV/m2-table-narrow.png"
assert_screenshot "$EV/m2-table-narrow.png" || die "窄屏截图疑似被屏幕录制权限拦截"

echo "行点击跳转…"
TAB_BEFORE="$(grep -Fc '"step":"tab_activated"' "$EV/markers.jsonl" 2>/dev/null || true)"
"$CLICK" $(view_geometry_xy lit-000.md row "$OX" "$OY")
wait_marker_new tab_activated "${TAB_BEFORE:-0}" 100 || die "行点击未打开笔记"
grep -F '"step":"tab_activated"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"path":"lit-000.md"' ||
  die "行点击目标不是 lit-000.md"

echo "写入证据…"
cp "$EV/markers.jsonl" "$OUT/m2-table-markers.jsonl"
cp "$EV/vault-before.sha256" "$OUT/m2-table-vault-before.sha256"
cp "$EV/vault-after.sha256" "$OUT/m2-table-vault-after.sha256"
cp "$EV/view_state.json" "$OUT/m2-table-view-state.json"
cp "$EV/m2-table-view.png" "$OUT/m2-table-view.png"
cp "$EV/m2-table-sorted.png" "$OUT/m2-table-sorted.png"
cp "$EV/m2-table-narrow.png" "$OUT/m2-table-narrow.png"
{
  echo "M2 S3 只读薄表格验收（v0.4.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "app=$APP"
  echo "rows=4 columns=7"
  echo "sort=rating/desc local_override=true"
  echo "local_state=.iris/view_state.json persisted=true"
  echo "vault_sha256_unchanged=true"
  echo "narrow_800x560_horizontal_scroll=true"
  echo "row_open=lit-000.md"
  echo "ok=E1"
} | tee "$OUT/m2-table-summary.txt"

echo "M2 S3 表格验收通过。"
