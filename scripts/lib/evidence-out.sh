#!/usr/bin/env bash
# 证据输出目录守卫（docs/README 维护规则 8：证据按版本目录保留，不用新脚本覆盖旧证据）。
#
# 用法（在脚本里，ROOT 定义之后）：
#   . "$ROOT/scripts/lib/evidence-out.sh"
#   OUT="$(evidence_out <脚本名>)"     # 缺省写临时目录；IRIS_EVIDENCE_OUT=<目录> 可显式指定
#   OUT="$(evidence_guard_dir "$OUT")" # 已有 --out 解析的脚本：只做校验 + 归一化
#   OUT="$(evidence_guard_file "$OUT")" # 只写**单个文件**的脚本（gates.sh）：按文件粒度校验
#
# 拒绝条件（exit 2，且在任何 mkdir/写入之前）：
#   1. 路径命中 docs/m*/evidence 区域，但不是**当前里程碑**自己的证据目录：
#      · CURRENT_MILESTONE_DIR 为空 → 任何 docs/m*/evidence 一律拒（不能重建已删里程碑目录）；
#      · 有当前里程碑 → 只允许该里程碑的 evidence 子树，其余里程碑（含历史）一律拒。
#   2. 目录内已有 git 已跟踪文件 / 文件本身已入库（已入库证据）
# IRIS_EVIDENCE_FORCE=1 可绕过（仅用于有意重跑并覆盖）。
#
# v0.9.0 S9：新增 evidence_guard_file。目录粒度对 gates.sh 是错的——发布顺序是
# 「E1 证据先入库 → 再跑 gates」，于是版本目录里必然已有已跟踪文件，gates.txt 永远
# 写不进去。gates 要防的是「静默覆盖**已入库的 gates.txt**」，不是「目录里已有别的东西」。
#
# 当前里程碑自己的 evidence（按 CURRENT_MILESTONE_DIR 推导）不在拒绝之列：那是本阶段要落的证据。
# v0.12.20（WP1）：此前只硬编码拒 docs/m1a|m1b|m2/evidence，于是
# `gates.sh --tier release --out docs/m5/evidence/vX.Y.Z/gates.txt` 在 CURRENT_MILESTONE_DIR
# 为空（里程碑已删）时仍能重建已删里程碑目录——见下方 evidence_guard_milestone_path。
#
# v0.5.3 自查 D5：8 个脚本曾把缺省输出写死成 docs/m3/evidence/v0.5.1（v0.5.1 期间从
# v0.5.0 改过来后没再跟版本走）。v0.5.2 的 S4 把 v0.5.1/gates.txt 入库后这个写死路径
# 就成了「指向已入库历史证据」——跑起来被守卫拒，而脚本自己的提示还引导
# `--force` 覆盖历史证据。**证据目录必须按版本推导，不得写死**（本文件末尾的
# evidence_version_dir），并由 scripts/check-evidence-writes.sh 门禁拦截写死形态。

# 当前里程碑目录（相对仓库根，如 docs/m5）；未设置时输出空串。
# 与 evidence_version_dir 同源：唯一来源是 check-doc-sync.sh 的 CURRENT_MILESTONE_DIR。
evidence_current_milestone_dir() {
  local root="${ROOT:-.}"
  sed -n 's/^CURRENT_MILESTONE_DIR="\([^"]*\)".*/\1/p' \
    "$root/scripts/check-doc-sync.sh" 2>/dev/null | head -1
}

evidence_version_dir() {
  # 与 gates.sh 同口径：从版本分支名 branch-vX.Y.Z 推导，非版本分支回退 Cargo 版本。
  #
  # v0.10.1（debt B30）：证据根目录不再写死 docs/m3——按当前里程碑推导，与
  # check-doc-sync.sh 的 CURRENT_MILESTONE_DIR 同源。M3c/M3d/M3e/M3f 的证据因此落在
  # docs/<milestone>/evidence/ 下，而不是全部堆进 docs/m3/。
  local root="${ROOT:-.}"
  local ver milestone
  ver="$(bash "$root/scripts/check-version.sh" --print-expected 2>/dev/null || true)"
  [ -n "$ver" ] || ver="unknown"
  milestone="$(evidence_current_milestone_dir)"
  if [ -z "$milestone" ]; then
    echo "无当前里程碑：CURRENT_MILESTONE_DIR 为空，拒绝推导证据目录（fail-closed；先立里程碑或显式 --out）" >&2
    return 2
  fi
  printf '%s\n' "$root/$milestone/evidence/v${ver}"
}

# ── 里程碑证据路径守卫（v0.12.20 WP1）──────────────────────────────────────
#
# evidence_guard_file 与 evidence_guard_dir 共用；返回 0=放行，1=已打印原因并拒绝
# （调用方把它映射为 return/exit 2）。只在 IRIS_EVIDENCE_FORCE!=1 时调用。
#
#   · 路径不落在任何 docs/m*/evidence 区域 → 放行（如 /tmp/... 临时证据）；
#   · CURRENT_MILESTONE_DIR 为空 → 一律拒绝（fail-closed；不得重建已删里程碑目录）；
#   · 有当前里程碑 → 只允许 <root>/<CURRENT_MILESTONE_DIR>/evidence 子树，
#     其余 docs/m*/evidence（历史里程碑、其它里程碑）一律拒绝。
evidence_guard_milestone_path() {
  local abs="${1:-}" milestone allow root_abs
  case "$abs" in
    *docs/m*/evidence | *docs/m*/evidence/*) ;;
    *) return 0 ;;
  esac
  milestone="$(evidence_current_milestone_dir)"
  if [ -z "$milestone" ]; then
    echo "拒绝执行：$abs 命中里程碑证据目录，但当前未设置 CURRENT_MILESTONE_DIR（fail-closed：任何 docs/m*/evidence 均不可写；docs/README 维护规则 8）。" >&2
    return 1
  fi
  root_abs="$(cd "${ROOT:-.}" 2>/dev/null && pwd || printf '%s' "${ROOT:-.}")"
  case "$milestone" in
    /*) allow="${milestone%/}/evidence" ;;
    *) allow="${root_abs%/}/${milestone#./}"; allow="${allow%/}/evidence" ;;
  esac
  case "$abs" in
    "$allow" | "$allow"/*) return 0 ;;
  esac
  echo "拒绝执行：$abs 位于当前里程碑证据目录之外（只允许 ${allow}；其余 docs/m*/evidence 一律拒绝；docs/README 维护规则 8）。" >&2
  return 1
}

evidence_guard_file() {
  # 单文件粒度：只拒「这个文件本身已入库」。同目录下的其它 E1 证据不受影响。
  local file="${1:-}"
  [ -n "$file" ] || {
    echo "证据输出文件为空" >&2
    return 2
  }
  local abs
  if command -v python3 >/dev/null 2>&1; then
    abs="$(python3 -c 'import os,sys; print(os.path.abspath(sys.argv[1]))' "$file" 2>/dev/null || printf '%s' "$file")"
  else
    abs="$file"
  fi
  if [ "${IRIS_EVIDENCE_FORCE:-0}" != "1" ]; then
    evidence_guard_milestone_path "$abs" || return 2
    if command -v git >/dev/null 2>&1 && git -C "${ROOT:-.}" rev-parse --git-dir >/dev/null 2>&1; then
      if git -C "${ROOT:-.}" ls-files --error-unmatch -- "$abs" >/dev/null 2>&1; then
        echo "拒绝执行：$abs 已是 git 已跟踪文件（已入库证据）。" >&2
        echo "  可执行做法：--out <新文件> / 确需覆盖时 IRIS_EVIDENCE_FORCE=1" >&2
        return 2
      fi
    fi
  fi
  printf '%s\n' "$abs"
}

evidence_guard_dir() {
  local dir="${1:-}"
  [ -n "$dir" ] || {
    echo "证据输出目录为空" >&2
    return 2
  }
  local abs
  if command -v python3 >/dev/null 2>&1; then
    abs="$(python3 -c 'import os,sys; print(os.path.abspath(sys.argv[1]))' "$dir" 2>/dev/null || printf '%s' "$dir")"
  else
    abs="$dir"
  fi
  if [ "${IRIS_EVIDENCE_FORCE:-0}" != "1" ]; then
    if ! evidence_guard_milestone_path "$abs"; then
      echo "  可执行做法：不指定输出目录（写临时目录）/ IRIS_EVIDENCE_OUT=<新目录> / 确需覆盖时 IRIS_EVIDENCE_FORCE=1" >&2
      return 2
    fi
    if command -v git >/dev/null 2>&1 && git -C "${ROOT:-.}" rev-parse --git-dir >/dev/null 2>&1; then
      local tracked
      tracked="$(git -C "${ROOT:-.}" ls-files -- "$abs" 2>/dev/null | wc -l | tr -d ' ')"
      if [ "${tracked:-0}" != "0" ]; then
        echo "拒绝执行：$abs 内已有 $tracked 个 git 已跟踪文件（已入库证据）。" >&2
        echo "  可执行做法：不指定输出目录 / IRIS_EVIDENCE_OUT=<新目录> / 确需覆盖时 IRIS_EVIDENCE_FORCE=1" >&2
        return 2
      fi
    fi
  fi
  mkdir -p "$abs" || return 2
  printf '%s\n' "$abs"
}

evidence_out() {
  local name="${1:-script}"
  if [ -n "${IRIS_EVIDENCE_OUT:-}" ]; then
    evidence_guard_dir "$IRIS_EVIDENCE_OUT"
  else
    local out
    out="$(mktemp -d "${TMPDIR:-/tmp}/iris-${name}.XXXXXX")"
    echo "证据输出目录（临时，未落库）：$out" >&2
    printf '%s\n' "$out"
  fi
}

# ── 证据元信息与脏树守卫（v0.6.0 S11）──────────────────────────────────
#
# 8 个 E1/E3 脚本（accept-m3-render/s4/s5/s6/s7、perf-gui、perf-export、
# accept-visual-baseline）此前只记 `head=`、**无 `tree=`/`dirty=`、也无脏树守卫**——
# 只有 gates.sh 有。后果与 gates.sh 注释里记的同一类：脏树跑完再提交，`head=` 必然
# 指向被测代码入库之前的提交（v0.5.0 的 12 份证据全部如此），审计者按 head= 复现会
# 得到相反结果。accept-visual-baseline.sh 此前连 head= 都没有。
#
# 用法（ROOT 定义并 source 本文件之后）：
#   evidence_guard_clean_tree || exit 2      # 脏树守卫（IRIS_ALLOW_DIRTY=1 显式接受）
#   { ...; evidence_meta_lines; ... } >"$SUMMARY"

# ── 被测代码树的脏判定（v0.12.10）────────────────────────────────────────
#
# 「脏」只算会影响被测行为与证据可复现性的路径：源码、配置、依赖、测试、门禁脚本。
# `docs/**` 与根目录 `*.md`（状态/证据文档）不算——跑完 perf/视觉后可直接补证据与
# 状态文档，不必再多提交一轮；源码/配置脏仍拒绝。porcelain 行形如 ` M path` / `?? path`。
evidence_code_dirty() {
  git -C "${ROOT:-.}" status --porcelain 2>/dev/null |
    grep -vE '^.. "?(docs/|[^/"]+\.md("|$))' || true
}

evidence_guard_clean_tree() {
  local dirty
  dirty="$(evidence_code_dirty)"
  # 记下**开始时**的脏状态，供 evidence_meta_lines 用。
  # v0.6.0 S12 修：meta_lines 在脚本写完证据之后才调用，那时脚本自己的输出
  # （未跟踪的证据文件）已让树变脏——记出来的 dirty=yes 是**自己造成的**，
  # 会让审计者误以为被测代码没入库。语义应是「被测代码的树是否已入库」。
  # v0.12.10：docs/** 与根 *.md 不算脏（见 evidence_code_dirty）。
  IRIS_DIRTY_AT_START="$([ -n "$dirty" ] && echo yes || echo no)"
  export IRIS_DIRTY_AT_START
  if [ -n "$dirty" ] && [ "${IRIS_ALLOW_DIRTY:-0}" != "1" ]; then
    echo "拒绝在脏树上跑证据：证据无法绑定到已入库的树。" >&2
    echo "先提交，或用 IRIS_ALLOW_DIRTY=1 显式接受（输出会盖 dirty=yes）。" >&2
    printf '%s\n' "$dirty" | head -20 >&2
    return 2
  fi
}

# ── 机器负载守卫（debt G14，v0.11.15）────────────────────────────────────
#
# 假回归的根因是「测量时机器在忙」。v0.11.10 验收时 Spotlight 在扫 5GB 实验语料、
# 门禁余热未退，8 个用例一致慢 10–20%——包括该版根本没碰的 `tag_filter_2k`。
#
# 两件事，分工不同：
#   1) `evidence_loadavg_line` —— 把 1/5/15 分钟负载写进证据头。**不拦任何东西**，
#      读者能看出这次是否干净。这是主要手段：负载信号本身有噪声（本机实测 20k 视图
#      p95 随起始负载单调上升：2.24 → 6.167ms、2.65 → 6.393ms、2.92 → 6.662ms，
#      但区间重叠），硬阈值只能兜底明显饱和的情况。
#   2) `evidence_guard_machine_idle` —— 1 分钟负载超过核数一半时**拒绝跑**，
#      `IRIS_ALLOW_BUSY=1` 显式接受；阈值可用 `IRIS_PERF_LOAD_MAX` 调整。
#
# **它抓不到的那一类**（如实记录）：v0.11.13 的 20k 视图比 v0.11.9 入库证据高 10–21%，
# 但把 v0.11.10 的树切过来同刻重测数字一致——差值来自一周内的机器状态漂移，与负载无关。
# 能证伪「回归」的只有**同一时刻的 A/B 对照**（见 v0.11.13 result.md §6）。
#
# 用法（ROOT 定义并 source 本文件之后）：
#   evidence_guard_machine_idle || exit 2
#   { ...; evidence_meta_lines; evidence_loadavg_line; ... } >"$SUMMARY"

evidence_loadavg_line() {
  local la
  la="$(sysctl -n vm.loadavg 2>/dev/null | tr -d '{}' | tr -s ' ' | sed 's/^ //; s/ $//' | tr ' ' '/' || true)"
  echo "loadavg=${la:-unknown}"
}

evidence_guard_machine_idle() {
  local ncpu max load1
  ncpu="$(sysctl -n hw.ncpu 2>/dev/null || echo 4)"
  max="${IRIS_PERF_LOAD_MAX:-$((ncpu / 2))}"
  load1="$(sysctl -n vm.loadavg 2>/dev/null | awk '{print int($2)}' || true)"
  # 拿不到负载（Linux 等）就不拦，只由 evidence_loadavg_line 记 unknown。
  [ -n "$load1" ] || return 0
  if [ "$load1" -gt "$max" ] && [ "${IRIS_ALLOW_BUSY:-0}" != "1" ]; then
    echo "拒绝在忙碌的机器上跑性能证据：1 分钟负载 ${load1} > 阈值 ${max}（核数 ${ncpu} 的一半）。" >&2
    echo "等负载降下来，或用 IRIS_ALLOW_BUSY=1 显式接受；阈值可用 IRIS_PERF_LOAD_MAX 调整。" >&2
    echo "注意：这只兜底明显饱和的情况——负载信号有噪声，判定回归请做同一时刻的 A/B 对照。" >&2
    return 2
  fi
}

# 打印 head / branch / tree / dirty 四行（追加到证据摘要里）。
# dirty 取**开始时**的状态（IRIS_DIRTY_AT_START）；未跑过守卫时现取。
evidence_meta_lines() {
  local root="${ROOT:-.}"
  local dirty="${IRIS_DIRTY_AT_START:-}"
  if [ -z "$dirty" ]; then
    dirty="$([ -n "$(git -C "$root" status --porcelain 2>/dev/null || true)" ] && echo yes || echo no)"
  fi
  echo "head=$(git -C "$root" rev-parse --short HEAD 2>/dev/null || echo unknown)"
  echo "branch=$(git -C "$root" rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
  echo "tree=$(git -C "$root" rev-parse --short 'HEAD^{tree}' 2>/dev/null || echo unknown)"
  echo "dirty=${dirty}"
}
