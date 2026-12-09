#!/usr/bin/env bash
# 门禁原始输出落盘（v0.5.0）。
#
# v0.4.0 的验收档案手抄门禁结论（「fmt 通过 / clippy 零告警 / 358 passed」），
# 与实测不符（fmt 6 处 diff、clippy 退出 101、实测 357）——因为没有原始输出可核。
# 本脚本按 CI 同序跑全部门禁，并把**原始 stdout/stderr** 写入
# docs/m3/evidence/<版本>/gates.txt；验收档案只引用该文件，不再手抄数字。
#
# v0.5.0 自检修的三处：
#   - 缺省输出曾指向 docs/m2/evidence/v0.4.1/gates.txt，在 v0.5.0 上裸跑会覆盖
#     已提交的 M2 历史证据（docs/README 维护规则 8）；现按版本推导且拒绝写历史里程碑目录；
#   - 步骤集缺 ci.yml 的 tauri build / crash-write / bench --no-run / 黄金对拍；
#   - 汇总块在管道里 exit，退出码被 tee 吞掉 → 永远 0；现用 PIPESTATUS 取真实状态。
#
# 用法：bash scripts/gates.sh [--out <文件>] [--version <X.Y.Z>] [--help]
#   缺省输出到 docs/m3/evidence/v<版本>/gates.txt（版本从版本分支名 branch-vX.Y.Z 或 Cargo 推导）
#
# v0.9.1：六个会调 cargo 的步骤改用 `run --strict`，除退出码外再断言**输出里没有
# `^warning:` 行**。`cargo clippy -- -D warnings` 只管 rustc 诊断；proc-macro 直接写
# stderr 的伪 warning（ts-rs-macros 的 warning 模块用 termcolor::BufferWriter::stderr()，
# 源码自陈「impossible to raise a warning in a proc macro」）绕过诊断系统，clippy 看不见。
# v0.9.0 的 gates.txt 里有 27 行 warning: 分布在 6 个步骤，而结论写的是「clippy 零告警 /
# failed=0 skipped=0」——这道断言就是为堵这个盲区。strict 只给 cargo 步骤开：eslint 的
# warning 行形如 `  2498:6  warning  …`、vite 的是 `(!) Some chunks are larger…`，都不匹配
# `^warning:`，但第三方工具的输出格式不由本仓库控制，显式 opt-in 比全局断言稳。
#   GATES_ALLOW_SKIP=1 时，存在 SKIP 项也返回 0（默认 SKIP 返回 3，不静默通过）
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"

usage() {
  cat <<'EOF'
用法：bash scripts/gates.sh [--out <文件>] [--version <X.Y.Z>] [--help]
  --out <文件>      输出文件（缺省 docs/m3/evidence/v<版本>/gates.txt）
  --version <X.Y.Z> 显式指定版本（缺省从版本分支名 branch-vX.Y.Z 推导，非版本分支回退 Cargo）
  --help            显示本帮助
退出码：0 全绿；1 有 FAIL；3 无 FAIL 但有 SKIP（除非 GATES_ALLOW_SKIP=1）
拒绝写入 docs/m1a|m1b|m2 的 evidence 目录（历史证据不重写）。
EOF
}

OUT=""
VERSION=""
while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      OUT="${2:-}"
      shift 2
      ;;
    --version)
      VERSION="${2:-}"
      shift 2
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
done

if [ -z "$VERSION" ]; then
  VERSION="$(bash "$ROOT/scripts/check-version.sh" --print-expected 2>/dev/null || true)"
fi
if [ -z "$VERSION" ]; then
  echo "无法推导版本号；请用 --version 指定，或用 --out 显式给出输出文件" >&2
  exit 2
fi
if [ -z "$OUT" ]; then
  OUT="$ROOT/docs/m3/evidence/v${VERSION}/gates.txt"
fi
case "$OUT" in
  *docs/m1a/evidence* | *docs/m1b/evidence* | *docs/m2/evidence*)
    echo "拒绝写入历史里程碑证据目录（docs/README 维护规则 8）：${OUT}" >&2
    exit 2
    ;;
esac
# 脏树守卫：证据必须绑定到**已入库**的树。
#
# 此前 head= 在运行开始时记录，脏树跑完再提交必然指向被测代码入库之前的提交——
# v0.5.0 的 12 份证据全部如此：gates.txt 记 head=04bb9c5，而该提交的金样 PDF 是
# 137028 字节、HEAD 是 131570，在记录的 head 上重跑必然红。审计者按 head= 复现会得到
# 相反结果，验收结论因此悬空。
DIRTY="$(git -C "$ROOT" status --porcelain 2>/dev/null || true)"
if [ -n "$DIRTY" ] && [ "${GATES_ALLOW_DIRTY:-0}" != "1" ]; then
  echo "拒绝在脏树上跑门禁：证据无法绑定到已入库的树。" >&2
  echo "先提交，或用 GATES_ALLOW_DIRTY=1 显式接受（输出会盖 dirty=yes）。" >&2
  printf '%s\n' "$DIRTY" | head -20 >&2
  exit 2
fi

# 默认输出走守卫：此前直接写 docs/m3/evidence/v<版本>/gates.txt（已入库），
# 会静默覆盖历史证据；守卫只拒 m1a/m1b/m2，缺「已有 git 跟踪文件」这条。
#
# v0.9.0 S9：改用**文件粒度**守卫。发布顺序是「E1 证据先入库 → 再跑 gates」，
# 版本目录里必然已有已跟踪文件，目录粒度会让 gates.txt 永远写不进去
# （实测被拒：v0.9.0 目录内已有 41 个已跟踪 E1 文件）。要防的是「静默覆盖
# **已入库的 gates.txt**」，不是「目录里已有别的东西」。
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
if [ -z "${IRIS_EVIDENCE_OUT:-}" ] && [ "$OUT" = "$ROOT/docs/m3/evidence/v${VERSION}/gates.txt" ]; then
  OUT="$(evidence_guard_file "$OUT")" || {
    echo "证据输出文件被守卫拒绝（gates.txt 已入库；用 --out 指定别处或 IRIS_EVIDENCE_FORCE=1）" >&2
    exit 2
  }
fi
mkdir -p "$(dirname "$OUT")"

FAILED=0
SKIPPED=0
DEPS_OK=0
CHROME_OK=0

run() { # run [--strict] <名称> <命令...>
  local strict=0
  if [ "${1:-}" = "--strict" ]; then
    strict=1
    shift
  fi
  local name="$1"
  shift
  echo "=== ${name} ==="
  echo "\$ $*"
  if [ "$strict" -eq 0 ]; then
    if "$@" 2>&1; then
      echo "--- ${name}: PASS"
    else
      local code=$?
      echo "--- ${name}: FAIL (exit ${code})"
      FAILED=1
    fi
    echo
    return 0
  fi
  # —— strict：除退出码外，再断言输出里没有 `^warning:` 行（v0.9.1）——
  # `cargo clippy -- -D warnings` 只能管 rustc 诊断；proc-macro 直接写 stderr 的
  # 伪 warning（ts-rs-macros 用 termcolor::BufferWriter::stderr()，源码自陈
  # 「impossible to raise a warning in a proc macro」）绕过诊断系统，clippy 看不见。
  # v0.9.0 的 gates.txt 里有 27 行 warning: 分布在 6 个 cargo 步骤，而结论写的是
  # 「clippy 零告警 / failed=0」——这道断言就是为堵这个盲区。
  # 输出先落临时文件再原样 cat，保证 gates.txt 证据完整。
  local log code
  log="$(mktemp)"
  "$@" >"$log" 2>&1
  code=$?
  cat "$log"
  if [ "$code" -ne 0 ]; then
    echo "--- ${name}: FAIL (exit ${code})"
    FAILED=1
  elif grep -n '^warning:' "$log" | head -1 | grep -q .; then
    echo "--- ${name}: FAIL（输出含 warning）"
    grep -n '^warning:' "$log" | head -20
    FAILED=1
  else
    echo "--- ${name}: PASS（零 warning）"
  fi
  rm -f "$log"
  echo
}

skip() { # skip <名称> <原因>
  echo "=== $1 ==="
  echo "--- $1: SKIP（$2）"
  SKIPPED=$((SKIPPED + 1))
  echo
}

# 依赖导出随包物的门禁：deps 缺失时显式 SKIP，不静默通过、也不伪装成 FAIL。
run_export() { # run_export [--strict] <名称> <命令...>
  local strict=0
  if [ "${1:-}" = "--strict" ]; then
    strict=1
    shift
  fi
  local name="$1"
  shift
  if [ "$DEPS_OK" -eq 1 ]; then
    if [ "$strict" -eq 1 ]; then run --strict "$name" "$@"; else run "$name" "$@"; fi
  else
    skip "$name" "导出依赖未就位（fetch-export-deps.sh 失败）"
  fi
}

# 需要 headless Chrome 的门禁（视觉回归）：Chrome 不可用时显式 SKIP。
# visual-regression.mjs 的 findChrome() 是 throw，直接 run 在无 Chrome 的机器上会是
# FAIL 而非 SKIP——按 run_export 的先例加守卫。
run_chrome() { # run_chrome <名称> <命令...>
  local name="$1"
  shift
  if [ "$CHROME_OK" -eq 1 ]; then
    run "$name" "$@"
  else
    skip "$name" "Chrome 不可用（visual-regression 需 headless Chrome）"
  fi
}

detect_chrome() {
  local c
  for c in "${CHROME_PATH:-}" \
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
    "/Applications/Chromium.app/Contents/MacOS/Chromium" \
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" \
    "/usr/bin/google-chrome" "/usr/bin/chromium"; do
    if [ -n "$c" ] && [ -x "$c" ]; then
      CHROME_OK=1
      return
    fi
  done
}

# 黄金对拍：pypdf 缺失时 accept 脚本以 77 结束，计为 SKIP（不计入通过）。
# 视觉回归：Chrome 不可用时 SKIP（run_chrome 的职责）；此外「该平台尚无基线」由
# visual-regression.mjs 以 exit 77 表达，同样记 SKIP 而不是 FAIL（v0.6.2 平台维度）。
run_vr() { # run_vr <名称> <命令...>
  local name="$1"
  shift
  if [ "$CHROME_OK" -ne 1 ]; then
    skip "$name" "Chrome 不可用（视觉回归需 headless Chrome）"
    return
  fi
  echo "=== ${name} ==="
  echo "\$ $*"
  "$@" 2>&1
  local code=$?
  case "$code" in
    0) echo "--- ${name}: PASS" ;;
    77) echo "--- ${name}: SKIP（该平台尚无基线）" ; SKIPPED=$((SKIPPED + 1)) ;;
    *) echo "--- ${name}: FAIL (exit ${code})" ; FAILED=1 ;;
  esac
  echo
}

run_golden() {
  local name="黄金样例对拍（accept-m3-export.sh）"
  if [ "$DEPS_OK" -ne 1 ]; then
    skip "$name" "导出依赖未就位（fetch-export-deps.sh 失败）"
    return
  fi
  echo "=== ${name} ==="
  echo "\$ bash scripts/accept-m3-export.sh"
  # strict 同 run --strict：捕获后原样 cat（保住 gates.txt 证据），再断言零 `^warning:`。
  local log code
  log="$(mktemp)"
  bash "$ROOT/scripts/accept-m3-export.sh" >"$log" 2>&1
  code=$?
  cat "$log"
  case "$code" in
    0)
      if grep -n '^warning:' "$log" | head -1 | grep -q .; then
        echo "--- ${name}: FAIL（输出含 warning）"
        grep -n '^warning:' "$log" | head -20
        FAILED=1
      else
        echo "--- ${name}: PASS（零 warning）"
      fi
      ;;
    77)
      echo "--- ${name}: SKIP（pypdf 不可用，PDF 文本层未对拍；不计入通过）"
      SKIPPED=$((SKIPPED + 1))
      ;;
    *)
      echo "--- ${name}: FAIL (exit ${code})"
      FAILED=1
      ;;
  esac
  rm -f "$log"
  echo
}

main() {
  echo "Iris 门禁原始输出（v${VERSION}）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "branch=$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
  echo "head=$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"
  echo "tree=$(git -C "$ROOT" rev-parse --short 'HEAD^{tree}' 2>/dev/null || echo unknown)"
  echo "dirty=$([ -n "$DIRTY" ] && echo yes || echo no)"
  echo "rustc=$(rustc --version 2>/dev/null || echo unknown)"
  echo "node=$(node --version 2>/dev/null || echo unknown)"
  echo "pnpm=$(pnpm --version 2>/dev/null || echo unknown)"
  echo

  echo "=== 导出依赖（前置：Pandoc + OFL 字体） ==="
  echo "\$ bash scripts/fetch-export-deps.sh"
  if bash "$ROOT/scripts/fetch-export-deps.sh" 2>&1; then
    DEPS_OK=1
    echo "--- 导出依赖: PASS"
  else
    echo "--- 导出依赖: FAIL（导出相关门禁标 SKIP，不静默通过）"
    FAILED=1
  fi
  echo "pandoc=$("$PY" - "$ROOT/scripts/export-pins.json" "$ROOT" <<'PY' || echo unknown
import json, pathlib, subprocess, sys
pins, root = sys.argv[1], pathlib.Path(sys.argv[2])
try:
    exe = root / json.loads(pathlib.Path(pins).read_text(encoding="utf-8"))["pandoc"]["exe"]
    print(subprocess.check_output([str(exe), "--version"], text=True).splitlines()[0])
except Exception:
    print("unknown")
PY
)"
  echo

  run "cargo fmt" cargo fmt --check
  run --strict "cargo clippy" cargo clippy --locked --all-targets -- -D warnings
  run_export --strict "cargo test" cargo test --workspace --locked
  run "bindings 漂移" git -C "$ROOT" diff --exit-code -- src/ipc/bindings
  run "pnpm install" pnpm install --frozen-lockfile
  run "check-version 自检" bash "$ROOT/scripts/check-version.sh" --self-test
  run "check-version" bash "$ROOT/scripts/check-version.sh" "$VERSION"
  run "pnpm typecheck" pnpm typecheck
  run "pnpm lint" pnpm lint
  run "pnpm test" pnpm test
  run "pnpm build" pnpm build
  run --strict "Tauri 构建（debug --no-bundle）" pnpm tauri build --debug --no-bundle
  run "证据写入守卫 自检" bash "$ROOT/scripts/check-evidence-writes.sh" --self-test
  run "证据写入守卫" bash "$ROOT/scripts/check-evidence-writes.sh"
  run "check-boundaries 自检" bash "$ROOT/scripts/check-boundaries.sh" --self-test
  run "check-boundaries" bash "$ROOT/scripts/check-boundaries.sh"
  run "check-doc-links 自检" bash "$ROOT/scripts/check-doc-links.sh" --self-test
  run "check-doc-links" bash "$ROOT/scripts/check-doc-links.sh"
  run "check-doc-sync 自检" bash "$ROOT/scripts/check-doc-sync.sh" --self-test
  run "check-doc-sync" bash "$ROOT/scripts/check-doc-sync.sh"
  run "设计一致性检查 自检" bash "$ROOT/scripts/check-design-consistency.sh" --self-test
  run "设计一致性检查" bash "$ROOT/scripts/check-design-consistency.sh"
  detect_chrome
  run_vr "视觉回归（35 状态 × 2 视口 = 45 张 light + 15 张 dark = 60 张基线）" node "$ROOT/scripts/visual-regression.mjs"
  run_golden
  run --strict "内核崩溃烟测" env ROUNDS=10 bash "$ROOT/scripts/crash-write.sh"
  run --strict "基准可编译" cargo bench -p iris-core --bench m0 --no-run
  run "git diff --check" git -C "$ROOT" diff --check

  echo "=== 汇总 ==="
  echo "failed=${FAILED} skipped=${SKIPPED}"
  if [ "$FAILED" -ne 0 ]; then
    echo "ok=failed"
    return 1
  fi
  if [ "$SKIPPED" -ne 0 ]; then
    echo "ok=gates-with-skips"
    if [ "${GATES_ALLOW_SKIP:-0}" = "1" ]; then
      echo "（GATES_ALLOW_SKIP=1：SKIP 不计入失败）"
      return 0
    fi
    return 3
  fi
  echo "ok=gates"
  return 0
}

main 2>&1 | tee "$OUT"
STATUS=${PIPESTATUS[0]}
echo "门禁原始输出：${OUT}（exit ${STATUS}）"
exit "$STATUS"
