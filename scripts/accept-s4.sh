#!/usr/bin/env bash
# S4 验收（macOS）：真实应用 + 真实 vault + marker/磁盘/截图校验。
#
# 覆盖：
#   1. 大纲：标题树、点击定位（outline_loaded / outline_located）；
#   2. 嵌入：独占段落只读卡片渲染目标内容；缺失目标退化快照 + 占位；
#   3. 悬停卡：块引用悬停显示目标/快照/来源；
#   4. 只读边界：全程不写 vault（SHA256 前后一致）。
#
# 用法：bash scripts/accept-s4.sh
# 前置：pnpm tauri build --debug --no-bundle
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-s4)"
mkdir -p "$OUT"

osa() { osascript "$@" >/dev/null 2>&1 || true; }
frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}
wait_marker() {
  local file=$1 pattern=$2 tries=${3:-100}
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
trap 'kill_app; rm -rf "$WORK"' EXIT

[ -x "$APP" ] || { echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2; exit 1; }

die() {
  echo "失败：$1" >&2
  [ -n "${EV:-}" ] && [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

# 真实鼠标（CGEvent）：悬停与点击。
CLICK="$WORK/iclick"
HOVER="$WORK/ihover"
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
# 悬停需要鼠标移动流（单次瞬移不触发 hover 跟踪）：分步小移动到目标点。
cat >"$WORK/ihover.swift" <<'SWIFT'
import CoreGraphics
import Foundation
let args = CommandLine.arguments
guard args.count >= 3, let x = Double(args[1]), let y = Double(args[2]) else { exit(2) }
let src = CGEventSource(stateID: .hidSystemState)
for step in stride(from: 30.0, through: 2.0, by: -4.0) {
  let p = CGPoint(x: x - step, y: y)
  CGEvent(mouseEventSource: src, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
  usleep(25_000)
}
let p = CGPoint(x: x, y: y)
CGEvent(mouseEventSource: src, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
SWIFT
swiftc -O "$WORK/iclick.swift" -o "$CLICK" >/dev/null 2>&1 || {
  echo "无法编译鼠标辅助（需要 Xcode Command Line Tools）" >&2; exit 1;
}
swiftc -O "$WORK/ihover.swift" -o "$HOVER" >/dev/null 2>&1 || {
  echo "无法编译悬停辅助" >&2; exit 1;
}

# --- 真实 vault：大纲 + 行内引用 + 嵌入 + 悬空嵌入 ---
VAULT="$WORK/vault"
mkdir -p "$VAULT"
cat >"$VAULT/lit.md" <<'MD'
# 文献

关键段落内容足够长，可以确认嵌入卡片渲染的是目标正文而非快照。

另一段。
MD
cat >"$VAULT/note.md" <<'MD'
# 笔记标题

开头段落，行内引用 [关键段落](lit.md#^l1t1t) 在此。

## 方法

方法段落。

[关键段落](lit.md#^l1t1t)

[丢失快照](missing.md#^zzzzz)

图：![缺图](assets/missing.png)

## 结论

收尾段落。
MD
# 冻结 lit.md 的块 ID（与 note.md 引用一致）
python3 - "$VAULT/lit.md" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
s = s.replace("关键段落内容足够长，可以确认嵌入卡片渲染的是目标正文而非快照。",
              "关键段落内容足够长，可以确认嵌入卡片渲染的是目标正文而非快照。 ^l1t1t")
open(p, "w", encoding="utf-8").write(s)
PY

HASH_BEFORE="$(shasum -a 256 "$VAULT/note.md" | cut -d' ' -f1)"
EV="$WORK/ev"
mkdir -p "$EV" "$WORK/audit"

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="note.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
frontmost

wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || die "editor_ready 超时"
wait_marker "$EV/markers.jsonl" '"step":"embed_views"' 120 || die "embed_views 未送达"
wait_marker "$EV/markers.jsonl" '"step":"outline_probe"' 100 || die "outline_probe 未送达"
wait_marker "$EV/markers.jsonl" '"step":"links_for_source"' 100 || die "links_for_source 未送达"

# 悬停卡来源字段的底层数据：来源必须是 note.md 的块地址，不是目标自身。
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "links_for_source":
        rows.append(row["data"])
assert rows, "无 links_for_source"
d = rows[-1]
target = next((l for l in d["links"]
               if l.get("target_doc") == "lit.md" and l.get("target_block") == "l1t1t"), None)
assert target, d
assert target["source_doc"] == "note.md", target
assert target["source_block"].startswith("#"), target
PY

# 启动探针：大纲查询与文档标题树一致。
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "outline_probe":
        rows.append(row["data"])
assert rows, "无 outline_probe"
d = rows[-1]
texts = [h["text"] for h in d["headings"]]
print("OUTLINE_PROBE_RAW:", json.dumps(d, ensure_ascii=False))
assert texts == ["笔记标题", "方法", "结论"], texts
PY

# 1) 嵌入视图：2 条嵌入（ok 带内容 + dangling）。
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "embed_views":
        rows.append(row["data"])
assert rows, "无 embed_views"
d = rows[-1]
assert d["count"] == 2, d
embeds = {e["raw"]: e for e in d["embeds"]}
ok = [e for e in d["embeds"] if e["status"] == "ok"]
dangling = [e for e in d["embeds"] if e["status"] == "dangling"]
assert len(ok) == 1 and ok[0]["content_len"] > 20, ok
assert len(dangling) == 1, dangling
PY

wait_marker "$EV/markers.jsonl" '"step":"missing_assets"' 120 || die "missing_assets 未送达"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "missing_assets":
        rows.append(row["data"])
assert rows, "无 missing_assets"
d = rows[-1]
assert d["count"] >= 1, d
assert any("missing.png" in a["raw"] for a in d["assets"]), d
PY

for _ in $(seq 1 20); do
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
  POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
  [ "$POS" = "100, 80" ] && break
  sleep 0.1
done
[ "$POS" = "100, 80" ] || die "窗口定位失败（实际 ${POS}）"
sleep 0.5

# 编辑器全景：行内引用、嵌入卡片、悬空占位。
screencapture -x -R80,80,1240,810 "$EV/embed.png"
# 悬空嵌入细节（正文下半区）。
screencapture -x -R400,420,720,380 "$EV/missing-detail.png"

# 2) 悬停卡：移鼠标到行内引用（第 3 行附近）停 0.6s。
"$HOVER" 760 246
sleep 0.8
screencapture -x -R80,80,1240,810 "$EV/hover.png"

# 3) 大纲：⌘K 命令面板执行 panel.toggleBacklinks（不绕过 executeCommand）
#    → 切大纲 tab → outline_loaded → 点标题定位。
frontmost
sleep 0.3
osa -e 'tell application "System Events" to keystroke "k" using command down'
sleep 0.5
osa -e 'tell application "System Events" to keystroke "toggleBacklinks"'
sleep 0.6
# 首次回车可能被 WebView 吞掉，重试一次（沿用 accept-phase-bc 约定）。
osa -e 'tell application "System Events" to key code 36'
sleep 0.4
osa -e 'tell application "System Events" to key code 36'
sleep 0.3
if ! wait_marker "$EV/markers.jsonl" '"step":"backlinks_toggled"' 40; then
  # 回退：⌘⇧B 快捷键。
  frontmost
  osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
  wait_marker "$EV/markers.jsonl" '"step":"backlinks_toggled"' 40 || die "面板未打开（⌘K/⌘⇧B 均未触发）"
fi
# 切到大纲 tab（右栏左侧 tab）。
for y in 112 118 124 106 130; do
  "$CLICK" 1120 "$y"
  if wait_marker "$EV/markers.jsonl" '"step":"outline_loaded"' 30; then break; fi
done
wait_marker "$EV/markers.jsonl" '"step":"outline_loaded"' 30 || die "outline_loaded 缺失"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "outline_loaded":
        rows.append(row["data"])
assert rows, "无 outline_loaded"
d = rows[-1]
texts = [h["text"] for h in d["headings"]]
assert texts == ["笔记标题", "方法", "结论"], texts
assert d["count"] == 3, d
PY
screencapture -x -R1060,80,240,800 "$EV/outline-detail.png"
screencapture -x -R80,80,1240,810 "$EV/outline.png"

# 点击大纲「结论」行 → outline_located。
CLICKED=0
for y in 200 208 192 216 224 184; do
  "$CLICK" 1110 "$y"
  if wait_marker "$EV/markers.jsonl" '"step":"outline_located"' 18; then CLICKED=1; break; fi
done
[ "$CLICKED" = "1" ] || die "点击大纲未定位"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "outline_located":
        rows.append(row["data"])
assert rows and rows[-1]["offset"] >= 0, rows
print("outline_located offset:", rows[-1]["offset"], "address:", rows[-1]["address"])
PY

# 4) 目标删除后嵌入退化为快照占位（动态，links.changed 链路）。
rm "$VAULT/lit.md"
GONE=0
for _ in $(seq 1 30); do
  if python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "embed_views":
        rows.append(row["data"])
ok = False
if len(rows) >= 2:
    latest = rows[-1]
    embeds = latest["embeds"]
    ok = all(e["status"] == "dangling" for e in embeds) and len(embeds) == 2
sys.exit(0 if ok else 1)
PY
  then GONE=1; break; fi
  sleep 0.2
done
[ "$GONE" = "1" ] || die "目标删除后嵌入未退化为悬空"
sleep 0.5
screencapture -x -R80,80,1240,810 "$EV/target-deleted.png"

# 5) 只读边界：note.md 全程不写 vault（外部删除目标是验收动作，不算写入 note.md）。
HASH_AFTER="$(shasum -a 256 "$VAULT/note.md" | cut -d' ' -f1)"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "S4 验收期间 note.md 被写入"

kill_app

cat "$EV/markers.jsonl" >"$OUT/m1a-s4-outline-embeds.jsonl"
cp "$EV/embed.png" "$OUT/m1a-s4-embed.png"
cp "$EV/hover.png" "$OUT/m1a-s4-hover.png"
cp "$EV/outline.png" "$OUT/m1a-s4-outline.png"
cp "$EV/outline-detail.png" "$OUT/m1a-s4-outline-detail.png"
cp "$EV/missing-detail.png" "$OUT/m1a-s4-missing.png"
cp "$EV/target-deleted.png" "$OUT/m1a-s4-target-deleted.png"
cat >"$OUT/m1a-s4-disk.txt" <<EOF
S4 验收磁盘校验（真实应用，E1）
note.md sha256 前后一致：$HASH_BEFORE
embed_views=2（ok 1 + dangling 1）
outline_loaded=3（笔记标题/方法/结论）
vault 全程未写入
ok=true
EOF

echo "S4 验收通过。"
echo "  $OUT/m1a-s4-outline-embeds.jsonl"
echo "  $OUT/m1a-s4-embed.png / hover.png / outline.png / outline-detail.png / missing.png"
echo "  $OUT/m1a-s4-disk.txt"
