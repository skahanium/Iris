#!/usr/bin/env bash
# 无头性能门（v0.11.7）。
#
# 由 `scripts/gates.sh` 的「基准可编译」步骤调用。该步骤名与 28 步总数**不动**
# （`gates.sh --self-test` 断言步数恰为 28 且段名序列与已入库 gates.txt 逐字一致，
# 而 `--list` 只打印步骤名、不检查命令内容），只把命令从
# `cargo bench -p iris-core --bench m0 --no-run` 换成调用本脚本。
#
# **为什么必须真跑**：此前该步骤是 `--no-run`，所以 `benches/m0.rs` 里的
# `save_30k p95 < 100ms` / `save_id_2k p95 < 100ms` 两个断言从未在门禁里执行过。
# 配合 v0.11.7 新增的 hub-note 用例（1000 条入链），保存预算第一次真正进门禁。
#
# 范围（刻意收窄）：
#   - 只跑 2k 规模。20k（view_perf --full、scale_20k_docs_500mb_budget）跑几分钟，
#     进 behavior 层会让 CI 不可用；它们保持为显式验收脚本（perf-views.sh --full /
#     nightly）。
#   - 不跑 GUI 三项（冷启动 / 内存 / 输入 P95）：需要显示会话与辅助功能权限，
#     见 scripts/perf-gui.sh 与 scripts/perf-release-blackbox.sh。
#
# 口径：release（debug 下 SQLite 未优化，不代表用户构建）；单线程
# （并行会互相抢 CPU 造成假回归，与 perf-views.sh 同口径）。
#
# **本脚本的子段标题用 `--- ` 而非 `=== `（v0.11.14）**：门禁的每个步骤打印 `=== <名> ===`，
# 而 `gates.sh --self-test` 用 `grep '^=== '` 从已入库的 gates.txt 提取「发布层段名序列」
# 做逐字对拍。本脚本作为「基准可编译」步骤的命令，此前自己打印 `=== … ===`，被自检当成了
# 3 个额外步骤（31 vs 28）——v0.11.7 换命令时引入，v0.11.13 入库 gates.txt 才暴露
# （此前各版本都没入库 gates.txt，自检一直走「跳过段名对拍」分支）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "无头性能门（release；单线程；2k 规模）"
echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "rustc=$(rustc --version 2>/dev/null || echo unknown)"
# v0.11.15：记负载（**不加拒绝守卫**——本脚本是门禁步骤，拒跑会卡 CI）。
# 门禁里的 2k 预算断言余量 10–100×，负载污染翻不动它；跨版本对照用的是
# perf-views / perf-gui，那两条有 evidence_guard_machine_idle。
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
evidence_loadavg_line

# —— 1. 内核基准：保存 p95（30k 长文 / 带 ID / 1000 条入链 hub）+ 查询 p95 + 索引体积
echo
echo "--- cargo bench -p iris-core --bench m0 ---"
cargo bench --locked -p iris-core --bench m0

# —— 2. 视图查询：2k 四项（limit:200 / 无 limit / backlinks / DSL 全量 / tag: 过滤）
# 20k 三项不在此（见文件头「范围」）。
echo
echo "--- view_perf 2k（--ignored --nocapture --test-threads=1）---"
for t in \
  view_query_2k_p50_p95 \
  view_query_no_limit_2k_p50_p95 \
  view_query_backlinks_2k_p50_p95 \
  view_query_full_dsl_2k_p50_p95 \
  tag_filter_2k_p50_p95
do
  cargo test --locked --release -p iris-core --test view_perf "$t" -- \
    --ignored --nocapture --test-threads=1
done

# —— 3. 全文检索：FTS（≥3 标量）/ 短查询 LIKE 回退（1–2 标量）/ 多段
echo
echo "--- search_2k_p95_budget（--ignored --nocapture）---"
cargo test --locked --release -p iris-core --test search search_2k_p95_budget -- \
  --ignored --nocapture

# —— 4. parse / IR 成本（v0.12.0 收口）：ADR-0043 的重估触发线「IR 重建 3 万字 P95 > 8ms」
# 由 tests/parse_perf.rs 断言；IR 成本取 parse_stats().syntax_build_nanos 的本线程差值。
echo
echo "--- parse / IR 成本（30k 字；IR P95 ≤ 8ms 断言）---"
cargo test --locked --release -p iris-core --test parse_perf -- \
  --ignored --nocapture --test-threads=1

# —— 5. 视觉回归 CDP 超时夹具（C42；v0.12.20 接线）——
# 该夹具此前不在任何门禁里（git grep 确认无人调用）。放进本 perf 步骤而非新增
# 门禁步骤名（release 28 步 / behavior 9 步的活断言不变）。
echo
echo "--- 视觉回归 CDP 超时夹具（scripts/test-visual-cdp-timeout.mjs）---"
node "$ROOT/scripts/test-visual-cdp-timeout.mjs"

# —— 6. 块身份 800 块墙钟判据（v0.12.20 接线）——
# blockIds.test.ts 的墙钟用例只在 IRIS_PERF_TESTS=1 时运行（默认 it.skip）；
# 此前全仓无人设置该变量 → 实际停跑。放回 perf 步骤，不拖慢普通层的 `pnpm test`。
echo
echo "--- blockIds 800 块墙钟（IRIS_PERF_TESTS=1）---"
IRIS_PERF_TESTS=1 pnpm vitest run src/editor/__tests__/blockIds.test.ts

echo
echo "无头性能门完成（2k 规模 + C42 CDP 夹具 + blockIds 800 块墙钟全绿）"
echo "20k 与 GUI 三项不在本步骤范围：bash scripts/perf-views.sh --full /"
echo "  cargo test --release -p iris-core --lib scale_20k_docs_500mb_budget -- --ignored --nocapture /"
echo "  bash scripts/perf-gui.sh --strict（debug 或 IRIS_PERF_PROFILE=release）"
