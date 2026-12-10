#!/usr/bin/env bash
# S1 / 链接内核验收（macOS）：真实应用 + 测试钩子 + 真实文件修改。
#
# 覆盖：
#   1. 五类链接（文档/块/同文档/文档嵌入/块嵌入）从索引查询；
#   2. 目标块 ID 被外部删除：块引用 1s 内悬空，文档链接仍 ok；
#   3. 目标文档被删除：文档/块/嵌入全部悬空；
#   4. 删除 .iris 重建后链接状态一致，vault 文件 hash 不变。
#
# 用法：bash scripts/accept-s1.sh
# 前置：pnpm tauri build --debug --no-bundle
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
EV="$WORK/evidence"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out accept-s1)"
mkdir -p "$VAULT" "$EV" "$OUT"

A="$VAULT/a.md"
B="$VAULT/b.md"
printf '# A ^a0a0a\n\n见 [文档 B](b.md)。\n\n见 [块 B](b.md#^b0b0b)。\n\n见 [同文档](#^a0a0a)。\n\n[嵌入 B](b.md){.embed}\n\n[嵌入块 B](b.md#^b0b0b){.embed}\n' >"$A"
printf '# B ^b0b0b\n\n正文 B\n' >"$B"

wait_marker() { # file, fixed string, tries(0.1s)
  local file=$1 pattern=$2 tries=${3:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$file" ] && grep -Fq "$pattern" "$file"; then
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

launch() {
  IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="a.md" \
  IRIS_TEST_BACKLINK_DOC="b.md" IRIS_EVIDENCE_DIR="$EV" \
  IRIS_AUDIT_DIR="$WORK/audit" "$APP" >"$WORK/app.log" 2>&1 &
  APP_PID=$!
}

echo "启动应用…"
launch
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || {
  echo "失败：editor_ready 超时" >&2
  kill_app
  exit 1
}
wait_marker "$EV/markers.jsonl" '"step":"links_for_source"' 100 || {
  echo "失败：links_for_source 未返回" >&2
  kill_app
  exit 1
}
wait_marker "$EV/markers.jsonl" '"step":"backlinks_for"' 100 || {
  echo "失败：backlinks_for 未返回" >&2
  kill_app
  exit 1
}

# 启动态：a.md 5 条链接全 ok；b.md 4 条反链全 ok。
python3 - "$EV/markers.jsonl" <<'PY'
import json
import sys

path = sys.argv[1]
out = {"links_for_source": None, "backlinks_for": None}
for line in open(path, encoding="utf-8"):
    row = json.loads(line)
    if row["step"] in out:
        out[row["step"]] = row["data"]

links = out["links_for_source"]["links"]
assert len(links) == 5, f"五类链接数量不符：{len(links)}"
assert [l["kind"] for l in links] == ["doc", "block", "block", "embed", "embed"], links
assert all(l["status"] == "ok" for l in links), links
backlinks = out["backlinks_for"]["backlinks"]
assert len(backlinks) == 4, f"b.md 反链数量不符：{len(backlinks)}"
assert all(b["status"] == "ok" for b in backlinks), backlinks
print("startup_links_ok=true")
PY

echo "外部删除目标块 ID…"
T0=$(python3 -c 'import time; print(time.time())')
printf '# B\n\n正文 B\n' >"$B"
python3 - "$EV/markers.jsonl" "$T0" >"$EV/block-ms.txt" <<'PY'
import json
import sys
import time

path, started = sys.argv[1], float(sys.argv[2])
deadline = time.time() + 1.0
while time.time() < deadline:
    for line in open(path, encoding="utf-8"):
        row = json.loads(line)
        if row["step"] != "links_after_change":
            continue
        links = row["data"]["links"]
        if len(links) == 5 and sum(l["status"] == "dangling" for l in links) == 2:
            elapsed = time.time() - started
            assert elapsed < 1.0, f"外部改目标到状态更新超过 1s：{elapsed:.3f}s"
            print(f"target_block_change_ms={int(elapsed * 1000)}")
            sys.exit(0)
    time.sleep(0.05)
raise SystemExit("1s 内未看到块引用悬空")
PY

echo "外部删除目标文档…"
T0=$(python3 -c 'import time; print(time.time())')
rm "$B"
python3 - "$EV/markers.jsonl" "$T0" >"$EV/doc-ms.txt" <<'PY'
import json
import sys
import time

path, started = sys.argv[1], float(sys.argv[2])
deadline = time.time() + 1.0
while time.time() < deadline:
    for line in open(path, encoding="utf-8"):
        row = json.loads(line)
        if row["step"] != "links_after_change":
            continue
        links = row["data"]["links"]
        if len(links) == 5 and sum(l["status"] == "dangling" for l in links) == 4:
            elapsed = time.time() - started
            assert elapsed < 1.0, f"目标文档删除到状态更新超过 1s：{elapsed:.3f}s"
            print(f"target_doc_delete_ms={int(elapsed * 1000)}")
            sys.exit(0)
    time.sleep(0.05)
raise SystemExit("1s 内未看到目标文档悬空")
PY

kill_app
mv "$EV/markers.jsonl" "$EV/markers-run1.jsonl"

# 删除 .iris 重建：文件 hash 不变，链接状态一致。
BEFORE=$(shasum -a 256 "$A" | awk '{print $1}')
rm -rf "$VAULT/.iris"
echo "删除 .iris 后重开…"
launch
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 200 || {
  echo "失败：重开后 editor_ready 超时" >&2
  kill_app
  exit 1
}
wait_marker "$EV/markers.jsonl" '"step":"links_for_source"' 100 || {
  echo "失败：重开后 links_for_source 未返回" >&2
  kill_app
  exit 1
}
AFTER=$(shasum -a 256 "$A" | awk '{print $1}')
[ "$BEFORE" = "$AFTER" ] || {
  echo "失败：重建索引修改了 vault 文件" >&2
  kill_app
  exit 1
}
[ -f "$VAULT/.iris/index.sqlite3" ] || {
  echo "失败：未重建索引数据库" >&2
  kill_app
  exit 1
}
python3 - "$EV/markers.jsonl" "$A" "$B" <<'PY'
import json
import sys

path, a, b = sys.argv[1], sys.argv[2], sys.argv[3]
data = None
for line in open(path, encoding="utf-8"):
    row = json.loads(line)
    if row["step"] == "links_for_source":
        data = row["data"]
assert data is not None
links = data["links"]
assert len(links) == 5, links
assert sum(l["status"] == "dangling" for l in links) == 4, links
assert [l["status"] for l in links][2] == "ok", "同文档引用仍应有效"
print("rebuild_links_ok=true")
PY

kill_app
trap - EXIT
cat "$EV/markers-run1.jsonl" "$EV/markers.jsonl" >"$EV/markers-all.jsonl"

cat >"$EV/disk-check.txt" <<EOF
S1 / 链接内核 E1 验收（真实应用）
fixture=a.md (5 links: doc/block/same-doc/doc-embed/block-embed), b.md (# B ^b0b0b)
startup: 5 links ok; b.md backlinks=4 ok
target-block-id-removed: block refs dangling in $(sed 's/.*=//' "$EV/block-ms.txt")ms; doc links ok
target-doc-deleted: 4 links dangling in $(sed 's/.*=//' "$EV/doc-ms.txt")ms (same-doc ref ok)
a.md sha256 before rebuild=$BEFORE
a.md sha256 after rebuild =$AFTER
index_rebuilt=$( [ -f "$VAULT/.iris/index.sqlite3" ] && echo true || echo false )
ok=true
EOF

cp "$EV/markers-all.jsonl" "$OUT/m1a-s1-links.jsonl"
cp "$EV/disk-check.txt" "$OUT/m1a-s1-links-disk.txt"

echo "S1 验收通过。"
echo "Evidence:"
echo "  $OUT/m1a-s1-links.jsonl"
echo "  $OUT/m1a-s1-links-disk.txt"
rm -rf "$WORK"
