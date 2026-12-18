#!/usr/bin/env python3
"""文档同步门禁的 Python 规则实现（v0.12.20 / WP1）。

从 scripts/check-doc-sync.sh 的 11 个 `PYRULE*` heredoc 逐字抽出：
macOS 系统 bash 3.2 在「命令替换 `$( … )` 内嵌 quoted heredoc」时，若
heredoc 体里出现字面反引号 / 混合引号，词法器会失配（`bash -n` 即失败；
bash 4/5 正常）。改为独立文件 + 子命令分发，shell 侧只保留：

    out="$(python3 "$ROOT/scripts/lib/doc_sync_rules.py" <rule> <原 argv…>)"

契约不变：stdout 逐行输出问题，退出码 1 表示有问题，正常结束表示通过。
分发时把 sys.argv 置为 `[__file__] + argv`，规则体里原来的 sys.argv[1] 等
照常工作；SystemExit 原样透传。

子命令：rule7 rule8 rule9 rule10 rule11 rule26 rule27 rule28
        rule28a rule28b rule28c

v0.12.20 WP1 另对规则 28 / 28a / 28b / 28c 做了加固（整条规则 fail-closed、
28a 去 ipc:: 前缀限制与表格缩进/非反引号容忍、28b 事件名与 payload 简写、
28c 注释剥离与多行臂、28 递归扫描与否定式白名单/正向绑定词）；其余规则体
保持原样。
"""

from __future__ import annotations

import sys


def rule7() -> None:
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

def rule8() -> None:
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

def rule9() -> None:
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

def rule10() -> None:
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

def rule11() -> None:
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

def rule26() -> None:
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

def rule27() -> None:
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


def _strip_rust_comments(src: str) -> str:
    """剥离 Rust 源码中的 // 与 /* */ 注释（保留字符串、字符字面量与换行）。

    28c 用它防止在注释里伪造 execute 的 match 臂；块注释支持 Rust 的嵌套。
    生命周期（'a / 'static）不当作字符字面量，避免吞掉后续源码。
    """
    out: list[str] = []
    i = 0
    n = len(src)
    while i < n:
        c = src[i]
        if c == "/" and i + 1 < n and src[i + 1] == "/":
            j = src.find("\n", i)
            if j == -1:
                j = n
            out.append(" " * (j - i))
            i = j
            continue
        if c == "/" and i + 1 < n and src[i + 1] == "*":
            depth = 1
            j = i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth += 1
                    j += 2
                elif src.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    j += 1
            for ch in src[i:j]:
                out.append("\n" if ch == "\n" else " ")
            i = j
            continue
        if c == "r" and i + 1 < n and src[i + 1] in ('"', "#"):
            k = i + 1
            hashes = 0
            while k < n and src[k] == "#":
                hashes += 1
                k += 1
            if k < n and src[k] == '"':
                close = '"' + "#" * hashes
                j = src.find(close, k + 1)
                j = n if j == -1 else j + len(close)
                out.append(src[i:j])
                i = j
                continue
        if c == '"':
            j = i + 1
            while j < n:
                if src[j] == "\\":
                    j += 2
                    continue
                if src[j] == '"':
                    j += 1
                    break
                j += 1
            out.append(src[i:j])
            i = j
            continue
        if c == "'":
            if i + 1 < n and src[i + 1] == "\\":
                j = i + 3  # 跳过反斜杠与其后的转义字符
                while j < n and src[j] != "'":
                    j += 1
                j = min(n, j + 1)
                out.append(src[i:j])
                i = j
                continue
            if i + 2 < n and src[i + 2] == "'":
                out.append(src[i : i + 3])
                i += 3
                continue
            out.append(c)
            i += 1
            continue
        out.append(c)
        i += 1
    return "".join(out)


def _split_top_level(text: str, sep: str = ",") -> list[str]:
    """按顶层分隔符切分，忽略字符串与括号内部的分隔符。"""
    parts: list[str] = []
    buf: list[str] = []
    depth = 0
    i = 0
    n = len(text)
    while i < n:
        c = text[i]
        if c == '"':
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == '"':
                    j += 1
                    break
                j += 1
            buf.append(text[i:j])
            i = j
            continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        if c == sep and depth == 0:
            parts.append("".join(buf))
            buf = []
            i += 1
            continue
        buf.append(c)
        i += 1
    if "".join(buf).strip():
        parts.append("".join(buf))
    return parts


def _skip_rust_literal(src: str, i: int) -> int:
    """若 src[i] 是字符串 / 字符字面量起点，返回其后的下标；否则原样返回 i。"""
    c = src[i]
    if c == '"':
        j = i + 1
        while j < len(src):
            if src[j] == "\\":
                j += 2
                continue
            if src[j] == '"':
                return j + 1
            j += 1
        return len(src)
    if c == "'":
        if i + 1 < len(src) and src[i + 1] == "\\":
            j = i + 3
            while j < len(src) and src[j] != "'":
                j += 1
            return min(len(src), j + 1)
        if i + 2 < len(src) and src[i + 2] == "'":
            return i + 3
    return i


def rule28() -> None:
    import re, sys, pathlib

    root = pathlib.Path(sys.argv[1])
    milestone = sys.argv[2] if len(sys.argv) > 2 else ""
    roadmap = (root / "docs/roadmap.md").read_text(encoding="utf-8")
    problems = []

    # v1.0.0 行：容忍前导空白与列数变化——不假设版本 / 分支列固定在第 1 / 3 列，
    # 任一非版本列出现 v1.0.0 分支名都算写回。
    rows = [ln for ln in roadmap.splitlines() if re.match(r"^\s*\|\s*v1\.0\.0\s*\|", ln)]
    if not rows:
        problems.append("roadmap §1.3 缺少 v1.0.0 行（未立项前必须保留；立项时按 ADR-0053 撤销本规则）")
    branch_pat = re.compile(r"^(?:`branch-v1\.0\.0`|`v1\.0\.0`|branch-v1\.0\.0)(?:\s|$|（|\()")
    for ln in rows:
        cells = [c.strip() for c in ln.strip().strip("|").split("|")]
        if any(branch_pat.match(c) for c in cells[1:]):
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
        # 放过「不以 / 不 / 不得 / 不能 / 不再 / 无需 / 无须 / 禁止 / 不要 / 尚未 /
        # 仍未 / 无法 / 未 / 没有进入」这类否定式；只拦把阶段进度正面绑定到 v1.0.0 的措辞。
        (
            r"(?<!以)(?<!不)(?<!不得)(?<!不能)(?<!不再)(?<!无需)(?<!无须)(?<!禁止)(?<!不要)"
            r"(?<!尚未)(?<!仍未)(?<!无法)(?<!未)(?<!没有)进入 v1\.0\.0",
            "「进入 v1.0.0」",
        ),
        # 正向绑定词：下一站 / 下一步 / 升级到 / 交付 / 启动 + v1.0.0。
        (
            r"(?:下一站|下一步|升级到|交付|启动)[\s，,：:（(]*(?:是|为|到|就是)?[\s，,：:（(]*v1\.0\.0",
            "「下一站/下一步/升级到/交付/启动 + v1.0.0」",
        ),
    )

    # 扫描面：递归 docs/**/*.md（仍排除 decisions.md / debt.md 与任何 evidence/ 目录），
    # 外加根入口文档；不再依赖固定的 12 个文档清单。
    SCAN = [root / "README.md", root / "THIRD_PARTY_LICENSES.md", root / "AGENTS.md"]
    docs_dir = root / "docs"
    if docs_dir.is_dir():
        for p in sorted(docs_dir.rglob("*.md")):
            if p.name in {"decisions.md", "debt.md"}:
                continue
            if "evidence" in p.relative_to(root).parts:
                continue
            SCAN.append(p)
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

    # platforms.md 的「发布门槛」列不得写回版本号。按表头定位列号（列数/顺序变化
    # 仍可解析），并容忍行首空白；只检查含「发布门槛」表头的那张表（§5 性能基准
    # 也有 macOS / Windows 行，不能误当成发布门槛表）。表头缺失时回退旧列位（第 5 列）。
    platforms = root / "docs/platforms.md"
    if platforms.is_file():
        lines = platforms.read_text(encoding="utf-8").splitlines()

        def cells_of(line: str) -> list[str]:
            return [c.strip() for c in line.strip().strip("|").split("|")]

        def is_table_line(line: str) -> bool:
            return bool(re.match(r"^\s*\|", line))

        blocks = []  # [(表首行号（1 起）, [行文本…])]
        idx = 0
        while idx < len(lines):
            if not is_table_line(lines[idx]):
                idx += 1
                continue
            start = idx
            block = []
            while idx < len(lines) and is_table_line(lines[idx]):
                block.append(lines[idx])
                idx += 1
            blocks.append((start + 1, block))

        for start, block in blocks:
            # 只看表头（块首行）里的「发布门槛」列名——数据行正文也可能出现该词
            # （如 §5 的「发布门槛未立项」备注），不能据此把整张表误认成发布门槛表。
            gate_col = None
            for ci, cell in enumerate(cells_of(block[0])):
                if "发布门槛" in cell:
                    gate_col = ci
                    break
            for offset, line in enumerate(block):
                m = re.match(r"^\s*\|\s*(macOS|Windows)\s*\|", line)
                if not m:
                    continue
                cells = cells_of(line)
                if gate_col is None:
                    # 无「发布门槛」表头的表（如 §5 性能基准）：沿用旧判据只在列数足够时看第 5 列。
                    if len(cells) < 5:
                        continue
                    target = 4
                else:
                    if gate_col >= len(cells):
                        problems.append(
                            f"docs/platforms.md:{start + offset} 平台「{m.group(1)}」行缺少发布门槛列（列数不足）：{line}"
                        )
                        continue
                    target = gate_col
                if "未立项" not in cells[target]:
                    problems.append(
                        f"docs/platforms.md:{start + offset} 平台「{m.group(1)}」的发布门槛列未标「未立项」：{line}"
                    )

    print(
        f"v1.0.0 与阶段序列解绑：{len(rows)} 行 v1.0.0 / 2 个 §2 标题 / {len(seen)} 个文档 / 平台门槛已核对（规则 28）",
        file=sys.stderr,
    )
    for p in problems:
        print(p)
    sys.exit(1 if problems else 0)


def rule28a() -> None:
    import re, sys, pathlib

    root = pathlib.Path(sys.argv[1])
    main_rs = (root / "src-tauri/src/main.rs").read_text(encoding="utf-8")
    doc = (root / "docs/commands.md").read_text(encoding="utf-8")

    # 取 generate_handler![…] 的平衡方括号；不限制 ipc:: 前缀，每个条目取路径末段标识符。
    handlers = set()
    m = re.search(r"generate_handler!\s*\[", main_rs)
    if m:
        i = m.end()
        depth = 1
        j = i
        while j < len(main_rs) and depth:
            if main_rs[j] == "[":
                depth += 1
            elif main_rs[j] == "]":
                depth -= 1
            j += 1
        body = main_rs[i : j - 1] if depth == 0 else ""
        body = _strip_rust_comments(body)
        for item in _split_top_level(body):
            item = re.sub(r"#\s*\[[^\]]*\]", " ", item)  # 去掉 #[cfg(...)] 之类属性
            ids = re.findall(r"[A-Za-z_][A-Za-z0-9_]*", item)
            if ids:
                handlers.add(ids[-1])

    def table_ids(title: str) -> set:
        sec = re.search(rf"^## {re.escape(title)}.*?$(.*?)(?=^## |\Z)", doc, re.S | re.M)
        if not sec:
            return set()
        ids = set()
        lines = sec.group(1).splitlines()
        i = 0
        while i < len(lines):
            if not re.match(r"^\s*\|", lines[i]):
                i += 1
                continue
            block = []
            while i < len(lines) and re.match(r"^\s*\|", lines[i]):
                block.append(lines[i])
                i += 1
            # 每个表格块的首行是表头（列名/列数任意），其后才是数据行；
            # 数据行容忍缩进与非反引号 id。
            for row in block[1:]:
                cells = [c.strip() for c in row.strip().strip("|").split("|")]
                if not cells:
                    continue
                first = cells[0]
                if not first or set(first) <= set("-: "):
                    continue
                if "`" in first:
                    found = re.findall(r"`([A-Za-z_][A-Za-z0-9_]*)`", first)
                else:
                    found = re.findall(r"[A-Za-z_][A-Za-z0-9_]*", first)
                ids.update(found)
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


def rule28b() -> None:
    import re, sys, pathlib

    root = pathlib.Path(sys.argv[1])
    ipc_rs = (root / "src-tauri/src/ipc.rs").read_text(encoding="utf-8")
    doc = (root / "docs/commands.md").read_text(encoding="utf-8")

    bridge = re.search(r"pub fn attach_event_bridge\(.*?\n\}\n", ipc_rs, re.S)
    body = bridge.group(0) if bridge else ""

    def payload_keys(payload: str) -> set:
        keys = set()
        for item in _split_top_level(payload):
            item = item.strip()
            if not item:
                continue
            m = re.match(r'^"([A-Za-z_][A-Za-z0-9_]*)"\s*:', item)
            if m:
                keys.add(m.group(1))
                continue
            # json!({ key }) 简写（也接受 key: value 的裸键写法）。
            m = re.match(r"^([A-Za-z_][A-Za-z0-9_]*)\s*(?::|$)", item)
            if m:
                keys.add(m.group(1))
        return keys

    code = {}
    for name, payload in re.findall(
        r'\(\s*"([a-z0-9_]+(?:\.[a-z0-9_]+)+)",\s*(?:serde_json::)?json!\(\{(.*?)\}\)',
        body,
        re.S,
    ):
        code[name] = payload_keys(payload)

    sec = re.search(r"^## 事件（初版）.*?$(.*?)(?=^## |\Z)", doc, re.S | re.M)
    docs = {}
    if sec:
        for line in sec.group(1).splitlines():
            if not re.match(r"^\s*\|\s*`", line):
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
            text = p.read_text(encoding="utf-8")
            for fm in re.finditer(
                r"""listenKernel(?:<[^>]*>)?\(\s*(?:"([^"]+)"|'([^']+)'|`([^`]+)`)""",
                text,
            ):
                name = fm.group(1) or fm.group(2) or fm.group(3)
                if name and "${" not in name:
                    frontend.add(name)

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


def rule28c() -> None:
    import re, sys, pathlib

    rs = (pathlib.Path(sys.argv[1]) / "crates/iris-core/src/commands.rs").read_text(encoding="utf-8")

    registry = set()
    for m in re.finditer(r"CommandDescriptor\s*\{(.*?)\n\s*\}", rs, re.S):
        mm = re.search(r'id:\s*"([^"]+)"', m.group(1))
        if mm:
            registry.add(mm.group(1))

    # 先剥注释：块注释里伪造 `"id" =>` 臂不算执行臂（行注释同理）。
    code = _strip_rust_comments(rs)
    arms = set()
    start = code.find("match id {")
    if start >= 0:
        # 取 match id { ... } 的配对右花括号，避免把函数后面的内容算进来。
        i = start + len("match id {")
        depth = 1
        j = i
        while j < len(code) and depth:
            skip = _skip_rust_literal(code, j)
            if skip != j:
                j = skip
                continue
            c = code[j]
            if c == "{":
                depth += 1
            elif c == "}":
                depth -= 1
            j += 1
        block = code[i : j - 1] if depth == 0 else code[i:]

        # 只收顶层（括号深度 0）的 `=>`；臂模式可以跨多行、用 `|` 串联多个字面量。
        arrows = []
        depth = 0
        k = 0
        while k < len(block):
            skip = _skip_rust_literal(block, k)
            if skip != k:
                k = skip
                continue
            c = block[k]
            if c in "([{":
                depth += 1
            elif c in ")]}":
                depth -= 1
            elif depth == 0 and block.startswith("=>", k):
                arrows.append(k)
                k += 2
                continue
            k += 1
        for pos in arrows:
            m = re.search(
                r'((?:"(?:\\.|[^"\\])*"\s*(?:\|\s*"(?:\\.|[^"\\])*"\s*)*))\s*$',
                block[:pos],
            )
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


RULES = {
    "rule7": rule7,
    "rule8": rule8,
    "rule9": rule9,
    "rule10": rule10,
    "rule11": rule11,
    "rule26": rule26,
    "rule27": rule27,
    "rule28": rule28,
    "rule28a": rule28a,
    "rule28b": rule28b,
    "rule28c": rule28c,
}


def main(argv: list[str]) -> int:
    if not argv or argv[0] not in RULES:
        names = " | ".join(RULES)
        print(f"用法：doc_sync_rules.py <{names}> <参数…>", file=sys.stderr)
        return 2
    rule = RULES[argv[0]]
    sys.argv = [__file__] + argv[1:]
    rule()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
