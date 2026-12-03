#!/usr/bin/env bash
# M2 S2 视图查询 E3（headless，release/基准机可复跑）。
# 用法：bash scripts/perf-views.sh [--full]
#   --full  追加 20k 视图查询（release，约 1–3 分钟）
# 口径（v0.4.1）：阈值即 spec §4.1 预算本身；单线程运行（并行会互相抢 CPU 造成假回归）。
# 口径：release；debug 下 SQLite 未优化，不代表用户构建。
# v0.4.1 起 spec §4.1 已有「视图查询」预算，测试内阈值即预算本身
# （2k p95 < 50ms 硬门槛 / 20k p95 < 200ms 记录线）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/docs/m2/evidence/v0.4.1"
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
  echo "视图查询与 tag: 过滤性能门（v0.4.1 · spec §4.1：2k p95<50ms / 20k p95<200ms）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  cargo test --release -p iris-core --test view_perf view_query_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  cargo test --release -p iris-core --test view_perf tag_filter_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  cargo test --release -p iris-core --test view_perf view_query_full_dsl_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  if [ "$FULL" = "1" ]; then
    cargo test --release -p iris-core --test view_perf view_query_20k_p50_p95 -- --ignored --nocapture --test-threads=1
  else
    echo "20k: 未运行（加 --full 运行规模观测）"
  fi
  echo "ok=observed"
} 2>&1 | tee "$OUT/m2-views-perf.txt"
