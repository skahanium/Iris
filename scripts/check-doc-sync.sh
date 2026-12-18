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
set -eu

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
  out="$(python3 - "$reg" "$doc" <<'PYRULE7'
import re, sys
reg_text = open(sys.argv[1], encoding="utf-8").read()
doc_text = open(sys.argv[2], encoding="utf-8").read()

entries = {}
for m in re.finditer(r"CommandDescriptor\s*\{(.*?)\n\s*\}", reg_text, re.S):
    body = m.group(1)
    def one(pat):
        mm = re.search(pat, body, re.S)
        return mm.group(1) if mm else ""
    cid = one(r'id:\s*"([^"]+)"')
    if not cid:
        continue
    entries[cid] = {
        "title": one(r'title:\s*"([^"]*)"'),
        "description": one(r'description:\s*"([^"]*)"'),
        "visibility": "internal" if "Internal" in one(r"visibility:\s*CommandVisibility::(\w+)") else "public",
        "milestone": one(r'milestone:\s*"([^"]*)"'),
        "params": [(n, req == "true") for n, req in
                   re.findall(r'param\("([^"]+)",\s*"[^"]*",\s*(true|false)\)', body)],
    }

body = doc_text.split("| ID | 参数 | 作用 | 可见性 | 里程碑 |", 1)
table = body[1].split("\n\n说明：", 1)[0] if len(body) > 1 else ""
doc_rows = {}
for line in table.splitlines():
    line = line.strip()
    if not line.startswith("| `"):
        continue
    cells = [c.strip() for c in line.strip("|").split("|")]
    if len(cells) < 5:
        continue
    cid = cells[0].strip("` ")
    params_cell = cells[1]
    params = []
    if params_cell and params_cell != "—":
        for p in params_cell.split(","):
            p = p.strip()
            if p:
                params.append((p.rstrip("?"), not p.endswith("?")))
    doc_rows[cid] = {
        "visibility": "internal" if cells[3] == "内部" else "public",
        "milestone": cells[4],
        "params": params,
    }

problems = []
for cid, row in doc_rows.items():
    if cid not in entries:
        problems.append(f"commands.md 登记了未注册的命令 {cid}（计划中的命令请放进「计划中（未注册）」表）")
        continue
    reg = entries[cid]
    if row["visibility"] != reg["visibility"]:
        problems.append(f"{cid} 可见性不一致：commands.md={row['visibility']} / registry={reg['visibility']}")
    if row["milestone"] != reg["milestone"]:
        problems.append(f"{cid} 里程碑不一致：commands.md={row['milestone']} / registry={reg['milestone']}")
    if sorted(row["params"]) != sorted(reg["params"]):
        problems.append(f"{cid} 参数不一致：commands.md={row['params']} / registry={reg['params']}")
for cid in entries:
    if cid not in doc_rows:
        problems.append(f"注册表有命令 {cid} 但 commands.md 未登记")

BANNED = ["宿主 UI", "内部：", "spec §", "spec v", "frontmatter", "hash 必填",
          "黄金样例", "GFM", ".iris/", "vault", "（单层）", "row_type", "块级",
          "块 ID", "冻结 ID", "#^id", "升格为", "降格", "folder", "doc.rename", "type: view"]
PENDING_COPY = {}  # v0.10.2 S1-6 已重写全部公共命令文案，清单清零
pending_hits = set()
for cid, reg in entries.items():
    if reg["visibility"] != "public":
        continue
    blob = reg["title"] + " " + reg["description"]
    hit = [t for t in BANNED if t in blob]
    if not hit:
        continue
    if cid in PENDING_COPY:
        pending_hits.add(cid)
        continue
    problems.append(f"{cid} 的用户可见文案含内核术语 {hit}（命令面板直接渲染 description）")
# 腐化检测只在**真实注册表**上判（以 app.about 为哨兵）：自检假仓库只有 1 条命令，
# 拿真实仓库的待改清单去对必然全军覆没——那是夹具的正常结果，不是清单腐化。
if "app.about" in entries:
    for cid in sorted(set(PENDING_COPY) - pending_hits):
        problems.append(f"PENDING_COPY 条目已失效（必须删除）：{cid}")

for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE7
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 7 · $line"; done <<<"$out"; }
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
  out="$(python3 - "$spec" <<'PYRULE8'
import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
m = re.search(r"### 3\.5 [^\n]*\n(.*?)(?=\n## 4)", text, re.S)
if not m:
    sys.exit(0)
sec35 = m.group(1)
m6 = re.search(r"## 6\.[^\n]*\n(.*)$", text, re.S)
sec6 = m6.group(1) if m6 else ""
problems = []
versions_35 = set(re.findall(r"v0\.\d+", sec35))
versions_6 = set(re.findall(r"v0\.\d+", sec6))
missing = sorted(versions_35 - versions_6)
if missing:
    problems.append(f"§3.5 提到 {missing} 但 §6 变更记录无对应行")
for needle, label in (("--resizer-overlap", "区域线相邻性（--resizer-overlap）"),
                      ("--sidebar-w", "侧栏/右栏缺省宽度（--sidebar-w / --panel-w）")):
    if needle not in sec35:
        problems.append(f"§3.5 缺少必须条款：{label}")
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE8
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 8 · $line"; done <<<"$out"; }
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
  out="$(python3 - "$pins" "$mod" "$cargo" <<'PYRULE9'
import json, re, sys
pins = json.load(open(sys.argv[1], encoding="utf-8"))
mod = open(sys.argv[2], encoding="utf-8").read()
problems = []
pin_pandoc = pins.get("pandoc", {}).get("version", "")
m = re.search(r'PANDOC_VERSION_PIN:\s*&str\s*=\s*"([^"]+)"', mod)
if not m:
    problems.append("export/mod.rs 找不到 PANDOC_VERSION_PIN")
elif pin_pandoc and m.group(1) != pin_pandoc:
    problems.append(f"Pandoc 版本不一致：export-pins.json={pin_pandoc} / PANDOC_VERSION_PIN={m.group(1)}")
pin_typst = pins.get("typst", {}).get("crate", "")
if len(sys.argv) > 3:
    try:
        cargo = open(sys.argv[3], encoding="utf-8").read()
    except OSError:
        cargo = ""
    m = re.search(r'typst\s*=\s*"=([0-9.]+)"', cargo)
    if m and pin_typst and m.group(1) != pin_typst:
        problems.append(f"typst 版本不一致：export-pins.json={pin_typst} / Cargo.toml={m.group(1)}")
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE9
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 9 · $line"; done <<<"$out"; }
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
  out="$(python3 - "$reg" "$mock" <<'PYRULE10'
import re, sys
reg_text = open(sys.argv[1], encoding="utf-8").read()
mock = open(sys.argv[2], encoding="utf-8").read()
reg = {}
for m in re.finditer(r"CommandDescriptor\s*\{(.*?)\n\s*\}", reg_text, re.S):
    b = m.group(1)
    cid = re.search(r'id:\s*"([^"]+)"', b)
    title = re.search(r'title:\s*"([^"]*)"', b)
    if cid:
        reg[cid.group(1)] = title.group(1) if title else ""
block = mock.split("const COMMANDS = [", 1)[1].split("];", 1)[0] if "const COMMANDS = [" in mock else ""
mocks = {}
for m in re.finditer(r'id:\s*"([^"]+)"\s*,\s*title:\s*"([^"]*)"', block):
    mocks[m.group(1)] = m.group(2)
problems = []
missing = sorted(set(reg) - set(mocks))
extra = sorted(set(mocks) - set(reg))
if missing:
    problems.append(f"mock-ipc.mjs 缺命令桩：{missing}")
if extra:
    problems.append(f"mock-ipc.mjs 有未注册的命令桩：{extra}")
for cid in sorted(set(reg) & set(mocks)):
    if reg[cid] != mocks[cid]:
        problems.append(f"{cid} 标题不一致：registry={reg[cid]!r} / mock={mocks[cid]!r}")
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE10
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 10 · $line"; done <<<"$out"; }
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
  out="$(python3 - "$event_rs" "$cmd_md" <<'PYRULE11'
import re, sys
event_src = open(sys.argv[1], encoding="utf-8").read()
cmd_md = open(sys.argv[2], encoding="utf-8").read()

# 从 event.rs 提取 KernelEvent 变体 → snake_case 标签
# enum KernelEvent { IndexProgress { .. }, DocChanged { .. }, DocsChanged, .. }
# serde tag = "type", rename_all = "snake_case" → IndexProgress → index_progress
variants = []
m = re.search(r'enum\s+KernelEvent\s*\{(.*?)\n\}', event_src, re.S)
if m:
    body = m.group(1)
    # 匹配三种变体形态：Name { .. } / Name(..) / Name（单元变体，逗号或行尾）
    for vm in re.finditer(r'^\s+(\w+)\s*(?:\{|\(|,|\n)', body, re.M):
        variants.append(vm.group(1))

# snake_case 转换（与 serde rename_all = "snake_case" 一致）
def to_snake(name):
    return re.sub(r'([A-Z])', lambda m: '_' + m.group(1).lower(), name).lstrip('_')

kernel_events = sorted(to_snake(v) for v in variants)

# 从 commands.md 事件表提取逻辑名（点分格式）
# | `index.ready` | docs, blocks | ... |
# 事件表在 "## 事件（初版）" 节
doc_events = []
in_event_section = False
for line in cmd_md.splitlines():
    if '## 事件' in line:
        in_event_section = True
        continue
    if in_event_section and line.startswith('## '):
        break
    if in_event_section and line.startswith('|'):
        m = re.search(r'\|\s*`(\w+\.\w+)`\s*\|', line)
        if m:
            doc_events.append(m.group(1))

# 点分格式 → snake_case（index.ready → index_ready）
doc_events_snake = sorted(e.replace('.', '_') for e in doc_events)

problems = []
missing_in_doc = sorted(set(kernel_events) - set(doc_events_snake))
missing_in_kernel = sorted(set(doc_events_snake) - set(kernel_events))
if missing_in_doc:
    problems.append(f"event.rs 有变体未登记 commands.md：{missing_in_doc}")
if missing_in_kernel:
    problems.append(f"commands.md 有事件不在 event.rs：{missing_in_kernel}")
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE11
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 25 · $line"; done <<<"$out"; }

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
  out="$(python3 - "$root" <<'PYRULE26'
import re, sys, pathlib

root = pathlib.Path(sys.argv[1])
reg = (root / "crates/iris-core/src/commands.rs").read_text(encoding="utf-8")
model = (root / "src/shell/commandPaletteModel.ts").read_text(encoding="utf-8")

def id_set(name):
    m = re.search(name + r"[^=]*=\s*new Set\(\[(.*?)\]\)", model, re.S)
    if not m:
        sys.exit(f"commandPaletteModel.ts 找不到 {name}")
    return set(re.findall(r'"([^"]+)"', m.group(1)))

hidden = id_set("PALETTE_HIDDEN_IDS")
dialog = id_set("PALETTE_DIALOG_IDS")
host_ui = id_set("HOST_UI_INTERNAL")

problems = []
required_cmds = []
for m in re.finditer(r"CommandDescriptor\s*\{(.*?)\n\s*\}", reg, re.S):
    body = m.group(1)
    cid = re.search(r'id:\s*"([^"]+)"', body)
    if not cid:
        continue
    params = re.findall(r'param\("([^"]+)",\s*"[^"]*",\s*(true|false)\)', body)
    req = [n for n, r in params if r == "true"]
    if not req:
        continue
    required_cmds.append(cid.group(1))
    if cid.group(1) not in (hidden | dialog | host_ui):
        problems.append(
            f"{cid.group(1)}（必填 {', '.join(req)}）未归类：面板会展示它但点了必报错。"
            f"加入 PALETTE_HIDDEN_IDS（面板给不出参数）或 PALETTE_DIALOG_IDS"
            f"（runCommand 有专属分支可弹对话框补齐）"
        )

# 反向：归类集合里不得有注册表不存在的命令（清单腐化）
known = set()
for m in re.finditer(r'id:\s*"([^"]+)"', reg):
    known.add(m.group(1))
for name, ids in (("PALETTE_HIDDEN_IDS", hidden), ("PALETTE_DIALOG_IDS", dialog),
                  ("HOST_UI_INTERNAL", host_ui)):
    for cid in sorted(ids - known):
        problems.append(f"{name} 里的 {cid} 不在注册表中（清单腐化，必须删除该条）")

# 摘要走 stderr：stdout 只放 problems（shell 侧逐行 fail），且必须 sys.exit(1) 才会
# 触发 `|| { … }`——v0.11.4 首版漏了 sys.exit，规则只打印不失败。
print(f"命令面板必填参数归类：{len(required_cmds)} 条已核对（规则 26）", file=sys.stderr)
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE26
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 26 · $line"; done <<<"$out"; }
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
  out="$(python3 - "$root" <<'PYRULE27'
import re, subprocess, sys, pathlib

root = pathlib.Path(sys.argv[1])
roadmap = (root / "docs/roadmap.md").read_text(encoding="utf-8")

sec = re.search(r"### 1\.3[^\n]*\n(.*?)(?=\n## |\Z)", roadmap, re.S)
if not sec:
    sys.exit(0)

tags = set(
    subprocess.run(
        ["git", "-C", str(root), "tag", "--list"],
        capture_output=True, text=True, check=False,
    ).stdout.split()
)

problems = []
checked = 0
for line in sec.group(1).split("\n"):
    if not line.startswith("|"):
        continue
    cols = [c.strip() for c in line.strip().strip("|").split("|")]
    if len(cols) < 3:
        continue
    ver, _phase, branch_col = cols[0], cols[1], cols[2]
    m = re.match(r"`(branch-)?(v\d+\.\d+\.\d+)`(.*)$", branch_col)
    if not m:
        continue
    if m.group(2) != ver:
        problems.append(f"§1.3 行首版本 {ver} 与分支名 {m.group(2)} 不一致")
        continue
    status = m.group(3)
    checked += 1
    has_tag = ver in tags
    # v0.11.4：只按 **tag 措辞**判。tag 存在性 ≠ 合并状态——「已合入，未打 tag」是合法
    # 状态（v0.11.0–v0.11.3 随 v0.11.4 一起进 main，但从未独立跑过 release 门，故不打 tag）。
    # 首版把「已合入」也当作 tag 存在的依据，会把这种合法状态判成红。
    if ("tag 保留" in status or "已打 tag" in status) and not has_tag:
        problems.append(f"{ver} 标为「已打 tag / tag 保留」但仓库里没有 tag {ver}")
    elif "未打 tag" in status and has_tag:
        problems.append(f"{ver} 标为「未打 tag」但仓库里已有 tag {ver}")
    elif "进行中" in status and has_tag:
        problems.append(f"{ver} 标为「进行中」但仓库里已有 tag {ver}（状态行过期，应写「已合入，tag 保留」）")

print(f"roadmap §1.3 分支状态 ↔ git tag：{checked} 行已核对（规则 27）", file=sys.stderr)
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE27
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 27 · $line"; done <<<"$out"; }
}
}

# —— 14) v1.0.0 与阶段序列解绑（ADR-0053；纯文档批次）——
#
# 判据（全部机械可解析，不解析散文语义）：
#   · roadmap §1.3 必须保留 v1.0.0 行；其分支名列**不得**写回 `branch-v1.0.0`，
#     整行须含「未立项」
#   · roadmap §2 的 `### v1.0` 与 `### v1.1` 两个标题须各含「未立项」
#   · 根 AGENTS.md 须含铁律 11 的锚点串（防铁律被删）
#   · 根 README / docs/README / roadmap 不得出现把阶段进度绑定到 v1.0.0 的措辞：
#     `v1.0.0 待开|进行中`、`终点是 v1.0.0`、`进入 v1.0.0`——最后一条用负向
#     lookbehind 放行「不以进入 v1.0.0 为目标」这类历史否定式
# 立项时按 ADR-0053 的可逆性条款撤销本规则（不在本脚本里做隐式豁免）。
check_v1_decoupling() {
  local root="$1"
  [ -f "$root/docs/roadmap.md" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 - "$root" "${CURRENT_MILESTONE_DIR:-}" <<'PYRULE28'
import re, sys, pathlib

root = pathlib.Path(sys.argv[1])
milestone = sys.argv[2] if len(sys.argv) > 2 else ""
roadmap = (root / "docs/roadmap.md").read_text(encoding="utf-8")
problems = []

rows = [ln for ln in roadmap.splitlines() if ln.startswith("| v1.0.0 |")]
if not rows:
    problems.append("roadmap §1.3 缺少 v1.0.0 行（未立项前必须保留；立项时按 ADR-0053 撤销本规则）")
for ln in rows:
    cells = [c.strip() for c in ln.strip().strip("|").split("|")]
    branch = cells[2] if len(cells) > 2 else ""
    if re.match(r"`(branch-)?v1\.0\.0`", branch):
        problems.append(f"v1.0.0 行的分支名列写回了版本分支（必须保持「未立项」）：{ln}")
    if "未立项" not in ln:
        problems.append(f"v1.0.0 行未标「未立项」：{ln}")

for head in ("v1.0", "v1.1"):
    hits = [ln for ln in roadmap.splitlines() if re.match(rf"^### {re.escape(head)}\b", ln)]
    if not hits:
        problems.append(f"roadmap §2 缺少 `### {head}` 标题")
    elif not any("未立项" in ln for ln in hits):
        problems.append(f"roadmap §2 的 `### {head}` 标题未标「未立项」")

agents = root / "AGENTS.md"
if not agents.is_file():
    problems.append("缺少 AGENTS.md（铁律 11 无处落地）")
elif "阶段收口不构成 v1.0.0 准入" not in agents.read_text(encoding="utf-8"):
    problems.append("AGENTS.md 缺少铁律 11 锚点「阶段收口不构成 v1.0.0 准入」")

FORBIDDEN = (
    (r"v1\.0\.0\s*(?:待开|进行中)", "「v1.0.0 待开 / 进行中」"),
    (r"终点是 v1\.0\.0", "「终点是 v1.0.0」"),
    # 放过「不以 / 不 / 不得 / 不能 / 不再 / 无需 / 无须 / 禁止 / 不要进入」这类
    # 否定式；只拦把阶段进度正面绑定到 v1.0.0 的措辞。
    (r"(?<!以)(?<!不)(?<!不得)(?<!不能)(?<!不再)(?<!无需)(?<!无须)(?<!禁止)(?<!不要)进入 v1\.0\.0", "「进入 v1.0.0」"),
)

# 扫描面：除 decisions.md（ADR-0053 定义并列举禁止措辞、历史 ADR 行）与 debt.md
# （G24 复述禁止措辞）及 evidence/（历史证据）外的全部活文档；新增 docs/*.md
# 自动纳入。v0.12.18 B7a 复核修复：此前只扫 3 个文件，m5/platforms/spec 等写回
# 「v1.0.0 待开」不会被抓。
SCAN = [root / "README.md", root / "THIRD_PARTY_LICENSES.md", root / "AGENTS.md"]
SCAN += [p for p in (root / "docs").glob("*.md") if p.name not in {"decisions.md", "debt.md"}]
SCAN += [root / "docs/design/README.md"]
if milestone:
    SCAN += sorted((root / milestone).glob("*.md"))
seen = set()
for p in SCAN:
    if p in seen or not p.is_file():
        continue
    seen.add(p)
    rel = p.relative_to(root).as_posix()
    text = p.read_text(encoding="utf-8")
    for pat, label in FORBIDDEN:
        m = re.search(pat, text)
        if m:
            line = text.count("\n", 0, m.start()) + 1
            problems.append(f"{rel}:{line} 出现把阶段进度绑定到 v1.0.0 的措辞 {label}")

# platforms.md 的「发布门槛」列不得写回版本号（v0.12.18 B7a 复核修复）。
platforms = root / "docs/platforms.md"
if platforms.is_file():
    for i, line in enumerate(platforms.read_text(encoding="utf-8").splitlines(), 1):
        if re.match(r"^\|\s*(macOS|Windows)\s*\|", line):
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) >= 5 and "未立项" not in cells[4]:
                problems.append(
                    f"docs/platforms.md:{i} 平台「{cells[0]}」的发布门槛列未标「未立项」：{line}"
                )

print(
    f"v1.0.0 与阶段序列解绑：{len(rows)} 行 v1.0.0 / 2 个 §2 标题 / {len(seen)} 个文档 / 平台门槛已核对（规则 28）",
    file=sys.stderr,
)
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE28
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 28 · $line"; done <<<"$out"; }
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
  [ -f "$root/src-tauri/src/main.rs" ] || return 0
  [ -f "$root/docs/commands.md" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 - "$root" <<'PYRULE28A'
import re, sys, pathlib

root = pathlib.Path(sys.argv[1])
main_rs = (root / "src-tauri/src/main.rs").read_text(encoding="utf-8")
doc = (root / "docs/commands.md").read_text(encoding="utf-8")

m = re.search(r"generate_handler!\s*\[(.*?)\]", main_rs, re.S)
handlers = set(re.findall(r"ipc::([A-Za-z_][A-Za-z0-9_]*)", m.group(1))) if m else set()

def table_ids(title: str) -> set:
    sec = re.search(rf"^## {re.escape(title)}.*?$(.*?)(?=^## |\Z)", doc, re.S | re.M)
    if not sec:
        return set()
    ids = set()
    for line in sec.group(1).splitlines():
        if not line.startswith("| `"):
            continue
        first = line.strip().strip("|").split("|")[0]
        ids.update(re.findall(r"`([A-Za-z_][A-Za-z0-9_]*)`", first))
    return ids

doc_ids = table_ids("只读 IPC（不注册为命令）") | table_ids("测试专用 IPC（仅 `IRIS_TEST_HOOK=1` 时可用）")

problems = []
if not handlers:
    problems.append("main.rs 的 generate_handler! 列表为空或无法解析")
for name in sorted(handlers - doc_ids):
    problems.append(f"main.rs 注册了 handler `{name}`，但 docs/commands.md 的只读 IPC / 测试专用 IPC 表没有它")
for name in sorted(doc_ids - handlers):
    problems.append(f"docs/commands.md 登记了 `{name}`，但 main.rs 的 generate_handler! 没有它")

print(f"只读 IPC ↔ handler：{len(handlers)} 个 handler / {len(doc_ids)} 条文档登记已核对（规则 28a）", file=sys.stderr)
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE28A
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 28a · $line"; done <<<"$out"; }
}

check_event_bridge() {
  local root="$1"
  [ -f "$root/src-tauri/src/ipc.rs" ] || return 0
  [ -f "$root/docs/commands.md" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 - "$root" <<'PYRULE28B'
import re, sys, pathlib

root = pathlib.Path(sys.argv[1])
ipc_rs = (root / "src-tauri/src/ipc.rs").read_text(encoding="utf-8")
doc = (root / "docs/commands.md").read_text(encoding="utf-8")

bridge = re.search(r"pub fn attach_event_bridge\(.*?\n\}\n", ipc_rs, re.S)
body = bridge.group(0) if bridge else ""
code = {}
for name, payload in re.findall(r'\(\s*"([a-z]+\.[a-z]+)",\s*serde_json::json!\(\{(.*?)\}\)', body, re.S):
    code[name] = set(re.findall(r'"([A-Za-z_][A-Za-z0-9_]*)"\s*:', payload))

sec = re.search(r"^## 事件（初版）.*?$(.*?)(?=^## |\Z)", doc, re.S | re.M)
docs = {}
if sec:
    for line in sec.group(1).splitlines():
        if not line.startswith("| `"):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        names = re.findall(r"`([^`]+)`", cells[0])
        if not names:
            continue
        payload = cells[1] if len(cells) > 1 else ""
        keys = set() if payload in ("", "—", "-") else {k.strip() for k in payload.split(",") if k.strip()}
        docs[names[0]] = keys

frontend = set()
src = root / "src"
if src.is_dir():
    for p in src.rglob("*.ts*"):
        if "__tests__" in p.parts:
            continue
        frontend.update(re.findall(r'listenKernel(?:<[^>]*>)?\(\s*"([^"]+)"', p.read_text(encoding="utf-8")))

problems = []
if not code:
    problems.append("ipc.rs 的 attach_event_bridge 未解析出任何逻辑事件名")
for name in sorted(set(code) - set(docs)):
    problems.append(f"事件桥发射 `{name}`，但 docs/commands.md 事件表没有它")
for name in sorted(set(docs) - set(code)):
    problems.append(f"docs/commands.md 登记了事件 `{name}`，但事件桥没有发射它")
for name in sorted(set(code) & set(docs)):
    if code[name] != docs[name]:
        problems.append(
            f"事件 `{name}` 的 payload 键不一致：事件桥 {sorted(code[name])} / 文档 {sorted(docs[name])}"
        )
for name in sorted(frontend - set(docs)):
    problems.append(f"前端订阅了 `{name}`（listenKernel），但它不在 docs/commands.md 事件表里")

print(f"事件桥 ↔ 文档 ↔ 前端：{len(code)} 个事件 / {len(frontend)} 个前端订阅已核对（规则 28b）", file=sys.stderr)
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE28B
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 28b · $line"; done <<<"$out"; }
}

check_registry_execute() {
  local root="$1"
  [ -f "$root/crates/iris-core/src/commands.rs" ] || return 0
  command -v python3 >/dev/null 2>&1 || return 0
  local out
  out="$(python3 - "$root" <<'PYRULE28C'
import re, sys, pathlib

rs = (pathlib.Path(sys.argv[1]) / "crates/iris-core/src/commands.rs").read_text(encoding="utf-8")

registry = set()
for m in re.finditer(r"CommandDescriptor\s*\{(.*?)\n\s*\}", rs, re.S):
    mm = re.search(r'id:\s*"([^"]+)"', m.group(1))
    if mm:
        registry.add(mm.group(1))

arms = set()
start = rs.find("match id {")
if start >= 0:
    for line in rs[start:].splitlines()[1:]:
        if re.match(r"\s*_ =>", line):
            break
        m = re.match(r'\s*((?:"[^"]+"\s*\|\s*)*"[^"]+")\s*=>', line)
        if m:
            arms.update(re.findall(r'"([^"]+)"', m.group(1)))

problems = []
if not registry:
    problems.append("commands.rs 的 registry() 未解析出任何 CommandDescriptor id")
if not arms:
    problems.append("commands.rs 的 execute 未解析出任何 match id 臂")
for cid in sorted(registry - arms):
    problems.append(f"注册表登记了 `{cid}`，但 execute 的 match id 没有对应臂（会落到 NotImplemented）")
for cid in sorted(arms - registry):
    problems.append(f"execute 有 `{cid}` 臂，但注册表没有登记它")

print(f"registry ↔ execute：{len(registry)} 条注册 / {len(arms)} 个臂已核对（规则 28c）", file=sys.stderr)
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
PYRULE28C
)" || { while IFS= read -r line; do [ -n "$line" ] && fail "规则 28c · $line"; done <<<"$out"; }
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
  rm -rf "$tmp/docs"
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
}

self_test() {
  local tmp
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  # 夹具固定用一个当前里程碑；真实仓库允许 CURRENT_MILESTONE_DIR 为空
  # （无里程碑 fail-closed 另有专门用例，见本函数末尾）。
  if [ -z "$CURRENT_MILESTONE_DIR" ]; then CURRENT_MILESTONE_DIR="docs/m3d"; fi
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
  if [ "$FAILED" -eq 1 ]; then echo "自检通过：规则 28 m5/plan.md 写回绑定措辞被拦截"; else echo "自检失败：规则 28 m5/plan.md 写回绑定措辞未被拦截" >&2; exit 1; fi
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

  # 无里程碑 fail-closed：删除全部 docs/m* 后一致态放行；残留阶段目录被拦。
  CURRENT_MILESTONE_DIR="docs/m3d"
  reset_tree "$tmp"
  rm -rf "$tmp/docs/m3" "$tmp/docs/m3c" "$tmp/docs/m3d"
  CURRENT_MILESTONE_DIR=""
  expect "无里程碑模式：无 docs/m* 放行" pass
  mkdir -p "$tmp/docs/m5"
  printf '# 残留阶段目录\n' >"$tmp/docs/m5/README.md"
  expect "无里程碑模式：残留 docs/m* 被拦" fail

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
