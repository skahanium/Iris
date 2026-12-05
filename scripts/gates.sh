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
#   缺省输出到 docs/m3/evidence/v<版本>/gates.txt（版本从版本分支名或 Cargo 推导）
#   GATES_ALLOW_SKIP=1 时，存在 SKIP 项也返回 0（默认 SKIP 返回 3，不静默通过）
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"

usage() {
  cat <<'EOF'
用法：bash scripts/gates.sh [--out <文件>] [--version <X.Y.Z>] [--help]
  --out <文件>      输出文件（缺省 docs/m3/evidence/v<版本>/gates.txt）
  --version <X.Y.Z> 显式指定版本（缺省从版本分支名 vX.Y.Z 推导，非版本分支回退 Cargo）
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
mkdir -p "$(dirname "$OUT")"

FAILED=0
SKIPPED=0
DEPS_OK=0

run() { # run <名称> <命令...>
  local name="$1"
  shift
  echo "=== ${name} ==="
  echo "\$ $*"
  if "$@" 2>&1; then
    echo "--- ${name}: PASS"
  else
    local code=$?
    echo "--- ${name}: FAIL (exit ${code})"
    FAILED=1
  fi
  echo
}

skip() { # skip <名称> <原因>
  echo "=== $1 ==="
  echo "--- $1: SKIP（$2）"
  SKIPPED=$((SKIPPED + 1))
  echo
}

# 依赖导出随包物的门禁：deps 缺失时显式 SKIP，不静默通过、也不伪装成 FAIL。
run_export() { # run_export <名称> <命令...>
  local name="$1"
  shift
  if [ "$DEPS_OK" -eq 1 ]; then
    run "$name" "$@"
  else
    skip "$name" "导出依赖未就位（fetch-export-deps.sh 失败）"
  fi
}

# 黄金对拍：pypdf 缺失时 accept 脚本以 77 结束，计为 SKIP（不计入通过）。
run_golden() {
  local name="黄金样例对拍（accept-m3-export.sh）"
  if [ "$DEPS_OK" -ne 1 ]; then
    skip "$name" "导出依赖未就位（fetch-export-deps.sh 失败）"
    return
  fi
  echo "=== ${name} ==="
  echo "\$ bash scripts/accept-m3-export.sh"
  bash "$ROOT/scripts/accept-m3-export.sh" 2>&1
  local code=$?
  case "$code" in
    0) echo "--- ${name}: PASS" ;;
    77)
      echo "--- ${name}: SKIP（pypdf 不可用，PDF 文本层未对拍；不计入通过）"
      SKIPPED=$((SKIPPED + 1))
      ;;
    *)
      echo "--- ${name}: FAIL (exit ${code})"
      FAILED=1
      ;;
  esac
  echo
}

main() {
  echo "Iris 门禁原始输出（v${VERSION}）"
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "branch=$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
  echo "head=$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"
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
  run "cargo clippy" cargo clippy --locked --all-targets -- -D warnings
  run_export "cargo test" cargo test --workspace --locked
  run "bindings 漂移" git -C "$ROOT" diff --exit-code -- src/ipc/bindings
  run "pnpm install" pnpm install --frozen-lockfile
  run "check-version" bash "$ROOT/scripts/check-version.sh" "$VERSION"
  run "pnpm typecheck" pnpm typecheck
  run "pnpm lint" pnpm lint
  run "pnpm test" pnpm test
  run "pnpm build" pnpm build
  run "Tauri 构建（debug --no-bundle）" pnpm tauri build --debug --no-bundle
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
  run_golden
  run "内核崩溃烟测" env ROUNDS=10 bash "$ROOT/scripts/crash-write.sh"
  run "基准可编译" cargo bench -p iris-core --bench m0 --no-run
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
