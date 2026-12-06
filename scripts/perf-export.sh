#!/usr/bin/env bash
# M3 S2 导出预算（spec §4.1：3 万字 + 20 图，PDF <10s、docx <5s；release）。
#
# 口径：连续跑 N 次（缺省 5）取中位数，同时记录 min/max 与每次实测值；
# 预算值从测试打印的那一行解析，不在本脚本硬编码。
# 证据：docs/m3/evidence/v<版本>/export-budget.txt（含原始输出，不手抄数字）。
# 用法：bash scripts/perf-export.sh [--runs N] [--out <文件>] [--help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"
PINS="$ROOT/scripts/export-pins.json"
RUNS="${IRIS_PERF_EXPORT_RUNS:-5}"
# v0.6.0 S12 修：lib 必须在首次使用 evidence_version_dir 之前 source
# （v0.5.3 的 S1 把 OUT 改成 evidence_version_dir，但 source 在其后——
#  函数还不存在，`command not found` 后 set -e 退出；脚本此前未实跑故未暴露）。
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_version_dir)/export-budget.txt"
evidence_guard_clean_tree || exit 2

usage() {
  cat <<'EOF'
用法：bash scripts/perf-export.sh [--runs N] [--out <文件>] [--help]
  --runs N      连续测量次数（缺省 5，取中位数）
  --out <文件>  证据文件（缺省 docs/m3/evidence/v<版本>/export-budget.txt）
  --help        显示本帮助
前置：bash scripts/fetch-export-deps.sh（Pandoc 3.14 + OFL 字体）
解析口径：测试打印的「导出预算：docx Nms（预算 B）/ pdf Nms（预算 B）」一行
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --runs)
      RUNS="${2:-}"
      shift
      ;;
    --out)
      OUT="${2:-}"
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "未知参数：$1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

case "$RUNS" in
  '' | *[!0-9]*)
    echo "--runs 需要正整数：${RUNS}" >&2
    exit 2
    ;;
esac
if [ "$RUNS" -lt 1 ]; then
  echo "--runs 需要正整数：${RUNS}" >&2
  exit 2
fi

PANDOC="$("$PY" - "$PINS" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    print(json.load(fh)["pandoc"]["exe"])
PY
)"
PANDOC="$ROOT/$PANDOC"
export IRIS_PANDOC="$PANDOC"

echo "== 前置：导出依赖"
bash "$ROOT/scripts/fetch-export-deps.sh" --check

RAW_DIR="$(mktemp -d)"
trap 'rm -rf "$RAW_DIR"' EXIT
RUNS_TSV="$RAW_DIR/runs.tsv"
: >"$RUNS_TSV"

parse_line() { # parse_line <行> → "docx_ms docx_budget pdf_ms pdf_budget"；格式不符 exit 2
  "$PY" - "$1" <<'PY'
import re, sys
m = re.search(r"docx\s+(\d+)\s*ms（预算\s*(\d+)）\s*/\s*pdf\s+(\d+)\s*ms（预算\s*(\d+)）", sys.argv[1])
if not m:
    raise SystemExit(2)
print(" ".join(m.groups()))
PY
}

i=1
while [ "$i" -le "$RUNS" ]; do
  RAW="$RAW_DIR/run-$i.log"
  echo "== 第 ${i}/${RUNS} 次（release）"
  status=ok
  if ! cargo test --release -p iris-core --test export_pipeline perf_export_budget \
    -- --ignored --nocapture >"$RAW" 2>&1; then
    status=fail
  fi
  line="$(grep -m1 '导出预算：' "$RAW" || true)"
  if [ -z "$line" ]; then
    echo "第 ${i} 次未打印「导出预算：…」行；原始输出尾部：" >&2
    tail -20 "$RAW" >&2
    exit 1
  fi
  if ! parsed="$(parse_line "$line")"; then
    echo "第 ${i} 次的预算行格式与约定不符：${line}" >&2
    exit 1
  fi
  # shellcheck disable=SC2086
  set -- $parsed
  docx_ms="$1"
  docx_budget="$2"
  pdf_ms="$3"
  pdf_budget="$4"
  echo "  docx=${docx_ms}ms（预算 ${docx_budget}） pdf=${pdf_ms}ms（预算 ${pdf_budget}） status=${status}"
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$i" "$docx_ms" "$docx_budget" "$pdf_ms" "$pdf_budget" "$status" >>"$RUNS_TSV"
  i=$((i + 1))
done

mkdir -p "$(dirname "$OUT")"
"$PY" - "$RUNS_TSV" "$OUT" "$ROOT" "$PANDOC" "$PINS" <<'PY'
import json, pathlib, platform, re, statistics, subprocess, sys, datetime

runs_tsv, out_path, root, pandoc, pins = sys.argv[1:6]
rows = []
for line in pathlib.Path(runs_tsv).read_text(encoding="utf-8").splitlines():
    if not line.strip():
        continue
    idx, docx, docx_b, pdf, pdf_b, status = line.split("\t")
    rows.append((int(idx), int(docx), int(docx_b), int(pdf), int(pdf_b), status))

docx_vals = [r[1] for r in rows]
pdf_vals = [r[3] for r in rows]
docx_budget = rows[0][2]
pdf_budget = rows[0][4]
# 预算以测试打印为准；多次打印不一致说明测试口径漂移，显式失败。
if any(r[2] != docx_budget or r[4] != pdf_budget for r in rows):
    raise SystemExit("多次运行的预算值不一致，测试口径漂移")

def git(*args):
    try:
        return subprocess.check_output(["git", "-C", root, *args], text=True).strip()
    except Exception:
        return "unknown"

def cmd(*args):
    try:
        return subprocess.check_output(list(args), text=True).strip()
    except Exception:
        return "unknown"

pandoc_version = cmd(pandoc, "--version").splitlines()[0] if pandoc != "unknown" else "unknown"
typst_version = "unknown"
lock = pathlib.Path(root) / "Cargo.lock"
if lock.is_file():
    text = lock.read_text(encoding="utf-8")
    m = re.search(r'name = "typst"\nversion = "([^"]+)"', text)
    if m:
        typst_version = m.group(1)
if typst_version == "unknown":
    try:
        typst_version = json.loads(pathlib.Path(pins).read_text(encoding="utf-8"))["typst"]["crate"]
    except Exception:
        pass

median = lambda v: statistics.median(v)
docx_med, pdf_med = median(docx_vals), median(pdf_vals)
failed_runs = [r[0] for r in rows if r[5] != "ok"]
over = docx_med >= docx_budget or pdf_med >= pdf_budget
ok = (not failed_runs) and (not over)

lines = []
lines.append("M3 S2 导出预算（spec §4.1：3 万字 + 20 图；docx <5s、PDF <10s）")
lines.append(f"date={datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')}")
lines.append(f"head={git('rev-parse', '--short', 'HEAD')}")
lines.append(f"branch={git('rev-parse', '--abbrev-ref', 'HEAD')}")
# v0.6.0 S11：补 tree= / dirty=（此前只有 head=，脏树跑完再提交必然指向被测代码
# 入库之前的提交——审计者按 head= 复现会得到相反结果）。
lines.append(f"tree={git('rev-parse', '--short', 'HEAD^{tree}')}")
lines.append("dirty=" + ("yes" if git("status", "--porcelain") else "no"))
lines.append(f"machine={cmd('sysctl', '-n', 'machdep.cpu.brand_string')} / macOS {cmd('sw_vers', '-productVersion')}")
lines.append(f"pandoc_version={pandoc_version}")
lines.append(f"typst_crate_version={typst_version}")
lines.append("profile=release")
lines.append(f"runs={len(rows)}")
lines.append("")
lines.append("每次实测（ms）：")
for idx, docx, _db, pdf, _pb, status in rows:
    lines.append(f"  run{idx}: docx={docx} pdf={pdf} status={status}")
lines.append("")
lines.append(f"docx_ms: median={docx_med} min={min(docx_vals)} max={max(docx_vals)} budget={docx_budget}")
lines.append(f"pdf_ms: median={pdf_med} min={min(pdf_vals)} max={max(pdf_vals)} budget={pdf_budget}")
lines.append(f"failed_runs={','.join(str(i) for i in failed_runs) or 'none'}")
lines.append(f"budget_ok={'true' if not over else 'false'}")
lines.append(f"ok={'pass' if ok else 'fail'}")
lines.append("")
lines.append("原始输出（每轮 cargo test --release … perf_export_budget -- --ignored --nocapture）：")
for idx, *_ in rows:
    raw = pathlib.Path(runs_tsv).parent / f"run-{idx}.log"
    lines.append(f"--- run{idx} ---")
    lines.append(raw.read_text(encoding="utf-8", errors="replace").rstrip())
    lines.append("")

pathlib.Path(out_path).write_text("\n".join(lines) + "\n", encoding="utf-8")
print(f"docx 中位数={docx_med}ms（预算 {docx_budget}）/ pdf 中位数={pdf_med}ms（预算 {pdf_budget}）")
print(f"证据：{out_path}")
print(f"ok={'pass' if ok else 'fail'}")
raise SystemExit(0 if ok else 1)
PY
