#!/usr/bin/env bash
# M2 S2 视图查询 E3（headless，release/基准机可复跑）。
# 用法：bash scripts/perf-views.sh [--full] [--out <目录>] [--help]
#   --full  追加 20k 视图查询（release，约 1–3 分钟）
#   --out   证据输出目录（缺省临时目录；指向历史/已入库证据目录会被守卫拒绝，
#           docs/README 维护规则 8；nightly 传 ${RUNNER_TEMP}）
# 口径（v0.4.1）：阈值即 spec §4.1 预算本身；单线程运行（并行会互相抢 CPU 造成假回归）。
# 口径：release；debug 下 SQLite 未优化，不代表用户构建。
# v0.4.1 起 spec §4.1 已有「视图查询」预算，测试内阈值即预算本身
# （2k p95 < 50ms 硬门槛 / 20k p95 < 200ms 记录线）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT=""
FULL=0

usage() {
  cat <<'EOF'
用法：bash scripts/perf-views.sh [--full] [--out <目录>] [--help]
  --full       追加 20k 视图查询（release，约 1–3 分钟）
  --out <目录> 证据输出目录（缺省临时目录；历史证据目录会被拒绝）
  --help       显示本帮助
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --full) FULL=1 ;;
    --out)
      OUT="${2:-}"
      [ -n "$OUT" ] || {
        echo "--out 需要目录参数" >&2
        exit 2
      }
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "用法：bash scripts/perf-views.sh [--full] [--out <目录>]" >&2
      exit 2
      ;;
  esac
  shift
done
# 缺省临时目录；显式 --out 走守卫（拒绝历史里程碑与已入库证据目录）
if [ -n "$OUT" ]; then
  OUT="$(evidence_guard_dir "$OUT")"
else
  OUT="$(evidence_out perf-views)"
fi
TARGET="$OUT/m2-views-perf.txt"

{
  echo "视图查询与 tag: 过滤性能门（v0.4.1 · spec §4.1：2k p95<50ms / 20k p95<200ms）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "branch=$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
  echo "head=$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"
  cargo test --release -p iris-core --test view_perf view_query_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  cargo test --release -p iris-core --test view_perf tag_filter_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  cargo test --release -p iris-core --test view_perf view_query_full_dsl_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  if [ "$FULL" = "1" ]; then
    cargo test --release -p iris-core --test view_perf view_query_20k_p50_p95 -- --ignored --nocapture --test-threads=1
  else
    echo "20k: 未运行（加 --full 运行规模观测）"
  fi
  echo "ok=observed"
} 2>&1 | tee "$TARGET"
echo "证据：${TARGET}"
