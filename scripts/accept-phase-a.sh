#!/usr/bin/env bash
# Phase A 验收（macOS）：真实应用 + 真实文件 + 磁盘/marker 校验。
#
# 覆盖：
#   1. P0-1：粘贴“参考 [[术语”后自动保存，磁盘保留前置正文、无 wikilink；
#   2. P0-2：math 单换行 trailer 被识别为 math 且挂 ID；
#   3. P0-3：带行尾 ID 的显式 embed 仍为 embed；
#   4. P0-4：删除 A→B 链接后，links.changed 必须包含旧目标 b.md。
#
# 用法：bash scripts/accept-phase-a.sh
# 前提：pnpm tauri build --debug --no-bundle；辅助功能权限（System Events）。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-phase-a)"
mkdir -p "$OUT"

osa() { osascript "$@" >/dev/null 2>&1 || true; }
key() { osa -e "tell application \"System Events\" to key code $1"; }
key_cmd() { osa -e "tell application \"System Events\" to key code $1 using command down"; }

frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}

wait_marker() { # file, fixed string, tries
  local file=$1 pattern=$2 tries=${3:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$file" ] && grep -Fq "$pattern" "$file"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

wait_file_contains() { # path, needle, tries
  local path=$1 needle=$2 tries=${3:-50}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$path" ] && grep -Fq "$needle" "$path"; then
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

if [ ! -x "$APP" ]; then
  echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2
  exit 1
fi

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

# 1) P0-1：瞬态 [[ 经自动保存落盘为可读正文，不出现 wikilink。
VAULT1="$WORK/save-vault"
mkdir -p "$VAULT1"
printf '起点。\n' >"$VAULT1/note.md"
printf '其他文档。\n' >"$VAULT1/other.md"
EV="$WORK/ev-save"
launch "$VAULT1" "note.md" "$EV"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || die "P0-1 editor_ready 超时"
frontmost
sleep 0.3
key_cmd 125
sleep 0.2
printf '参考 [[术语' | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
wait_file_contains "$VAULT1/note.md" '参考 术语' 60 || die "P0-1 前置正文未保存"
if grep -Fq '[[' "$VAULT1/note.md"; then
  die "P0-1 磁盘出现 [["
fi
grep -Fq '起点。' "$VAULT1/note.md" || die "P0-1 原有正文丢失"
SAVE_TEXT="$(cat "$VAULT1/note.md")"
kill_app

# 2) P0-2/P0-3：math trailer、带 ID 的显式 embed。
VAULT2="$WORK/parser-vault"
mkdir -p "$VAULT2"
printf '$$\nE=mc^2\n$$\n^m4th5\n' >"$VAULT2/p.md"
printf '# B\n' >"$VAULT2/b.md"
printf '\n[显式](b.md){.embed} ^e1e1e\n' >>"$VAULT2/p.md"
EV="$WORK/ev-parser"
launch "$VAULT2" "p.md" "$EV" IRIS_TEST_BLOCK="#0/¶1" IRIS_TEST_BACKLINK_DOC="b.md"
wait_marker "$EV/markers.jsonl" '"step":"block_get"' 100 || die "P0-2 block_get 超时"
grep -F '"step":"block_get"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"kind":"math"' ||
  die "P0-2 math 未识别"
grep -F '"step":"block_get"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"block_id":"m4th5"' ||
  die "P0-2 math trailer ID 丢失"
wait_marker "$EV/markers.jsonl" '"step":"links_for_source"' 100 || die "P0-3 links_for_source 超时"
grep -F '"step":"links_for_source"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"kind":"embed"' ||
  die "P0-3 带 ID 的显式 embed 被判成普通链接"
kill_app

# 3) P0-4：删除 A→B 链接后，旧目标 b.md 收到 links.changed。
VAULT3="$WORK/link-vault"
mkdir -p "$VAULT3"
printf '[B](b.md)\n' >"$VAULT3/a.md"
printf '# B\n' >"$VAULT3/b.md"
EV="$WORK/ev-links"
launch "$VAULT3" "a.md" "$EV" IRIS_TEST_BACKLINK_DOC="b.md"
wait_marker "$EV/markers.jsonl" '"step":"links_for_source"' 100 || die "P0-4 初始查询超时"
printf '没有链接\n' >"$VAULT3/a.md"
wait_marker "$EV/markers.jsonl" '"relPath":"b.md"' 60 || die "P0-4 旧目标 b.md 未收到 links.changed"
kill_app

mkdir -p "$OUT"
cat "$WORK/ev-save/markers.jsonl" "$WORK/ev-parser/markers.jsonl" \
  "$WORK/ev-links/markers.jsonl" >"$OUT/m1a-phase-a.jsonl"
cat >"$OUT/m1a-phase-a-disk.txt" <<EOF
Phase A / P0 修复磁盘校验（真实应用，E1）
P0-1 save_note:
$SAVE_TEXT
P0-1 contains_wikilink=$(grep -Fq '[[' "$VAULT1/note.md" && echo true || echo false)
P0-1 prefix_preserved=$(grep -Fq '起点。' "$VAULT1/note.md" && echo true || echo false)
P0-2 parser_block=math m4th5
P0-3 embed_marker=kind:embed
P0-4 links_changed_old_target=b.md
ok=true
EOF

echo "Phase A 验收通过。"
echo "  $OUT/m1a-phase-a.jsonl"
echo "  $OUT/m1a-phase-a-disk.txt"
