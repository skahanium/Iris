#!/usr/bin/env bash
# 崩溃注入（S2 §4.6）：随机 50–500ms kill -9 写入循环，重复 50 轮。
# 每轮校验（S5 §4.1）：目标文件可解析（完整旧内容或完整新内容，固定内容即全 'A' × 1MB）；
# 清理后 `.iris/tmp/` 无残留临时文件（与"重启清理后无残留"口径一致）；索引能重建。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ROUNDS="${ROUNDS:-50}"
BIN="$ROOT/target/debug/examples/write_loop"

echo "构建 write_loop…"
cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
VAULT="$TMP/vault"
mkdir -p "$VAULT"
REL="notes.md"

# 固定内容基准：1MB 全 'A'
head -c 1048576 /dev/zero | tr '\0' 'A' >"$TMP/expected"

for i in $(seq 1 "$ROUNDS"); do
  "$BIN" "$VAULT" "$REL" &
  PID=$!
  DELAY=$(awk 'BEGIN { srand(); printf "%.3f", 0.05 + rand() * 0.45 }')
  sleep "$DELAY"
  kill -9 "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true

  # 目标要么不存在（首轮未写完），要么完整
  if [ -f "$VAULT/$REL" ]; then
    if ! cmp -s "$VAULT/$REL" "$TMP/expected"; then
      echo "第 $i 轮失败：目标文件损坏（非完整旧/新内容）" >&2
      exit 1
    fi
  fi

  # 索引能重建（S5 补充）
  "$BIN" --verify-index "$VAULT" >/dev/null

  # 清理临时文件后必须无残留
  "$BIN" --purge "$VAULT"
  LEFTOVER=$(find "$VAULT/.iris/tmp" -type f 2>/dev/null | wc -l | tr -d ' ')
  if [ "$LEFTOVER" -ne 0 ]; then
    echo "第 $i 轮失败：.iris/tmp 残留 $LEFTOVER 个临时文件" >&2
    exit 1
  fi
  printf '.'
done

echo
echo "崩溃注入 $ROUNDS 轮全部通过：无半截文件、清理后无残留临时文件、索引每轮可重建"
