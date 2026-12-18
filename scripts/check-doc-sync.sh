#!/usr/bin/env bash
# 文档同步门禁（v0.5.0；v0.7.1 起「当前里程碑」变量化，历史里程碑档案豁免）。
#
# v0.4.0 收口时 README.md / docs/README.md / docs/platforms.md 三份入口文档
# 自 S0 起从未同步（仍写 spec v0.26、「M2 S0 待评审确认」），而验收矩阵 S6-5
# 「文档同步」标 PASS。本脚本把「入口文档必须与 spec/阶段状态一致」变成门禁：
#
# 1. spec.md 头部版本号必须出现在入口文档与**当前里程碑**入口/计划文档中
#    （README.md、docs/README.md、$CURRENT_MILESTONE_DIR/README.md、plan.md、hardening.md）；
#    且当前里程碑两份文档的「契约行」必须指向当前 spec 版本（1b）
# 2. 入口与当前里程碑文档不得停留在已完成的里程碑状态
#    （"S0 施工中" / "分支待从 main 新建" / "待评审确认" 等过期措辞）
# 3. docs/m2/results.md 必须有「合入与 tag」章节（曾有三处指向不存在的 §4）
# 4. 归档文档必须带归档 banner（docs/README.md 维护规则 8；含 docs/m3/archive）
#    —— v0.11.18：规则 3/4 随 M0–M3f 档案删除（维护规则 8 改「历史即删，不归档」）失效，已移除。
# 5. 已合入的版本分支不得写成活分支
# 6. 契约指针行（6a：spec.md 紧邻版本）与引用块/表格行的 `spec vX.YY`（6b）
#    必须等于当前版本
# 28. v1.0.0 与阶段序列解绑（ADR-0053）：§1.3 的 v1.0.0 行不得写回版本分支、
#    §2 两个标题与该行须标「未立项」、AGENTS 铁律 11 锚点须在、禁止把阶段进度
#    绑定到 v1.0.0 的措辞
#
# **当前里程碑**由下面的 CURRENT_MILESTONE_DIR 单一变量决定（v0.7.1 起）。
# 历史里程碑（m1a / m1b / m2 / m3 / m3c / m3d）的入口、计划、验收、结果档案写的是**当时**的
# spec 版本，那是历史事实，**不得**被要求等于当前版本——docs/README.md 维护规则 8
# 「历史不重写」。v0.7.0 曾为过规则 6a 改写了 docs/m3/acceptance.md:5 的版本号，
# 正是本变量要根治的问题：作用域跟着里程碑走，而不是把历史档案拖到当前版本。
#
# 用法：bash scripts/check-doc-sync.sh [--self-test | --help]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FAILED=0

# 当前里程碑目录（相对仓库根）。里程碑收口后改为下一个，**不要**把历史里程碑加回来。
# v0.12.20（reopen）：M5.5 的删档前置条件（DoD「文档/门禁全绿」）此前不成立——
# commit 层两个门禁脚本在 macOS bash 3.2 下无法解析、CI 三条分支全红、behavior 与
# 视觉回归未跑。docs/m5 已恢复，验收与修复进行中；全绿后再按维护规则 8 删除并置空。
# 空字符串即「无里程碑」fail-closed 模式：仍校验入口文档与通用规则，但
# 若 docs/m* 阶段目录残留则判失败，且不允许把空值当作根目录（见 check()）。
CURRENT_MILESTONE_DIR="docs/m5"

usage() {
  cat <<'EOF'
用法：bash scripts/check-doc-sync.sh [--self-test | --help]
  --self-test  在临时假仓库上验证每条规则都能拦截对应的坏状态
  --help       显示本帮助
规则：1) spec 版本号一致性  1b) 当前里程碑契约行
      2) 过期阶段措辞
      5) 已合入的版本分支不得写成活分支
      6) 契约指针行（spec.md 紧邻版本）与引用块/表格行的 `spec vX.YY` 必须等于当前版本
      7) 命令注册表 ↔ commands.md（id/可见性/参数/里程碑 + 公共命令术语黑名单）
      8) spec §3.5 ↔ §6 双向完整性  9) 导出依赖版本三处对拍  10) mock 命令桩 ↔ 注册表
      25) 事件登记 ↔ commands.md  26) 命令面板必填参数归类  27) roadmap §1.3 分支状态 ↔ git tag
      28) v1.0.0 与阶段序列解绑（ADR-0053）
      28a) 只读 IPC 表 ↔ main.rs handler  28b) 事件桥 ↔ 事件表 ↔ 前端订阅  28c) registry ↔ execute 臂
当前里程碑由脚本内 CURRENT_MILESTONE_DIR 决定；历史里程碑档案不参与 1/1b/2/5/6。
当前无活跃里程碑时该变量为空（fail-closed：残留 docs/m* 目录会被判失败）。
EOF
}

fail() {
  echo "文档同步检查失败：$1" >&2
  FAILED=1
}

# 已收口阶段的过期措辞：命中即说明文档停在旧状态。
# 新里程碑开工时按需增删（每条都必须在 --self-test 里有对应拦截用例）。
STALE_PATTERNS=(
  '待评审确认'
  '规划完成，待分步施工文档评审'
  'S0 施工中'
  '分支待从'
)

stale_regex() {
  local IFS='|'
  printf '%s' "${STALE_PATTERNS[*]}"
}

# —— 7) 命令注册表 ↔ docs/commands.md（铁律 9）——
# 此前不存在这个门禁：commands.md:27 与 commands.rs:274 已实际不一致而 28 步全绿。
# 判据：id 集合相等（「计划中」表排除）、可见性、参数名与必填、里程碑；
# 公共命令的 description 另做术语黑名单（内部命令在 v0.10.2 后会从面板隐藏）。
check_registry_sync() {
  local root="$1"
  local reg="$root/crates/iris-core/src/commands.rs"
  local doc="$root/docs/commands.md"
  [ -f "$reg" ] || return 0
  [ -f "$doc" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule7 "$reg" "$doc")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 7 · $line"; done <<<"$out"; }
}

# —— 8) spec §3.5 ↔ §6 完整性（v0.10.1）——
# 此前零覆盖：§6 声明的修订可能在正文不存在（--sidebar-w），正文的「必须」条款
# 可能不在 §6 登记（区域线相邻性）。
check_spec_sections() {
  local root="$1"
  local spec="$root/docs/spec.md"
  [ -f "$spec" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule8 "$spec")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 8 · $line"; done <<<"$out"; }
}

# —— 9) 导出依赖版本三处对拍（v0.10.1）——
check_export_pins() {
  local root="$1"
  local pins="$root/scripts/export-pins.json"
  local mod="$root/crates/iris-core/src/export/mod.rs"
  local cargo="$root/crates/iris-core/Cargo.toml"
  [ -f "$pins" ] || return 0
  [ -f "$mod" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule9 "$pins" "$mod" "$cargo")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 9 · $line"; done <<<"$out"; }
}

# —— 10) 视觉回归 mock 的命令桩必须镜像注册表（v0.10.1）——
# 视觉基线的命令面板来自 mock-ipc.mjs 的 COMMANDS 桩；桩与注册表脱节时，
# 基线对「命令文案」这一层永久失效（v0.10.0 实测 3/7 条标题不一致）。
# 方案里称「设计规则 23」；与规则 7 共用注册表解析，放同一脚本避免两套解析器漂移。
check_mock_commands() {
  local root="$1"
  local reg="$root/crates/iris-core/src/commands.rs"
  local mock="$root/scripts/visual-regression/mock-ipc.mjs"
  [ -f "$reg" ] || return 0
  [ -f "$mock" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule10 "$reg" "$mock")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 10 · $line"; done <<<"$out"; }
}

# —— 11) 事件登记 ↔ commands.md 对拍（M4/规则 25）——
# KernelEvent 变体（event.rs）与 commands.md 事件表必须一一对应；
# 漂移 = 事件契约分裂（前端监听 / IPC 桥 / 文档三方不一致）。
check_event_registry() {
  local root="$1"
  local event_rs="$root/crates/iris-core/src/event.rs"
  local cmd_md="$root/docs/commands.md"
  [ -f "$event_rs" ] || return 0
  [ -f "$cmd_md" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule11 "$event_rs" "$cmd_md")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 25 · $line"; done <<<"$out"; }
}

# —— 12) 命令面板的必填参数命令必须归类（M4/规则 26）——
# 命令面板隐藏「点了必报错」的命令（缺必填参数且 runCommand 没有专属分支）。这个分类
# 此前只靠 `PALETTE_HIDDEN_IDS` 硬编码，新增命令忘了归类就是一条死入口——v0.11.0 的
# `doc.delete` 即是（ADR-0037 还声明「⌘K 命令面板」是它的入口之一）。
#
# 判据：注册表里**每条有必填参数**的命令，必须出现在
# `PALETTE_HIDDEN_IDS` / `PALETTE_DIALOG_IDS` / `HOST_UI_INTERNAL` 三者之一。
# 注意不能简单「有必填参数就隐藏」：doc.create / doc.rename / doc.move / view.create /
# export.docx 都有必填参数，却都能由面板弹对话框补齐。
check_palette_classification() {
  local root="$1"
  [ -f "$root/crates/iris-core/src/commands.rs" ] || return 0
  [ -f "$root/src/shell/commandPaletteModel.ts" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule26 "$root")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 26 · $line"; done <<<"$out"; }
}

# —— 13) roadmap §1.3 的分支状态 ↔ git tag 事实（M4/规则 27）——
# docs/README 维护规则 10「状态行与 tag 一致」自 v0.9.1 成文，但**没有任何门禁**——
# v0.11.4 审计发现 roadmap.md:78/:82/:90 仍写「v0.9.1 未合入、未打 tag」「v0.10.0 进行中」，
# 而两者都已在 2026-12-10 合入并打 tag。这是规则 10 成文后的**第二次同型复发**
# （上次方向相反：tag 没有、文档写「待验收合入」）。
#
# 判据只覆盖 roadmap §1.3 版本表的**分支名列**（机器可解析的表格）；docs/README.md 与
# 根 README.md 的散文状态行不在范围——解析散文必然脆弱。
#   · 「已合入 / tag 保留」 ⇒ `git tag --list vX.Y.Z` 必须非空
#   · 「未合入 / 未打 tag」 ⇒ tag 必须不存在
#   · 「进行中」            ⇒ tag 必须**不存在**（v0.11.18 补：v0.11.17 曾在打 tag 后仍写
#     「进行中」——本规则的反向同型复发。分支状态拿不到不假，但 tag 存在是硬事实，
#     「进行中 + tag 已存在」必是状态行过期）
check_status_lines() {
  local root="$1"
  [ -f "$root/docs/roadmap.md" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  git -C "$root" rev-parse --git-dir >/dev/null 2>&1 || return 0
  # 浅克隆没有 tag，规则会全线误报「标为已合入但仓库里没有 tag」。ci.yml 用
  # `fetch-depth: 0`（完整历史 + tag），本地与其它 workflow 若为浅克隆则跳过并提示。
  if [ "$(git -C "$root" rev-parse --is-shallow-repository 2>/dev/null)" = "true" ]; then
    echo "跳过规则 27：浅克隆无 tag（需 fetch-depth: 0）" >&2
    return 0
  fi
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule27 "$root")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 27 · $line"; done <<<"$out"; }
}

# —— 14) v1.0.0 与阶段序列解绑（ADR-0053；纯文档批次）——
#
# 判据（全部机械可解析，不解析散文语义）：
#   · roadmap §1.3 必须保留 v1.0.0 行；其分支名列**不得**写回 `branch-v1.0.0`，
#     整行须含「未立项」
#   · roadmap §2 的 `### v1.0` 与 `### v1.1` 两个标题须各含「未立项」
#   · 根 AGENTS.md 须含铁律 11 的锚点串（防铁律被删）
#   · 根入口文档 + 递归 docs/**/*.md（排除 decisions.md / debt.md / 任何 evidence/ 目录）
#     不得出现把阶段进度绑定到 v1.0.0 的措辞：`v1.0.0 待开|进行中`、`终点是 v1.0.0`、
#     `进入 v1.0.0`（负向 lookbehind 放行「不以 / 尚未 / 仍未 / 无法 / 未 / 没有 /
#     不再进入 v1.0.0」等否定式）、`下一站|下一步|升级到|交付|启动 + v1.0.0`
#   · roadmap 的 `| v1.0.0 |` 行与 platforms 表格行解析容忍前导空白与列数变化
#   · 缺 roadmap.md 或 python3 即失败（fail-closed）
# 立项时按 ADR-0053 的可逆性条款撤销本规则（不在本脚本里做隐式豁免）。
check_v1_decoupling() {
  local root="$1"
  # fail-closed：边界文档或 python3 缺失即判失败（删文件不能规避规则）。
  [ -f "$root/docs/roadmap.md" ] || { fail "规则 28：缺少 docs/roadmap.md"; return 0; }
  command -v python3 >/dev/null 2>&1 || { fail "规则 28：缺少 python3"; return 0; }
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule28 "$root" "${CURRENT_MILESTONE_DIR:-}")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 28 · $line"; done <<<"$out"; }
}

# —— 15) G20 三项机械对拍（v0.12.18 B7a；挂进既有步骤，不新增 28 步）——
#
# 此前新增一条只读 IPC / 一个事件 / 一条命令要改 5 处（main.rs handler、ipc.rs 事件桥、
# commands.rs 注册表与 execute 臂、docs/commands.md、前端订阅），没有任何机械对拍：
#
#   28a 只读 IPC 表（+ 测试专用 IPC 表）↔ main.rs 的 `generate_handler!` 列表
#   28b ipc.rs 事件桥的逻辑事件名与 payload 键 ↔ commands.md 事件表；前端 `listenKernel("…")`
#       订阅名必须是文档事件表的子集（不要求全订阅）
#   28c commands.rs 的 `registry()` id 集合 ↔ `execute` 的 `match id` 臂字面量（按 `|` 拆分）
check_ipc_handlers() {
  local root="$1"
  # fail-closed：源文件或 python3 缺失即判失败（删文件不能规避规则）。
  [ -f "$root/src-tauri/src/main.rs" ] || { fail "规则 28a：缺少 src-tauri/src/main.rs"; return 0; }
  [ -f "$root/docs/commands.md" ] || { fail "规则 28a：缺少 docs/commands.md"; return 0; }
  command -v python3 >/dev/null 2>&1 || { fail "规则 28a：缺少 python3"; return 0; }
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule28a "$root")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 28a · $line"; done <<<"$out"; }
}

check_event_bridge() {
  local root="$1"
  # fail-closed：源文件或 python3 缺失即判失败（删文件不能规避规则）。
  [ -f "$root/src-tauri/src/ipc.rs" ] || { fail "规则 28b：缺少 src-tauri/src/ipc.rs"; return 0; }
  [ -f "$root/docs/commands.md" ] || { fail "规则 28b：缺少 docs/commands.md"; return 0; }
  command -v python3 >/dev/null 2>&1 || { fail "规则 28b：缺少 python3"; return 0; }
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule28b "$root")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 28b · $line"; done <<<"$out"; }
}

check_registry_execute() {
  local root="$1"
  # fail-closed：源文件或 python3 缺失即判失败（删文件不能规避规则）。
  [ -f "$root/crates/iris-core/src/commands.rs" ] || { fail "规则 28c：缺少 crates/iris-core/src/commands.rs"; return 0; }
  command -v python3 >/dev/null 2>&1 || { fail "规则 28c：缺少 python3"; return 0; }
  local out
  out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" rule28c "$root")" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 28c · $line"; done <<<"$out"; }
}

check() {
  local root="$1"
  FAILED=0   # 每次调用独立计数（自检会连续跑多轮）
  local spec="$root/docs/spec.md"
  [ -f "$spec" ] || {
    echo "缺少 $spec" >&2
    return 1
  }

  local spec_version
  spec_version="$(sed -n '3s/^> *\(v[0-9.]*\).*/\1/p' "$spec")"
  [ -n "$spec_version" ] || {
    echo "无法从 spec.md 第 3 行解析版本号" >&2
    return 1
  }

  local cur
  if [ -n "$CURRENT_MILESTONE_DIR" ]; then
    cur="$root/$CURRENT_MILESTONE_DIR"
  else
    cur="$root"
    local stale_milestone
    stale_milestone="$(find "$root/docs" -maxdepth 1 -type d -name 'm*' -print 2>/dev/null | head -1 || true)"
    if [ -n "$stale_milestone" ]; then
      fail "无里程碑模式：CURRENT_MILESTONE_DIR 为空，但残留阶段目录 ${stale_milestone#"$root"/}（按维护规则 8 删除过期阶段档案）"
    fi
  fi

  # spec 版本号一致性：入口文档 + 当前里程碑入口/计划文档
  # （缺失则跳过；历史里程碑与归档文档不在此列）
  local -a spec_docs=(
    "$root/docs/README.md"
    "$root/README.md"
    "$cur/README.md"
    "$cur/plan.md"
    "$cur/hardening.md"
  )
  # 过期阶段措辞：入口文档（含 platforms）+ 当前里程碑入口/计划文档
  local -a stale_docs=(
    "$root/README.md"
    "$root/docs/README.md"
    "$root/docs/platforms.md"
    "$cur/README.md"
    "$cur/plan.md"
    "$cur/hardening.md"
  )

  # 1) spec 版本号必须出现在上述文档里
  local entry
  for entry in "${spec_docs[@]}"; do
    [ -f "$entry" ] || continue
    if ! grep -qF "$spec_version" "$entry"; then
      fail "$entry 未提及 spec 版本 ${spec_version}（spec.md 头部为 ${spec_version}）"
    fi
  done

  # 1b) 当前里程碑文档的「契约行」必须指向当前 spec 版本。
  # 只看「文中出现过当前版本」会漏掉 plan.md 这类：别处提到 v0.34、契约行仍写 v0.31。
  local line
  for entry in "$cur/README.md" "$cur/plan.md"; do
    [ -f "$entry" ] || continue
    while IFS= read -r line; do
      case "$line" in
        *spec.md*v[0-9]*)
          if ! printf '%s' "$line" | grep -qF "$spec_version"; then
            fail "$entry 的契约行未指向当前 spec 版本 ${spec_version}：$line"
          fi
          ;;
      esac
    done < <(grep -n 'spec\.md' "$entry" || true)
  done

  # 2) 不得停留在已完成里程碑的中间状态
  local regex hit
  regex="$(stale_regex)"
  for entry in "${stale_docs[@]}"; do
    [ -f "$entry" ] || continue
    hit="$(grep -nE "$regex" "$entry" | head -1 || true)"
    if [ -n "$hit" ]; then
      fail "$entry 仍写着已过期的阶段状态：$hit"
    fi
  done

  # 5) 已合入的版本分支不得写成「活分支」
  #
  # AGENTS.md：「合入并打 tag 后删除同名版本分支」。分支删了而文档仍写「分支 vX.Y.Z（自
  # main 新建）」就是过期状态——此前 STALE_PATTERNS 只有 4 条硬编码措辞，抓不到这类
  # 「分支已删但文档仍写分支存在」。判据：当前里程碑 README/plan 的分支行若写
  # 「自 main 新建」/「从 main 新建」且该版本已在 roadmap §1.3 标为已合入，即失败。
  #
  # 必须遍历**全部**已合入版本：初版用 `head -1` 只取第一个（v0.4.0），于是对真实仓库里
  # 的 v0.5.0 漏判——docs/m3/README.md:4 恰恰写着「M3 主体分支 `v0.5.0`（自 `main` 新建…）」，
  # 正是该拦的形态。门禁存在但打不中，与假自检同类。
  local merged_versions
  merged_versions="$(grep -oE '\| v[0-9]+\.[0-9]+\.[0-9]+ \|[^|]*\|[^|]*已合入' "$root/docs/roadmap.md" 2>/dev/null |
    sed -E 's/^\| (v[0-9.]+) .*/\1/' || true)"
  if [ -n "$merged_versions" ]; then
    local ver entry hit
    while IFS= read -r ver; do
      [ -z "$ver" ] && continue
      for entry in "$cur/README.md" "$cur/plan.md"; do
        [ -f "$entry" ] || continue
        # v0.9.1 起分支名带 branch- 前缀；旧行仍是裸名，两种形态都要能拦
        hit="$(grep -nE "分支 \`?(branch-)?${ver}\`?[^。]*(自|从) \`?main\`? 新建" "$entry" | head -1 || true)"
        if [ -n "$hit" ]; then
          fail "$entry 把已合入并删除的分支 ${ver} 写成活分支：$hit"
        fi
      done
    done <<<"$merged_versions"
  fi

  # 6) 「契约指针行」必须指向当前 spec 版本。
  #
  # 规则 1 只要求文档**任意处**含当前版本，抓不到「某一行过期」——v0.5.2 实测：
  # docs/README.md:11 已是 v0.40（规则 1 通过），而同文件 :26 的 M3 里程碑行仍写
  # spec v0.38；docs/m3/acceptance.md:5 仍写（v0.38）；docs/design/README.md:3 与 :143
  # 仍写 v0.37。四处漂移全部活过全绿门禁。
  #
  # 判据分两式（都用探针在真实仓库上验过命中面，零误报）：
  #   6a) 契约指针行 = 同一行内 `spec.md` 后 20 个非数字字符内紧跟 `vX.YY`
  #       （`[spec](../spec.md)（v0.38）`、`[spec §3.5](../spec.md) 视觉契约（v0.37）`）
  #   6b) 入口与当前里程碑文档里的 `spec vX.YY` 形态，**且只看引用块（`>`）与表格行
  #       （`|`）**——正文 bullet 里的步骤记录（`- **A4 文档**：spec v0.37 补 §3.5 紧凑档`）
  #       写的是**当时**的版本，属历史事实，不该被要求等于当前版本。
  #       （根 README 的 `- 状态：… spec vX.YY` 也是 bullet，但该文件只有这一处 spec
  #        版本引用，规则 1「任意处含当前版本」已覆盖它。）
  #
  # 范围只限**入口 + 当前里程碑 + 设计基线**（下方 CONTRACT_DOCS / SPECV_DOCS）：
  # 历史里程碑（m1a/m1b/m2/m3）的入口、计划、验收、结果档案写的是**当时**的 spec 版本，
  # 那是历史事实，不该被要求等于当前版本；archive/ 与 evidence/ 同理。
  local -a contract_docs=(
    "$root/README.md"
    "$root/docs/README.md"
    "$cur/README.md"
    "$cur/plan.md"
    "$cur/hardening.md"
    "$cur/acceptance.md"
    "$root/docs/design/README.md"
  )
  local -a specv_docs=(
    "$root/README.md"
    "$root/docs/README.md"
    "$cur/README.md"
    "$cur/plan.md"
  )
  local bare_version="${spec_version#v}"
  for entry in "${contract_docs[@]}"; do
    [ -f "$entry" ] || continue
    while IFS= read -r line; do
      local ver
      ver="$(printf '%s' "$line" | sed -n 's/.*spec\.md[^0-9]\{0,20\}v\([0-9][0-9.]*\).*/\1/p')"
      [ -n "$ver" ] || continue
      if [ "$ver" != "$bare_version" ]; then
        fail "$entry 的契约指针行未指向当前 spec ${spec_version}（写的是 v${ver}）：$line"
      fi
    done < <(grep -n 'spec\.md' "$entry" || true)
  done
  for entry in "${specv_docs[@]}"; do
    [ -f "$entry" ] || continue
    while IFS= read -r line; do
      local body ver
      body="${line#*:}"
      case "$body" in
        '>'* | '|'*) ;;
        *) continue ;;
      esac
      ver="$(printf '%s' "$body" | sed -n 's/.*spec v\([0-9][0-9.]*\).*/\1/p')"
      [ -n "$ver" ] || continue
      if [ "$ver" != "$bare_version" ]; then
        fail "$entry 的 spec 版本声明未指向当前 ${spec_version}（写的是 v${ver}）：$body"
      fi
    done < <(grep -n 'spec v[0-9]' "$entry" || true)
  done

  # 7) 命令注册表 ↔ docs/commands.md（铁律 9；v0.10.1 新增）
  check_registry_sync "$root"
  # 8) spec §3.5 ↔ §6 双向完整性（v0.10.1 新增）
  check_spec_sections "$root"
  # 9) 导出依赖版本三处对拍（v0.10.1 新增）
  check_export_pins "$root"
  # 10) 视觉回归 mock 的命令桩 ↔ 注册表（v0.10.1 新增）
  check_mock_commands "$root"
  check_event_registry "$root"
  # 12) 命令面板的必填参数命令必须归类（v0.11.4 新增）
  check_palette_classification "$root"
  # 13) roadmap §1.3 分支状态 ↔ git tag（v0.11.4 新增；维护规则 10 此前无门禁）
  check_status_lines "$root"
  # 14) v1.0.0 与阶段序列解绑（ADR-0053）
  check_v1_decoupling "$root"
  # 15) G20 三项机械对拍（v0.12.18 B7a）
  check_ipc_handlers "$root"
  check_event_bridge "$root"
  check_registry_execute "$root"

  # （v0.11.18：原规则 4「归档 banner」随维护规则 8 改「历史即删，不归档」移除——
  #   归档目录与历史里程碑目录已整体删除，规则失去检查面，留着即死代码。）

  if [ "$FAILED" -eq 0 ]; then
    echo "文档同步检查通过（spec ${spec_version}）"
  fi
  return "$FAILED"
}

# 写一份「一致状态」的假仓库；每条规则各改一处再断言被拦截。
# 历史里程碑（docs/m3）故意写**旧** spec 版本（v9.90），用于证明历史档案豁免。
reset_tree() { # reset_tree <根>
  local tmp="$1"
  rm -rf "$tmp/docs" "$tmp/src-tauri" "$tmp/crates" "$tmp/src"
  mkdir -p "$tmp/docs/m3" "$tmp/docs/m3c" "$tmp/$CURRENT_MILESTONE_DIR"
  # 与真实 spec.md 同构：第 1 行标题、第 2 行空行、第 3 行版本行
  printf '# 设计规约\n\n> v9.99 · 2026-12-04 · 状态：冻结\n' >"$tmp/docs/spec.md"
  printf '# docs\n\n| [spec.md](spec.md) | 契约（v9.99） |\n' >"$tmp/docs/README.md"
  printf '# root\n\n- spec v9.99\n- 当前阶段入口：M3d（v0.8.0）S0–S2 完成\n' >"$tmp/README.md"
  printf '# platforms\n\n> 交付状态：v0.7.1 施工中\n' >"$tmp/docs/platforms.md"
  printf '# roadmap\n\n### 1.3 版本与里程碑映射\n\n| 产品版本 | 阶段 | 分支名 |\n|---|---|---|\n| v0.5.0 | M3 | `v0.5.0`（已合入，tag 保留） |\n| v1.0.0 | macOS 发布（未立项） | 未立项，不由 0.x 序列推导 |\n\n## 2. 发布标准\n\n### v1.0 · macOS（未立项）\n\n### v1.1 · Windows（未立项）\n' >"$tmp/docs/roadmap.md"
  printf '# AGENTS\n\n## 铁律\n\n11. 阶段收口不构成 v1.0.0 准入：v1.0.0 与 v1.1 未立项。\n' >"$tmp/AGENTS.md"
  # 历史里程碑：旧 spec 版本，必须放行
  printf '# m3 入口\n\n> **归档说明**：历史记录\n> 状态：S0–S7 完成（spec v9.90）\n> 契约：[spec.md](../spec.md)（v9.90）\n> 分支：`v0.5.0`\n' >"$tmp/docs/m3/README.md"
  printf '# m3 计划\n\n> **归档说明**：历史记录\n> 契约：[spec.md](../spec.md)（v9.90）· 分支：`v0.5.0`\n' >"$tmp/docs/m3/plan.md"
  printf '# M3 验收\n\n> **归档说明**：历史记录\n> 基线：`v0.5.0` · 契约：[spec](../spec.md)（v9.90）· [commands](../commands.md)\n' >"$tmp/docs/m3/acceptance.md"
  # v0.8.0 起 M3c 也是历史里程碑：同样写「当时」的 spec 版本，必须放行
  printf '# m3c 入口\n\n> **归档说明**：历史记录\n> 状态：v0.7.0–v0.7.4 已合入（spec v9.90）\n> 契约：[spec.md](../spec.md)（v9.90）\n> 分支：`v0.7.4`\n' >"$tmp/docs/m3c/README.md"
  printf '# m3c 计划\n\n> **归档说明**：历史记录\n> 契约：[spec.md](../spec.md)（v9.90）· 分支：`v0.7.4`\n' >"$tmp/docs/m3c/plan.md"
  printf '# M3c 验收\n\n> **归档说明**：历史记录\n> 基线：`v0.7.4` · 契约：[spec](../spec.md)（v9.90）· [commands](../commands.md)\n' >"$tmp/docs/m3c/acceptance.md"
  # 当前里程碑：必须指向当前 spec
  printf '# m3d 入口\n\n> 状态：S0–S2 完成（spec v9.99）\n> 契约：[spec.md](../spec.md)（v9.99）\n> 分支：`v0.8.0`\n' >"$tmp/$CURRENT_MILESTONE_DIR/README.md"
  printf '# m3d 计划\n\n> 契约：[spec.md](../spec.md)（v9.99）· 分支：`v0.8.0`\n' >"$tmp/$CURRENT_MILESTONE_DIR/plan.md"
  printf '# M3d 验收\n\n> 基线：`v0.8.0` · 契约：[spec](../spec.md)（v9.99）· [commands](../commands.md)\n' >"$tmp/$CURRENT_MILESTONE_DIR/acceptance.md"
  printf '# M3d 结果\n\n## 1. 性能基线\n' >"$tmp/$CURRENT_MILESTONE_DIR/results.md"
  mkdir -p "$tmp/docs/design"
  printf '# 砚\n\n> 依据 [spec §3.5](../spec.md) 视觉契约（v9.99）\n' >"$tmp/docs/design/README.md"

  # 规则 7/10/28a/28b/28c 的基线夹具：最小的一致状态。
  # 28a/28b/28c 已改为 fail-closed（缺源文件即失败），所以「一致状态」必须自带
  # 这些源文件——否则期望放行的用例会因缺文件而失败，或负向用例因别的原因失败。
  mkdir -p "$tmp/src-tauri/src" "$tmp/crates/iris-core/src"
  cat >"$tmp/docs/commands.md" <<'MD'
## 命令目录（初版）

| ID | 参数 | 作用 | 可见性 | 里程碑 |
|---|---|---|---|---|
| `app.about` | — | 关于 | 公共 | M0 |

说明：自检夹具。

## 只读 IPC（不注册为命令）

| IPC | 参数 | 作用 | 里程碑 |
|---|---|---|---|
| `doc_read` | relPath | 读取文档 | M0 |

## 测试专用 IPC（仅 `IRIS_TEST_HOOK=1` 时可用）

| IPC | 参数 | 作用 | 里程碑 |
|---|---|---|---|
| `test_marker` | step | 标记 | M0 测试 |

## 事件（初版）

| 事件 | 载荷 | 说明 |
|---|---|---|
| `doc.changed` | relPath | 文档变更 |
MD
  cat >"$tmp/src-tauri/src/main.rs" <<'RS'
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            ipc::doc_read,
            ipc::test_marker
        ])
        .run(tauri::generate_context!())
        .expect("error while running Iris");
}
RS
  cat >"$tmp/src-tauri/src/ipc.rs" <<'RS'
pub fn attach_event_bridge(app_handle: tauri::AppHandle) {
    let sink = move |ev: KernelEvent| {
        let (name, payload) = match &ev {
            KernelEvent::DocChanged { rel_path } => (
                "doc.changed",
                serde_json::json!({ "relPath": rel_path }),
            ),
        };
        let _ = app_handle.emit("iris:kernel", serde_json::json!({ "name": name, "payload": payload }));
    };
}
RS
  cat >"$tmp/crates/iris-core/src/commands.rs" <<'RS'
pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.about".into(),
            title: "关于".into(),
            description: "关于".into(),
            visibility: CommandVisibility::Public,
            milestone: "M0".into(),
            params: vec![],
        },
    ]
}

pub fn execute(session: &mut Session, id: &str) -> Result<Value, CoreError> {
    match id {
        "app.about" => Ok(serde_json::json!({})),
        _ => Err(CoreError::NotImplemented),
    }
}
RS
}

self_test() {
  local tmp
  local saved_milestone="$CURRENT_MILESTONE_DIR"
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  # 自检与真实里程碑模式无关：进入时**无条件**把夹具里程碑固定为 docs/m3d
  # （保存原值，结束前恢复）。真实仓库的 docs/m5 或空值都不应影响夹具结果；
  # 无里程碑 fail-closed 另有专门用例（见本函数末尾），那里再临时置空。
  CURRENT_MILESTONE_DIR="docs/m3d"
  reset_tree "$tmp"

  expect() { # expect <说明> <pass|fail>
    local label="$1" want="$2" got
    if check "$tmp" >/dev/null 2>&1; then got=pass; else got=fail; fi
    if [ "$got" = "$want" ]; then
      echo "自检通过：${label}（${got}）"
    else
      echo "自检失败：${label}（期望 ${want}，实际 ${got}）" >&2
      exit 1
    fi
  }

  # 直接调某一条规则（不经过 check 汇总），按 FAILED 断言拦截/放行。
  expect_fn() { # expect_fn <说明> <函数名> <目录> <pass|fail>
    local label="$1" fn="$2" root="$3" want="$4" got
    FAILED=0
    "$fn" "$root" >/dev/null 2>&1 || true
    if [ "$FAILED" -eq 0 ]; then got=pass; else got=fail; fi
    if [ "$got" = "$want" ]; then
      echo "自检通过：${label}（${got}）"
    else
      echo "自检失败：${label}（期望 ${want}，实际 ${got}）" >&2
      exit 1
    fi
  }

  # 在 PATH 里拿掉 python3，验证规则仍然 fail-closed（不能因缺解释器而放行）。
  expect_no_python3() { # expect_no_python3 <说明> <函数名> <目录>
    local label="$1" fn="$2" root="$3" got saved_path="$PATH"
    PATH="$tmp/nopy"
    FAILED=0
    "$fn" "$root" >/dev/null 2>&1 || true
    got="$FAILED"
    PATH="$saved_path"
    if [ "$got" -eq 1 ]; then
      echo "自检通过：${label}（fail）"
    else
      echo "自检失败：${label}（期望 fail，实际 pass）" >&2
      exit 1
    fi
  }
  mkdir -p "$tmp/nopy"

  local cur="$tmp/$CURRENT_MILESTONE_DIR"

  # 基线：一致状态放行（历史里程碑写旧版本也放行）
  expect "一致状态放行（含历史里程碑旧 spec 版本）" pass

  # 规则 1：spec 版本号
  printf '# docs\n\n| [spec.md](spec.md) | 契约（v0.26） |\n' >"$tmp/docs/README.md"
  expect "入口文档 spec 版本号过期被拦截" fail
  reset_tree "$tmp"
  printf '# m3d 入口\n\n> 状态：S0–S2 完成（spec v9.99）\n> 契约：[spec.md](../spec.md)（v0.31）\n> 分支：`v0.8.0`\n' >"$cur/README.md"
  expect "当前里程碑 README spec 版本号过期被拦截" fail
  reset_tree "$tmp"
  printf '# m3d 计划\n\n> 契约：[spec.md](../spec.md)（v0.31 起）· 分支：`v0.8.0`\n' >"$cur/plan.md"
  expect "当前里程碑 plan spec 版本号过期被拦截" fail

  reset_tree "$tmp"
  printf '# m3d 计划\n\n> 契约：[spec.md](../spec.md)（v0.31 起）· 分支：`v0.8.0`\n> S2 见 s2 实施记录 §7（spec v9.99）\n' >"$cur/plan.md"
  expect "当前里程碑 plan 契约行 spec 版本过期被拦截" fail

  # 规则 6a：契约指针行（spec.md 紧邻版本）——用 1b 不覆盖的文件，才能证明是 6a 在拦
  reset_tree "$tmp"
  printf '# M3d 验收\n\n> 基线：`v0.8.0` · 契约：[spec](../spec.md)（v9.98）· [commands](../commands.md)\n' >"$cur/acceptance.md"
  expect "规则 6a 当前里程碑 acceptance.md 契约指针行过期被拦截" fail
  reset_tree "$tmp"
  printf '# 砚\n\n> 依据 [spec §3.5](../spec.md) 视觉契约（v9.98）\n' >"$tmp/docs/design/README.md"
  expect "规则 6a design/README.md 契约指针行过期被拦截" fail

  # 规则 6a 正向：历史里程碑验收档案写「当时」的 spec 版本，必须放行（v0.7.1 修）
  reset_tree "$tmp"
  printf '# M3 验收\n\n> **归档说明**：历史记录\n> 基线：`v0.5.0` · 契约：[spec](../spec.md)（v9.90）· [commands](../commands.md)\n' >"$tmp/docs/m3/acceptance.md"
  expect "规则 6a 历史里程碑 acceptance.md 旧 spec 版本放行" pass
  reset_tree "$tmp"
  printf '# m3 入口\n\n> **归档说明**：历史记录\n> 状态：S0–S7 完成（spec v9.90）\n> 契约：[spec.md](../spec.md)（v9.90）\n> 分支：`v0.5.0`\n' >"$tmp/docs/m3/README.md"
  expect "规则 1/1b/6a 历史里程碑 README 旧 spec 版本放行" pass
  # v0.8.0：M3c 收口为历史里程碑后，其档案同样豁免
  reset_tree "$tmp"
  printf '# M3c 验收\n\n> **归档说明**：历史记录\n> 基线：`v0.7.4` · 契约：[spec](../spec.md)（v9.90）· [commands](../commands.md)\n' >"$tmp/docs/m3c/acceptance.md"
  expect "规则 6a 历史里程碑 m3c acceptance.md 旧 spec 版本放行" pass
  reset_tree "$tmp"
  printf '# m3c 入口\n\n> **归档说明**：历史记录\n> 状态：v0.7.0–v0.7.4 已合入（spec v9.90）\n> 契约：[spec.md](../spec.md)（v9.90）\n> 分支：`v0.7.4`\n' >"$tmp/docs/m3c/README.md"
  expect "规则 1/1b/6a 历史里程碑 m3c README 旧 spec 版本放行" pass

  # 规则 6b：引用块 / 表格行里的 `spec vX.YY`
  reset_tree "$tmp"
  printf '# m3d 入口\n\n> 状态：S0–S2 完成（spec v9.98）\n> 契约：[spec.md](../spec.md)（v9.99）\n> 分支：`v0.8.0`\n' >"$cur/README.md"
  expect "规则 6b 引用块 spec 版本声明过期被拦截" fail
  reset_tree "$tmp"
  printf '# docs\n\n| [spec.md](spec.md) | 契约（v9.99） |\n| M3d | spec v9.98 |\n' >"$tmp/docs/README.md"
  expect "规则 6b 表格行 spec 版本声明过期被拦截" fail

  # 规则 6b 正向：正文 bullet 的步骤记录写「当时」的版本，必须放行
  reset_tree "$tmp"
  printf '# m3d 计划\n\n> 契约：[spec.md](../spec.md)（v9.99）· 分支：`v0.8.0`\n\n- **A4 文档**：spec v9.98 补 §3.5 紧凑档\n' >"$cur/plan.md"
  expect "规则 6b 历史步骤记录 bullet 放行" pass

  # 规则 2：过期阶段措辞
  reset_tree "$tmp"
  printf '# root\n\n- spec v9.99\n- 当前阶段入口：M3d（v0.8.0）S0 施工中\n' >"$tmp/README.md"
  expect "根 README「S0 施工中」被拦截" fail
  reset_tree "$tmp"
  printf '# m3d 入口\n\n> 契约：[spec.md](../spec.md)（v9.99）\n> 分支待从 `main` 新建 `v0.8.0`\n' >"$cur/README.md"
  expect "当前里程碑 README「分支待从 main 新建」被拦截" fail
  reset_tree "$tmp"
  printf '# m3d 计划\n\n> 契约：[spec.md](../spec.md)（v9.99）\n> S3 交付完成，待评审确认\n' >"$cur/plan.md"
  expect "当前里程碑 plan「待评审确认」被拦截" fail
  reset_tree "$tmp"
  printf '# platforms\n\n> 交付状态：规划完成，待分步施工文档评审\n' >"$tmp/docs/platforms.md"
  expect "docs/platforms.md「规划完成，待分步施工文档评审」被拦截" fail
  # 规则 2 正向：历史里程碑的过期措辞不再拦截（作用域已迁走）
  reset_tree "$tmp"
  printf '# m3 入口\n\n> **归档说明**：历史记录\n> 契约：[spec.md](../spec.md)（v9.90）\n> S3 交付完成，待评审确认\n' >"$tmp/docs/m3/README.md"
  expect "规则 2 历史里程碑过期措辞放行" pass
  reset_tree "$tmp"
  printf '# m3c 入口\n\n> **归档说明**：历史记录\n> 契约：[spec.md](../spec.md)（v9.90）\n> S3 交付完成，待评审确认\n' >"$tmp/docs/m3c/README.md"
  expect "规则 2 历史里程碑 m3c 过期措辞放行" pass

  # 规则 5：已合入分支不得写成活分支
  reset_tree "$tmp"
  printf '# m3d 入口\n\n> 契约：[spec.md](../spec.md)（v9.99）\n> 分支 `v0.5.0`（自 `main` 新建），版本 0.5.0\n' >"$cur/README.md"
  expect "规则 5 已合入分支写成活分支" fail
  # 规则 5b：v0.9.1 起分支名带 branch- 前缀，新形态同样要拦（否则规则对新文档失明）
  reset_tree "$tmp"
  printf '# m3d 入口\n\n> 契约：[spec.md](../spec.md)（v9.99）\n> 分支 `branch-v0.5.0`（自 `main` 新建），版本 0.5.0\n' >"$cur/README.md"
  expect "规则 5 已合入分支（branch- 前缀）写成活分支" fail
  reset_tree "$tmp"

  # —— 规则 7 / 8 / 9 的定点自检（v0.10.1）——
  # 规则 7：注册表与 commands.md 的 id / 可见性 / 参数 / 里程碑；术语黑名单 + 待改清单腐化。
  local r7="$tmp/r7"
  mkdir -p "$r7/crates/iris-core/src" "$r7/docs"
  cat >"$r7/crates/iris-core/src/commands.rs" <<'RS'
pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "doc.create".into(),
            title: "新建文档".into(),
            description: "新建文档".into(),
            visibility: CommandVisibility::Public,
            milestone: "M0".into(),
            shortcut: Some("Cmd+N".into()),
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("folder", "string", true),
                param("name", "string", true),
                param("content", "string", false),
            ],
            cancelable: false,
        },
    ]
}
RS
  cat >"$r7/docs/commands.md" <<'MD'
| ID | 参数 | 作用 | 可见性 | 里程碑 |
|---|---|---|---|---|
| `doc.create` | folder, name, content? | 新建文档 | 公共 | M0 |

说明：示例。
MD
  FAILED=0; check_registry_sync "$r7" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 7 一致态放行"; else echo "自检失败：规则 7 一致态被误拦" >&2; exit 1; fi
  sed_i_7() { sed "$1" "$2" >"$2.t" && mv "$2.t" "$2"; }
  sed_i_7 's/| 公共 | M0 |/| 内部 | M0 |/' "$r7/docs/commands.md"
  FAILED=0; check_registry_sync "$r7" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 7 可见性漂移被拦截"; else echo "自检失败：规则 7 可见性漂移未被拦截" >&2; exit 1; fi
  sed_i_7 's/| 内部 | M0 |/| 公共 | M1a |/' "$r7/docs/commands.md"
  FAILED=0; check_registry_sync "$r7" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 7 里程碑漂移被拦截"; else echo "自检失败：规则 7 里程碑漂移未被拦截" >&2; exit 1; fi
  sed_i_7 's/| 公共 | M1a |/| 公共 | M0 |/' "$r7/docs/commands.md"
  sed_i_7 's/folder, name, content?/folder, name/' "$r7/docs/commands.md"
  FAILED=0; check_registry_sync "$r7" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 7 参数漂移被拦截"; else echo "自检失败：规则 7 参数漂移未被拦截" >&2; exit 1; fi
  sed_i_7 's/folder, name$/folder, name, content?/' "$r7/docs/commands.md"
  sed_i_7 's/description: "新建文档"/description: "在 folder 新建文档"/' "$r7/crates/iris-core/src/commands.rs"
  FAILED=0; check_registry_sync "$r7" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 7 公共命令术语泄漏被拦截"; else echo "自检失败：规则 7 术语泄漏未被拦截" >&2; exit 1; fi
  # 规则 8：§3.5 的版本必须在 §6 出现，且两条结构条款必须在正文
  local r8="$tmp/r8"; mkdir -p "$r8/docs"
  cat >"$r8/docs/spec.md" <<'SP'
# spec

> v9.99 · 2026-12-09 · 状态：冻结

## 3. 交互

### 3.5 视觉

- 结构：区域线由 `--resizer-overlap` 消除死区；宽度走 `--sidebar-w`（v0.47）。

## 4. 性能

| 日期 | 版本 | 变更 |
|---|---|---|
| 2026-12-09 | v0.47 | 结构 |

## 6. 变更记录

| 日期 | 版本 | 变更 |
|---|---|---|
| 2026-12-09 | v0.47 | 结构 |
SP
  FAILED=0; check_spec_sections "$r8" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 8 一致态放行"; else echo "自检失败：规则 8 一致态被误拦" >&2; exit 1; fi
  sed_i_7 's/| 2026-12-09 | v0.47 | 结构 |$/| 2026-12-09 | v0.46 | 结构 |/' "$r8/docs/spec.md"
  FAILED=0; check_spec_sections "$r8" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 8 §6 缺行被拦截"; else echo "自检失败：规则 8 §6 缺行未被拦截" >&2; exit 1; fi
  sed_i_7 's/| 2026-12-09 | v0.46 | 结构 |$/| 2026-12-09 | v0.47 | 结构 |/' "$r8/docs/spec.md"
  sed_i_7 's/区域线由 `--resizer-overlap` 消除死区；宽度走 `--sidebar-w`（v0.47）。/区域线由 CSS 消除死区（v0.47）。/' "$r8/docs/spec.md"
  FAILED=0; check_spec_sections "$r8" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 8 正文字段缺失被拦截"; else echo "自检失败：规则 8 正文字段缺失未被拦截" >&2; exit 1; fi
  # 规则 9：pins / PANDOC_VERSION_PIN / Cargo.toml 三处一致
  local r9="$tmp/r9"; mkdir -p "$r9/scripts" "$r9/crates/iris-core/src/export"
  printf '{"pandoc":{"version":"3.14"},"typst":{"crate":"0.15.1"}}
' >"$r9/scripts/export-pins.json"
  printf 'pub const PANDOC_VERSION_PIN: &str = "3.14";
' >"$r9/crates/iris-core/src/export/mod.rs"
  printf '[dependencies]
typst = "=0.15.1"
' >"$r9/crates/iris-core/Cargo.toml"
  FAILED=0; check_export_pins "$r9" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 9 一致态放行"; else echo "自检失败：规则 9 一致态被误拦" >&2; exit 1; fi
  printf 'pub const PANDOC_VERSION_PIN: &str = "3.13";
' >"$r9/crates/iris-core/src/export/mod.rs"
  FAILED=0; check_export_pins "$r9" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 9 Pandoc 版本漂移被拦截"; else echo "自检失败：规则 9 Pandoc 版本漂移未被拦截" >&2; exit 1; fi
  printf 'pub const PANDOC_VERSION_PIN: &str = "3.14";
' >"$r9/crates/iris-core/src/export/mod.rs"
  printf '[dependencies]
typst = "=0.15.0"
' >"$r9/crates/iris-core/Cargo.toml"
  FAILED=0; check_export_pins "$r9" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 9 typst 版本漂移被拦截"; else echo "自检失败：规则 9 typst 版本漂移未被拦截" >&2; exit 1; fi

  # 规则 10：mock 命令桩 id + title 镜像注册表
  local r10="$tmp/r10"
  mkdir -p "$r10/crates/iris-core/src" "$r10/scripts/visual-regression"
  cp "$r7/crates/iris-core/src/commands.rs" "$r10/crates/iris-core/src/commands.rs"
  cat >"$r10/scripts/visual-regression/mock-ipc.mjs" <<'MJS'
  const COMMANDS = [
    { id: "doc.create", title: "新建文档", description: "x", visibility: "public", milestone: "M0", shortcut: null, when: null, params: [], cancelable: false },
  ];
MJS
  FAILED=0; check_mock_commands "$r10" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 10 一致态放行"; else echo "自检失败：规则 10 一致态被误拦" >&2; exit 1; fi
  sed_i_7 's/title: "新建文档"/title: "新建笔记"/' "$r10/scripts/visual-regression/mock-ipc.mjs"
  FAILED=0; check_mock_commands "$r10" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 10 标题漂移被拦截"; else echo "自检失败：规则 10 标题漂移未被拦截" >&2; exit 1; fi
  sed_i_7 's/title: "新建笔记"/title: "新建文档"/' "$r10/scripts/visual-regression/mock-ipc.mjs"
  cat >"$r10/scripts/visual-regression/mock-ipc.mjs" <<'MJS'
  const COMMANDS = [
    { id: "doc.create", title: "新建文档", description: "x", visibility: "public", milestone: "M0", shortcut: null, when: null, params: [], cancelable: false },
    { id: "ghost.cmd", title: "幽灵", description: "x", visibility: "public", milestone: "M0", shortcut: null, when: null, params: [], cancelable: false },
  ];
MJS
  FAILED=0; check_mock_commands "$r10" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 10 未注册桩被拦截"; else echo "自检失败：规则 10 未注册桩未被拦截" >&2; exit 1; fi

  # —— 规则 25：事件登记 ↔ commands.md 对拍 ——
  local r11="$tmp/r11"
  mkdir -p "$r11/crates/iris-core/src" "$r11/docs"
  cat >"$r11/crates/iris-core/src/event.rs" <<'RS'
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KernelEvent {
    IndexProgress { done: usize, total: usize },
    IndexReady { docs: usize, blocks: usize },
    DocChanged { rel_path: String },
}
RS
  cat >"$r11/docs/commands.md" <<'MD'
## 事件（初版）

| 事件 | 载荷 | 说明 |
|---|---|---|
| `index.progress` | done, total | 索引进度 |
| `index.ready` | docs, blocks | 索引就绪 |
| `doc.changed` | relPath, change | 文档变更 |
MD
  FAILED=0; check_event_registry "$r11" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 25 一致态放行"; else echo "自检失败：规则 25 一致态被误拦" >&2; exit 1; fi
  # 移除一个事件 → 应拦截
  sed_i_7 's/| `doc.changed` | relPath, change | 文档变更 |//' "$r11/docs/commands.md"
  FAILED=0; check_event_registry "$r11" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 25 事件缺失被拦截"; else echo "自检失败：规则 25 事件缺失未被拦截" >&2; exit 1; fi


  # —— 规则 27：roadmap §1.3 分支状态 ↔ git tag（需要真 git 仓 + tag）——
  local r27="$tmp/r27"
  mkdir -p "$r27/docs"
  printf '# roadmap\n\n### 1.3 版本与里程碑映射\n\n| 产品版本 | 阶段 | 分支名 |\n|---|---|---|\n| v0.5.0 | M3 | `v0.5.0`（已合入，tag 保留） |\n\n## 2. 发布标准\n' >"$r27/docs/roadmap.md"
  git -C "$r27" init -q
  git -C "$r27" -c user.email=selftest@local -c user.name=selftest commit -q --allow-empty -m init
  git -C "$r27" tag v0.5.0
  FAILED=0; check_status_lines "$r27" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 27 一致态放行"; else echo "自检失败：规则 27 一致态被误拦" >&2; exit 1; fi
  sed_i_7 's/（已合入，tag 保留）/（进行中）/' "$r27/docs/roadmap.md"
  FAILED=0; check_status_lines "$r27" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 27「进行中」但 tag 已存在被拦截"; else echo "自检失败：规则 27「进行中 + tag 已存在」未被拦截" >&2; exit 1; fi
  sed_i_7 's/（进行中）/（未打 tag）/' "$r27/docs/roadmap.md"
  FAILED=0; check_status_lines "$r27" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 27「未打 tag」但 tag 已存在被拦截"; else echo "自检失败：规则 27「未打 tag + tag 已存在」未被拦截" >&2; exit 1; fi
  git -C "$r27" tag -d v0.5.0 >/dev/null
  sed_i_7 's/（未打 tag）/（已合入，tag 保留）/' "$r27/docs/roadmap.md"
  FAILED=0; check_status_lines "$r27" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 27「tag 保留」但 tag 不存在被拦截"; else echo "自检失败：规则 27「tag 保留 + tag 不存在」未被拦截" >&2; exit 1; fi

  # —— 规则 28：v1.0.0 与阶段序列解绑（ADR-0053）——
  sed_i_28() { sed "$1" "$2" >"$2.t" && mv "$2.t" "$2"; }
  reset_tree "$tmp"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 28 一致态放行"; else echo "自检失败：规则 28 一致态被误拦" >&2; exit 1; fi
  # 负向 1：分支名写回版本分支
  sed_i_28 's/| 未立项，不由 0.x 序列推导 |/| `branch-v1.0.0`（待开） |/' "$tmp/docs/roadmap.md"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28 分支名写回 branch-v1.0.0 被拦截"; else echo "自检失败：规则 28 分支名写回未被拦截" >&2; exit 1; fi
  reset_tree "$tmp"
  # 负向 2：§2 标题去掉「未立项」
  sed_i_28 's/^### v1.1 · Windows（未立项）$/### v1.1 · Windows/' "$tmp/docs/roadmap.md"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28 §2 标题缺「未立项」被拦截"; else echo "自检失败：规则 28 §2 标题缺「未立项」未被拦截" >&2; exit 1; fi
  reset_tree "$tmp"
  # 负向 3：出现「v1.0.0 待开」
  printf '\n下一站：v1.0.0 待开。\n' >>"$tmp/docs/README.md"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28「v1.0.0 待开」被拦截"; else echo "自检失败：规则 28「v1.0.0 待开」未被拦截" >&2; exit 1; fi
  reset_tree "$tmp"
  # 负向 4：AGENTS 缺铁律 11 锚点
  printf '# AGENTS\n\n## 铁律\n\n1. 文件是唯一真相。\n' >"$tmp/AGENTS.md"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28 AGENTS 缺铁律 11 锚点被拦截"; else echo "自检失败：规则 28 AGENTS 缺铁律 11 锚点未被拦截" >&2; exit 1; fi
  reset_tree "$tmp"
  # 正向：历史否定式「不以进入 v1.0.0 为目标」必须放行
  printf '\n| v0.12.0 | M5 | 终点 v0.12.4，不以进入 v1.0.0 为目标 |\n' >>"$tmp/docs/roadmap.md"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 28 历史否定式放行"; else echo "自检失败：规则 28 历史否定式被误拦" >&2; exit 1; fi
  reset_tree "$tmp"
  # 正向：另一类否定式「不得进入 / 禁止进入」同样放行（B7a 复核修复）
  printf '\n- 未立项前不得进入 v1.0.0；本阶段只做文档解绑。\n' >>"$tmp/docs/README.md"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 28「不得进入」否定式放行"; else echo "自检失败：规则 28「不得进入」否定式被误拦" >&2; exit 1; fi
  reset_tree "$tmp"
  # 负向 5：扫描面扩面后，当前里程碑 plan 写回绑定措辞要被拦截
  printf '\n下一站：v1.0.0 待开。\n' >>"$tmp/$CURRENT_MILESTONE_DIR/plan.md"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28 当前里程碑 plan.md 写回绑定措辞被拦截"; else echo "自检失败：规则 28 当前里程碑 plan.md 写回绑定措辞未被拦截" >&2; exit 1; fi
  reset_tree "$tmp"
  # 负向 6：platforms 发布门槛列写回版本号要被拦截
  printf '%s\n' '# platforms' '' '| 平台 | 架构 | 最低版本 | 等级 | 发布门槛 | WebView | 安装包 | 签名 |' '|---|---|---|---|---|---|---|---|' '| macOS | arm64 | 13.0 | 一级 | v1.0 | WKWebView | .dmg | 公证 |' '| Windows | x64 | 10 22H2 | 一级 | 未立项（ADR-0053） | WebView2 | NSIS | 暂不签名 |' >"$tmp/docs/platforms.md"
  FAILED=0; check_v1_decoupling "$tmp" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28 platforms 发布门槛写回 v1.0 被拦截"; else echo "自检失败：规则 28 platforms 发布门槛写回 v1.0 未被拦截" >&2; exit 1; fi
  reset_tree "$tmp"

  # —— 规则 28a/28b/28c：G20 三项机械对拍（v0.12.18 B7a）——
  local r28="$tmp/r28"
  mkdir -p "$r28/src-tauri/src" "$r28/docs" "$r28/crates/iris-core/src" "$r28/src/shell"
  cat >"$r28/src-tauri/src/main.rs" <<'RS'
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            ipc::doc_read,
            ipc::test_marker
        ])
        .run(tauri::generate_context!())
        .expect("error while running Iris");
}
RS
  cat >"$r28/docs/commands.md" <<'MD'
## 只读 IPC（不注册为命令）

| IPC | 参数 | 作用 | 里程碑 |
|---|---|---|---|
| `doc_read` | relPath | 读取文档正文 | M0 |

## 测试专用 IPC（仅 `IRIS_TEST_HOOK=1` 时可用）

| IPC | 参数 | 作用 | 里程碑 |
|---|---|---|---|
| `test_marker` | step | 标记 | M0 测试 |

## 事件（初版）

| 事件 | 载荷 | 说明 |
|---|---|---|
| `doc.changed` | relPath, change | 文档变更 |
MD
  cat >"$r28/src-tauri/src/ipc.rs" <<'RS'
pub fn attach_event_bridge(app_handle: tauri::AppHandle) {
    let sink = move |ev: KernelEvent| {
        let (name, payload) = match &ev {
            KernelEvent::DocChanged { rel_path, change } => (
                "doc.changed",
                serde_json::json!({ "relPath": rel_path, "change": change }),
            ),
        };
        let _ = app_handle.emit("iris:kernel", serde_json::json!({ "name": name, "payload": payload }));
    };
}
RS
  cat >"$r28/crates/iris-core/src/commands.rs" <<'RS'
pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "doc.save".into(),
            title: "保存".into(),
        },
        CommandDescriptor {
            id: "doc.reload".into(),
            title: "重载".into(),
        },
    ]
}

pub fn execute(session: &mut Session, id: &str) -> Result<Value, CoreError> {
    match id {
        "doc.save" => Ok(serde_json::json!({})),
        "doc.reload" => Ok(serde_json::json!({})),
        _ => Err(CoreError::NotImplemented),
    }
}
RS
  printf 'listenKernel("doc.changed", () => {});\n' >"$r28/src/shell/x.ts"
  FAILED=0; check_ipc_handlers "$r28" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 28a 一致态放行"; else echo "自检失败：规则 28a 一致态被误拦" >&2; exit 1; fi
  FAILED=0; check_event_bridge "$r28" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 28b 一致态放行"; else echo "自检失败：规则 28b 一致态被误拦" >&2; exit 1; fi
  FAILED=0; check_registry_execute "$r28" || true
  if [ "$FAILED" -eq 0 ]; then echo "自检通过：规则 28c 一致态放行"; else echo "自检失败：规则 28c 一致态被误拦" >&2; exit 1; fi

  # 负向：handler 未登记 / 事件名漂移 / 前端订阅未登记事件 / 注册表缺 execute 臂
  sed_i_28 's/ipc::test_marker/ipc::test_marker, ipc::doc_list/' "$r28/src-tauri/src/main.rs"
  FAILED=0; check_ipc_handlers "$r28" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28a handler 未登记被拦截"; else echo "自检失败：规则 28a handler 未登记未被拦截" >&2; exit 1; fi
  sed_i_28 's/ipc::test_marker, ipc::doc_list/ipc::test_marker/' "$r28/src-tauri/src/main.rs"

  sed_i_28 's/"doc.changed",/"doc.changed2",/' "$r28/src-tauri/src/ipc.rs"
  FAILED=0; check_event_bridge "$r28" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28b 事件名漂移被拦截"; else echo "自检失败：规则 28b 事件名漂移未被拦截" >&2; exit 1; fi
  sed_i_28 's/"doc.changed2",/"doc.changed",/' "$r28/src-tauri/src/ipc.rs"

  printf 'listenKernel("ghost.event", () => {});\n' >>"$r28/src/shell/x.ts"
  FAILED=0; check_event_bridge "$r28" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28b 前端订阅未登记事件被拦截"; else echo "自检失败：规则 28b 前端订阅未登记事件未被拦截" >&2; exit 1; fi
  printf 'listenKernel("doc.changed", () => {});\n' >"$r28/src/shell/x.ts"

  sed_i_28 '/"doc.reload" => Ok(serde_json::json!({})),/d' "$r28/crates/iris-core/src/commands.rs"
  FAILED=0; check_registry_execute "$r28" || true
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28c 注册表缺 execute 臂被拦截"; else echo "自检失败：规则 28c 注册表缺 execute 臂未被拦截" >&2; exit 1; fi

  # —— v0.12.20 WP1：fail-closed 与解析加固的夹具 ——
  # fail-closed：缺源文件 / 缺 python3 都必须判失败（删文件不能规避规则）。
  reset_tree "$tmp"
  rm -f "$tmp/docs/roadmap.md"
  expect_fn "规则 28 fail-closed：缺 docs/roadmap.md" check_v1_decoupling "$tmp" fail
  reset_tree "$tmp"
  expect_no_python3 "规则 28 fail-closed：缺 python3" check_v1_decoupling "$tmp"

  reset_tree "$tmp"
  rm -f "$tmp/src-tauri/src/main.rs"
  expect_fn "规则 28a fail-closed：缺 src-tauri/src/main.rs" check_ipc_handlers "$tmp" fail
  reset_tree "$tmp"
  rm -f "$tmp/docs/commands.md"
  expect_fn "规则 28a fail-closed：缺 docs/commands.md" check_ipc_handlers "$tmp" fail

  reset_tree "$tmp"
  rm -f "$tmp/src-tauri/src/ipc.rs"
  expect_fn "规则 28b fail-closed：缺 src-tauri/src/ipc.rs" check_event_bridge "$tmp" fail
  reset_tree "$tmp"
  rm -f "$tmp/docs/commands.md"
  expect_fn "规则 28b fail-closed：缺 docs/commands.md" check_event_bridge "$tmp" fail

  reset_tree "$tmp"
  rm -f "$tmp/crates/iris-core/src/commands.rs"
  expect_fn "规则 28c fail-closed：缺 crates/iris-core/src/commands.rs" check_registry_execute "$tmp" fail

  reset_tree "$tmp"
  expect_no_python3 "规则 28a fail-closed：缺 python3" check_ipc_handlers "$tmp"
  expect_no_python3 "规则 28b fail-closed：缺 python3" check_event_bridge "$tmp"
  expect_no_python3 "规则 28c fail-closed：缺 python3" check_registry_execute "$tmp"

  # 规则 28 否定式白名单：新增的「尚未 / 仍未 / 无法 / 未 / 没有 / 不再」必须放行。
  for phrase in "尚未进入 v1.0.0" "仍未进入 v1.0.0" "无法进入 v1.0.0" "未进入 v1.0.0" "没有进入 v1.0.0" "不再进入 v1.0.0"; do
    reset_tree "$tmp"
    printf '\n- %s。\n' "$phrase" >>"$tmp/docs/README.md"
    FAILED=0
    check_v1_decoupling "$tmp" >/dev/null 2>&1 || true
    if [ "$FAILED" -eq 0 ]; then
      echo "自检通过：规则 28 否定式放行（${phrase}）"
    else
      echo "自检失败：规则 28 否定式被误拦（${phrase}）" >&2
      exit 1
    fi
  done

  # 规则 28 正向绑定词：下一站 / 下一步 / 升级到 / 交付 / 启动 + v1.0.0 必须拦截。
  for phrase in "下一站：v1.0.0" "下一步 v1.0.0" "升级到 v1.0.0" "交付 v1.0.0" "启动 v1.0.0"; do
    reset_tree "$tmp"
    printf '\n- %s。\n' "$phrase" >>"$tmp/docs/README.md"
    FAILED=0
    check_v1_decoupling "$tmp" >/dev/null 2>&1 || true
    if [ "$FAILED" -eq 1 ]; then
      echo "自检通过：规则 28 正向绑定词被拦截（${phrase}）"
    else
      echo "自检失败：规则 28 正向绑定词未被拦截（${phrase}）" >&2
      exit 1
    fi
  done

  # 规则 28 递归扫描 docs/**/*.md：深层文档的绑定措辞必须被拦截。
  reset_tree "$tmp"
  mkdir -p "$tmp/docs/notes/deep"
  printf '\n- 下一站：v1.0.0。\n' >"$tmp/docs/notes/deep/extra.md"
  expect_fn "规则 28 递归扫描 docs/**/*.md：深层文档写回绑定措辞被拦截" check_v1_decoupling "$tmp" fail

  # 规则 28 排除面：decisions.md / debt.md / 任何 evidence/ 目录里的禁止措辞不参与。
  reset_tree "$tmp"
  mkdir -p "$tmp/docs/notes/evidence"
  printf '\n- 下一站：v1.0.0。\n' >"$tmp/docs/notes/evidence/snap.md"
  printf '\n- 下一站：v1.0.0。\n' >"$tmp/docs/decisions.md"
  printf '\n- 下一站：v1.0.0。\n' >"$tmp/docs/debt.md"
  expect_fn "规则 28 排除 decisions.md / debt.md / 任何 evidence/ 目录" check_v1_decoupling "$tmp" pass

  # 规则 28 roadmap v1.0.0 行：容忍前导空白与列数变化。
  reset_tree "$tmp"
  printf '%s\n' '# roadmap' '' '### 1.3 版本与里程碑映射' '' '| 产品版本 | 阶段 | 分支名 | 备注 |' '|---|---|---|---|' '| v0.5.0 | M3 | `v0.5.0`（已合入，tag 保留） | — |' '  | v1.0.0 | macOS 发布（未立项） | 未立项，不由 0.x 序列推导 | 新增列 |' '' '## 2. 发布标准' '' '### v1.0 · macOS（未立项）' '' '### v1.1 · Windows（未立项）' >"$tmp/docs/roadmap.md"
  expect_fn "规则 28 roadmap v1.0.0 行：前导空白与列数变化放行" check_v1_decoupling "$tmp" pass

  # 负向：分支列后移（列数变化）时仍必须拦截写回版本分支。
  reset_tree "$tmp"
  printf '%s\n' '# roadmap' '' '### 1.3 版本与里程碑映射' '' '| 产品版本 | 阶段 | 备注 | 分支名 |' '|---|---|---|---|' '| v0.5.0 | M3 | — | `v0.5.0`（已合入，tag 保留） |' '| v1.0.0 | macOS 发布（未立项） | 备注：未立项 | `branch-v1.0.0`（待开） |' '' '## 2. 发布标准' '' '### v1.0 · macOS（未立项）' '' '### v1.1 · Windows（未立项）' >"$tmp/docs/roadmap.md"
  expect_fn "规则 28 roadmap v1.0.0 行：分支列后移仍拦截版本分支写回" check_v1_decoupling "$tmp" fail

  # 规则 28 platforms：按表头定位发布门槛列（列数/顺序变化），容忍前导空白。
  reset_tree "$tmp"
  printf '%s\n' '# platforms' '' '| 平台 | 架构 | 发布门槛 | 等级 | 备注 |' '|---|---|---|---|---|' '| macOS | arm64 | 未立项 | 一级 | 无 |' '| Windows | x64 | 未立项 | 一级 | 无 |' >"$tmp/docs/platforms.md"
  expect_fn "规则 28 platforms：列顺序/列数变化（表头定位）放行" check_v1_decoupling "$tmp" pass

  # 负向：列数变化后发布门槛列写回 v1.0 仍必须拦截（旧固定第 5 列会漏）。
  reset_tree "$tmp"
  printf '%s\n' '# platforms' '' '| 平台 | 架构 | 发布门槛 | 等级 | 备注 |' '|---|---|---|---|---|' '| macOS | arm64 | v1.0 | 一级 | 未立项 |' '| Windows | x64 | 未立项 | 一级 | 无 |' >"$tmp/docs/platforms.md"
  expect_fn "规则 28 platforms：列顺序变化后发布门槛写回 v1.0 被拦截" check_v1_decoupling "$tmp" fail

  # 负向：行首有前导空白的 macOS 行同样要检查，写回 v1.0 被拦截。
  reset_tree "$tmp"
  printf '%s\n' '# platforms' '' '| 平台 | 架构 | 最低版本 | 等级 | 发布门槛 | 签名 |' '|---|---|---|---|---|---|' '  | macOS | arm64 | 13.0 | 一级 | v1.0 | 公证 |' '| Windows | x64 | 10 22H2 | 一级 | 未立项 | 暂不签名 |' >"$tmp/docs/platforms.md"
  expect_fn "规则 28 platforms：前导空白行的发布门槛写回 v1.0 被拦截" check_v1_decoupling "$tmp" fail

  # 规则 28a：去掉 ipc:: 前缀限制；表格解析容忍缩进与非反引号 id。
  reset_tree "$tmp"
  sed_i_28 's/ipc::doc_read/doc_read/' "$tmp/src-tauri/src/main.rs"
  sed_i_28 's/ipc::test_marker/test_marker/' "$tmp/src-tauri/src/main.rs"
  cat >"$tmp/docs/commands.md" <<'MD'
## 只读 IPC（不注册为命令）

  | IPC | 参数 | 作用 | 里程碑 |
  |---|---|---|---|
  | doc_read | relPath | 读取文档正文 | M0 |

## 测试专用 IPC（仅 `IRIS_TEST_HOOK=1` 时可用）

  | IPC | 参数 | 作用 | 里程碑 |
  |---|---|---|---|
  | test_marker | step | 标记 | M0 测试 |
MD
  expect_fn "规则 28a：无 ipc:: 前缀 + 缩进/非反引号表格放行" check_ipc_handlers "$tmp" pass

  # 负向：无前缀的未登记 handler 必须被拦截（旧解析器只认 ipc:: 前缀会漏）。
  reset_tree "$tmp"
  sed_i_28 's/ipc::test_marker/ipc::test_marker, ghost_handler/' "$tmp/src-tauri/src/main.rs"
  expect_fn "规则 28a：无 ipc:: 前缀的未登记 handler 被拦截" check_ipc_handlers "$tmp" fail

  # 负向：缩进且非反引号的文档行登记了未注册 IPC，必须被拦截（旧表格解析会漏）。
  reset_tree "$tmp"
  cat >"$tmp/docs/commands.md" <<'MD'
## 只读 IPC（不注册为命令）

| IPC | 参数 | 作用 | 里程碑 |
|---|---|---|---|
| `doc_read` | relPath | 读取文档正文 | M0 |
  | ghost_doc | x | 幽灵登记 | M0 |

## 测试专用 IPC（仅 `IRIS_TEST_HOOK=1` 时可用）

| IPC | 参数 | 作用 | 里程碑 |
|---|---|---|---|
| `test_marker` | step | 标记 | M0 测试 |
MD
  expect_fn "规则 28a：缩进非反引号表格登记未注册 IPC 被拦截" check_ipc_handlers "$tmp" fail

  # 规则 28b：事件名允许下划线/数字，payload 支持 json!({ key }) 简写。
  reset_tree "$tmp"
  cat >"$tmp/src-tauri/src/ipc.rs" <<'RS'
pub fn attach_event_bridge(app_handle: tauri::AppHandle) {
    let (name, payload) = match &ev {
        KernelEvent::DocChanged { rel_path, change } => (
            "doc.changed_2",
            serde_json::json!({ relPath: rel_path, change }),
        ),
    };
    let _ = app_handle.emit("iris:kernel", serde_json::json!({ "name": name, "payload": payload }));
}
RS
  cat >"$tmp/docs/commands.md" <<'MD'
## 事件（初版）

| 事件 | 载荷 | 说明 |
|---|---|---|
| `doc.changed_2` | relPath, change | 文档变更 |
MD
  expect_fn "规则 28b：下划线/数字事件名 + json 简写 payload 放行" check_event_bridge "$tmp" pass

  # 负向：下划线/数字事件名未登记必须被拦截（旧 [a-z]+\\.[a-z]+ 正则看不到它）。
  reset_tree "$tmp"
  cat >"$tmp/src-tauri/src/ipc.rs" <<'RS'
pub fn attach_event_bridge(app_handle: tauri::AppHandle) {
    let (name, payload) = match &ev {
        KernelEvent::A => ("doc.changed", serde_json::json!({ "relPath": rel_path })),
        KernelEvent::B => ("doc.changed_2", serde_json::json!({ "extra": x })),
    };
    let _ = app_handle.emit("iris:kernel", serde_json::json!({ "name": name, "payload": payload }));
}
RS
  cat >"$tmp/docs/commands.md" <<'MD'
## 事件（初版）

| 事件 | 载荷 | 说明 |
|---|---|---|
| `doc.changed` | relPath | 文档变更 |
MD
  expect_fn "规则 28b：下划线/数字事件名未登记被拦截" check_event_bridge "$tmp" fail

  # 负向：json 简写多出的 payload 键必须被拦截（旧解析器只认 "key": 会漏）。
  reset_tree "$tmp"
  cat >"$tmp/src-tauri/src/ipc.rs" <<'RS'
pub fn attach_event_bridge(app_handle: tauri::AppHandle) {
    let (name, payload) = match &ev {
        KernelEvent::DocChanged { rel_path, change } => (
            "doc.changed",
            serde_json::json!({ "relPath": rel_path, "change": change, extra }),
        ),
    };
    let _ = app_handle.emit("iris:kernel", serde_json::json!({ "name": name, "payload": payload }));
}
RS
  cat >"$tmp/docs/commands.md" <<'MD'
## 事件（初版）

| 事件 | 载荷 | 说明 |
|---|---|---|
| `doc.changed` | relPath, change | 文档变更 |
MD
  expect_fn "规则 28b：json 简写多出的 payload 键被拦截" check_event_bridge "$tmp" fail

  # 规则 28b：前端订阅认单引号与模板字面量。
  reset_tree "$tmp"
  mkdir -p "$tmp/src/shell"
  printf "%s\n" "listenKernel('doc.changed', () => {});" 'listenKernel(`doc.changed`, () => {});' >"$tmp/src/shell/x.ts"
  expect_fn "规则 28b 前端订阅：单引号/模板字面量合法订阅放行" check_event_bridge "$tmp" pass

  reset_tree "$tmp"
  mkdir -p "$tmp/src/shell"
  printf "%s\n" "listenKernel('ghost.event', () => {});" >"$tmp/src/shell/x.ts"
  expect_fn "规则 28b 前端订阅：单引号未登记事件被拦截" check_event_bridge "$tmp" fail

  reset_tree "$tmp"
  mkdir -p "$tmp/src/shell"
  printf '%s\n' 'listenKernel(`ghost.event`, () => {});' >"$tmp/src/shell/x.ts"
  expect_fn "规则 28b 前端订阅：模板字面量未登记事件被拦截" check_event_bridge "$tmp" fail

  # 规则 28c：多行臂（含跨行 |）必须能被解析。
  reset_tree "$tmp"
  cat >"$tmp/crates/iris-core/src/commands.rs" <<'RS'
pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.about".into(),
            title: "关于".into(),
        },
        CommandDescriptor {
            id: "doc.save".into(),
            title: "保存".into(),
        },
    ]
}

pub fn execute(session: &mut Session, id: &str) -> Result<Value, CoreError> {
    match id {
        "app.about"
            | "doc.save" => Ok(serde_json::json!({})),
        _ => Err(CoreError::NotImplemented),
    }
}
RS
  expect_fn "规则 28c：多行臂（含跨行 |）放行" check_registry_execute "$tmp" pass

  # 负向：块注释里伪造的 execute 臂必须被拦截（旧实现会把注释行当成真臂）。
  reset_tree "$tmp"
  cat >"$tmp/crates/iris-core/src/commands.rs" <<'RS'
pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.about".into(),
            title: "关于".into(),
        },
    ]
}

pub fn execute(session: &mut Session, id: &str) -> Result<Value, CoreError> {
    match id {
        /*
        "app.about" => Ok(serde_json::json!({})),
        */
        _ => Err(CoreError::NotImplemented),
    }
}
RS
  expect_fn "规则 28c：块注释里伪造的 execute 臂被拦截" check_registry_execute "$tmp" fail

  # 负向：行注释里伪造的 execute 臂同样不算数。
  reset_tree "$tmp"
  cat >"$tmp/crates/iris-core/src/commands.rs" <<'RS'
pub fn registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.about".into(),
            title: "关于".into(),
        },
    ]
}

pub fn execute(session: &mut Session, id: &str) -> Result<Value, CoreError> {
    match id {
        // "app.about" => Ok(serde_json::json!({})),
        _ => Err(CoreError::NotImplemented),
    }
}
RS
  expect_fn "规则 28c：行注释里伪造的 execute 臂被拦截" check_registry_execute "$tmp" fail

  # 无里程碑 fail-closed：删除全部 docs/m* 后一致态放行；残留阶段目录被拦。
  CURRENT_MILESTONE_DIR="docs/m3d"
  reset_tree "$tmp"
  rm -rf "$tmp"/docs/m*
  CURRENT_MILESTONE_DIR=""
  expect "无里程碑模式：无 docs/m* 放行" pass
  mkdir -p "$tmp/docs/m5"
  printf '# 残留阶段目录\n' >"$tmp/docs/m5/README.md"
  expect "无里程碑模式：残留 docs/m* 被拦" fail

  CURRENT_MILESTONE_DIR="$saved_milestone"
  trap - EXIT
  rm -rf "$tmp"
  echo "文档同步脚本自检全部通过"
}

case "${1:-}" in
  -h | --help)
    usage
    exit 0
    ;;
  --self-test) self_test ;;
  "") check "$ROOT" ;;
  *)
    echo "未知参数：$1" >&2
    usage >&2
    exit 2
    ;;
esac
