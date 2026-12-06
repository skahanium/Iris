#!/usr/bin/env bash
# 证据输出目录守卫（docs/README 维护规则 8：证据按版本目录保留，不用新脚本覆盖旧证据）。
#
# 用法（在脚本里，ROOT 定义之后）：
#   . "$ROOT/scripts/lib/evidence-out.sh"
#   OUT="$(evidence_out <脚本名>)"     # 缺省写临时目录；IRIS_EVIDENCE_OUT=<目录> 可显式指定
#   OUT="$(evidence_guard_dir "$OUT")" # 已有 --out 解析的脚本：只做校验 + 归一化
#
# 拒绝条件（exit 2，且在任何 mkdir/写入之前）：
#   1. 路径命中历史里程碑证据目录 docs/m1a|m1b|m2/evidence
#   2. 目录内已有 git 已跟踪文件（已入库证据）
# IRIS_EVIDENCE_FORCE=1 可绕过（仅用于有意重跑并覆盖）。
#
# 当前里程碑（docs/m3/evidence）不在拒绝之列：那是本阶段要落的证据。
#
# v0.5.3 自查 D5：8 个脚本曾把缺省输出写死成 docs/m3/evidence/v0.5.1（v0.5.1 期间从
# v0.5.0 改过来后没再跟版本走）。v0.5.2 的 S4 把 v0.5.1/gates.txt 入库后这个写死路径
# 就成了「指向已入库历史证据」——跑起来被守卫拒，而脚本自己的提示还引导
# `--force` 覆盖历史证据。**证据目录必须按版本推导，不得写死**（本文件末尾的
# evidence_version_dir），并由 scripts/check-evidence-writes.sh 门禁拦截写死形态。

evidence_version_dir() {
  # 与 gates.sh 同口径：从版本分支名 vX.Y.Z 推导，非版本分支回退 Cargo 版本。
  local root="${ROOT:-.}"
  local ver
  ver="$(bash "$root/scripts/check-version.sh" --print-expected 2>/dev/null || true)"
  [ -n "$ver" ] || ver="unknown"
  printf '%s\n' "$root/docs/m3/evidence/v${ver}"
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
    case "$abs" in
      *docs/m1a/evidence* | *docs/m1b/evidence* | *docs/m2/evidence*)
        echo "拒绝执行：$abs 命中历史里程碑证据目录（docs/README 维护规则 8）。" >&2
        echo "  可执行做法：不指定输出目录（写临时目录）/ IRIS_EVIDENCE_OUT=<新目录> / 确需覆盖时 IRIS_EVIDENCE_FORCE=1" >&2
        return 2
        ;;
    esac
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
