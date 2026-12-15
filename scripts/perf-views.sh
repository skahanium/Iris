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
# v0.11.7：证据文件名去掉写死的 `m2-` 前缀（那是 M2 阶段的里程碑名，与当前里程碑无关），
# 改用中性名；目录仍由调用方给（nightly 传 ${RUNNER_TEMP}，验收时传版本证据目录）。
TARGET="$OUT/views-perf.txt"

# v0.11.7：补脏树守卫。perf-gui.sh 一直有，本脚本没有——于是本地脏树跑完再提交，
# 证据的 head= 必然指向被测代码入库之前的提交（evidence-out.sh 注释记的同一类问题）。
# IRIS_ALLOW_DIRTY=1 显式接受（输出会盖 dirty=yes）。
evidence_guard_clean_tree || exit 2
# v0.11.15：机器负载守卫（debt G14）。假回归的根因是「测量时机器在忙」——
# v0.11.10 验收时 Spotlight 在扫 5GB 实验语料 + 门禁余热未退，8 个用例一致慢 10–20%。
evidence_guard_machine_idle || exit 2

{
  echo "视图查询与 tag: 过滤性能门（spec §4.1：2k p95<50ms / 20k p95<200ms）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  evidence_meta_lines
  evidence_loadavg_line
  echo "profile=release"
  echo "threads=1"
  cargo test --release -p iris-core --test view_perf view_query_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  cargo test --release -p iris-core --test view_perf tag_filter_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  cargo test --release -p iris-core --test view_perf view_query_full_dsl_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  # v0.11.7：接线反链用例。它们自 v0.5.0 起就存在，但 `#[ignore]` reason 声称「由
  # scripts/perf-views.sh [--full] 显式运行」而本脚本与 nightly 都没调——死代码。
  cargo test --release -p iris-core --test view_perf view_query_backlinks_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  # v0.11.7：补 spec §4.1 要求但从未测的无 `limit` 形态（「limit: 200 与无 limit 两种
  # 形态分别记录」）。无 limit 时服务端 5000 行上限生效，20k 会置 truncated=true。
  cargo test --release -p iris-core --test view_perf view_query_no_limit_2k_p50_p95 -- --ignored --nocapture --test-threads=1
  if [ "$FULL" = "1" ]; then
    cargo test --release -p iris-core --test view_perf view_query_20k_p50_p95 -- --ignored --nocapture --test-threads=1
    cargo test --release -p iris-core --test view_perf view_query_backlinks_20k_p50_p95 -- --ignored --nocapture --test-threads=1
cargo test --release -p iris-core --test view_perf view_query_no_limit_20k_p50_p95 -- --ignored --nocapture --test-threads=1
cargo test --release -p iris-core --test view_perf open_20k_and_verify_baseline -- --ignored --nocapture --test-threads=1
  else
    echo "20k: 未运行（加 --full 运行规模观测）"
  fi
  echo "ok=observed"
} 2>&1 | tee "$TARGET"
echo "证据：${TARGET}"
