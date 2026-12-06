#!/usr/bin/env bash
# S3 / 属性面板验收（macOS）：真实应用 + 真实键鼠 + 磁盘/审计。
#
# 覆盖：
#   1. ⌘⇧B 打开右栏 → 属性 tab 载入字段（properties_loaded）；
#   2. 编辑 text/number/select/multi_select → property_set 标记 + 磁盘
#      frontmatter 注释/顺序/未知键逐字节保留；
#   3. 非法值就地拦截（无 property_set、磁盘不变）；
#   4. 无 type 笔记类型引导 → property_type_chosen → 字段出现；
#   5. 单步撤销写回旧值（property_undo）；
#   6. 880px 窄屏右栏收起截图。
#
# 用法：bash scripts/accept-m1b-properties.sh
# 前提：pnpm tauri build --debug --no-bundle；辅助功能权限（System Events）。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m1b-properties)"
mkdir -p "$VAULT" "$EV" "$OUT"

# 语料：注释 + 未知键用于字节保留断言
cat >"$VAULT/iris.yaml" <<'YAML'
dialect: 1
types:
  source:
    properties:
      title: { type: text, label: 标题 }
      year: { type: number, label: 年份 }
      status: { type: select, label: 状态, options: [待读, 在读, 已读] }
      tags: { type: multi_select, label: 标签 }
plugins:
  enabled: []
YAML
cat >"$VAULT/a.md" <<'MD'
---
# 文献元数据
type: source        # 笔记类型
title: 样例
my_plugin_note: 保留我
---
正文段落。
MD
# 无 frontmatter 文档：类型引导入口
printf '正文。\n' >"$VAULT/b.md"

EXPECTED_HEAD='---
# 文献元数据
type: source        # 笔记类型'

wait_marker() { # fixed string, tries(0.1s)
  local pattern=$1 tries=${2:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ] && grep -Fq "$pattern" "$EV/markers.jsonl"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

marker_count() { # fixed string
  if [ -f "$EV/markers.jsonl" ]; then
    grep -Fc "$1" "$EV/markers.jsonl" 2>/dev/null || true
  else
    echo 0
  fi
}

geometry_xy() { # kind(field|button), key
  python3 - "$EV/markers.jsonl" "$1" "$2" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
geos = [r for r in rows if r.get("step") == "properties_geometry"]
assert geos, "没有 properties_geometry"
for geo in reversed(geos):
    data = geo["data"]
    items = data["fields"] if sys.argv[2] == "field" else data["buttons"]
    for item in items:
        if item.get("key") == sys.argv[3]:
            print(round(100 + item["x"] + item["w"] / 2), round(80 + item["y"] + item["h"] / 2))
            raise SystemExit(0)
raise SystemExit(f"没有 {sys.argv[2]} {sys.argv[3]}")
PY
}

click_field() { # key
  # shellcheck disable=SC2046
  "$CLICK" $(geometry_xy field "$1")
  sleep 0.2
}

click_button() { # key
  # shellcheck disable=SC2046
  "$CLICK" $(geometry_xy button "$1")
  sleep 0.3
}

click_below_field() { # key, dy
  local xy x y
  xy="$(geometry_xy field "$1")"
  x="${xy%% *}"
  y="${xy##* }"
  "$CLICK" "$x" "$((y + $2))"
  sleep 0.3
}

wait_geometry_doc() { # doc
  for _ in $(seq 1 40); do
    if [ -f "$EV/markers.jsonl" ] && \
      grep -F '"step":"properties_geometry"' "$EV/markers.jsonl" | tail -1 | grep -Fq "\"doc\":\"$1\""; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

wait_property_set() { # key, before_count
  local key=$1 before=$2
  for _ in $(seq 1 40); do
    if [ "$(marker_count '"step":"property_set"')" -gt "$before" ]; then
      grep -F '"step":"property_set"' "$EV/markers.jsonl" | tail -1 | grep -Fq "\"key\":\"$key\"" && return 0
    fi
    sleep 0.1
  done
  return 1
}

assert_buffer() { # key, needle
  python3 - "$EV/markers.jsonl" "$1" "$2" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "property_buffer_synced" and r.get("data", {}).get("key") == sys.argv[2]]
assert hits, f"没有 {sys.argv[2]} 的活动缓冲同步 marker"
assert sys.argv[3] in hits[-1]["data"].get("text", ""), hits[-1]["data"].get("text", "")
PY
}

osa() { osascript "$@" >/dev/null 2>&1 || true; }
key() { osa -e "tell application \"System Events\" to key code $1"; }
key_cmd() { osa -e "tell application \"System Events\" to key code $1 using command down"; }

frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}

ax_click() { # button title
  osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to click (first button of window 1 whose title is \"$1\")" >/dev/null 2>&1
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

# 真实鼠标点击（CGEvent）：tab 切换与坐标兜底。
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

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

echo "启动应用…"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="a.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!

wait_marker '"step":"editor_ready"' 200 || die "editor_ready 超时"
frontmost

# 固定窗口（属性 tab 与输入焦点序随版式稳定）
for _ in $(seq 1 20); do
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
  POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
  [ "$POS" = "100, 80" ] && break
  sleep 0.1
done
[ "$POS" = "100, 80" ] || die "窗口未能定位到 100,80（实际 ${POS}）"
sleep 0.3

# 1) ⌘⇧B 打开右栏 → 点击「属性」tab → 字段载入
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
wait_marker '"step":"backlinks_toggled"' 40 || die "⌘⇧B 未打开面板"
TAB_CLICKED=0
for x in 1250 1256 1240 1262; do
  "$CLICK" "$x" 124
  if wait_marker '"step":"properties_loaded"' 12; then
    TAB_CLICKED=1
    break
  fi
done
[ "$TAB_CLICKED" = "1" ] || die "点击属性 tab 未载入字段"
grep -F '"step":"properties_loaded"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"count":3' ||
  die "属性数应为 3（type/title/my_plugin_note）"
wait_geometry_doc a.md || die "属性字段几何未输出"
screencapture -x -R80,80,1240,810 "$EV/panel.png"

# 2) text 字段：点击标题输入 → 改值 → Enter 提交
click_field title
key_cmd 0 && key 51 && sleep 0.1
osa -e 'tell application "System Events" to keystroke "NewTitle"'
key 36
wait_property_set title 0 || die "title 未提交"
grep -F '"step":"property_set"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"key":"title"' ||
  die "property_set 键不是 title"
assert_buffer title "title: NewTitle" || die "title 写后活动缓冲未同步"

# 3) 非法值：年份输入 abc → Enter → 不落盘
click_field year
SET_BEFORE="$(marker_count '"step":"property_set"')"
osa -e 'tell application "System Events" to keystroke "abc"'
key 36
sleep 0.5
SET_AFTER="$(marker_count '"step":"property_set"')"
[ "$SET_BEFORE" = "$SET_AFTER" ] || die "非法值触发了写入（$SET_BEFORE → ${SET_AFTER}）"
screencapture -x -R1060,80,240,800 "$EV/invalid.png"

# 4) number 字段：清空后输入 2018 → Enter
key_cmd 0 && key 51 && sleep 0.1
osa -e 'tell application "System Events" to keystroke "2018"'
key 36
wait_property_set year "$SET_BEFORE" || die "year 未提交"
grep -F '"step":"property_set"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"key":"year"' ||
  die "property_set 键不是 year"
assert_buffer year "year: 2018" || die "year 写后活动缓冲未同步"

# 5) select 字段：点击下拉 → 下一项 → Enter
SET_BEFORE="$(marker_count '"step":"property_set"')"
# 原生 select：点击打开菜单 → 点第二项（+24px）→ 点标题失焦提交
click_field status
click_below_field status 24
click_field title
wait_property_set status "$SET_BEFORE" || die "status 未提交"
grep -F '"step":"property_set"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"key":"status"' ||
  die "property_set 键不是 status"
assert_buffer status "status: 待读" || die "status 写后活动缓冲未同步"

# 6) multi_select：点击标签输入 → 输入 → Enter 追加
SET_BEFORE="$(marker_count '"step":"property_set"')"
click_field tags
osa -e 'tell application "System Events" to keystroke "focus"'
key 36
wait_property_set tags "$SET_BEFORE" || die "tags 未提交"
grep -F '"step":"property_set"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"key":"tags"' ||
  die "property_set 键不是 tags"
assert_buffer tags "tags: [focus]" || die "tags 写后活动缓冲未同步"

# 磁盘断言：注释/顺序/未知键保留，四键已写入
python3 - "$VAULT/a.md" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
assert text.startswith("---\n# 文献元数据\ntype: source        # 笔记类型\n"), text
assert "my_plugin_note: 保留我" in text, text
assert "title: NewTitle" in text, text
assert "year: 2018" in text, text
assert "status: " in text, text
assert "focus" in text, text
# 顺序：type → title → my_plugin_note 保持
head = text.split("---\n")[1]
assert head.index("type:") < head.index("title:") < head.index("my_plugin_note:"), head
print("磁盘 frontmatter 断言通过")
PY
screencapture -x -R80,80,1240,810 "$EV/edited.png"

# 7) 单步撤销：toast「撤销」写回旧值
UNDO_OK=0
if ax_click "撤销"; then
  wait_marker '"step":"property_undo"' 40 && UNDO_OK=1
fi
if [ "$UNDO_OK" != "1" ]; then
  # 坐标兜底：toast 在底部居中，动作按钮在右侧
  for x in 770 740 800; do
    "$CLICK" "$x" 816
    if wait_marker '"step":"property_undo"' 20; then
      UNDO_OK=1
      break
    fi
  done
fi
[ "$UNDO_OK" = "1" ] || die "单步撤销未生效"
grep -F '"step":"property_undo"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"key":"tags"' ||
  die "撤销目标不是最近一次写入（tags）"
python3 - "$VAULT/a.md" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
assert "tags:" not in text, text
assert "title: NewTitle" in text and "year: 2018" in text and "status: 待读" in text, text
PY

# 8) 类型引导：点击文件树第二行 b.md（无 frontmatter）→ 选类型 → 设置
BFILE_XY="$(python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
geo = [r for r in rows if r.get("step") == "file_tree_geometry" and r.get("data", {}).get("fileRow")][-1]["data"]
r = geo["fileRow"]
print(round(100 + r["x"] + r["w"] / 2), round(80 + r["y"] + r["h"] + r["h"] / 2))
PY
)"
# shellcheck disable=SC2086
"$CLICK" $BFILE_XY
TAB_OK=0
for _ in $(seq 1 40); do
  if grep -F '"step":"tab_activated"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"path":"b.md"'; then
    TAB_OK=1
    break
  fi
  sleep 0.1
done
[ "$TAB_OK" = "1" ] || die "b.md 未打开"
# 属性 tab 通常保持选中；若焦点/布局漂移，点一次 tab 但不要用计数判断
for x in 1250 1256 1240 1262; do
  "$CLICK" "$x" 124
  for _ in $(seq 1 12); do
    if grep -F '"step":"properties_loaded"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"doc":"b.md"'; then
      break 2
    fi
    sleep 0.1
  done
done
grep -F '"step":"properties_loaded"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"doc":"b.md"' ||
  die "b.md 属性未载入"
wait_geometry_doc b.md || die "b.md 属性字段几何未输出"
click_field type
click_below_field type 24
click_button type_confirm
wait_marker '"step":"property_type_chosen"' 40 || die "类型引导未写入 type"
screencapture -x -R80,80,1240,810 "$EV/type-bootstrap.png"
grep -F '"step":"property_type_chosen"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"type":"source"' ||
  die "写入的类型不是 source"
python3 - "$VAULT/b.md" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
assert text.startswith("---\ntype: source\n---\n"), text
assert "正文。" in text, text
PY

# 9) 窄屏：≤880px 右栏收起
osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {880, 800}"
sleep 0.5
screencapture -x -R80,80,940,810 "$EV/narrow.png"

# 证据汇总
cp "$EV/markers.jsonl" "$OUT/m1b-properties-markers.jsonl" 2>/dev/null || true
for shot in panel invalid edited type-bootstrap narrow; do
  [ -f "$EV/$shot.png" ] && cp "$EV/$shot.png" "$OUT/m1b-properties-$shot.png"
done
cp "$VAULT/a.md" "$OUT/m1b-properties-a-final.md" 2>/dev/null || true
cp "$VAULT/b.md" "$OUT/m1b-properties-b-final.md" 2>/dev/null || true

echo "通过：属性面板 E1（字段载入/四类编辑/非法值拦截/类型引导/撤销/窄屏）"
