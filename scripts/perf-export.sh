#!/usr/bin/env bash
# M3 S2 导出预算（spec §4.1：3 万字 + 20 图，PDF <10s、docx <5s；release）。
# 用法：bash scripts/perf-export.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PANDOC="$ROOT/deps/pandoc/pandoc-3.14-arm64/bin/pandoc"
export IRIS_PANDOC="$PANDOC"

if [ ! -x "$PANDOC" ]; then
  echo "缺少随包 Pandoc；先运行 bash scripts/fetch-export-deps.sh" >&2
  exit 1
fi

cargo test --release -p iris-core --test export_pipeline perf_export_budget -- --ignored --nocapture
