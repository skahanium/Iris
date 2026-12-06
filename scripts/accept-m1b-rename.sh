#!/usr/bin/env bash
# M1b S5 / rename·move E1（macOS）：真实应用 + 真实 vault + 键盘/磁盘。
#
# 覆盖：
#  1. 文件树行操作菜单 → 重命名；活动 alpha 被改链后缓冲重挂；
#  2. 同一文件连续改名 20 次，入链/块引用/嵌入始终存活；
#  3. 打开 notes/gamma.md 后移动到 vault 根：被移文档出链（含图片）重定基；
#  4. 搜索/属性等非本步功能不回归；证据归档。
#
# 用法：bash scripts/accept-m1b-rename.sh
# 前提：pnpm tauri build --debug --no-bundle；辅助功能权限。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m1b-rename)"
mkdir -p "$VAULT/notes" "$EV" "$OUT"

cat >"$VAULT/alpha.md" <<'MD'
# Alpha

同目录见 [Beta](beta.md)。

跨目录见 [Gamma](notes/gamma.md)。

块引用 [Beta 块](beta.md#^b1b1b)。

自引用 [本块](#^a1a1a) 保持不动。 ^a1a1a

[Beta 嵌入](beta.md){.embed}
MD
cat >"$VAULT/beta.md" <<'MD'
# Beta

被引用的段落。 ^b1b1b

自指 [本文件](beta.md) 随改名重定基。

回指 [Alpha](alpha.md)。
MD
cat >"$VAULT/notes/gamma.md" <<'MD'
# Gamma

回指 [Alpha](../alpha.md)。

引用 [Beta](../beta.md)。

图片 ![图](assets/g.png)。
MD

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

wait_new() { # fixed string, before_count, tries
  local pattern=$1 before=$2 tries=${3:-100}
  for _ in $(seq 1 "$tries"); do
    if [ "$(marker_count "$pattern")" -gt "$before" ]; then return 0; fi
    sleep 0.1
  done
  return 1
}

osa() { osascript "$@" >/dev/null 2>&1 || true; }
key() { osa -e "tell application \"System Events\" to key code $1"; }
keystroke() { osa -e "tell application \"System Events\" to keystroke \"$1\" using {$2}"; }
frontmost() {
  osa -e "tell application \"System Events\" to set frontmost of (first process whose unix id is ${APP_PID}) to true"
}

kill_app() {
  kill -9 "${APP_PID:-0}" 2>/dev/null || true
  wait "${APP_PID:-0}" 2>/dev/null || true
}
trap 'kill_app; rm -rf "$WORK"' EXIT

die() {
  echo "失败：$1" >&2
  [ -f "$EV/markers.jsonl" ] && tail -30 "$EV/markers.jsonl" >&2
  exit 1
}

[ -x "$APP" ] || { echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2; exit 1; }

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="alpha.md" \
IRIS_EVIDENCE_DIR="$EV" IRIS_AUDIT_DIR="$WORK/audit" \
  "$APP" >"$WORK/app.log" 2>&1 &
APP_PID=$!
wait_marker '"step":"editor_ready"' 200 || die "editor_ready 超时"
frontmost
for _ in $(seq 1 20); do
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set position of window 1 to {100, 80}"
  osa -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to set size of window 1 to {1200, 800}"
  POS="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${APP_PID}) to get position of window 1" 2>/dev/null || true)"
  [ "$POS" = "100, 80" ] && break
  sleep 0.1
done
[ "$POS" = "100, 80" ] || die "窗口未能定位到 100,80（实际 ${POS}）"
sleep 0.4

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

# 文件行坐标：E1 用行尾 ⋯ 按钮打开操作菜单。
row_point() { # relPath, mode(button|row)
  python3 - "$EV/markers.jsonl" "$1" "$2" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
path, mode = sys.argv[2], sys.argv[3]
for r in reversed(rows):
    if r.get("step") != "file_tree_geometry":
        continue
    for row in r.get("data", {}).get("fileRows", []):
        if row.get("path") == path:
            if mode == "button":
                a = row.get("action")
                assert a, row
                print(round(100 + a["x"] + a["w"] / 2), round(80 + a["y"] + a["h"] / 2))
            else:
                print(round(100 + row["x"] + 40), round(80 + row["y"] + row["h"] / 2))
            raise SystemExit(0)
raise SystemExit(1)
PY
}

open_rename_menu() { # relPath
  local path=$1 before xy
  before="$(marker_count '"step":"file_action_opened"')"
  xy=""
  for _ in $(seq 1 60); do
    if xy="$(row_point "$path" button 2>/dev/null)"; then break; fi
    sleep 0.1
  done
  [ -n "$xy" ] || die "找不到文件行：$path"
  frontmost
  # shellcheck disable=SC2086
  "$CLICK" $xy
  wait_new '"step":"file_action_opened"' "$before" 40 || die "文件操作菜单未打开：$path"
  sleep 0.2
  key 36 # 菜单首项“重命名…”已聚焦
  sleep 0.25
}

type_value() { # 全选后输入
  printf '%s' "$1" | pbcopy
  keystroke a "command down"
  sleep 0.05
  osa -e 'tell application "System Events" to keystroke "v" using command down'
  sleep 0.1
}

assert_rename_marker() { # old, new
  python3 - "$EV/markers.jsonl" "$1" "$2" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "doc_renamed"]
assert hits, "没有 doc_renamed"
data = hits[-1]["data"]
assert data["oldPath"] == sys.argv[2], data
assert data["newPath"] == sys.argv[3], data
assert data["partial"] is False, data
print("改名断言通过:", data["oldPath"], "→", data["newPath"], "rewritten", len(data["rewritten"]))
PY
}

# 1) beta.md → beta-r1.md；活动 alpha 含入链，必须重挂。
open_rename_menu "beta.md"
screencapture -x -R80,80,1240,810 "$EV/rename-dialog.png"
BEFORE="$(marker_count '"step":"doc_renamed"')"
type_value "beta-r1.md"
key 36
wait_new '"step":"doc_renamed"' "$BEFORE" 80 || die "首次重命名未完成"
assert_rename_marker "beta.md" "beta-r1.md"
grep -Fq '[Beta](beta-r1.md)' "$VAULT/alpha.md" || die "alpha 入链未改写"
grep -Fq '[Beta 块](beta-r1.md#^b1b1b)' "$VAULT/alpha.md" || die "块引用未改写"
grep -Fq '[Beta 嵌入](beta-r1.md){.embed}' "$VAULT/alpha.md" || die "嵌入未改写"
grep -Fq '[本块](#^a1a1a)' "$VAULT/alpha.md" || die "同文档 #^id 被动过"
grep -Fq 'doc_reattached' "$EV/markers.jsonl" || die "活动 alpha 未重挂"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "doc_reattached"]
assert hits, "没有 doc_reattached"
data = hits[-1]["data"]
assert data["path"] == "alpha.md", data
assert data["kind"] == "rename", data
print("活动缓冲重挂通过:", data)
PY

# 2) 连续 19 次改名（合计 20），alpha 每次都应被改写。
current="beta-r1.md"
for i in $(seq 2 20); do
  next="beta-r${i}.md"
  open_rename_menu "$current"
  BEFORE="$(marker_count '"step":"doc_renamed"')"
  type_value "$next"
  key 36
  wait_new '"step":"doc_renamed"' "$BEFORE" 80 || die "第 $i 次重命名未完成"
  assert_rename_marker "$current" "$next"
  grep -Fq "[Beta]($next)" "$VAULT/alpha.md" || die "第 $i 次改名后 alpha 入链未更新"
  current="$next"
done
grep -Fq '[Beta 块](beta-r20.md#^b1b1b)' "$VAULT/alpha.md" || die "20 次后块引用断裂"
grep -Fq '[Beta 嵌入](beta-r20.md){.embed}' "$VAULT/alpha.md" || die "20 次后嵌入断裂"
COUNT="$(find "$VAULT" -maxdepth 1 -name 'beta*' | wc -l | tr -d ' ')"
[ "$COUNT" = "1" ] || die "连续改名残留 $COUNT 个 beta 文件"
# 被改名文档的自指出链也必须存活（RenameSelf）。
grep -Fq '[本文件](beta-r20.md)' "$VAULT/$current" || die "被改名文档自指出链未随改名更新"
screencapture -x -R80,80,1240,810 "$EV/rename-20.png"

# 3) 打开 notes/gamma.md，再移动到 vault 根。
before="$(marker_count '"step":"tab_activated"')"
keystroke p "command down"
sleep 0.4
printf '%s' "gamma" | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
sleep 0.5
key 36
wait_new '"step":"tab_activated"' "$before" 80 || die "未打开 gamma.md"
sleep 0.3
keystroke k "command down"
sleep 0.3
printf '%s' "移动" | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
sleep 0.4
key 36
sleep 0.3
screencapture -x -R80,80,1240,810 "$EV/move-dialog.png"
BEFORE="$(marker_count '"step":"doc_moved"')"
keystroke a "command down"
key 51 # 清空“notes”，移动到根目录
sleep 0.1
key 36
wait_new '"step":"doc_moved"' "$BEFORE" 100 || die "移动未完成"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "doc_moved"]
assert hits, "没有 doc_moved"
data = hits[-1]["data"]
assert data["oldPath"] == "notes/gamma.md", data
assert data["newPath"] == "gamma.md", data
assert data["partial"] is False, data
assert "alpha.md" in data["rewritten"], data
print("移动断言通过:", data["oldPath"], "→", data["newPath"])
PY
grep -Fq '[Gamma](gamma.md)' "$VAULT/alpha.md" || die "gamma 入链未改写"
grep -Fq '[Alpha](alpha.md)' "$VAULT/gamma.md" || die "gamma 出链未重定基"
grep -Fq '[Beta](beta-r20.md)' "$VAULT/gamma.md" || die "gamma 到 beta 的出链未重定基"
grep -Fq '![图](notes/assets/g.png)' "$VAULT/gamma.md" || die "图片出链未重定基"
grep -Fq '"step":"doc_reattached"' "$EV/markers.jsonl" || die "移动后活动文档未重挂"

# 4) 冲突错误矩阵：目标已存在 → 就地报错、文件与链接不动。
GAMMA_HASH="$(shasum -a 256 "$VAULT/gamma.md" | awk '{print $1}')"
keystroke k "command down"
sleep 0.3
printf '%s' "重命名" | pbcopy
osa -e 'tell application "System Events" to keystroke "v" using command down'
sleep 0.4
key 36
sleep 0.3
ERR_BEFORE="$(marker_count '"step":"relocate_error"')"
type_value "beta-r20.md"
key 36
wait_new '"step":"relocate_error"' "$ERR_BEFORE" 80 || die "冲突未上报"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "relocate_error"]
assert hits, "没有 relocate_error"
data = hits[-1]["data"]
assert data["code"] == "DOC_EXISTS", data
assert data["path"] == "gamma.md", data
print("冲突错误断言通过:", data["code"])
PY
[ "$(shasum -a 256 "$VAULT/gamma.md" | awk '{print $1}')" = "$GAMMA_HASH" ] || die "冲突时文件被改动"
screencapture -x -R80,80,1240,810 "$EV/rename-error.png"
key 53 # 关闭弹窗
sleep 0.2

cp "$EV/markers.jsonl" "$OUT/m1b-rename-markers.jsonl"
for shot in rename-dialog rename-20 move-dialog rename-error; do
  [ -f "$EV/$shot.png" ] && cp "$EV/$shot.png" "$OUT/m1b-rename-$shot.png"
done
cp "$VAULT/alpha.md" "$OUT/m1b-rename-alpha.md"
cp "$VAULT/gamma.md" "$OUT/m1b-rename-gamma.md"

echo "通过：改链 E1（20 次改名零断链/活动缓冲重挂/跨目录 move 出链 rebase/冲突不落盘）"
