#!/usr/bin/env bash
# 文档同步门禁（v0.5.0；v0.7.1 起「当前里程碑」变量化，历史里程碑档案豁免）。
#
# v0.4.0 收口时 README.md / docs/README.md / docs/platforms.md 三份入口文档
# 自 S0 起从未同步（仍写 spec v0.26、「M2 S0 待评审确认」），而验收矩阵 S6-5
# 「文档同步」标 PASS。本脚本把「入口文档必须与 spec/阶段状态一致」变成门禁：
#
# 1. spec.md 头部版本号必须出现在入口文档与**当前里程碑**入口/计划文档中
#    （README.md、docs/README.md、$CURRENT_MILESTONE_DIR/README.md、plan.md）；
#    且当前里程碑两份文档的「契约行」必须指向当前 spec 版本（1b）
# 2. 入口与当前里程碑文档不得停留在已完成的里程碑状态
#    （"S0 施工中" / "分支待从 main 新建" / "待评审确认" 等过期措辞）
# 3. docs/m2/results.md 必须有「合入与 tag」章节（曾有三处指向不存在的 §4）
# 4. 归档文档必须带归档 banner（docs/README.md 维护规则 8；含 docs/m3/archive）
# 5. 已合入的版本分支不得写成活分支
# 6. 契约指针行（6a：spec.md 紧邻版本）与引用块/表格行的 `spec vX.YY`（6b）
#    必须等于当前版本
#
# **当前里程碑**由下面的 CURRENT_MILESTONE_DIR 单一变量决定（v0.7.1 起）。
# 历史里程碑（m1a / m1b / m2 / m3 / m3c / m3d）的入口、计划、验收、结果档案写的是**当时**的
# spec 版本，那是历史事实，**不得**被要求等于当前版本——docs/README.md 维护规则 8
# 「历史不重写」。v0.7.0 曾为过规则 6a 改写了 docs/m3/acceptance.md:5 的版本号，
# 正是本变量要根治的问题：作用域跟着里程碑走，而不是把历史档案拖到当前版本。
#
# 用法：bash scripts/check-doc-sync.sh [--self-test | --help]
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FAILED=0

# 当前里程碑目录（相对仓库根）。里程碑收口后改为下一个，**不要**把历史里程碑加回来。
# v0.9.0：M3d（v0.8.0–v0.8.1）已收口为历史档案，当前里程碑为 M3e。
CURRENT_MILESTONE_DIR="docs/m3e"

usage() {
  cat <<'EOF'
用法：bash scripts/check-doc-sync.sh [--self-test | --help]
  --self-test  在临时假仓库上验证每条规则都能拦截对应的坏状态
  --help       显示本帮助
规则：1) spec 版本号一致性  1b) 当前里程碑契约行
      2) 过期阶段措辞  3) m2 results 合入章节  4) 归档 banner
      5) 已合入的版本分支不得写成活分支
      6) 契约指针行（spec.md 紧邻版本）与引用块/表格行的 `spec vX.YY` 必须等于当前版本
当前里程碑由脚本内 CURRENT_MILESTONE_DIR 决定；历史里程碑档案不参与 1/1b/2/5/6。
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

  local cur="$root/$CURRENT_MILESTONE_DIR"

  # spec 版本号一致性：入口文档 + 当前里程碑入口/计划文档
  # （缺失则跳过；历史里程碑与归档文档不在此列）
  local -a spec_docs=(
    "$root/docs/README.md"
    "$root/README.md"
    "$cur/README.md"
    "$cur/plan.md"
  )
  # 过期阶段措辞：入口文档（含 platforms）+ 当前里程碑入口/计划文档
  local -a stale_docs=(
    "$root/README.md"
    "$root/docs/README.md"
    "$root/docs/platforms.md"
    "$cur/README.md"
    "$cur/plan.md"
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

  # 3) results.md 必须有合入与 tag 章节
  if [ -f "$root/docs/m2/results.md" ] && ! grep -q '^## 5\. 合入与 tag' "$root/docs/m2/results.md"; then
    fail "docs/m2/results.md 缺少「## 5. 合入与 tag」章节"
  fi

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

  # 4) 归档文档必须带归档 banner（规则 8）；目录不存在则跳过
  local dir f
  for dir in "$root/docs/m1a/archive" "$root/docs/m1b/archive" "$root/docs/m2/archive" "$root/docs/m3/archive"; do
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

# 写一份「一致状态」的假仓库；每条规则各改一处再断言被拦截。
# 历史里程碑（docs/m3）故意写**旧** spec 版本（v9.90），用于证明历史档案豁免。
reset_tree() { # reset_tree <根>
  local tmp="$1"
  rm -rf "$tmp/docs"
  mkdir -p "$tmp/docs/m2/archive" "$tmp/docs/m1a/archive" "$tmp/docs/m1b/archive" \
    "$tmp/docs/m3" "$tmp/docs/m3c" "$tmp/$CURRENT_MILESTONE_DIR"
  # 与真实 spec.md 同构：第 1 行标题、第 2 行空行、第 3 行版本行
  printf '# 设计规约\n\n> v9.99 · 2026-12-04 · 状态：冻结\n' >"$tmp/docs/spec.md"
  printf '# docs\n\n| [spec.md](spec.md) | 契约（v9.99） |\n' >"$tmp/docs/README.md"
  printf '# root\n\n- spec v9.99\n- 当前阶段入口：M3d（v0.8.0）S0–S2 完成\n' >"$tmp/README.md"
  printf '# platforms\n\n> 交付状态：v0.7.1 施工中\n' >"$tmp/docs/platforms.md"
  printf '# results\n\n## 5. 合入与 tag\n' >"$tmp/docs/m2/results.md"
  printf '# roadmap\n\n| v0.5.0 | M3 | `v0.5.0`（已合入，tag 保留） |\n' >"$tmp/docs/roadmap.md"
  # 历史里程碑：旧 spec 版本，必须放行
  printf '# m3 入口\n\n> 状态：S0–S7 完成（spec v9.90）\n> 契约：[spec.md](../spec.md)（v9.90）\n> 分支：`v0.5.0`\n' >"$tmp/docs/m3/README.md"
  printf '# m3 计划\n\n> 契约：[spec.md](../spec.md)（v9.90）· 分支：`v0.5.0`\n' >"$tmp/docs/m3/plan.md"
  printf '# M3 验收\n\n> 基线：`v0.5.0` · 契约：[spec](../spec.md)（v9.90）· [commands](../commands.md)\n' >"$tmp/docs/m3/acceptance.md"
  # v0.8.0 起 M3c 也是历史里程碑：同样写「当时」的 spec 版本，必须放行
  printf '# m3c 入口\n\n> 状态：v0.7.0–v0.7.4 已合入（spec v9.90）\n> 契约：[spec.md](../spec.md)（v9.90）\n> 分支：`v0.7.4`\n' >"$tmp/docs/m3c/README.md"
  printf '# m3c 计划\n\n> 契约：[spec.md](../spec.md)（v9.90）· 分支：`v0.7.4`\n' >"$tmp/docs/m3c/plan.md"
  printf '# M3c 验收\n\n> 基线：`v0.7.4` · 契约：[spec](../spec.md)（v9.90）· [commands](../commands.md)\n' >"$tmp/docs/m3c/acceptance.md"
  # 当前里程碑：必须指向当前 spec
  printf '# m3d 入口\n\n> 状态：S0–S2 完成（spec v9.99）\n> 契约：[spec.md](../spec.md)（v9.99）\n> 分支：`v0.8.0`\n' >"$tmp/$CURRENT_MILESTONE_DIR/README.md"
  printf '# m3d 计划\n\n> 契约：[spec.md](../spec.md)（v9.99）· 分支：`v0.8.0`\n' >"$tmp/$CURRENT_MILESTONE_DIR/plan.md"
  printf '# M3d 验收\n\n> 基线：`v0.8.0` · 契约：[spec](../spec.md)（v9.99）· [commands](../commands.md)\n' >"$tmp/$CURRENT_MILESTONE_DIR/acceptance.md"
  printf '# M3d 结果\n\n## 1. 性能基线\n' >"$tmp/$CURRENT_MILESTONE_DIR/results.md"
  mkdir -p "$tmp/docs/design"
  printf '# 砚\n\n> 依据 [spec §3.5](../spec.md) 视觉契约（v9.99）\n' >"$tmp/docs/design/README.md"
  printf '# a\n\n> **归档说明（v0.4.0）**：历史记录\n' >"$tmp/docs/m2/archive/a.md"
  printf '# b\n\n> **归档说明（v0.2.1）**：历史记录\n' >"$tmp/docs/m1a/archive/b.md"
  printf '# c\n\n> **归档说明（v0.3.1）**：历史记录\n' >"$tmp/docs/m1b/archive/c.md"
}

self_test() {
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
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

  local cur="$tmp/$CURRENT_MILESTONE_DIR"

  # 基线：一致状态放行（历史里程碑写旧版本也放行；docs/m3/archive 不存在应跳过）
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
  printf '# M3 验收\n\n> 基线：`v0.5.0` · 契约：[spec](../spec.md)（v9.90）· [commands](../commands.md)\n' >"$tmp/docs/m3/acceptance.md"
  expect "规则 6a 历史里程碑 acceptance.md 旧 spec 版本放行" pass
  reset_tree "$tmp"
  printf '# m3 入口\n\n> 状态：S0–S7 完成（spec v9.90）\n> 契约：[spec.md](../spec.md)（v9.90）\n> 分支：`v0.5.0`\n' >"$tmp/docs/m3/README.md"
  expect "规则 1/1b/6a 历史里程碑 README 旧 spec 版本放行" pass
  # v0.8.0：M3c 收口为历史里程碑后，其档案同样豁免
  reset_tree "$tmp"
  printf '# M3c 验收\n\n> 基线：`v0.7.4` · 契约：[spec](../spec.md)（v9.90）· [commands](../commands.md)\n' >"$tmp/docs/m3c/acceptance.md"
  expect "规则 6a 历史里程碑 m3c acceptance.md 旧 spec 版本放行" pass
  reset_tree "$tmp"
  printf '# m3c 入口\n\n> 状态：v0.7.0–v0.7.4 已合入（spec v9.90）\n> 契约：[spec.md](../spec.md)（v9.90）\n> 分支：`v0.7.4`\n' >"$tmp/docs/m3c/README.md"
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
  printf '# m3 入口\n\n> 契约：[spec.md](../spec.md)（v9.90）\n> S3 交付完成，待评审确认\n' >"$tmp/docs/m3/README.md"
  expect "规则 2 历史里程碑过期措辞放行" pass
  reset_tree "$tmp"
  printf '# m3c 入口\n\n> 契约：[spec.md](../spec.md)（v9.90）\n> S3 交付完成，待评审确认\n' >"$tmp/docs/m3c/README.md"
  expect "规则 2 历史里程碑 m3c 过期措辞放行" pass

  # 规则 3：results 合入章节
  reset_tree "$tmp"
  printf '# results\n\n## 4. 其它\n' >"$tmp/docs/m2/results.md"
  expect "results.md 缺合入与 tag 章节被拦截" fail

  # 规则 5：已合入分支不得写成活分支
  reset_tree "$tmp"
  printf '# m3d 入口\n\n> 契约：[spec.md](../spec.md)（v9.99）\n> 分支 `v0.5.0`（自 `main` 新建），版本 0.5.0\n' >"$cur/README.md"
  expect "规则 5 已合入分支写成活分支" fail
  # 规则 5b：v0.9.1 起分支名带 branch- 前缀，新形态同样要拦（否则规则对新文档失明）
  reset_tree "$tmp"
  printf '# m3d 入口\n\n> 契约：[spec.md](../spec.md)（v9.99）\n> 分支 `branch-v0.5.0`（自 `main` 新建），版本 0.5.0\n' >"$cur/README.md"
  expect "规则 5 已合入分支（branch- 前缀）写成活分支" fail
  reset_tree "$tmp"

  # 规则 4：归档 banner（含 docs/m3/archive）
  reset_tree "$tmp"
  mkdir -p "$tmp/docs/m3/archive"
  printf '# s0\n\n> 所属：M3\n' >"$tmp/docs/m3/archive/s0.md"
  expect "docs/m3/archive 缺归档 banner 被拦截" fail
  reset_tree "$tmp"
  mkdir -p "$tmp/docs/m3/archive"
  printf '# s0\n\n> **归档说明（v0.5.0）**：历史记录\n' >"$tmp/docs/m3/archive/s0.md"
  expect "docs/m3/archive 带归档 banner 放行" pass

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
