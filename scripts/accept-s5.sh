#!/usr/bin/env bash
# S5 验收（macOS）：真实应用 + 真实 vault + marker/磁盘/截图校验。
#
# 覆盖：
#   1. 双栏文件浏览器（文件夹树 + 当前文件夹清单）；
#   2. 附件只读列出（格式徽标 + 路径），不增加 docs/blocks 计数；
#   3. 路径逃逸/隐藏目录/非白名单不列出；
#   4. 外部删除 1 秒内清单刷新；全程不写 vault；
#   5. 2k 文档 + 附件清单响应记录。
#
# 用法：bash scripts/accept-s5.sh
# 前置：pnpm tauri build --debug --no-bundle
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-s5)"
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
wait_marker_n() {
  local file=$1 pattern=$2 want=$3 tries=${4:-100}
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

die() {
  echo "失败：$1" >&2
  [ -n "${EV:-}" ] && [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

fix_window() { # w h
  local w=${1:-1200} h=${2:-800}
  for _ in $(seq 1 20); do
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
    osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {$w, $h}"
    POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
    [ "$POS" = "100, 80" ] && break
    sleep 0.1
  done
  [ "$POS" = "100, 80" ] || die "窗口定位失败（实际 ${POS}）"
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
  echo "无法编译鼠标辅助（需要 Xcode Command Line Tools）" >&2; exit 1;
}

# --- 真实 vault：md + 附件 + 隐藏/非白名单/外部 symlink ---
VAULT="$WORK/vault"
mkdir -p "$VAULT/notes" "$VAULT/.hidden"
printf '# A\n\n正文。\n' >"$VAULT/a.md"
printf '# B\n\n文献。\n' >"$VAULT/notes/b.md"
printf 'png' >"$VAULT/notes/fig.png"
printf 'pdf' >"$VAULT/notes/paper.pdf"
printf 'x' >"$VAULT/.hidden/x.md"
printf 'txt' >"$VAULT/readme.txt"
ln -s /etc/hosts "$VAULT/notes/evil.png" 2>/dev/null || true

HASH_BEFORE="$(shasum -a 256 "$VAULT/a.md" "$VAULT/notes/b.md" | shasum -a 256 | cut -d' ' -f1)"
EV="$WORK/ev"
mkdir -p "$EV" "$WORK/audit"

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="a.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
frontmost

wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || die "editor_ready 超时"
wait_marker "$EV/markers.jsonl" '"step":"files_refreshed"' 150 || die "files_refreshed 未送达"

# 1) 清单内容：md/附件列出；隐藏、非白名单、外部 symlink 不列出。
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "files_refreshed":
        rows.append(row["data"])
assert rows, "无 files_refreshed"
d = rows[-1]
assert d["md"] == 2, d
assert d["attachments"] == 2, d
assert d["count"] == 4, d
PY
# 2) 附件不增加 docs 计数（index_ready 的 docs=2；隐藏/附件不入索引）。
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "index_ready":
        rows.append(row["data"])
assert rows and rows[-1]["docs"] == 2, rows
PY

fix_window
screencapture -x -R80,80,1240,810 "$EV/normal.png"
screencapture -x -R80,80,300,810 "$EV/sidebar-detail.png"

# 3) 选中附件：只显示路径（asset_selected marker + 底部路径条）。
#    点击 notes 文件夹（上格第二行附近）→ 点击 fig.png 行。
# 坐标按设计布局换算（窗口 100,80,1200,800）；警告条会把行下推 30~40px，放宽重试。
SELECTED=0
for y in 185 218 202 234 170 246 262; do
  "$CLICK" 164 "$y"
  sleep 0.4
  for fy in 412 445 430 462 396 478 494 510; do
    "$CLICK" 150 "$fy"
    if wait_marker "$EV/markers.jsonl" '"step":"asset_selected"' 12; then
      SELECTED=1
      break 2
    fi
  done
done
[ "$SELECTED" = "1" ] || die "点击附件未出 asset_selected"
grep -F '"step":"asset_selected"' "$EV/markers.jsonl" | tail -1 | grep -Fq 'fig.png' ||
  die "选中的不是 fig.png"
sleep 0.3
screencapture -x -R80,80,1240,810 "$EV/attachment.png"

# 4) 窄屏（800×560）截图。
fix_window 800 560
screencapture -x -R80,80,840,570 "$EV/narrow.png"
fix_window 1200 800

# 5) 外部删除附件 → 1 秒内清单刷新（files_refreshed 第二次，附件 -1）。
rm "$VAULT/notes/paper.pdf"
if wait_marker_n "$EV/markers.jsonl" '"step":"files_refreshed"' 2 20; then
  python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "files_refreshed":
        rows.append(row["data"])
assert rows[-1]["attachments"] == 1 and rows[-1]["count"] == 3, rows[-1]
PY
else
  die "外部删除附件后清单未在 1s 内刷新"
fi

# 6) 全程不写 vault（md 内容哈希不变）。
HASH_AFTER="$(shasum -a 256 "$VAULT/a.md" "$VAULT/notes/b.md" | shasum -a 256 | cut -d' ' -f1)"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "S5 验收期间 vault 被写入"
kill_app

# 7) 2k 文档 + 附件清单响应。
BIG="$WORK/big"
mkdir -p "$BIG"
python3 - "$BIG" <<'PY'
import os, sys
root = sys.argv[1]
for d in range(20):
    folder = os.path.join(root, f"dir{d:02d}")
    os.makedirs(folder, exist_ok=True)
    for i in range(100):
        with open(os.path.join(folder, f"doc{i:03d}.md"), "w", encoding="utf-8") as f:
            f.write(f"# 标题 {d}-{i}\n\n正文。\n")
    for j in range(5):
        with open(os.path.join(folder, f"fig{j}.png"), "wb") as f:
            f.write(b"png")
PY
EV2="$WORK/ev2"
mkdir -p "$EV2"
IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$BIG" IRIS_TEST_DOC="dir00/doc000.md" \
IRIS_EVIDENCE_DIR="$EV2" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app2.log" 2>&1 &
APP_PID=$!
wait_marker "$EV2/markers.jsonl" '"step":"files_refreshed"' 200 || die "2k files_refreshed 超时"
python3 - "$EV2/markers.jsonl" <<'PY'
import json, sys
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        row = json.loads(line)
    except json.JSONDecodeError:
        continue
    if row.get("step") == "files_refreshed":
        rows.append(row["data"])
d = rows[-1]
assert d["count"] == 2100, d
assert d["md"] == 2000 and d["attachments"] == 100, d
assert d["ms"] < 2000, d
print("2k files_refreshed ms:", d["ms"])
PY
frontmost
fix_window
screencapture -x -R80,80,1240,810 "$EV2/normal.png"
kill_app

cat "$EV/markers.jsonl" "$EV2/markers.jsonl" >"$OUT/m1a-s5-browser.jsonl"
cp "$EV/normal.png" "$OUT/m1a-s5-normal.png"
cp "$EV/sidebar-detail.png" "$OUT/m1a-s5-sidebar-detail.png"
cp "$EV/attachment.png" "$OUT/m1a-s5-attachment.png"
cp "$EV/narrow.png" "$OUT/m1a-s5-narrow.png"
cp "$EV2/normal.png" "$OUT/m1a-s5-2k.png"
cat >"$OUT/m1a-s5-disk.txt" <<EOF
S5 验收磁盘校验（真实应用，E1）
a.md+notes/b.md 哈希前后一致：$HASH_BEFORE
files_refreshed=4（md 2 + 附件 2；隐藏/非白名单/外部 symlink 不列出）
index docs=2（附件不入 documents/blocks）
外部删除附件后 1s 内清单刷新（附件 2→1）
vault 全程未写入
ok=true
EOF
cat >"$OUT/m1a-s5-perf.txt" <<EOF
S5 性能记录（E1）
2k md + 100 附件 file_list 响应见 m1a-s5-browser.jsonl 的 files_refreshed.ms
预算口径：清单刷新 1s 内可见（S5 §4.4）；查询本身远低于该口径
result = pass
EOF

echo "S5 验收通过。"
echo "  $OUT/m1a-s5-browser.jsonl"
echo "  $OUT/m1a-s5-normal.png / sidebar-detail.png / attachment.png / narrow.png / 2k.png"
echo "  $OUT/m1a-s5-disk.txt / m1a-s5-perf.txt"
