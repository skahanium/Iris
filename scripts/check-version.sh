#!/usr/bin/env bash
# 版本一致性门禁：根 Cargo workspace、package.json、Tauri 配置必须同版本。
# 用法：bash scripts/check-version.sh [expected]；expected 省略时以 Cargo 为准。
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CARGO_VERSION="$(awk '
  /^\[workspace\.package\]/ { in_section = 1; next }
  /^\[/ { in_section = 0 }
  in_section && /^version[[:space:]]*=/ {
    gsub(/["[:space:]]/, "", $0);
    sub(/^version=/, "", $0);
    print;
    exit
  }
' "$ROOT/Cargo.toml")"
NODE_VERSION="$(node -e "process.stdout.write(require('$ROOT/package.json').version)")"
TAURI_VERSION="$(node -e "process.stdout.write(require('$ROOT/src-tauri/tauri.conf.json').version)")"
EXPECTED="${1:-$CARGO_VERSION}"

if [ -z "$CARGO_VERSION" ]; then
  echo "版本检查失败：Cargo.toml 未找到 workspace.package.version" >&2
  exit 1
fi
if [ "$CARGO_VERSION" != "$EXPECTED" ] || [ "$NODE_VERSION" != "$EXPECTED" ] || [ "$TAURI_VERSION" != "$EXPECTED" ]; then
  echo "版本检查失败：expected=$EXPECTED cargo=$CARGO_VERSION package.json=$NODE_VERSION tauri=$TAURI_VERSION" >&2
  exit 1
fi
echo "版本一致：$EXPECTED"
