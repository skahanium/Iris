#!/usr/bin/env bash
# 证据写入守卫门禁（docs/README 维护规则 8）：
#   脚本不得把输出目录/重定向写死到历史里程碑证据目录（docs/m1a|m1b|m2/evidence）——
#   那些是已提交的历史证据，重跑会覆盖。必须走 scripts/lib/evidence-out.sh 的守卫
#   （缺省临时目录；显式指向历史/已入库目录时拒绝）。
# 当前里程碑（docs/m3/evidence）不在禁止之列：本阶段证据就是要落在那里。
#
# 用法：bash scripts/check-evidence-writes.sh [--self-test]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FAILED=0

# 命中条件：出现 docs/(m1a|m1b|m2)/evidence，且前一字符不是 `*`（守卫 case 模式）
# 与不是注释行。lib/evidence-out.sh 自身豁免（它就是守卫）。
scan() {
  local dir="$1"
  while IFS= read -r f; do
    case "$f" in
      */lib/evidence-out.sh) continue ;;      # 守卫自身
      */check-evidence-writes.sh) continue ;; # 本门禁的自检夹具必然含该字面量
    esac
    hits="$(grep -nE '(^|[^*])docs/(m1a|m1b|m2)/evidence' "$f" | grep -vE '^[0-9]+:[[:space:]]*#' || true)"
    if [ -n "$hits" ]; then
      echo "违规：$f 写死历史里程碑证据路径（改用 scripts/lib/evidence-out.sh）："
      echo "$hits" | sed 's/^/    /'
      FAILED=1
    fi
  done < <(find "$dir" -type f \( -name '*.sh' -o -name '*.mjs' \) | sort)
}

self_test() {
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  mkdir -p "$tmp/bad" "$tmp/good" "$tmp/guard"
  printf '%s\n' '#!/usr/bin/env bash' 'OUT="$ROOT/docs/m1a/evidence/v0.2.3"' >"$tmp/bad/a.sh"
  printf '%s\n' '#!/usr/bin/env bash' 'echo x >"$ROOT/docs/m2/evidence/v0.4.1/f.txt"' >"$tmp/bad/b.sh"
  printf '%s\n' '#!/usr/bin/env bash' '. "$ROOT/scripts/lib/evidence-out.sh"' 'OUT="$(evidence_out x)"' >"$tmp/good/c.sh"
  printf '%s\n' '#!/usr/bin/env bash' '# 注释里的 docs/m1a/evidence 不算' 'OUT="$(evidence_out x)"' >"$tmp/good/d.sh"
  printf '%s\n' '#!/usr/bin/env bash' 'case "$abs" in' '  *docs/m1a/evidence* | *docs/m1b/evidence*) exit 2 ;;' 'esac' >"$tmp/guard/e.sh"

  FAILED=0
  scan "$tmp/bad" >/dev/null 2>&1 || true
  if [ "$FAILED" -eq 1 ]; then
    echo "自检通过：写死历史证据路径被拦截"
  else
    echo "自检失败：写死历史证据路径未被拦截" >&2
    exit 1
  fi

  FAILED=0
  scan "$tmp/good" >/dev/null 2>&1 || true
  scan "$tmp/guard" >/dev/null 2>&1 || true
  if [ "$FAILED" -eq 0 ]; then
    echo "自检通过：守卫形态与注释放行"
  else
    echo "自检失败：守卫形态或注释被误拦" >&2
    exit 1
  fi
  trap - EXIT
  echo "证据写入门禁自检全部通过"
}

if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  scan "$ROOT/scripts"
  if [ "$FAILED" -eq 0 ]; then
    echo "证据写入检查通过（无脚本写死历史里程碑证据目录）"
  else
    echo "证据写入检查失败" >&2
    exit 1
  fi
fi
