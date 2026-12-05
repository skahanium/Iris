#!/usr/bin/env bash
# M1b 属性读取预算（2k，观测 + 防退化上界；20k 属性读取在 perf-search --full）。
# 用法：bash scripts/perf-properties.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_out perf-properties)"
mkdir -p "$OUT"

{
  echo "M1b 属性读取（v0.3.0）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  cargo test -p iris-core --test properties perf_2k_single_doc_property_read -- --nocapture
  echo "说明：target=16ms 为 spec §4.2 目标线，不判缺陷；测试内 250ms 仅防退化。"
  echo "20k 属性读取见 perf-search.sh --full 的 properties_20k 行。"
  echo "ok=observed"
} 2>&1 | tee "$OUT/m1b-properties-perf.txt"
