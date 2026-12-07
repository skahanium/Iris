#!/usr/bin/env bash
# 崩溃注入（S2 §4.6）：随机 50–500ms kill -9 写入循环，重复 50 轮。
# 每轮校验（S5 §4.1）：目标文件可解析（完整旧内容或完整新内容，固定内容即全 'A' × 1MB）；
# 清理后 `.iris/tmp/` 无残留临时文件（与"重启清理后无残留"口径一致）；索引能重建。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ROUNDS="${ROUNDS:-50}"
PY="${MIMO_PYTHON:-python3}"

# 二进制路径跟随 cargo 的 target 目录：CARGO_TARGET_DIR（或 .cargo/config.toml 的
# build.target-dir）都可能把它从默认的 $ROOT/target 改走——写死 $ROOT/target 会在这类
# 机器上以 exit 127 失败。Windows 上还要补 .exe 后缀。
TARGET_DIR="${CARGO_TARGET_DIR:-}"
if [ -z "$TARGET_DIR" ]; then
  TARGET_DIR="$(cargo metadata --format-version 1 --no-deps --manifest-path "$ROOT/Cargo.toml" 2>/dev/null |
    "$PY" -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' 2>/dev/null || true)"
fi
TARGET_DIR="${TARGET_DIR:-$ROOT/target}"
BIN="$TARGET_DIR/debug/examples/write_loop"
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) BIN="$BIN.exe" ;;
esac

echo "构建 write_loop…"
cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
VAULT="$TMP/vault"
mkdir -p "$VAULT"
REL="notes.md"

# 固定内容基准：1MB 全 'A'；预置目标，保证第一轮起就有可校验的完整旧内容
head -c 1048576 /dev/zero | tr '\0' 'A' >"$TMP/expected"
cp "$TMP/expected" "$VAULT/$REL"
export IRIS_WRITE_TRACE="$TMP/trace.jsonl"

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

WRITES=$(wc -l <"$TMP/trace.jsonl" 2>/dev/null | tr -d ' ')
if [ "${WRITES:-0}" -eq 0 ]; then
  echo "失败：$ROUNDS 轮没有任何一次真实写入（trace 为空）" >&2
  exit 1
fi

# 生产清理路径（3600s）的哨兵：旧文件删除、fresh 保留。
mkdir -p "$VAULT/.iris/tmp"
OLD="$VAULT/.iris/tmp/old-sentinel"
FRESH="$VAULT/.iris/tmp/fresh-sentinel"
printf x >"$OLD"
printf y >"$FRESH"
touch -t 202001010000 "$OLD"
"$BIN" --cleanup-production "$VAULT"
if [ -e "$OLD" ]; then
  echo "失败：生产清理未删除过期临时文件" >&2
  exit 1
fi
if [ ! -e "$FRESH" ]; then
  echo "失败：生产清理误删未过期临时文件" >&2
  exit 1
fi
rm -f "$FRESH"

echo
echo "崩溃注入 $ROUNDS 轮全部通过：真实写入 $WRITES 次、无半截文件、生产清理边界正确、索引每轮可重建"
