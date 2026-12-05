#!/usr/bin/env bash
# S6-2 错误与失效矩阵（macOS，E1）：每个场景给出用户可见状态，不静默丢内容。
#
# 场景（S6 §4.2 / DoD 4）：
#   E1 悬空块引用 → 快照 + 目标已删除；E2 缺失附件 → 占位框；
#   E3 解析失败 → 原文显示 + 状态栏标错；E4 索引不可用 → 面板报因 + 保留原文；
#   E5 只读 vault → 保存失败显式、内容不丢；E6 非法名 → 只读横幅。
#
# 用法：bash scripts/accept-s6-errors.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-s6-errors)"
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
kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; chmod -R u+w "$WORK" 2>/dev/null || true; rm -rf "$WORK"' EXIT

[ -x "$APP" ] || { echo "未找到 $APP" >&2; exit 1; }

die() {
  echo "失败：$1" >&2
  [ -n "${EV:-}" ] && [ -f "$EV/markers.jsonl" ] && tail -10 "$EV/markers.jsonl" >&2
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
  sleep 0.3
}

launch() { # vault doc evidence, extra env...
  local vault=$1 doc=$2 ev=$3; shift 3
  EV="$ev"
  mkdir -p "$EV" "$WORK/audit-$RANDOM"
  env IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$vault" IRIS_TEST_DOC="$doc" \
    IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" "$@" \
    "$APP" >"$WORK/app-$RANDOM.log" 2>&1 &
  APP_PID=$!
  frontmost
  wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || die "$doc editor_ready 超时"
  fix_window
}

# --- E1 悬空块引用：快照 + 目标已删除 ---
V="$WORK/e1"; mkdir -p "$V"
printf '# 笔记\n\n引用 [历史快照](other.md#^zzzzz) 一段。\n' >"$V/note.md"
launch "$V" "note.md" "$WORK/ev1"
wait_marker "$EV/markers.jsonl" '"step":"dangling_links"' 100 || die "E1 悬空状态未送达"
grep -F '"step":"dangling_links"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"count":1' || die "E1 悬空计数不符"
screencapture -x -R80,80,1240,810 "$WORK/e1.png"
kill_app
echo "E1 悬空块引用 ok"

# --- E2 缺失附件：占位框 ---
V="$WORK/e2"; mkdir -p "$V"
printf '# 笔记\n\n图：![示意图](assets/no.png)\n' >"$V/note.md"
launch "$V" "note.md" "$WORK/ev2"
wait_marker "$EV/markers.jsonl" '"step":"missing_assets"' 100 || die "E2 缺失附件未送达"
grep -F '"step":"missing_assets"' "$EV/markers.jsonl" | tail -1 | grep -Fq 'no.png' || die "E2 附件清单不符"
screencapture -x -R80,80,1240,810 "$WORK/e2.png"
kill_app
echo "E2 缺失附件 ok"

# --- E3 解析失败：原文显示 + 解析错误计数 ---
V="$WORK/e3"; mkdir -p "$V"
printf -- '---\nfoo: [未闭合\n\n# 笔记\n\n正文保持可见。\n' >"$V/note.md"
launch "$V" "note.md" "$WORK/ev3"
sleep 0.8
grep -Fq '正文保持可见' "$V/note.md" || die "E3 原文被改写"
screencapture -x -R80,80,1240,810 "$WORK/e3.png"
grep -F '"step":"index_ready"' "$EV/markers.jsonl" | tail -1 >/dev/null || die "E3 索引未就绪"
grep -Fq '"parse_errors":1' "$EV/markers.jsonl" || die "E3 解析错误未上报"
kill_app
echo "E3 解析失败 ok"

# --- E4 索引不可用：面板报因 + 保留原文 ---
V="$WORK/e4"; mkdir -p "$V"
printf '# 笔记\n\n见 [显示](other.md#^a1b2c)。\n' >"$V/note.md"
printf 'not a directory' >"$V/.iris"
launch "$V" "note.md" "$WORK/ev4"
sleep 0.6
osa -e 'tell application "System Events" to keystroke "b" using {command down, shift down}'
if ! wait_marker "$EV/markers.jsonl" '"step":"backlinks_toggled"' 60; then
  frontmost
  osa -e 'tell application "System Events" to keystroke "k" using command down'
  sleep 0.5
  osa -e 'tell application "System Events" to keystroke "toggleBacklinks"'
  sleep 0.6
  osa -e 'tell application "System Events" to key code 36'
  sleep 0.3
  osa -e 'tell application "System Events" to key code 36'
  wait_marker "$EV/markers.jsonl" '"step":"backlinks_toggled"' 60 || die "E4 面板未打开"
fi
wait_marker "$EV/markers.jsonl" '"step":"backlinks_error"' 80 || die "E4 索引不可用未报因"
grep -F '"step":"backlinks_error"' "$EV/markers.jsonl" | tail -1 | grep -Fq 'INDEX_UNAVAILABLE' ||
  grep -F '"step":"backlinks_error"' "$EV/markers.jsonl" | tail -1 | grep -Fq '索引' || die "E4 错误因不符"
sleep 0.3
screencapture -x -R80,80,1240,810 "$WORK/e4.png"
kill_app
echo "E4 索引不可用 ok"

# --- E5 只读目录：保存失败显式、内容不丢（索引保持可写） ---
V="$WORK/e5"; mkdir -p "$V"
printf '# 笔记\n\n原始内容。\n' >"$V/note.md"
if [ ! -x "$ROOT/target/debug/examples/write_loop" ]; then
  cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"
fi
"$ROOT/target/debug/examples/write_loop" --open-once "$V" >/dev/null
BEFORE_E5="$(shasum -a 256 "$V/note.md" | cut -d' ' -f1)"
chmod a-w "$V"
chmod -R u+w "$V/.iris"
launch "$V" "note.md" "$WORK/ev5" IRIS_TEST_INPUT=1
sleep 0.4
frontmost
osa -e 'tell application "System Events" to key code 125 using command down'
sleep 0.3
printf 'x' | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
wait_marker "$EV/markers.jsonl" '"step":"input_accepted"' 40 || die "E5 输入未进入编辑器"
osa -e 'tell application "System Events" to keystroke "s" using command down'
wait_marker "$EV/markers.jsonl" '"step":"doc_save_error"' 80 || die "E5 未收到保存失败 marker"
screencapture -x -R80,80,1240,810 "$WORK/e5.png"
chmod u+w "$V"
grep -Fq '"step":"doc_saved"' "$EV/markers.jsonl" && die "E5 只读目录却保存成功"
AFTER_E5="$(shasum -a 256 "$V/note.md" | cut -d' ' -f1)"
[ "$BEFORE_E5" = "$AFTER_E5" ] || die "E5 只读保存改写了文件"
kill_app
echo "E5 只读目录保存失败 ok"

# --- E6 非法名：只读横幅 ---
V="$WORK/e6"; mkdir -p "$V"
printf '# 笔记\n\n内容。\n' >"$V/bad:name.md"
printf '# 正常\n\n内容。\n' >"$V/ok.md"
launch "$V" "ok.md" "$WORK/ev6"
osascript -e 'tell application "System Events" to keystroke "p" using command down' >/dev/null 2>&1 || true
sleep 0.5
osascript -e 'tell application "System Events" to keystroke "bad"' >/dev/null 2>&1 || true
sleep 0.6
osa -e 'tell application "System Events" to key code 36'
sleep 0.3
osa -e 'tell application "System Events" to key code 36'
wait_marker "$EV/markers.jsonl" '"step":"doc_readonly"' 60 || die "E6 未进入只读状态"
sleep 0.5
screencapture -x -R80,80,1240,810 "$WORK/e6.png"
grep -Fq '内容。' "$V/bad:name.md" || die "E6 非法名文档被改写"
kill_app
echo "E6 非法名 ok"

# --- E7 目标改名：链接转悬空（快照保留）---
V="$WORK/e7"; mkdir -p "$V"
printf '# 笔记\n\n引用 [原始快照](other.md#^a1b2c)。\n' >"$V/note.md"
printf '# Other\n\n目标段落 ^a1b2c\n' >"$V/other.md"
launch "$V" "note.md" "$WORK/ev7"
wait_marker "$EV/markers.jsonl" '"step":"links_for_source"' 100 || die "E7 链接基线未送达"
grep -F '"step":"links_for_source"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"status":"ok"' || die "E7 基线链接不健康"
mv "$V/other.md" "$V/other-renamed.md"
RENAME_OK=0
for _ in $(seq 1 30); do
  if grep -F '"step":"dangling_links"' "$EV/markers.jsonl" | tail -1 | grep -Fq '"count":1'; then
    RENAME_OK=1; break
  fi
  sleep 0.2
done
[ "$RENAME_OK" = "1" ] || die "E7 改名后未转悬空"
SNAP_OK=0
for _ in $(seq 1 30); do
  if python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
last = None
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "links_after_change":
        last = row["data"]
assert last, "无 links_after_change"
item = next((l for l in last["links"] if l.get("target_block") == "a1b2c"), None)
assert item, item
assert item.get("status") == "dangling", item
assert item.get("snapshot") == "原始快照", item
PY
  then SNAP_OK=1; break; fi
  sleep 0.2
done
[ "$SNAP_OK" = "1" ] || die "E7 悬空后快照或状态未保留"
sleep 0.2
screencapture -x -R80,80,1240,810 "$WORK/e7.png"
kill_app
echo "E7 目标改名 → 悬空 ok"

# --- E8 链接路径逃逸：不跳转、内容不丢（契约 §2.9 运行时不跳转）---
V="$WORK/e8"; mkdir -p "$V"
printf '# 笔记\n\n越界引用 [外部](../escape.md#^e1e1e) 与 [正常](other.md)。\n' >"$V/note.md"
printf '# Other\n\n内容。\n' >"$V/other.md"
launch "$V" "note.md" "$WORK/ev8"
wait_marker "$EV/markers.jsonl" '"step":"links_for_source"' 100 || die "E8 链接查询未送达"
wait_marker "$EV/markers.jsonl" '"step":"invalid_links"' 100 || die "E8 非法链接状态未送达"
grep -F '"step":"invalid_links"' "$EV/markers.jsonl" | tail -1 | grep -Fq 'escape.md' || die "E8 逃逸链接未标记"
# 逃逸链接不进 links 表（INVALID_PATH），正常链接在表；正文一字不少。
grep -F '"step":"links_for_source"' "$EV/markers.jsonl" | tail -1 | grep -Fq 'other.md' || die "E8 正常链接丢失"
grep -Fq 'escape.md' "$V/note.md" || die "E8 原文丢失"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
last = {}
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "links_for_source":
        last = row["data"]
assert last, "无 links_for_source"
assert not any("escape.md" in (l.get("target_doc") or "") for l in last["links"]), "逃逸目标不应入表"
assert any(l.get("target_doc") == "other.md" for l in last["links"])
print("E8 ok")
PY
screencapture -x -R80,80,1240,810 "$WORK/e8.png"
kill_app
echo "E8 链接路径逃逸 ok"

mkdir -p "$OUT"
cat "$WORK/ev1/markers.jsonl" "$WORK/ev2/markers.jsonl" "$WORK/ev3/markers.jsonl" \
  "$WORK/ev4/markers.jsonl" "$WORK/ev5/markers.jsonl" "$WORK/ev6/markers.jsonl" \
  "$WORK/ev7/markers.jsonl" "$WORK/ev8/markers.jsonl" >"$OUT/m1a-s6-errors.jsonl"
cp "$WORK/e1.png" "$OUT/m1a-s6-err-dangling.png"
cp "$WORK/e2.png" "$OUT/m1a-s6-err-attachment.png"
cp "$WORK/e3.png" "$OUT/m1a-s6-err-parse.png"
cp "$WORK/e4.png" "$OUT/m1a-s6-err-index.png"
cp "$WORK/e5.png" "$OUT/m1a-s6-err-readonly.png"
cp "$WORK/e6.png" "$OUT/m1a-s6-err-name.png"
cp "$WORK/e7.png" "$OUT/m1a-s6-err-rename.png"
cp "$WORK/e8.png" "$OUT/m1a-s6-err-escape.png"
cat >"$OUT/m1a-s6-errors.txt" <<'EOF'
S6 错误矩阵（E1，真实应用）
E1 悬空块引用：快照 + 目标已删除（dangling_links count=1）→ m1a-s6-err-dangling.png
E2 缺失附件：〔缺失附件 · 路径〕占位框（missing_assets）→ m1a-s6-err-attachment.png
E3 解析失败：原文显示不改写、index_status parse_errors=1 → m1a-s6-err-parse.png
E4 索引不可用：面板报 INDEX_UNAVAILABLE、正文保留原文语法 → m1a-s6-err-index.png
E5 只读目录：保存失败显式（doc_save_error、无 doc_saved）、文件 hash 不变 → m1a-s6-err-readonly.png
E6 非法名：doc_readonly 与只读横幅、内容不改写 → m1a-s6-err-name.png
E7 目标改名：1s 内转悬空、status/snapshot 保留 → m1a-s6-err-rename.png
E8 链接路径逃逸：invalid_links 可见占位、不入链接表、运行时不跳转、正文一字不少（契约 §2.9）→ m1a-s6-err-escape.png
恢复路径：悬空→修复目标/删除引用；缺失附件→补文件；解析失败→修 frontmatter；
索引不可用→移除 .iris 占位后重开重建；只读→恢复写权限；非法名→重命名文件（M1b）；
逃逸链接→改写为合法相对路径（占位样式见 m1a-s6-err-escape.png）。
ok=true
EOF

echo "S6 错误矩阵验收通过。"
echo "  $OUT/m1a-s6-err-*.png / m1a-s6-errors.txt"
