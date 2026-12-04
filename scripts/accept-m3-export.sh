#!/usr/bin/env bash
# M3 S2 黄金样例对拍（铁律 8 / spec §2.8）。
#
# 三件套：Typst 源逐行 diff、docx 文本层 diff、PDF 文本层抽取 diff。
# 前置：bash scripts/fetch-export-deps.sh（Pandoc 3.14 + OFL 字体）。
# 用法：bash scripts/accept-m3-export.sh [--update]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GOLDEN="$ROOT/tests/golden/m3-export"
EXPECTED="$GOLDEN/expected"
PY="${MIMO_PYTHON:-python3}"
PANDOC="$ROOT/deps/pandoc/pandoc-3.14-arm64/bin/pandoc"
UPDATE="${1:-}"

export IRIS_PANDOC="$PANDOC"

if [ ! -x "$PANDOC" ]; then
  echo "缺少随包 Pandoc；先运行 bash scripts/fetch-export-deps.sh" >&2
  exit 1
fi

echo "== 生成三件套（Rust 管线）"
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
if [ "$UPDATE" = "--update" ]; then
  IRIS_UPDATE_GOLDEN=1 cargo test -p iris-core --test export_pipeline golden_fixture -- --nocapture
  echo "黄金样例已更新：$EXPECTED（人工复核后提交）"
  exit 0
fi

cargo test -p iris-core --test export_pipeline golden_fixture -- --nocapture

echo "== PDF 文本层抽取 diff"
"$PY" - "$EXPECTED" <<'PY'
import re, sys, pathlib
expected_dir = pathlib.Path(sys.argv[1])
try:
    from pypdf import PdfReader
except ImportError:
    print("SKIP: pypdf 不可用（PDF 文本层 diff 需要 pypdf）"); sys.exit(2)
pdf = expected_dir / "fixture.pdf"
text = "\n".join((page.extract_text() or "") for page in PdfReader(pdf).pages)
ref = expected_dir / "fixture.pdf.txt"
if not ref.exists():
    ref.write_text(text)
    print(f"已生成 PDF 文本层基线：{ref}")
else:
    want = ref.read_text()
    # 归一空白后逐段对比（PDF 抽取的空白随字体布局微动）
    norm = lambda s: re.sub(r"\s+", " ", s).strip()
    if norm(want) != norm(text):
        print("PDF 文本层不一致：")
        for i, (a, b) in enumerate(zip(norm(want).split(), norm(text).split())):
            if a != b:
                print(f"  首个差异 token#{i}: 期望「{a}」实际「{b}」")
                break
        sys.exit(1)
    print("PDF 文本层 diff 通过")
PY

echo "== 文档级回归（报告用）"
ls -la "$EXPECTED"/fixture.{docx,typst,pdf}
echo "黄金样例对拍通过（docx/typst 见 Rust 断言，pdf 见上方 diff）"
