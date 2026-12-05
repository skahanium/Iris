#!/usr/bin/env bash
# M3 S2 黄金样例对拍（铁律 8 / spec §2.8）。
#
# 三件套：Typst 源逐行 diff、docx 文本层 diff（Rust 测试内断言）、
# PDF 文本层 diff（本脚本：**现场新生成的 PDF vs 入库基线 PDF**，两者用同一个
# pypdf 在本次运行内抽取文本后比对）。
#
# v0.5.0 自检发现的三处后门已封：
#   - 旧实现比的是「入库 PDF vs 入库 PDF 文本基线」，从不读本次产物 → 永远通过；
#   - 基线缺失时用被测产物自建基线并报成功；
#   - --update 后不刷新 fixture.pdf.txt，下次对拍拿新 PDF 比旧基线误报。
#
# S3.5 修正（PDF 文本层对拍口径）：
#   旧口径比的是「现场 PDF 文本 vs 预录的 expected/fixture.pdf.txt」。`.txt` 是
#   用**某一版** pypdf 抽出来的，而 pypdf 的文本抽取随版本变化——S3.5 期间实测：
#   现场 PDF 与基线 PDF **SHA-256 完全相同**，但用 pypdf 7.2.0 抽出的文本与旧版
#   预录的 `.txt` 差 43 字符（数学字形 `𝑂(𝑛2𝑑)` vs `𝑂`），门禁误报失败。
#   现口径改为「现场 PDF vs 基线 PDF，同一 pypdf 现场抽取」——工具版本无关，
#   且断言更强（同时覆盖基线 PDF 自身）。`fixture.pdf.txt` 降级为**人工复核用**
#   的可读记录，不再是门禁判据；其抽取结果依赖 pypdf 版本，ci.yml 已固定版本。
#
# 前置：bash scripts/fetch-export-deps.sh（Pandoc 3.14 + OFL 字体）；
#       PDF 文本层抽取需要 pypdf（缺失 → 打印 SKIP 并以 77 退出）。
# 用法：bash scripts/accept-m3-export.sh [--update | --help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GOLDEN="$ROOT/tests/golden/m3-export"
EXPECTED="$GOLDEN/expected"
PY="${MIMO_PYTHON:-python3}"
PINS="$ROOT/scripts/export-pins.json"
UPDATE="${1:-}"

usage() {
  cat <<'EOF'
用法：bash scripts/accept-m3-export.sh [--update | --help]
  （无参数）  跑黄金测试 + PDF 文本层对拍：现场 target/m3-golden/fixture.pdf vs
              入库基线 expected/fixture.pdf（同一 pypdf 现场抽取后比对）；基线缺失即失败
  --update    先以 IRIS_UPDATE_GOLDEN=1 更新 typst/docx/docx.txt 基线，
              再同步 expected/fixture.pdf 并重新生成 expected/fixture.pdf.txt
              （人工复核后提交）
  --help      显示本帮助
退出码：0 通过；1 失败；77 SKIP（pypdf 不可用，PDF 文本层未对拍，不计入通过）
EOF
}

case "$UPDATE" in
  "" | --update) ;;
  -h | --help)
    usage
    exit 0
    ;;
  *)
    echo "未知参数：$UPDATE" >&2
    usage >&2
    exit 2
    ;;
esac

# 随包 Pandoc 路径以 pins 为真相（不硬编码版本目录）。
PANDOC="$("$PY" - "$PINS" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    print(json.load(fh)["pandoc"]["exe"])
PY
)"
PANDOC="$ROOT/$PANDOC"
export IRIS_PANDOC="$PANDOC"

echo "== 前置：导出依赖"
if ! bash "$ROOT/scripts/fetch-export-deps.sh" --check; then
  echo "导出依赖未就位；先运行 bash scripts/fetch-export-deps.sh" >&2
  exit 1
fi

# 基线存在性前置检查：缺基线不是通过，必须显式失败。
BASELINES=(fixture.typst fixture.docx fixture.docx.txt fixture.pdf.txt fixture.pdf)
if [ "$UPDATE" != "--update" ]; then
  missing=0
  for f in "${BASELINES[@]}"; do
    if [ ! -s "$EXPECTED/$f" ]; then
      echo "缺黄金基线：$EXPECTED/${f}（用 --update 生成后人工复核再提交）" >&2
      missing=1
    fi
  done
  [ "$missing" -eq 0 ] || exit 1
fi

LOG="$(mktemp)"
trap 'rm -f "$LOG"' EXIT
START="$("$PY" -c 'import time; print(time.time())')"

echo "== 生成三件套（Rust 管线）"
if [ "$UPDATE" = "--update" ]; then
  if ! IRIS_UPDATE_GOLDEN=1 cargo test -p iris-core --test export_pipeline golden_fixture \
    -- --nocapture 2>&1 | tee "$LOG"; then
    echo "Rust 黄金测试失败（--update 模式）" >&2
    exit 1
  fi
else
  if ! cargo test -p iris-core --test export_pipeline golden_fixture -- --nocapture 2>&1 | tee "$LOG"; then
    echo "Rust 黄金测试失败（typst 源 / docx 文本层对拍未通过）" >&2
    exit 1
  fi
fi

# 现场产物目录：优先用测试打印的 GOLDEN_OUT_DIR，缺失则回退到约定路径。
OUT_DIR="$(sed -n 's/^GOLDEN_OUT_DIR=//p' "$LOG" | tail -1)"
if [ -z "$OUT_DIR" ]; then
  OUT_DIR="$ROOT/target/m3-golden"
  echo "提示：测试未打印 GOLDEN_OUT_DIR，回退到约定目录 $OUT_DIR"
fi
LIVE_PDF="$OUT_DIR/fixture.pdf"
if [ ! -s "$LIVE_PDF" ]; then
  echo "缺现场产物：${LIVE_PDF}（测试必须把本次生成的三件套写到该目录）" >&2
  exit 1
fi
# 新鲜度：现场产物必须是本次运行产生的，防止拿旧产物冒充。
if ! "$PY" - "$LIVE_PDF" "$START" <<'PY'
import os, sys
if os.path.getmtime(sys.argv[1]) < float(sys.argv[2]):
    raise SystemExit(1)
PY
then
  echo "现场产物不是本次生成的（mtime 早于脚本启动）：$LIVE_PDF" >&2
  exit 1
fi
echo "现场 PDF：${LIVE_PDF}（本次生成，mtime 新鲜）"

extract_pdf_text() { # extract_pdf_text <pdf> —— 失败时以 77（缺 pypdf）退出
  "$PY" - "$1" <<'PY'
import sys
try:
    from pypdf import PdfReader
except ImportError:
    print("SKIP: pypdf 不可用（PDF 文本层抽取需要 pypdf）")
    raise SystemExit(77)
reader = PdfReader(sys.argv[1])
sys.stdout.write("\n".join((page.extract_text() or "") for page in reader.pages))
PY
}

if [ "$UPDATE" = "--update" ]; then
  echo "== 从现场 PDF 重新生成 PDF 文本层基线"
  set +e
  TEXT="$(extract_pdf_text "$LIVE_PDF")"
  code=$?
  set -e
  if [ "$code" -eq 77 ]; then
    echo "$TEXT"
    echo "SKIP：pypdf 不可用，expected/fixture.pdf.txt 未刷新（不计入通过）"
    exit 77
  fi
  [ "$code" -eq 0 ] || exit "$code"
  # 与旧基线同口径写入（不补尾换行）；逐行剥行尾空白，避免 git diff --check 报错
  printf '%s' "$TEXT" | sed -e 's/[[:space:]]*$//' >"$EXPECTED/fixture.pdf.txt"
  # 测试侧不更新 PDF 二进制基线；此处一并刷新，避免三件套里留旧 PDF。
  if ! cmp -s "$LIVE_PDF" "$EXPECTED/fixture.pdf"; then
    cp "$LIVE_PDF" "$EXPECTED/fixture.pdf"
    echo "已同步 expected/fixture.pdf（测试侧不更新该二进制基线）"
  fi
  echo "黄金样例已更新：${EXPECTED}（人工复核后提交）"
  exit 0
fi

echo "== PDF 文本层对拍（现场 PDF vs 入库基线 PDF，同一 pypdf 现场抽取）"
set +e
"$PY" - "$LIVE_PDF" "$EXPECTED/fixture.pdf" <<'PY'
import re, sys, pathlib

try:
    from pypdf import PdfReader
except ImportError:
    print("SKIP: pypdf 不可用（PDF 文本层 diff 需要 pypdf）")
    raise SystemExit(77)

live_pdf = pathlib.Path(sys.argv[1])
base_pdf = pathlib.Path(sys.argv[2])
for p in (live_pdf, base_pdf):
    if not p.is_file():
        print(f"缺基线：{p}")
        raise SystemExit(1)


def text_of(path: pathlib.Path) -> str:
    """用**本次运行的同一个 pypdf** 抽取——两边同工具，版本差异不进入判据。"""
    return "\n".join(
        (page.extract_text() or "") for page in PdfReader(str(path)).pages
    )


# 归一空白后逐 token 对比（PDF 抽取的空白随字体布局微动）
norm = lambda s: re.sub(r"\s+", " ", s).strip()
got_n, want_n = norm(text_of(live_pdf)), norm(text_of(base_pdf))
print(f"现场 PDF 文本 {len(got_n)} 字符 / 基线 PDF 文本 {len(want_n)} 字符（归一空白后）")
if got_n == want_n:
    print(f"PDF 文本层 diff 通过（现场 {live_pdf} vs 基线 {base_pdf}）")
    raise SystemExit(0)

print("PDF 文本层不一致（现场 PDF vs 入库基线 PDF）：")
got_tokens, want_tokens = got_n.split(), want_n.split()
for i, (a, b) in enumerate(zip(got_tokens, want_tokens)):
    if a != b:
        print(f"  首个差异 token#{i}: 基线「{a}」现场「{b}」")
        break
else:
    print(f"  前缀一致，长度不同：基线 {len(want_tokens)} token / 现场 {len(got_tokens)} token")
print("  若确认是预期变更：bash scripts/accept-m3-export.sh --update 后人工复核再提交")
raise SystemExit(1)
PY
code=$?
set -e
if [ "$code" -eq 77 ]; then
  echo "SKIP：pypdf 不可用，PDF 文本层未对拍（不计入通过）"
  exit 77
fi
[ "$code" -eq 0 ] || exit "$code"

echo "== 文档级回归（报告用）"
ls -la "$EXPECTED"/fixture.docx "$EXPECTED"/fixture.typst "$EXPECTED"/fixture.pdf "$LIVE_PDF"
echo "黄金样例对拍通过（typst/docx 见 Rust 断言，pdf 见上方现场 vs 基线 diff）"
