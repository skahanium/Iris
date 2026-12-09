#!/usr/bin/env bash
# 证据写入守卫门禁（docs/README 维护规则 8）：
#   规则 1：脚本不得把输出目录/重定向写死到历史里程碑证据目录
#           （docs/m1a|m1b|m2/evidence）——那些是已提交的历史证据，重跑会覆盖。
#   规则 2（v0.5.3 自查 D5）：脚本不得把输出目录写死到**某个具体版本**的当前里程碑
#           证据目录（docs/m3/evidence/vX.Y.Z）。必须按版本推导（lib 的
#           evidence_version_dir）。写死的后果：v0.5.1 期间 8 个脚本从 v0.5.0 改成
#           v0.5.1 后没再跟版本走；v0.5.2 的 S4 把 v0.5.1/gates.txt 入库后，这些脚本的
#           缺省路径就成了「指向已入库历史证据」——跑起来被守卫拒，而脚本自己的提示
#           还引导 --force 覆盖历史证据。**规则 1 抓不到这类**：它只拒 m1a|m1b|m2。
#   两条都必须走 scripts/lib/evidence-out.sh 的守卫（缺省临时目录；显式指向
#   历史/已入库目录时拒绝）。
#
# 用法：bash scripts/check-evidence-writes.sh [--self-test]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FAILED=0

# 命中条件：出现 docs/(m1a|m1b|m2)/evidence，且前一字符不是 `*`（守卫 case 模式）
# 与不是注释行。lib/evidence-out.sh 自身豁免（它就是守卫）。
scan() {
  local dir="$1"
  [ -d "$dir" ] || return 0
  while IFS= read -r f; do
    case "$f" in
      */lib/evidence-out.sh) continue ;;      # 守卫自身
      */check-evidence-writes.sh) continue ;; # 本门禁的自检夹具必然含该字面量
    esac
    # 注释剔除必须同时认 shell 的 `#`、JS/Rust 的 `//` 与块注释续行 `*`——扩到 .mjs /
    # .ts / .rs 后只认 `#` 会把注释里的历史路径引用误判为写死路径。
    local strip='^[0-9]+:[[:space:]]*(#|//|/\*|\*)'
    hits="$(grep -nE '(^|[^*])docs/(m1a|m1b|m2)/evidence' "$f" | grep -vE "$strip" || true)"
    if [ -n "$hits" ]; then
      echo "违规：$f 写死历史里程碑证据路径（改用 scripts/lib/evidence-out.sh）："
      echo "$hits" | sed 's/^/    /'
      FAILED=1
    fi
    # 规则 2（v0.10.1 泛化）：写死**任何里程碑**证据目录下的具体版本路径。
    # `v${ver}` / `v<版本>` 这类推导形态不含数字版本号，不会命中。
    # v0.10.1（debt B30）：证据根目录由 CURRENT_MILESTONE_DIR 推导，不再固定 docs/m3，
    # 故正则从 `docs/m3/` 泛化为 `docs/<milestone>/`。
    hits2="$(grep -nE 'docs/[a-z0-9]+/evidence/v[0-9]+\.[0-9]+\.[0-9]+' "$f" | grep -vE "$strip" || true)"
    if [ -n "$hits2" ]; then
      echo "违规：$f 写死具体版本的证据目录（改用 lib 的 evidence_version_dir 按版本推导）："
      echo "$hits2" | sed 's/^/    /'
      FAILED=1
    fi
  done < <(find "$dir" -type f \( -name '*.sh' -o -name '*.mjs' -o -name '*.ts' -o -name '*.tsx' -o -name '*.rs' \) | sort)
}

self_test() {
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  mkdir -p "$tmp/bad" "$tmp/bad2" "$tmp/good" "$tmp/guard"
  printf '%s\n' '#!/usr/bin/env bash' 'OUT="$ROOT/docs/m1a/evidence/v0.2.3"' >"$tmp/bad/a.sh"
  printf '%s\n' '#!/usr/bin/env bash' 'echo x >"$ROOT/docs/m2/evidence/v0.4.1/f.txt"' >"$tmp/bad/b.sh"
  printf '%s\n' '#!/usr/bin/env bash' '. "$ROOT/scripts/lib/evidence-out.sh"' 'OUT="$(evidence_out x)"' >"$tmp/good/c.sh"
  printf '%s\n' '#!/usr/bin/env bash' '# 注释里的 docs/m1a/evidence 不算' 'OUT="$(evidence_out x)"' >"$tmp/good/d.sh"
  # .mjs 侧：// 行注释与块注释续行都不算写死路径（扩到 .mjs 后的回归锁）
  printf '%s\n' '// 沿用 docs/m2/evidence/v0.4.0/browser-render-notes.md 的做法' 'export const x = 1;' >"$tmp/good/f.mjs"
  printf '%s\n' '/* 块注释：docs/m1b/evidence/v0.3.0' ' * 续行也算注释 */' 'export const y = 2;' >"$tmp/good/g.mjs"
  printf '%s\n' 'export const bad = "docs/m1a/evidence/v0.2.3";' >"$tmp/bad/h.mjs"
  printf '%s\n' '#!/usr/bin/env bash' 'case "$abs" in' '  *docs/m1a/evidence* | *docs/m1b/evidence*) exit 2 ;;' 'esac' >"$tmp/guard/e.sh"
  # 规则 2（v0.5.3 自查 D5）：写死具体版本的当前里程碑证据目录
  printf '%s\n' '#!/usr/bin/env bash' 'OUT="$ROOT/docs/m3/evidence/v0.5.1"' >"$tmp/bad2/i.sh"
  printf '%s\n' '#!/usr/bin/env bash' 'OUT="$ROOT/docs/m3/evidence/v0.5.1/visual-baseline"' >"$tmp/bad2/j.sh"
  # v0.10.1（debt B30）：里程碑证据根可推导，任何 docs/<milestone>/evidence/vX.Y.Z 都拦
  printf '%s\n' '#!/usr/bin/env bash' 'OUT="$ROOT/docs/m3f/evidence/v0.10.1"' >"$tmp/bad2/m.sh"
  printf '%s\n' 'export const out = "docs/m3f/evidence/v0.10.2/log.txt";' >"$tmp/bad2/n.ts"
  printf '%s\n' 'pub const OUT: &str = "docs/m3e/evidence/v0.9.0/gates.txt";' >"$tmp/bad2/o.rs"
  printf '%s\n' '#!/usr/bin/env bash' '. "$ROOT/scripts/lib/evidence-out.sh"' 'OUT="$(evidence_version_dir)"' >"$tmp/good/k.sh"
  printf '%s\n' '#!/usr/bin/env bash' '# 注释里的 docs/m3/evidence/v0.5.0 不算写死' 'OUT="$(evidence_version_dir)"' >"$tmp/good/l.sh"
  printf '%s\n' '//! 历史证据见 docs/m2/evidence/v0.4.1/（Rust 文档注释，不算写死）' 'pub fn f() {}' >"$tmp/good/p.rs"
  printf '%s\n' '// 历史证据见 docs/m3/evidence/v0.9.1/gates.txt（TS 行注释，不算写死）' 'export const a = 1;' >"$tmp/good/q.ts"

  FAILED=0
  scan "$tmp/bad" >/dev/null 2>&1 || true
  if [ "$FAILED" -eq 1 ]; then
    echo "自检通过：写死历史证据路径被拦截（含 .mjs）"
  else
    echo "自检失败：写死历史证据路径未被拦截" >&2
    exit 1
  fi

  FAILED=0
  scan "$tmp/bad2" >/dev/null 2>&1 || true
  if [ "$FAILED" -eq 1 ]; then
    echo "自检通过：规则 2 写死具体版本的 m3 证据目录被拦截"
  else
    echo "自检失败：规则 2 写死具体版本的 m3 证据目录未被拦截" >&2
    exit 1
  fi

  FAILED=0
  scan "$tmp/good" >/dev/null 2>&1 || true
  scan "$tmp/guard" >/dev/null 2>&1 || true
  if [ "$FAILED" -eq 0 ]; then
    echo "自检通过：守卫形态、版本推导与注释放行"
  else
    echo "自检失败：守卫形态、版本推导或注释被误拦" >&2
    exit 1
  fi
  trap - EXIT
  echo "证据写入门禁自检全部通过"
}

if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  # v0.10.1（debt C27）：扫描面从 scripts/ 扩到 src/ / crates/ / src-tauri/ / .github/——
  # 只有 .sh/.mjs 时，一次「顺手把证据目录写进 TS 常量」的改动不会被发现。
  scan "$ROOT/scripts"
  scan "$ROOT/src"
  scan "$ROOT/crates"
  scan "$ROOT/src-tauri"
  scan "$ROOT/.github"
  if [ "$FAILED" -eq 0 ]; then
    echo "证据写入检查通过（无脚本写死历史里程碑证据目录，也无写死具体版本的里程碑证据目录；扫描面含 src / crates / src-tauri / .github）"
  else
    echo "证据写入检查失败" >&2
    exit 1
  fi
fi
