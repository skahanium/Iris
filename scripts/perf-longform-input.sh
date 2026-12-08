#!/usr/bin/env bash
# M3 S3：含公式/mermaid 长文输入延迟对照（E3，spec §4.1 硬门槛 P95 < 50ms）。
#
# v0.5.0 自检修的对照设计缺陷：
#   - 旧脚本两份文档不同源、长度差 45.8%（26,406 vs 14,319 字符），都不是 3 万字，
#     「widget 拖累 −16.7%、噪声级无回归」的结论不成立；
#   - 证据只有 3 行，丢了 widget_overhead_pct / hard_gate_50ms / n / date / head / 机器 / profile；
#   - debug 构建冒充 spec §4.1 的 release 口径；
#   - 每次运行无条件覆盖已入库证据。
#
# 现在的口径：
#   - 两份文档同一生成器、同一块计划：块数相同、字符数差 ≤0.5%、都补到 ≥3 万字、都含表格，
#     唯一差异是「是否含公式/mermaid」；
#   - 每个条件 ≥5 轮，baseline / longform 交替执行；每轮记录 n/p50/p95/max；
#   - 两种击键口径：正文插入单字符、公式内编辑（先选中跨越公式让装饰塌陷，再收拢到区间内）；
#     另加一条方向键移动对照（当前前端只在 docChanged 时采样，光标移动预期 0 样本，如实记录）；
#   - 默认 release 构建（测试钩子需 debug_assertions，故以 CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true
#     打开；证据里记录 profile 与该偏差）；--profile debug 时显式标注与 spec 口径的偏差；
#   - 默认不写证据文件；--write-evidence 才写 docs/m3/evidence/v<版本>/longform-input-latency.txt。
# 用法：bash scripts/perf-longform-input.sh [--rounds N] [--keys N] [--profile release|debug]
#                                         [--write-evidence] [--out <文件>] [--rebuild] [--help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"
ROUNDS="${IRIS_LONGFORM_ROUNDS:-5}"
KEYS="${IRIS_LONGFORM_KEYS:-100}"
PROFILE="${IRIS_LONGFORM_PROFILE:-release}"
WRITE_EVIDENCE=0
REBUILD=0
# shellcheck source=lib/evidence-out.sh
# v0.7.1 S10：修 lib 的 source 顺序——此前 `evidence_version_dir` 在 source **之前**被调用，
# 脚本必然 exit 127（与 accept-visual-baseline.sh 在 v0.6.0 S12 修过的是同一个 bug）。
. "$ROOT/scripts/lib/evidence-out.sh"
OUT="$(evidence_version_dir)/longform-input-latency.txt"
# v0.7.3：补脏树守卫——此前本脚本只写 head=/branch=，证据无法绑定到被测代码的树
# （与 v0.7.1 补过的 accept-shell-tabs.sh / accept-m2-settings.sh 同一类缺口）。
evidence_guard_clean_tree || exit 2
MARKERS_OUT=""

usage() {
  cat <<'EOF'
用法：bash scripts/perf-longform-input.sh [--rounds N] [--keys N] [--profile release|debug]
                                        [--write-evidence] [--out <文件>] [--markers-dir <目录>]
                                        [--rebuild] [--help]
  --rounds N        每个条件的轮数（缺省 5；baseline/longform 交替执行）
  --keys N          每轮击键数（缺省 100）
  --profile         release（缺省，spec §4.1 口径）或 debug（会标注偏差）
  --write-evidence  写证据文件（缺省不写，避免覆盖已入库证据）
  --out <文件>      证据文件路径（缺省 docs/m3/evidence/v<版本>/longform-input-latency.txt）
  --markers-dir <目录>  原始 markers 的落盘目录（缺省：默认 out 用 longform-input-markers，
                    其它 out 用 <out 文件名去 .txt>-markers，避免覆盖历史证据）
  --rebuild         强制重新构建应用（缺省仅在二进制缺失时构建）
  --help            显示本帮助
前置：辅助功能权限（System Events）；release 构建需 pnpm tauri build --no-bundle
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --rounds)
      ROUNDS="${2:-}"
      shift
      ;;
    --keys)
      KEYS="${2:-}"
      shift
      ;;
    --profile)
      PROFILE="${2:-}"
      shift
      ;;
    --out)
      OUT="${2:-}"
      shift
      ;;
    --markers-dir)
      MARKERS_OUT="${2:-}"
      shift
      ;;
    --write-evidence) WRITE_EVIDENCE=1 ;;
    --rebuild) REBUILD=1 ;;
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

for v in "$ROUNDS" "$KEYS"; do
  case "$v" in
    '' | *[!0-9]*)
      echo "--rounds/--keys 需要正整数：${v}" >&2
      exit 2
      ;;
  esac
done
if [ "$ROUNDS" -lt 1 ] || [ "$KEYS" -lt 20 ]; then
  echo "--rounds ≥1 且 --keys ≥20（当前 rounds=${ROUNDS} keys=${KEYS}）" >&2
  exit 2
fi
case "$PROFILE" in
  release | debug) ;;
  *)
    echo "--profile 只接受 release 或 debug：${PROFILE}" >&2
    exit 2
    ;;
esac

# markers 默认目录：默认证据文件沿用 longform-input-markers（S3 口径）；
# 其它 --out（如 S7 的 *-s7.txt）用 `<文件名去 .txt>-markers`，避免覆盖历史证据。
if [ -z "$MARKERS_OUT" ]; then
  out_dir="$(dirname "$OUT")"
  out_base="$(basename "$OUT" .txt)"
  if [ "$out_base" = "longform-input-latency" ]; then
    MARKERS_OUT="$out_dir/longform-input-markers"
  else
    MARKERS_OUT="$out_dir/${out_base}-markers"
  fi
fi

WORK="$(mktemp -d -t iris-longform)"
echo "工作目录（原始 markers 保留在此）：${WORK}"

VA="$WORK/baseline"
VB="$WORK/longform"
mkdir -p "$VA" "$VB"
for v in "$VA" "$VB"; do
  printf 'dialect: 1\nplugins:\n  enabled: []\n' >"$v/iris.yaml"
done

echo "== 生成两份对照文档（同一生成器、同一块计划）"
"$PY" - "$VA/big.md" "$VB/big.md" "$WORK/gen-stats.json" <<'PY'
import json, pathlib, sys

out_a, out_b, stats_path = sys.argv[1:4]
TARGET = 30000

FILLER = "中文段落 with emoji 😀 and **bold**，用于长文输入延迟对照。"
INLINE = ["$e=mc^2$", r"$\sqrt{d_k}$", r"$\alpha+\beta$", r"$O(n\log n)$"]
BLOCK_MATH = "$$\n\\mathrm{Attention}(Q,K,V)=\\mathrm{softmax}\\left(\\frac{QK^{T}}{\\sqrt{d_k}}\\right)V\n$$"
MERMAID = "```mermaid\nflowchart LR\n  A[源码] --> B[SVG]\n```"
CODE = "```text\nfn main() {\n    println!(\"iris\");\n}\n```"
TABLE = "| 列 A | 列 B | 列 C |\n| --- | --- | --- |\n| 甲 | 乙 | 丙 |\n| 丁 | 戊 | 己 |"
PLAIN_MATH_SUB = "这是一段替代块级公式的普通正文，用来保持两份文档的块数与长度一致。"
PLAIN_MERMAID_SUB = "```text\nflowchart LR\n  A[源码] --> B[SVG]\n```"
# 首块：前缀长度固定（UTF-16 6 个码元），公式紧随其后，供方向键定位进公式内。
TARGET_PREFIX = "第 1 段："
TARGET_PARA_WIDGET = TARGET_PREFIX + "$e=mc^2$ 之后是普通正文。"
TARGET_PARA_PLAIN = TARGET_PREFIX + "E 等于 mc 的平方 之后是普通正文。"

N = 260  # 基础长度略低于 3 万字，末尾段落补齐到 TARGET（不改块数）
plan = []
for i in range(N):
    if i == 0:
        kind, variant = "para", "target"
    elif i % 12 == 0:
        kind, variant = "heading", "plain"
    elif i % 7 == 0:
        kind, variant = "table", "plain"
    elif i % 5 == 0:
        kind, variant = "code", ("widget" if i % 15 == 0 else "plain")
    elif i % 9 == 0:
        kind, variant = "mathblock", "widget"
    else:
        kind, variant = "para", ("widget" if i % 3 == 0 else "plain")
    plan.append((i, kind, variant))
plan[-1] = (N - 1, "para", "plain")  # 末块固定为普通段落，用于补齐长度且不改块数


def render(with_widgets):
    blocks = []
    for i, kind, variant in plan:
        if kind == "heading":
            blocks.append(f"## 小节 {i}")
        elif kind == "table":
            blocks.append(TABLE)
        elif kind == "mathblock":
            blocks.append(BLOCK_MATH if with_widgets else PLAIN_MATH_SUB)
        elif kind == "code":
            if with_widgets and variant == "widget":
                blocks.append(MERMAID)
            else:
                blocks.append(PLAIN_MERMAID_SUB if variant == "widget" else CODE)
        else:
            if variant == "target":
                blocks.append(TARGET_PARA_WIDGET if with_widgets else TARGET_PARA_PLAIN)
            else:
                body = FILLER * ((i % 4) + 2)
                if with_widgets and variant == "widget":
                    cut = min(20, len(body))
                    body = body[:cut] + INLINE[i % len(INLINE)] + body[cut:]
                blocks.append(body)
    return blocks


def text_of(blocks):
    return "\n\n".join(blocks) + "\n"


blocks_a = render(False)  # 基线：纯文本（含表格）
blocks_b = render(True)   # 长文：含公式与 mermaid（含表格）

target = max(len(text_of(blocks_a)), len(text_of(blocks_b)), TARGET)
PAD_UNIT = "补齐长度用的普通正文。"


def pad(blocks):
    blocks = list(blocks)
    need = target - len(text_of(blocks))
    if need > 0:
        filler = (PAD_UNIT * (need // len(PAD_UNIT) + 1))[:need]
        blocks[-1] = blocks[-1] + filler
    return blocks


blocks_a = pad(blocks_a)
blocks_b = pad(blocks_b)
text_a, text_b = text_of(blocks_a), text_of(blocks_b)

# 约束自检：任何一条不成立都直接失败（对照设计不成立就不该出数字）。
blocks_count_a = len([b for b in text_a.split("\n\n") if b.strip()])
blocks_count_b = len([b for b in text_b.split("\n\n") if b.strip()])
char_diff_pct = abs(len(text_a) - len(text_b)) / max(len(text_a), len(text_b)) * 100
problems = []
if blocks_count_a != blocks_count_b or blocks_count_a != len(plan):
    problems.append(f"块数不等：baseline={blocks_count_a} longform={blocks_count_b} plan={len(plan)}")
if char_diff_pct > 0.5:
    problems.append(f"字符数差 {char_diff_pct:.3f}% > 0.5%")
if len(text_a) < TARGET or len(text_b) < TARGET:
    problems.append(f"未补到 3 万字：baseline={len(text_a)} longform={len(text_b)}")
if "| 列 A |" not in text_a or "| 列 A |" not in text_b:
    problems.append("两份文档都必须含表格")
if "```mermaid" in text_a or "$" in text_a:
    problems.append("基线文档不得含公式或 mermaid")
if "```mermaid" not in text_b or "$$" not in text_b:
    problems.append("长文文档必须含块级公式与 mermaid")
if problems:
    for p in problems:
        print("对照设计不成立：" + p, file=sys.stderr)
    raise SystemExit(1)

pathlib.Path(out_a).write_text(text_a, encoding="utf-8")
pathlib.Path(out_b).write_text(text_b, encoding="utf-8")

prefix_units = len(TARGET_PREFIX.encode("utf-16-le")) // 2
stats = {
    "baseline_chars": len(text_a),
    "longform_chars": len(text_b),
    "char_diff_pct": round(char_diff_pct, 4),
    "blocks": blocks_count_a,
    "baseline_has_table": "| 列 A |" in text_a,
    "longform_has_table": "| 列 A |" in text_b,
    "formula_start_units": prefix_units,
    "target": TARGET,
}
pathlib.Path(stats_path).write_text(json.dumps(stats, ensure_ascii=False), encoding="utf-8")
print(json.dumps(stats, ensure_ascii=False))
PY

FORMULA_START="$("$PY" -c 'import json,sys; print(json.load(open(sys.argv[1],encoding="utf-8"))["formula_start_units"])' "$WORK/gen-stats.json")"
echo "公式起始偏移（UTF-16 码元）：${FORMULA_START}"

echo "== 构建应用（profile=${PROFILE}）"
if [ "$PROFILE" = "release" ]; then
  APP="$ROOT/target/release/iris-app"
  BUILD_ARGS=(pnpm tauri build --no-bundle)
  # 测试钩子要求 cfg!(debug_assertions)；release 优化不变，仅打开断言以启用钩子。
  export CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true
  PROFILE_NOTE="release（CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true 以启用测试钩子；优化级别未改）"
else
  APP="$ROOT/target/debug/iris-app"
  BUILD_ARGS=(pnpm tauri build --debug --no-bundle)
  PROFILE_NOTE="debug（与 spec §4.1 的 release 口径存在偏差，数字仅作对照）"
fi
if [ "$REBUILD" -eq 1 ] || [ ! -x "$APP" ]; then
  if ! (cd "$ROOT" && "${BUILD_ARGS[@]}" >"$WORK/build.log" 2>&1); then
    echo "构建失败：${BUILD_ARGS[*]}" >&2
    tail -30 "$WORK/build.log" >&2
    exit 1
  fi
fi
[ -x "$APP" ] || {
  echo "缺少应用二进制：${APP}" >&2
  exit 1
}

kill_app() {
  kill -9 "$1" 2>/dev/null || true
  wait "$1" 2>/dev/null || true
}
wait_marker() { # 文件 步骤 计数 超时（0.1s 单位）
  local file=$1 step=$2 count=${3:-1} tries=${4:-100}
  local i=0
  while [ "$i" -lt "$tries" ]; do
    if [ -f "$file" ] && [ "$(grep -c "\"step\":\"$step\"" "$file" 2>/dev/null || true)" -ge "$count" ]; then
      return 0
    fi
    sleep 0.1
    i=$((i + 1))
  done
  return 1
}

RESULTS="$WORK/results.tsv"
: >"$RESULTS"
printf 'round\tcondition\tphase\tn\tp50\tp95\tmax\n' >>"$RESULTS"

measure() { # measure <轮> <条件> <阶段> <vault>
  local round=$1 cond=$2 phase=$3 vault=$4
  local tag="r${round}-${cond}-${phase}"
  local ev="$WORK/ev-${tag}"
  mkdir -p "$ev"

  IRIS_TEST_HOOK=1 IRIS_TEST_PERF=1 IRIS_TEST_VAULT="$vault" IRIS_TEST_DOC="big.md" \
    IRIS_EVIDENCE_DIR="$ev" IRIS_AUDIT_DIR="$WORK/audit-${tag}" \
    "$APP" >"$WORK/app-${tag}.log" 2>&1 &
  local pid=$!
  if ! wait_marker "$ev/markers.jsonl" editor_ready 1 150; then
    echo "${tag}: editor_ready 超时（测试钩子不可用？profile=${PROFILE}）" >&2
    tail -20 "$WORK/app-${tag}.log" >&2
    kill_app "$pid"
    exit 1
  fi
  sleep 2 # 等 KaTeX/mermaid 懒渲染完成（两条件同等待遇）

  local keys_body keys_formula keys_cursor
  keys_body="repeat ${KEYS} times
    keystroke \"a\"
    delay 0.01
  end repeat"
  keys_formula="repeat ${FORMULA_START} times
    key code 124
    delay 0.04
  end repeat
  delay 0.2
  key code 124 using {shift down}
  delay 0.2
  key code 123 using {shift down}
  delay 0.2
  key code 124
  delay 0.3
  repeat ${KEYS} times
    keystroke \"a\"
    delay 0.01
  end repeat"
  keys_cursor="repeat ${KEYS} times
    key code 124
    delay 0.01
  end repeat
  repeat ${KEYS} times
    key code 123
    delay 0.01
  end repeat"

  local body
  case "$phase" in
    body) body="$keys_body" ;;
    formula) body="$keys_formula" ;;
    cursor) body="$keys_cursor" ;;
    *)
      echo "未知阶段：${phase}" >&2
      kill_app "$pid"
      exit 2
      ;;
  esac

  local osa
  osa="tell application \"System Events\"
  tell process \"iris-app\" to set frontmost to true
  delay 0.3
${body}
end tell"
  if ! osascript -e "$osa" 2>"$WORK/osa-${tag}.err"; then
    echo "${tag}: AppleScript 击键失败（辅助功能权限？）" >&2
    cat "$WORK/osa-${tag}.err" >&2
    kill_app "$pid"
    exit 1
  fi

  if [ "$phase" != "cursor" ]; then
    wait_marker "$ev/markers.jsonl" perf "$KEYS" 200 || true
    sleep 0.5
  else
    sleep 1.5
  fi
  kill_app "$pid"
  cp "$ev/markers.jsonl" "$WORK/markers-${tag}.jsonl" 2>/dev/null || true

  "$PY" - "$ev/markers.jsonl" "$round" "$cond" "$phase" >>"$RESULTS" <<'PY'
import json, sys

path, rnd, cond, phase = sys.argv[1:5]
vals = []
for line in open(path, encoding="utf-8"):
    try:
        v = json.loads(line)
    except Exception:
        continue
    if v.get("step") == "perf" and isinstance(v.get("data"), dict) and "ms" in v["data"]:
        vals.append(float(v["data"]["ms"]))
n = len(vals)
if phase != "cursor" and n < 20:
    print(f"{cond}/{phase} 第 {rnd} 轮样本不足：{n}（<20）", file=sys.stderr)
    raise SystemExit(1)
vals.sort()
if n:
    p50 = vals[int((n - 1) * 0.5)]
    p95 = vals[int((n - 1) * 0.95)]
    mx = vals[-1]
else:
    p50 = p95 = mx = 0.0
print(f"{rnd}\t{cond}\t{phase}\t{n}\t{p50:.2f}\t{p95:.2f}\t{mx:.2f}")
PY
  echo "  ${tag}: 完成"
}

echo "== 逐轮交替测量（rounds=${ROUNDS}，keys=${KEYS}）"
r=1
while [ "$r" -le "$ROUNDS" ]; do
  echo "-- 第 ${r}/${ROUNDS} 轮"
  measure "$r" baseline body "$VA"
  measure "$r" longform body "$VB"
  measure "$r" baseline formula "$VA"
  measure "$r" longform formula "$VB"
  r=$((r + 1))
done

echo "== 光标移动对照（方向键；当前前端仅在 docChanged 时采样，预期 0 样本）"
measure 0 baseline cursor "$VA"
measure 0 longform cursor "$VB"

echo "== 汇总"
"$PY" - "$RESULTS" "$WORK/gen-stats.json" "$OUT" "$WRITE_EVIDENCE" "$PROFILE_NOTE" "$ROOT" "$WORK" "$ROUNDS" "$KEYS" "$MARKERS_OUT" <<'PY'
import json, os, pathlib, statistics, subprocess, sys, datetime

results_path, stats_path, out_path, write_flag, profile_note, root, work, rounds, keys, markers_out = sys.argv[1:11]
rows = []
for line in pathlib.Path(results_path).read_text(encoding="utf-8").splitlines()[1:]:
    if not line.strip():
        continue
    rnd, cond, phase, n, p50, p95, mx = line.split("\t")
    rows.append({"round": int(rnd), "cond": cond, "phase": phase, "n": int(n),
                 "p50": float(p50), "p95": float(p95), "max": float(mx)})

stats = json.loads(pathlib.Path(stats_path).read_text(encoding="utf-8"))


def pick(cond, phase):
    return [r for r in rows if r["cond"] == cond and r["phase"] == phase]


def summarize(cond, phase):
    rs = pick(cond, phase)
    if not rs:
        return None
    p95s = [r["p95"] for r in rs]
    return {
        "rounds": len(rs),
        "n_total": sum(r["n"] for r in rs),
        "p95_median": statistics.median(p95s),
        "p95_max": max(p95s),
        "p95_min": min(p95s),
        "rows": rs,
    }


base_body, long_body = summarize("baseline", "body"), summarize("longform", "body")
base_formula, long_formula = summarize("baseline", "formula"), summarize("longform", "formula")
cursor_base, cursor_long = summarize("baseline", "cursor"), summarize("longform", "cursor")

overhead_body = (long_body["p95_median"] - base_body["p95_median"]) / base_body["p95_median"] * 100 \
    if base_body["p95_median"] else 0.0
overhead_formula = (long_formula["p95_median"] - base_formula["p95_median"]) / base_formula["p95_median"] * 100 \
    if base_formula["p95_median"] else 0.0

SPEC_BUDGET_MS = 50
gate_body = long_body["p95_max"] < SPEC_BUDGET_MS
gate_formula = long_formula["p95_max"] < SPEC_BUDGET_MS
hard_gate = gate_body and gate_formula
verdict = "PASS" if hard_gate else "FAIL"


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


lines = []
lines.append("M3 S3 长文输入延迟对照（spec §4.1：输入延迟 P95 < 50ms，3 万字含公式表格）")
lines.append(f"date={datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')}")
lines.append(f"head={git('rev-parse', '--short', 'HEAD')}")
lines.append(f"branch={git('rev-parse', '--abbrev-ref', 'HEAD')}")
# v0.7.3：补 tree= / dirty=（dirty 取脏树守卫记下的「开始时」状态）。
lines.append(f"tree={git('rev-parse', '--short', 'HEAD^{tree}')}")
lines.append(f"dirty={os.environ.get('IRIS_DIRTY_AT_START', 'unknown')}")
lines.append(f"machine={cmd('sysctl', '-n', 'machdep.cpu.brand_string')} / macOS {cmd('sw_vers', '-productVersion')}")
lines.append(f"profile={profile_note}")
lines.append(f"spec_budget_p95_ms={SPEC_BUDGET_MS}")
lines.append(f"rounds={rounds} keys_per_round={keys} 交替执行=baseline/longform")
lines.append("")
lines.append("对照文档（同一生成器、同一块计划）：")
lines.append(f"  baseline_chars={stats['baseline_chars']} longform_chars={stats['longform_chars']} "
             f"char_diff_pct={stats['char_diff_pct']}")
lines.append(f"  blocks={stats['blocks']}（两份相同） baseline_has_table={stats['baseline_has_table']} "
             f"longform_has_table={stats['longform_has_table']}")
lines.append("  唯一差异：长文含行内/块级公式与 mermaid，基线为等块纯文本")
lines.append("")
lines.append("每轮数据（keydown→rAF，ms）：")
for r in rows:
    lines.append(f"  round{r['round']} {r['cond']} {r['phase']}: n={r['n']} p50={r['p50']:.2f} "
                 f"p95={r['p95']:.2f} max={r['max']:.2f}")
lines.append("")
lines.append("汇总：")
for label, s in (("baseline_body", base_body), ("longform_body", long_body),
                 ("baseline_formula", base_formula), ("longform_formula", long_formula)):
    lines.append(f"  {label}: rounds={s['rounds']} n_total={s['n_total']} "
                 f"p95_median={s['p95_median']:.2f} p95_max={s['p95_max']:.2f} p95_min={s['p95_min']:.2f}")
lines.append(f"widget_overhead_pct={overhead_body:.1f}（正文插入口径，p95 中位数）")
lines.append(f"widget_overhead_pct_formula={overhead_formula:.1f}（公式内编辑口径）")
lines.append(f"hard_gate_50ms_body={'PASS' if gate_body else 'FAIL'}")
lines.append(f"hard_gate_50ms_formula={'PASS' if gate_formula else 'FAIL'}")
lines.append(f"hard_gate_50ms={verdict}（按各轮 p95 的最大值判定，对照 spec 预算 {SPEC_BUDGET_MS}ms）")
cursor_n = (cursor_base["n_total"] if cursor_base else 0) + (cursor_long["n_total"] if cursor_long else 0)
lines.append(f"cursor_move_samples={cursor_n} cursor_move_instrumented={'true' if cursor_n > 0 else 'false'}")
if cursor_n > 0:
    lines.append(
        f"  说明：光标移动口径由 DocEditor 捕获阶段 keydown + selectionSet 采样提供；本轮到 {cursor_n} 样本（采样已生效）"
    )
else:
    lines.append(
        "  说明：光标移动口径由 DocEditor 捕获阶段 keydown + selectionSet 采样提供；"
        "样本为 0 说明采样未生效（要测「光标移动」口径需在 DocEditor 里对 selectionSet 采样，接口点）"
    )
lines.append(f"verdict={verdict}")
lines.append(f"ok={'pass' if hard_gate else 'fail'}")
lines.append(f"markers_dir={work}")

text = "\n".join(lines) + "\n"
print(text)
if write_flag == "1":
    out = pathlib.Path(out_path)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(text, encoding="utf-8")
    marker_dir = pathlib.Path(markers_out)
    marker_dir.mkdir(parents=True, exist_ok=True)
    for src in sorted(pathlib.Path(work).glob("markers-*.jsonl")):
        (marker_dir / src.name).write_bytes(src.read_bytes())
    print(f"证据：{out}")
    print(f"原始 markers：{marker_dir}")
else:
    print("未写证据文件（加 --write-evidence 才写 docs/m3/evidence/v<版本>/longform-input-latency.txt）")

raise SystemExit(0 if hard_gate else 1)
PY
