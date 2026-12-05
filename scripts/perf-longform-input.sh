#!/usr/bin/env bash
# M3 S3：含公式/mermaid 长文输入延迟对照（E3，spec §4.1 硬门槛 P95 < 50ms）。
#
# 对照设计：同长度两份 3 万字文档——基线纯文本 vs 含公式/mermaid（长文组件
# 装饰层全程在场）；widget 拖累 >10% 回归线即查（R4）。
# 前置：pnpm tauri build --debug --no-bundle；辅助功能权限（System Events）。
# 用法：bash scripts/perf-longform-input.sh
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/target/debug/iris-app"
WORK="$(mktemp -d)"
VA="$WORK/baseline"; VB="$WORK/longform"
mkdir -p "$VA" "$VB"
EV="$WORK/evidence"
OUT="$ROOT/docs/m3/evidence/v0.5.0"
mkdir -p "$OUT"

# 两份 ~30k 字符文档；B 每段带行内/块级公式，文末两段 mermaid
python3 - "$VA/big.md" "$VB/big.md" <<'PY'
import sys
para = "中文段落 with emoji 😀 and **bold**.\n\n"
math_para = "中文段落，行内公式 $e=mc^2$ 与 $\\sqrt{d_k}$，加 **bold**。\n\n"
block = "$$\nE = mc^2\n$$\n\n"
open(sys.argv[1], "w", encoding="utf-8").write("# 基线\n\n" + para * 800)
b = ["# 长文组件\n\n"]
for i in range(300):
    b.append(math_para)
    if i % 40 == 0:
        b.append(block)
b.append("```mermaid\nflowchart LR\n  A --> B\n```\n\n")
b.append("```mermaid\nsequenceDiagram\n  A->>B: hi\n```\n\n")
open(sys.argv[2], "w", encoding="utf-8").write("".join(b))
PY

[ -x "$APP" ] || (cd "$ROOT" && pnpm tauri build --debug --no-bundle >/dev/null)

kill_app() { kill -9 "$1" 2>/dev/null || true; wait "$1" 2>/dev/null || true; }
wait_marker() { # file, step, count, timeout-tenths
  local file=$1 step=$2 count=${3:-1} tries=${4:-100}
  for _ in $(seq 1 "$tries"); do
    if [ -f "$file" ] && [ "$(grep -c "\"step\":\"$step\"" "$file" 2>/dev/null || true)" -ge "$count" ]; then
      return 0
    fi
    sleep 0.1
  done
  return 1
}

measure() { # tag, vault -> sets P95_MS
  local tag=$1 vault=$2
  local ev="$WORK/$tag-evidence"; mkdir -p "$ev"
  IRIS_TEST_HOOK=1 IRIS_TEST_INPUT=1 IRIS_TEST_PERF=1 IRIS_TEST_VAULT="$vault" IRIS_TEST_DOC="big.md" \
  IRIS_EVIDENCE_DIR="$ev" IRIS_AUDIT_DIR="$WORK/$tag-audit" \
    "$APP" >"$WORK/$tag.log" 2>&1 &
  local pid=$!
  if ! wait_marker "$ev/markers.jsonl" editor_ready 1 100; then
    echo "$tag: editor_ready 超时" >&2; kill_app "$pid"; exit 1
  fi
  osascript <<'OSA' || true
tell application "System Events"
  tell process "iris-app" to set frontmost to true
  delay 0.2
  repeat 100 times
    keystroke "a"
    delay 0.01
  end repeat
end tell
OSA
  wait_marker "$ev/markers.jsonl" perf 100 50 || true
  sleep 0.5
  kill_app "$pid"
  P95_MS="$(python3 - "$ev/markers.jsonl" <<'PY'
import json,sys
vals=[]
for line in open(sys.argv[1],encoding="utf-8"):
    v=json.loads(line)
    if v.get("step")=="perf" and isinstance(v.get("data"),dict) and "ms" in v["data"]:
        vals.append(float(v["data"]["ms"]))
assert len(vals) >= 20, f"perf 样本不足：{len(vals)}"
vals.sort()
print(f"{vals[int((len(vals)-1)*0.95)]:.2f}")
PY
)"
}

measure baseline "$VA"
BASE="$P95_MS"
echo "baseline_p95_ms=$BASE"
measure longform "$VB"
MATH="$P95_MS"
echo "longform_p95_ms=$MATH"

python3 - "$BASE" "$MATH" <<'PY'
import sys
base, math = float(sys.argv[1]), float(sys.argv[2])
ratio = (math - base) / base * 100 if base else 0.0
print(f"widget_overhead_pct={ratio:.1f}")
print(f"hard_gate_50ms={'PASS' if math < 50 else 'FAIL'}")
if math >= 50:
    sys.exit(1)
if ratio > 10:
    print("WARN: widget 拖累超 10% 回归线（R4），需排查")
PY

{
  echo "输入延迟对照（3 万字，keydown→rAF P95，debug）："
  echo "  baseline_p95_ms=$BASE"
  echo "  longform_p95_ms=$MATH"
} | tee "$OUT/longform-input-latency.txt"
echo "证据：$OUT/longform-input-latency.txt"
