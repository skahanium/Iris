#!/usr/bin/env bash
# 版本一致性门禁：根 Cargo workspace、package.json、Tauri 配置、AGENTS.md、Cargo.lock
# 必须同版本（lock 缺失或版本漂移会让 `cargo --locked` 直接拒绝）。
#
# 期望版本来源（缺一不可，否则只校验「四处互等」、不校验「等于目标版本」）：
#   1. 显式参数：bash scripts/check-version.sh 0.5.0
#   2. 版本分支名：vX.Y.Z（--from-branch 或省略参数时自动推导；
#      CI 下 PR 的 HEAD 是 detached merge commit，故另看 GITHUB_HEAD_REF / GITHUB_REF_NAME）
#   3. 非版本分支（main / detached / tag）回退到 Cargo 版本
# 用法：bash scripts/check-version.sh [期望版本 | --from-branch | --help]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

usage() {
  cat <<'EOF'
用法：bash scripts/check-version.sh [期望版本 | --from-branch | --print-expected | --self-test | --help]
  期望版本        显式指定（例：0.5.0）
  --from-branch   从版本分支名 vX.Y.Z 推导；非版本分支回退到 Cargo 版本（缺省行为）
  --print-expected 只输出推导出的期望版本（不校验；供 gates.sh 决定证据目录）
  --self-test     在临时假仓库上验证「拦截坏状态」能力
  --help          显示本帮助
校验对象：Cargo.toml [workspace.package].version、package.json、src-tauri/tauri.conf.json、
          AGENTS.md「当前版本」行
EOF
}

self_test() {
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  local self="$ROOT/scripts/check-version.sh"

  make_repo() { # make_repo <目录> <cargo> <node> <tauri> <agents>
    mkdir -p "$1/scripts" "$1/src-tauri"
    printf '[workspace.package]\nversion = "%s"\n' "$2" >"$1/Cargo.toml"
    printf '{"name":"iris","version":"%s"}\n' "$3" >"$1/package.json"
    printf '{"productName":"Iris","version":"%s"}\n' "$4" >"$1/src-tauri/tauri.conf.json"
    printf '# AGENTS\n\n- 当前版本：**%s**。版本号唯一来源为根 `Cargo.toml`\n' "$5" >"$1/AGENTS.md"
    # Cargo.lock 默认与 cargo 版本一致；漂移用例另行改写
    printf '[[package]]\nname = "iris-core"\nversion = "%s"\n' "$2" >"$1/Cargo.lock"
    cp "$self" "$1/scripts/check-version.sh"
  }

  expect() { # expect <说明> <期望: pass|fail> <目录> [参数...]
    local label="$1" want="$2" dir="$3"
    shift 3
    if (cd "$dir" && bash "$dir/scripts/check-version.sh" "$@" >/dev/null 2>&1); then
      local got=pass
    else
      local got=fail
    fi
    if [ "$got" = "$want" ]; then
      echo "自检通过：${label}（${got}）"
    else
      echo "自检失败：${label}（期望 ${want}，实际 ${got}）" >&2
      exit 1
    fi
  }

  # 1) 五处一致 + 显式期望版本 → 放行
  make_repo "$tmp/ok" 0.5.0 0.5.0 0.5.0 0.5.0
  expect "五处一致 + 显式期望版本" pass "$tmp/ok" 0.5.0
  # 2) 非版本分支回退 Cargo 版本 → 放行（不再退化为「只校验互等」）
  expect "非版本分支回退 Cargo" pass "$tmp/ok"
  IRIS_BRANCH=main expect "main 分支回退 Cargo" pass "$tmp/ok"
  # 3) 版本分支推导出的期望版本与配置不符 → 拦截
  IRIS_BRANCH=v1.2.3 expect "版本分支 v1.2.3 与配置不符" fail "$tmp/ok"
  # 4) 显式期望版本不符 → 拦截
  expect "显式期望版本不符" fail "$tmp/ok" 0.4.9
  # 5) AGENTS.md 版本漂移 → 拦截（M3 实施记录声称校验过，实际未覆盖）
  make_repo "$tmp/agents" 0.5.0 0.5.0 0.5.0 0.4.9
  expect "AGENTS.md 当前版本漂移" fail "$tmp/agents" 0.5.0
  # 6) AGENTS.md 缺「当前版本」行 → 拦截
  mkdir -p "$tmp/noagents/scripts" "$tmp/noagents/src-tauri"
  printf '[workspace.package]\nversion = "0.5.0"\n' >"$tmp/noagents/Cargo.toml"
  printf '{"name":"iris","version":"0.5.0"}\n' >"$tmp/noagents/package.json"
  printf '{"productName":"Iris","version":"0.5.0"}\n' >"$tmp/noagents/src-tauri/tauri.conf.json"
  printf '# AGENTS\n\n- 版本号唯一来源为根 `Cargo.toml`\n' >"$tmp/noagents/AGENTS.md"
  printf '[[package]]\nname = "iris-core"\nversion = "0.5.0"\n' >"$tmp/noagents/Cargo.lock"
  cp "$self" "$tmp/noagents/scripts/check-version.sh"
  expect "AGENTS.md 缺当前版本行" fail "$tmp/noagents" 0.5.0
  # 7) Cargo.lock 版本漂移 → 拦截（v0.5.1 收口自查：S0 升了 Cargo.toml 漏了 lock，
  #    首轮 gates 的 cargo clippy / cargo test 直接 FAIL——本脚本此前不校验 lock）
  make_repo "$tmp/lock" 0.5.0 0.5.0 0.5.0 0.5.0
  printf '[[package]]\nname = "iris-core"\nversion = "0.4.9"\n' >"$tmp/lock/Cargo.lock"
  expect "Cargo.lock 版本漂移" fail "$tmp/lock" 0.5.0
  # 8) Cargo.lock 缺失 iris-core → 拦截
  make_repo "$tmp/nolock" 0.5.0 0.5.0 0.5.0 0.5.0
  printf '[[package]]\nname = "serde"\nversion = "1.0.0"\n' >"$tmp/nolock/Cargo.lock"
  expect "Cargo.lock 缺 iris-core" fail "$tmp/nolock" 0.5.0

  trap - EXIT
  rm -rf "$tmp"
  echo "版本一致性脚本自检全部通过"
}

CARGO_VERSION="$(awk '
  /^\[workspace\.package\]/ { in_section = 1; next }
  /^\[/ { in_section = 0 }
  in_section && /^version[[:space:]]*=/ {
    gsub(/["[:space:]]/, "", $0);
    sub(/^version=/, "", $0);
    print;
    exit
  }
' "$ROOT/Cargo.toml")"
NODE_VERSION="$(node -e "process.stdout.write(require('$ROOT/package.json').version)")"
TAURI_VERSION="$(node -e "process.stdout.write(require('$ROOT/src-tauri/tauri.conf.json').version)")"
# AGENTS.md 版本纪律一节写着「当前版本：**X.Y.Z**」，与三处配置同属必须同步的版本号。
AGENTS_VERSION="$(sed -n 's/.*当前版本：\*\*\([0-9][0-9.]*\)\*\*.*/\1/p' "$ROOT/AGENTS.md" 2>/dev/null | head -1)"
# Cargo.lock 里 workspace 成员的版本也必须同步：`cargo --locked` 会拒绝版本不一致的
# lock，而此前本脚本只校验四处配置、**不含 lock**——v0.5.1 收口自查实测：S0 升了
# Cargo.toml 但漏了 lock，首轮 gates 的 cargo clippy / cargo test 直接 FAIL（exit 101）。
# 校验面必须与 `cargo --locked` 一致，否则「门禁全绿」与「cargo 能跑」会脱节。
LOCK_VERSION="$(awk '
  /^name = "iris-core"$/ { found = 1; next }
  found && /^version = / {
    gsub(/["[:space:]]/, "", $0);
    sub(/^version=/, "", $0);
    print;
    exit
  }
' "$ROOT/Cargo.lock" 2>/dev/null)"

# 从版本分支名推导期望版本；非版本分支返回 1。
# IRIS_BRANCH 显式给出时以它为准（不再看 CI 变量与本地 git），便于 CI 与自检定向。
derive_from_branch() {
  local ref
  local -a candidates
  if [ -n "${IRIS_BRANCH:-}" ]; then
    candidates=("$IRIS_BRANCH")
  else
    candidates=(
      "${GITHUB_HEAD_REF:-}"
      "$(if [ "${GITHUB_REF_TYPE:-branch}" != "tag" ]; then printf '%s' "${GITHUB_REF_NAME:-}"; fi)"
      "$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || true)"
    )
  fi
  for ref in "${candidates[@]}"; do
    [ -n "$ref" ] || continue
    if printf '%s' "$ref" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$'; then
      printf '%s' "${ref#v}"
      return 0
    fi
  done
  return 1
}

case "${1:-}" in
  -h | --help)
    usage
    exit 0
    ;;
  --self-test)
    self_test
    exit 0
    ;;
  --print-expected)
    # 只推导期望版本（供 gates.sh 决定证据目录），不读 node、不做校验。
    if DERIVED="$(derive_from_branch)"; then
      printf '%s\n' "$DERIVED"
    else
      printf '%s\n' "$CARGO_VERSION"
    fi
    exit 0
    ;;
  "" | --from-branch)
    if DERIVED="$(derive_from_branch)"; then
      EXPECTED="$DERIVED"
      SOURCE="branch v$DERIVED"
    else
      EXPECTED="$CARGO_VERSION"
      SOURCE="cargo（非版本分支，回退）"
    fi
    ;;
  *)
    EXPECTED="$1"
    SOURCE="参数"
    ;;
esac

if [ -z "$CARGO_VERSION" ]; then
  echo "版本检查失败：Cargo.toml 未找到 workspace.package.version" >&2
  exit 1
fi
if [ -z "$AGENTS_VERSION" ]; then
  echo "版本检查失败：AGENTS.md 未找到「当前版本：**X.Y.Z**」行" >&2
  exit 1
fi
if [ -z "$LOCK_VERSION" ]; then
  echo "版本检查失败：Cargo.lock 未找到 iris-core 的 version（lock 缺失或格式异常）" >&2
  exit 1
fi
if [ "$CARGO_VERSION" != "$EXPECTED" ] || [ "$NODE_VERSION" != "$EXPECTED" ] ||
  [ "$TAURI_VERSION" != "$EXPECTED" ] || [ "$AGENTS_VERSION" != "$EXPECTED" ] ||
  [ "$LOCK_VERSION" != "$EXPECTED" ]; then
  echo "版本检查失败：expected=${EXPECTED}（来源：${SOURCE}） cargo=${CARGO_VERSION} package.json=${NODE_VERSION} tauri=${TAURI_VERSION} agents=${AGENTS_VERSION} lock=${LOCK_VERSION}" >&2
  exit 1
fi
echo "版本一致：${EXPECTED}（期望来源：${SOURCE}；cargo/package.json/tauri.conf.json/AGENTS.md/Cargo.lock 五处同步）"
