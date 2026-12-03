#!/usr/bin/env bash
# 门禁原始输出落盘（v0.4.1）。
#
# v0.4.0 的验收档案手抄门禁结论（「fmt 通过 / clippy 零告警 / 358 passed」），
# 与实测不符（fmt 6 处 diff、clippy 退出 101、实测 357）——因为没有原始输出可核。
# 本脚本按 CI 同序跑全部门禁，并把**原始 stdout/stderr** 写入
# docs/m2/evidence/<版本>/gates.txt；验收档案只引用该文件，不再手抄数字。
#
# 用法：bash scripts/gates.sh [输出文件]
#   缺省输出到 docs/m2/evidence/v0.4.1/gates.txt
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$ROOT/docs/m2/evidence/v0.4.1/gates.txt}"
mkdir -p "$(dirname "$OUT")"

FAILED=0

run() {
  local name="$1"
  shift
  echo "=== $name ==="
  echo "\$ $*"
  if "$@" 2>&1; then
    echo "--- $name: PASS"
  else
    local code=$?
    echo "--- $name: FAIL (exit $code)"
    FAILED=1
  fi
  echo
}

{
  echo "Iris 门禁原始输出（v0.4.1）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "branch=$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
  echo "head=$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"
  echo "rustc=$(rustc --version 2>/dev/null || echo unknown)"
  echo "node=$(node --version 2>/dev/null || echo unknown)"
  echo

  run "cargo fmt" cargo fmt --check
  run "cargo clippy" cargo clippy --workspace --all-targets -- -D warnings
  run "cargo test" cargo test --workspace --locked
  run "bindings 漂移" git -C "$ROOT" diff --exit-code -- src/ipc/bindings
  run "check-version" bash "$ROOT/scripts/check-version.sh"
  run "pnpm typecheck" pnpm typecheck
  run "pnpm lint" pnpm lint
  run "pnpm test" pnpm test
  run "pnpm build" pnpm build
  run "check-boundaries 自检" bash "$ROOT/scripts/check-boundaries.sh" --self-test
  run "check-boundaries" bash "$ROOT/scripts/check-boundaries.sh"
  run "check-doc-links" bash "$ROOT/scripts/check-doc-links.sh"
  run "check-doc-sync" bash "$ROOT/scripts/check-doc-sync.sh"
  run "git diff --check" git -C "$ROOT" diff --check

  echo "=== 汇总 ==="
  if [ "$FAILED" -eq 0 ]; then
    echo "ok=gates"
  else
    echo "ok=failed"
  fi
} 2>&1 | tee "$OUT"

exit "$FAILED"
