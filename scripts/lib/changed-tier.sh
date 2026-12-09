#!/usr/bin/env bash
# 变更集 → 是否需要行为层（gates.sh --tier behavior）。
#
# 唯一来源：CI 的分层路由只读本脚本，workflow 里不另写一份 glob（docs/README 规则 1
# 「事实只定义一处」）。命中任一模式即 behavior=true；全部未命中则只跑 commit 层。
#
# 行为层相关 = 会改变**被编译或被测试的行为**的东西：内核与外壳源码、测试与语料、
# 依赖清单与锁文件、以及行为层自己依赖的脚本（导出依赖 / 黄金对拍 / 崩溃烟测 / gates 本身）。
# 其余（docs/**、*.md、scripts/check-*.sh 等）只影响机械检查 → commit 层足够。
#
# 用法：bash scripts/lib/changed-tier.sh [--base <ref>] [--self-test] [--help]
#   stdout：behavior=true|false（可直接 >> "$GITHUB_OUTPUT"）
#   stderr：命中的路径与判据说明（进 CI 日志，不进 GITHUB_OUTPUT）
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"

usage() {
  cat <<'EOF'
用法：bash scripts/lib/changed-tier.sh [--base <ref>] [--force] [--self-test] [--help]
  --base <ref>   比较基准（缺省回退 origin/main 的 merge-base；都不可用时保守判 true）
  --force        不看变更集，直接判 behavior=true（workflow_dispatch 手动强制跑行为层）
  --self-test    断言路径归类与 --force（不碰 git）
  --help         显示本帮助
stdout：behavior=true|false；stderr：命中明细
EOF
}

# 行为层相关路径模式（bash case 模式里 * 可跨 /，故 crates/** 等价于 crates/*）。
BEHAVIOR_PATTERNS=(
  'crates/**'
  'src/**'
  'src-tauri/**'
  'dogfood/**'
  'tests/**'
  'index.html'
  'vite.config.ts'
  'tsconfig.json'
  'eslint.config.js'
  'package.json'
  'pnpm-lock.yaml'
  'Cargo.toml'
  'Cargo.lock'
  'rust-toolchain.toml'
  'scripts/gates.sh'
  'scripts/lib/**'
  'scripts/accept-m3-export.sh'
  'scripts/export-pins.json'
  'scripts/fetch-export-deps.sh'
  'scripts/crash-write.sh'
  '.github/workflows/**'
)

needs_behavior() { # needs_behavior <路径> → 0 命中 / 1 未命中
  local p="$1" pat
  for pat in "${BEHAVIOR_PATTERNS[@]}"; do
    # shellcheck disable=SC2254 # 模式必须不引用才能当 glob
    case "$p" in
      $pat) return 0 ;;
    esac
  done
  return 1
}

resolve_base() { # resolve_base <ref> → stdout 基准 SHA；无法解析时 return 1
  local base="${1:-}"
  if [ -n "$base" ] && git -C "$ROOT" rev-parse --verify --quiet "${base}^{commit}" >/dev/null 2>&1; then
    printf '%s\n' "$base"
    return 0
  fi
  local mb
  mb="$(git -C "$ROOT" merge-base origin/main HEAD 2>/dev/null || true)"
  if [ -n "$mb" ]; then
    printf '%s\n' "$mb"
    return 0
  fi
  if git -C "$ROOT" rev-parse --verify --quiet 'HEAD~1^{commit}' >/dev/null 2>&1; then
    git -C "$ROOT" rev-parse 'HEAD~1'
    return 0
  fi
  return 1
}

self_test() {
  local fail=0
  expect() { # expect <路径> <true|false>
    local p="$1" want="$2" got
    if needs_behavior "$p"; then got=true; else got=false; fi
    if [ "$got" = "$want" ]; then
      echo "自检通过：${p} → behavior=${got}"
    else
      echo "自检失败：${p} 应为 behavior=${want}，实测 ${got}" >&2
      fail=1
    fi
  }

  # 行为层相关
  expect "crates/iris-core/src/index.rs" true
  expect "crates/iris-core/tests/dod_sample.rs" true
  expect "src/shell/FileTree.tsx" true
  expect "src/design/tokens.css" true
  expect "src-tauri/tauri.conf.json" true
  expect "dogfood/m1b/iris.yaml" true
  expect "tests/e2e/foo.spec.ts" true
  expect "Cargo.toml" true
  expect "Cargo.lock" true
  expect "package.json" true
  expect "pnpm-lock.yaml" true
  expect "index.html" true
  expect "vite.config.ts" true
  expect "tsconfig.json" true
  expect "eslint.config.js" true
  expect "rust-toolchain.toml" true
  expect "scripts/gates.sh" true
  expect "scripts/lib/changed-tier.sh" true
  expect "scripts/accept-m3-export.sh" true
  expect "scripts/export-pins.json" true
  expect "scripts/fetch-export-deps.sh" true
  expect "scripts/crash-write.sh" true
  expect ".github/workflows/ci.yml" true
  # 只影响机械检查
  expect "docs/spec.md" false
  expect "docs/m3e/acceptance.md" false
  expect "docs/design/README.md" false
  expect "AGENTS.md" false
  expect "README.md" false
  expect "scripts/check-version.sh" false
  expect "scripts/check-doc-sync.sh" false
  expect "scripts/check-design-consistency.sh" false
  expect "scripts/check-boundaries.sh" false
  expect "scripts/visual-regression/states.mjs" false

  if [ "$fail" -ne 0 ]; then
    echo "变更集路由自检失败" >&2
    return 1
  fi

  # --force 必须直接判 true 且不碰 git（手动触发时忽略变更集）。
  # 用绝对路径调用自己：BASH_SOURCE[0] 可能是相对路径，而本函数可能被从别的 CWD 调起。
  local forced self
  self="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"
  forced="$(bash "$self" --force 2>/dev/null || true)"
  if [ "$forced" = "behavior=true" ]; then
    echo "自检通过：--force → behavior=true"
  else
    echo "自检失败：--force 应输出 behavior=true，实测 ${forced:-<空>}" >&2
    return 1
  fi

  echo "变更集路由自检全部通过"
  return 0
}

BASE=""
FORCE=0
SELF_TEST=0
while [ $# -gt 0 ]; do
  case "$1" in
    --base)
      BASE="${2:-}"
      shift 2
      ;;
    --force)
      FORCE=1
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

if [ "$SELF_TEST" -eq 1 ]; then
  self_test
  exit $?
fi

if [ "$FORCE" -eq 1 ]; then
  echo "--force：忽略变更集，强制 behavior=true" >&2
  echo "behavior=true"
  exit 0
fi

BASE_SHA="$(resolve_base "$BASE")" || BASE_SHA=""
if [ -z "$BASE_SHA" ]; then
  # 保守：判不准就跑重的。静默跳过行为层比多跑一次危险得多。
  echo "无法解析比较基准（--base / origin/main / HEAD~1 都不可用）→ 保守判 behavior=true" >&2
  echo "behavior=true"
  exit 0
fi

CHANGED="$(git -C "$ROOT" diff --name-only "${BASE_SHA}...HEAD" 2>/dev/null || true)"
if [ -z "$CHANGED" ]; then
  echo "变更集为空（base=${BASE_SHA}）→ behavior=false" >&2
  echo "behavior=false"
  exit 0
fi

HITS=""
while IFS= read -r path; do
  [ -n "$path" ] || continue
  if needs_behavior "$path"; then
    HITS="${HITS}${path}
"
  fi
done <<EOF
$CHANGED
EOF

if [ -n "$HITS" ]; then
  echo "base=${BASE_SHA}；命中行为层路径：" >&2
  printf '%s' "$HITS" >&2
  echo "behavior=true"
else
  echo "base=${BASE_SHA}；变更集未触及行为层路径（$(printf '%s\n' "$CHANGED" | grep -c .) 个文件）→ behavior=false" >&2
  echo "behavior=false"
fi
