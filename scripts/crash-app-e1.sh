#!/usr/bin/env bash
# E1 真实应用崩溃证据（macOS）：自动打开 vault/doc，编辑→⌘S→再编辑→kill -9。
# 依赖：IRIS_TEST_HOOK/IRIS_TEST_VAULT/IRIS_TEST_DOC 测试钩子；辅助功能发送按键。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
ROUNDS="${ROUNDS:-10}"
WORK="$(mktemp -d)"
VAULT="$WORK/vault"
OUT="$ROOT/docs/m1a/evidence/v0.2.3"
mkdir -p "$OUT"
# 测试隔离：同名进程（例如手工验收实例）会让 System Events 把按键发给错误窗口。
pkill -9 -x iris-app 2>/dev/null || true
mkdir -p "$VAULT"
printf '# A\n\nBASE\n' >"$VAULT/A.md"

echo "构建应用与 write_loop…"
(cd "$ROOT" && pnpm tauri build --debug --no-bundle >/dev/null)
cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"

for i in $(seq 1 "$ROUNDS"); do
  AUDIT="$WORK/audit-$i"
  EVIDENCE="$WORK/evidence-$i"
  mkdir -p "$AUDIT" "$EVIDENCE"
  OLD="$WORK/old-$i"
  SEED="$WORK/seed-$i"
  NEW="$WORK/new-$i"
  cp "$VAULT/A.md" "$OLD"
  printf '# A\n\nE1-%s-SEED\n' "$i" >"$SEED"
  printf '# A\n\nE1-%s\n' "$i" >"$NEW"

  IRIS_TEST_HOOK=1 \
  IRIS_TEST_VAULT="$VAULT" \
  IRIS_TEST_DOC=A.md \
  IRIS_EVIDENCE_DIR="$EVIDENCE" \
  IRIS_AUDIT_DIR="$AUDIT" \
    "$APP" >"$WORK/app-$i.log" 2>&1 &
  PID=$!

  # 等待测试钩子完成自动打开和编辑器挂载
  ready=0
  for _ in $(seq 1 80); do
    if grep -q '"step":"editor_ready"' "$EVIDENCE/markers.jsonl" 2>/dev/null; then
      ready=1
      break
    fi
    sleep 0.1
  done
  if [ "$ready" -ne 1 ]; then
    echo "第 $i 轮失败：应用未在 8s 内完成自动打开" >&2
    kill -9 "$PID" 2>/dev/null || true
    exit 1
  fi
  sleep 0.2

  OLD_CLIP=$(pbpaste 2>/dev/null || true)
  pbcopy <"$SEED"
  osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
    -e 'delay 0.2' \
    -e 'tell application "System Events" to keystroke "a" using command down' \
    -e 'delay 0.1' \
    -e 'tell application "System Events" to keystroke "v" using command down' \
    -e 'delay 0.1' \
    -e 'tell application "System Events" to keystroke "s" using command down'
  sleep 0.8
  if ! cmp -s "$VAULT/A.md" "$SEED"; then
    echo "第 $i 轮失败：⌘S 后文件不是 seed（应用编辑/保存未生效）" >&2
    kill -9 "$PID" 2>/dev/null || true
    printf '%s' "$OLD_CLIP" | pbcopy
    exit 1
  fi

  # 第二次编辑后随机 kill；文件只允许完整旧内容或完整新内容
  pbcopy <"$NEW"
  osascript -e 'tell application "System Events" to tell process "iris-app" to set frontmost to true' \
    -e 'delay 0.1' \
    -e 'tell application "System Events" to keystroke "a" using command down' \
    -e 'delay 0.1' \
    -e 'tell application "System Events" to keystroke "v" using command down'
  DELAY=$(awk 'BEGIN { srand(); printf "%.3f", 0.1 + rand() * 0.8 }')
  sleep "$DELAY"
  kill -9 "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true
  printf '%s' "$OLD_CLIP" | pbcopy

  if ! cmp -s "$VAULT/A.md" "$SEED" && ! cmp -s "$VAULT/A.md" "$NEW"; then
    echo "第 $i 轮失败：文件既不是完整旧内容也不是完整新内容" >&2
    exit 1
  fi
  iconv -f utf-8 -t utf-8 "$VAULT/A.md" >/dev/null
  grep -q '"step":"input_accepted"' "$EVIDENCE/markers.jsonl"

  # 审计：至少一条 begin；commit 的 hash 必须与某次落盘内容一致
  SEED_HASH=$("$ROOT/target/debug/examples/write_loop" --hash "$SEED")
  NEW_HASH=$("$ROOT/target/debug/examples/write_loop" --hash "$NEW")
  python3 - "$AUDIT" "$SEED_HASH" "$NEW_HASH" "$PID" <<'PY'
import glob, json, os, sys
audit_dir, seed_hash, new_hash, pid = sys.argv[1:5]
lines = []
for f in glob.glob(os.path.join(audit_dir, "audit.jsonl*")):
    with open(f, encoding="utf-8", errors="strict") as fh:
        for line in fh:
            line = line.strip()
            if line:
                lines.append(json.loads(line))
assert lines, "审计目录为空"
assert any(x.get("fields", {}).get("op") == "begin" for x in lines), "缺 begin"
assert any(x.get("fields", {}).get("pid") == int(pid) for x in lines), "pid 不属于本轮应用"
assert any(x.get("fields", {}).get("actor") for x in lines), "缺 actor"
commit_hashes = {
    x.get("fields", {}).get("hash")
    for x in lines
    if x.get("fields", {}).get("op") == "commit"
}
assert commit_hashes, "缺 commit"
assert commit_hashes <= {seed_hash, new_hash}, f"commit hash 不属于 seed/new：{commit_hashes}"
PY
  if find "$VAULT" -type f -name 'audit*' | grep -q .; then
    echo "第 $i 轮失败：vault 内出现审计文件" >&2
    exit 1
  fi

  "$ROOT/target/debug/examples/write_loop" --verify-index "$VAULT" >/dev/null
  printf '.'
done
echo
echo "E1 应用级崩溃 $ROUNDS 轮通过：自动打开、编辑、⌘S、再编辑、kill -9、审计/索引校验"
echo "证据目录：$WORK"

mkdir -p "$OUT"
: >"$OUT/m1a-crash-markers.jsonl"
for f in "$WORK"/evidence-*/markers.jsonl; do cat "$f" >>"$OUT/m1a-crash-markers.jsonl"; done
: >"$OUT/m1a-crash-audit.jsonl"
for f in "$WORK"/audit-*/audit.jsonl*; do cat "$f" >>"$OUT/m1a-crash-audit.jsonl"; done
cat >"$OUT/m1a-crash.txt" <<EOF
E1 应用级崩溃（debug 构建，真实文件 + kill -9）
rounds=$ROUNDS
markers=$(wc -l <"$OUT/m1a-crash-markers.jsonl" | tr -d ' ')
audit_records=$(wc -l <"$OUT/m1a-crash-audit.jsonl" | tr -d ' ')
每轮：文件只允许完整旧内容或完整新内容；UTF-8 可解码；审计含 begin/commit 且 hash 属于 seed/new；vault 内无审计文件；索引校验通过。
ok=true
EOF
echo "归档：$OUT/m1a-crash-markers.jsonl / m1a-crash-audit.jsonl / m1a-crash.txt"
