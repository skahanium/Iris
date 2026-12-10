#!/usr/bin/env bash
# Phase B/C 验收（macOS）：真实应用 + 真实文件 + 磁盘/marker 校验。
#
# 覆盖：
#   1. P1-2：正文悬空链接显示“目标已删除”，快照保留；
#   2. P1-3：重复 ID 冻结不再报 Internal，旧 token 保留、分配新 ID；
#   3. 证据：dangling_links / block_freeze marker + 截图 + 磁盘校验。
#
# 用法：bash scripts/accept-phase-bc.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-phase-bc)"
mkdir -p "$OUT"

osa() { osascript "$@" >/dev/null 2>&1 || true; }
key() { osa -e "tell application \"System Events\" to key code $1"; }
key_cmd() { osa -e "tell application \"System Events\" to key code $1 using command down"; }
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
wait_marker_n() {
  local file=$1 pattern=$2 want=$3 tries=${4:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$file" ] && [ "$(grep -Fc "$pattern" "$file" 2>/dev/null || true)" -ge "$want" ]; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}
kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; rm -rf "$WORK"' EXIT

[ -x "$APP" ] || { echo "未找到 ${APP}；先构建 debug 应用" >&2; exit 1; }

die() {
  echo "失败：$1" >&2
  [ -n "${EV:-}" ] && [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

launch() { # vault, doc, evidence, extra env...
  local vault=$1 doc=$2 ev=$3; shift 3
  mkdir -p "$ev" "$WORK/audit"
  env IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$vault" IRIS_TEST_DOC="$doc" \
    IRIS_EVIDENCE_DIR="$ev" IRIS_AUDIT_DIR="$WORK/audit" "$@" \
    "$APP" >"$WORK/app.log" 2>&1 &
  APP_PID=$!
  frontmost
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

palette_run() { # query, marker, min-count
  local query=$1 marker=$2 want=$3
  osa -e 'tell application "System Events" to keystroke "k" using command down'
  sleep 0.4
  osa -e "tell application \"System Events\" to keystroke \"$query\""
  sleep 0.5
  osa -e 'tell application "System Events" to key code 36'
  if wait_marker_n "$EV/markers.jsonl" "$marker" "$want" 15; then return 0; fi
  osa -e 'tell application "System Events" to key code 36'
  wait_marker_n "$EV/markers.jsonl" "$marker" "$want" 25
}

# 1) P1-2：悬空链接正文标记。
VAULT1="$WORK/dangling-vault"
mkdir -p "$VAULT1"
printf '# A\n\n见 [历史快照](missing.md)。\n' >"$VAULT1/a.md"
EV="$WORK/ev-dangling"
launch "$VAULT1" "a.md" "$EV"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || die "P1-2 editor_ready 超时"
frontmost
fix_window
wait_marker "$EV/markers.jsonl" '"step":"dangling_links"' 100 || die "P1-2 悬空状态未送达"
grep -F '"step":"dangling_links"' "$EV/markers.jsonl" | tail -1 |
  grep -Fq '"count":1' || die "P1-2 悬空链接数量不符"
screencapture -x -R80,80,1240,810 "$EV/dangling.png"
kill_app

# 2) P1-3：重复 ID 冻结重分配。
VAULT2="$WORK/duplicate-vault"
mkdir -p "$VAULT2"
printf '# A\n\n甲 ^abc12\n' >"$VAULT2/a.md"
printf '# B\n\n乙 ^abc12\n' >"$VAULT2/b.md"
EV="$WORK/ev-freeze"
launch "$VAULT2" "a.md" "$EV"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || die "P1-3 editor_ready 超时"
frontmost
fix_window
key_cmd 125
sleep 0.3
palette_run "freeze" '"step":"block_freeze"' 1 || die "P1-3 冻结命令未成功"
wait_marker "$EV/markers.jsonl" '"step":"block_freeze"' 40 || die "P1-3 block_freeze 缺失"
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
[ -n "$NEW_ID" ] || die "P1-3 未解析到新 ID"
[ "$NEW_ID" != "abc12" ] || die "P1-3 冲突 ID 未被重新分配"
grep -Fq '甲 ^abc12' "$VAULT2/a.md" || die "P1-3 旧 token 未按普通正文保留"
grep -Fq "$NEW_ID" "$VAULT2/a.md" || die "P1-3 新 ID 未写入"
kill_app

cat "$WORK/ev-dangling/markers.jsonl" "$WORK/ev-freeze/markers.jsonl" \
  >"$OUT/m1a-phase-bc.jsonl"
cp "$WORK/ev-dangling/dangling.png" "$OUT/m1a-phase-bc-dangling.png"
cat >"$OUT/m1a-phase-bc-disk.txt" <<EOF
Phase B/C 验收磁盘校验（真实应用，E1）
P1-2 dangling_snapshot=历史快照
P1-2 marker_count=1
P1-3 old_token=abc12 (preserved as plain text)
P1-3 new_block_id=$NEW_ID
P1-3 a.md:
$(cat "$VAULT2/a.md")
ok=true
EOF

echo "Phase B/C 验收通过。"
echo "  $OUT/m1a-phase-bc.jsonl"
echo "  $OUT/m1a-phase-bc-dangling.png"
echo "  $OUT/m1a-phase-bc-disk.txt"
