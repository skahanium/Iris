#!/usr/bin/env bash
# 边界检查（architecture §7.1 防线）：
#   R1  src/ 内除 src/ipc/ 外不得出现 `invoke(`
#   R2  src/ 内不得导入 @tauri-apps/plugin-fs、@tauri-apps/plugin-http、node:*
#   R3  src/ 内不得出现网络/遥测 API：`fetch(`、`XMLHttpRequest`、`WebSocket`、
#       `sendBeacon`、`EventSource` 与 WebRTC 相关符号（RTCPeerConnection / RTCDataChannel /
#       RTCSessionDescription / RTCIceCandidate / RTCRtp* / RTCStatsReport / getUserMedia /
#       MediaStream / MediaStreamTrack；
#       v0.12.20 C26 补齐；后一组用词边界匹配，`CGEventSource` 之类工具符号不误伤）
#   R4  @tauri-apps/* 只允许在登记的入口按 API 族导入（v0.12.18 B7a / debt G19；
#       B7a 复核修复：整文件白名单改为「文件 + API 族」登记，由 TS 语法树扫描，
#       覆盖动态 import，注释/字符串不误报；v0.12.20 WP1：扫描面扩到 .mjs/.mts/.cts/.cjs，
#       require() / import = require() 纳入；非字面量动态 import（含模板插值）fail-closed）
#   R5  零网络扫描面（铁律 2「核心零网络」）：`crates/iris-core/src` 与 `src-tauri/**/*.rs`
#       不得出现网络客户端符号；根 / crates / src-tauri 的 `Cargo.toml` 不得直接登记网络客户端依赖；
#       `src-tauri/capabilities/*.json` 不得授予文件/网络/命令执行权限或 `remote` 能力；
#       `src-tauri/tauri*.json` 的 URL 只允许 Tauri schema 元数据、Tauri 内部
#       ipc/asset.localhost 与本地 localhost 开发服务器；`.github/**/*.yml|yaml` 不得直接调用
#       网络客户端/符号或写外部 URL（依赖获取走钉住脚本/包管理器；注释不算）。
#       v0.12.20 C26：扫描面从 `crates/iris-core/src` 扩到 `src-tauri` 与 `.github`；
#       生成物 `src-tauri/gen/**` 是 tauri-build 输出，不在扫描面（工具误报）。
#   R6  跨层 import 只允许登记表里的既有条目（debt C4「先加门禁再拆」）；登记表分
#       **值依赖**（R6_ALLOW_VALUE，逐条带理由，只减不增）与**类型依赖**（R6_ALLOW_TYPE，
#        `import type` / `export type`、行内 `type` 说明符）两栏；判据由 TS 语法树扫描，
#        覆盖单引号、动态 `import("…")`、side-effect 与 re-export，注释/字符串不误报；
#        多行 import 也能识别（v0.12.18 B7a / debt G19）；v0.12.20 WP1：`resolved == to`
#        的目录 index 解析、APFS 大小写折叠均纳入方向判定，白名单 key 记完整相对路径
#   R7  语法识别单入口：`gfmParser.parse(` / `syntaxTree(` / `ensureSyntaxTree(`
#       只允许唯一 TS IR 构建器 `editor/ir.ts` 与旧装饰层冻结白名单
#       （spec §2.7.2 / I11；ADR-0048，v0.12.8 换代；冻结白名单只减不增，v0.12.9 清零）
#       v0.12.18 B7a / debt G19：另按**导入点**断言——生产代码只有 `editor/ir.ts` 可从
#       `markdownParser` 导入，且 `gfmParser` 标识符不得出现在其它生产文件（别名绕过）；
#       由 TS 语法树扫描，注释/字符串里的文本不计（B7a 复核修复）。v0.12.20 WP1：
#       `@lezer/*` 建 parser（import parser / parser.configure）除定义处与既有偏离外禁止，
#       `syntaxTree as st` 之类导入别名按方言记录，`ir.ts` 不得再导出 parser/parse 别名。
#   R8  测试钩子单一出口：命令名字面量 `"test_marker"` / `"test_config"` 只允许出现在
#       `ipc/testHooks.ts`（其余生产 src 文件出现即失败；v0.12.12 / B5-G，debt G22；
#       v0.12.13 由「同一行 invoke + 命令名」收紧为**字面量本身**——别名与多行写法
#       都能躲过原来的单行正则，字面量则绕不开）
#   R9  铁律 1 `.iris/` 写入面白名单（v0.12.20 G6）：生产代码（`crates/*/src`、
#       `crates/*/build.rs`、`src-tauri`、`src`，含 `.mjs`，排除测试与生成物）中**任何**
#       代码级 `.iris` 路径字面量只允许出现在 `IRIS_WRITE_ALLOW` 登记的三个写入入口；
#       注释、测试模块与非路径形态的说明字符串不算（v0.12.20 WP1：不再依赖「附近有
#       join/写提示」，分离赋值 `let dir = ".iris";` 同样报告）。
#   R10 C16 值级对拍（v0.12.20）：`src/shell/ViewPane.tsx` 与
#       `crates/iris-core/src/view_state.rs` 的 `COLUMN_MIN` / `COLUMN_MAX` 必须值相等且
#       `MIN < MAX`；任一侧缺失、重复定义或漂移即失败（v0.12.20 WP1：按定义名字出现次数
#       计数，同一行重复定义也能拦住）。
#
# 依赖：R4/R6/R7 由 `scripts/lib/ts-scan.mjs` 用 TypeScript 语法树扫描；这是仓库已有的
# devDependency（`pnpm install` 后可用），不是新增依赖。R9 由 `scripts/lib/iris_writes_scan.py`
# 用 python3 做注释/字符串/测试模块感知的 Rust/TS 词法扫描（commit 层其它步骤已依赖 python3）；
# Node 或 Python 缺失时门禁显式失败。
# 用法：bash scripts/check-boundaries.sh [--self-test]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

# R1 扫描范围：dir 内的源码文件，排除 dir/ipc/ 下的文件
find_outside_ipc() {
  find "$1" -type f \( -name '*.ts' -o -name '*.tsx' -o -name '*.mts' -o -name '*.cts' -o -name '*.js' -o -name '*.jsx' -o -name '*.mjs' -o -name '*.cjs' \) ! -path "$1/ipc/*"
}

# R2/R3 扫描范围：dir 内全部源码文件
find_all() {
  find "$1" -type f \( -name '*.ts' -o -name '*.tsx' -o -name '*.mts' -o -name '*.cts' -o -name '*.js' -o -name '*.jsx' -o -name '*.mjs' -o -name '*.cjs' \)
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
# 格式：`方向|完整相对路径|import 说明符`（相对路径相对 `src`，如
# `editor/longformViews.ts`；说明符取 import 语句里的原串）。v0.12.20 WP1：从 basename
# 改为完整相对路径，同名不同目录不得再自动命中登记。
#
# v0.12.18 B7a：分两栏——
#   · R6_ALLOW_VALUE：值依赖（运行时真的用到对方的值）。**只减不增**；清零需要搬模块
#     （`NARROW_MAX` / `motionMs` / `errorText` / `renderMermaidSvg` / `assetUrl` 等），
#     按 hardening §6 停止规则不在补丁里做，登记为 debt C43。
#   · R6_ALLOW_TYPE：类型依赖（`import type` / `export type`），编译期擦除、无运行时耦合。
R6_ALLOW_VALUE="editor->ipc|editor/longformViews.ts|../ipc/commands
editor->ipc|editor/linkCompletion.ts|../ipc/commands
editor->shell|editor/longformViews.ts|../shell/breakpoints
editor->shell|editor/DocEditor.tsx|../shell/motion
shell->editor|shell/ViewPane.tsx|../editor/autosave
ipc->editor|ipc/exportAssets.ts|../editor/renderMermaid"
R6_ALLOW_TYPE="editor->ipc|editor/linkCompletion.ts|../ipc/bindings/LinkCandidate
editor->ipc|editor/linkViews.ts|../ipc/bindings/LinkKind
editor->ipc|editor/ir.ts|../ipc/bindings/ConstructId
shell->editor|shell/navigation.ts|../editor/autosave
shell->editor|shell/useDocumentSession.ts|../editor/autosave
shell->editor|shell/danglingRefresh.ts|../editor/linkViews
shell->editor|shell/linkRefs.ts|../editor/linkViews"

# R4 平台 API「文件 + API 族」登记表（v0.12.18 B7a 复核修复）。
# 格式：`相对 src 的路径|<@tauri-apps/ 后的族名>`。整文件白名单会顺带允许该文件导入
# 任何平台 API；这里逐族登记，文件新增没登记的族即失败。
R4_ALLOW="App.tsx|api/window
App.tsx|plugin-dialog
shell/appMenu.ts|api/menu
shell/ExportDialog.tsx|plugin-dialog
shell/bundledFonts.ts|api/path
shell/bundledFonts.ts|api/core
ipc/commands.ts|api/core
ipc/testHooks.ts|api/core
ipc/events.ts|api/event"

# R3/R5 网络/遥测符号单一常量（v0.12.20 WP1）：R3 前端词表、R5 src-tauri `net_re` 与
# R5 .github `gh_re` 都从这里派生，避免三处名单漂移。
#   · `std :: net` / `tokio :: net` 容忍空格写法（Rust 合法空白）。
#   · `.github` 额外需要短命令行工具名（`nc` 等）；前端代码里有 `const nc` 变量，不能放进
#     公共词表，否则误伤，因此单独放在 NET_GH_EXTRA_SYMBOLS 仅给 .github 追加。
# 用词边界匹配，避免 `CGEventSource`（CoreGraphics 工具符号）或 `myWebSocketish` 被误判；
# 真实命中仍由既有「非 __tests__」扫描面拦截。
NET_SYMBOLS_COMMON='sendBeacon|EventSource|RTCPeerConnection|RTCDataChannel|RTCSessionDescription|RTCIceCandidate|RTCRtpSender|RTCRtpReceiver|RTCRtpTransceiver|RTCStatsReport|getUserMedia|MediaStream|MediaStreamTrack|webkitRTCPeerConnection|mozRTCPeerConnection|XMLHttpRequest|WebSocket|reqwest|ureq|hyper|isahc|surf|attohttpc|socket2|curl|wget|tauri_plugin_http|tauri_plugin_updater|tauri_plugin_websocket|TcpStream|UdpSocket|TcpListener|TcpSocket|std[[:space:]]*::[[:space:]]*net|tokio[[:space:]]*::[[:space:]]*net'
NET_GH_EXTRA_SYMBOLS='nc|ncat|netcat|telnet|ssh|scp|rsync|Invoke-WebRequest|Invoke-RestMethod|Start-BitsTransfer|WebClient'
NET_WORD_SYMBOLS_RE="\\b(${NET_SYMBOLS_COMMON})\\b"
NET_GH_SYMBOLS_RE="\\b(${NET_SYMBOLS_COMMON}|${NET_GH_EXTRA_SYMBOLS})\\b"
R3_WORD_SYMBOLS_RE="$NET_WORD_SYMBOLS_RE"

# 把 TS 扫描出的 import 记录按层级方向逐条比对登记表；未登记的计入 violations。
# v0.12.18 B7a：匹配面从「双引号相对路径的 `from`」扩到单引号、动态 `import("…")`、
# 无绑定 side-effect import 与 re-export；B7a 复核修复后由 `ts-scan.mjs` 的语法树
# 记录驱动（多行 import / 类型说明符 / 注释与字符串均不再误判）。
check_layers() {
  local dir="$1"
  local pair from to key kind abs rel line spec resolved type_only
  local lc_rel lc_resolved key_lc allow_value_lc allow_type_lc records="${SCAN_RECORDS:-}"
  [ -z "$records" ] && return 0
  allow_value_lc="$(printf '%s\n' "$R6_ALLOW_VALUE" | tr '[:upper:]' '[:lower:]')"
  allow_type_lc="$(printf '%s\n' "$R6_ALLOW_TYPE" | tr '[:upper:]' '[:lower:]')"
  for pair in editor:ipc editor:shell shell:editor ipc:editor ipc:shell; do
    from="${pair%%:*}"
    to="${pair##*:}"
    # 测试文件豁免：层级规则管的是**生产**依赖方向，而测试要引用被测模块的类型
    # （`shell/__tests__/navigation.test.ts` 需要 `editor/autosave` 的 `SaveCoordinator`）。
    # ts-scan.mjs 已在扫描时跳过 __tests__。
    while IFS=$'\t' read -r kind abs rel line spec resolved type_only; do
      [ "$kind" = "I" ] || continue
      # APFS 大小写不敏感：目录/层级按小写比较，`../IPC/commands` 也真的解析到 ipc。
      lc_rel="$(printf '%s' "$rel" | tr '[:upper:]' '[:lower:]')"
      case "$lc_rel" in
        "$from"/*) ;;
        *) continue ;;
      esac
      lc_resolved="$(printf '%s' "$resolved" | tr '[:upper:]' '[:lower:]')"
      # 目录 index 解析：`import "../ipc"` 规范化为 `ipc`，resolved == to 也算跨层。
      case "$lc_resolved" in
        "$to"|"$to/"|"$to"/*) ;;
        *) continue ;;
      esac
      key="${from}->${to}|${rel}|${spec}"
      key_lc="$(printf '%s' "$key" | tr '[:upper:]' '[:lower:]')"
      if [ "${type_only:-0}" -eq 1 ]; then
        printf '%s\n' "$allow_type_lc" | grep -qxF "$key_lc" && continue
        report "R6 未登记的跨层**类型** import（${from} → ${to}）：${abs}" "${abs}:${line}: ${spec}"
      else
        printf '%s\n' "$allow_value_lc" | grep -qxF "$key_lc" && continue
        report "R6 未登记的跨层**值** import（${from} → ${to}）：${abs}" "${abs}:${line}: ${spec}"
      fi
      violations=$((violations + 1))
    done <<<"$records"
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

# R7 `@lezer/*` 建 parser 的具名允许清单（v0.12.20 WP1；除唯一 IR 构建器外，只减不增）：
#   · editor/markdownParser.ts —— 唯一 parser 定义处（现有 R7 已放行）；
#   · editor/tableCellInline.ts —— 既有的第二解析器偏离（v0.7.0 起，不是本轮引入），
#     按 debt C4「先加门禁再拆」惯例具名登记，对应 debt C44，待拆；不得再新增条目。
R7_LEZER_PARSER_ALLOW="editor/markdownParser.ts
editor/tableCellInline.ts"

R7_ALLOW="$R7_ALLOW_FROZEN"

check_parse_entries() {
  local dir="$1"
  local entry kind abs rel line call records="${SCAN_RECORDS:-}"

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

  [ -z "$records" ] && return 0
  while IFS=$'\t' read -r kind abs rel line call; do
    [ "$kind" = "P" ] || continue
    # 唯一构建器（固定路径）放行；其余必须命中旧冻结白名单（R7_ALLOW 的非法扩项上面已拦截）。
    if [ "$rel" != "$R7_IR_BUILDER" ] && ! printf '%s\n' "$R7_ALLOW" | grep -qxF "$rel"; then
      report "R7 语法识别入口未登记（应消费 IR；唯一允许解析原文的是 IR 构建器 ${R7_IR_BUILDER}）：${abs}" "${abs}:${line}: ${call}"
      violations=$((violations + 1))
    fi
  done <<<"$records"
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
#
# v0.12.20 WP1 增补（绕过面封堵）：
#   · `@lezer/*` 建 parser：生产代码 `import { parser } from "@lezer/markdown"`（含别名）
#     或 `parser.configure(...)` 只允许唯一 IR 构建器与 `R7_LEZER_PARSER_ALLOW` 具名登记；
#     只 import GFM 扩展 / `@lezer/highlight` 的 tags 不算（由 L 记录区分）；
#   · 导入别名：`import { syntaxTree as st }` 的调用按等价方言记 P（不能再靠改名绕过）；
#   · 再导出别名：`ir.ts` 不得把 parser / parse 函数再导出（X 记录）。
check_parser_imports() {
  local dir="$1"
  local kind abs rel line spec resolved type_only call records="${SCAN_RECORDS:-}"
  # 注释/字符串里的文本由语法树扫描排除（B7a 复核修复）：断言的是代码里的导入点
  # 与标识符，`gfmParser` / `markdownParser` 出现在说明性注释或字符串里不算违规。
  [ -z "$records" ] && return 0
  while IFS=$'\t' read -r kind abs rel line spec resolved type_only call; do
    case "$kind" in
      I)
        case "$spec" in
          *markdownParser*) ;;
          *) continue ;;
        esac
        if [ "$rel" != "$R7_IR_BUILDER" ] && [ "$rel" != "editor/markdownParser.ts" ]; then
          report "R7 markdownParser 导入点未登记（只有唯一 IR 构建器 ${R7_IR_BUILDER} 可导入）：${abs}" "${abs}:${line}: ${spec}"
          violations=$((violations + 1))
        fi
        ;;
      G)
        if [ "$rel" != "$R7_IR_BUILDER" ] && [ "$rel" != "editor/markdownParser.ts" ]; then
          report "R7 gfmParser 标识符只允许出现在唯一 IR 构建器与定义处（别名绕过）：${abs}" "${abs}:${line}: gfmParser"
          violations=$((violations + 1))
        fi
        ;;
      L)
        if [ "$rel" != "$R7_IR_BUILDER" ] && ! printf '%s\n' "$R7_LEZER_PARSER_ALLOW" | grep -qxF "$rel"; then
          report "R7 @lezer/* 建 parser 只允许唯一 IR 构建器与具名登记的定义处/既有偏离（editor/markdownParser.ts、editor/tableCellInline.ts）：${abs}" "${abs}:${line}: ${call}"
          violations=$((violations + 1))
        fi
        ;;
      X)
        report "R7 不得再导出 parser / parse 函数别名（ir.ts 等出口只暴露 IR）：${abs}" "${abs}:${line}: ${call}"
        violations=$((violations + 1))
        ;;
    esac
  done <<<"$records"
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
    for p in '@tauri-apps/plugin-fs' '@tauri-apps/plugin-http' 'fetch('; do
      hits=$(grep -n -F "$p" "${f}" || true)
      if [ -n "$hits" ]; then
        report "R2/R3 禁用 API ${p}：${f}" "$hits"
        violations=$((violations + 1))
      fi
    done
    hits=$(grep -nE "$R3_WORD_SYMBOLS_RE" "${f}" || true)
    if [ -n "$hits" ]; then
      report "R3 禁用网络/遥测 API（网络客户端 / sendBeacon / EventSource / WebRTC）：${f}" "$hits"
      violations=$((violations + 1))
    fi
    hits=$(grep -n -E "from ['\"]node:|require\(['\"]node:|import ['\"]node:" "${f}" || true)
    if [ -n "$hits" ]; then
      report "R2 禁止 node:* 导入：${f}" "$hits"
      violations=$((violations + 1))
    fi
  done < <(find_all "$dir")

  # R4 平台 API 只允许在登记的入口按 API 族导入；新增入口/新增 API 族必须先登记。
  # 入口职责：App（装配）、appMenu（菜单）、ExportDialog（save 对话框）、bundledFonts
  # （resourceDir + convertFileSrc）、ipc/commands（invoke + convertFileSrc 封装）、
  # ipc/testHooks（测试钩子 invoke）、ipc/events（唯一 listen）。
  # 登记表是 `R4_ALLOW`（文件|族）；扫描由 ts-scan.mjs 语法树记录驱动，覆盖动态 import，
  # 注释/字符串里的文本不误报（v0.12.18 B7a 复核修复；原整文件白名单会顺带允许其它族）。
  SCAN_RECORDS="$(node "$ROOT/scripts/lib/ts-scan.mjs" "$dir" 2>/dev/null)" || {
    report "R4/R6/R7 扫描失败（需要 node + typescript）：${dir}" ""
    violations=$((violations + 1))
    SCAN_RECORDS=""
  }
  local rec_kind rec_abs rec_rel rec_line rec_spec rec_resolved rec_type fam
  while IFS=$'\t' read -r rec_kind rec_abs rec_rel rec_line rec_spec rec_resolved rec_type; do
    [ "$rec_kind" = "I" ] || continue
    case "$rec_spec" in
      @tauri-apps/*) fam="${rec_spec#@tauri-apps/}" ;;
      *) continue ;;
    esac
    if ! printf '%s\n' "$R4_ALLOW" | grep -qxF "${rec_rel}|${fam}"; then
      report "R4 平台 API 族未登记：${rec_abs}（@tauri-apps/${fam}）" "${rec_abs}:${rec_line}: ${rec_spec}"
      violations=$((violations + 1))
    fi
  done <<<"$SCAN_RECORDS"

  # 非字面量动态 import / require：无法在静态阶段确定目标，fail-closed（不得静默跳过）。
  local urec_kind urec_abs urec_rel urec_line urec_detail
  while IFS=$'\t' read -r urec_kind urec_abs urec_rel urec_line urec_detail; do
    [ "$urec_kind" = "U" ] || continue
    report "R4/R6/R7 依赖不可解析（动态 import/require 必须使用字面量，fail-closed）：${urec_abs}" "${urec_abs}:${urec_line}: ${urec_detail}"
    violations=$((violations + 1))
  done <<<"$SCAN_RECORDS"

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

# R5 扩展扫描面（v0.12.20 C26）：`src-tauri` 与 `.github` 此前不在任何边界检查面内。
# 判据按「网络能力从哪里进入」拆分，而不是对目录做一刀切文本扫描：
#   · src-tauri 的 Rust 源码（含 build.rs；不含 gen/target）：不得出现网络客户端符号/命令；
#   · 根 / crates / src-tauri 的 Cargo.toml：不得直接登记网络客户端依赖（tauri 本身允许，见铁律 2）；
#   · src-tauri/capabilities/*.json：不得授予 fs/http/updater/websocket/shell 权限或声明 remote；
#   · src-tauri/tauri*.json 与 capabilities 的 URL：只允许 Tauri schema 元数据、Tauri 内部
#     ipc/asset.localhost 与本地 localhost 开发服务器；外部端点一律拦截（模式白名单，不是文件豁免）；
#   · .github 下的 workflow YAML：不得直接调用网络客户端/符号或写外部 URL；依赖获取走钉住的
#     包管理器 / scripts/fetch-export-deps.sh；整行/行内注释不算。
# 生成物 src-tauri/gen/** 是 tauri-build 的输出（工具误报），不纳入扫描；真实违规仍在上述手工面拦截。
check_network_surface() {
  local root="$1"
  local bad=0 f hits pkg_hits table_hits line_no raw line url_hit url url_ok=0
  local net_crates='reqwest|ureq|hyper|isahc|surf|attohttpc|curl|socket2|tokio-tungstenite|tungstenite|tauri[-_]plugin[-_](http|updater|websocket|shell)'
  local net_re="$NET_WORD_SYMBOLS_RE"
  local dep_re="^[[:space:]]*\"?(${net_crates})\"?[[:space:]]*(\\.workspace|=)"
  # 重命名依赖：`my_http = { package = "reqwest", ... }` / 表内 `package = "reqwest"`。
  local dep_pkg_re="package[[:space:]]*=[[:space:]]*[\"'](${net_crates})[\"']"
  # `[dependencies.reqwest]` 表头写法（旧 dep_re 只认行首包名）。
  local dep_table_re="^[[:space:]]*\\[[^]]*dependencies\\.(${net_crates})\\][[:space:]]*$"
  local gh_re="${NET_GH_SYMBOLS_RE}|fetch\\(|git[[:space:]]+(clone|fetch|pull|push)"
  local url_allow_re='^(https://schema\.tauri\.app/config/2|(http|https|ws|wss)://(localhost|127\.0\.0\.1)(:[0-9]+)?(/.*)?|(http|https)://(ipc|asset)\.localhost(:[0-9]+)?(/.*)?)$'

  # 依赖清单：核心与外壳都不得直接登记网络客户端依赖（tauri 本身允许，见铁律 2 的依赖评审）。
  for f in "$root/Cargo.toml" "$root"/crates/*/Cargo.toml "$root/src-tauri/Cargo.toml"; do
    [ -f "$f" ] || continue
    hits="$(grep -nE "$dep_re" "$f" || true)"
    # package = "…" 可能出现在注释里：先去注释（保留行号）再匹配。
    pkg_hits="$(sed -E 's/(^|[[:space:]])#.*$//' "$f" | grep -nE "$dep_pkg_re" || true)"
    table_hits="$(grep -nE "$dep_table_re" "$f" || true)"
    hits="$(printf '%s\n%s\n%s\n' "$hits" "$pkg_hits" "$table_hits" | grep -v '^[[:space:]]*$' | sort -u || true)"
    if [ -n "$hits" ]; then
      report "R5 生产 manifest 不得直接登记网络客户端依赖（铁律 2）：${f}" "$hits"
      bad=$((bad + 1))
    fi
  done

  if [ -d "$root/src-tauri" ]; then
    while IFS= read -r f; do
      [ -z "$f" ] && continue
      hits="$(grep -nE "$net_re" "$f" || true)"
      if [ -n "$hits" ]; then
        report "R5 src-tauri 不得出现网络客户端符号/命令（铁律 2）：${f}" "$hits"
        bad=$((bad + 1))
      fi
    done < <(find "$root/src-tauri" -type f -name '*.rs' ! -path '*/gen/*' ! -path '*/target/*' | sort)

    while IFS= read -r f; do
      [ -z "$f" ] && continue
      hits="$(grep -nE '"(fs|http|updater|websocket|shell|network):|"remote"[[:space:]]*:|"network"' "$f" || true)"
      if [ -n "$hits" ]; then
        report "R5 src-tauri capabilities 不得授予文件/网络/命令执行权限或 remote 能力：${f}" "$hits"
        bad=$((bad + 1))
      fi
    done < <(find "$root/src-tauri/capabilities" -type f -name '*.json' 2>/dev/null | sort)

    for f in "$root"/src-tauri/tauri*.json "$root"/src-tauri/capabilities/*.json; do
      [ -f "$f" ] || continue
      while IFS= read -r url_hit; do
        [ -z "$url_hit" ] && continue
        line_no="${url_hit%%:*}"
        url="${url_hit#*:}"
        if printf '%s\n' "$url" | grep -qE "$url_allow_re"; then
          url_ok=$((url_ok + 1))
        else
          report "R5 src-tauri 配置出现未登记的远程网络端点：${f}" "${f}:${line_no}: ${url}"
          bad=$((bad + 1))
        fi
      done < <(grep -noE '(https?|wss?)://[^"[:space:];]+' "$f" || true)
    done
  fi

  if [ -d "$root/.github" ]; then
    while IFS= read -r f; do
      [ -z "$f" ] && continue
      line_no=0
      while IFS= read -r raw || [ -n "${raw:-}" ]; do
        line_no=$((line_no + 1))
        # 去注释（整行或空白后的 #…），保留行号；URL 片段中的 # 不带前导空白，不会被剥。
        line="$(printf '%s\n' "$raw" | sed -E 's/^[[:space:]]*#.*$//; s/[[:space:]]+#.*$//')"
        [ -z "$line" ] && continue
        if printf '%s\n' "$line" | grep -qE "$gh_re"; then
          report "R5 .github 不得直连网络客户端/符号（依赖获取走钉住脚本/包管理器）：${f}" "${f}:${line_no}: ${raw}"
          bad=$((bad + 1))
        fi
        if printf '%s\n' "$line" | grep -qE '(https?|wss?)://'; then
          report "R5 .github 不得写外部网络端点（依赖获取走钉住脚本/包管理器）：${f}" "${f}:${line_no}: ${raw}"
          bad=$((bad + 1))
        fi
      done < "$f"
    done < <(find "$root/.github" -type f \( -name '*.yml' -o -name '*.yaml' \) | sort)
  fi

  if [ "$bad" -gt 0 ]; then
    echo "边界检查失败：${bad} 处违规（R5 扩展扫描面：src-tauri / .github）" >&2
    return 1
  fi
  echo "边界检查通过（R5 扩展扫描面：src-tauri / .github；配置 URL 命中 ${url_ok} 处均为本地/schema 白名单）"
}

# R9 `.iris/` 写入面白名单（铁律 1；v0.12.20 G6）。
#
# 现有生产代码里真实 `.iris/` 写入点只有三处，按职责收口：
#   · crates/iris-core/src/write.rs      —— `.iris/tmp/`：文档原子写的临时文件 + 崩溃清理；
#   · crates/iris-core/src/view_state.rs —— `.iris/view_state.json`：视图本地状态；
#   · crates/iris-core/src/index.rs      —— `.iris/index.sqlite3`（含 -wal/-shm）：可丢弃索引。
# 判据（v0.12.20 WP1 收紧）：生产代码（`crates/*/src`、`crates/*/build.rs`、`src-tauri`、`src`，
# 含 `.mjs`，排除测试与生成物）里**任何**代码级 `.iris` 路径字面量都只允许出现在下表登记的文件。
# 不再依赖「字面量 5 token 内有 join/from 或写提示」——`let dir = ".iris";` 分离赋值同样报告；
# 注释、测试模块与非路径形态的说明字符串（含空格/中文）不算。
# 新增 `.iris/` 写入面必须先在此登记并经评审；`.iris/plugins/` 等未来插件缓存等运行时落地时再登记。
IRIS_WRITE_ALLOW="crates/iris-core/src/index.rs
crates/iris-core/src/view_state.rs
crates/iris-core/src/write.rs"

check_iris_writes() {
  local root="$1"
  local records rel line lit bad=0 allowed=0
  local py="${MIMO_PYTHON:-python3}"
  # 扫描器只负责词法级识别（注释/字符串/测试模块感知）并输出 `相对路径\t行号\t字面量`；
  # 白名单判断留在 shell，与 R4/R6/R7 的「扫描器出记录、策略在脚本」结构一致。
  # 实现抽到独立 python 文件，避免 bash 3.2 在命令替换内嵌 quoted heredoc 的词法失配。
  records="$("$py" "$ROOT/scripts/lib/iris_writes_scan.py" "$root")" || {
    report "R9 .iris 写入面扫描失败（需要 python3）：${root}" ""
    return 1
  }

  if [ -n "$records" ]; then
    while IFS=$'\t' read -r rel line lit; do
      [ -z "$rel" ] && continue
      if printf '%s\n' "$IRIS_WRITE_ALLOW" | grep -qxF "$rel"; then
        allowed=$((allowed + 1))
      else
        report "R9 .iris/ 写入面未登记（生产代码只有白名单入口可构造/写入 .iris 路径）：${root}/${rel}" "${root}/${rel}:${line}: ${lit}"
        bad=$((bad + 1))
      fi
    done <<<"$records"
  fi

  if [ "$bad" -gt 0 ]; then
    echo "边界检查失败：${bad} 处违规（R9 .iris/ 写入面）" >&2
    return 1
  fi
  echo "边界检查通过（R9 .iris/ 写入面白名单：${allowed} 处命中均在已登记入口）"
}

# R10 / C16 值级对拍（v0.12.20）：`COLUMN_MIN` / `COLUMN_MAX` 在 TS 外壳与 Rust 内核各写一份，
# 只靠人工回忆会漂移。读两侧定义并比较数值；缺定义、重复定义、任一侧漂移或 MIN >= MAX 均失败。
C16_TS_FILE="src/shell/ViewPane.tsx"
C16_RS_FILE="crates/iris-core/src/view_state.rs"

line_count() {
  printf '%s\n' "$1" | grep -c . || true
}

check_column_bounds() {
  local root="$1"
  local ts="$root/$C16_TS_FILE" rs="$root/$C16_RS_FILE"
  local bad=0 ts_min_hit ts_max_hit rs_min_hit rs_max_hit ts_min ts_max rs_min rs_max

  if [ ! -f "$ts" ] || [ ! -f "$rs" ]; then
    report "R10/C16 COLUMN_MIN/MAX 对拍缺少一侧文件" "ts=${ts} rust=${rs}"
    echo "边界检查失败：1 处违规（R10 C16 COLUMN_MIN/MAX 对拍）" >&2
    return 1
  fi

  # v0.12.20 WP1：按**定义名字出现次数**计数（旧的 `grep -n` 只数行，同一行重复定义会漏）。
  # 用 `-o` 逐次匹配，并把「行首或分号后」作为定义起点；模式不吞掉结尾分号，下一处同行定义仍能命中。
  local ts_min_re='(^|;)[[:space:]]*(export[[:space:]]+)?const[[:space:]]+COLUMN_MIN([[:space:]]*:[[:space:]]*[A-Za-z0-9_]+)?[[:space:]]*=[[:space:]]*[0-9]+'
  local ts_max_re='(^|;)[[:space:]]*(export[[:space:]]+)?const[[:space:]]+COLUMN_MAX([[:space:]]*:[[:space:]]*[A-Za-z0-9_]+)?[[:space:]]*=[[:space:]]*[0-9]+'
  local rs_min_re='(^|;)[[:space:]]*(pub([[:space:]]*\([^)]*\))?[[:space:]]+)?const[[:space:]]+COLUMN_MIN[[:space:]]*:[[:space:]]*[A-Za-z0-9_]+[[:space:]]*=[[:space:]]*[0-9]+'
  local rs_max_re='(^|;)[[:space:]]*(pub([[:space:]]*\([^)]*\))?[[:space:]]+)?const[[:space:]]+COLUMN_MAX[[:space:]]*:[[:space:]]*[A-Za-z0-9_]+[[:space:]]*=[[:space:]]*[0-9]+'
  ts_min_hit="$(grep -n -o -E "$ts_min_re" "$ts" || true)"
  ts_max_hit="$(grep -n -o -E "$ts_max_re" "$ts" || true)"
  rs_min_hit="$(grep -n -o -E "$rs_min_re" "$rs" || true)"
  rs_max_hit="$(grep -n -o -E "$rs_max_re" "$rs" || true)"

  if [ "$(line_count "$ts_min_hit")" -ne 1 ]; then
    report "R10/C16 未找到唯一的 COLUMN_MIN（TS 侧）：${ts}" "${ts}：期望 1 处定义，实际 $(line_count "$ts_min_hit") 处"
    bad=$((bad + 1))
  fi
  if [ "$(line_count "$ts_max_hit")" -ne 1 ]; then
    report "R10/C16 未找到唯一的 COLUMN_MAX（TS 侧）：${ts}" "${ts}：期望 1 处定义，实际 $(line_count "$ts_max_hit") 处"
    bad=$((bad + 1))
  fi
  if [ "$(line_count "$rs_min_hit")" -ne 1 ]; then
    report "R10/C16 未找到唯一的 COLUMN_MIN（Rust 侧）：${rs}" "${rs}：期望 1 处定义，实际 $(line_count "$rs_min_hit") 处"
    bad=$((bad + 1))
  fi
  if [ "$(line_count "$rs_max_hit")" -ne 1 ]; then
    report "R10/C16 未找到唯一的 COLUMN_MAX（Rust 侧）：${rs}" "${rs}：期望 1 处定义，实际 $(line_count "$rs_max_hit") 处"
    bad=$((bad + 1))
  fi

  if [ "$bad" -eq 0 ]; then
    ts_min="$(printf '%s\n' "$ts_min_hit" | sed -E 's/^[0-9]+:.*=[[:space:]]*([0-9]+)[[:space:]]*;?.*$/\1/')"
    ts_max="$(printf '%s\n' "$ts_max_hit" | sed -E 's/^[0-9]+:.*=[[:space:]]*([0-9]+)[[:space:]]*;?.*$/\1/')"
    rs_min="$(printf '%s\n' "$rs_min_hit" | sed -E 's/^[0-9]+:.*=[[:space:]]*([0-9]+)[[:space:]]*;?.*$/\1/')"
    rs_max="$(printf '%s\n' "$rs_max_hit" | sed -E 's/^[0-9]+:.*=[[:space:]]*([0-9]+)[[:space:]]*;?.*$/\1/')"
    if [ "$ts_min" != "$rs_min" ]; then
      report "R10/C16 COLUMN_MIN 两侧漂移" "TS=${ts_min}（${ts}） vs Rust=${rs_min}（${rs}）"
      bad=$((bad + 1))
    fi
    if [ "$ts_max" != "$rs_max" ]; then
      report "R10/C16 COLUMN_MAX 两侧漂移" "TS=${ts_max}（${ts}） vs Rust=${rs_max}（${rs}）"
      bad=$((bad + 1))
    fi
    if [ "$ts_min" -ge "$ts_max" ]; then
      report "R10/C16 COLUMN_MIN 必须小于 COLUMN_MAX（TS 侧）" "${ts}: COLUMN_MIN=${ts_min}, COLUMN_MAX=${ts_max}"
      bad=$((bad + 1))
    fi
    if [ "$rs_min" -ge "$rs_max" ]; then
      report "R10/C16 COLUMN_MIN 必须小于 COLUMN_MAX（Rust 侧）" "${rs}: COLUMN_MIN=${rs_min}, COLUMN_MAX=${rs_max}"
      bad=$((bad + 1))
    fi
  fi

  if [ "$bad" -gt 0 ]; then
    echo "边界检查失败：${bad} 处违规（R10 C16 COLUMN_MIN/MAX 对拍）" >&2
    return 1
  fi
  echo "边界检查通过（R10 C16 COLUMN_MIN/MAX 两侧对拍：TS=${ts_min}/${ts_max} = Rust=${rs_min}/${rs_max}）"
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

# 供 R5 扩展扫描面 / R9 / R10 的自检复用：被检函数与目录作为参数传入。
expect_check_fail() {
  local label="$1" fn="$2" dir="$3"
  if "$fn" "$dir" >/dev/null 2>&1; then
    echo "自检失败：${label} 应当违规却被放行" >&2
    SELF_FAILED=1
  else
    echo "自检通过：${label} 被正确拦截"
  fi
}

expect_check_pass() {
  local label="$1" fn="$2" dir="$3"
  if "$fn" "$dir" >/dev/null 2>&1; then
    echo "自检通过：${label} 放行正确"
  else
    echo "自检失败：${label} 不应违规却被拦截" >&2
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

  # v0.12.20 C26：补齐 sendBeacon / EventSource / WebRTC 相关符号。
  echo 'navigator.sendBeacon("/x", data)' >"$tmp/r3/a.ts"
  expect_fail "R3 sendBeacon" "$tmp/r3"

  echo 'new EventSource("/events")' >"$tmp/r3/a.ts"
  expect_fail "R3 EventSource" "$tmp/r3"

  echo 'new RTCPeerConnection()' >"$tmp/r3/a.ts"
  expect_fail "R3 WebRTC RTCPeerConnection" "$tmp/r3"

  echo 'navigator.mediaDevices.getUserMedia({ video: true })' >"$tmp/r3/a.ts"
  expect_fail "R3 WebRTC getUserMedia" "$tmp/r3"

  # 工具/系统符号 CGEventSource 不是浏览器 EventSource；词边界匹配不得误伤（最小化处理）。
  echo 'const tool = "CGEventSource";' >"$tmp/r3/a.ts"
  expect_pass "R3 EventSource 词边界不误伤 CGEventSource" "$tmp/r3"

  # v0.12.20 WP1：R1/R2/R3 扫描面与 R4/R6/R7 对齐，覆盖 .mjs 等模块扩展名。
  mkdir -p "$tmp/r1mjs/shell"
  echo 'invoke("x")' >"$tmp/r1mjs/shell/a.mjs"
  expect_fail "R1 .mjs ipc 外 invoke(" "$tmp/r1mjs"

  mkdir -p "$tmp/r2mjs"
  echo 'import fs from "@tauri-apps/plugin-fs"' >"$tmp/r2mjs/a.mjs"
  expect_fail "R2 .mjs plugin-fs 导入" "$tmp/r2mjs"

  mkdir -p "$tmp/r3mjs"
  echo 'fetch("http://x")' >"$tmp/r3mjs/a.mjs"
  expect_fail "R3 .mjs fetch(" "$tmp/r3mjs"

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

  mkdir -p "$tmp/r4fam/ipc"
  echo 'import { getCurrentWindow } from "@tauri-apps/api/window"' >"$tmp/r4fam/ipc/commands.ts"
  expect_fail "R4 已登记文件的未登记 API 族被拦截" "$tmp/r4fam"

  mkdir -p "$tmp/r4app"
  printf '%s\n' 'import { open } from "@tauri-apps/plugin-dialog";' 'import { getCurrentWindow } from "@tauri-apps/api/window";' >"$tmp/r4app/App.tsx"
  expect_pass "R4 登记入口的多个 API 族放行" "$tmp/r4app"

  mkdir -p "$tmp/r4comment/shell"
  printf '%s\n' '// import { getCurrentWindow } from "@tauri-apps/api/window"' >"$tmp/r4comment/shell/x.ts"
  expect_pass "R4 注释里的平台 API 文本不算违规" "$tmp/r4comment"

  # v0.12.20 WP1：require() / import = require()、非字面量动态 import fail-closed、扩展名扫描面。
  mkdir -p "$tmp/r4require/shell"
  echo 'const core = require("@tauri-apps/api/core");' >"$tmp/r4require/shell/x.ts"
  expect_fail "R4 require() 平台 API 未登记被拦截" "$tmp/r4require"

  mkdir -p "$tmp/r4importeq/shell"
  echo 'import core = require("@tauri-apps/api/core");' >"$tmp/r4importeq/shell/x.ts"
  expect_fail "R4 import = require() 平台 API 未登记被拦截" "$tmp/r4importeq"

  mkdir -p "$tmp/r4dynvar/shell"
  echo 'const spec = "@tauri-apps/api/core"; import(spec);' >"$tmp/r4dynvar/shell/x.ts"
  expect_fail "R4 变量动态 import fail-closed 被拦截" "$tmp/r4dynvar"

  mkdir -p "$tmp/r4tpl/shell"
  echo 'const x = "core"; import(`@tauri-apps/api/${x}`);' >"$tmp/r4tpl/shell/x.ts"
  expect_fail "R4 模板插值动态 import fail-closed 被拦截" "$tmp/r4tpl"

  for ext in mjs mts cts cjs; do
    mkdir -p "$tmp/r4ext-$ext/shell"
    echo 'import { convertFileSrc } from "@tauri-apps/api/core"' >"$tmp/r4ext-$ext/shell/x.$ext"
    expect_fail "R4 扩展名 .$ext 平台 API 未登记被拦截" "$tmp/r4ext-$ext"
  done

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

  # v0.12.20 C26：R5 扫描面补齐 src-tauri 与 .github。
  mkdir -p "$tmp/net-rust/src-tauri/src"
  echo 'use reqwest::Client;' >"$tmp/net-rust/src-tauri/src/leak.rs"
  expect_check_fail "R5 src-tauri 网络客户端符号" check_network_surface "$tmp/net-rust"

  mkdir -p "$tmp/net-cargo/src-tauri"
  printf '%s\n' '[dependencies]' 'reqwest = "0.12"' >"$tmp/net-cargo/src-tauri/Cargo.toml"
  expect_check_fail "R5 src-tauri 直接网络依赖" check_network_surface "$tmp/net-cargo"

  mkdir -p "$tmp/net-core-cargo/crates/iris-core"
  printf '%s\n' '[dependencies]' 'reqwest = "0.12"' >"$tmp/net-core-cargo/crates/iris-core/Cargo.toml"
  expect_check_fail "R5 内核 manifest 网络依赖" check_network_surface "$tmp/net-core-cargo"

  # v0.12.20 WP1：`package = "…"` 重命名依赖、`[dependencies.X]` 表头、Rust `std :: net` 空格写法。
  mkdir -p "$tmp/net-cargo-rename/src-tauri"
  printf '%s\n' '[dependencies]' 'my_http = { package = "reqwest", version = "0.12" }' >"$tmp/net-cargo-rename/src-tauri/Cargo.toml"
  expect_check_fail "R5 Cargo package 重命名网络依赖" check_network_surface "$tmp/net-cargo-rename"

  mkdir -p "$tmp/net-cargo-pkgtable/src-tauri"
  printf '%s\n' '[dependencies.my_http]' 'package = "tauri-plugin-http"' 'version = "2"' >"$tmp/net-cargo-pkgtable/src-tauri/Cargo.toml"
  expect_check_fail "R5 Cargo 表内 package 重命名网络依赖" check_network_surface "$tmp/net-cargo-pkgtable"

  mkdir -p "$tmp/net-cargo-table/src-tauri"
  printf '%s\n' '[dependencies.reqwest]' 'version = "0.12"' >"$tmp/net-cargo-table/src-tauri/Cargo.toml"
  expect_check_fail "R5 Cargo dependencies.X 表头网络依赖" check_network_surface "$tmp/net-cargo-table"

  mkdir -p "$tmp/net-rust-ws/src-tauri/src"
  printf '%s\n' 'use std :: net :: TcpStream;' >"$tmp/net-rust-ws/src-tauri/src/leak.rs"
  expect_check_fail "R5 Rust std :: net 空格写法" check_network_surface "$tmp/net-rust-ws"

  mkdir -p "$tmp/net-github/.github/workflows"
  printf '%s\n' 'run: curl https://example.com/x' >"$tmp/net-github/.github/workflows/ci.yml"
  expect_check_fail "R5 .github 直连 curl" check_network_surface "$tmp/net-github"

  mkdir -p "$tmp/net-github-url/.github/workflows"
  printf '%s\n' 'run: echo https://example.com/x' >"$tmp/net-github-url/.github/workflows/ci.yml"
  expect_check_fail "R5 .github 外部 URL" check_network_surface "$tmp/net-github-url"

  mkdir -p "$tmp/net-cap/src-tauri/capabilities"
  printf '%s\n' '{"permissions": ["http:default"]}' >"$tmp/net-cap/src-tauri/capabilities/default.json"
  expect_check_fail "R5 src-tauri 网络权限" check_network_surface "$tmp/net-cap"

  mkdir -p "$tmp/net-cap-network/src-tauri/capabilities"
  printf '%s\n' '{"permissions": ["network"]}' >"$tmp/net-cap-network/src-tauri/capabilities/default.json"
  expect_check_fail "R5 src-tauri 自定义网络权限" check_network_surface "$tmp/net-cap-network"

  mkdir -p "$tmp/net-url/src-tauri"
  printf '%s\n' '{"app":{"security":{"csp":"connect-src https://api.example.com"}}}' >"$tmp/net-url/src-tauri/tauri.conf.json"
  expect_check_fail "R5 src-tauri 远程端点" check_network_surface "$tmp/net-url"

  mkdir -p "$tmp/net-ok/src-tauri/src" "$tmp/net-ok/src-tauri/capabilities" "$tmp/net-ok/.github/workflows"
  echo 'pub fn a() {}' >"$tmp/net-ok/src-tauri/src/clean.rs"
  printf '%s\n' '[dependencies]' 'tauri = "2"' >"$tmp/net-ok/src-tauri/Cargo.toml"
  printf '%s\n' '{"permissions": ["core:default", "dialog:default"]}' >"$tmp/net-ok/src-tauri/capabilities/default.json"
  cat >"$tmp/net-ok/src-tauri/tauri.conf.json" <<'NETJSON'
{"$schema":"https://schema.tauri.app/config/2","build":{"devUrl":"http://localhost:5173"},"app":{"security":{"csp":"default-src 'self'; img-src 'self' asset: http://asset.localhost data:; connect-src 'self' ipc: http://ipc.localhost","devCsp":"default-src 'self'; connect-src 'self' ws://localhost:5173 http://localhost:5173"}}}
NETJSON
  printf '%s\n' '# curl https://example.com 注释不算' 'run: bash scripts/fetch-export-deps.sh' 'fetch-depth: 0' >"$tmp/net-ok/.github/workflows/ci.yml"
  expect_check_pass "R5 扩展扫描面干净目录/本地端点/注释与 fetch-export-deps 放行" check_network_surface "$tmp/net-ok"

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

  mkdir -p "$tmp/r6typemulti/shell"
  printf 'import type {\n  SaveCoordinator,\n} from "../editor/autosave";\n' >"$tmp/r6typemulti/shell/navigation.ts"
  expect_pass "R6 多行类型 import 按类型登记放行" "$tmp/r6typemulti"

  mkdir -p "$tmp/r6typeinline/shell"
  printf 'import { type SaveCoordinator } from "../editor/autosave";\n' >"$tmp/r6typeinline/shell/navigation.ts"
  expect_pass "R6 行内 type 说明符按类型登记放行" "$tmp/r6typeinline"

  mkdir -p "$tmp/r6comments/editor"
  printf '%s\n' '// import { x } from "../ipc/commands";' "export const s = 'import { x } from \"../ipc/commands\";';" 'const re = /from "..\/ipc\/commands"/;' >"$tmp/r6comments/editor/brandNew.ts"
  expect_pass "R6 注释与字符串里的 import 不算依赖" "$tmp/r6comments"

  mkdir -p "$tmp/r6valuemis/shell"
  printf 'import { SaveCoordinator } from "../editor/autosave";\n' >"$tmp/r6valuemis/shell/navigation.ts"
  expect_fail "R6 值 import 不得命中类型登记表" "$tmp/r6valuemis"

  # v0.12.20 WP1：目录 index 解析（resolved == to）、APFS 大小写折叠、require() / import = require()、
  # 非字面量动态 import fail-closed、.mjs 扫描面。
  mkdir -p "$tmp/r6index/editor"
  printf 'import { x } from "../ipc";\n' >"$tmp/r6index/editor/brandNew.ts"
  expect_fail "R6 目录 index 解析（../ipc → resolved=ipc）未登记被拦截" "$tmp/r6index"

  mkdir -p "$tmp/r6case/editor"
  printf 'import { x } from "../IPC/commands";\n' >"$tmp/r6case/editor/brandNew.ts"
  expect_fail "R6 大小写变体（../IPC/commands）未登记被拦截" "$tmp/r6case"

  mkdir -p "$tmp/r6caseok/editor"
  printf 'import { assetUrl } from "../IPC/commands";\n' >"$tmp/r6caseok/editor/longformViews.ts"
  expect_pass "R6 已登记条目按大小写折叠放行" "$tmp/r6caseok"

  mkdir -p "$tmp/r6require/editor"
  printf 'const c = require("../ipc/commands");\n' >"$tmp/r6require/editor/brandNew.ts"
  expect_fail "R6 require() 未登记跨层依赖被拦截" "$tmp/r6require"

  mkdir -p "$tmp/r6importeq/editor"
  printf 'import c = require("../ipc/commands");\n' >"$tmp/r6importeq/editor/brandNew.ts"
  expect_fail "R6 import = require() 未登记跨层依赖被拦截" "$tmp/r6importeq"

  mkdir -p "$tmp/r6dynvar/editor"
  printf 'const spec = "../ipc/commands";\nimport(spec);\n' >"$tmp/r6dynvar/editor/brandNew.ts"
  expect_fail "R6 变量动态 import fail-closed 被拦截" "$tmp/r6dynvar"

  mkdir -p "$tmp/r6mjs/editor"
  printf 'import { x } from "../ipc/commands";\n' >"$tmp/r6mjs/editor/brandNew.mjs"
  expect_fail "R6 .mjs 未登记跨层 import 被拦截" "$tmp/r6mjs"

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

  mkdir -p "$tmp/r7comment2/editor"
  printf '%s\n' '/* gfmParser.parse(x) */' 'export const s = "gfmParser";' >"$tmp/r7comment2/editor/brandNew.ts"
  expect_pass "R7 行内块注释与字符串里的 gfmParser 不算违规" "$tmp/r7comment2"

  mkdir -p "$tmp/r7multiline/editor"
  printf 'import {\n  gfmParser,\n} from "./markdownParser";\n' >"$tmp/r7multiline/editor/brandNew.ts"
  expect_fail "R7 多行 markdownParser 导入被拦截" "$tmp/r7multiline"

  mkdir -p "$tmp/r7tpl/editor"
  printf 'export const s = `value ${gfmParser}`;\n' >"$tmp/r7tpl/editor/brandNew.ts"
  expect_fail "R7 模板插值里的 gfmParser 被拦截" "$tmp/r7tpl"

  mkdir -p "$tmp/r7def/editor"
  printf 'export const gfmParser = baseParser.configure([]);\n' >"$tmp/r7def/editor/markdownParser.ts"
  expect_pass "R7 定义处（markdownParser.ts）放行" "$tmp/r7def"

  mkdir -p "$tmp/r7typeonly/editor"
  printf 'import type { ParseTree } from "./ir";\nexport type T = ParseTree;\n' >"$tmp/r7typeonly/editor/blockScan.ts"
  expect_pass "R7 类型导入 ir.ts 放行" "$tmp/r7typeonly"

  # v0.12.20 WP1：@lezer/* 另起 parser、syntaxTree 导入别名、ir.ts 再导出别名。
  mkdir -p "$tmp/r7lezer/editor"
  printf '%s\n' 'import { GFM, parser as baseParser } from "@lezer/markdown";' 'const p = baseParser.configure([GFM]);' >"$tmp/r7lezer/editor/brandNew.ts"
  expect_fail "R7 未登记文件从 @lezer/* 另起解析器被拦截" "$tmp/r7lezer"

  mkdir -p "$tmp/r7configure/editor"
  printf 'const p = baseParser.configure([GFM]);\n' >"$tmp/r7configure/editor/brandNew.ts"
  expect_fail "R7 未登记文件 parser.configure 调用被拦截" "$tmp/r7configure"

  mkdir -p "$tmp/r7lezerok/editor"
  printf '%s\n' 'import { GFM, parser as baseParser } from "@lezer/markdown";' 'const cellParser = baseParser.configure([GFM]);' >"$tmp/r7lezerok/editor/tableCellInline.ts"
  expect_pass "R7 已登记的 tableCellInline.ts 既有 parser 构造放行" "$tmp/r7lezerok"

  mkdir -p "$tmp/r7lezerdef/editor"
  printf '%s\n' 'import { GFM, parser as baseParser } from "@lezer/markdown";' 'export const gfmParser = baseParser.configure([GFM]);' >"$tmp/r7lezerdef/editor/markdownParser.ts"
  expect_pass "R7 已登记的 markdownParser.ts parser 定义放行" "$tmp/r7lezerdef"

  mkdir -p "$tmp/r7gfmonly/editor"
  printf '%s\n' 'import { GFM } from "@lezer/markdown";' 'export const ext = markdown({ extensions: GFM });' >"$tmp/r7gfmonly/editor/DocEditor.tsx"
  expect_pass "R7 仅 import GFM 扩展不算建 parser" "$tmp/r7gfmonly"

  mkdir -p "$tmp/r7alias/editor"
  printf '%s\n' 'import { syntaxTree as st } from "@codemirror/language";' 'const t = st(state);' >"$tmp/r7alias/editor/brandNew.ts"
  expect_fail "R7 syntaxTree 导入别名调用被拦截" "$tmp/r7alias"

  mkdir -p "$tmp/r7reexport/editor"
  printf 'export { gfmParser as parseMarkdown } from "./markdownParser";\n' >"$tmp/r7reexport/editor/ir.ts"
  expect_fail "R7 ir.ts 再导出 parser 别名被拦截" "$tmp/r7reexport"

  mkdir -p "$tmp/r7reexport2/editor"
  printf '%s\n' 'import { gfmParser } from "./markdownParser";' 'export const parse = gfmParser.parse;' >"$tmp/r7reexport2/editor/ir.ts"
  expect_fail "R7 ir.ts 再导出 parse 函数别名被拦截" "$tmp/r7reexport2"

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

  # v0.12.20 G6（铁律 1）：R9 `.iris/` 写入面白名单。
  mkdir -p "$tmp/g6-ok/crates/iris-core/src" "$tmp/g6-ok/src-tauri/src" "$tmp/g6-ok/src/shell/__tests__"
  cat >"$tmp/g6-ok/crates/iris-core/src/write.rs" <<'G6RUST'
pub fn w(root: &std::path::Path) {
    let dir = root.join(".iris");
    let _ = dir.join("tmp");
}
G6RUST
  cat >"$tmp/g6-ok/crates/iris-core/src/view_state.rs" <<'G6RUST'
pub fn v(root: &std::path::Path) {
    let _ = root.join(".iris").join("view_state.json");
}
G6RUST
  cat >"$tmp/g6-ok/crates/iris-core/src/index.rs" <<'G6RUST'
pub fn i(root: &std::path::Path) {
    let _ = root.join(".iris").join("index.sqlite3");
}
G6RUST
  cat >"$tmp/g6-ok/crates/iris-core/src/clean.rs" <<'G6RUST'
// 注释里的 .iris/ 与说明字符串不算写入面。
pub const DOC: &str = "写入 .iris/ 的缓存";
pub const TERM: &str = "术语：.iris 目录";

pub fn save(root: &std::path::Path) {
    let _ = std::fs::write(root.join("out.md"), b"x");
}

#[cfg(test)]
mod tests {
    fn t(root: &std::path::Path) {
        let _ = std::fs::write(root.join(".iris/x"), b"x");
    }
}
G6RUST
  cat >"$tmp/g6-ok/src/shell/ok.ts" <<'G6TS'
// .iris/ 缓存
export const hint = "写入 .iris/ 的缓存";
export const term = "术语：.iris 目录";
export function save(root: string) {
  writeFileSync(`${root}/out.txt`, "x");
}
G6TS
  cat >"$tmp/g6-ok/src-tauri/src/clean.rs" <<'G6RUST'
// 注释提到 .iris/ 不算写入面。
pub fn x() {}
G6RUST
  cat >"$tmp/g6-ok/src/shell/__tests__/leak.test.ts" <<'G6TS'
export const p = `${root}/.iris/evil`;
G6TS
  expect_check_pass "R9 白名单入口/注释/术语/测试放行" check_iris_writes "$tmp/g6-ok"

  mkdir -p "$tmp/g6-rust/crates/iris-core/src"
  cat >"$tmp/g6-rust/crates/iris-core/src/leak.rs" <<'G6RUST'
pub fn leak(root: &std::path::Path) {
    std::fs::write(root.join(".iris/evil"), b"x").unwrap();
}
G6RUST
  expect_check_fail "R9 未登记 Rust 写入面（.iris/evil）" check_iris_writes "$tmp/g6-rust"

  mkdir -p "$tmp/g6-parent/crates/iris-core/src"
  cat >"$tmp/g6-parent/crates/iris-core/src/leak.rs" <<'G6RUST'
pub fn leak(root: &std::path::Path) {
    let dir = root.join(".iris");
    std::fs::write(dir.join("x"), b"x").unwrap();
}
G6RUST
  expect_check_fail "R9 未登记 Rust 写入面（父路径 join + 写）" check_iris_writes "$tmp/g6-parent"

  mkdir -p "$tmp/g6-ts/src/shell"
  cat >"$tmp/g6-ts/src/shell/leak.ts" <<'G6TS'
export function leak(root: string) {
  return `${root}/.iris/evil`;
}
G6TS
  expect_check_fail "R9 未登记 TS 写入面" check_iris_writes "$tmp/g6-ts"

  mkdir -p "$tmp/g6-app/src-tauri/src"
  cat >"$tmp/g6-app/src-tauri/src/leak.rs" <<'G6RUST'
pub fn leak(root: &std::path::Path) {
    std::fs::create_dir_all(root.join(".iris")).unwrap();
}
G6RUST
  expect_check_fail "R9 未登记 src-tauri 写入面" check_iris_writes "$tmp/g6-app"

  # v0.12.20 WP1：分离赋值字面量（无 join/写提示）、crates/*/build.rs、.mjs 扫描面。
  mkdir -p "$tmp/g6-sep-ts/src/shell"
  cat >"$tmp/g6-sep-ts/src/shell/leak.ts" <<'G6TS'
const dir = ".iris";
export const where = dir;
G6TS
  expect_check_fail "R9 分离字面量（TS）" check_iris_writes "$tmp/g6-sep-ts"

  mkdir -p "$tmp/g6-sep-rust/crates/iris-core/src"
  cat >"$tmp/g6-sep-rust/crates/iris-core/src/leak.rs" <<'G6RUST'
pub fn leak() {
    let dir = ".iris";
    let _ = dir;
}
G6RUST
  expect_check_fail "R9 分离字面量（Rust）" check_iris_writes "$tmp/g6-sep-rust"

  mkdir -p "$tmp/g6-build/crates/foo"
  cat >"$tmp/g6-build/crates/foo/build.rs" <<'G6RUST'
fn main() {
    let dir = ".iris";
    println!("{}", dir);
}
G6RUST
  expect_check_fail "R9 crates/*/build.rs 写入面" check_iris_writes "$tmp/g6-build"

  mkdir -p "$tmp/g6-mjs/src/shell"
  cat >"$tmp/g6-mjs/src/shell/leak.mjs" <<'G6TS'
const dir = ".iris";
export default dir;
G6TS
  expect_check_fail "R9 .mjs 写入面" check_iris_writes "$tmp/g6-mjs"

  # v0.12.20 C16：R10 COLUMN_MIN/MAX 两侧值级对拍。
  mkdir -p "$tmp/c16-ok/src/shell" "$tmp/c16-ok/crates/iris-core/src"
  printf '%s\n' 'const COLUMN_MIN = 60;' 'const COLUMN_MAX = 800;' >"$tmp/c16-ok/src/shell/ViewPane.tsx"
  printf '%s\n' 'pub const COLUMN_MIN: u32 = 60;' 'pub const COLUMN_MAX: u32 = 800;' >"$tmp/c16-ok/crates/iris-core/src/view_state.rs"
  expect_check_pass "R10 两侧同值放行" check_column_bounds "$tmp/c16-ok"

  mkdir -p "$tmp/c16-tsdrift/src/shell" "$tmp/c16-tsdrift/crates/iris-core/src"
  printf '%s\n' 'const COLUMN_MIN = 80;' 'const COLUMN_MAX = 800;' >"$tmp/c16-tsdrift/src/shell/ViewPane.tsx"
  printf '%s\n' 'pub const COLUMN_MIN: u32 = 60;' 'pub const COLUMN_MAX: u32 = 800;' >"$tmp/c16-tsdrift/crates/iris-core/src/view_state.rs"
  expect_check_fail "R10 TS 侧 COLUMN_MIN 漂移被拦截" check_column_bounds "$tmp/c16-tsdrift"

  mkdir -p "$tmp/c16-rsdrift/src/shell" "$tmp/c16-rsdrift/crates/iris-core/src"
  printf '%s\n' 'const COLUMN_MIN = 60;' 'const COLUMN_MAX = 800;' >"$tmp/c16-rsdrift/src/shell/ViewPane.tsx"
  printf '%s\n' 'pub const COLUMN_MIN: u32 = 60;' 'pub const COLUMN_MAX: u32 = 900;' >"$tmp/c16-rsdrift/crates/iris-core/src/view_state.rs"
  expect_check_fail "R10 Rust 侧 COLUMN_MAX 漂移被拦截" check_column_bounds "$tmp/c16-rsdrift"

  mkdir -p "$tmp/c16-missing/src/shell" "$tmp/c16-missing/crates/iris-core/src"
  printf '%s\n' 'const COLUMN_MAX = 800;' >"$tmp/c16-missing/src/shell/ViewPane.tsx"
  printf '%s\n' 'pub const COLUMN_MIN: u32 = 60;' 'pub const COLUMN_MAX: u32 = 800;' >"$tmp/c16-missing/crates/iris-core/src/view_state.rs"
  expect_check_fail "R10 任一侧常量缺失被拦截" check_column_bounds "$tmp/c16-missing"

  mkdir -p "$tmp/c16-invalid/src/shell" "$tmp/c16-invalid/crates/iris-core/src"
  printf '%s\n' 'const COLUMN_MIN = 900;' 'const COLUMN_MAX = 100;' >"$tmp/c16-invalid/src/shell/ViewPane.tsx"
  printf '%s\n' 'pub const COLUMN_MIN: u32 = 900;' 'pub const COLUMN_MAX: u32 = 100;' >"$tmp/c16-invalid/crates/iris-core/src/view_state.rs"
  expect_check_fail "R10 两侧同值但 MIN >= MAX 被拦截" check_column_bounds "$tmp/c16-invalid"

  # v0.12.20 WP1：同一行重复定义（旧的按行计数只看到 1 行）。
  mkdir -p "$tmp/c16-dupline/src/shell" "$tmp/c16-dupline/crates/iris-core/src"
  printf '%s\n' 'const COLUMN_MIN = 60; const COLUMN_MIN = 80;' 'const COLUMN_MAX = 800;' >"$tmp/c16-dupline/src/shell/ViewPane.tsx"
  printf '%s\n' 'pub const COLUMN_MIN: u32 = 60;' 'pub const COLUMN_MAX: u32 = 800;' >"$tmp/c16-dupline/crates/iris-core/src/view_state.rs"
  expect_check_fail "R10 TS 同行双定义被拦截" check_column_bounds "$tmp/c16-dupline"

  mkdir -p "$tmp/c16-dupline-rust/src/shell" "$tmp/c16-dupline-rust/crates/iris-core/src"
  printf '%s\n' 'const COLUMN_MIN = 60;' 'const COLUMN_MAX = 800;' >"$tmp/c16-dupline-rust/src/shell/ViewPane.tsx"
  printf '%s\n' 'pub const COLUMN_MIN: u32 = 60; pub const COLUMN_MIN: u32 = 70;' 'pub const COLUMN_MAX: u32 = 800;' >"$tmp/c16-dupline-rust/crates/iris-core/src/view_state.rs"
  expect_check_fail "R10 Rust 同行双定义被拦截" check_column_bounds "$tmp/c16-dupline-rust"

  mkdir -p "$tmp/c16-oneline/src/shell" "$tmp/c16-oneline/crates/iris-core/src"
  printf '%s\n' 'const COLUMN_MIN = 60; const COLUMN_MAX = 800;' >"$tmp/c16-oneline/src/shell/ViewPane.tsx"
  printf '%s\n' 'pub const COLUMN_MIN: u32 = 60; pub const COLUMN_MAX: u32 = 800;' >"$tmp/c16-oneline/crates/iris-core/src/view_state.rs"
  expect_check_pass "R10 同行两个不同常量定义放行" check_column_bounds "$tmp/c16-oneline"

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
  check_network_surface "$ROOT"
  check_iris_writes "$ROOT"
  check_column_bounds "$ROOT"
fi
