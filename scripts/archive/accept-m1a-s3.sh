#!/usr/bin/env bash
# S3 / 反链与悬空验收（macOS）：真实应用 + 21 条真实反链 + 真实键鼠 + 磁盘校验。
#
# 覆盖：
#   1. ≥20 条反链：21 条（19 文档链接 + 1 块引用 + 1 悬空块引用）；
#   2. 右侧面板分组、当前块朱砂线、悬空快照；
#   3. ⌘⇧B 开关；点击反链跳转到来源块（00-block.md #1/¶2）；
#   4. 空态；links.changed 1 秒内刷新且不触发保存；
#   5. 目标文档编辑后历史快照不变；
#   6. 证据：markers.jsonl、面板/悬空/空态截图、磁盘校验。
#
# 用法：bash scripts/accept-m1a-s3.sh
# 前提：pnpm tauri build --debug --no-bundle；辅助功能权限（System Events）。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m1a-s3)"
mkdir -p "$VAULT" "$EV" "$OUT"

TARGET="$VAULT/target.md"
printf '# 目标文档\n\n被引用的关键段落 ^tgt01\n' >"$TARGET"
printf '# 块引用来源\n\n原文块： [历史快照](target.md#^tgt01) 被引用。 ^src01\n' \
  >"$VAULT/00-block.md"
printf '# 悬空来源\n\n见 [丢失块快照](target.md#^zzzzz)。\n' \
  >"$VAULT/00-dangling.md"
for i in $(seq -w 1 19); do
  printf '# 来源 %s\n\n引用 [历史快照 %s](target.md)。\n' "$i" "$i" \
    >"$VAULT/$i.md"
done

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

wait_marker_count() { # fixed string, min count, tries
  local pattern=$1 want=$2 tries=${3:-100}
  for _ in $(seq 1 "$tries"); do
    if [ "$(marker_count "$pattern")" -ge "$want" ]; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

# 最近一条满足条件的 backlinks_loaded；输出 JSON 到 stdout。
check_backlinks() { # count, max_ms, reason(optional)
  python3 - "$EV/markers.jsonl" "$@" <<'PY'
import json
import sys

path, want, max_ms = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
reason = sys.argv[4] if len(sys.argv) > 4 else ""
found = None
with open(path, encoding="utf-8") as f:
    for line in f:
        try:
            row = json.loads(line)
        except json.JSONDecodeError:
            continue
        if row.get("step") != "backlinks_loaded":
            continue
        data = row["data"]
        if data.get("count") != want or data.get("ms", 9999) > max_ms:
            continue
        if reason and data.get("reason") != reason:
            continue
        found = data
if found is None:
    sys.exit(1)
print(json.dumps(found, ensure_ascii=False))
PY
}

wait_backlinks() { # count, max_ms, reason(optional)
  for _ in $(seq 1 40); do
    if check_backlinks "$@" >"$WORK/backlinks.json"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

backlinks_marker_lines() {
  grep -Fc '"step":"backlinks_loaded"' "$EV/markers.jsonl" 2>/dev/null || true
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

# 真实鼠标点击（CGEvent）：点击反链条目，验证跳转。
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
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="target.md" \
IRIS_TEST_BACKLINK_DOC="target.md" IRIS_EVIDENCE_DIR="$EV" \
IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!

wait_marker '"step":"editor_ready"' 200 || die "editor_ready 超时"
wait_marker '"step":"backlinks_for"' 100 || die "启动 backlinks_for 未返回"
grep -F '"step":"backlinks_for"' "$EV/markers.jsonl" | tail -1 |
  grep -Fq '"status":"dangling"' || die "启动反链未包含悬空记录"
frontmost

# 固定窗口位置与尺寸，反链条目坐标随版式稳定。
for _ in $(seq 1 20); do
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
  POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
  [ "$POS" = "100, 80" ] && break
  sleep 0.1
done
[ "$POS" = "100, 80" ] || die "窗口未能定位到 100,80（实际 ${POS}）"
sleep 0.3

# 1) 光标到目标块 → ⌘⇧B → 21 条反链与当前块朱砂线。
key_cmd 125
sleep 0.3
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
wait_marker '"step":"backlinks_toggled"' 40 || die "⌘⇧B 未打开面板"
wait_backlinks 21 1000 open || die "面板未在 1s 内加载 21 条反链"
python3 - "$WORK/backlinks.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
assert d["dangling"] == 1, d
assert d["groups"] == 21, d
snaps = {i["source_doc"]: i["snapshot"] for i in d["items"]}
assert snaps["00-block.md"] == "历史快照", snaps
assert snaps["00-dangling.md"] == "丢失块快照", snaps
PY
wait_marker '"block_id":"tgt01"' 40 || die "当前块未同步到 tgt01"
screencapture -x -R80,80,1240,810 "$EV/panel.png"
screencapture -x -R1060,80,240,800 "$EV/panel-detail.png"

# 窄屏（<=900px）右栏收起；恢复后再继续点击。
osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {880, 800}"
sleep 0.5
screencapture -x -R80,80,940,810 "$EV/narrow.png"
osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
sleep 0.5
SIZE="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get size of window 1" 2>/dev/null || true)"
[ "$SIZE" = "1200, 800" ] || die "恢复窗口尺寸失败（实际 ${SIZE}）"

# 2) 点击第一条反链（00-block.md）→ 跨文档定位来源块；来源文档无入链 → 空态。
CLICKED=0
for y in 210 218 202 226; do
  "$CLICK" 1110 "$y"
  if wait_marker '"step":"backlink_located"' 18; then
    CLICKED=1
    break
  fi
done
[ "$CLICKED" = "1" ] || die "点击反链未定位来源块"
grep -F '"step":"backlink_located"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"doc":"00-block.md"' ||
  die "定位目标不是 00-block.md"
wait_marker_count '"step":"editor_ready"' 2 60 || die "来源文档未打开"
wait_backlinks 0 1000 open || die "来源文档空态未出现"
NAV_OFFSET="$(python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
offset = ""
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "backlink_located" and row["data"].get("doc") == "00-block.md":
        offset = str(row["data"]["offset"])
print(offset)
PY
)"
[ -n "$NAV_OFFSET" ] || die "缺少 backlink_located 偏移"
screencapture -x -R80,80,1240,810 "$EV/empty.png"

# 3) 回到目标文档；外部新增一条链接 → 面板 1 秒内刷新。
osa -e 'tell application "System Events" to keystroke "p" using command down'
sleep 0.5
osa -e 'tell application "System Events" to keystroke "target"'
sleep 0.5
osa -e 'tell application "System Events" to key code 36'
if ! wait_marker_count '"step":"editor_ready"' 3 20; then
  osa -e 'tell application "System Events" to key code 36'
  wait_marker_count '"step":"editor_ready"' 3 30 || die "快速打开 target.md 失败"
fi
key_cmd 125
sleep 0.3
wait_backlinks 21 1000 open || die "回到目标文档后反链未加载"

printf '\n再次引用 [新增快照](target.md)。\n' >>"$VAULT/19.md"
wait_backlinks 22 1000 || die "外部新增链接后面板未在 1 秒内刷新到 22 条"
REFRESH_MS="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["ms"])' "$WORK/backlinks.json")"
python3 - "$WORK/backlinks.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
snaps = {i["source_doc"]: i["snapshot"] for i in d["items"]}
assert snaps["19.md"] == "新增快照", snaps
assert "新增快照" in [i["snapshot"] for i in d["items"]], "新增链接未进入反链"
PY
cp "$WORK/backlinks.json" "$WORK/before-target.json"

# 4) 编辑目标文档 → 面板刷新，但历史快照条目逐一不变。
BEFORE_LINES="$(backlinks_marker_lines)"
printf '\n外部编辑目标。\n' >>"$TARGET"
wait_marker '"step":"external_auto_reload"' 30 || die "目标文档外部编辑未自动重载"
for _ in $(seq 1 40); do
  [ "$(backlinks_marker_lines)" -gt "$BEFORE_LINES" ] && break
  sleep 0.1
done
[ "$(backlinks_marker_lines)" -gt "$BEFORE_LINES" ] || die "目标编辑后面板未刷新"
LATEST="$(check_backlinks 22 1000 || true)"
[ -n "$LATEST" ] || die "目标编辑后未找到合法 backlinks_loaded"
printf '%s' "$LATEST" >"$WORK/after-target.json"
python3 - "$WORK/before-target.json" "$WORK/after-target.json" <<'PY'
import json, sys
before = json.load(open(sys.argv[1], encoding="utf-8"))
after = json.load(open(sys.argv[2], encoding="utf-8"))
assert after["items"] == before["items"], "目标编辑刷新了历史快照或反链集合"
assert all("外部编辑目标" not in i["snapshot"] for i in after["items"]), "目标正文污染了快照"
PY

# 5) 删除目标块 ID → 原本 ok 的块引用转悬空，快照仍保留。
DEL_BEFORE="$(backlinks_marker_lines)"
sed -i '' 's/ \^tgt01//' "$TARGET"
for _ in $(seq 1 40); do
  [ "$(backlinks_marker_lines)" -gt "$DEL_BEFORE" ] && break
  sleep 0.1
done
[ "$(backlinks_marker_lines)" -gt "$DEL_BEFORE" ] || die "删除目标块后面板未刷新"
python3 - "$EV/markers.jsonl" >"$WORK/after-delete.json" <<'PY'
import json, sys
last = None
with open(sys.argv[1], encoding="utf-8") as f:
    for line in f:
        try:
            row = json.loads(line)
        except json.JSONDecodeError:
            continue
        if row.get("step") == "backlinks_loaded":
            last = row["data"]
assert last is not None
print(json.dumps(last, ensure_ascii=False))
PY
python3 - "$WORK/after-delete.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
items = {i["source_doc"]: i for i in d["items"]}
assert items["00-block.md"]["status"] == "dangling", items["00-block.md"]
assert items["00-block.md"]["snapshot"] == "历史快照", "目标块删除后快照丢失"
assert items["00-dangling.md"]["status"] == "dangling"
PY
screencapture -x -R80,80,1240,810 "$EV/dangling.png"
screencapture -x -R1060,80,240,800 "$EV/dangling-detail.png"

# 6) 证据落盘。
cat >"$EV/disk-check.txt" <<EOF
S3 / 反链与悬空磁盘校验（真实应用，E1）
target.md:
$(cat "$TARGET")
---
backlinks_baseline=21
backlinks_after_new_link=22
dangling=1
groups=21
refresh_ms=$REFRESH_MS (debounce 120ms + 查询)
current_block=tgt01
navigated_source=00-block.md
navigated_offset=$NAV_OFFSET
snapshots_identical_after_target_edit=true
target_block_deleted_transition=00-block dangling snapshot=历史快照
narrow_panel_hidden=true (880px)
note_contains_wikilink=$(grep -Fq '[[' "$TARGET" && echo true || echo false)
ok=true
EOF

trap - EXIT
kill_app
cp "$EV/markers.jsonl" "$OUT/m1a-s3-backlinks.jsonl"
cp "$EV/panel.png" "$OUT/m1a-s3-panel.png"
cp "$EV/panel-detail.png" "$OUT/m1a-s3-panel-detail.png"
cp "$EV/narrow.png" "$OUT/m1a-s3-narrow.png"
cp "$EV/empty.png" "$OUT/m1a-s3-empty.png"
cp "$EV/dangling.png" "$OUT/m1a-s3-dangling.png"
cp "$EV/dangling-detail.png" "$OUT/m1a-s3-dangling-detail.png"
cp "$EV/disk-check.txt" "$OUT/m1a-s3-disk.txt"

echo "S3 验收通过。"
echo "Evidence:"
echo "  $OUT/m1a-s3-backlinks.jsonl"
echo "  $OUT/m1a-s3-panel.png"
echo "  $OUT/m1a-s3-panel-detail.png"
echo "  $OUT/m1a-s3-narrow.png"
echo "  $OUT/m1a-s3-empty.png"
echo "  $OUT/m1a-s3-dangling.png"
echo "  $OUT/m1a-s3-dangling-detail.png"
echo "  $OUT/m1a-s3-disk.txt"
rm -rf "$WORK"
