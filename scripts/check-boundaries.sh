#!/usr/bin/env bash
# 边界检查（architecture §7.1 防线）：
#   R1  src/ 内除 src/ipc/ 外不得出现 `invoke(`
#   R2  src/ 内不得导入 @tauri-apps/plugin-fs、@tauri-apps/plugin-http、node:*
#   R3  src/ 内不得出现 `fetch(`、`XMLHttpRequest`、`WebSocket`
#   R4  @tauri-apps/api/window|menu|path、plugin-dialog 只允许在登记的入口导入
#   R5  crates/iris-core/src 内不得出现网络客户端符号（铁律 2「核心零网络」）
# 用法：bash scripts/check-boundaries.sh [--self-test]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

# R1 扫描范围：dir 内的源码文件，排除 dir/ipc/ 下的文件
find_outside_ipc() {
  find "$1" -type f \( -name '*.ts' -o -name '*.tsx' -o -name '*.js' -o -name '*.jsx' \) ! -path "$1/ipc/*"
}

# R2/R3 扫描范围：dir 内全部源码文件
find_all() {
  find "$1" -type f \( -name '*.ts' -o -name '*.tsx' -o -name '*.js' -o -name '*.jsx' \)
}

report() {
  echo "违规：$1"
  echo "$2" | sed 's/^/    /'
}

check_dir() {
  dir="$1"
  violations=0

  if [ ! -d "$dir" ]; then
    echo "边界检查：目录不存在 $dir" >&2
    return 1
  fi

  while IFS= read -r f; do
    [ -z "$f" ] && continue
    hits=$(grep -n -F 'invoke(' "${f}" || true)
    if [ -n "$hits" ]; then
      report "R1 invoke 只能经 src/ipc/：${f}" "$hits"
      violations=$((violations + 1))
    fi
  done < <(find_outside_ipc "$dir")

  while IFS= read -r f; do
    [ -z "$f" ] && continue
    for p in '@tauri-apps/plugin-fs' '@tauri-apps/plugin-http' 'fetch(' 'XMLHttpRequest' 'WebSocket'; do
      hits=$(grep -n -F "$p" "${f}" || true)
      if [ -n "$hits" ]; then
        report "R2/R3 禁用 API ${p}：${f}" "$hits"
        violations=$((violations + 1))
      fi
    done
    hits=$(grep -n -E "from ['\"]node:|require\(['\"]node:|import ['\"]node:" "${f}" || true)
    if [ -n "$hits" ]; then
      report "R2 禁止 node:* 导入：${f}" "$hits"
      violations=$((violations + 1))
    fi
  done < <(find_all "$dir")

  # R4 平台 API 只允许在明确的装配/菜单入口导入；新增入口必须先登记。
  # 登记表（导入 @tauri-apps/api/window|menu|path、plugin-dialog 的文件白名单）：
  #   App.tsx                —— 装配入口（open/confirm 等）
  #   shell/appMenu.ts       —— 菜单入口
  #   shell/ExportDialog.tsx —— 导出浮层「选取…」（save 对话框；S6 登记）
  #   shell/bundledFonts.ts  —— 随包字体注册（resourceDir → 绝对路径 → convertFileSrc；
  #                            v0.11.4 登记。api/path 是文件系统路径 API，此前不在
  #                            R4 的正则里，等于未登记也能静默通过——本条把它收进来）
  while IFS= read -r f; do
    [ -z "$f" ] && continue
    case "$f" in
      "$dir/App.tsx"|"$dir/shell/appMenu.ts"|"$dir/shell/ExportDialog.tsx"|"$dir/shell/bundledFonts.ts") continue ;;
    esac
    hits=$(grep -n -E "from [\"']@tauri-apps/(api/(window|menu|path)|plugin-dialog)" "${f}" || true)
    if [ -n "$hits" ]; then
      report "R4 Tauri 平台 API 未登记：${f}" "$hits"
      violations=$((violations + 1))
    fi
  done < <(find_all "$dir")

  if [ "$violations" -gt 0 ]; then
    echo "边界检查失败：${violations} 处违规（${dir}）" >&2
    return 1
  fi
  echo "边界检查通过（${dir}）"
}

# R5 内核零网络（铁律 2）：`crates/iris-core/src` 不得出现网络客户端符号。
# v0.11.4 新增——此前本脚本只扫 `src/`，内核侧「零网络」完全无机械断言（debt C26
# 记为「已修（扫描面扩到 src/crates/src-tauri/.github）」，但代码里从未扩过）。
# `src-tauri` 与 `.github/` 仍不在范围：前者合法依赖 tauri（自带 reqwest），后者是
# CI 配置——两者的网络能力由依赖评审把关，不是本脚本的判据。
check_core() {
  local dir="$1"
  if [ ! -d "$dir" ]; then
    echo "边界检查：目录不存在 $dir" >&2
    return 1
  fi
  local hits
  hits="$(grep -rnE '\b(reqwest|ureq|hyper|TcpStream|UdpSocket|TcpListener|std::net)\b' "$dir" --include='*.rs' || true)"
  if [ -n "$hits" ]; then
    report "R5 内核零网络（铁律 2）：${dir}" "$hits"
    return 1
  fi
  echo "边界检查通过（${dir}：R5 内核零网络）"
}

expect_fail() {
  if check_dir "$2" >/dev/null 2>&1; then
    echo "自检失败：$1 应当违规却被放行" >&2
    SELF_FAILED=1
  else
    echo "自检通过：$1 被正确拦截"
  fi
}

expect_pass() {
  if check_dir "$2" >/dev/null 2>&1; then
    echo "自检通过：$1 放行正确"
  else
    echo "自检失败：$1 不应违规却被拦截" >&2
    SELF_FAILED=1
  fi
}

self_test() {
  SELF_FAILED=0
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT

  mkdir -p "$tmp/r1/shell"
  echo 'invoke("x")' >"$tmp/r1/shell/a.ts"
  expect_fail "R1 ipc 外 invoke(" "$tmp/r1"

  mkdir -p "$tmp/r1ok/ipc"
  echo 'invoke("x")' >"$tmp/r1ok/ipc/commands.ts"
  expect_pass "R1 ipc 内 invoke(" "$tmp/r1ok"

  mkdir -p "$tmp/r2"
  echo 'import fs from "@tauri-apps/plugin-fs"' >"$tmp/r2/a.ts"
  expect_fail "R2 plugin-fs 导入" "$tmp/r2"

  echo 'import os from "node:os"' >"$tmp/r2/a.ts"
  expect_fail "R2 node:* 导入" "$tmp/r2"

  mkdir -p "$tmp/r3"
  echo 'fetch("http://x")' >"$tmp/r3/a.ts"
  expect_fail "R3 fetch(" "$tmp/r3"

  echo 'new XMLHttpRequest()' >"$tmp/r3/a.ts"
  expect_fail "R3 XMLHttpRequest" "$tmp/r3"

  echo 'new WebSocket("ws://x")' >"$tmp/r3/a.ts"
  expect_fail "R3 WebSocket" "$tmp/r3"

  mkdir -p "$tmp/r4/shell"
  echo 'import { getCurrentWindow } from "@tauri-apps/api/window"' >"$tmp/r4/shell/x.ts"
  expect_fail "R4 平台 API 未登记" "$tmp/r4"

  mkdir -p "$tmp/r4path/shell"
  echo 'import { resourceDir } from "@tauri-apps/api/path"' >"$tmp/r4path/shell/x.ts"
  expect_fail "R4 文件系统路径 API 未登记" "$tmp/r4path"

  mkdir -p "$tmp/r4ok/shell"
  echo 'import { resourceDir } from "@tauri-apps/api/path"' >"$tmp/r4ok/shell/bundledFonts.ts"
  expect_pass "R4 已登记入口放行" "$tmp/r4ok"

  mkdir -p "$tmp/core-bad"
  echo 'use reqwest::Client;' >"$tmp/core-bad/a.rs"
  if check_core "$tmp/core-bad" >/dev/null 2>&1; then
    echo "自检失败：R5 内核网络客户端应当违规却被放行" >&2
    SELF_FAILED=1
  else
    echo "自检通过：R5 内核网络客户端被正确拦截"
  fi

  mkdir -p "$tmp/core-ok"
  echo 'pub fn a() {}' >"$tmp/core-ok/a.rs"
  if check_core "$tmp/core-ok" >/dev/null 2>&1; then
    echo "自检通过：R5 干净内核放行正确"
  else
    echo "自检失败：R5 干净内核不应违规却被拦截" >&2
    SELF_FAILED=1
  fi

  mkdir -p "$tmp/clean"
  echo 'export const a = 1' >"$tmp/clean/a.ts"
  expect_pass "干净目录" "$tmp/clean"

  mkdir -p "$tmp/space ok"
  echo 'export const a = 1' >"$tmp/space ok/a b.ts"
  expect_pass "空格文件名放行" "$tmp/space ok"

  mkdir -p "$tmp/space bad"
  echo 'invoke("x")' >"$tmp/space bad/a b.ts"
  expect_fail "空格文件名违规拦截" "$tmp/space bad"

  mkdir -p "$tmp/s4/features"
  echo 'invoke("x")' >"$tmp/s4/features/mod.ts"
  mkdir -p "$tmp/s4/shell"
  echo 'invoke("x")' >"$tmp/s4/shell/ui.ts"
  expect_fail "S4 features/shell 目录 invoke 拦截" "$tmp/s4"

  if [ "$SELF_FAILED" -ne 0 ]; then
    echo "边界脚本自检失败" >&2
    exit 1
  fi
  echo "边界脚本自检全部通过"
}

if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  check_dir "$ROOT/src"
  check_core "$ROOT/crates/iris-core/src"
fi
