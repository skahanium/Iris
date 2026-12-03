#!/usr/bin/env bash
# 文档同步门禁（v0.4.1）。
#
# v0.4.0 收口时 README.md / docs/README.md / docs/platforms.md 三份入口文档
# 自 S0 起从未同步（仍写 spec v0.26、「M2 S0 待评审确认」），而验收矩阵 S6-5
# 「文档同步」标 PASS。本脚本把「入口文档必须与 spec/阶段状态一致」变成门禁：
#
# 1. spec.md 头部版本号必须出现在 docs/README.md 与根 README.md 中
# 2. 入口文档不得停留在已完成的里程碑状态（"待评审确认" / "规划完成" 等）
# 3. docs/m2/results.md 必须有「合入与 tag」章节（曾有三处指向不存在的 §4）
# 4. 归档文档必须带归档 banner（docs/README.md 维护规则 8）
#
# 用法：bash scripts/check-doc-sync.sh [--self-test]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FAILED=0

fail() {
  echo "文档同步检查失败：$1" >&2
  FAILED=1
}

check() {
  local root="$1"
  local spec="$root/docs/spec.md"
  [ -f "$spec" ] || { echo "缺少 $spec" >&2; return 1; }

  local spec_version
  spec_version="$(sed -n '3s/^> *\(v[0-9.]*\).*/\1/p' "$spec")"
  [ -n "$spec_version" ] || { echo "无法从 spec.md 第 3 行解析版本号" >&2; return 1; }

  # 1) spec 版本号必须出现在两份入口文档里
  for entry in "$root/docs/README.md" "$root/README.md"; do
    [ -f "$entry" ] || continue
    if ! grep -qF "$spec_version" "$entry"; then
      fail "$entry 未提及 spec 版本 ${spec_version}（spec.md 头部为 ${spec_version}）"
    fi
  done

  # 2) 入口文档不得停留在已完成里程碑的中间状态
  for entry in "$root/README.md" "$root/docs/README.md" "$root/docs/platforms.md"; do
    [ -f "$entry" ] || continue
    if grep -nE 'S0 交付完成，待评审确认|规划完成，待分步施工文档评审' "$entry" >/dev/null; then
      fail "$entry 仍写着已过期的阶段状态：$(grep -nE 'S0 交付完成，待评审确认|规划完成，待分步施工文档评审' "$entry" | head -1)"
    fi
  done

  # 3) results.md 必须有合入与 tag 章节
  if [ -f "$root/docs/m2/results.md" ] && ! grep -q '^## 5\. 合入与 tag' "$root/docs/m2/results.md"; then
    fail "docs/m2/results.md 缺少「## 5. 合入与 tag」章节"
  fi

  # 4) 归档文档必须带归档 banner（规则 8）
  for dir in "$root/docs/m1a/archive" "$root/docs/m1b/archive" "$root/docs/m2/archive"; do
    [ -d "$dir" ] || continue
    while IFS= read -r f; do
      [ -z "$f" ] && continue
      if ! grep -q '归档说明' "$f"; then
        fail "$f 缺少归档 banner（docs/README.md 维护规则 8）"
      fi
    done < <(find "$dir" -maxdepth 1 -type f -name '*.md' | sort)
  done

  if [ "$FAILED" -eq 0 ]; then
    echo "文档同步检查通过（spec ${spec_version}）"
  fi
  return "$FAILED"
}

self_test() {
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  mkdir -p "$tmp/docs/m2/archive" "$tmp/docs/m1a/archive" "$tmp/docs/m1b/archive"
  # 与真实 spec.md 同构：第 1 行标题、第 2 行空行、第 3 行版本行
  printf '# 设计规约\n\n> v9.99 · 2026-12-04 · 状态：冻结\n' >"$tmp/docs/spec.md"
  printf '# docs\n\n| [spec.md](spec.md) | 契约（v9.99） |\n' >"$tmp/docs/README.md"
  printf '# root\n\n- spec v9.99\n' >"$tmp/README.md"
  printf '# platforms\n\n> 交付状态：v0.4.0 已合入\n' >"$tmp/docs/platforms.md"
  printf '# results\n\n## 5. 合入与 tag\n' >"$tmp/docs/m2/results.md"
  printf '# a\n\n> **归档说明（v0.4.0）**：历史记录\n' >"$tmp/docs/m2/archive/a.md"
  printf '# b\n\n> **归档说明（v0.2.1）**：历史记录\n' >"$tmp/docs/m1a/archive/b.md"
  printf '# c\n\n> **归档说明（v0.3.1）**：历史记录\n' >"$tmp/docs/m1b/archive/c.md"

  if check "$tmp" >/dev/null 2>&1; then
    echo "自检通过：一致状态放行"
  else
    echo "自检失败：一致状态被拦截" >&2
    exit 1
  fi

  printf '# docs\n\n| [spec.md](spec.md) | 契约（v0.26） |\n' >"$tmp/docs/README.md"
  if check "$tmp" >/dev/null 2>&1; then
    echo "自检失败：spec 版本号过期被放行" >&2
    exit 1
  else
    echo "自检通过：spec 版本号过期被拦截"
  fi
  trap - EXIT
  echo "文档同步脚本自检全部通过"
}

if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  check "$ROOT"
fi
