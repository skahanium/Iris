#!/usr/bin/env bash
# 版本一致性门禁：根 Cargo workspace、package.json、Tauri 配置、AGENTS.md、Cargo.lock
# 必须同版本（lock 缺失或版本漂移会让 `cargo --locked` 直接拒绝）。
#
# 期望版本来源（缺一不可，否则只校验「五处互等」、不校验「等于目标版本」）：
#   1. 显式参数：bash scripts/check-version.sh 0.5.0
#   2. 版本分支名：**branch-vX.Y.Z**（--from-branch 或省略参数时自动推导；
#      CI 下 PR 的 HEAD 是 detached merge commit，故另看 GITHUB_HEAD_REF / GITHUB_REF_NAME）
#   3. 非版本分支（main / detached / tag）回退到 Cargo 版本
#
# v0.9.1：分支名加 `branch-` 前缀。裸 `vX.Y.Z` 与同名 tag 会让**所有**裸引用产生
# `refname is ambiguous`（v0.4.0 起靠「打完 tag 删分支」绕开；v0.9.0 发布时删 v0.6.2
# 仍实测报 `dst refspec v0.6.2 matches more than one`）。前缀从结构上消除歧义，
# 故旧式裸名现在**硬失败**，不再静默回退到 Cargo（那会让规则形同虚设）。
# 用法：bash scripts/check-version.sh [期望版本 | --from-branch | --help]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

usage() {
  cat <<'EOF'
用法：bash scripts/check-version.sh [期望版本 | --from-branch | --print-expected | --self-test | --help]
  期望版本        显式指定（例：0.5.0）
  --from-branch   从版本分支名 branch-vX.Y.Z 推导；非版本分支回退到 Cargo 版本（缺省行为）；
                  旧式裸名 vX.Y.Z（与 tag 同名 → refname is ambiguous）**直接失败**
  --print-expected 只输出推导出的期望版本（不校验；供 gates.sh 决定证据目录）
  --self-test     在临时假仓库上验证「拦截坏状态」能力
  --help          显示本帮助
校验对象：Cargo.toml [workspace.package].version、package.json、src-tauri/tauri.conf.json、
          AGENTS.md「当前版本」行、Cargo.lock（全部 workspace 成员：iris-core / iris-app）
EOF
}

self_test() {
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  local self="$ROOT/scripts/check-version.sh"

  # 自检必须与运行环境隔离：derive_from_branch 会读 GITHUB_HEAD_REF / GITHUB_REF_NAME，
  # 而 CI 上它们是 branch-vX.Y.Z。v0.9.1 之前这里没隔离，于是「非版本分支回退 Cargo」
  # 用例在版本分支的 CI 上推导出 0.9.1（临时假仓库是 0.5.0）→ 自检失败 → **任何版本分支
  # 的推送都在第 8 步变红**，后面的 20 步（含 gates.sh 全量、视觉回归、黄金对拍）一次都
  # 没跑过。用例 3d–3f 显式覆盖 CI 变量路径，不再依赖继承；3g 是本隔离的回归护栏。
  unset GITHUB_HEAD_REF GITHUB_REF_NAME GITHUB_REF_TYPE

  make_repo() { # make_repo <目录> <cargo> <node> <tauri> <agents>
    mkdir -p "$1/scripts" "$1/src-tauri"
    printf '[workspace.package]\nversion = "%s"\n' "$2" >"$1/Cargo.toml"
    printf '{"name":"iris","version":"%s"}\n' "$3" >"$1/package.json"
    printf '{"productName":"Iris","version":"%s"}\n' "$4" >"$1/src-tauri/tauri.conf.json"
    printf '# AGENTS\n\n- 当前版本：**%s**。版本号唯一来源为根 `Cargo.toml`\n' "$5" >"$1/AGENTS.md"
    # Cargo.lock 默认与 cargo 版本一致（workspace 两个成员都走 version.workspace = true）；
    # 漂移用例另行改写
    printf '[[package]]\nname = "iris-app"\nversion = "%s"\n\n[[package]]\nname = "iris-core"\nversion = "%s"\n' \
      "$2" "$2" >"$1/Cargo.lock"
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
  IRIS_BRANCH=branch-v1.2.3 expect "版本分支 branch-v1.2.3 与配置不符" fail "$tmp/ok"
  # 3b) 新式分支名推导正确 → 放行
  make_repo "$tmp/br" 1.2.3 1.2.3 1.2.3 1.2.3
  IRIS_BRANCH=branch-v1.2.3 expect "版本分支 branch-v1.2.3 与配置一致" pass "$tmp/br"
  # 3c) 旧式裸名 vX.Y.Z（与 tag 同名 → refname is ambiguous）→ 硬失败，**不得**回退 Cargo
  IRIS_BRANCH=v1.2.3 expect "旧式裸分支名 v1.2.3 硬失败（不回退 Cargo）" fail "$tmp/br"
  # 3d) CI push 事件：GITHUB_REF_NAME=branch-v1.2.3 → 推导并放行（v0.9.1）
  GITHUB_REF_NAME=branch-v1.2.3 expect "CI GITHUB_REF_NAME=branch-v1.2.3 推导" pass "$tmp/br"
  # 3e) CI PR 事件：HEAD 是 detached merge commit，看 GITHUB_HEAD_REF（v0.9.1）
  GITHUB_HEAD_REF=branch-v1.2.3 expect "CI GITHUB_HEAD_REF=branch-v1.2.3 推导" pass "$tmp/br"
  # 3f) CI tag 事件：GITHUB_REF_TYPE=tag 时不看 GITHUB_REF_NAME（tag 名不是分支名）（v0.9.1）
  GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v1.2.3 expect "CI tag 事件回退 Cargo（不推导裸名）" pass "$tmp/br"
  # 3g) 回归护栏：在「CI 环境变量指向别的版本分支」下自检仍必须通过。
  # 内层跳过本用例（IRIS_SELFTEST_INNER=1）避免递归；若有人删掉上面的 unset，
  # 内层的「非版本分支回退 Cargo」会期望 0.9.9 而假仓库是 0.5.0 → 本用例转红。
  if [ "${IRIS_SELFTEST_INNER:-0}" != "1" ]; then
    if (
      cd "$tmp" &&
        IRIS_SELFTEST_INNER=1 GITHUB_REF_NAME=branch-v9.9.9 GITHUB_HEAD_REF=branch-v9.9.9 \
          bash "$self" --self-test >/dev/null 2>&1
    ); then
      echo "自检通过：CI 环境变量污染下自检仍通过（回归）"
    else
      echo "自检失败：CI 环境变量污染下自检仍失败（v0.9.1 回归护栏）" >&2
      exit 1
    fi
  fi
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
  printf '[[package]]\nname = "iris-app"\nversion = "0.5.0"\n\n[[package]]\nname = "iris-core"\nversion = "0.5.0"\n' >"$tmp/noagents/Cargo.lock"
  cp "$self" "$tmp/noagents/scripts/check-version.sh"
  expect "AGENTS.md 缺当前版本行" fail "$tmp/noagents" 0.5.0
  # 7) Cargo.lock 版本漂移 → 拦截（v0.5.1 收口自查：S0 升了 Cargo.toml 漏了 lock，
  #    首轮 gates 的 cargo clippy / cargo test 直接 FAIL——本脚本此前不校验 lock）
  make_repo "$tmp/lock" 0.5.0 0.5.0 0.5.0 0.5.0
  printf '[[package]]\nname = "iris-app"\nversion = "0.5.0"\n\n[[package]]\nname = "iris-core"\nversion = "0.4.9"\n' >"$tmp/lock/Cargo.lock"
  expect "Cargo.lock iris-core 版本漂移" fail "$tmp/lock" 0.5.0
  # 8) Cargo.lock 缺失 iris-core → 拦截
  make_repo "$tmp/nolock" 0.5.0 0.5.0 0.5.0 0.5.0
  printf '[[package]]\nname = "serde"\nversion = "1.0.0"\n' >"$tmp/nolock/Cargo.lock"
  expect "Cargo.lock 缺 iris-core" fail "$tmp/nolock" 0.5.0
  # 9) Cargo.lock 的 iris-app 漂移 → 拦截（v0.5.2：只校验 iris-core 时这类坏状态会放行，
  #    而 `cargo --locked` 照样 FAIL——lock 校验必须覆盖全部 workspace 成员）
  make_repo "$tmp/lockapp" 0.5.0 0.5.0 0.5.0 0.5.0
  printf '[[package]]\nname = "iris-app"\nversion = "0.4.9"\n\n[[package]]\nname = "iris-core"\nversion = "0.5.0"\n' >"$tmp/lockapp/Cargo.lock"
  expect "Cargo.lock iris-app 版本漂移" fail "$tmp/lockapp" 0.5.0
  # 10) Cargo.lock 缺 iris-app（只留 iris-core）→ 拦截
  make_repo "$tmp/nolockapp" 0.5.0 0.5.0 0.5.0 0.5.0
  printf '[[package]]\nname = "iris-core"\nversion = "0.5.0"\n' >"$tmp/nolockapp/Cargo.lock"
  expect "Cargo.lock 缺 iris-app" fail "$tmp/nolockapp" 0.5.0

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
# node 在 Windows 上解析不了 MSYS 路径（`/d/iris` 会被当成 `D:\d\iris`）；有 cygpath 时
# 转混合模式（`C:/iris`：盘符 + 正斜杠），否则（macOS / Linux）原样使用。
NODE_ROOT="$(cygpath -m "$ROOT" 2>/dev/null || printf '%s' "$ROOT")"
NODE_VERSION="$(node -e "process.stdout.write(require('$NODE_ROOT/package.json').version)")"
TAURI_VERSION="$(node -e "process.stdout.write(require('$NODE_ROOT/src-tauri/tauri.conf.json').version)")"
# AGENTS.md 版本纪律一节写着「当前版本：**X.Y.Z**」，与三处配置同属必须同步的版本号。
AGENTS_VERSION="$(sed -n 's/.*当前版本：\*\*\([0-9][0-9.]*\)\*\*.*/\1/p' "$ROOT/AGENTS.md" 2>/dev/null | head -1)"
# Cargo.lock 里 workspace 成员的版本也必须同步：`cargo --locked` 会拒绝版本不一致的
# lock，而此前本脚本只校验四处配置、**不含 lock**——v0.5.1 收口自查实测：S0 升了
# Cargo.toml 但漏了 lock，首轮 gates 的 cargo clippy / cargo test 直接 FAIL（exit 101）。
# 校验面必须与 `cargo --locked` 一致，否则「门禁全绿」与「cargo 能跑」会脱节。
#
# v0.5.2 补：workspace 有**两个**成员（`iris-core` / `iris-app`）都走
# `version.workspace = true`，只校验 `iris-core` 会让「`iris-app` 漏升」这类坏状态照样
# 放行——`cargo --locked` 照样 FAIL。lock 校验必须覆盖全部成员，故改为逐个抽取。
lock_version_of() { # lock_version_of <包名>
  awk -v pkg="$1" '
    $0 == "name = \"" pkg "\"" { found = 1; next }
    found && /^version = / {
      gsub(/["[:space:]]/, "", $0);
      sub(/^version=/, "", $0);
      print;
      exit
    }
  ' "$ROOT/Cargo.lock" 2>/dev/null
}
LOCK_MEMBERS=(iris-core iris-app)
LOCK_SUMMARY=""
for member in "${LOCK_MEMBERS[@]}"; do
  member_version="$(lock_version_of "$member")"
  LOCK_SUMMARY="${LOCK_SUMMARY} ${member}=${member_version:-<缺失>}"
done
LOCK_VERSION="$(lock_version_of iris-core)"

# 从版本分支名推导期望版本。返回码：
#   0  命中 branch-vX.Y.Z → 输出 X.Y.Z
#   1  非版本分支（main / detached / tag / 其它主题名）
#   2  命中**旧式裸名** vX.Y.Z —— 与同名 tag 冲突，必须硬失败（v0.9.1 起）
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
    if printf '%s' "$ref" | grep -Eq '^branch-v[0-9]+\.[0-9]+\.[0-9]+$'; then
      printf '%s' "${ref#branch-v}"
      return 0
    fi
    if printf '%s' "$ref" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$'; then
      printf '%s' "$ref"
      return 2
    fi
  done
  return 1
}

ambiguous_branch_error() {
  cat >&2 <<EOF
版本检查失败：分支名 "$1" 是旧式裸版本名，与同名 tag 冲突——
所有裸 vX.Y.Z 引用都会报 "refname is ambiguous"（v0.9.0 发布时删 v0.6.2 实测
"dst refspec v0.6.2 matches more than one"）。
请把分支改名为 branch-$1：
    git branch -m $1 branch-$1
EOF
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
    DERIVED="$(derive_from_branch)" && RC=0 || RC=$?
    if [ "$RC" = 0 ]; then
      printf '%s\n' "$DERIVED"
    elif [ "$RC" = 2 ]; then
      ambiguous_branch_error "$DERIVED"
      exit 1
    else
      printf '%s\n' "$CARGO_VERSION"
    fi
    exit 0
    ;;
  "" | --from-branch)
    DERIVED="$(derive_from_branch)" && RC=0 || RC=$?
    if [ "$RC" = 0 ]; then
      EXPECTED="$DERIVED"
      SOURCE="branch branch-v$DERIVED"
    elif [ "$RC" = 2 ]; then
      ambiguous_branch_error "$DERIVED"
      exit 1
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
# lock 逐成员校验：任一 workspace 成员缺失或漂移都拦下（与 `cargo --locked` 的判定面一致）。
LOCK_BAD=""
for member in "${LOCK_MEMBERS[@]}"; do
  member_version="$(lock_version_of "$member")"
  if [ -z "$member_version" ]; then
    LOCK_BAD="${LOCK_BAD} ${member}=<缺失>"
  elif [ "$member_version" != "$EXPECTED" ]; then
    LOCK_BAD="${LOCK_BAD} ${member}=${member_version}"
  fi
done
if [ -n "$LOCK_BAD" ]; then
  echo "版本检查失败：Cargo.lock 成员与 expected=${EXPECTED}（来源：${SOURCE}）不符或缺失：${LOCK_BAD# }" >&2
  exit 1
fi
if [ "$CARGO_VERSION" != "$EXPECTED" ] || [ "$NODE_VERSION" != "$EXPECTED" ] ||
  [ "$TAURI_VERSION" != "$EXPECTED" ] || [ "$AGENTS_VERSION" != "$EXPECTED" ]; then
  echo "版本检查失败：expected=${EXPECTED}（来源：${SOURCE}） cargo=${CARGO_VERSION} package.json=${NODE_VERSION} tauri=${TAURI_VERSION} agents=${AGENTS_VERSION} lock=${LOCK_SUMMARY# }" >&2
  exit 1
fi
echo "版本一致：${EXPECTED}（期望来源：${SOURCE}；cargo/package.json/tauri.conf.json/AGENTS.md/Cargo.lock[${LOCK_MEMBERS[*]}] 全部同步）"
