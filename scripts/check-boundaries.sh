#!/usr/bin/env bash
# 边界检查（architecture §7.1 防线）：
#   R1  src/ 内除 src/ipc/ 外不得出现 `invoke(`
#   R2  src/ 内不得导入 @tauri-apps/plugin-fs、@tauri-apps/plugin-http、node:*
#   R3  src/ 内不得出现 `fetch(`、`XMLHttpRequest`、`WebSocket`
#   R4  @tauri-apps/api/window|menu|path|core|event、plugin-dialog 只允许在登记的入口导入
#       （v0.12.18 B7a / debt G19：补 `api/core` 与 `api/event`——此前这两个族不在正则里，
#        等于未登记也能静默通过；editor 层直连 `convertFileSrc` 即由此漏出）
#   R5  crates/iris-core/src 内不得出现网络客户端符号（铁律 2「核心零网络」）
#   R6  跨层 import 只允许登记表里的既有条目（debt C4「先加门禁再拆」）；登记表分
#       **值依赖**（R6_ALLOW_VALUE，逐条带理由，只减不增）与**类型依赖**（R6_ALLOW_TYPE，
#        `import type` / `export type`）两栏；判据覆盖单引号、动态 `import("…")` 与
#        re-export（v0.12.18 B7a / debt G19：此前只匹配双引号相对路径）
#   R7  语法识别单入口：`gfmParser.parse(` / `syntaxTree(` / `ensureSyntaxTree(`
#       只允许唯一 TS IR 构建器 `editor/ir.ts` 与旧装饰层冻结白名单
#       （spec §2.7.2 / I11；ADR-0048，v0.12.8 换代；冻结白名单只减不增，v0.12.9 清零）
#       v0.12.18 B7a / debt G19：另按**导入点**断言——生产代码只有 `editor/ir.ts` 可从
#       `markdownParser` 导入，且 `gfmParser` 标识符不得出现在其它生产文件（别名绕过）。
#   R8  测试钩子单一出口：命令名字面量 `"test_marker"` / `"test_config"` 只允许出现在
#       `ipc/testHooks.ts`（其余生产 src 文件出现即失败；v0.12.12 / B5-G，debt G22；
#       v0.12.13 由「同一行 invoke + 命令名」收紧为**字面量本身**——别名与多行写法
#       都能躲过原来的单行正则，字面量则绕不开）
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

# R6 层级方向（debt C4「先加门禁再拆」，v0.11.13；v0.12.18 B7a 分栏 + 判据加固）。
#
# 现状是 editor / shell / ipc 三层之间存在**双向** import（值依赖与类型依赖都有）。
# 本条**只立断言、不拆**——把既有条目逐条登记，新增跨层 import 未登记即构建失败；
# 真正的拆解（把值依赖下沉到公共模块）留待后续版本。
#
# `shell → ipc` 是**预期主方向**（外壳经 IPC 与内核通信，42 处），不设限。
# 格式：`方向|文件名|import 说明符`（文件名取 basename，说明符取 import 语句里的原串）。
#
# v0.12.18 B7a：分两栏——
#   · R6_ALLOW_VALUE：值依赖（运行时真的用到对方的值）。**只减不增**；清零需要搬模块
#     （`NARROW_MAX` / `motionMs` / `errorText` / `renderMermaidSvg` / `assetUrl` 等），
#     按 hardening §6 停止规则不在补丁里做，登记为 debt C43。
#   · R6_ALLOW_TYPE：类型依赖（`import type` / `export type`），编译期擦除、无运行时耦合。
R6_ALLOW_VALUE="editor->ipc|longformViews.ts|../ipc/commands
editor->ipc|linkCompletion.ts|../ipc/commands
editor->shell|longformViews.ts|../shell/breakpoints
editor->shell|DocEditor.tsx|../shell/motion
shell->editor|ViewPane.tsx|../editor/autosave
ipc->editor|exportAssets.ts|../editor/renderMermaid"
R6_ALLOW_TYPE="editor->ipc|linkCompletion.ts|../ipc/bindings/LinkCandidate
editor->ipc|linkViews.ts|../ipc/bindings/LinkKind
editor->ipc|ir.ts|../ipc/bindings/ConstructId
shell->editor|navigation.ts|../editor/autosave
shell->editor|useDocumentSession.ts|../editor/autosave
shell->editor|danglingRefresh.ts|../editor/linkViews
shell->editor|linkRefs.ts|../editor/linkViews"

# 把 `$dir/<from>` 里指向 `$to` 的 import 逐条比对登记表；未登记的计入 violations。
# v0.12.18 B7a：匹配面从「双引号相对路径的 `from`」扩到单引号、动态 `import("…")`、
# 无绑定 side-effect import 与 re-export（`export … from "…"` 仍含 `from`）。
check_layers() {
  local dir="$1"
  local pair from to hits line f rest mod cand key type_only q
  # 引号字符集放进变量：未加引号的 `case` 模式里写 `[\"']` 会让 `'` 开启单引号串
  # （v0.12.18 B7a 首版即因此报 `syntax error near unexpected token '>'`）。
  q="\"'"
  for pair in editor:ipc editor:shell shell:editor ipc:editor ipc:shell; do
    from="${pair%%:*}"
    to="${pair##*:}"
    [ -d "$dir/$from" ] || continue
    # 测试文件豁免：层级规则管的是**生产**依赖方向，而测试要引用被测模块的类型
    # （`shell/__tests__/navigation.test.ts` 需要 `editor/autosave` 的 `SaveCoordinator`）。
    hits="$(grep -rnE "(from|import)[[:space:]]*\(?[[:space:]]*[\"'](\.\.?/)*${to}/" "$dir/$from" --include='*.ts' --include='*.tsx' --exclude-dir=__tests__ || true)"
    [ -z "$hits" ] && continue
    while IFS= read -r line; do
      [ -z "$line" ] && continue
      f="${line%%:*}"
      rest="${line#*:*:}"
      # 取本行第一个**含 `${to}/`** 的引号串（说明符）。用参数展开逐个引号串扫，
      # 不用 sed——说明符里含 `/`，与 `s/…/…/` 分隔符冲突（v0.12.18 B7a 首版即栽在这里）。
      mod=""
      cand="$rest"
      while [ -n "$cand" ]; do
        case "$cand" in
          *[$q]*) ;;
          *) break ;;
        esac
        cand="${cand#*[$q]}"
        mod="${cand%%[$q]*}"
        case "$mod" in
          *"${to}/"*) break ;;
        esac
        mod=""
        cand="${cand#*[$q]}"
      done
      [ -z "$mod" ] && continue
      key="${from}->${to}|$(basename "$f")|${mod}"
      type_only=0
      case "$rest" in
        *"import type "* | *"export type "*) type_only=1 ;;
      esac
      if [ "$type_only" -eq 1 ]; then
        printf '%s\n' "$R6_ALLOW_TYPE" | grep -qxF "$key" && continue
        report "R6 未登记的跨层**类型** import（${from} → ${to}）：${f}" "$line"
      else
        printf '%s\n' "$R6_ALLOW_VALUE" | grep -qxF "$key" && continue
        report "R6 未登记的跨层**值** import（${from} → ${to}）：${f}" "$line"
      fi
      violations=$((violations + 1))
    done <<EOF
$hits
EOF
  done
}

# R7 语法识别单入口（spec §2.7.2 / I11；ADR-0043，v0.12.0 S6；ADR-0048，v0.12.8 换代）。
#
# 目标态：编辑器装饰层只消费语法模型（IR），不得自行 parse 原文；唯一允许解析原文的是
# TS IR 构建器（固定路径 `R7_IR_BUILDER`，即 `editor/ir.ts`）。v0.12.8 起 R7 是两条断言：
#   ① 旧装饰层白名单 `R7_ALLOW_FROZEN` 已于 v0.12.9 清零（冻结集合为空，不得再加回）；
#      固定构建器不算扩项，其它任何新增条目一律失败（扩项须停线并登记 debt）；
#   ② 除唯一构建器与旧白名单外，生产代码不得出现解析调用（出现即失败，改消费 IR）。
# 允许解析的路径集合 = 旧冻结白名单 ∪ {唯一构建器}；构建器不写进 `R7_ALLOW_FROZEN`。
# 定义（`markdownParser.ts` 的 `gfmParser`）与测试文件不在判据内：
# 断言的是"生产代码直接拿语法树"的入口。
#
# v0.12.0 收口：
# - 条目改为**相对被扫目录的路径**（旧实现按 basename 匹配，任意目录新建同名文件即自动放行）；
# - 冻结集合 `R7_ALLOW_FROZEN` 之外的条目一律失败（把「只减不增」机械化，扩项必须停线并登记 debt）；
# - 判据补 `ensureSyntaxTree(`（旧正则只覆盖 `gfmParser.parse(` / `syntaxTree(`，
#   而生产代码已用 6 处 `ensureSyntaxTree(`，新文件只用它即可完全绕过 R7）。
# v0.12.9 B2：旧 10 个装饰文件已全部改消费 EditorModel（唯一 IR 构建器一次 parse），
# 冻结白名单清零。此后任何装饰层恢复直接 parse 都会失败。
R7_ALLOW_FROZEN=""

# 唯一 TS IR 构建器（ADR-0048）：固定路径、按准确相对路径匹配；不要加进冻结白名单。
R7_IR_BUILDER="editor/ir.ts"

R7_ALLOW="$R7_ALLOW_FROZEN"

check_parse_entries() {
  local dir="$1"
  local hits line f rel entry

  # 白名单只减不增：出现冻结集合之外的条目即失败（扩项须停线并登记 debt）。
  # 唯一构建器是固定入口、不算扩项：把它写进 R7_ALLOW 也放行；其它任何新增条目仍失败。
  while IFS= read -r entry; do
    [ -z "$entry" ] && continue
    [ "$entry" = "$R7_IR_BUILDER" ] && continue
    if ! printf '%s\n' "$R7_ALLOW_FROZEN" | grep -qxF "$entry"; then
      report "R7 白名单出现冻结集合之外的条目（只减不增，扩项须停线并登记 debt）：${entry}" ""
      violations=$((violations + 1))
    fi
  done <<EOF
$R7_ALLOW
EOF

  hits="$(grep -rnE 'gfmParser\.parse\(|syntaxTree\(|ensureSyntaxTree\(' "$dir" \
    --include='*.ts' --include='*.tsx' --exclude-dir=__tests__ || true)"
  [ -z "$hits" ] && return 0
  while IFS= read -r line; do
    [ -z "$line" ] && continue
    f="${line%%:*}"
    rel="${f#"$dir"/}"
    # 唯一构建器（固定路径）放行；其余必须命中旧冻结白名单（R7_ALLOW 的非法扩项上面已拦截）。
    if [ "$rel" != "$R7_IR_BUILDER" ] && ! printf '%s\n' "$R7_ALLOW" | grep -qxF "$rel"; then
      report "R7 语法识别入口未登记（应消费 IR；唯一允许解析原文的是 IR 构建器 ${R7_IR_BUILDER}）：${f}" "$line"
      violations=$((violations + 1))
    fi
  done <<EOF
$hits
EOF
}

# R7 导入点断言（v0.12.18 B7a / debt G19）。
#
# 原判据只匹配三种**调用串**（`gfmParser.parse(` / `syntaxTree(` / `ensureSyntaxTree(`），
# 别名写法（`const p = gfmParser.parse; p(x)`）与「从 markdownParser 导入但换个名字调用」
# 都能绕过。改为按导入点 + 标识符断言：
#   · 生产代码里只有唯一 IR 构建器 `editor/ir.ts` 可从 `markdownParser` 导入
#     （`editor/markdownParser.ts` 是定义处本身）；
#   · `gfmParser` 标识符不得出现在其它生产文件（测试文件豁免）。
# `blockScan.ts` 此前为取 `ReturnType<typeof gfmParser.parse>` 而导入 `gfmParser`，
# 已改为从 `ir.ts` 导入 `ParseTree` 类型。
check_parser_imports() {
  local dir="$1"
  local hits line f rel rest code
  # 注释行不算：`gfmParser` / `markdownParser` 常出现在说明性注释里（blockIds.ts:36、
  # linkHover.ts:23 等），断言的是**代码**里的导入点与标识符。
  strip_comment() { # strip_comment <file:line:content> → stdout 代码部分
    local raw="${1#*:*:}" trimmed
    trimmed="${raw#"${raw%%[![:space:]]*}"}"
    case "$trimmed" in
      //* | \** | /\**) printf '' ;;
      *) printf '%s' "${raw%%//*}" ;;
    esac
  }
  hits="$(grep -rnE "(from|import)[[:space:]]*\(?[[:space:]]*[\"'][^\"']*markdownParser[\"']" "$dir" \
    --include='*.ts' --include='*.tsx' --exclude-dir=__tests__ || true)"
  if [ -n "$hits" ]; then
    while IFS= read -r line; do
      [ -z "$line" ] && continue
      f="${line%%:*}"
      rel="${f#"$dir"/}"
      code="$(strip_comment "$line")"
      [ -n "$code" ] || continue
      case "$code" in
        *markdownParser*) ;;
        *) continue ;;
      esac
      if [ "$rel" != "$R7_IR_BUILDER" ] && [ "$rel" != "editor/markdownParser.ts" ]; then
        report "R7 markdownParser 导入点未登记（只有唯一 IR 构建器 ${R7_IR_BUILDER} 可导入）：${f}" "$line"
        violations=$((violations + 1))
      fi
    done <<EOF
$hits
EOF
  fi

  hits="$(grep -rnE "\bgfmParser\b" "$dir" \
    --include='*.ts' --include='*.tsx' --exclude-dir=__tests__ || true)"
  if [ -n "$hits" ]; then
    while IFS= read -r line; do
      [ -z "$line" ] && continue
      f="${line%%:*}"
      rel="${f#"$dir"/}"
      code="$(strip_comment "$line")"
      [ -n "$code" ] || continue
      case "$code" in
        *gfmParser*) ;;
        *) continue ;;
      esac
      if [ "$rel" != "$R7_IR_BUILDER" ] && [ "$rel" != "editor/markdownParser.ts" ]; then
        report "R7 gfmParser 标识符只允许出现在唯一 IR 构建器与定义处（别名绕过）：${f}" "$line"
        violations=$((violations + 1))
      fi
    done <<EOF
$hits
EOF
  fi
}

# R8 测试钩子单一出口（v0.12.12 / B5-G，debt G22）。
# Rust 侧 test_hook_enabled 已是唯一真门，但前端 100+ 处 testMarker 调用原本只靠各调用点
# 自己 `if (testRef.current?.hook)` 守卫——没有任何机械断言，新增一处忘了就静默漏。
# 现在门收进 ipc/testHooks.ts 的模块级 enabled；本规则禁止别处直接 invoke 这两个命令。
TEST_HOOK_IMPL="ipc/testHooks.ts"

check_test_hooks() {
  local dir="$1"
  local hits line f rel
  # 按**命令名字面量**判定（单/双/反引号），而不是「invoke 与命令名同行」：
  # `const cmd = "test_marker"; invoke(cmd)` 与跨行 `invoke(\n "test_config")` 都能
  # 躲过同行正则，却躲不过字面量。生产 src 里这两个名字只应出现在唯一出口里。
  hits="$(grep -rnE "['\"\`]test_(marker|config)['\"\`]" "$dir" --include='*.ts' --include='*.tsx' --exclude-dir=__tests__ || true)"
  [ -z "$hits" ] && return
  while IFS= read -r line; do
    [ -z "$line" ] && continue
    f="${line%%:*}"
    rel="${f#"$dir"/}"
    if [ "$rel" != "$TEST_HOOK_IMPL" ]; then
      report "R8 测试钩子命令只能经 ${TEST_HOOK_IMPL}：${f}" "$line"
      violations=$((violations + 1))
    fi
  done <<EOF
$hits
EOF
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
    # 测试文件不是随包运行时：R6 早已对 `__tests__` 豁免层级方向，
    # R2/R3 同样只约束生产代码（`listRender.test.ts` 用 node:fs 读真实 CSS）。
    case "$f" in */__tests__/*) continue ;; esac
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
  #   ipc/commands.ts        —— 唯一 invoke 入口 + convertFileSrc 封装（v0.12.18 B7a）
  #   ipc/testHooks.ts       —— 测试钩子 invoke（v0.12.18 B7a）
  #   ipc/events.ts          —— 唯一 listen 入口（v0.12.18 B7a）
  # v0.12.18 B7a（debt G19）：正则补 `api/core` 与 `api/event`，并覆盖动态 import。
  while IFS= read -r f; do
    [ -z "$f" ] && continue
    case "$f" in
      "$dir/App.tsx"|"$dir/shell/appMenu.ts"|"$dir/shell/ExportDialog.tsx"|"$dir/shell/bundledFonts.ts"|"$dir/ipc/commands.ts"|"$dir/ipc/testHooks.ts"|"$dir/ipc/events.ts") continue ;;
    esac
    hits=$(grep -n -E "(from[[:space:]]+|import[[:space:]]*\()[\"']@tauri-apps/(api/(window|menu|path|core|event)|plugin-dialog)" "${f}" || true)
    if [ -n "$hits" ]; then
      report "R4 Tauri 平台 API 未登记：${f}" "$hits"
      violations=$((violations + 1))
    fi
  done < <(find_all "$dir")

  check_layers "$dir"
  check_parse_entries "$dir"
  check_parser_imports "$dir"
  check_test_hooks "$dir"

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

  # v0.12.18 B7a（debt G19）：api/core 与 api/event 此前不在 R4 正则里，等于未登记也能通过。
  mkdir -p "$tmp/r4core/shell"
  echo 'import { convertFileSrc } from "@tauri-apps/api/core"' >"$tmp/r4core/shell/x.ts"
  expect_fail "R4 api/core 未登记被拦截" "$tmp/r4core"

  mkdir -p "$tmp/r4event/shell"
  echo 'import { listen } from "@tauri-apps/api/event"' >"$tmp/r4event/shell/x.ts"
  expect_fail "R4 api/event 未登记被拦截" "$tmp/r4event"

  mkdir -p "$tmp/r4coreok/ipc"
  echo 'import { invoke } from "@tauri-apps/api/core"' >"$tmp/r4coreok/ipc/commands.ts"
  expect_pass "R4 ipc/commands.ts 登记放行" "$tmp/r4coreok"

  mkdir -p "$tmp/r4dyn/shell"
  echo 'const m = await import("@tauri-apps/api/core");' >"$tmp/r4dyn/shell/x.ts"
  expect_fail "R4 动态 import 平台 API 未登记被拦截" "$tmp/r4dyn"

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

  mkdir -p "$tmp/r6/editor"
  echo 'import { x } from "../ipc/commands";' >"$tmp/r6/editor/brandNew.ts"
  expect_fail "R6 未登记的跨层 import" "$tmp/r6"

  mkdir -p "$tmp/r6ok/editor"
  echo 'import { assetUrl } from "../ipc/commands";' >"$tmp/r6ok/editor/longformViews.ts"
  expect_pass "R6 已登记条目放行" "$tmp/r6ok"

  mkdir -p "$tmp/r6shell/shell"
  echo 'import { errorText } from "../editor/autosave";' >"$tmp/r6shell/shell/NotRegistered.tsx"
  expect_fail "R6 shell→editor 未登记" "$tmp/r6shell"

  # v0.12.18 B7a（debt G19）：单引号 / 动态 import / re-export 此前都绕得过「双引号 from」判据；
  # 值依赖与类型依赖分栏后，两张表不得互相命中。
  mkdir -p "$tmp/r6sq/editor"
  printf "import { x } from '../ipc/commands';\n" >"$tmp/r6sq/editor/brandNew.ts"
  expect_fail "R6 单引号未登记跨层 import" "$tmp/r6sq"

  mkdir -p "$tmp/r6dyn/editor"
  printf 'const m = await import("../ipc/commands");\n' >"$tmp/r6dyn/editor/brandNew.ts"
  expect_fail "R6 动态 import 未登记跨层 import" "$tmp/r6dyn"

  mkdir -p "$tmp/r6reexport/editor"
  printf 'export { x } from "../ipc/commands";\n' >"$tmp/r6reexport/editor/brandNew.ts"
  expect_fail "R6 re-export 未登记跨层 import" "$tmp/r6reexport"

  mkdir -p "$tmp/r6type/editor"
  printf 'import type { X } from "../ipc/commands";\n' >"$tmp/r6type/editor/brandNew.ts"
  expect_fail "R6 未登记的类型 import" "$tmp/r6type"

  mkdir -p "$tmp/r6typeok/shell"
  printf 'import type { SaveCoordinator } from "../editor/autosave";\n' >"$tmp/r6typeok/shell/navigation.ts"
  expect_pass "R6 已登记的类型 import 放行" "$tmp/r6typeok"

  mkdir -p "$tmp/r6valuemis/shell"
  printf 'import { SaveCoordinator } from "../editor/autosave";\n' >"$tmp/r6valuemis/shell/navigation.ts"
  expect_fail "R6 值 import 不得命中类型登记表" "$tmp/r6valuemis"

  mkdir -p "$tmp/r7/editor"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7/editor/brandNew.ts"
  expect_fail "R7 未登记的语法识别入口" "$tmp/r7"

  # v0.12.9 B2：旧白名单清零——旧 typography 里再出现 parse 必须失败。
  mkdir -p "$tmp/r7ok/editor"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7ok/editor/typography.ts"
  expect_fail "R7 旧白名单已清零（typography 再 parse 失败）" "$tmp/r7ok"

  mkdir -p "$tmp/r7em/editor"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7em/editor/editorModel.ts"
  expect_fail "R7 editorModel 不得成为第二解析入口" "$tmp/r7em"

  mkdir -p "$tmp/r7tree/editor"
  echo 'const t = syntaxTree(state);' >"$tmp/r7tree/editor/brandNew.ts"
  expect_fail "R7 syntaxTree 未登记" "$tmp/r7tree"

  mkdir -p "$tmp/r7test/editor/__tests__"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7test/editor/__tests__/new.test.ts"
  expect_pass "R7 测试文件豁免" "$tmp/r7test"

  mkdir -p "$tmp/r7ensure/editor"
  echo 'const t = ensureSyntaxTree(state, 1e5);' >"$tmp/r7ensure/editor/brandNew.ts"
  expect_fail "R7 ensureSyntaxTree 未登记" "$tmp/r7ensure"

  mkdir -p "$tmp/r7base/editor/sub"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7base/editor/sub/typography.ts"
  expect_fail "R7 同名不同目录不得放行" "$tmp/r7base"

  # ADR-0048 / v0.12.8：唯一 TS IR 构建器放行（固定路径 editor/ir.ts）
  mkdir -p "$tmp/r7ir/editor"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7ir/editor/ir.ts"
  expect_pass "R7 IR 构建器 parse 放行" "$tmp/r7ir"

  # 旧装饰层白名单外新增 parse 仍失败（不能借构建器名义放行）
  mkdir -p "$tmp/r7irnew/editor"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7irnew/editor/newParse.ts"
  expect_fail "R7 旧白名单外新增装饰层 parse" "$tmp/r7irnew"

  # 构建器只认固定路径：第二构建器 / 同名不同目录均不得放行
  mkdir -p "$tmp/r7ir2/editor"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7ir2/editor/ir2.ts"
  expect_fail "R7 第二个构建器路径不得放行" "$tmp/r7ir2"

  mkdir -p "$tmp/r7irsub/editor/sub"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7irsub/editor/sub/ir.ts"
  expect_fail "R7 构建器同名不同目录不得放行" "$tmp/r7irsub"

  mkdir -p "$tmp/r7irensure/editor"
  echo 'const t = ensureSyntaxTree(state, 1e5);' >"$tmp/r7irensure/editor/ir.ts"
  expect_pass "R7 IR 构建器 ensureSyntaxTree 放行" "$tmp/r7irensure"

  # 构建器写进 R7_ALLOW 不算扩项（固定放行）
  mkdir -p "$tmp/r7irallow/editor"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7irallow/editor/ir.ts"
  r7_saved="$R7_ALLOW"
  R7_ALLOW="$R7_ALLOW_FROZEN
$R7_IR_BUILDER"
  if check_dir "$tmp/r7irallow" >/dev/null 2>&1; then
    echo "自检通过：R7 构建器登记不算白名单扩项"
  else
    echo "自检失败：R7 构建器登记被误判为扩项" >&2
    SELF_FAILED=1
  fi
  R7_ALLOW="$r7_saved"

  # v0.12.18 B7a（debt G19）：导入点与标识符断言——别名写法（`const p = gfmParser.parse`）
  # 与「换个名字从 markdownParser 导入」此前都绕得过三种调用串判据。
  mkdir -p "$tmp/r7imp/editor"
  printf 'import { gfmParser } from "./markdownParser";\nconst p = gfmParser.parse;\nexport const t = p("x");\n' >"$tmp/r7imp/editor/brandNew.ts"
  expect_fail "R7 markdownParser 导入点 / 别名写法被拦截" "$tmp/r7imp"

  mkdir -p "$tmp/r7comment/editor"
  printf '// 旧实现调用 gfmParser.parse；现已改消费 IR\nexport const noop = 1;\n' >"$tmp/r7comment/editor/brandNew.ts"
  expect_pass "R7 注释里的 gfmParser 不算违规" "$tmp/r7comment"

  mkdir -p "$tmp/r7def/editor"
  printf 'export const gfmParser = baseParser.configure([]);\n' >"$tmp/r7def/editor/markdownParser.ts"
  expect_pass "R7 定义处（markdownParser.ts）放行" "$tmp/r7def"

  mkdir -p "$tmp/r7typeonly/editor"
  printf 'import type { ParseTree } from "./ir";\nexport type T = ParseTree;\n' >"$tmp/r7typeonly/editor/blockScan.ts"
  expect_pass "R7 类型导入 ir.ts 放行" "$tmp/r7typeonly"

  # 白名单扩项必须失败（只减不增）
  mkdir -p "$tmp/r7expand/editor"
  echo 'export const a = 1' >"$tmp/r7expand/editor/a.ts"
  r7_saved="$R7_ALLOW"
  R7_ALLOW="$R7_ALLOW_FROZEN
editor/brandNew.ts"
  if check_dir "$tmp/r7expand" >/dev/null 2>&1; then
    echo "自检失败：R7 白名单扩项未被拦截" >&2
    SELF_FAILED=1
  else
    echo "自检通过：R7 白名单扩项被正确拦截"
  fi
  R7_ALLOW="$r7_saved"

  # 即使同时登记了固定构建器，其他任意扩项仍须失败
  mkdir -p "$tmp/r7expand2/editor"
  echo 'const t = gfmParser.parse("x");' >"$tmp/r7expand2/editor/newParse.ts"
  r7_saved="$R7_ALLOW"
  R7_ALLOW="$R7_ALLOW_FROZEN
$R7_IR_BUILDER
editor/newParse.ts"
  if check_dir "$tmp/r7expand2" >/dev/null 2>&1; then
    echo "自检失败：R7 携带构建器的白名单扩项未被拦截" >&2
    SELF_FAILED=1
  else
    echo "自检通过：R7 携带构建器的白名单扩项被正确拦截"
  fi
  R7_ALLOW="$r7_saved"

  mkdir -p "$tmp/r8/ipc"
  echo 'invoke("test_marker", { step: "x" })' >"$tmp/r8/ipc/leak.ts"
  expect_fail "R8 测试钩子 invoke 逃出 testHooks" "$tmp/r8"
  rm -f "$tmp/r8/ipc/leak.ts"
  # v0.12.13：别名与跨行写法此前能躲过「invoke + 命令名同行」正则
  printf 'const cmd = "test_marker";\nexport const f = () => invoke(cmd);\n' >"$tmp/r8/ipc/alias.ts"
  expect_fail "R8 别名写法被拦截" "$tmp/r8"
  rm -f "$tmp/r8/ipc/alias.ts"
  printf 'export const f = () => invoke(\n  "test_config",\n);\n' >"$tmp/r8/ipc/multi.ts"
  expect_fail "R8 跨行写法被拦截" "$tmp/r8"
  rm -f "$tmp/r8/ipc/multi.ts"
  echo 'invoke<TestConfig>("test_config")' >"$tmp/r8/ipc/testHooks.ts"
  expect_pass "R8 testHooks 内 test_config 放行" "$tmp/r8"
  echo 'export async function testMarker() { await invoke("test_marker", { step: "x" }); }' >"$tmp/r8/ipc/testHooks.ts"
  expect_pass "R8 testHooks 内 test_marker 放行" "$tmp/r8"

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
