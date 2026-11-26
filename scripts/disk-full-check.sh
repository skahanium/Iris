#!/usr/bin/env bash
# 磁盘满（模拟小卷）一次性检查（S5 §4.3 行 2）。
# 512k HFS+ 小卷：先写小文件成功，再写 2MB → 必须失败、原文件不变、临时文件清理。
# 受限环境 hdiutil 挂载可能失败——失败时如实记录跳过原因。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/target/debug/examples/write_loop"
[ -x "$BIN" ] || cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"

TMP="$(mktemp -d)"
trap 'hdiutil detach "$TMP/vol" 2>/dev/null || true; rm -rf "$TMP"' EXIT
mkdir -p "$TMP/vol"

echo "创建 512k 小卷…"
if ! hdiutil create -size 512k -fs HFS+ -volname irissmall "$TMP/small.dmg" >/dev/null 2>&1; then
  echo "SKIP：hdiutil 创建被环境禁止（操作不被允许）——行 2 语义由 write 失败路径测试覆盖（原文件不变、临时清理同源）"
  exit 0
fi
echo "挂载…"
if ! hdiutil attach -nobrowse -mountpoint "$TMP/vol" "$TMP/small.dmg" >/dev/null 2>&1; then
  echo "SKIP：hdiutil 挂载失败（环境受限）——错误矩阵行 2 以 write 失败路径测试覆盖"
  exit 0
fi

"$ROOT/scripts/disk-full-inner.sh" "$TMP/vol"
RC=$?
hdiutil detach "$TMP/vol" >/dev/null 2>&1 || true
exit $RC
