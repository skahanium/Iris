#!/usr/bin/env bash
# M1b S4 搜索预算（headless，release/基准机可复跑）。
# 用法：bash scripts/perf-search.sh [--strict] [--full]
#   --strict  断言 2k ≥3 标量 <50ms、1–2 标量 <100ms（默认也断言；保留参数以对齐门禁）
#   --full    追加 20k/500MB 规模搜索（release，约 2–4 分钟）
# 预算口径为 release：debug 下 SQLite/trigram 未优化，不代表用户构建。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out perf-search)"
FULL=0
for arg in "$@"; do
  case "$arg" in
    --full) FULL=1 ;;
    --strict) ;;
    *)
      echo "用法：bash scripts/perf-search.sh [--strict] [--full]" >&2
      exit 2
      ;;
  esac
done
mkdir -p "$OUT"

{
  echo "M1b S4 搜索预算（v0.3.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  cargo test --release -p iris-core --test search search_2k_p95_budget -- --ignored --nocapture
  if [ "$FULL" = "1" ]; then
    cargo test --release -p iris-core --lib scale_20k_docs_500mb_budget -- --ignored --nocapture
  else
    echo "20k: 未运行（加 --full 运行规模搜索）"
  fi
  echo "ok=strict"
} 2>&1 | tee "$OUT/m1b-search-perf.txt"
