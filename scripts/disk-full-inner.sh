#!/usr/bin/env bash
# disk-full-check 的内层：在挂载好的小卷上执行写入闸门校验（S5 §4.3 行 2）。
# 期望：小写入成功 → 大写入失败 → 原文件不变 → 临时文件清理。
set -eu
VOL="$1"
BIN="$(cd "$(dirname "$0")/.." && pwd)/target/debug/examples/write_loop"

# 1) 小写入成功（经真实写入闸门）
"$BIN" --write-once "$VOL" "small.md" 1024
BEFORE=$(shasum -a 256 "$VOL/small.md" | awk '{print $1}')

# 2) 16MB 写入必须失败
if "$BIN" --write-once "$VOL" "small.md" $((16 * 1024 * 1024)); then
  echo "FAIL：16MB 写入竟成功（小卷未生效）" >&2
  exit 1
fi

# 3) 原文件内容必须完全不变
AFTER=$(shasum -a 256 "$VOL/small.md" | awk '{print $1}')
if [ "$BEFORE" != "$AFTER" ]; then
  echo "FAIL：原文件被破坏（hash 变化）" >&2
  exit 1
fi

# 4) 临时文件清理
"$BIN" --purge "$VOL"
LEFT=$(find "$VOL/.iris/tmp" -type f 2>/dev/null | wc -l | tr -d ' ')
if [ "$LEFT" -ne 0 ]; then
  echo "FAIL：临时文件残留 $LEFT 个" >&2
  exit 1
fi
echo "磁盘满检查通过：写入失败、原文件内容 hash 不变、临时文件已清理"
