#!/usr/bin/env bash
# M1b S4 / 全文搜索 E1（macOS）：真实应用 + 真实 vault + 键盘/磁盘。
#
# 覆盖：
#  1. ⌘⇧F 打开搜索，输入 ≥3 标量走 FTS，结果含路径/块地址；
#  2. Enter 打开结果并定位块（search_located），搜索不写盘；
#  3. 1–2 标量短查询标 short_query；含空格的多段查询同样走 FTS；
#  4. 标题命中 address=null，仍可打开文档；
#  5. 搜索浮层截图与 markers 归档。
#
# 用法：bash scripts/accept-m1b-search.sh
# 前提：pnpm tauri build --debug --no-bundle；辅助功能权限。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-m1b-search)"
mkdir -p "$VAULT" "$EV" "$OUT"

cat >"$VAULT/a.md" <<'MD'
# 注意力

中文段落包含注意力机制与 architecture 关键词。

## 其他

另一段中文内容。
MD
cat >"$VAULT/文献库.md" <<'MD'
# 文献库

仅标题命中。
MD
HASH_BEFORE="$(shasum -a 256 "$VAULT/a.md" "$VAULT/文献库.md" | shasum -a 256)"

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
key_cmd() { osa -e "tell application \"System Events\" to key code $1 using command down"; }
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
  [ -f "$EV/markers.jsonl" ] && tail -20 "$EV/markers.jsonl" >&2
  exit 1
}

[ -x "$APP" ] || { echo "未找到 ${APP}；先运行 pnpm tauri build --debug --no-bundle" >&2; exit 1; }

IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="a.md" \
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
sleep 0.3

open_search() {
  local before
  before="$(marker_count '"step":"search_opened"')"
  osa -e 'tell application "System Events" to keystroke "f" using {command down, shift down}'
  wait_new '"step":"search_opened"' "$before" 40 || die "⌘⇧F 未打开搜索"
  sleep 0.2
}

type_query() {
  printf '%s' "$1" | pbcopy
  osa -e 'tell application "System Events" to keystroke "v" using command down'
}

# 1) ≥3 标量：FTS 结果 + 块地址
open_search
RESULTS_BEFORE="$(marker_count '"step":"search_results"')"
type_query "注意力机制"
wait_new '"step":"search_results"' "$RESULTS_BEFORE" 60 || die "搜索未返回"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "search_results"]
assert hits, "没有 search_results"
data = hits[-1]["data"]
assert data["query"] == "注意力机制", data
assert data["count"] >= 1, data
assert "a.md" in data["paths"], data
assert any(a for a in data["addresses"] if a), data
assert data["short"] is False, data
print("FTS 结果断言通过:", data["count"])
PY
screencapture -x -R80,80,1240,810 "$EV/results.png"

# 2) Enter 打开并定位块；搜索不改盘
key 36
LOCATED_BEFORE="$(marker_count '"step":"search_located"')"
wait_new '"step":"search_located"' "$LOCATED_BEFORE" 60 || die "搜索结果未定位块"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "search_located"]
assert hits and hits[-1]["data"]["doc"] == "a.md", hits[-1] if hits else "none"
assert hits[-1]["data"]["offset"] >= 0, hits[-1]
print("定位断言通过:", hits[-1]["data"])
PY
screencapture -x -R80,80,1240,810 "$EV/located.png"
sleep 0.2

# 3) 短查询：1–2 标量标记 short_query
open_search
RESULTS_BEFORE="$(marker_count '"step":"search_results"')"
type_query "中文"
wait_new '"step":"search_results"' "$RESULTS_BEFORE" 60 || die "短查询未返回"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "search_results"]
assert hits and hits[-1]["data"]["query"] == "中文", hits[-1] if hits else "none"
assert hits[-1]["data"]["short"] is True, hits[-1]
assert hits[-1]["data"]["count"] >= 1, hits[-1]
print("短查询断言通过")
PY
screencapture -x -R80,80,1240,810 "$EV/short.png"
key 53
sleep 0.2

# 3b) 多段查询：含空格的 ≥3 标量也走 FTS 候选 + 精确复核
open_search
RESULTS_BEFORE="$(marker_count '"step":"search_results"')"
type_query "architecture 关键词"
wait_new '"step":"search_results"' "$RESULTS_BEFORE" 60 || die "多段查询未返回"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "search_results"]
assert hits and hits[-1]["data"]["query"] == "architecture 关键词", hits[-1] if hits else "none"
data = hits[-1]["data"]
assert "a.md" in data["paths"], data
assert data["short"] is False, data
print("多段查询断言通过:", data["count"])
PY
screencapture -x -R80,80,1240,810 "$EV/mixed.png"
key 53
sleep 0.2

# 4) 标题命中：address=null，可打开文档
open_search
RESULTS_BEFORE="$(marker_count '"step":"search_results"')"
type_query "文献库"
wait_new '"step":"search_results"' "$RESULTS_BEFORE" 60 || die "标题查询未返回"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "search_results"]
data = hits[-1]["data"]
assert data["query"] == "文献库", data
assert "文献库.md" in data["paths"], data
assert data["addresses"][data["paths"].index("文献库.md")] is None, data
print("标题命中断言通过")
PY
NAV_BEFORE="$(marker_count '"step":"search_navigated"')"
key 36
wait_new '"step":"search_navigated"' "$NAV_BEFORE" 60 || die "标题结果未打开"
python3 - "$EV/markers.jsonl" <<'PY'
import json, sys
rows = [json.loads(line) for line in open(sys.argv[1], encoding="utf-8") if line.strip()]
hits = [r for r in rows if r.get("step") == "search_navigated"]
assert hits and hits[-1]["data"]["path"] == "文献库.md", hits[-1] if hits else "none"
assert hits[-1]["data"]["address"] is None, hits[-1]
print("标题打开断言通过")
PY
screencapture -x -R80,80,1240,810 "$EV/title.png"

HASH_AFTER="$(shasum -a 256 "$VAULT/a.md" "$VAULT/文献库.md" | shasum -a 256)"
[ "$HASH_BEFORE" = "$HASH_AFTER" ] || die "搜索过程修改了文档"

cp "$EV/markers.jsonl" "$OUT/m1b-search-markers.jsonl"
for shot in results mixed located short title; do
  [ -f "$EV/$shot.png" ] && cp "$EV/$shot.png" "$OUT/m1b-search-$shot.png"
done

echo "通过：全文搜索 E1（FTS/多段/定位/短查询/标题命中/零写入）"
