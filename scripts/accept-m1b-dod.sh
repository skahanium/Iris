#!/usr/bin/env bash
# M1b S6 DoD（curated 100+ 文献）：真实应用 + 120 条属性文档。
#
# 覆盖：索引 120 条文献；属性面板载入 9 字段；全库搜索 limit=50；
# 证据归档。真实个人文献 dogfood 不在此冒充（DoD 标 PARTIAL/curated）。
#
# 用法：bash scripts/accept-m1b-dod.sh
# 前提：pnpm tauri build --debug --no-bundle；辅助功能权限。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m1b-dod)"
mkdir -p "$VAULT" "$EV" "$OUT"
cp -R "$ROOT/dogfood/m1b/." "$VAULT/"

wait_marker() {
  local pattern=$1 tries=${2:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$EV/markers.jsonl" ] && grep -Fq "$pattern" "$EV/markers.jsonl"; then return 0; fi
    sleep 0.1
  done
  return 1
}
marker_count() {
  if [ -f "$EV/markers.jsonl" ]; then grep -Fc "$1" "$EV/markers.jsonl" 2>/dev/null || true; else echo 0; fi
}
wait_new() {
  local pattern=$1 before=$2 tries=${3:-100}
  for _ in $(seq 1 "$tries"); do
    if [ "$(marker_count "$pattern")" -gt "$before" ]; then return 0; fi
    sleep 0.1
  done
  return 1
}
osa() { osascript "$@" >/dev/null 2>&1 || true; }
key() { osa -e "tell application \"System Events\" to key code $1"; }
kill_app() { kill -9 "${APP_PID:-0}" 2>/dev/null || true; wait "${APP_PID:-0}" 2>/dev/null || true; }
trap 'kill_app; rm -rf "$WORK"' EXIT
die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}
[ -x "$APP" ] || { echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2; exit 1; }

DOC_COUNT="$(find "$VAULT/文献" -maxdepth 1 -name '*.md' | wc -l | tr -d ' ')"
[ "$DOC_COUNT" = "120" ] || die "语料应为 120 条，实际 $DOC_COUNT"

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="文献/lit-000.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
wait_marker '"step":"editor_ready"' 200 || die "editor_ready 超时"
osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
for _ in $(seq 1 20); do
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
  POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
  [ "$POS" = "100, 80" ] && break
  sleep 0.1
done
[ "$POS" = "100, 80" ] || die "窗口未能定位到 100,80（实际 ${POS}）"
sleep 0.4

python3 - "$EV/markers.jsonl" <<'PY'
import json,sys
rows=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.strip()]
ready=[r for r in rows if r.get("step")=="index_ready"]
assert ready, "没有 index_ready"
data=ready[-1]["data"]
assert data["docs"]==121, data  # 120 文献 + README
print("索引断言通过:", data)
PY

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
swiftc -O "$WORK/iclick.swift" -o "$CLICK" >/dev/null 2>&1 || die "无法编译鼠标辅助"

# 属性面板：⌘⇧B → 属性 tab → 9 字段。
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
wait_marker '"step":"backlinks_toggled"' 40 || die "⌘⇧B 未打开面板"
TAB_OK=0
for x in 1250 1256 1240 1262; do
  "$CLICK" "$x" 124
  if wait_marker '"step":"properties_loaded"' 12; then TAB_OK=1; break; fi
done
[ "$TAB_OK" = "1" ] || die "属性 tab 未载入"
python3 - "$EV/markers.jsonl" <<'PY'
import json,sys
rows=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.strip()]
hits=[r for r in rows if r.get("step")=="properties_loaded" and r.get("data",{}).get("doc")=="文献/lit-000.md"]
assert hits, "没有语料文档的 properties_loaded"
data=hits[-1]["data"]
assert data["count"]==9, data
print("属性面板断言通过:", data)
PY
screencapture -x -R80,80,1240,810 "$EV/corpus.png"
key 53
sleep 0.2

# 全库搜索：120 条语料，limit=50。
osa -e 'tell application "System Events" to keystroke "f" using {command down, shift down}'
wait_marker '"step":"search_opened"' 40 || die "⌘⇧F 未打开"
BEFORE="$(marker_count '"step":"search_results"')"
printf '%s' "注意力机制" | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
wait_new '"step":"search_results"' "$BEFORE" 60 || die "搜索未返回"
python3 - "$EV/markers.jsonl" <<'PY'
import json,sys
rows=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.strip()]
hits=[r for r in rows if r.get("step")=="search_results"]
data=hits[-1]["data"]
assert data["query"]=="注意力机制", data
assert data["count"]==50, data
assert all(p.startswith("文献/") for p in data["paths"]), data
print("搜索断言通过:", data["count"], "条（limit）")
PY
screencapture -x -R80,80,1240,810 "$EV/search.png"
key 53

cp "$EV/markers.jsonl" "$OUT/m1b-dod-markers.jsonl"
cp "$EV/corpus.png" "$OUT/m1b-dod-corpus.png"
cp "$EV/search.png" "$OUT/m1b-dod-search.png"
cat >"$OUT/m1b-dod-summary.txt" <<TXT
M1b DoD（curated）$(date -u +%Y-%m-%dT%H:%M:%SZ)
docs_on_disk=$DOC_COUNT
index_docs=121     # 120 文献 + README
properties_lit000=9
search_query=注意力机制
search_results=50  # limit
rename_20=scripts/accept-m1b-rename.sh
性质=人工构造 acceptance corpus，非真实个人 dogfood；真实 DoD 为 PARTIAL
TXT

echo "通过：DoD curated（120 条文献/属性面板 9 字段/搜索 limit=50）"
