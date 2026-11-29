#!/usr/bin/env bash
# 磁盘满（模拟小卷）一次性检查（S5 §4.3 行 2）。
# 8MB HFS+ 小卷：先写小文件成功，再写 16MB → 必须失败、原文件不变、临时文件清理。
# 受限环境 hdiutil 挂载可能失败——失败时如实记录跳过原因。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/target/debug/examples/write_loop"
OUT="$ROOT/docs/m1a/evidence/v0.2.1"
mkdir -p "$OUT"
REQUIRE=0
[ "${1:-}" = "--require-disk-full" ] && REQUIRE=1
[ -x "$BIN" ] || cargo build -q -p iris-core --example write_loop --manifest-path "$ROOT/Cargo.toml"

skip() {
  echo "SKIP：$1" >&2
  printf 'S5 磁盘满检查\nstatus=SKIP\nreason=%s\ndate=%s\n' "$1" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    >"$OUT/m1a-disk-full.txt"
  if [ "$REQUIRE" = "1" ]; then
    exit 1
  fi
  exit 77
}

TMP="$(mktemp -d)"
trap 'hdiutil detach "$TMP/vol" 2>/dev/null || true; rm -rf "$TMP"' EXIT
mkdir -p "$TMP/vol"

echo "创建 8MB 小卷…"
if ! hdiutil create -size 8m -fs HFS+ -volname irissmall "$TMP/small.dmg" >/dev/null 2>&1; then
  skip "hdiutil 创建被环境禁止；发布门要求可挂载小卷的 macOS VM"
fi
echo "挂载…"
if ! hdiutil attach -nobrowse -mountpoint "$TMP/vol" "$TMP/small.dmg" >/dev/null 2>&1; then
  skip "hdiutil 挂载失败（环境受限）"
fi

set +e
"$ROOT/scripts/disk-full-inner.sh" "$TMP/vol"
RC=$?
set -e
hdiutil detach "$TMP/vol" >/dev/null 2>&1 || true
if [ "$RC" = "0" ]; then
  cat >"$OUT/m1a-disk-full.txt" <<EOF
S5 磁盘满检查（8MB HFS+ 小卷）
status=PASS
小写入成功 → 16MB 写入失败 → 原文件 hash 不变 → 临时文件清理
date=$(date -u +%Y-%m-%dT%H:%M:%SZ)
ok=true
EOF
else
  printf 'S5 磁盘满检查\nstatus=FAIL\nrc=%s\ndate=%s\nok=false\n' "$RC" \
    "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$OUT/m1a-disk-full.txt"
fi
exit $RC
