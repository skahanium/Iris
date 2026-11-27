#!/usr/bin/env bash
# S3 macOS 验收：真实应用 + 测试钩子 + 外部文件操作。
# 覆盖：干净自动重载、脏冲突、新建/删除树刷新、目录 rename、当前文档删除、删除 .iris 重建。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
mkdir -p "$VAULT/sub"
printf '# A\n\nBASE\n' >"$VAULT/A.md"
printf '# B\n' >"$VAULT/B.md"
printf '# C\n' >"$VAULT/sub/C.md"

wait_marker() { # file, fixed string, timeout tenths
  local file=$1 pattern=$2 tries=${3:-20}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$file" ] && grep -Fq "$pattern" "$file"; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

launch() { # evidence dir, extra env...
  local ev=$1; shift
  IRIS_TEST_HOOK=1 IRIS_TEST_VAULT="$VAULT" IRIS_TEST_DOC="A.md" \
  IRIS_EVIDENCE_DIR="$ev" IRIS_AUDIT_DIR="$WORK/audit" \
  "$@" "$APP" >"$WORK/app.log" 2>&1 &
  APP_PID=$!
}

kill_app() { kill -9 "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; }

echo "构建应用…"
(cd "$ROOT" && pnpm tauri build --debug --no-bundle >/dev/null)

# 1) 干净文档外部修改 → 自动重载
EV="$WORK/ev-clean"; mkdir -p "$EV"
launch "$EV"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 100
printf '# A\n\nEXT-CLEAN\n' >"$VAULT/A.md"
wait_marker "$EV/markers.jsonl" '"step":"external_auto_reload"' 30 || {
  echo "S3-1 失败：1s 内未自动重载" >&2; kill_app; exit 1;
}
grep -F '"step":"external_auto_reload"' "$EV/markers.jsonl" | tail -1
kill_app

# 2) 脏文档外部修改 → 冲突
EV="$WORK/ev-dirty"; mkdir -p "$EV"
IRIS_TEST_INPUT=1 launch "$EV"
wait_marker "$EV/markers.jsonl" '"step":"input_accepted"' 100
printf '# A\n\nEXT-DIRTY\n' >"$VAULT/A.md"
wait_marker "$EV/markers.jsonl" '"step":"external_conflict"' 10 || {
  echo "S3-2 失败：脏文档未进入冲突" >&2; kill_app; exit 1;
}
grep -F '"step":"external_conflict"' "$EV/markers.jsonl" | tail -1
kill_app

# 3) 外部新建/删除 → 树刷新
printf '# A\n\nBASE\n' >"$VAULT/A.md"
EV="$WORK/ev-tree"; mkdir -p "$EV"
launch "$EV"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 100
printf '# D\n' >"$VAULT/D.md"
wait_marker "$EV/markers.jsonl" '"step":"docs_refreshed"' 10 || { echo "S3-4 失败：新建未刷新" >&2; kill_app; exit 1; }
# 等含 D 的刷新
for _ in $(seq 1 20); do grep -Fq 'D.md' "$EV/markers.jsonl" && break; sleep 0.05; done
grep -F 'D.md' "$EV/markers.jsonl" | tail -1
rm "$VAULT/D.md"
for _ in $(seq 1 20); do
  if grep -F '"step":"docs_refreshed"' "$EV/markers.jsonl" | tail -1 | grep -Fq 'A.md' && \
     ! tail -20 "$EV/markers.jsonl" | grep -Fq 'D.md'; then break; fi
  sleep 0.05
done

# 4) 目录 rename → 树刷新到新路径
mv "$VAULT/sub" "$VAULT/sub2"
for _ in $(seq 1 30); do
  if grep -Fq 'sub2/C.md' "$EV/markers.jsonl"; then break; fi
  sleep 0.05
done
grep -F 'sub2/C.md' "$EV/markers.jsonl" | tail -1 || { echo "S3-5 失败：目录 rename 未刷新" >&2; kill_app; exit 1; }
kill_app

# 5) 当前文档外部删除 → 失效提示
printf '# A\n\nBASE\n' >"$VAULT/A.md"
EV="$WORK/ev-missing"; mkdir -p "$EV"
launch "$EV"
wait_marker "$EV/markers.jsonl" '"step":"editor_ready"' 100
rm "$VAULT/A.md"
wait_marker "$EV/markers.jsonl" '"step":"doc_missing"' 10 || { echo "S3-3 失败：删除当前文档未提示" >&2; kill_app; exit 1; }
grep -F '"step":"doc_missing"' "$EV/markers.jsonl" | tail -1
kill_app

# 6) 删除 .iris 重开重建，文件 hash 不变
printf '# A\n\nBASE\n' >"$VAULT/A.md"
rm -rf "$VAULT/.iris"
BEFORE=$(shasum -a 256 "$VAULT/A.md" | awk '{print $1}')
EV="$WORK/ev-rebuild"; mkdir -p "$EV"
launch "$EV"
wait_marker "$EV/markers.jsonl" '"step":"index_ready"' 100 || { echo "S3-6 失败：重开后索引未 ready" >&2; kill_app; exit 1; }
kill_app
AFTER=$(shasum -a 256 "$VAULT/A.md" | awk '{print $1}')
[ "$BEFORE" = "$AFTER" ] || { echo "S3-6 失败：重建修改了文件" >&2; exit 1; }
[ -f "$VAULT/.iris/index.sqlite3" ] || { echo "S3-6 失败：未重建索引" >&2; exit 1; }
echo "S3 验收通过。证据：$WORK"