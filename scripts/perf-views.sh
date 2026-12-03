#!/usr/bin/env bash
# M2 S2 视图查询 E3（headless，release/基准机可复跑）。
# 用法：bash scripts/perf-views.sh [--full]
#   --full  追加 20k 视图查询（release，约 1–3 分钟）
# 口径：release；debug 下 SQLite 未优化，不代表用户构建。
# S0 未给视图查询数值预算；本脚本记录 2k/20k 的 p50/p95 与索引耗时，
# 用测试内宽松上界防退化，正式预算判定留 S6。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/docs/m2/evidence/v0.4.0"
FULL=0
for arg in "$@"; do
  case "$arg" in
    --full) FULL=1 ;;
    *)
      echo "用法：bash scripts/perf-views.sh [--full]" >&2
      exit 2
      ;;
  esac
done
mkdir -p "$OUT"

{
  echo "M2 S2/S4 视图查询与 tag: 过滤 E3（v0.4.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  cargo test --release -p iris-core --test view_perf view_query_2k_p50_p95 -- --ignored --nocapture
  cargo test --release -p iris-core --test view_perf tag_filter_2k_p50_p95 -- --ignored --nocapture
  cargo test --release -p iris-core --test view_perf view_query_full_dsl_2k_p50_p95 -- --ignored --nocapture
  if [ "$FULL" = "1" ]; then
    cargo test --release -p iris-core --test view_perf view_query_20k_p50_p95 -- --ignored --nocapture
  else
    echo "20k: 未运行（加 --full 运行规模观测）"
  fi
  echo "ok=observed"
} 2>&1 | tee "$OUT/m2-views-perf.txt"
