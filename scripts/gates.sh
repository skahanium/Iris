#!/usr/bin/env bash
# 门禁原始输出落盘（v0.5.0）。
#
# v0.4.0 的验收档案手抄门禁结论（「fmt 通过 / clippy 零告警 / 358 passed」），
# 与实测不符（fmt 6 处 diff、clippy 退出 101、实测 357）——因为没有原始输出可核。
# 本脚本按 CI 同序跑全部门禁，并把**原始 stdout/stderr** 写入
# docs/<当前里程碑>/evidence/<版本>/gates.txt（里程碑按 CURRENT_MILESTONE_DIR 推导）；验收档案只引用该文件，不再手抄数字。
#
# v0.5.0 自检修的三处：
#   - 缺省输出曾指向 docs/m2/evidence/v0.4.1/gates.txt，在 v0.5.0 上裸跑会覆盖
#     已提交的 M2 历史证据（docs/README 维护规则 8）；现按版本推导且拒绝写历史里程碑目录；
#   - 步骤集缺 ci.yml 的 tauri build / crash-write / bench --no-run / 黄金对拍；
#   - 汇总块在管道里 exit，退出码被 tee 吞掉 → 永远 0；现用 PIPESTATUS 取真实状态。
#
# 用法：bash scripts/gates.sh [--tier <层>] [--out <文件>] [--version <X.Y.Z>] [--list] [--self-test] [--help]
#   缺省输出到 docs/<当前里程碑>/evidence/v<版本>/gates.txt（版本从版本分支名 branch-vX.Y.Z 或 Cargo 推导）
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
#
# v0.9.1：三层化（--tier）。铁律 10 早就写了「提交只跑会被本次改动破坏的机械检查；
# 行为与视觉门禁仅在触及对应契约时跑；证据入库仅在版本验收时做」，但此前**没有可执行
# 入口**——只有这一个 28 步全量脚本，而 ci.yml 又把它和 27 个逐条步骤各跑一遍。
#   commit   18 步：纯机械（fmt / clippy / typecheck / lint / 版本 / 边界 / 文档 / 设计 /
#            证据守卫 / diff --check），秒级，**不含任何可 SKIP 的步骤**，本地脏树可跑。
#   behavior  9 步：需编译或外部依赖（导出依赖 / cargo test / bindings 漂移 / pnpm test /
#            pnpm build / Tauri 构建 / 黄金样例对拍 / 崩溃烟测 / bench 可编译）。
#   release  28 步 = commit ∪ behavior ∪ {视觉回归}：**发布门，步骤集合与顺序一步不动**
#            （「28 步全绿零 SKIP」是 roadmap / m3e 验收 / AGENTS.md 的活断言）。
# 三层的步骤名与顺序由本文件的 main() 单一定义，--list 打印计划、--self-test 断言
# 「release 恰为 28 步且段名序列与 scripts/lib/gates-release-steps.txt 快照及已入库
# gates.txt 一致」+ 分层划分性质。**步骤集合改动必须同时改这个快照与 AGENTS.md 活文档断言。**
# 证据与守卫按层收窄：只有 release 走缺省证据路径、脏树守卫与 evidence_guard_file；
# commit / behavior 缺省只输出到终端（--out 仍可用，供 CI 上传 artifact）。
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"

usage() {
  cat <<'EOF'
用法：bash scripts/gates.sh [--tier <层>] [--out <文件>] [--version <X.Y.Z>] [--list] [--self-test] [--help]
  --tier <层>       commit | behavior | release（缺省 release）
                    commit   18 步纯机械检查，秒级，不含可 SKIP 步骤，脏树可跑
                    behavior  9 步需编译/外部依赖的检查（含黄金样例对拍）
                    release  28 步发布门（= commit ∪ behavior ∪ 视觉回归），写证据、拒脏树
  --out <文件>      输出文件（release 缺省 docs/<当前里程碑>/evidence/v<版本>/gates.txt；
                    commit / behavior 缺省只输出到终端）
  --version <X.Y.Z> 显式指定版本（缺省从版本分支名 branch-vX.Y.Z 推导，非版本分支回退 Cargo）
  --list            只打印该层的步骤计划（不执行），供 --self-test 与人工核对
  --self-test       断言分层不变量（release 恰 28 步且段名与步骤名快照/已入库 gates.txt 一致等）
  --help            显示本帮助
退出码：0 全绿；1 有 FAIL；3 无 FAIL 但有 SKIP（除非 GATES_ALLOW_SKIP=1）；2 参数/守卫拒绝
拒绝写入非当前里程碑的 docs/m*/evidence 目录（当前里程碑为空时任何 docs/m*/evidence 都拒绝）。
EOF
}

OUT=""
OUT_EXPLICIT=0
VERSION=""
TIER="release"
DRY_RUN=0
SELF_TEST=0
while [ $# -gt 0 ]; do
  case "$1" in
    --out)
      OUT="${2:-}"
      OUT_EXPLICIT=1
      shift 2
      ;;
    --version)
      VERSION="${2:-}"
      shift 2
      ;;
    --tier)
      TIER="${2:-}"
      shift 2
      ;;
    --list)
      DRY_RUN=1
      shift
      ;;
    --self-test)
      SELF_TEST=1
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
done

# 未知层必须硬失败：静默回退到 release 会让「轻量层」变成全量，静默回退到空集会让门禁形同虚设。
case "$TIER" in
  commit | behavior | release) ;;
  *)
    echo "未知层：${TIER}（可选 commit / behavior / release）" >&2
    exit 2
    ;;
esac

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
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "$name"
    return 0
  fi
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
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "$name"
    return 0
  fi
  if [ "$DEPS_OK" -eq 1 ]; then
    if [ "$strict" -eq 1 ]; then run --strict "$name" "$@"; else run "$name" "$@"; fi
  else
    skip "$name" "导出依赖未就位（fetch-export-deps.sh 失败）"
  fi
}

# 视觉回归：Chrome 不可用时显式 SKIP；平台无基线由 visual-regression.mjs 以 exit 77 表达。
# v0.9.1：原 run_chrome() 是死代码（零调用，注释却仍在引用它）——视觉回归实际走本函数。
run_vr() { # run_vr <名称> <命令...>
  local name="$1"
  shift
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "$name"
    return 0
  fi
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
run_golden() {
  local name="黄金样例对拍（accept-m3-export.sh）"
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "$name"
    return 0
  fi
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

# 导出依赖（前置）：决定 DEPS_OK，deps 缺失时导出相关步骤转 SKIP 而非静默通过。
step_deps() {
  local name="导出依赖（前置：Pandoc + OFL 字体）"
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "$name"
    return 0
  fi
  echo "=== ${name} ==="
  echo "\$ bash scripts/fetch-export-deps.sh"
  if bash "$ROOT/scripts/fetch-export-deps.sh" 2>&1; then
    DEPS_OK=1
    echo "--- 导出依赖: PASS"
  else
    echo "--- 导出依赖: FAIL（导出相关门禁标 SKIP，不静默通过）"
    FAILED=1
  fi
  # v0.12.20：这里原先在命令替换里嵌 heredoc（`pandoc="$(python3 - … <<'PY' …)"`）。
  # macOS 系统 bash 3.2 的词法器在「命令替换内 heredoc + heredoc 体含引号」上失配，
  # 整份 gates.sh 连 `bash -n` 都过不了（bash 4/5 却正常）。改为先落临时文件再读。
  local pin_log pin_out
  pin_log="$(mktemp)"
  "$PY" - "$ROOT/scripts/export-pins.json" "$ROOT" >"$pin_log" 2>/dev/null <<'PY' || true
import json, pathlib, subprocess, sys
pins, root = sys.argv[1], pathlib.Path(sys.argv[2])
try:
    exe = root / json.loads(pathlib.Path(pins).read_text(encoding="utf-8"))["pandoc"]["exe"]
    print(subprocess.check_output([str(exe), "--version"], text=True).splitlines()[0])
except Exception:
    print("unknown")
PY
  pin_out="$(cat "$pin_log" 2>/dev/null || true)"
  rm -f "$pin_log"
  echo "pandoc=${pin_out:-unknown}"
  echo
}

# tier_want <步骤所属层>：当前层是否执行该步骤。
# release 跑全部 28 步；commit / behavior 各跑自己的那一组（**不叠加**——CI 里两层是
# 两次独立调用，叠加等于把「去重」又做回去）。
tier_want() {
  [ "$TIER" = "release" ] && return 0
  [ "$1" = "$TIER" ]
}

self_test() {
  local self="$ROOT/scripts/gates.sh"
  local fail=0
  note() { echo "自检通过：$1"; }
  bad() {
    echo "自检失败：$1" >&2
    fail=1
  }

  local rel com beh
  rel="$(bash "$self" --tier release --list 2>/dev/null)"
  com="$(bash "$self" --tier commit --list 2>/dev/null)"
  beh="$(bash "$self" --tier behavior --list 2>/dev/null)"

  # 0) 脚本可移植性预检（与 main() 同源；失败走 bad()，但**不中止**其余断言，
  #    便于并行修复期仍能定位「步骤数 28 / 快照对拍 / 分层不变量」是否成立）。
  local port_out
  if port_out="$(python3 "$ROOT/scripts/lib/shell_portability.py" "$ROOT" 2>&1)"; then
    note "脚本可移植性预检通过"
  else
    printf '%s\n' "$port_out"
    bad "脚本可移植性预检失败（门禁路径脚本 bash -n 失败或命令替换内 heredoc）"
  fi

  # 1) 发布层恰为 28 步（「28 步全绿零 SKIP」是 roadmap / m3e 验收 / AGENTS.md 的活断言）
  local n
  n="$(printf '%s\n' "$rel" | grep -c .)"
  if [ "$n" = "28" ]; then
    note "发布层 28 步（实测 ${n}）"
  else
    bad "发布层应为 28 步，实测 ${n}（改步骤集合必须先改活文档断言并重拍证据）"
  fi

  # 2) 发布层段名序列**无条件**与脚本快照 scripts/lib/gates-release-steps.txt 对拍。
  #    v0.12.20：此前只在「当前版本 gates.txt 已入库」时对拍，无当前里程碑 / gates.txt
  #    未入库就直接打印「跳过」——v0.11.14 的 31 vs 28 正是靠这条断言抓住的，跳过等于
  #    让它永久失效（本轮回归里 gates.txt 长期未入库）。**步骤集合改动必须同时改这个
  #    快照与 AGENTS.md 的活文档断言**（以及下面对已入库 gates.txt 的额外对拍）。
  local snap want_snap
  snap="$ROOT/scripts/lib/gates-release-steps.txt"
  if [ ! -f "$snap" ]; then
    bad "缺少发布层步骤名快照 scripts/lib/gates-release-steps.txt"
  else
    want_snap="$(cat "$snap")"
    if [ "$want_snap" = "$rel" ]; then
      note "发布层段名序列与 scripts/lib/gates-release-steps.txt 快照一致"
    else
      bad "发布层段名序列与 scripts/lib/gates-release-steps.txt 快照不一致（发布门步骤集合被改动）"
      diff <(printf '%s\n' "$want_snap") <(printf '%s\n' "$rel") >&2 || true
    fi
  fi

  # 2b) 有已入库 gates.txt 时**再额外**对拍一次。版本目录由 evidence_version_dir()
  #     推导（它内部走 check-version.sh --print-expected），不在本脚本写死
  #     docs/m3/evidence/vX.Y.Z（check-evidence-writes.sh 规则 2）。
  #     无当前里程碑或 gates.txt 尚未入库时不再打印「跳过自检通过」——快照断言已兜底。
  # shellcheck source=lib/evidence-out.sh
  . "$ROOT/scripts/lib/evidence-out.sh"
  local evdir ev
  if ! evdir="$(evidence_version_dir 2>/dev/null)"; then
    ev=""
  else
    ev="$evdir/gates.txt"
  fi
  if [ -n "$ev" ] && [ -f "$ev" ]; then
    local want
    want="$(grep '^=== ' "$ev" | sed 's/^=== //; s/ ===$//' | grep -v '^汇总$')"
    if [ "$want" = "$rel" ]; then
      note "发布层段名序列与 ${ev#"$ROOT"/} 一致"
    else
      bad "发布层段名序列与 ${ev#"$ROOT"/} 不一致（发布门步骤集合被改动）"
      diff <(printf '%s\n' "$want") <(printf '%s\n' "$rel") >&2 || true
    fi
  fi

  # 3) 划分性质：commit ∩ behavior = ∅，且 commit ∪ behavior ∪ {视觉回归} = release
  local inter union vr_name
  vr_name="$(printf '%s\n' "$rel" | grep '^视觉回归')"
  # v0.11.4：`sort | uniq -d` 必须限定 LC_ALL=C。macOS 的 BSD sort/uniq 按 locale
  # 排序规则判等，在 en_US.UTF-8 下会把不同的中文步骤名判为重复——实测
  # `gates.sh --self-test` 在本机 exit 1，报「commit 与 behavior 有重叠步骤：基准可编译,
  # 证据写入守卫 自检」，而两层步骤集合实测互不相交（`--list` 逐行核对）。
  # 只对这两处限定，不 export 到整个脚本——子进程（cargo / pnpm / python3）的 locale
  # 不该被门禁改写。
  inter="$(printf '%s\n' "$com" "$beh" | grep . | LC_ALL=C sort | LC_ALL=C uniq -d)"
  union="$(printf '%s\n' "$com" "$beh" "$vr_name" | grep . | LC_ALL=C sort)"
  if [ -z "$inter" ]; then
    note "commit ∩ behavior = ∅"
  else
    bad "commit 与 behavior 有重叠步骤：${inter//$'\n'/, }"
  fi
  if [ "$union" = "$(printf '%s\n' "$rel" | grep . | LC_ALL=C sort)" ]; then
    note "commit ∪ behavior ∪ {视觉回归} = release"
  else
    bad "分层并集不等于 release"
    diff <(printf '%s\n' "$rel" | grep . | LC_ALL=C sort) <(printf '%s\n' "$union") >&2 || true
  fi

  # 4) commit 层不得含可 SKIP 的步骤（否则 SKIP 会让「提交层全绿」变成假绿）
  #    这五个名字是 main() 里走 run_export / run_vr / run_golden / step_deps 的步骤，
  #    改动它们时必须同步本断言。
  local skippable name skippable_failed=0
  skippable="导出依赖（前置：Pandoc + OFL 字体）
cargo test
bindings 漂移
黄金样例对拍（accept-m3-export.sh）
${vr_name}"
  while IFS= read -r name; do
    [ -n "$name" ] || continue
    if printf '%s\n' "$com" | grep -Fxq "$name"; then
      bad "commit 层含可 SKIP 步骤：${name}"
      skippable_failed=1
    fi
  done <<EOF
$skippable
EOF
  # v0.11.4：此前是 `[ "$fail" -eq 0 ] && note …`——前面任一断言失败时本条**静默跳过**，
  # 等于没跑。改为按本条自己的结果无条件报告。
  if [ "$skippable_failed" -eq 0 ]; then
    note "commit 层不含可 SKIP 步骤"
  fi

  # 5) 未知层必须 exit 2（防静默降级成全量或空集）
  bash "$self" --tier nope --list >/dev/null 2>&1
  if [ "$?" -eq 2 ]; then
    note "未知层 exit 2"
  else
    bad "未知层应 exit 2"
  fi

  # 6) 变更集路由脚本的自检（v0.10.1：此前 changed-tier.sh --self-test 有 34+1 条
  #    断言，但**无人调用**——路由写错了 CI 会静默少跑一层而没人知道）。
  if bash "$ROOT/scripts/lib/changed-tier.sh" --self-test >/dev/null 2>&1; then
    note "changed-tier.sh 自检（34+1 条路径归类断言）"
  else
    bad "changed-tier.sh 自检失败（路由判定写错会让 CI 少跑 behavior 层）"
  fi

  if [ "$fail" -ne 0 ]; then
    echo "门禁分层自检失败" >&2
    return 1
  fi
  echo "门禁分层自检全部通过"
  return 0
}

main() {
  if [ "$DRY_RUN" -eq 0 ]; then
    if [ "$TIER" = "release" ]; then
      echo "Iris 门禁原始输出（v${VERSION}）"
    else
      echo "Iris 门禁原始输出（v${VERSION} · ${TIER} 层）"
    fi
    echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "bash=$(bash --version 2>/dev/null | head -1 || echo unknown)"
    echo "branch=$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
    echo "head=$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"
    echo "tree=$(git -C "$ROOT" rev-parse --short 'HEAD^{tree}' 2>/dev/null || echo unknown)"
    echo "dirty=$([ -n "$DIRTY" ] && echo yes || echo no)"
    echo "rustc=$(rustc --version 2>/dev/null || echo unknown)"
    echo "node=$(node --version 2>/dev/null || echo unknown)"
    echo "pnpm=$(pnpm --version 2>/dev/null || echo unknown)"
    echo
  fi

  # ── 预检：脚本可移植性（不占步骤名、不进 --list、DRY_RUN 跳过）────────────
  # 子脚本连 `bash -n` 都过不了时后续步骤没有意义：fail-fast exit 2。
  # 段名对拍靠 `=== ` 前缀提取，预检输出一律用 `--- ` 前缀，不得用 `=== `。
  if [ "$DRY_RUN" -eq 0 ]; then
    echo "--- 脚本可移植性预检 ---"
    if ! python3 "$ROOT/scripts/lib/shell_portability.py" "$ROOT"; then
      echo "--- 脚本可移植性预检: FAIL（门禁路径脚本存在 bash -n 失败或命令替换内 heredoc；fail-fast，未执行后续步骤）"
      exit 2
    fi
    echo "--- 脚本可移植性预检: PASS"
    echo
  fi

  # ── 步骤表（唯一来源）：顺序即发布门顺序，三层各取自己那一组 ──────────────
  if tier_want behavior; then step_deps; fi
  if tier_want commit; then run "cargo fmt" cargo fmt --check; fi
  # v0.11.6（debt G12）：commit 层只 lint 内核。`--all-targets` 在 workspace 上会编译
  # `iris-app`，而 tauri-codegen 校验 `bundle.resources` 的 `../deps/fonts`——`deps/` 是
  # gitignore 的随包物，commit 层不拉（ci.yml 的 deps 缓存 `if: behavior == 'true'`
  # 且**在 commit 层之后**），于是任何 commit-only 变更在干净 runner 上都 exit 1
  # （实测报 `resource path ../deps/fonts doesn't exist` 后 build failed）。
  # 铁律 10 称 commit 层「纯机械、秒级、不含任何可 SKIP 的步骤」，实际有未声明的外部依赖。
  #
  # 收窄同时让 commit 层真正「秒级」：全 workspace clippy 要编译整个 Tauri 壳。
  # **代价（如实记录，见 debt.md G12）**：`src-tauri`（ipc.rs / main.rs / audit.rs 三个
  # 薄胶水文件）的 clippy **lint** 不被任何层覆盖，只剩 behavior 层「Tauri 构建」的编译
  # 检查；不能新增 behavior 步骤补上——那会让 release 从 28 步变 29 步，破坏活断言。
  if tier_want commit; then
    run --strict "cargo clippy" cargo clippy -p iris-core --locked --all-targets -- -D warnings
  fi
  if tier_want behavior; then run_export --strict "cargo test" cargo test --workspace --locked; fi
  if tier_want behavior; then
    # v0.9.1：bindings 漂移的结论依赖上一步 cargo test 重新生成绑定；deps 缺失时 cargo test
    # 被 SKIP，此时在干净树上本步恒绿（假绿）→ 改为与 cargo test 同进退地 SKIP。
    if [ "$DRY_RUN" -eq 1 ] || [ "$DEPS_OK" -eq 1 ]; then
      run "bindings 漂移" git -C "$ROOT" diff --exit-code -- src/ipc/bindings
    else
      skip "bindings 漂移" "cargo test 被 SKIP（导出依赖未就位）→ 绑定未重新生成，本步在干净树上恒绿"
    fi
  fi
  if tier_want commit; then run "pnpm install" pnpm install --frozen-lockfile; fi
  if tier_want commit; then run "check-version 自检" bash "$ROOT/scripts/check-version.sh" --self-test; fi
  if tier_want commit; then run "check-version" bash "$ROOT/scripts/check-version.sh" "$VERSION"; fi
  if tier_want commit; then run "pnpm typecheck" pnpm typecheck; fi
  if tier_want commit; then run "pnpm lint" pnpm lint; fi
  if tier_want behavior; then run "pnpm test" pnpm test; fi
  if tier_want behavior; then run "pnpm build" pnpm build; fi
  if tier_want behavior; then run --strict "Tauri 构建（debug --no-bundle）" pnpm tauri build --debug --no-bundle; fi
  if tier_want commit; then run "证据写入守卫 自检" bash "$ROOT/scripts/check-evidence-writes.sh" --self-test; fi
  if tier_want commit; then run "证据写入守卫" bash "$ROOT/scripts/check-evidence-writes.sh"; fi
  if tier_want commit; then run "check-boundaries 自检" bash "$ROOT/scripts/check-boundaries.sh" --self-test; fi
  if tier_want commit; then run "check-boundaries" bash "$ROOT/scripts/check-boundaries.sh"; fi
  if tier_want commit; then run "check-doc-links 自检" bash "$ROOT/scripts/check-doc-links.sh" --self-test; fi
  if tier_want commit; then run "check-doc-links" bash "$ROOT/scripts/check-doc-links.sh"; fi
  if tier_want commit; then run "check-doc-sync 自检" bash "$ROOT/scripts/check-doc-sync.sh" --self-test; fi
  if tier_want commit; then run "check-doc-sync" bash "$ROOT/scripts/check-doc-sync.sh"; fi
  if tier_want commit; then run "设计一致性检查 自检" bash "$ROOT/scripts/check-design-consistency.sh" --self-test; fi
  if tier_want commit; then run "设计一致性检查" bash "$ROOT/scripts/check-design-consistency.sh"; fi
  if tier_want release; then
    if [ "$DRY_RUN" -eq 0 ]; then detect_chrome; fi
    # v0.11.4：步骤名去掉硬编码张数。v0.11.0 把视口从 2 档扩到 4 档（states.mjs:791-797
    # 的 wide/narrow/large/medium），磁盘上 150 张基线，而步骤名仍写「60 张」——它是写进
    # gates.txt 的活断言（自检的段名对拍靠它识别「发布门步骤集合被改动」），会把规模说少
    # 90 张。张数交给 visual-regression.mjs 自己打印。
    run_vr "视觉回归（states.mjs × VIEWPORTS 全集）" node "$ROOT/scripts/visual-regression.mjs"
  fi
  if tier_want behavior; then run_golden; fi
  if tier_want behavior; then run --strict "内核崩溃烟测" env ROUNDS=10 bash "$ROOT/scripts/crash-write.sh"; fi
  # v0.11.7：本步骤名与 28 步总数**不动**（`--self-test` 断言步数恰为 28 且段名序列与
  # 已入库 gates.txt 逐字一致，而 `--list` 只打印步骤名、不检查命令内容），只把命令从
  # `cargo bench --no-run` 换成 `scripts/perf-headless.sh`——后者真跑 bench（`save_30k` /
  # `save_id_2k` / `save_hub_1000_inbound` 三个 p95 断言此前从未在门禁里执行过）并加跑
  # 2k 的 view_perf 五项与 search_2k_p95_budget。
  #
  # 代价（如实记录）：步骤名「基准可编译」不再字面准确——它现在编译**并执行**。
  # 范围刻意收窄在 2k 与无头：20k（perf-views.sh --full / scale_20k）与 GUI 三项
  # （perf-gui.sh / perf-release-blackbox.sh）需要数分钟或显示会话，进 behavior 层会让
  # CI 不可用，保持为显式验收脚本。
  if tier_want behavior; then run --strict "基准可编译" bash "$ROOT/scripts/perf-headless.sh"; fi
  if tier_want commit; then run "git diff --check" git -C "$ROOT" diff --check; fi

  if [ "$DRY_RUN" -eq 1 ]; then
    return 0
  fi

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

if [ "$SELF_TEST" -eq 1 ]; then
  self_test
  exit $?
fi

# v0.12.10：脏树只算源码/配置/测试/门禁路径；docs/** 与根 *.md 不算——跑完视觉/perf
# 后可直接补证据与状态文档，不必多提交一轮。与 evidence-out.sh 的 evidence_code_dirty 同源。
# shellcheck source=lib/evidence-out.sh
. "$ROOT/scripts/lib/evidence-out.sh"
DIRTY="$(evidence_code_dirty)"

# --list 不需要版本、不碰证据、不做任何守卫：只打印计划。
if [ "$DRY_RUN" -eq 1 ]; then
  main
  exit 0
fi

if [ -z "$VERSION" ]; then
  VERSION="$(bash "$ROOT/scripts/check-version.sh" --print-expected 2>/dev/null || true)"
fi
if [ -z "$VERSION" ]; then
  echo "无法推导版本号；请用 --version 指定，或用 --out 显式给出输出文件" >&2
  exit 2
fi

if [ "$TIER" = "release" ]; then
  # 脏树守卫：证据必须绑定到**已入库**的树。
  #
  # 此前 head= 在运行开始时记录，脏树跑完再提交必然指向被测代码入库之前的提交——
  # v0.5.0 的 12 份证据全部如此：gates.txt 记 head=04bb9c5，而该提交的金样 PDF 是
  # 137028 字节、HEAD 是 131570，在记录的 head 上重跑必然红。审计者按 head= 复现会得到
  # 相反结果，验收结论因此悬空。
  #
  # v0.9.1：只对 release 生效——commit / behavior 不产出证据，脏树是它们的正常工况
  # （本地随手跑），但仍打印 dirty=yes/no。
  if [ -n "$DIRTY" ] && [ "${GATES_ALLOW_DIRTY:-0}" != "1" ]; then
    echo "拒绝在脏树上跑门禁：证据无法绑定到已入库的树。" >&2
    echo "先提交，或用 GATES_ALLOW_DIRTY=1 显式接受（输出会盖 dirty=yes）。" >&2
    echo "（只想跑机械/行为检查用 --tier commit 或 --tier behavior，它们不写证据、不拒脏树）" >&2
    printf '%s\n' "$DIRTY" | head -20 >&2
    exit 2
  fi

  if [ -z "$OUT" ]; then
    # v0.10.2（debt B30 收口）：证据根目录按当前里程碑推导，不再写死 docs/m3。
    # 与 scripts/lib/evidence-out.sh 的 evidence_version_dir 同源。
    # shellcheck source=lib/evidence-out.sh
    . "$ROOT/scripts/lib/evidence-out.sh"
    if ! EV_DIR="$(evidence_version_dir)"; then
      echo "无当前里程碑，无法推导发布证据目录（fail-closed）：先立里程碑并设置 CURRENT_MILESTONE_DIR，或显式 --out" >&2
      exit 2
    fi
    OUT="$EV_DIR/gates.txt"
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
  # v0.11.4：守卫此前只在 OUT 恰为写死的 `docs/m3/evidence/v<版本>/gates.txt` 时才跑，
  # 而缺省 OUT 自 v0.10.2（059938f）起由 evidence_version_dir() 按当前里程碑推导
  # （CURRENT_MILESTONE_DIR=docs/m5 → docs/m5/evidence/v0.11.4/gates.txt），两者**永不相等**
  # → 守卫从不执行，正是 059938f「删除误入库的失败 gates.txt」要防的场景。
  # 改为对 release 的任何 OUT 都过守卫（含显式 --out：新文件不受影响，已入库文件被拒）。
  if [ -z "${IRIS_EVIDENCE_OUT:-}" ]; then
    OUT="$(evidence_guard_file "$OUT")" || {
      echo "证据输出文件被守卫拒绝（已入库或不在当前里程碑证据目录；用 --out 指定别处或 IRIS_EVIDENCE_FORCE=1）" >&2
      exit 2
    }
  fi
  mkdir -p "$(dirname "$OUT")"
else
  # commit / behavior：缺省只输出到终端；显式 --out 仍过文件粒度守卫（防覆盖已入库证据）。
  if [ "$OUT_EXPLICIT" -eq 1 ]; then
    # shellcheck source=lib/evidence-out.sh
    . "$ROOT/scripts/lib/evidence-out.sh"
    OUT="$(evidence_guard_file "$OUT")" || {
      echo "输出文件被守卫拒绝（已入库或不在当前里程碑证据目录）" >&2
      exit 2
    }
    mkdir -p "$(dirname "$OUT")"
  fi
fi

if [ -n "$OUT" ]; then
  main 2>&1 | tee "$OUT"
  STATUS=${PIPESTATUS[0]}
  echo "门禁原始输出：${OUT}（exit ${STATUS}）"
  exit "$STATUS"
fi

main 2>&1
STATUS=$?
exit "$STATUS"
