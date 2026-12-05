#!/usr/bin/env bash
# S6-1 curated acceptance corpus 工作流验收（macOS）：样例库 + 真实应用。
#
# 覆盖（S6 §4.1 / DoD 1-3，demo 口径）：
#   1. 29 条真实解析链接/反链往返（24 块引用 + 2 嵌入 + 3 文档链接）；
#   2. 反链面板两端可见、点击定位来源；
#   3. 目标编辑不刷新快照（历史快照保留）；
#   4. 现场工作流：冻结新块 → `[[` 补全插入块引用 → 反链 +1、磁盘标准 Markdown。
#   注意：语料是仓库内人工构造的样例，不是真实个人 dogfood；后者顺延 M4。
#
# 用法：bash scripts/accept-s6-dogfood.sh
# 前置：pnpm tauri build --debug --no-bundle
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-s6-dogfood)"
mkdir -p "$OUT"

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
wait_marker_n() {
  local file=$1 pattern=$2 want=$3 tries=${4:-150}
  for _ in $(seq 1 "$tries"); do
    [ -f "$file" ] && [ "$(grep -Fc "$pattern" "$file" 2>/dev/null || true)" -ge "$want" ] && return 0
    sleep 0.1
  done
  return 1
}
kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; rm -rf "$WORK"' EXIT

[ -x "$APP" ] || { echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2; exit 1; }
[ -d "$ROOT/dogfood/m1a" ] || { echo "缺 dogfood/m1a 摘录库" >&2; exit 1; }

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

fix_window() {
  for _ in $(seq 1 20); do
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
    POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
    [ "$POS" = "100, 80" ] && break
    sleep 0.1
  done
  [ "$POS" = "100, 80" ] || die "窗口定位失败"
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
usleep(120_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseDown, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(90_000)
CGEvent(mouseEventSource: src, mouseType: .leftMouseUp, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
SWIFT
swiftc -O "$WORK/iclick.swift" -o "$CLICK" >/dev/null 2>&1 || {
  echo "无法编译鼠标辅助" >&2; exit 1;
}

quick_open() { # 查询（Enter 打开；首回车可能被吞，重试）
  osa -e 'tell application "System Events" to keystroke "p" using command down'
  sleep 0.5
  osa -e "tell application \"System Events\" to keystroke \"$1\""
  sleep 0.6
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.3
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.5
}

palette_run() { # 查询（命令面板）
  osa -e 'tell application "System Events" to keystroke "k" using command down'
  sleep 0.5
  osa -e "tell application \"System Events\" to keystroke \"$1\""
  sleep 0.6
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.3
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.5
}

# 真实键事件注入任意 Unicode（含 CJK）：CGEvent keyboardSetUnicodeString。
ITYPE="$WORK/itype"
cat >"$WORK/itype.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let text = CommandLine.arguments[1]
let src = CGEventSource(stateID: .hidSystemState)
for ch in text.unicodeScalars {
    var u = Array(String(ch).utf16)
    let down = CGEvent(keyboardEventSource: src, virtualKey: 0, keyDown: true)!
    down.keyboardSetUnicodeString(stringLength: u.count, unicodeString: &u)
    down.post(tap: .cghidEventTap)
    let up = CGEvent(keyboardEventSource: src, virtualKey: 0, keyDown: false)!
    up.keyboardSetUnicodeString(stringLength: u.count, unicodeString: &u)
    up.post(tap: .cghidEventTap)
    usleep(40_000)
}
SWIFT
swiftc -O "$WORK/itype.swift" -o "$ITYPE" >/dev/null 2>&1 || {
  echo "无法编译 Unicode 输入辅助" >&2; exit 1;
}

quick_open_cjk() { # 中文查询（⌘P + Unicode 键事件）
  osa -e 'tell application "System Events" to keystroke "p" using command down'
  sleep 0.5
  "$ITYPE" "$1"
  sleep 0.8
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.3
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.5
}

# --- dogfood vault（真实摘录库的副本 + 一段未冻结的新素材）---
VAULT="$WORK/vault"
cp -R "$ROOT/dogfood/m1a" "$VAULT"
printf '\n补充联想：把优化墙的教训推广到训练稳定性与学习率调度。\n' \
  >>"$VAULT/文献/Attention-Is-All-You-Need.md"
HASH_LIT_BEFORE="$(shasum -a 256 "$VAULT/文献/ResNet.md" | cut -d' ' -f1)"
OTHER_HASH_BEFORE="$(cd "$VAULT" && find . -type f -name '*.md' \
  ! -name 'Attention-Is-All-You-Need.md' ! -name '长上下文方法综述.md' \
  -exec shasum -a 256 {} \; | sort)"
EV="$WORK/ev"
mkdir -p "$EV" "$WORK/audit"

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" \
IRIS_TEST_DOC="我的笔记/长上下文方法综述.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
frontmost

wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || die "editor_ready 超时"
wait_marker "$EV/markers.jsonl" '"step":"links_for_source"' 150 || die "links_for_source 未送达"

# 1) 精确 29 条链接（24 块引用 + 2 嵌入 + 3 文档），全 ok。
python3 - "$EV/markers.jsonl" <<'PY'
import collections, json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "links_for_source":
        rows.append(row["data"])
d = rows[-1]
links = d["links"]
assert len(links) == 29, f"链接数不符：{len(links)}"
kinds = collections.Counter(l["kind"] for l in links)
assert kinds == {"block": 24, "embed": 2, "doc": 3}, kinds
assert all(l["status"] == "ok" for l in links), [l for l in links if l["status"] != "ok"]
print("curated corpus links:", len(links), "kinds:", dict(kinds))
PY

fix_window
screencapture -x -R80,80,1240,810 "$EV/note.png"

# 2) 打开文献笔记（⌘P）→ 反链面板两端可见（≥5 条指向本篇的块引用）。
quick_open "Attention"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 2 200 || die "文献笔记未打开"
os_a() { osa "$@"; }
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
if ! wait_marker "$EV/markers.jsonl" '"step":"backlinks_toggled"' 60; then
  frontmost
  palette_run "toggleBacklinks"
  wait_marker "$EV/markers.jsonl" '"step":"backlinks_toggled"' 60 || die "反链面板未打开"
fi
wait_marker "$EV/markers.jsonl" '"step":"backlinks_loaded"' 2 80 || die "反链未加载"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "backlinks_loaded":
        rows.append(row["data"])
d = rows[-1]
assert d["count"] >= 5, d
assert d["groups"] >= 1, d
print("backlinks:", d["count"], "groups:", d["groups"])
PY
screencapture -x -R80,80,1240,810 "$EV/backlinks.png"

# 3) 点击反链 → 跳回摘录笔记并定位来源块。
CLICKED=0
for y in 260 275 245 290 305 230; do
  "$CLICK" 1110 "$y"
  if wait_marker "$EV/markers.jsonl" '"step":"backlink_located"' 18; then CLICKED=1; break; fi
done
[ "$CLICKED" = "1" ] || die "点击反链未定位来源"
grep -F '"step":"backlink_located"' "$EV/markers.jsonl" | tail -1 |
  grep -Fq '长上下文方法综述.md' || die "定位目标不是摘录笔记"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 3 120 || die "摘录笔记未回到"

# 4) 目标编辑不刷新快照：外部改写 att03 块文本，历史快照保持。
SNAP_BEFORE="$(python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
last = {}
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "links_for_source":
        for l in row["data"]["links"]:
            if l["target_block"] == "att03":
                last = l
print(last.get("snapshot", ""))
PY
)"
[ -n "$SNAP_BEFORE" ] || die "缺 att03 快照基线"
quick_open "Attention"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 4 200 || die "文献笔记未打开（二）"
python3 - "$VAULT/文献/Attention-Is-All-You-Need.md" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
s = s.replace("缩放点积注意力的设计细节决定了数值稳定性", "缩放点积注意力的设计细节（修订：补上 head 维度讨论）决定了数值稳定性")
open(p, "w", encoding="utf-8").write(s)
PY
sleep 1.5
SNAP_AFTER="$(python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
last = {}
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "links_for_source":
        for l in row["data"]["links"]:
            if l["target_block"] == "att03":
                last = l
print(last.get("snapshot", ""))
PY
)"
[ "$SNAP_BEFORE" = "$SNAP_AFTER" ] || die "目标编辑刷新了快照：'$SNAP_BEFORE' vs '$SNAP_AFTER'"

# 5) 现场工作流：光标到文末新素材块 → 冻结 → 记录新 ID。
frontmost
osa -e 'tell application "System Events" to key code 125 using command down'
sleep 0.4
palette_run "freeze"
wait_marker "$EV/markers.jsonl" '"step":"block_freeze"' 80 || die "冻结未执行"
NEW_ID="$(python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
last = ""
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "block_freeze":
        last = row["data"].get("block_id", "")
print(last)
PY
)"
[ -n "$NEW_ID" ] || die "未取到新冻结 ID"
grep -Fq "$NEW_ID" "$VAULT/文献/Attention-Is-All-You-Need.md" || die "冻结 ID 未落盘"

# 6) 回到摘录笔记，`[[联想` 补全插入块引用（标准 Markdown，不落 wikilink）。
quick_open_cjk "长上下文"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 5 200 || die "摘录笔记未打开（二）"
NOTE="$VAULT/我的笔记/长上下文方法综述.md"
insert_ref() {
  for attempt in 1 2; do
    frontmost
    osa -e 'tell application "System Events" to key code 125 using command down'
    sleep 0.6
    "$ITYPE" "[["
    sleep 0.6
    "$ITYPE" "联想"
    sleep 1.6
    osa -e 'tell application "System Events" to key code 36'
    sleep 0.5
    osa -e 'tell application "System Events" to key code 36'
    # 异步插入 + 自动保存：等待落盘最长 5s
    for _ in $(seq 1 25); do
      grep -Fq "$NEW_ID" "$NOTE" && return 0
      sleep 0.2
    done
    # 清理本轮残留（键入字符与回车换行），再试一次
    for _ in 1 2 3 4 5 6 7 8; do
      osa -e 'tell application "System Events" to keystroke "z" using command down'
    done
    sleep 0.5
  done
  return 1
}
insert_ref || {
  echo "--- 摘录笔记尾部 ---" >&2; tail -5 "$NOTE" >&2
  die "补全插入的引用未落盘（${NEW_ID}）"
}
grep -Fq "$NEW_ID" "$NOTE" || {
  echo "--- 摘录笔记尾部 ---" >&2; tail -5 "$NOTE" >&2
  die "补全插入的引用未落盘（${NEW_ID}）"
}
grep -Fq "](" "$NOTE" || die "落盘不是标准 Markdown"
python3 - "$NOTE" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
assert "]]" not in text, "磁盘出现 wikilink 闭合符"
for line in text.splitlines():
    if "[[" in line:
        raise SystemExit(f"磁盘残留触发符：{line}")
print("insert ok")
PY
sleep 1.0
python3 - "$EV/markers.jsonl" "$NEW_ID" <<'PY'
import json, sys
new_id = sys.argv[2]
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") in ("links_for_source", "links_after_change") and "links" in row.get("data", {}):
        rows.append(row["data"])
assert rows, "无链接标记"
latest = rows[-1]
links = latest["links"]
assert len(links) == 30, len(links)
assert any(l.get("target_block") == new_id for l in links), f"新引用未入索引：{new_id}"
print("links after insert:", len(links), "new ref ok")
PY
screencapture -x -R80,80,1240,810 "$EV/after-insert.png"

# 7) 摘录库其余文件零写入（只允许 Attention 与综述笔记的预期修订）。
HASH_LIT_AFTER="$(shasum -a 256 "$VAULT/文献/ResNet.md" | cut -d' ' -f1)"
[ "$HASH_LIT_BEFORE" = "$HASH_LIT_AFTER" ] || die "无关文献被写入"
OTHER_HASH_AFTER="$(cd "$VAULT" && find . -type f -name '*.md' \
  ! -name 'Attention-Is-All-You-Need.md' ! -name '长上下文方法综述.md' \
  -exec shasum -a 256 {} \; | sort)"
[ "$OTHER_HASH_BEFORE" = "$OTHER_HASH_AFTER" ] || die "预期之外的文件被改写"

kill_app
cat "$EV/markers.jsonl" >"$OUT/m1a-s6-dogfood.jsonl"
cp "$EV/note.png" "$OUT/m1a-s6-note.png"
cp "$EV/backlinks.png" "$OUT/m1a-s6-backlinks.png"
cp "$EV/after-insert.png" "$OUT/m1a-s6-after-insert.png"
cat >"$OUT/m1a-s6-dogfood-disk.txt" <<EOF
S6 curated acceptance corpus 工作流（E1，dogfood/m1a 样例库副本；非真实 dogfood）
初始链接精确 29（24 块引用 + 2 嵌入 + 3 文档，全 ok）
反链 ≥5（文献端可见，点击定位回摘录笔记）
目标编辑后 att03 快照保持：${SNAP_BEFORE}
现场冻结新块 ID=${NEW_ID}；键盘敲入 [[ 触发补全并插入引用，磁盘为标准 Markdown、无 wikilink
插入后链接总数精确 30
除 Attention 与综述笔记外，其余 Markdown 文件 hash 全部不变
ok=true
EOF

echo "S6 curated acceptance corpus 工作流验收通过（demo 口径）。"
echo "  $OUT/m1a-s6-dogfood.jsonl / note.png / backlinks.png / after-insert.png / dogfood-disk.txt"
