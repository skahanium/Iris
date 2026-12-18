#!/usr/bin/env bash
# 设计一致性检查：仓库内「两处各写一遍、必须一致」的值，以及组件样式的 token 纪律。
#
# 1. mermaid themeVariables 的 jsdom 兜底表 vs tokens.css 浅色值
#    （jsdom 不解析自定义属性，mermaidThemeVariables() 在测试里只能拿兜底值；
#     tokens.css 改了色值而兜底表没跟，测试仍绿但真实渲染与基线不符。）
# 2. 响应式断点：breakpoints.ts 的 JS 常量 vs 各 CSS module 的 @media 字面量
#    （CSS 无法读 JS 常量、@media 也不支持自定义属性，两边只能各写字面量。）
# 3. 组件样式不得出现字面量 font-size / border-radius / padding / margin / gap
# 4. 不得引用 tokens.css 未定义的自定义属性（CSS 与 TS/TSX 两侧都查）
# 5. --muted 不得作 color 值或被 color 消费的中间变量（tokens.css:38「只留给图标与装饰」）
# 6. 可交互控件（cursor: pointer）热区不得 < 24×24，除非有伪元素外扩
# 7. border / border-*-width / outline / box-shadow 的 px 字面量（1px 发丝线除外）
# 8. 不得定义零消费的死 token（`--z-modal` 这类「为未来需求预留」的抽象）
# 9. `border*: 1px solid var(--hairline)` 必须走简写 token：文档层与区域线 `var(--hairline)`、
#    控件边界 `var(--border-control)`、引用条 `var(--quote-bar)`（**不存在 `--border`**，
#    v0.9.0 已把它换成长度为 0 的纯颜色 `--line` 并拆出上述三个简写 token）
# 10. font-weight 字面量必须走 `var(--fw-*)`
# 11. line-height 字面量必须走 `var(--lh-*)`（豁免 0 与 1）
# 12. 控件高 28 / 30 / 32 / 36px 必须走 token
# 13. `--text-marker` 必须是**字面色值**（不能是 color-mix / var 派生），且与
#     `--text-secondary` 的 WCAG 对比度 ≥ 1.5:1（浅 / 深双档）——spec §3.5 要求
#     「语法标记与注释的染色必须可区分」，v0.7.0 的派生值实测只差 ΔRGB 14–18，
#     无法验收；派生值也让门禁无法机械判定，故一并要求字面值。
#
# ── v0.9.0（M3e / ADR-0030）新增的**感知质量**判据 ──
# 此前 13 条全是**一致性**判据（不许写死 px、不许引用未定义 token、不许死 token…），
# 没有一条管「看不看得见」。结果是门禁 28 步全绿，而实测：相邻面只差 1.06–1.12:1
# （肉眼不可分辨，结构只能靠 78 处 1px 发丝线）、hover 1.06:1（等于没有反馈）、
# 116 处字号挤在 11/12px、五个状态 token 全是朱砂派生（暖米底上的脏粉色）。
# 下列五条把 roadmap §1.1「S4 纯外观」中可机械判定的部分提到与 S2 同级：
# 14. 相邻面（--paper ↔ --shell、--raised ↔ --shell）对比度 ≥ 1.2:1（浅 / 深双档）
# 15. --hover 叠在 --shell 上的可见度 ≥ 1.15:1（浅 / 深双档）
# 16. 外壳 1px 结构线只允许出现在**区域线白名单**上（TopBar/StatusBar 的 .bar、App 的
#     .sidebar、BacklinksPanel 的 .panel、FileTree 的 .dbSection），且必须写
#     `var(--hairline)`；`background: var(--line)` 画的块与字面色值 1px 边框同样受检
#     （v0.47 / ADR-0033；v0.46 的判据是「不得用 var(--line)」，漏了 --hairline /
#     background 块 / 字面色三条路）
# 17. 字号 token 不得 < 12px
# 18. 状态 token（--hover / --press / --selection / --cursor-ring / --state-* /
#     --selected-line）不得派生自 --accent
#
# ── v0.9.0 S9 收口新增 ──
# 19. border 简写不得只给颜色：`border: var(--X)` 若 --X 是纯颜色，CSS 简写会把
#     border-style 置为初值 none，得到一条**宽度 0 的隐形边框**。S3 重写 token 时把
#     `--border: 1px solid var(--hairline)` 换成纯颜色 `--line`，31 处调用点原样保留，
#     正文表格行 / 代码块描边 / hr / 视图分隔全部不渲染，而规则 4 与 8 只查「名字
#     对不对」，门禁 28 步全绿。判据：--X 展开后必须同时含线宽与线型。
# 20. 侧栏 / 右栏缺省宽度：App.tsx 的 `loadNumberPref("sidebarWidth" | "panelWidth", N)`
#     必须等于 tokens.css 的 `--sidebar-w` / `--panel-w`。App 总是内联注入宽度，token 的
#     值只在它不注入时才是兜底——S3 把 token 定成方向稿的 272 / 264，App 缺省却仍是
#     260 / 240，token 从未生效。
# 21. 设计资产（docs/design/direction-v0.9.html + docs/design/mockups/）不得与实现脱节：
#     引用的 token 必须在 tokens.css 存在（或以 `--page-` 开头，演示页自身）；不得出现
#     < 12px 的字面量字号；mockup 断点只能是 880 / 520。设计资产不在任何门禁里，
#     于是可以悄悄和实现分叉——v0.9.0 就发生过（mockup 断点 1100/900/760、45 处
#     <12px 字号、方向稿 15 个自造 token 与 5 处值漂移）。
#
# 3–6 是 S3.5 建立、S4/S5/S6 各自复发的硬纪律：三态约定、--muted 不当正文、热区
# 24×24、token 纪律此前只靠人工评审把关，没有门禁——所以 S4（figure 状态、quote
# 标签色、脚注热区）、S5（--danger 死 token、表格无 hover/cursor）、S6（--muted
# 回归、ExportDialog 零 token）各复发一次。
#
# ── v0.12.20（B7c）：规则 26 由「脚本硬编码基线」升级为「spec §3.5 ↔ tokens.css」──
# 26. 从 docs/spec.md 的 `### 3.5` 解析声明值，再与 tokens.css 浅/深主题值对拍：
#     界面字号六档（含 17（正文）→ --fs-prose）、动效三档 + enter/exit 120–200ms
#     窗口 + --ease/--ease-in/--ease-caret、界面尺度（顶栏 44 / 标签 120–230 /
#     右栏 tab 38 / 树行 32 / 状态栏 30 / 侧栏 272 / 右栏 264 / 图标按钮 ≥24）、
#     边框简写（--hairline / --border-control / --quote-bar）、焦点环
#     （--focus-outline = 2px solid --focus-color，--focus-color 由 --ink 派生）与
#     对比度门槛（--text-secondary ≥4.5:1、--muted ≥3:1、--border-control ≥3:1、
#     焦点环叠面 ≥3:1；浅/深双档）。覆盖 debt B38（规则 4/8 值盲区）与
#     B44/G5（规则 26 名不符实、38 与 120–230 无断言）。
#
# ── v0.5.2 修：本脚本此前有三处死代码，「门禁存在但打不中」──
#   a) `HAIRLINE_PROPS`（border/outline/box-shadow）：`check_value()` 只在
#      `prop in SPACING_PROPS` 时调用，两者交集为空 → 这五类属性的 px 字面量
#      **完全不被检查**。后果：v0.5.1 的 S3 提交信息写着「PropertiesPanel 已改走
#      `--focus-outline`」，实际 `outline: 2px solid color-mix(...)` 原封不动，
#      门禁全绿放行。这是「提交信息声称做了但没做」的根因。
#   b) `REL_UNITS`：零引用。`PX_RE` 只匹配 px，相对单位天然不匹配，该常量是纯装饰。
#   c) `EXTRA_ALLOW = {"border-radius": {"50"}}`：意图豁免 `border-radius: 50%`
#      （脏标记圆点），但 `num` 来自 `PX_RE`（只匹配 px），`50%` 永远产不出 `num == "50"`。
#   d) 附带缺口：`PX_RE` 的负向先行 `(?<![\w.-])` 让**所有负 px 字面量**
#      （`margin: -3px`、`box-shadow: inset 0 -1px 0`）也不被检查。
#   现在 3/7 合并为一条「受检属性」通道，负值走独立正则，存量债逐条具名豁免。
#
# 为什么不在 src/ 里做：需要读文件（node:fs），而 check-boundaries R2 禁止
# src/ 内出现 node:* 导入（测试文件也不豁免）；vitest 的 CSS 处理又把 `?raw`
# 桩成空串。这类「仓库一致性」本就该在 scripts/ 里跑。
#
# 用法：bash scripts/check-design-consistency.sh [--self-test | <root>]
set -euo pipefail

# v0.12.7：Windows 中文控制台（cp936）下 Python 打印 `↔` 等非 GBK 字符会
# UnicodeEncodeError，让自检假红。本脚本的检查内容与 locale 无关，强制 UTF-8 I/O。
export PYTHONUTF8=1
export PYTHONIOENCODING=utf-8

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"

run_main() { # run_main <root> [存量债覆盖 JSON]
  "$PY" - "$1" "${2:-}" <<'PYEOF'
import json
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
legacy_override = sys.argv[2] if len(sys.argv) > 2 else ""
failures: list[str] = []


def norm(value: str) -> str:
    return re.sub(r"\s+", " ", value).strip()


def strip_comments(css: str) -> str:
    """注释替换为等量换行：既不参与解析，又保持行号不变。"""
    return re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), css, flags=re.S)


def report(rel: str, line_no: int, msg: str) -> None:
    failures.append(f"{rel}:{line_no} {msg}")


# ── 1) mermaid 兜底表 vs tokens.css 浅色块 ──────────────────────────────
tokens_path = root / "src/design/tokens.css"
tokens_css = strip_comments(tokens_path.read_text(encoding="utf-8"))

# v0.5.2 加固：此前用 `tokens_css.index(':root,\n[data-theme="light"]')` 定位起点、
# `index("\n}", open_brace)` 定位终点——两者都依赖**精确换行格式**，重排 tokens.css
# 会静默改变 light_block 的边界（不报错，只是对拍范围错），且选择器缺失时
# `.index()` 抛 ValueError 而非给出可读失败。改为正则定位 + 花括号配平。
light_m = re.search(r':root\s*,\s*\[data-theme="light"\]\s*\{', tokens_css)
if not light_m:
    failures.append('tokens.css 找不到浅色块选择器 `:root, [data-theme="light"] {`')
    light_block = ""
else:
    depth = 1
    idx = light_m.end()
    while idx < len(tokens_css) and depth > 0:
        ch = tokens_css[idx]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        idx += 1
    if depth != 0:
        failures.append("tokens.css 浅色块花括号不配平")
    light_block = tokens_css[light_m.end() : idx - 1]

declared = {
    m.group(1): norm(m.group(2))
    for m in re.finditer(r"(--[a-z0-9-]+)\s*:\s*([^;]+);", light_block)
}

mermaid_src = (root / "src/editor/renderMermaid.ts").read_text(encoding="utf-8")
table = re.search(
    r"MERMAID_TOKEN_FALLBACK[^=]*=\s*\{(.*?)\n\};", mermaid_src, re.S
)
if not table:
    failures.append("renderMermaid.ts 找不到 MERMAID_TOKEN_FALLBACK 表")
else:
    fallbacks = {
        m.group(1): norm(m.group(2).strip().strip(",").strip("'\""))
        for m in re.finditer(r'"(--[a-z0-9-]+)"\s*:\s*(.+?),\s*$', table.group(1), re.M)
    }
    if not fallbacks:
        failures.append("MERMAID_TOKEN_FALLBACK 表解析为空（正则未匹配）")
    for name, fallback in fallbacks.items():
        actual = declared.get(name)
        if actual is None:
            failures.append(f"tokens.css 浅色块缺少 {name}（兜底表里有）")
        elif actual != fallback:
            failures.append(
                f"{name} 兜底值与 tokens.css 不一致：兜底 {fallback!r} vs tokens {actual!r}"
            )
    print(f"  mermaid 兜底表：{len(fallbacks)} 项已对拍")

# ── 1b) motion.ts 的 MOTION_TOKEN_FALLBACK vs tokens.css 浅色块 ──────────
# JS 侧 setTimeout 读不到 CSS（jsdom 不加载 CSS Modules），故留兜底表；兜底值必须
# 与 tokens.css 一致，否则真实应用里退场时长与 CSS 动画时长对不上（v0.6.0 S3）。
motion_src = (root / "src/shell/motion.ts").read_text(encoding="utf-8")
motion_table = re.search(
    r"MOTION_TOKEN_FALLBACK[^=]*=\s*\{(.*?)\n\};", motion_src, re.S
)
if not motion_table:
    failures.append("motion.ts 找不到 MOTION_TOKEN_FALLBACK 表")
else:
    motion_fallbacks = {
        m.group(1): norm(m.group(2).strip().strip(",").strip("'\""))
        for m in re.finditer(r'"(--[a-z0-9-]+)"\s*:\s*(.+?)\s*,?\s*$', motion_table.group(1), re.M)
    }
    if not motion_fallbacks:
        failures.append("MOTION_TOKEN_FALLBACK 表解析为空（正则未匹配）")
    for name, fallback in motion_fallbacks.items():
        actual = declared.get(name)
        if actual is None:
            failures.append(f"tokens.css 浅色块缺少 {name}（motion 兜底表里有）")
        elif actual != fallback:
            failures.append(
                f"{name} 兜底值与 tokens.css 不一致：兜底 {fallback!r} vs tokens {actual!r}"
            )
    print(f"  motion 兜底表：{len(motion_fallbacks)} 项已对拍")

# ── 2) 断点：breakpoints.ts vs CSS @media ─────────────────────────────
bp_src = (root / "src/shell/breakpoints.ts").read_text(encoding="utf-8")
consts = {
    m.group(1): int(m.group(2))
    for m in re.finditer(r"export const ([A-Z_]+) = (\d+);", bp_src)
}
narrow = consts.get("NARROW_MAX")
compact = consts.get("COMPACT_MAX")
if narrow is None or compact is None:
    failures.append("breakpoints.ts 缺少 NARROW_MAX / COMPACT_MAX")
else:
    allowed = {narrow, compact, 720}  # 720 = SettingsPanel 既有断点
    css_files = sorted(root.glob("src/**/*.css"))
    seen_narrow: list[str] = []
    seen_compact: list[str] = []
    for path in css_files:
        css = path.read_text(encoding="utf-8")
        rel = path.relative_to(root).as_posix()
        for m in re.finditer(r"@media\s*\(max-width:\s*(\d+)px\)", css):
            width = int(m.group(1))
            if width not in allowed:
                failures.append(f"{rel} 出现未登记断点 {width}px（允许：{sorted(allowed)}）")
            if width == narrow:
                seen_narrow.append(rel)
            if width == compact:
                seen_compact.append(rel)
    if len(seen_narrow) < 2:
        failures.append(f"880px 窄屏断点只在 {len(seen_narrow)} 个 CSS 出现（应 ≥2）")
    if not seen_compact:
        failures.append("520px 紧凑断点未在任何 CSS 出现（<520px 必然横向溢出）")
    print(
        f"  断点：880px × {len(seen_narrow)} 文件、520px × {len(seen_compact)} 文件；"
        f"已扫描 {len(css_files)} 个 CSS"
    )

# ── 3–8) 组件样式 token 纪律 ───────────────────────────────────────────
# tokens.css 是色 / 字 / 间距 / 动效的唯一来源；组件只消费变量，不写死数值。
#
# 检查面：
#   - SPACING_PROPS：字号 / 圆角 / 间距的 px 字面量（正值与负值都查）
#   - HAIRLINE_PROPS：border / border-*-width / outline / box-shadow 的 px 字面量
#   - 发丝线豁免：HAIRLINE_PROPS 上的 1px 与 -1px（`border: 1px solid`、
#     `box-shadow: inset 0 -1px 0` 都是发丝线，不是「写死数值」）
#   - 相对单位 em/rem/%/vh/vw/ch/vmin/vmax/fr 天然不匹配 px 正则，无需白名单
#     （v0.5.1 曾为此留了 `REL_UNITS` 常量，但零引用——已删）
#   - var()/calc()/min()/max()/clamp() 内部不查
#   - 存量债：`LEGACY_ALLOW` 逐条具名豁免，且**必须仍然命中**——清单腐化即失败，
#     所以它不可能退化成「整类放行」的 blanket exemption
SPACING_PROPS = (
    "font-size", "border-radius", "padding", "margin", "gap",
    "padding-top", "padding-right", "padding-bottom", "padding-left",
    "margin-top", "margin-right", "margin-bottom", "margin-left",
    "row-gap", "column-gap",
)
HAIRLINE_PROPS = (
    "border", "border-width", "border-top", "border-right", "border-bottom",
    "border-left", "border-top-width", "border-right-width",
    "border-bottom-width", "border-left-width", "outline", "outline-width",
    "outline-offset",
    "box-shadow",
)
CHECKED_PROPS = SPACING_PROPS + HAIRLINE_PROPS
HAIRLINE_PX_OK = {"1"}  # 发丝线：1px 与 -1px
# 正值：前置排除 [\w.-] 以免匹配到标识符内部（如假想的 `--x-2px`）
PX_RE = re.compile(r"(?<![\w.-])(\d+(?:\.\d+)?)px\b")
# 负值：前置只排除 [\w.]，否则 `margin: -3px` / `inset 0 -1px 0` 会被漏掉
NEG_PX_RE = re.compile(r"(?<![\w.])-(\d+(?:\.\d+)?)px\b")
FUNC_RE = re.compile(r"\b(?:var|calc|min|max|clamp)\([^()]*\)")

# 已知 --muted 合规用途：图标 / 装饰线 / 禁用态（docs/design/README.md:83）
MUTED_OK_SELECTOR = re.compile(r"(?::disabled|\.caret|\.caretSpacer|svg|\.outlineToggle|icon|Icon)")

# ── 存量债（v0.6.0 S5/S6 收口时逐条删除）────────────────────────────────
# 键 = (文件, 选择器, 属性, 归一化值)。**必须仍然命中**，否则报「清单腐化」。
# 分类与去向见各条原因；`--selected-line` / `--border` / 语义色 token 在 v0.6.0
# 才创建（铁律 3：先改 spec 再实现），故此处只能具名豁免、不能提前收口。
BUILTIN_LEGACY: list[tuple[str, str, str, str, str]] = [
    # —— 命中区 / visually-hidden 的负向偏移：token 阶梯里没有对应值 ——
    # v0.10.0：`.sideResizer` / `.panelResizer` 的 `margin-right: -3px` 已收口为
    # `var(--resizer-overlap)`（区域线贴住纸面，见 ADR-0033），两条具名豁免随之删除。
    ("src/shell/CommandPalette.module.css", ".srTitle", "margin", "-1px",
     "屏幕阅读器专用标题的 visually-hidden 标准写法（1px clip + -1px margin）"),
    # v0.11.19（ADR-0038）：QuickOpen / SearchPanel 合并为 UnifiedSearch，两条豁免并为此条
    ("src/shell/UnifiedSearch.module.css", ".srTitle", "margin", "-1px",
     "同上"),
    # —— 选中左线 `inset 2px 0 0 var(--accent)` → v0.6.0 S5/S6 收敛为 --selected-line ——
    # —— 错误 / 状态左线 → v0.6.0 S1 语义色 token（danger/warning）——
    ("src/shell/ViewPane.module.css", ".row[data-error=\"true\"] td:first-child",
     "box-shadow", "inset 2px 0 0 var(--danger)",
     "错误标记非选中；S1 已归 --danger；v0.6.0 S6 列为「不应统一」"),
    # —— 布局占位 / tab 下边线 → v0.6.0 S6 ——
    ("src/shell/BacklinksPanel.module.css", ".tab", "border-bottom",
     "2px solid transparent", "v0.10.2 复核保留：2px 是透明占位（提供线宽），颜色由 [aria-selected] 状态规则给；删掉会让激活线塌成 0"),
    ("src/shell/BacklinksPanel.module.css", ".item", "border-left",
     "2px solid transparent",
     "S6：左边界改透明占位（选中态走 --selected-line，实线会与它叠成 4px）；2px 宽度保留以免内容左移"),
    # —— 装饰 / 交互态：不属于「选中语言」，v0.6.0 S6 列为「不应统一」——
    ("src/editor/editor.css", ".cm-callout", "border-left",
     "3px solid var(--callout-bar)", "callout 色条（3px 装饰）；v0.6.0 S1 判语义色"),
    ("src/editor/editor.css", ".cm-margin-note", "border-left",
     "2px solid var(--accent)", "v0.10.2 复核保留：spec §3.5「页边槽」批准的朱砂语义线（与 --selected-line 不同用途）"),
    ("src/shell/BoardPane.module.css", ".column[data-over=\"true\"]", "outline",
     "2px dashed var(--accent)", "拖放目标虚线环；v0.6.0 S6「不应统一」"),
    ("src/shell/BoardPane.module.css", ".card[data-dragging=\"true\"]", "outline",
     "2px dashed var(--accent)", "拖拽抬起虚线环；v0.6.0 S2/S6"),
    ("src/editor/DocEditor.tsx", ".cm-embed", "borderLeft",
     "2px solid var(--accent)", "v0.10.2 复核保留：嵌入块的朱砂语义线（spec §2.3 嵌入渲染），与选中语言无关"),
]

if legacy_override:
    legacy_rows = [tuple(row) for row in json.loads(pathlib.Path(legacy_override).read_text(encoding="utf-8"))]
else:
    legacy_rows = BUILTIN_LEGACY
LEGACY_ALLOW: dict[tuple[str, str, str, str], str] = {
    (row[0], row[1], row[2], row[3]): row[4] for row in legacy_rows
}
legacy_hits: set[tuple[str, str, str, str]] = set()

css_paths = sorted(root.glob("src/**/*.css"))
ts_paths = sorted(list(root.glob("src/**/*.ts")) + list(root.glob("src/**/*.tsx")))

literal_hits = 0
undefined_hits = 0
muted_hits = 0
hotzone_hits = 0
interactive_checked = 0

# 已定义的自定义属性全集（浅色 + 深色 + 局部定义）；注释里的 `--x:` 不算定义
all_defined = set(re.findall(r"(--[a-z0-9-]+)\s*:", tokens_css))
for path in css_paths:
    all_defined |= set(
        re.findall(r"(--[a-z0-9-]+)\s*:", strip_comments(path.read_text(encoding="utf-8")))
    )


def strip_funcs(value: str) -> str:
    """去掉 var()/calc() 等函数调用，只留裸字面量。"""
    prev = None
    while prev != value:
        prev = value
        value = FUNC_RE.sub("", value)
    return value


def check_value(rel: str, sel: str, line_no: int, prop: str, value: str) -> int:
    """返回该声明的违规 px 个数。"""
    bare = strip_funcs(value)
    key = (rel, sel, prop, norm(value))
    legacy_reason = LEGACY_ALLOW.get(key)
    n = 0
    for rx, sign in ((PX_RE, ""), (NEG_PX_RE, "-")):
        for m in rx.finditer(bare):
            num = m.group(1)
            if prop in HAIRLINE_PROPS and num in HAIRLINE_PX_OK:
                continue  # 发丝线
            if legacy_reason is not None:
                legacy_hits.add(key)
                continue
            n += 1
            report(
                rel,
                line_no,
                f"{sel} {prop}: {value.strip()} 含字面量 {sign}{num}px（应走 token）",
            )
    return n


# —— 3/7) 字面量字号 / 圆角 / 间距 / 发丝类（CSS 规则块）——
RULE_RE = re.compile(r"([^{}]+)\{([^{}]*)\}", re.S)
DECL_RE = re.compile(r"([a-z-]+)\s*:\s*([^;]+);")

# 每个文件的 `cursor: pointer` 选择器 → 是否有尺寸保证 / 伪元素外扩
pointer_selectors: dict[str, list[tuple[str, str, int]]] = {}
pseudo_expand: dict[str, set[str]] = {}

for path in css_paths:
    css = path.read_text(encoding="utf-8")
    rel = path.relative_to(root).as_posix()
    # 剥离注释：否则 `/* —— xxx —— */ .sel` 的注释会被当成选择器的一部分
    css_nc = strip_comments(css)
    # 先收集伪元素外扩（SEL::after / SEL::before 带负 inset）
    for m in re.finditer(r"([^{}]+)\{([^{}]*)\}", css_nc, re.S):
        sel = norm(m.group(1))
        body = m.group(2)
        if "::after" in sel or "::before" in sel:
            if re.search(r"inset\s*:\s*-\d", body) or re.search(r"margin\s*:\s*-\d", body):
                base = re.sub(r"::(after|before).*$", "", sel).strip()
                pseudo_expand.setdefault(rel, set()).add(base)
    for m in RULE_RE.finditer(css_nc):
        sel = norm(m.group(1))
        body = m.group(2)
        # 报告行号必须指向**声明本身**：`([^{}]+)` 会贪婪吃掉规则块之间的空行，所以
        # `m.start()` 落在上一条 `}` 之后的空行上；按绝对偏移算才准（v0.5.2 修）。
        sel_offset = m.start() + (len(m.group(1)) - len(m.group(1).lstrip()))
        line_no = css_nc[:sel_offset].count("\n") + 1
        if "cursor: pointer" in body:
            pointer_selectors.setdefault(rel, []).append((sel, body, line_no))
        for dm in DECL_RE.finditer(body):
            prop = dm.group(1).strip()
            value = dm.group(2).strip()
            decl_line = css_nc[: m.start(2) + dm.start()].count("\n") + 1
            if prop in CHECKED_PROPS:
                literal_hits += check_value(rel, sel, decl_line, prop, value)
            # —— 4) 引用未定义的自定义属性（CSS 侧）——
            for vm in re.finditer(r"var\(\s*(--[a-z0-9-]+)", value):
                name = vm.group(1)
                if name not in all_defined:
                    undefined_hits += 1
                    report(rel, decl_line, f"{prop} 引用未定义的自定义属性 {name}")
            # —— 5) --muted 作文字色 ——
            if prop == "color" and re.search(r"var\(\s*--muted", value):
                if not MUTED_OK_SELECTOR.search(sel):
                    muted_hits += 1
                    report(rel, decl_line, f"{sel} 用 --muted 作 color（tokens.css:38 只留给图标与装饰）")

# —— 3/7) TS 侧 StyleModule / 样式对象里的字面量 ——
TS_STYLE_PROPS = (
    "fontSize", "borderRadius", "padding", "margin", "gap",
    "border", "borderWidth", "borderTop", "borderRight", "borderBottom",
    "borderLeft", "outline", "outlineWidth", "boxShadow",
)
TS_HAIRLINE_PROPS = {
    "border", "borderWidth", "borderTop", "borderRight", "borderBottom",
    "borderLeft", "outline", "outlineWidth", "boxShadow",
}
TS_STYLE_RE = re.compile(
    r"\b(" + "|".join(TS_STYLE_PROPS) + r')\s*:\s*"([^"]+)"'
)
TS_KEY_RE = re.compile(r'^\s*(?:"([^"]+)"|([A-Za-z_$][\w$]*))\s*:\s*\{\s*$', re.M)


def enclosing_key(src: str, pos: int) -> str:
    """向上找最近的 `"选择器": {` —— TS 样式对象没有 CSS 规则块，需要还原归属。"""
    found = None
    for cand in TS_KEY_RE.finditer(src[:pos]):
        found = cand
    return (found.group(1) or found.group(2)) if found else ""


for path in ts_paths:
    src = path.read_text(encoding="utf-8")
    rel = path.relative_to(root).as_posix()
    for m in TS_STYLE_RE.finditer(src):
        prop = m.group(1)
        value = m.group(2)
        line_no = src[: m.start()].count("\n") + 1
        sel = enclosing_key(src, m.start())
        bare = strip_funcs(value)
        key = (rel, sel, prop, norm(value))
        legacy_reason = LEGACY_ALLOW.get(key)
        for rx, sign in ((PX_RE, ""), (NEG_PX_RE, "-")):
            for pm in rx.finditer(bare):
                num = pm.group(1)
                if prop in TS_HAIRLINE_PROPS and num in HAIRLINE_PX_OK:
                    continue  # 发丝线
                if legacy_reason is not None:
                    legacy_hits.add(key)
                    continue
                literal_hits += 1
                report(rel, line_no, f"{sel} {prop}: \"{value}\" 含字面量 {sign}{num}px（应走 token）")
    # —— 4) 引用未定义的自定义属性（TS/TSX 侧）——
    # v0.5.2 扩面：此前只扫 CSS，DocEditor.tsx 的 12 处 var() 引用完全不在检查面内
    # （实测 `--content-width` 只在 TS 侧被引用——CSS 改名它不会红）。
    for vm in re.finditer(r"var\(\s*(--[a-z0-9-]+)", src):
        name = vm.group(1)
        if name not in all_defined:
            undefined_hits += 1
            report(
                rel,
                src[: vm.start()].count("\n") + 1,
                f"引用未定义的自定义属性 {name}（TS/TSX 侧）",
            )

# —— 5b) --muted 被 color 消费的中间变量 ——
for path in css_paths:
    css = path.read_text(encoding="utf-8")
    rel = path.relative_to(root).as_posix()
    for m in re.finditer(r"(--[a-z0-9-]+)\s*:\s*([^;]*var\(\s*--muted[^;]*);", css):
        var_name = m.group(1)
        line_no = css[: m.start()].count("\n") + 1
        # 该变量是否被某处 color 消费
        consumers = [
            cm.group(1)
            for cm in re.finditer(r"([^{}]+)\{[^{}]*\}", css, re.S)
            if re.search(rf"color\s*:\s*var\(\s*{re.escape(var_name)}", cm.group(0))
        ]
        if consumers:
            muted_hits += 1
            report(
                rel,
                line_no,
                f"{var_name} 派生自 --muted 且被 color 消费（{norm(consumers[0])}）——"
                f"可读文本应用 --text-secondary",
            )

# —— 8) 死 token：定义了但全仓零消费 ——
# roadmap §0「不为未来需求写现在用不上的抽象」。v0.5.1 的规则 4 只拦「引用未定义」，
# 不拦「定义未用」——`--z-modal` 因此存活。消费面：CSS var()、TS/TSX var()、
# TS/TSX 字符串字面量（getPropertyValue / 兜底表）、index.html、设计稿 mockup。
consumed: set[str] = set()
# 只看 CSS / HTML 的 `var()`——用于下面的「setProperty 必须有 CSS 消费者」判据。
css_var_consumed: set[str] = set()
for path in css_paths:
    found = set(
        re.findall(r"var\(\s*(--[a-z0-9-]+)", strip_comments(path.read_text(encoding="utf-8")))
    )
    consumed |= found
    css_var_consumed |= found
for path in ts_paths:
    src = path.read_text(encoding="utf-8")
    ts_var = set(re.findall(r"var\(\s*(--[a-z0-9-]+)", src))
    consumed |= ts_var
    # TS 里的 `var(--x)`（如 DocEditor.tsx:389 的 maxWidth）是真实渲染消费，算 CSS 消费者；
    # 裸字符串字面量（setProperty / getPropertyValue / 兜底表）不算。
    css_var_consumed |= ts_var
    consumed |= set(re.findall(r"[\"'`](--[a-z0-9-]+)[\"'`]", src))
for extra in [root / "index.html", *sorted(root.glob("docs/design/mockups/**/*.html"))]:
    if not extra.exists():
        continue
    text = extra.read_text(encoding="utf-8")
    found = set(re.findall(r"var\(\s*(--[a-z0-9-]+)", text))
    consumed |= found
    css_var_consumed |= found
    consumed |= set(re.findall(r"[\"'`](--[a-z0-9-]+)[\"'`]", text))

dead_tokens = sorted(all_defined - consumed)
for name in dead_tokens:
    failures.append(
        f"死 token：{name} 已定义但零消费（CSS var() / TS var() / TS 字符串 / "
        f"index.html / mockup 均未引用）——删掉它，或给它一个真实使用点"
    )

# —— 8b) setProperty 写入的 token 必须有 CSS var() 消费者（v0.11.4）——
# 规则 8 的「消费面」把 TS 字符串字面量也算消费，所以
# `root.style.setProperty("--paragraph-indent", …)` 本身就让该 token 逃过死 token 检查。
# 设置面板的「段首缩进」开关因此是**空操作**（可切换、写 localStorage、重启后保持，而
# 正文排版毫无变化）而门禁全绿。判据：凡被 setProperty 写入的 token，必须在 CSS / HTML
# 里有 `var()` 消费者（只被 TS getPropertyValue 读不算——那是测试与兜底表，不是渲染）。
set_property_tokens: set[str] = set()
for path in ts_paths:
    set_property_tokens |= set(
        re.findall(
            r"setProperty\(\s*[\"'`](--[a-z0-9-]+)[\"'`]",
            path.read_text(encoding="utf-8"),
        )
    )
for name in sorted(set_property_tokens - css_var_consumed):
    failures.append(
        f"setProperty 写入的 {name} 无 CSS var() 消费者——对应的设置项是空操作"
        f"（用户在设置里打开它，界面毫无变化）"
    )

# —— 存量债清单腐化检测 ——
stale_legacy = sorted(set(LEGACY_ALLOW) - legacy_hits)
for key in stale_legacy:
    failures.append(
        f"LEGACY_ALLOW 条目已失效（清单腐化，必须删除该条）：{key[0]} {key[1]} "
        f"{key[2]}: {key[3]} —— 原原因：{LEGACY_ALLOW[key]}"
    )

# —— 6) 可交互控件热区 ≥ 24×24 ——
#
# 契约是「可交互**图标按钮** 24×24px」（docs/design/README.md 契约合规修正表），不是
# 「所有 cursor:pointer 元素」——行 / tab / 列表项的高度来自 --row-h 等父级约定，规则体
# 里本就没有显式宽高，静态判它们是误报。故只拦两类：
#   A. 显式声明了 width/height/min-* 且其中任一 < 24px（可静态判定，零误报）；
#   B. 上标类标记（line-height: 0 或 vertical-align: super）——高度必然塌到字号，
#      必须显式给命中区。
# 豁免三条：①伪元素外扩（SEL::after / ::before 带负 inset，既有手法：FileTree .caret、
# CM6 的 .cm-fn-marker / .cm-fn-end-num / .cm-crossref）；②`<Button size="icon">`
# 收编的 class（组件 .icon::after 保证居中 24×24，见 component_icon）；
# ③规则体里显式给了 ≥24×24。
# v0.6.0 S4 删掉了手维护的 ICON_BUTTON_SELECTORS：它原是**触发条件**（让「已知图标
# 按钮」也进检查），但 12 项现在全部已被上述三条覆盖，手维护清单会随调用点增删而腐化。
MIN_HIT = 24
SIZE_RE = re.compile(r"\b(min-width|min-height|width|height)\s*:\s*(\d+(?:\.\d+)?)px")
SUPERSCRIPT_RE = re.compile(r"line-height\s*:\s*0\b|vertical-align\s*:\s*super")
# v0.6.0 S4：图标按钮的命中区不再靠手维护清单，改由两条路保证——
#   1. `<Button size="icon">`（组件 .icon::after 居中 24×24；从**组件用法**推导，
#      见下方 component_icon）；
#   2. 伪元素负 inset 外扩（既有手法：.caret / .cm-fn-marker / .cm-fn-end-num /
#      .cm-crossref）。
# 原 ICON_BUTTON_SELECTORS 的 12 项现在**全部**已由这两条路覆盖，或显式 ≥24、
# 或根本不是 cursor:pointer（.dirtyDot 6×6 无 cursor）——手维护清单会随调用点
# 增删而腐化，故删除。CM6 装饰层的三个类不在组件层范围（architecture §3），它们
# 靠伪元素外扩，仍受本规则保护。
component_icon: dict[str, set[str]] = {}
for path in ts_paths:
    src = path.read_text(encoding="utf-8")
    if 'size="icon"' not in src:
        continue
    im = re.search(r'import styles from "\./(\w+)\.module\.css"', src)
    if not im:
        continue
    css_rel = (path.parent / f"{im.group(1)}.module.css").relative_to(root).as_posix()
    for m in re.finditer(r"<Button\b[^>]*\bsize=\"icon\"[^>]*>", src, re.S):
        cm = re.search(r"className=\{?\s*styles\.(\w+)", m.group(0))
        if cm:
            component_icon.setdefault(css_rel, set()).add(cm.group(1))


def has_size_guarantee(body: str) -> bool:
    sizes = {m.group(1): float(m.group(2)) for m in SIZE_RE.finditer(body)}
    if sizes.get("min-width", 0) >= MIN_HIT and sizes.get("min-height", 0) >= MIN_HIT:
        return True
    if sizes.get("width", 0) >= MIN_HIT and sizes.get("height", 0) >= MIN_HIT:
        return True
    return False


for path in css_paths:
    css = path.read_text(encoding="utf-8")
    rel = path.relative_to(root).as_posix()
    expanded = pseudo_expand.get(rel, set())
    for sel, body, line_no in pointer_selectors.get(rel, []):
        interactive_checked += 1
        base = sel.split(",")[0].strip()
        if any(base == e or base.startswith(e) for e in expanded):
            continue
        explicit_small = [
            f"{m.group(1)}={m.group(2)}px"
            for m in SIZE_RE.finditer(body)
            if float(m.group(2)) < MIN_HIT
        ]
        is_superscript = bool(SUPERSCRIPT_RE.search(body))
        # 组件收编的图标按钮：**豁免**（不是触发条件）——`<Button size="icon">` 的
        # .icon::after 保证居中 24×24 命中区，视觉盒子可以小于 24（14px 的 chipRemove）。
        base_cls = sel.split(",")[0].strip().lstrip(".")
        if base_cls in component_icon.get(rel, set()):
            continue
        if not (explicit_small or is_superscript):
            continue
        if has_size_guarantee(body):
            continue
        hotzone_hits += 1
        why = (
            f"显式声明了小于 {MIN_HIT}px 的尺寸（{', '.join(explicit_small)}）"
            if explicit_small
            else "上标类标记（line-height:0 / vertical-align:super）高度必然塌到字号"
        )
        report(
            rel,
            line_no,
            f"{sel} 是 cursor:pointer 且{why}，但未给 ≥{MIN_HIT}×{MIN_HIT} 命中区，"
            f"也无 ::after/::before 负 inset 外扩",
        )

# ── 9–12) v0.6.0 S5 硬编码收敛 ────────────────────────────────────────
# S5 把五类硬编码收口成 token（值与原字面量相同，像素中性）：--border（63 处
# `border*: 1px solid var(--hairline)`）、--selected-line（9 处 `inset 2px 0 0
# var(--accent)`）、--error-line（1 处 3px 错误线）、--control-h / --control-h-lg /
# --view-toolbar-h / --table-row-h（15 处控件高）、--lh-* 阶梯（19 处）、
# --fw-*（31 处）。规则只拦**已收口的那几种形态**，不做全量 px 拦截：
#   - 规则 9 只拦 `1px solid var(--hairline)`；`2px solid` / `1px dashed` /
#     --hairline 作 color·background·color-mix 的用法不在此列（那些用 --hairline
#     作**颜色**，那才是该 token 的本职）
#   - 规则 12 定向拦 {28,30,32,36}px，且只限 height / min-height / line-height——
#     `24px` 热区契约、`16px` caret、`14px` chipRemove、`7px`/`5px` Resizer 都是有意的
#     非 token 值
#   - 规则 11 豁免 `0`（SUPERSCRIPT_RE 靠 editor.css 的 `line-height: 0` 识别上标类
#     标记）与 `1`（图标 / 徽标居中）
BORDER_LITERAL_RE = re.compile(
    r"(?<![\w-])border(?:-(?:top|right|bottom|left))?\s*:\s*1px\s+solid\s+var\(\s*--hairline\s*\)"
)
BORDER_LITERAL_TS_RE = re.compile(
    r"(?<![\w-])(?:border|borderTop|borderRight|borderBottom|borderLeft)\s*:\s*\"1px solid var\(--hairline\)\""
)
FW_LITERAL_RE = re.compile(r"(?<![\w-])font-weight\s*:\s*\d+")
FW_LITERAL_TS_RE = re.compile(r"(?<![\w-])fontWeight\s*:\s*\"\d+\"")
LH_LITERAL_RE = re.compile(r"(?<![\w-])line-height\s*:\s*([0-9.]+)\s*;")
LH_LITERAL_TS_RE = re.compile(r"(?<![\w-])lineHeight\s*:\s*\"([0-9.]+)\"")
CTRL_H_RE = re.compile(r"(?<![\w-])(height|min-height|line-height)\s*:\s*(28|30|32|36)px\b")
CTRL_H_TS_RE = re.compile(r"(?<![\w-])(?:height|minHeight|lineHeight)\s*:\s*\"(?:28|30|32|36)px\"")
LH_EXEMPT = {"0", "1"}

converge_hits = 0
for path in css_paths:
    css = strip_comments(path.read_text(encoding="utf-8"))
    rel = path.relative_to(root).as_posix()
    for rx, label in (
        (BORDER_LITERAL_RE, "边框必须走 var(--hairline) / --border-control / --quote-bar（三者均为含线宽线型的简写 token）"),
        (FW_LITERAL_RE, "font-weight 必须走 var(--fw-*)"),
        (CTRL_H_RE, "控件高必须走 var(--control-h) / --control-h-lg / --table-row-h / --panel-tab-h"),
    ):
        for m in rx.finditer(css):
            converge_hits += 1
            report(rel, css[: m.start()].count("\n") + 1, f"{label}：{m.group(0).strip()}")
    for m in LH_LITERAL_RE.finditer(css):
        if m.group(1) in LH_EXEMPT:
            continue
        converge_hits += 1
        report(
            rel,
            css[: m.start()].count("\n") + 1,
            f"line-height 必须走 var(--lh-*)（豁免 0 / 1）：{m.group(0).strip()}",
        )
for path in ts_paths:
    src = path.read_text(encoding="utf-8")
    rel = path.relative_to(root).as_posix()
    for rx, label in (
        (BORDER_LITERAL_TS_RE, "边框必须走 var(--hairline) / --border-control / --quote-bar（三者均为含线宽线型的简写 token）"),
        (FW_LITERAL_TS_RE, "fontWeight 必须走 var(--fw-*)"),
        (CTRL_H_TS_RE, "控件高必须走 token"),
    ):
        for m in rx.finditer(src):
            converge_hits += 1
            report(rel, src[: m.start()].count("\n") + 1, f"{label}：{m.group(0).strip()}")
    for m in LH_LITERAL_TS_RE.finditer(src):
        if m.group(1) in LH_EXEMPT:
            continue
        converge_hits += 1
        report(
            rel,
            src[: m.start()].count("\n") + 1,
            f"lineHeight 必须走 var(--lh-*)（豁免 0 / 1）：{m.group(0).strip()}",
        )

# —— 13) 语法标记与注释的染色必须可区分（spec §3.5 v0.44）——
# `--text-marker` 必须是字面色值（派生值无法机械校验「可区分」），且与
# `--text-secondary` 的 WCAG 对比度 ≥ 1.5:1（浅 / 深双档）。
def block_of(selector_re: str) -> str:
    m = re.search(selector_re, tokens_css)
    if not m:
        return ""
    idx, depth = m.end(), 1
    while idx < len(tokens_css) and depth > 0:
        ch = tokens_css[idx]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        idx += 1
    return tokens_css[m.end() : idx - 1]


def token_value(block: str, name: str) -> str | None:
    m = re.search(rf"{re.escape(name)}\s*:\s*([^;]+);", block)
    return m.group(1).strip() if m else None


# ── 1c) 导出 SVG 的墨色 vs tokens.css 浅色 --ink（v0.10.2）──────────────
# 导出恒为浅色纸面，不能读运行时 token（深色下会得到暖白字）；此前是 #2b2c2e，
# 与浅色 --ink（#1b1a18）漂移且无任何对拍。
export_src = root / "src/ipc/exportAssets.ts"
if export_src.exists():
    exp = re.search(r'EXPORT_INK\s*=\s*"([^"]+)"', export_src.read_text(encoding="utf-8"))
    ink = token_value(light_block, "--ink")
    if not exp:
        failures.append("exportAssets.ts 找不到 EXPORT_INK 常量（规则 1c）")
    elif ink is not None and norm(exp.group(1)).lower() != norm(ink).lower():
        failures.append(
            f"导出 SVG 墨色 EXPORT_INK={exp.group(1)!r} 与浅色 --ink={ink!r} 不一致"
            f"（规则 1c）——导出恒为浅色纸面，必须用浅色 --ink"
        )

def parse_hex(value: str) -> tuple[float, float, float] | None:
    m = re.fullmatch(r"#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})", value)
    if not m:
        return None
    h = m.group(1)
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    return tuple(int(h[i : i + 2], 16) / 255 for i in (0, 2, 4))


def luminance(rgb: tuple[float, float, float]) -> float:
    def ch(c: float) -> float:
        return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4

    r, g, b = (ch(c) for c in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a: tuple[float, float, float], b: tuple[float, float, float]) -> float:
    la, lb = luminance(a), luminance(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


MARKER_MIN_CONTRAST = 1.5
marker_contrast: dict[str, float] = {}
for label, sel in (
    ("浅色", r':root\s*,\s*\[data-theme="light"\]\s*\{'),
    ("深色", r'\[data-theme="dark"\]\s*\{'),
):
    block = block_of(sel)
    if not block:
        failures.append(f"tokens.css 找不到{label}块（规则 13 无法校验 --text-marker）")
        continue
    marker = token_value(block, "--text-marker")
    secondary = token_value(block, "--text-secondary")
    if marker is None or secondary is None:
        failures.append(
            f"tokens.css {label}块缺少 --text-marker 或 --text-secondary（规则 13）"
        )
        continue
    m_rgb = parse_hex(marker)
    s_rgb = parse_hex(secondary)
    if m_rgb is None:
        failures.append(
            f"--text-marker 必须是字面色值（#rgb / #rrggbb），{label}档当前为 {marker!r}"
            f"——派生值（color-mix / var）无法机械校验「与注释可区分」"
        )
        continue
    if s_rgb is None:
        failures.append(f"--text-secondary 必须是字面色值，{label}档当前为 {secondary!r}")
        continue
    ratio = contrast(m_rgb, s_rgb)
    marker_contrast[label] = ratio
    if ratio < MARKER_MIN_CONTRAST:
        failures.append(
            f"--text-marker 与 --text-secondary 的对比度 {ratio:.2f}:1 < "
            f"{MARKER_MIN_CONTRAST}:1（{label}档）——spec §3.5 要求标记与注释的染色可区分"
        )

# ── 14–18) 感知质量（v0.9.0 / ADR-0030）────────────────────────────────────
# 此前 13 条规则全是**一致性**判据（不许写死 px、不许引用未定义 token、不许死 token…），
# 没有一条管「看不看得见」。结果是：门禁 28 步全绿，而相邻面只差 1.06:1、hover 1.06:1
# （等于没有反馈）、字号 116 处挤在 11/12px、状态色全是朱砂派生。下列五条把
# roadmap §1.1 的「S4 纯外观」中可机械判定的部分提到与 S2 同级。


def parse_rgb(value: str) -> tuple[tuple[float, float, float], float] | None:
    """`#rgb` / `#rrggbb` / `rgb()` / `rgba()` / `transparent` → (rgb 0-1, alpha)。"""
    v = value.strip()
    if v == "transparent":
        return (0.0, 0.0, 0.0), 0.0
    m = re.fullmatch(r"#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})", v)
    if m:
        h = m.group(1)
        if len(h) == 3:
            h = "".join(c * 2 for c in h)
        return tuple(int(h[i : i + 2], 16) / 255 for i in (0, 2, 4)), 1.0
    m = re.fullmatch(r"rgba?\(\s*([^)]+)\)", v)
    if m:
        parts = [x.strip() for x in m.group(1).split(",")]
        if len(parts) not in (3, 4):
            return None
        try:
            rgb = tuple(float(x) / 255 for x in parts[:3])
            alpha = float(parts[3]) if len(parts) == 4 else 1.0
        except ValueError:
            return None
        return rgb, alpha
    return None


def resolve_color(value: str, block: str, depth: int = 0):
    """token 值 → (rgb, alpha)；支持 `var()` 与 `color-mix(in srgb, A p%, B)`。

    规则 13 的 `parse_hex` 只认字面色值（那是它**故意**的严格），而状态 token 全是派生值，
    所以这里另写一个能解析派生的版本——否则新规则会把 `--hover` 这类 token 误判为非法。

    v0.12.20（规则 26 焦点环对比度）：`color-mix` 按 CSS Color 5 在**预乘 alpha** 空间
    插值后再反预乘——`color-mix(in srgb, var(--ink) 60%, transparent)` 的结果是
    「--ink 的 60% 不透明度」，而不是「60% 墨 + 40% 透明黑」。旧实现把 transparent
    当 (0,0,0,0) 做非预乘混合，会把焦点环的 alpha 颜色算成已预乘的暗色、进而高估
    对比度；修正后 `--focus-outline` 叠 paper / shell 的比值才与浏览器一致。
    """
    if depth > 4:
        return None
    v = value.strip()
    m = re.fullmatch(r"var\(\s*(--[a-z0-9-]+)\s*\)", v)
    if m:
        inner = token_value(block, m.group(1))
        return resolve_color(inner, block, depth + 1) if inner else None
    m = re.fullmatch(
        r"color-mix\(\s*in\s+srgb\s*,\s*(.+?)\s+([\d.]+)%\s*,\s*(.+?)\s*\)", v
    )
    if m:
        a = resolve_color(m.group(1), block, depth + 1)
        b = resolve_color(m.group(3), block, depth + 1)
        if a is None or b is None:
            return None
        pct = float(m.group(2)) / 100
        q = 1 - pct
        alpha = pct * a[1] + q * b[1]
        if alpha == 0:
            return (0.0, 0.0, 0.0), 0.0
        rgb = tuple(
            (pct * a[1] * a[0][i] + q * b[1] * b[0][i]) / alpha for i in range(3)
        )
        return rgb, alpha
    return parse_rgb(v)


def over(fg, bg):
    """把带 alpha 的前景合成到不透明背景上。"""
    a = fg[1]
    return tuple(a * fg[0][i] + (1 - a) * bg[i] for i in range(3))


THEME_BLOCKS = (
    ("浅色", r':root\s*,\s*\[data-theme="light"\]\s*\{'),
    ("深色", r'\[data-theme="dark"\]\s*\{'),
)

# —— 14) 相邻面对比度（v0.11.0 / ADR-0036 分层阈值）——
# 三层：纸（paper）、石（shell）、选中/浮层（raised）。外层（paper↔shell）≥1.2:1；
# 内层（paper↔raised、raised↔shell）≥1.1:1——内层是「同族面」的可分辨性，放宽到 1.1。
SURFACE_MIN_CONTRAST = 1.2
SURFACE_INNER_CONTRAST = 1.1
SURFACE_PAIRS = (
    ("--paper", "--shell", SURFACE_MIN_CONTRAST),
    ("--raised", "--shell", SURFACE_INNER_CONTRAST),
    ("--paper", "--raised", SURFACE_INNER_CONTRAST),
)
surface_contrast: dict[str, float] = {}
for label, sel in THEME_BLOCKS:
    block = block_of(sel)
    if not block:
        failures.append(f"tokens.css 找不到{label}块（规则 14 无法校验面差）")
        continue
    for a_name, b_name, threshold in SURFACE_PAIRS:
        a_raw = token_value(block, a_name)
        b_raw = token_value(block, b_name)
        if a_raw is None or b_raw is None:
            failures.append(f"tokens.css {label}块缺少 {a_name} 或 {b_name}（规则 14）")
            continue
        a = resolve_color(a_raw, block)
        b = resolve_color(b_raw, block)
        if a is None or b is None:
            failures.append(
                f"tokens.css {label}块 {a_name}/{b_name} 的值无法解析为颜色（规则 14）：{a_raw!r} / {b_raw!r}"
            )
            continue
        ratio = contrast(a[0], b[0])
        surface_contrast[f"{label} {a_name}↔{b_name}"] = ratio
        if ratio < threshold:
            failures.append(
                f"相邻面 {a_name} ↔ {b_name} 对比度 {ratio:.2f}:1 < {threshold}:1"
                f"（{label}档）——低于 {threshold}:1 时肉眼不可分辨（spec §3.5「结构」/ ADR-0036）"
            )

# —— 15) hover 态可见度 ≥ 1.15:1（v0.11.0 / ADR-0036 双底面）——
# hover 是「这里可点」的唯一信号。v0.11.0 起 hover 由「提亮」改「压暗」（叠壳与叠纸
# 都要可辨），故判据从「叠 shell」扩为「叠 shell 与叠 paper 都 ≥1.15:1」。
HOVER_MIN_CONTRAST = 1.15
hover_contrast: dict[str, float] = {}
for label, sel in THEME_BLOCKS:
    block = block_of(sel)
    if not block:
        continue
    hover_raw = token_value(block, "--hover")
    shell_raw = token_value(block, "--shell")
    paper_raw = token_value(block, "--paper")
    if hover_raw is None or shell_raw is None or paper_raw is None:
        failures.append(f"tokens.css {label}块缺少 --hover / --shell / --paper（规则 15）")
        continue
    hover = resolve_color(hover_raw, block)
    shell = resolve_color(shell_raw, block)
    paper = resolve_color(paper_raw, block)
    if hover is None or shell is None or paper is None:
        failures.append(f"tokens.css {label}块 --hover 无法解析为颜色（规则 15）：{hover_raw!r}")
        continue
    for bg_name, bg in (("--shell", shell), ("--paper", paper)):
        ratio = contrast(over(hover, bg[0]), bg[0])
        hover_contrast[f"{label} {bg_name}"] = ratio
        if ratio < HOVER_MIN_CONTRAST:
            failures.append(
                f"--hover 叠在 {bg_name} 上的可见度 {ratio:.2f}:1 < {HOVER_MIN_CONTRAST}:1"
                f"（{label}档）——等于没有 hover 反馈（spec §3.5「色」/ ADR-0036）"
            )

# —— 17) 字号 token ≥ 12px ——
# 此前 116 处字号集中在 11/12px（`--fs-2xs` 10px / `--fs-xs` 11px），全应用没有「大的东西」。
for m in re.finditer(r"(--fs-[a-z0-9-]+)\s*:\s*([\d.]+)px", tokens_css):
    if float(m.group(2)) < 12:
        failures.append(
            f"{m.group(1)} = {m.group(2)}px < 12px（规则 17）——"
            f"11px 及以下只够徽标，读起来是「看不清」而不是「克制」（spec §3.5「界面字号」）"
        )

# —— 18) 状态 token 不得派生自 --accent ——
# v0.8.1 的 `--state-hover` / `--state-cursor` / `--state-selected` / `--state-active` /
# `--state-active-line` 全是朱砂的 4%–16% 派生：暖米底上的脏粉色，且让朱砂铺满全屏。
STATE_TOKENS = (
    "--hover", "--press", "--selection", "--cursor-ring",
    "--state-hover", "--state-cursor", "--state-selected", "--state-active",
    "--state-active-line", "--selected-line", "--focus-color",
)
for label, sel in THEME_BLOCKS:
    block = block_of(sel)
    if not block:
        continue
    for name in STATE_TOKENS:
        raw = token_value(block, name)
        if raw is None:
            continue
        if "--accent" in raw:
            failures.append(
                f"{name} 派生自 --accent（{label}档，当前 {raw!r}）——"
                f"状态与选中一律由面表达，不得派生自品牌强调色（规则 18 / spec §3.5「色」）"
            )

# —— 16) 外壳 1px 结构线只允许出现在区域线白名单上（v0.47 / ADR-0033）——
# v0.46 的判据是「外壳层不得用 `var(--line)` 画结构线」，有三个漏洞：
#   ① 正则 `var\(\s*--line\b` 不匹配 `var(--hairline)`——而规则 19 的报错文案恰恰推荐用它；
#   ② `background: var(--line)` 画的 1–2px 块不在 BORDER_PROPS 里（现存 5 处全是控件轨道）；
#   ③ 字面色值的 1px 边框完全不受约束（实测全仓零命中，新增拦截不会误伤既有代码）。
# v0.47：区域线白名单 = **面差为 0 的相邻区域边界**（spec §3.5「结构」）；白名单之外一律拦。
#
# 具名豁免仍是**选择器级**：数据表格、代码块、chips、空列落区（功能性虚线）。
CHROME_LINE_OK = re.compile(
    r"(?:\.cm-table|\bth\b|\btd\b|\.headerCell|\.row\b|\bpre\b"
    r"|\.querySource|\.failDetail|\.chip|\.emptyColumn|dashed"
    # Windows 自绘标题栏的**窗口边缘**（spec §3.5「界面尺度」）：应用外轮廓，不是外壳内部结构。
    # 只认 `.app[data-platform=…]`——v0.46 写的是裸 `data-platform="windows"`，会顺带放行
    # `.bar[data-platform="windows"]`（顶栏），那是外壳内部。
    r"|\.app\[data-platform=\"windows\"\])"
)
# 区域线白名单（**文件 + 选择器**）：`.bar` 在顶栏与状态栏同名、`.panel` 在右栏与设置对话框
# 同名，纯选择器白名单会误放行；逐条对应 spec §3.5「结构」v0.47 的五个位置。
REGION_LINES = {
    "src/shell/TopBar.module.css": (".bar",),
    "src/shell/StatusBar.module.css": (".bar",),
    "src/App.module.css": (".sidebar",),
    "src/shell/BacklinksPanel.module.css": (".panel",),
    "src/shell/FileTree.module.css": (".dbSection",),
}
# `background` 画的 1–2px 块：只有非结构性用途放行（控件轨道 / 菜单内分隔 / 树父子引导竖线）。
BG_LINE_OK = re.compile(
    r"(?:\.menuSep|\.kids::before|\.guideLine|\.guideTail|\.indexTrack|\.progressTrack"
    r"|::-webkit-slider-runnable-track|::-moz-range-track)"
)
LINE_TOKEN_RE = re.compile(r"var\(\s*--(?:line|hairline)\b")
LITERAL_LINE_RE = re.compile(
    r"(?<![\w.-])\d*\.?\d+px\s+(?:solid|dashed|dotted|double)\s+"
    r"(?:#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\()"
)
# 区域线只能是 `--hairline`；`0` / `none` 是「不画线」的复位，天然允许。
REGION_VALUE_RE = re.compile(r"^(?:var\(\s*--hairline\s*\)|0|none)$")


def first_compound(sel: str) -> str:
    """选择器的第一个复合选择器，去掉伪类 / 属性 / 后代（`.bar[data-platform="x"]` → `.bar`）。"""
    head = sel.split(",")[0].strip().split()
    if not head:
        return ""
    out = head[0]
    for sep in (":", "["):
        out = out.split(sep)[0]
    return out


# v0.10.1（debt B34）：原判据只认 5 个简写属性，拆成 `border-*-color` /
# `border-*-style` 的写法完全打不到——`BacklinksPanel` 的 `.tab[aria-selected]` 正是
# 这样绕过了 v0.10.0 刚立的区域线白名单（基线 `.tab` 提供 2px 透明下边线，
# 这里只改颜色，于是画出一条 2px 墨色结构线）。
BORDER_PROPS = (
    "border", "border-top", "border-right", "border-bottom", "border-left",
    "border-width", "border-color", "border-style",
    "border-top-width", "border-right-width", "border-bottom-width", "border-left-width",
    "border-top-color", "border-right-color", "border-bottom-color", "border-left-color",
    "border-top-style", "border-right-style", "border-bottom-style", "border-left-style",
)
chrome_line_hits = 0
for path in css_paths:
    rel = path.relative_to(root).as_posix()
    if rel.startswith("src/editor/"):
        continue  # 文档层：发丝线是排版的一部分
    css_nc = strip_comments(path.read_text(encoding="utf-8"))
    region_sels = REGION_LINES.get(rel, ())
    for m in RULE_RE.finditer(css_nc):
        sel = norm(m.group(1))
        region = first_compound(sel) in region_sels
        chrome_ok = bool(CHROME_LINE_OK.search(sel))
        for dm in DECL_RE.finditer(m.group(2)):
            prop = dm.group(1).strip()
            value = dm.group(2).strip()
            decl_line = css_nc[: m.start(2) + dm.start()].count("\n") + 1
            if prop in BORDER_PROPS:
                if region:
                    if not REGION_VALUE_RE.match(value):
                        chrome_line_hits += 1
                        report(
                            rel,
                            decl_line,
                            f"{sel} 的区域线必须写 var(--hairline)（规则 16 / spec §3.5「结构」v0.47），当前 {value}",
                        )
                    continue
                if chrome_ok:
                    continue
                if LINE_TOKEN_RE.search(value):
                    chrome_line_hits += 1
                    report(
                        rel,
                        decl_line,
                        f"{sel} 用 --line / --hairline 画外壳结构线——外壳 1px 结构线只允许出现在区域线白名单"
                        f"（TopBar/StatusBar 的 .bar、App 的 .sidebar、BacklinksPanel 的 .panel、"
                        f"FileTree 的 .dbSection）上（规则 16 / spec §3.5「结构」v0.47）",
                    )
                elif LITERAL_LINE_RE.search(value):
                    chrome_line_hits += 1
                    report(
                        rel,
                        decl_line,
                        f"{sel} 用字面色值画 1px 边框——外壳结构线一律走 var(--hairline) 且只允许在区域线白名单上"
                        f"（规则 16 / spec §3.5「结构」v0.47）",
                    )
            elif prop == "background" and re.search(r"var\(\s*--(?:line|hairline)\b", value):
                if not (BG_LINE_OK.search(sel) or chrome_ok):
                    chrome_line_hits += 1
                    report(
                        rel,
                        decl_line,
                        f"{sel} 用 background: var(--line) 画块——只有控件轨道 / 菜单内分隔 / 树父子引导竖线"
                        f"（.menuSep / .kids::before / .indexTrack / .progressTrack / 滑杆轨道）放行"
                        f"（规则 16 / spec §3.5「结构」v0.47）",
                    )

# —— 16b) border-*-color / border-*-style 与 box-shadow 画的结构线（v0.10.1 补盲区）——
# `border: 2px solid transparent` + 另一条规则只改 `border-bottom-color` 的画法，
# 在规则 16 原判据下完全不可见（见 BORDER_PROPS 注释）。这里按「值」判语义：
#   - color 非 transparent / currentColor 且选择器不在白名单 → 结构线（阻断）
#   - style 非 none / 非 dashed（dashed 是错误标记语义）→ 结构线（阻断）
#   - box-shadow 画 `inset 0 ±1-2px 0` 的 1px 线（非文档层、非白名单）→ 阻断
# 待修清单：v0.10.2 S3 修掉实现后**必须删除**对应条目（腐化检测会拦住忘删）。
PENDING_FIX: dict[tuple[str, str, str], str] = {
    # v0.10.1 的 19 条待修条目已由 v0.10.2 S3 全部收口（18 处纸面 token + 右栏 tab 结构线），
    # 此处保持为空。新增条目必须写明「哪一步修掉、什么时候删除」。
}
pending_fix_hits: set[tuple[str, str, str]] = set()
TRANSPARENT_OK = re.compile(r"^(?:transparent|currentColor|inherit|unset|initial)$")
BOX_LINE_RE = re.compile(r"inset\s+0\s+-?[12]px\s+0")


def note_pending(key: tuple[str, str, str]) -> bool:
    """命中待修清单则记账并放行；未登记返回 False。"""
    if key in PENDING_FIX:
        pending_fix_hits.add(key)
        return True
    return False


# 判据精化（v0.10.1）：`border-*-color` / `border-*-style` 只有落在**基线线宽 ≥2px**
# 的元素上才是「结构线」；1px 控件边框换色（按钮 hover、chip 选中、卡片 hover）是
# 正常控件语言，不属于结构线。基线线宽从同文件的同基线选择器（去掉伪类/属性）读。
def base_border_px(css_nc: str, base: str) -> int:
    """同文件内基线选择器的最大边框线宽（px）；无边框声明返回 0。"""
    best = 0
    for m in RULE_RE.finditer(css_nc):
        sel = norm(m.group(1))
        if first_compound(sel) != base:
            continue
        for dm in DECL_RE.finditer(m.group(2)):
            prop = dm.group(1).strip()
            val = dm.group(2).strip()
            if prop in ("border", "border-width", "border-top", "border-right",
                        "border-bottom", "border-left", "border-top-width",
                        "border-right-width", "border-bottom-width", "border-left-width"):
                pm = re.search(r"(?<![\w.-])(\d+(?:\.\d+)?)px", val)
                if pm:
                    best = max(best, int(float(pm.group(1))))
    return best


chrome_extra_hits = 0
for path in css_paths:
    rel = path.relative_to(root).as_posix()
    if rel.startswith("src/editor/"):
        continue
    css_nc = strip_comments(path.read_text(encoding="utf-8"))
    region_sels = REGION_LINES.get(rel, ())
    for m in RULE_RE.finditer(css_nc):
        sel = norm(m.group(1))
        base = first_compound(sel)
        if base in region_sels or CHROME_LINE_OK.search(sel):
            continue
        base_px = base_border_px(css_nc, base)
        # 状态选择器 = 动态指示（tab 激活线、当前项、拖放目标、错误行），不是静态结构线。
        state_sel = re.search(
            r"\[(?:aria-selected|aria-current|aria-pressed|data-current|data-active|"
            r"data-over|data-dragging|data-error|data-open|data-collapsed|data-selected)",
            sel,
        )
        if state_sel:
            continue
        for dm in DECL_RE.finditer(m.group(2)):
            prop = dm.group(1).strip()
            value = dm.group(2).strip()
            decl_line = css_nc[: m.start(2) + dm.start()].count("\n") + 1
            if prop in ("border-color", "border-style") or (
                (prop.endswith("-color") or prop.endswith("-style")) and prop.startswith("border-")
            ):
                # 1px 基线 = 控件边界，不按结构线判（规则 19 已保证它是显式简写）。
                if base_px < 2:
                    continue
                if prop.endswith("-color"):
                    if TRANSPARENT_OK.match(norm(value)):
                        continue
                    if note_pending((rel, sel, prop)):
                        continue
                    chrome_extra_hits += 1
                    report(rel, decl_line, f"{sel} 只改 {prop} 在有 {base_px}px 基线边框的元素上画出一条结构线（{value}）——外壳结构线只允许区域线白名单（规则 16b / spec §3.5「结构」v0.47）")
                else:
                    if norm(value) in ("none", "dashed", "dotted", "hidden"):
                        continue
                    if note_pending((rel, sel, prop)):
                        continue
                    chrome_extra_hits += 1
                    report(rel, decl_line, f"{sel} 的 {prop}: {value} 会画出结构线——外壳结构线只允许区域线白名单（规则 16b / spec §3.5「结构」v0.47）")
            # `box-shadow: inset 0 -1px 0` 经评估**不纳入**结构线判据：它同时用于
            # 控件斜面、表格行 hover 下划线（ViewPane `.row td:hover`）与焦点/光标环，
            # 单纯按值判会把控件语言全部误报；结构性 box-shadow 已在规则 16 的
            # `background` / `border*` 侧被覆盖。见 docs/debt.md B34。

# ── 选中态选择器的单一识别口径（v0.12.20 B7c：规则 22 / 23 共用）──────────────
# 规则 23 的旧版另立了一份 `SELECTED_MARKERS`（只认 3 个标记），规则 22 的
# `RAISED_OK` 又逐条列了 6 个选中态——两份清单互不引用，结果 `.selected` /
# `[aria-selected]` / `[data-active]` / `.selectedFolder` / `.selectedDoc` 等真实
# 选中态全部漏检。现在选中态只有这一份定义（属性与类名都按 marker 识别，不逐条枚举）：
#   - 属性选择器：[data-current] / [aria-current] / [aria-selected] / [data-active] /
#     [data-selected]（带值或裸属性均可）；
#   - 类名：`selected` 开头（`.selected` / `.selectedDoc` / `.selectedFolder`）、
#     `(^|[-_])selected`（`.is-selected` / `.foo_selected`）与 `.dbItemSelected`。
# 只认**主体复合选择器**（selector_subject）：`.tabShell[data-active="true"]::after`
# 是伪元素指示线、`.selectedFolder > svg` 是图标、`.selectedDoc:hover .rowAction` 是
# 行内按钮——它们不是「选中项」本身，不算选中态规则 R（否则会要求 `::after:hover`
# 重申底色，纯属误报）。
SELECTED_STATE_ATTRS = (
    "data-current",
    "aria-current",
    "aria-selected",
    "data-active",
    "data-selected",
)
SELECTED_STATE_ATTR_RE = re.compile(
    r"\[(?:" + "|".join(SELECTED_STATE_ATTRS) + r")(?:[~|^$*]?=[^\]]*)?\]"
)
SELECTED_STATE_RE = re.compile(
    r"\[(?:" + "|".join(SELECTED_STATE_ATTRS) + r")(?:[~|^$*]?=[^\]]*)?\]"
    r"|\.(?:selected[A-Za-z0-9_-]*|[A-Za-z0-9_-]*[-_]selected[A-Za-z0-9_-]*"
    r"|dbItemSelected[A-Za-z0-9_-]*)"
)
# 悬停 / 焦点这类交互态伪类：带它们的选择器是 hover 规则（H），不是静止的选中态 R。
INTERACTION_PSEUDO_RE = re.compile(
    r":(?:hover|focus-visible|focus|active|focus-within)(?:\([^)]*\))?"
)
# 伪元素（`::after` 指示线等）：主体是生成盒，不是被选中的元素，不参与规则 23。
PSEUDO_ELEMENT_RE = re.compile(r"::[A-Za-z-]+|:(?:before|after|first-line|first-letter)\b")


def selector_subject(sel: str) -> str:
    """取选择器最后一个 compound（主体），跳过属性值 / :not(...) 内的空格与组合符。"""
    depth = 0
    quote = ""
    start = 0
    i = 0
    n = len(sel)
    while i < n:
        ch = sel[i]
        if quote:
            if ch == "\\":
                i += 2
                continue
            if ch == quote:
                quote = ""
        elif ch in "\"'":
            quote = ch
        elif ch in "[(":
            depth += 1
        elif ch in "])":
            depth = max(0, depth - 1)
        elif depth == 0 and (ch.isspace() or ch in ">+~"):
            j = i
            while j < n and (sel[j].isspace() or sel[j] in ">+~"):
                j += 1
            start = j
            i = j - 1
        i += 1
    return sel[start:].strip()


def is_selected_selector(sel: str) -> bool:
    """规则 22 / 23 共用的选中态识别：主体 compound 含选中 marker。"""
    return bool(SELECTED_STATE_RE.search(selector_subject(sel)))


# CodeMirror 内部类（`cm-` 前缀）是编辑器库的呈现类，不是应用的「选中项 = --raised 面」
# 语言：`.cm-searchMatch-selected` 的朱砂底反白属于 spec §3.5「搜索命中属可跳转的引用」
# 条款，给它加 `:hover` 反馈既无意义、也会改动编辑器像素（v0.12.20 B7c 明确豁免）。
# 豁免只按**主体 compound 里的类名前缀 `cm-`** 判定，不按文件路径——`src/editor/editor.css`
# 里也有应用自己的类（如 `.cm-ink-code`），不能整文件豁免。
CM_INTERNAL_CLASS_RE = re.compile(r"\.cm-[A-Za-z0-9_]+")


def is_resting_selected_rule(sel: str) -> bool:
    """规则 23 的 R：静止态选中选择器（主体含 marker、非伪元素、无 hover/focus 态）。"""
    if PSEUDO_ELEMENT_RE.search(sel):
        return False
    if INTERACTION_PSEUDO_RE.search(sel):
        return False
    if CM_INTERNAL_CLASS_RE.search(selector_subject(sel)):
        return False
    return is_selected_selector(sel)


def _selected_class_base(token: str) -> str | None:
    """把含 selected 的类名还原成通用类名（`.selectedFolder`→`folder`、
    `.dbItemSelected`→`dbItem`）；`.selected` 本身没有可还原的 base，返回 None。"""
    if token == "selected":
        return None
    m = re.match(r"^selected([A-Za-z0-9_-]+)$", token)
    if m:
        rest = m.group(1)
        return rest[0].lower() + rest[1:]
    m = re.match(r"^(.+?)(?:[-_])selected([A-Za-z0-9_-]*)$", token)
    if m:
        return m.group(1) + (m.group(2) or "")
    m = re.match(r"^(.+?)Selected$", token)
    if m:
        return m.group(1)
    return None


def selected_base(sel: str) -> str | None:
    """选中态的「通用 base」选择器（判据 3 用来找同 base 的通用 :hover）。

    `.item[data-current="true"]` → `.item`；`.selectedFolder` → `.folder`；
    `.selectedDoc` → `.doc`；`.dbItemSelected` → `.dbItem`；`.selected` → None
    （`.selected` 没有可对应的通用类，不把 `.item:hover` 冒充成它的 base）。
    """
    b = norm(SELECTED_STATE_ATTR_RE.sub("", sel))
    removed = bool(SELECTED_STATE_ATTR_RE.search(sel))

    def repl(m: re.Match) -> str:
        nonlocal removed
        token = m.group(1)
        base = _selected_class_base(token)
        if base is None:
            if token == "selected":
                removed = True
                return ""
            return m.group(0)
        removed = True
        return "." + base

    b = norm(re.sub(r"\.([A-Za-z_][A-Za-z0-9_-]*)", repl, b))
    if removed and b and b != ".":
        return b
    return None


# H 的 `:hover` 可插在 R 的选择器任意位置，也可与 `:focus-visible` 等状态伪类并列。
# 但去掉这些状态伪类后必须**逐字等于 R 的选择器本身**——不再接受「base + :hover」
# （否则 `.folder:hover` 这类通用规则会被当成 `.selectedFolder` 的合规实现，假通过）。
HOVER_STATE_RE = re.compile(r":(?:hover|focus-visible|focus|active)(?:\([^)]*\))?")


def css_value(value: str) -> str:
    """归一化 CSS 值：折叠空白、去 `!important`（值比较 / `none` 判断用）。"""
    return norm(re.sub(r"\s*!important\s*$", "", value.strip(), flags=re.I))


def hover_base(hs: str) -> str:
    """去掉 `:hover` 与并列状态伪类后的选择器（判据 3 找同 base 的通用 :hover 用）。"""
    return norm(HOVER_STATE_RE.sub("", hs))


def hover_selector_matches_r(hs: str, rsel: str) -> bool:
    """H 的选择器是否为「R 的选择器 + :hover」（可与 :focus-visible 并列）？"""
    if ":hover" not in hs:
        return False
    return norm(HOVER_STATE_RE.sub("", hs)) == norm(rsel)


# —— 22) --raised / --hover 只允许出现在外壳层（v0.10.1 新增，ADR-0034）——
# spec §3.5「选中语言」：`--raised` 与 `--paper` 同值，在 `--paper` 底上 `--raised`
# 是空操作，此时选中改用 `--shell`（与「外壳上提亮到 --raised」互为镜像）。
# 浅色下 `--raised` == `--paper` == #fefdfb——纸面上任何 `--raised` 都是 1.00:1 的
# 空操作；`--hover`（白 65% 叠壳）在纸面上是 1.01:1。规则 14/15 只判外壳那一层，
# 于是这 18 处缺陷（含编辑器文本选区不可见）活过了 v0.9.0–v0.10.0。
# v0.12.20 B7c：`--raised` 的合法**选中态**不再在这里逐条列举——选中态选择器一律由
# 与规则 23 共用的 SELECTED_STATE_RE 识别，只有壳面文件（底面是 --shell，选中面本来
# 就是 --raised）上的选中态可以用 --raised。非选中态的例外（EditorRail 的 .rail 是
# 编辑区右缘悬浮按钮列的 --raised 面）仍逐条列出。
# 这样规则 22 与规则 23 不会再各维护一份选中态清单而互相漏检。
RAISED_OK = {
    # v0.11.19（ADR-0038）：编辑区右缘悬浮按钮列的 --raised 面（纸面上 1.12:1）
    ("src/shell/EditorRail.module.css", ".rail"),
}
RAISED_SELECTED_OK_FILES = {
    "src/shell/TopBar.module.css",
    "src/shell/StatusBar.module.css",
    "src/shell/FileTree.module.css",
    "src/shell/BacklinksPanel.module.css",
    "src/shell/SettingsPanel.module.css",
}
# v0.11.0（ADR-0036）：hover 由「提亮」改「压暗」后，纸面 hover 合法——
# `rgba(0,0,0,0.06)` 叠纸 = 1.15:1（可见），叠壳 = 1.17:1（可见）。
# 白名单按底面分两组：壳面 hover（提亮语言遗留）与纸面 hover（压暗语言）。
HOVER_SHELL_OK = {
    ("src/shell/TopBar.module.css", ".iconButton:hover:not(:disabled)"),
    ("src/shell/TopBar.module.css", ".iconButton:focus-visible"),
    ("src/shell/TopBar.module.css", ".close:hover"),
    ("src/shell/TopBar.module.css", ".close:focus-visible"),
    ("src/shell/TopBar.module.css", ".captionButton:hover:not(:disabled)"),
    ("src/shell/TopBar.module.css", ".captionButton:focus-visible"),
    ("src/shell/StatusBar.module.css", ".gear:hover"),
    ("src/shell/StatusBar.module.css", ".gear:focus-visible"),
    ("src/shell/FileTree.module.css", ".toolButton:hover"),
    ("src/shell/FileTree.module.css", ".toolButton:focus-visible"),
    ("src/shell/FileTree.module.css", ".focusBack:hover"),
    ("src/shell/FileTree.module.css", ".folder:hover"),
    ("src/shell/FileTree.module.css", ".doc:hover"),
    ("src/shell/FileTree.module.css", ".rowAction:hover"),
    ("src/shell/FileTree.module.css", ".dbItem:hover"),
    ("src/shell/FileTree.module.css", ".dbItem:focus-visible"),
    ("src/shell/FileTree.module.css", ".dbCreate:hover:not(:disabled)"),
    ("src/shell/FileTree.module.css", ".treeScroll:focus-within .cursorFolder"),
    ("src/shell/FileTree.module.css", ".treeScroll:focus-within .cursorDoc"),
    ("src/shell/BacklinksPanel.module.css", ".tab:hover"),
    ("src/shell/BacklinksPanel.module.css", ".item:hover"),
    ("src/shell/BacklinksPanel.module.css", ".item:focus-visible"),
    ("src/shell/BacklinksPanel.module.css", ".outlineItem:hover"),
    ("src/shell/BacklinksPanel.module.css", ".outlineItem:focus-visible"),
    ("src/shell/SettingsPanel.module.css", ".navItem:hover"),
    ("src/shell/PropertiesPanel.module.css", ".delete:hover"),
}
# 纸面 hover（v0.11.0 压暗极性下合法）
HOVER_PAPER_OK = {
    ("src/shell/CommandPalette.module.css", ".item:hover"),
    # v0.11.19（ADR-0038）：QuickOpen / SearchPanel 的结果行合并为 UnifiedSearch 的两区结果行
    ("src/shell/UnifiedSearch.module.css", ".item:hover"),
    # v0.11.19（ADR-0038）：侧栏统一搜索入口（纸面假输入框），压暗 hover 合法
    ("src/shell/FileTree.module.css", ".searchTrigger:hover"),
    ("src/shell/PropertiesPanel.module.css", ".addItem:hover"),
    ("src/shell/ExportDialog.module.css", ".formatChip:hover"),
    ("src/shell/ViewPane.module.css", ".sourceButton:hover"),
    ("src/shell/ViewPane.module.css", ".row:hover td"),
    ("src/shell/BoardPane.module.css", ".card:hover"),
    ("src/shell/BoardPane.module.css", ".card:focus-visible"),
    ("src/shell/CellEditor.module.css", ".chip:hover"),
    ("src/shell/CellEditor.module.css", ".chip:focus-visible"),
    ("src/shell/components/Button.module.css", ".ghost:hover:not(:disabled)"),
    ("src/shell/components/Button.module.css", ".secondary:hover:not(:disabled)"),
    # v0.11.19（ADR-0038）：rail 按钮悬浮在编辑区（纸面），压暗 hover 合法
    ("src/shell/EditorRail.module.css", ".railButton:hover:not(:disabled)"),
    ("src/shell/EditorRail.module.css", ".railButton:focus-visible"),
}
HOVER_OK = HOVER_SHELL_OK | HOVER_PAPER_OK
paper_token_hits = 0
for path in css_paths:
    rel = path.relative_to(root).as_posix()
    css_nc = strip_comments(path.read_text(encoding="utf-8"))
    for m in RULE_RE.finditer(css_nc):
        sels = [norm(s) for s in m.group(1).split(",") if norm(s)]
        sel = sels[0] if sels else ""
        # 与规则 23 同一识别口径（SELECTED_STATE_RE）：整条规则的选择器都是选中态时，
        # 壳面文件里的 `--raised` 才合法（选中面 = --raised）。
        all_selected = bool(sels) and all(is_selected_selector(s) for s in sels)
        for dm in DECL_RE.finditer(m.group(2)):
            value = dm.group(2)
            decl_line = css_nc[: m.start(2) + dm.start()].count("\n") + 1
            for token, allowed in (("--raised", RAISED_OK), ("--hover", HOVER_OK)):
                if not re.search(rf"var\(\s*{re.escape(token)}\b", value):
                    continue
                if (rel, sel) in allowed:
                    continue
                if token == "--raised" and all_selected and rel in RAISED_SELECTED_OK_FILES:
                    continue
                if note_pending((rel, sel, token)):
                    continue
                paper_token_hits += 1
                report(
                    rel,
                    decl_line,
                    f"{sel} 在纸面/浮层上用 var({token})——{token} 在 --paper 底上是空操作"
                    f"（浅色 1.00–1.01:1）；纸面选中 / hover 改用 var(--shell)"
                    f"（规则 22 / spec §3.5「选中语言」v0.46 / ADR-0034）",
                )

# 规则 22 TS 侧：CM6 主题常量里同样的空操作（`.cm-selectionBackground` 是 P0）。
for path in ts_paths:
    rel = path.relative_to(root).as_posix()
    src = path.read_text(encoding="utf-8")
    for vm in re.finditer(r"var\(\s*(--raised|--hover)\b", src):
        token = vm.group(1)
        sel = enclosing_key(src, vm.start())
        if not sel:
            continue
        if note_pending((rel, sel, token)):
            continue
        paper_token_hits += 1
        report(
            rel,
            src[: vm.start()].count("\n") + 1,
            f"{sel} 在 TS 侧用 var({token})——纸面上是 1.00–1.01:1 空操作；"
            f"纸面选中改用 var(--selection) / var(--shell)（规则 22 / spec §3.5 v0.46 / ADR-0034）",
        )

# —— 23) 选中项 hover 必须级联安全且有可见反馈（v0.12.20 B7c 重写；前身 v0.12.19 B7b）——
# spec §3.5「选中语言」：选中的面表达是 --raised（壳面）或 --shell（纸面）；hover 必须
# 在该面上仍可感知，且**不能被级联里更早/更晚的通用 hover 规则吃掉**。
#
# v0.12.19 的初版规则 23 只做文本匹配（选中规则之后有命中该选择器的 :hover，改底色
# 或加 box-shadow 即通过），判不出级联，给了 FileTree 假绿：
#   - `.dbItem` 与 `.dbItemSelected` 同时挂在同一个按钮上（FileTree.tsx:1116）。
#     `.dbItem:hover`（0,2,0）源序在前但特异度高于 `.dbItemSelected`（0,1,0），把
#     选中底色 `--raised` 覆盖成 `--hover`；`.dbItemSelected:hover`（0,2,0）只加了
#     box-shadow，没有重申底色——hover 时底色其实不是 `--raised`，与 debt A22 相反。
#     旧判据看到 box-shadow 就判通过。
#   - 旧 SELECTED_MARKERS 只认 3 个标记，漏了 `.selected` / `[aria-selected]` /
#     `[data-active]` / `.selectedFolder` / `.selectedDoc` 等真实选中态（现在统一走
#     SELECTED_STATE_RE，见规则 22 前的单一识别口径）。
#   - 旧判据在选中规则没有 background 时直接跳过，靠 color / border-color 表达的选中态
#     （TopBar / Backlinks 的 `.tab[aria-selected="true"]`）完全不在检查面内。
#
# 新口径：
#   R = 静止态选中规则：主体复合选择器含选中 marker、不是伪元素、不带 :hover 等交互态。
#   H = 同一文件、源码位置在 R 之后的 hover 规则，其选择器必须逐字等于「R 的选择器 +
#       :hover」（允许与 :focus-visible 并列；**不接受** base + :hover 的通用规则冒充）。
#   2) 若 R 声明了 background / background-color（取规则体里最后一次）：
#      H 必须显式声明 background / background-color 且与 R 的底色**字符串相同**——
#      这就是级联安全：同特异度、源序更后的 H 显式重申选中底色，通用 hover 盖不住它；
#      同时 H 还必须叠加可见反馈：box-shadow ≠ none、outline ≠ none/0，或 border-color
#      相对 R 发生变化。
#   3) 若 R 没有 background（靠 color / border-color 表达）：同样识别为选中态，同样要求
#      R 之后有 H 且 H 有上述可见反馈（只是不要求重申不存在的底色）。
#   4) H 之后不得再有同 base 的通用 :hover 规则改 background（如后置的
#      `.dbItem:hover { background: var(--hover) }`），否则会把 H 的选中底色吃掉。
#      base 由 selected_base() 从 R 还原（`.selectedFolder`→`.folder`、
#      `.dbItemSelected`→`.dbItem`、`.item[data-current]`→`.item`）。
#
# 多个同选择器的 H 规则在 CSS 里会按源序级联合并，这里同样按源序合并它们声明的
# background / box-shadow / outline / border-color（后者覆盖前者）再判定，不强制所有
# 声明挤在一条规则里；但 base + `:hover` 的通用规则不算 H。
selected_hover_checked = 0
for path in css_paths:
    rel = path.relative_to(root).as_posix()
    css_nc = strip_comments(path.read_text(encoding="utf-8"))
    rules: list[tuple[list[str], str, int]] = []
    for m in RULE_RE.finditer(css_nc):
        sels = [norm(s) for s in m.group(1).split(",") if norm(s)]
        sel_off = m.start() + (len(m.group(1)) - len(m.group(1).lstrip()))
        line_no = css_nc[:sel_off].count("\n") + 1
        rules.append((sels, m.group(2), line_no))
    for idx, (sels, body, line_no) in enumerate(rules):
        for sel in sels:
            if not is_resting_selected_rule(sel):
                continue
            r_bg = None
            for dm in DECL_RE.finditer(body):
                if dm.group(1) in ("background", "background-color"):
                    r_bg = css_value(dm.group(2))
            # 收集 R 之后、选择器 = R + :hover 的规则下标（源码顺序）
            hover_idxs = [
                j
                for j in range(idx + 1, len(rules))
                if any(hover_selector_matches_r(hs, sel) for hs in rules[j][0])
            ]
            selected_hover_checked += 1
            if not hover_idxs:
                report(
                    rel,
                    line_no,
                    f"{sel} 选中态 hover 无可见反馈（R 之后必须有选择器一致的同选择器 :hover，"
                    f"显式重申选中底色 + 叠加可见反馈；规则 23 / spec §3.5「选中语言」）",
                )
                continue
            # 多个同选择器的 H 规则按源序合并（CSS 级联：后写声明覆盖先写）
            last_bg: str | None = None
            h_box_shadow: str | None = None
            h_outline: str | None = None
            border_props = (
                "border-color",
                "border-top-color",
                "border-right-color",
                "border-bottom-color",
                "border-left-color",
            )
            h_border: dict[str, str] = {}
            for j in hover_idxs:
                for dm in DECL_RE.finditer(rules[j][1]):
                    prop = dm.group(1).strip()
                    val = css_value(dm.group(2))
                    if prop in ("background", "background-color"):
                        last_bg = val
                    elif prop == "box-shadow":
                        h_box_shadow = val
                    elif prop == "outline":
                        h_outline = val
                    elif prop in border_props:
                        h_border[prop] = val
            r_border: dict[str, str] = {}
            for dm in DECL_RE.finditer(body):
                prop = dm.group(1).strip()
                if prop in border_props:
                    r_border[prop] = css_value(dm.group(2))
            border_changed = any(
                v.lower() not in ("transparent", "none") and r_border.get(p) != v
                for p, v in h_border.items()
            )
            feedback = (
                (h_box_shadow is not None and h_box_shadow.lower() != "none")
                or (h_outline is not None and h_outline.lower() not in ("none", "0", "0px"))
                or border_changed
            )
            bg_ok = True
            if r_bg is not None:
                bg_ok = last_bg is not None and last_bg == r_bg
            if not bg_ok:
                report(
                    rel,
                    line_no,
                    f"{sel} 选中态 hover 未显式重申选中底色（R 之后需有同选择器的 :hover，"
                    f"background/background-color 与 R 相同（{r_bg}）+ 叠加可见反馈："
                    f"必须显式重申选中底色 + 叠加可见反馈；规则 23 / spec §3.5「选中语言」）",
                )
            elif not feedback:
                report(
                    rel,
                    line_no,
                    f"{sel} 选中态 hover 无可见反馈（R 之后需有同选择器的 :hover，"
                    f"提供 box-shadow ≠ none / outline ≠ none/0 / border-color 变化；"
                    f"无 background 的选中态同样适用；有 background 时必须"
                    f"显式重申选中底色 + 叠加可见反馈；规则 23 / spec §3.5「选中语言」）",
                )
            # 判据 3：取最后一个命中 H 的源序位置，之后不得再有同 base 的通用 :hover 改 background
            last_hover_idx = hover_idxs[-1]
            base_sel = selected_base(sel)
            if base_sel:
                for j in range(last_hover_idx + 1, len(rules)):
                    later_sels, later_body, later_line = rules[j]
                    generic_hit = any(
                        ":hover" in hs
                        and not is_selected_selector(hover_base(hs))
                        and hover_base(hs) == base_sel
                        for hs in later_sels
                    )
                    if not generic_hit:
                        continue
                    later_bg = [
                        css_value(dm.group(2))
                        for dm in DECL_RE.finditer(later_body)
                        if dm.group(1) in ("background", "background-color")
                    ]
                    if later_bg:
                        report(
                            rel,
                            later_line,
                            f"{sel} 的选中 hover 规则（第 {rules[last_hover_idx][2]} 行）之后，"
                            f"又有同 base 的通用 :hover 规则（{base_sel}:hover）改 background"
                            f"（{later_bg[-1]}）——会以同特异度后写吃掉刚重申的选中底色；"
                            f"把通用 hover 移到 H 之前或去掉 background；"
                            f"规则 23 / spec §3.5「选中语言」",
                        )
print(f"选中态 hover 反馈：{selected_hover_checked} 处已核对（规则 23）")

# PENDING_FIX 腐化检测：条目必须仍然命中——修完实现却不删条目 = 清单在掩盖新违规。
# 只在**真实仓库**上判：自检在临时假根上跑，条目指向的仓库文件不存在，
# 那种「未命中」是夹具的正常结果（与 LEGACY_ALLOW 由 argv[2] 注入空清单同源）。
if len(sys.argv) < 3:
    for key in sorted(set(PENDING_FIX) - pending_fix_hits):
        failures.append(
            f"PENDING_FIX 条目已失效（必须删除）：{key[0]} {key[1]} {key[2]} —— 原计划：{PENDING_FIX[key]}"
        )

# —— 4b) 全局 token 只在 tokens.css 定义（v0.10.1，debt B31）——
# 规则 4 的 all_defined 把组件局部的 `(--x):` 也算「已定义」，于是
# 「tokens.css 是唯一来源」这条契约不受保护。这里把判据收窄到**全局作用域**：
# `:root` / `html` / `body` 上的自定义属性必须在 tokens.css 里定义；
# 组件局部变量（如 FileTree 的 `--depth`）仍允许。
# v0.12.20 B7c：`first_compound(":root")` 会按冒号切空，导致 `:root` 分支此前是死代码
# （夹具其实是被规则 8 的死 token 判红，新加的失败归属关键字断言把它揪了出来）。
# 这里改成直接按选择器首段是否以 `:root` / `html` / `body` 开头判断。
GLOBAL_SCOPE_RE = re.compile(r"^(?::root|html|body)(?![\w-])")


def in_global_scope(sel: str) -> bool:
    """选择器是否直接落在 `:root` / `html` / `body` 上（selector list 任一命中即可）。"""
    return any(GLOBAL_SCOPE_RE.match(norm(part)) for part in sel.split(","))


global_token_hits = 0
for path in css_paths:
    rel = path.relative_to(root).as_posix()
    if rel == "src/design/tokens.css":
        continue
    css_nc = strip_comments(path.read_text(encoding="utf-8"))
    for m in RULE_RE.finditer(css_nc):
        sel = norm(m.group(1))
        if not in_global_scope(sel):
            continue
        for dm in DECL_RE.finditer(m.group(2)):
            name = dm.group(1).strip()
            if not name.startswith("--"):
                continue
            if name not in all_defined:
                continue
            global_token_hits += 1
            report(
                rel,
                css_nc[: m.start(2) + dm.start()].count("\n") + 1,
                f"{sel} 在 tokens.css 之外定义全局 token {name}——tokens.css 是唯一来源，"
                f"组件局部变量请挂在具体选择器上（规则 4b / debt B31）",
            )

# —— 19) border 简写不得只给颜色（v0.9.0 S9 新增）——
# CSS 简写省略 `border-style` 时取初值 `none`：`border: var(--X)` 若 --X 是**纯颜色**，
# 得到的是一条**宽度 0、样式 none 的隐形边框**（实测 computed：width 0px / style none）。
# v0.9.0 S3 重写 token 时把 v0.8.1 的 `--border: 1px solid var(--hairline)` 换成纯颜色
# `--line`，31 处调用点文本原样保留 → 正文表格行 / 代码块描边 / hr / 视图面板分隔全部
# 不渲染。规则 4（不得引用未定义 token）与规则 8（死 token）都只查「名字对不对」，
# 于是门禁 28 步全绿而界面少了一整类结构线——这是「门禁绿 ≠ 做完了」的又一个实例。
# 判据：border / border-* 的值若形如 `var(--X)`，--X 解析后必须**同时**含线宽与线型。
SHORTHAND_PROPS = ("border", "border-top", "border-right", "border-bottom", "border-left")
LINE_WIDTH_RE = re.compile(r"(?<![\w.-])\d*\.?\d+(?:px|em|rem|pt)\b")
LINE_STYLE_RE = re.compile(
    r"\b(solid|dashed|dotted|double|groove|ridge|inset|outset)\b"
)


def resolve_shorthand(value: str, depth: int = 0) -> str:
    """把 var(--X) 就地展开为 tokens.css 里的定义（--hairline → 1px solid var(--line)）。"""
    if depth > 4:
        return value

    def sub(m: re.Match) -> str:
        inner = token_value(light_block, m.group(1))
        return resolve_shorthand(inner, depth + 1) if inner else m.group(0)

    return re.sub(r"var\(\s*(--[\w-]+)\s*\)", sub, value)


# v0.12.20：此前这里的选择器正则漏了 `\{`——`block_of` 从深度 1 起算，实际把后面的
# 深色块（以及更多内容）一并吞进了「浅色块」，只是恰好浅色值在前才没出错。改用
# `THEME_BLOCKS` 里带 `\{` 的同一正则，保证规则 26 的浅/深双主题对拍边界正确。
light_block = block_of(THEME_BLOCKS[0][1])
shorthand_hits = 0
for path in css_paths:
    rel = path.relative_to(root).as_posix()
    css_nc = strip_comments(path.read_text(encoding="utf-8"))
    for m in RULE_RE.finditer(css_nc):
        sel = norm(m.group(1))
        for dm in DECL_RE.finditer(m.group(2)):
            prop = dm.group(1).strip()
            if prop not in SHORTHAND_PROPS:
                continue
            value = dm.group(2).strip()
            if not re.fullmatch(r"var\(\s*--[\w-]+\s*\)", value):
                continue  # 值里已有显式线宽/线型，或不是单个 token——不是本规则的对象
            resolved = resolve_shorthand(value)
            if LINE_WIDTH_RE.search(resolved) and LINE_STYLE_RE.search(resolved):
                continue
            decl_line = css_nc[: m.start(2) + dm.start()].count("\n") + 1
            shorthand_hits += 1
            report(
                rel,
                decl_line,
                f"{sel} 的 `{prop}: {value}` 展开为 {resolved!r}——缺线宽或线型，"
                f"CSS 简写会把 border-style 置为 none，得到一条**不渲染的隐形边框**"
                f"（规则 19）；边框用简写 token `var(--hairline)` / `var(--border-control)` / "
                f"`var(--quote-bar)`，或写全 `1px solid <颜色>`",
            )

# —— 20) 侧栏 / 右栏缺省宽度：App.tsx vs tokens.css（v0.9.0 S9 新增）——
# App 以内联 `--sidebar-w` 与 BacklinksPanel 的 width prop 决定实际宽度，token 的值只在
# App 不注入时才是兜底——而 App 总是注入。S3 把 token 定成方向稿的 272 / 264，App 的
# loadNumberPref 缺省却仍是 v0.8.1 的 260 / 240：**token 的值从未生效**，两处各写一遍
# 必然漂移（与规则 1 的 mermaid 兜底表同一类）。
app_src = ""
for cand in sorted(root.glob("src/**/App.tsx")):
    text = cand.read_text(encoding="utf-8")
    if "loadNumberPref" in text:
        app_src = text
        break
if not app_src:
    failures.append("找不到含 loadNumberPref 的 App.tsx（规则 20 无法对拍侧栏 / 右栏缺省宽度）")
WIDTH_PAIRS = (("sidebarWidth", "--sidebar-w"), ("panelWidth", "--panel-w"))
width_checked = 0
for pref, token in WIDTH_PAIRS:
    m = re.search(rf'loadNumberPref\(\s*"{pref}"\s*,\s*([0-9]+(?:\.[0-9]+)?)', app_src)
    if not m:
        failures.append(f'App.tsx 找不到 loadNumberPref("{pref}", …) 的缺省宽度')
        continue
    actual = float(m.group(1))
    raw = declared.get(token)
    if raw is None:
        failures.append(f"tokens.css 缺少 {token}（App.tsx 用它作缺省宽度）")
        continue
    px = re.fullmatch(r"([0-9]+(?:\.[0-9]+)?)px", raw)
    if not px:
        failures.append(f"{token} 不是 px 值：{raw!r}")
        continue
    width_checked += 1
    if abs(actual - float(px.group(1))) > 0.01:
        failures.append(
            f"{pref} 缺省宽度 {actual:g}px 与 tokens.css 的 {token} = {float(px.group(1)):g}px "
            f"不一致——两处各写一遍必然漂移（规则 20）"
        )

# —— 21) 设计资产（方向稿 + mockup）不得与实现脱节（v0.9.0 S9 新增）——
# 方向稿是「视觉参照」，mockup 是「结构稿」；两者都不在任何门禁里，于是它们可以
# 悄悄和实现分叉——v0.9.0 就发生过：mockup 断点 1100/900/760（实现 880/520）、
# 45 处 <12px 字号、3 个死 token；方向稿 15 个自造 token（`--well` / `--fs-22` /
# `--ink-2` / `--dur-2:180ms`…）与 5 处值漂移（`--shell` #dcd8cf vs #e6e2da）。
# 「拿假红绿灯当像素真相」的盲区正来自把设计资产当现状读，故机械拦三件事：
#   a) 资产里 var(--X) 的 X 必须在 tokens.css 定义，或以 `--page-` 开头（演示页自身）；
#   b) 资产里不得出现 < 12px 的字面量 font-size（spec §3.5）；
#   c) mockups/shared.css 的 @media 断点只能是 880 / 520（spec §3.5 三档）。
DESIGN_ASSETS = (
    sorted(root.glob("docs/design/direction-v0.9.html"))
    + sorted(root.glob("docs/design/mockups/*.html"))
    + sorted(root.glob("docs/design/mockups/*.css"))
)
iris_token_names = set(re.findall(r"(--[a-z0-9-]+)\s*:", tokens_css))
design_hits = 0
design_checked = 0
for path in DESIGN_ASSETS:
    rel = path.relative_to(root).as_posix()
    text = path.read_text(encoding="utf-8")
    for m in re.finditer(r"var\(\s*(--[a-z0-9-]+)", text):
        name = m.group(1)
        design_checked += 1
        if name in iris_token_names or name.startswith("--page-"):
            continue
        design_hits += 1
        report(
            rel,
            text[: m.start()].count("\n") + 1,
            f"设计资产引用了实现里不存在的 token {name}——方向稿 / mockup 是视觉参照，"
            f"与实现分叉会重演「拿假红绿灯当像素真相」（规则 21）；演示页自身的 token 用 --page- 前缀",
        )
    for m in re.finditer(r"font-size\s*:\s*([0-9]+(?:\.[0-9]+)?)px", text):
        if float(m.group(1)) >= 12:
            continue
        design_hits += 1
        report(
            rel,
            text[: m.start()].count("\n") + 1,
            f"设计资产出现 {m.group(1)}px 字号——spec §3.5 禁 < 12px（规则 21）",
        )

shared = root / "docs/design/mockups/shared.css"
if shared.exists():
    for m in re.finditer(r"@media\s*\(\s*max-width\s*:\s*([0-9]+)px", shared.read_text(encoding="utf-8")):
        design_checked += 1
        if m.group(1) in ("880", "520"):
            continue
        design_hits += 1
        report(
            "docs/design/mockups/shared.css",
            shared.read_text(encoding="utf-8")[: m.start()].count("\n") + 1,
            f"mockup 断点 {m.group(1)}px 不在 spec §3.5 的三档里（宽屏 >880 / 窄屏 ≤880 / "
            f"紧凑 ≤520）——按 mockup 调窗口会得到与实现不同的形态（规则 21）",
        )

# TS 侧（CodeMirror 主题对象里的 border: "var(--line)"）
TS_BORDER_RE = re.compile(r'\bborder(?:Top|Right|Bottom|Left)?\s*:\s*"([^"]*)"')
for path in ts_paths:
    rel = path.relative_to(root).as_posix()
    if not rel.endswith((".ts", ".tsx")):
        continue
    src = path.read_text(encoding="utf-8")
    for m in TS_BORDER_RE.finditer(src):
        value = m.group(1).strip()
        if not re.fullmatch(r"var\(\s*--[\w-]+\s*\)", value):
            continue
        resolved = resolve_shorthand(value)
        if LINE_WIDTH_RE.search(resolved) and LINE_STYLE_RE.search(resolved):
            continue
        shorthand_hits += 1
        report(
            rel,
            src[: m.start()].count("\n") + 1,
            f"border: {value!r} 展开为 {resolved!r}——缺线宽或线型，"
            f"CSS 简写会把 border-style 置为 none，得到一条**不渲染的隐形边框**（规则 19）",
        )

print(
    f"  token 纪律：字面量 {literal_hits} 处、未定义 token {undefined_hits} 处、"
    f"--muted 文字色 {muted_hits} 处、热区不足 {hotzone_hits}/{interactive_checked} 个可交互选择器"
)
print(
    f"  硬编码收敛：{converge_hits} 处（--border / --fw-* / --lh-* / 控件高；"
    f"豁免 line-height 0 与 1）"
)
print(
    f"  图标按钮：<Button size=\"icon\"> 覆盖 {sum(len(v) for v in component_icon.values())} 个 class"
    f"（{len(component_icon)} 个 CSS module）；命中区由组件 .icon::after 保证 ≥24×24"
)
print(
    f"  发丝类属性：受检 {len(CHECKED_PROPS)} 个属性（含 border/outline/box-shadow）；"
    f"存量债豁免 {len(legacy_hits)}/{len(LEGACY_ALLOW)} 条命中"
)
print(
    f"  死 token：定义 {len(all_defined)} 个、零消费 {len(dead_tokens)} 个"
    f"（消费面含 CSS/TS var()、TS 字符串、index.html、mockup）"
)
print(
    "  标记染色：--text-marker vs --text-secondary 对比度 "
    + "、".join(f"{k} {v:.2f}:1" for k, v in marker_contrast.items())
    + f"（门槛 ≥ {MARKER_MIN_CONTRAST}:1）"
)
print(
    "  面差："
    + "、".join(f"{k} {v:.2f}:1" for k, v in surface_contrast.items())
    + f"（门槛 ≥ {SURFACE_MIN_CONTRAST}:1）"
)
print(
    "  hover 可见度："
    + "、".join(f"{k} {v:.2f}:1" for k, v in hover_contrast.items())
    + f"（门槛 ≥ {HOVER_MIN_CONTRAST}:1）；外壳结构线违规 {chrome_line_hits} 处（白名单：区域线 5 处 + 数据表格 / chips / 落区虚线 / 窗口边缘）"
)
print(f"  border 简写：只给颜色的隐形边框 {shorthand_hits} 处（规则 19）")
print(f"  侧栏 / 右栏缺省宽度：{width_checked} 项已对拍（规则 20）")
print(f"  设计资产：{design_checked} 处 token / 断点已对拍，违规 {design_hits} 处（规则 21）")

# ── 规则 24：CALLOUT_TYPES 5 处对拍 ─────────────────────────────────────
# spec §2.7 callout 封闭类型清单（v0.32 冻结）：类型列表 3 处（dialect.ts / parser.rs /
# m3_corpus.rs）+ 标签拷贝 2 处（m3_corpus.rs / longformViews.ts），**5 处**必须完全一致
# （值 + 顺序）。漂移 = 编辑器/解析器/测试语料/标签渲染语义分裂。
# v0.11.4 订正：注释此前写「4 处」，而 callout_checked 实际统计 5 个来源并打印
# 「5/5 处已核对」——评审者按 4 处核对会漏掉 longformViews.ts 的 CALLOUT_LABELS。
callout_types_ts = None
callout_types_rs = None
callout_types_corpus = None
callout_labels_corpus = None
callout_labels_ts = None

# ① src/editor/dialect.ts
dialect_path = root / "src/editor/dialect.ts"
if dialect_path.exists():
    dialect_src = dialect_path.read_text(encoding="utf-8")
    m = re.search(r'CALLOUT_TYPES\s*=\s*\[([^\]]+)\]', dialect_src)
    if m:
        callout_types_ts = [x.strip().strip('"').strip("'") for x in m.group(1).split(",")]
    else:
        failures.append("dialect.ts 找不到 CALLOUT_TYPES 定义（规则 24）")

# ② crates/iris-core/src/parser.rs
parser_path = root / "crates/iris-core/src/parser.rs"
if parser_path.exists():
    parser_src = parser_path.read_text(encoding="utf-8")
    m = re.search(r'CALLOUT_TYPES\s*:\s*\[&str;\s*\d+\]\s*=\s*\[([^\]]+)\]', parser_src)
    if m:
        callout_types_rs = [x.strip().strip('"').strip("'") for x in m.group(1).split(",")]
    else:
        failures.append("parser.rs 找不到 CALLOUT_TYPES 定义（规则 24）")

# ③ crates/iris-core/tests/m3_corpus.rs（类型 + 标签）
corpus_path = root / "crates/iris-core/tests/m3_corpus.rs"
if corpus_path.exists():
    corpus_src = corpus_path.read_text(encoding="utf-8")
    m = re.search(r'CALLOUT_TYPES\s*:\s*\[&str;\s*\d+\]\s*=\s*\[([^\]]+)\]', corpus_src)
    if m:
        callout_types_corpus = [x.strip().strip('"').strip("'") for x in m.group(1).split(",")]
    else:
        failures.append("m3_corpus.rs 找不到 CALLOUT_TYPES 定义（规则 24）")
    m = re.search(r'CALLOUT_LABELS\s*:\s*\[&str;\s*\d+\]\s*=\s*\[([^\]]+)\]', corpus_src)
    if m:
        callout_labels_corpus = [x.strip().strip('"').strip("'") for x in m.group(1).split(",")]
    else:
        failures.append("m3_corpus.rs 找不到 CALLOUT_LABELS 定义（规则 24）")

# ④ src/editor/longformViews.ts（标签拷贝，keyed record）
lf_path = root / "src/editor/longformViews.ts"
if lf_path.exists():
    lf_src = lf_path.read_text(encoding="utf-8")
    m = re.search(r'CALLOUT_LABELS\s*:\s*Record<string,\s*string>\s*=\s*\{([^}]+)\}', lf_src)
    if m:
        # 解析 key: "value" 对
        pairs = re.findall(r'(\w+)\s*:\s*"([^"]+)"', m.group(1))
        callout_labels_ts = dict(pairs)
    else:
        failures.append("longformViews.ts 找不到 CALLOUT_LABELS 定义（规则 24）")

# 对拍：类型列表 3 处完全一致（缺文件时跳过，不报错——自检夹具不含这些文件）
if callout_types_ts and callout_types_rs and callout_types_corpus:
    if callout_types_ts != callout_types_rs:
        failures.append(f"规则 24 · CALLOUT_TYPES 漂移：dialect.ts={callout_types_ts} / parser.rs={callout_types_rs}")
    if callout_types_ts != callout_types_corpus:
        failures.append(f"规则 24 · CALLOUT_TYPES 漂移：dialect.ts={callout_types_ts} / m3_corpus.rs={callout_types_corpus}")

# 对拍：标签（corpus 平行数组 vs TS keyed record）
if callout_labels_corpus and callout_types_ts and callout_labels_ts:
    if len(callout_labels_corpus) != len(callout_types_ts):
        failures.append(f"规则 24 · CALLOUT_LABELS 数量不一致：corpus={len(callout_labels_corpus)} / types={len(callout_types_ts)}")
    else:
        # keyed record 的 key 必须覆盖全部类型
        for t in callout_types_ts:
            if t not in callout_labels_ts:
                failures.append(f"规则 24 · longformViews.ts CALLOUT_LABELS 缺少类型 {t}")
        # 位置对拍：corpus[i] 对应 types[i] 的标签
        for i, t in enumerate(callout_types_ts):
            expected_label = callout_labels_corpus[i]
            if t in callout_labels_ts and callout_labels_ts[t] != expected_label:
                failures.append(f"规则 24 · 标签漂移：{t} corpus={expected_label} / longformViews={callout_labels_ts[t]}")

callout_checked = sum(1 for x in [callout_types_ts, callout_types_rs, callout_types_corpus, callout_labels_corpus, callout_labels_ts] if x)
print(f"  CALLOUT_TYPES 对拍：{callout_checked}/5 处已核对（规则 24）")

# ── 规则 26：spec §3.5 ↔ tokens.css 值级对拍（v0.12.20：B38 + B44/G5）────────
# 此前本规则对拍的是**脚本硬编码基线**与 tokens.css；spec 只做「整份 spec.md 含不含
# 44px/32px/30px」的子串检查，不定位 §3.5、不与任何 token 值对拍（debt B44/G5）。
# 同时规则 4/8 只查 token **名字**，以下值完全无人查（debt B38）：`--text-secondary`
# 的 ≥4.5:1、`--border-control` 的 ≥3:1、`--focus-outline`、`--dur-*`（enter/exit/
# ease）、尺度类（38、120–230 等）。
#
# 现在这里从 `docs/spec.md` 的 `### 3.5` 小节**解析声明值**，再与 tokens.css 的
# 浅/深主题值对拍：数值（六档字号、动效三档、尺度 38 / 120–230 等）与阈值
# （≥4.5:1 / ≥3:1）全部以 spec 为唯一来源，脚本只保留「声明位置」与 token 映射。
#  ① 界面字号六档 ↔ `--fs-*`（17（正文）→ `--fs-prose`；多/缺档也拦）
#  ② 动效：`--dur-fast/base/slow` 精确值；`--dur-enter/exit` 落在「进场 120–200ms」
#     窗口；`--ease` = spec 进场缓动（ease-out）；`--ease-in`/`--ease-caret` 不得是
#     steps(n) 硬切；`--dur-caret` 为正时长（光标闪烁 1200ms 不属 120–200ms 窗口，
#     spec §3.5「光标与当前行」只要求渐隐渐显、不得硬切）
#  ③ 界面尺度：顶栏 44 / 标签 120–230 / 右栏 tab 38 / 树行 32 / 状态栏 30 /
#     侧栏 272 / 右栏 264 / 图标按钮视觉尺寸 ≥ 命中区下限 24
#  ④ 边框简写：`--hairline`、`--border-control`（1px solid var(--text-secondary)）、
#     `--quote-bar` 的值与 spec 声明一致；`--border-control` 必须引用 spec 指定的
#     `--text-secondary`（不是 `--line`）
#  ⑤ 焦点：`--focus-outline` = 2px solid `--focus-color`，`--focus-color` 必须由
#     spec 指定的 `--ink` 派生（不是 `--accent`）；焦点环叠在 paper/shell 上的有效
#     对比度 ≥ WCAG 1.4.11 非文本门槛（spec §3.5 的 ≥3:1）
#  ⑥ 对比度：`--text-secondary` 作文字在 shell/paper ≥4.5:1；`--muted` ≥3:1；
#     `--border-control` 边界色叠在 paper/shell ≥3:1（浅/深双档）
spec_path = root / "docs/spec.md"
spec_checked = 0
spec_contrast_notes: list[str] = []
spec_35 = ""
if not spec_path.exists():
    failures.append("规则 26 · 找不到 docs/spec.md（无法对拍 spec §3.5 ↔ tokens.css）")
else:
    spec_src = spec_path.read_text(encoding="utf-8")
    sec_m = re.search(r"(?m)^### 3\.5[^\n]*\n", spec_src)
    if not sec_m:
        failures.append("规则 26 · docs/spec.md 找不到 `### 3.5` 小节（无法解析视觉契约声明值）")
    else:
        rest = spec_src[sec_m.end():]
        next_m = re.search(r"(?m)^#{2,3} ", rest)
        spec_35 = rest[: next_m.start()] if next_m else rest
        if not spec_35.strip():
            failures.append("规则 26 · docs/spec.md §3.5 小节为空（无法解析）")

dark_block = block_of(THEME_BLOCKS[1][1])
if not dark_block:
    failures.append('tokens.css 找不到深色块 [data-theme="dark"]（规则 26 无法做浅/深双档对拍）')
THEME_DEFS = {"浅色": light_block, "深色": dark_block + "\n" + light_block}


def spec_fail(msg: str) -> None:
    failures.append(f"规则 26 · {msg}")


def theme_value(theme: str, name: str) -> str | None:
    """取该主题的最终 token 值：深色块优先，未重定义则继承浅色块（THEME_DEFS 已拼接）。"""
    return token_value(THEME_DEFS[theme], name)


def shorthand_parts(value: str) -> tuple[float, str, str] | None:
    m = re.fullmatch(
        r"(\d+(?:\.\d+)?)px\s+(solid|dashed|dotted|double|groove|ridge|inset|outset)\s+(.+)",
        norm(value),
    )
    if not m:
        return None
    return float(m.group(1)), m.group(2), norm(m.group(3))


def spec_shorthand(value: str, label: str) -> tuple[float, str, str] | None:
    parts = shorthand_parts(value)
    if parts is None:
        spec_fail(
            f"spec §3.5 {label} 的声明 {value!r} 不是可解析的 border 简写"
            f"（<宽度> <线型> <颜色>）"
        )
    return parts


def check_shorthand(
    token: str, expected_w: float, expected_style: str, expected_color: str, what: str
) -> bool:
    ok = True
    for theme in ("浅色", "深色"):
        raw = theme_value(theme, token)
        if raw is None:
            spec_fail(f"tokens.css 缺少 {token}（spec §3.5 {what}）")
            ok = False
            continue
        parts = shorthand_parts(raw)
        if parts is None:
            spec_fail(f"{token}={raw!r} 不是可解析的 border 简写（{what}）")
            ok = False
            continue
        w, style, color = parts
        if abs(w - expected_w) > 1e-9 or style != expected_style or color != norm(expected_color):
            spec_fail(
                f"{token} 值漂移：spec §3.5 要求 {expected_w:g}px {expected_style} "
                f"{expected_color}，tokens.css={raw}（{theme}档；{what}）"
            )
            ok = False
    return ok


def check_px_token(token: str, expected: float, what: str) -> None:
    for theme in ("浅色", "深色"):
        raw = theme_value(theme, token)
        if raw is None:
            spec_fail(f"tokens.css 缺少 {token}（spec §3.5 {what} 声明 {expected:g}px）")
            continue
        m = re.fullmatch(r"(\d+(?:\.\d+)?)px", norm(raw))
        if not m:
            spec_fail(f"{token} 不是 px 值：{raw!r}（spec §3.5 {what} 要求 {expected:g}px）")
            continue
        if abs(float(m.group(1)) - expected) > 1e-9:
            spec_fail(
                f"{token} 值漂移：spec §3.5={expected:g}px / tokens.css={raw}（{theme}档；{what}）"
            )


def color_contrast(theme: str, raw_color: str | None, surface_token: str) -> float | None:
    """把 token 颜色（按 alpha 合成）叠到指定面上，返回 WCAG 对比度；解析失败返回 None。"""
    if raw_color is None:
        return None
    fg = resolve_color(raw_color, THEME_DEFS[theme])
    bg_raw = theme_value(theme, surface_token)
    bg = resolve_color(bg_raw, THEME_DEFS[theme]) if bg_raw else None
    if fg is None or bg is None:
        return None
    return contrast(over(fg, bg[0]), bg[0])


def check_spec_35() -> None:
    global spec_checked
    if not spec_35:
        return  # spec 缺失 / 找不到 §3.5 / 小节为空：失败已在上方登记，不再逐条刷屏

    # ① 界面字号六档（spec §3.5「界面字号」）
    font_line_m = re.search(r"界面字号[^\n]*", spec_35)
    font_decl: dict[str, str] = {}
    if not font_line_m:
        spec_fail("spec §3.5 找不到「界面字号」条款（无法对拍六档字号）")
    else:
        font_line = font_line_m.group(0)
        body_m = re.search(r"六档[^\n]*?——(.+?)。", font_line)
        pairs = re.findall(r"(\d+)\s*（([^）]+)）", body_m.group(1)) if body_m else []
        if len(pairs) != 6:
            spec_fail(
                f"spec §3.5 界面字号解析出 {len(pairs)} 档（应为六档）：{[p[0] for p in pairs]}"
            )
        for num, desc in pairs:
            desc = desc.strip()
            # 「17（正文）」是正文档，token 名为 --fs-prose；其余 N 档按 --fs-N 命名。
            token = "--fs-prose" if desc == "正文" else f"--fs-{num}"
            if token in font_decl:
                spec_fail(f"spec §3.5 界面字号重复映射到 {token}")
            font_decl[token] = f"{num}px"
        # UI 基准是同一数值的第二处声明——核对它与「UI 基准」档一致，避免只改一处
        # 时静默漂移（单一来源仍是六档 token 映射表）。
        ui_m = re.search(r"UI 基准\s*(\d+)px", spec_35)
        base_pair = next((num for num, desc in pairs if "UI 基准" in desc), None)
        if ui_m is None:
            spec_fail("spec §3.5 界面字号条款缺「UI 基准 Npx」声明")
        elif base_pair is None:
            spec_fail("spec §3.5 界面字号六档找不到「UI 基准」档")
        elif ui_m.group(1) != base_pair:
            spec_fail(
                f"spec §3.5 界面字号内部不一致：UI 基准 {ui_m.group(1)}px vs "
                f"六档中 UI 基准档 {base_pair}px"
            )
        defined_fs = sorted(set(re.findall(r"(--fs-[a-z0-9-]+)\s*:", tokens_css)))
        for token in sorted(font_decl):
            expected = font_decl[token]
            for theme in ("浅色", "深色"):
                actual = theme_value(theme, token)
                if actual is None:
                    spec_fail(f"tokens.css 缺少 {token}（spec §3.5 界面字号声明 {expected}）")
                elif norm(actual) != expected:
                    spec_fail(
                        f"{token} 值漂移：spec §3.5={expected} / tokens.css={actual}（{theme}档）"
                    )
            spec_checked += 1
        extra_fs = sorted(set(defined_fs) - set(font_decl))
        missing_fs = sorted(set(font_decl) - set(defined_fs))
        if extra_fs:
            spec_fail(
                f"tokens.css 多出 spec §3.5 未声明的字号 token：{extra_fs}（界面字号只有六档）"
            )
        if missing_fs:
            spec_fail(f"tokens.css 缺少 spec §3.5 声明的字号 token：{missing_fs}")

    # ② 动效（spec §3.5「动效」：--dur-fast/base/slow = 120/160/200ms）
    motion_m = re.search(
        r"((?:`--dur-[a-z0-9-]+`(?:\s*/\s*)?)+)\s*（对应\s*([^）]+)）", spec_35
    )
    if not motion_m:
        spec_fail("spec §3.5 动效条款找不到「--dur-*（对应 N / N / Nms）」声明")
    else:
        motion_tokens = re.findall(r"`(--dur-[a-z0-9-]+)`", motion_m.group(1))
        # spec 写「120 / 160 / 200ms」——单位 ms 只跟最后一个数，按数字逐个取。
        motion_ms = re.findall(r"\d+(?:\.\d+)?", motion_m.group(2))
        if not motion_tokens or len(motion_tokens) != len(motion_ms):
            spec_fail(
                f"spec §3.5 动效 token 与时长数量不匹配：{motion_tokens} vs {motion_ms}"
            )
        else:
            for token, num in zip(motion_tokens, motion_ms):
                expected = f"{num}ms"
                for theme in ("浅色", "深色"):
                    actual = theme_value(theme, token)
                    if actual is None:
                        spec_fail(f"tokens.css 缺少 {token}（spec §3.5 动效声明 {expected}）")
                    elif norm(actual) != expected:
                        spec_fail(
                            f"{token} 值漂移：spec §3.5={expected} / tokens.css={actual}（{theme}档）"
                        )
                spec_checked += 1

    enter_m = re.search(r"`--dur-enter`\s*/\s*`--dur-exit`", spec_35)
    range_m = re.search(r"进场\s*(\d+)\s*[–—\-~～]\s*(\d+)\s*ms\s+([a-z-]+)", spec_35)
    if not enter_m:
        spec_fail("spec §3.5 动效条款找不到「--dur-enter / --dur-exit」声明")
    if not range_m:
        spec_fail("spec §3.5 动效条款找不到「进场 N–Nms ease」窗口")
    if enter_m and range_m:
        lo, hi = float(range_m.group(1)), float(range_m.group(2))
        ease_expected = range_m.group(3)
        for token in ("--dur-enter", "--dur-exit"):
            for theme in ("浅色", "深色"):
                actual = theme_value(theme, token)
                if actual is None:
                    spec_fail(f"tokens.css 缺少 {token}（spec §3.5 动效进场/退场声明）")
                    continue
                ms_m = re.fullmatch(r"(\d+(?:\.\d+)?)ms", norm(actual))
                if not ms_m:
                    spec_fail(f"{token} 不是 ms 时长：{actual!r}（{theme}档）")
                elif not (lo <= float(ms_m.group(1)) <= hi):
                    spec_fail(
                        f"{token}={actual} 超出 spec §3.5 动效窗口 {lo:g}–{hi:g}ms（{theme}档）"
                    )
            spec_checked += 1
        # --ease 必须等于 spec 的进场缓动（ease-out）；--ease-in 是退场缓动，
        # 只要求存在且不是 steps(n) 硬切。
        for theme in ("浅色", "深色"):
            ease_actual = theme_value(theme, "--ease")
            if ease_actual is None:
                spec_fail("tokens.css 缺少 --ease（spec §3.5 动效缓动 token）")
            elif norm(ease_actual) != ease_expected:
                spec_fail(
                    f"--ease 值漂移：spec §3.5={ease_expected} / tokens.css={ease_actual}（{theme}档）"
                )
            ease_in_actual = theme_value(theme, "--ease-in")
            if ease_in_actual is None:
                spec_fail("tokens.css 缺少 --ease-in（spec §3.5 动效缓动 token）")
            elif "steps(" in norm(ease_in_actual):
                spec_fail(f"--ease-in={ease_in_actual} 是台阶式硬切；spec §3.5 要求渐隐渐显")
        spec_checked += 1

    # --dur-caret / --ease-caret：光标闪烁不属 120–200ms 进场/退场窗口（当前 1200ms），
    # 但必须是正时长且缓动不得 steps(n) 硬切（spec §3.5「光标与当前行」）。
    caret_ok = False
    for theme in ("浅色", "深色"):
        caret_dur = theme_value(theme, "--dur-caret")
        if caret_dur is None:
            spec_fail(f"tokens.css {theme}块缺少 --dur-caret（光标闪烁时长 token）")
            continue
        cd = re.fullmatch(r"(\d+(?:\.\d+)?)ms", norm(caret_dur))
        if not cd or float(cd.group(1)) <= 0:
            spec_fail(
                f"--dur-caret={caret_dur!r} 必须是正的 ms 时长（光标闪烁不得为 0 或非时长；{theme}档）"
            )
        else:
            caret_ok = True
    if caret_ok:
        spec_checked += 1
    for theme in ("浅色", "深色"):
        caret_ease = theme_value(theme, "--ease-caret")
        if caret_ease is None:
            spec_fail("tokens.css 缺少 --ease-caret（光标闪烁缓动 token）")
        elif "steps(" in norm(caret_ease):
            spec_fail(f"--ease-caret={caret_ease} 是台阶式硬切；spec §3.5 光标要求渐隐渐显")
    spec_checked += 1

    # ③ 界面尺度（spec §3.5「界面尺度」）：44 / 120–230 / 38 / 32 / 30 / 272 / 264 / ≥24
    topbar_m = re.search(r"窗口顶栏\s*(\d+)px", spec_35)
    if not topbar_m:
        spec_fail("spec §3.5 界面尺度找不到「窗口顶栏 Npx」")
    else:
        topbar_px = float(topbar_m.group(1))
        check_px_token("--topbar-h", topbar_px, "窗口顶栏")
        spec_checked += 1
        win_m = re.search(r"窗口控制按钮占满顶栏内容高度（(\d+)px）", spec_35)
        if win_m and float(win_m.group(1)) != topbar_px:
            spec_fail(
                f"spec §3.5 界面尺度内部不一致：窗口顶栏 {topbar_px:g}px vs "
                f"Windows 窗口控制按钮 {win_m.group(1)}px"
            )

    tab_m = re.search(r"自适应宽度\s*(\d+)\s*[–—\-~～]\s*(\d+)\s*px", spec_35)
    if not tab_m:
        spec_fail("spec §3.5 界面尺度找不到「文档标签自适应宽度 N–Npx」")
    else:
        check_px_token("--tab-min-w", float(tab_m.group(1)), "文档标签自适应宽度下限")
        check_px_token("--tab-max-w", float(tab_m.group(2)), "文档标签自适应宽度上限")
        spec_checked += 2

    panel_tab_m = re.search(r"右栏\s*tab\s*(\d+)px", spec_35)
    if not panel_tab_m:
        spec_fail("spec §3.5 界面尺度找不到「右栏 tab Npx」（38 无断言）")
    else:
        check_px_token("--panel-tab-h", float(panel_tab_m.group(1)), "右栏 tab 高")
        spec_checked += 1

    row_m = re.search(r"树行/文件行\s*(\d+)px", spec_35)
    if not row_m:
        spec_fail("spec §3.5 界面尺度找不到「树行/文件行 Npx」")
    else:
        check_px_token("--row-h", float(row_m.group(1)), "树行/文件行高")
        spec_checked += 1

    statusbar_m = re.search(r"状态栏\s*(\d+)px", spec_35)
    if not statusbar_m:
        spec_fail("spec §3.5 界面尺度找不到「状态栏 Npx」")
    else:
        check_px_token("--statusbar-h", float(statusbar_m.group(1)), "状态栏高")
        spec_checked += 1

    sidebar_m = re.search(r"`--sidebar-w`\s*（\s*(\d+)px\s*）", spec_35)
    panel_w_m = re.search(r"`--panel-w`\s*（\s*(\d+)px\s*）", spec_35)
    if not sidebar_m:
        spec_fail("spec §3.5 界面尺度找不到「--sidebar-w（Npx）」")
    else:
        check_px_token("--sidebar-w", float(sidebar_m.group(1)), "侧栏缺省宽度")
        spec_checked += 1
    if not panel_w_m:
        spec_fail("spec §3.5 界面尺度找不到「--panel-w（Npx）」")
    else:
        check_px_token("--panel-w", float(panel_w_m.group(1)), "右栏缺省宽度")
        spec_checked += 1

    icon_m = re.search(r"命中区\s*≥\s*(\d+)\s*×\s*(\d+)\s*px", spec_35)
    if not icon_m:
        spec_fail("spec §3.5 界面尺度找不到「命中区 ≥N×Npx」")
    else:
        icon_min = min(float(icon_m.group(1)), float(icon_m.group(2)))
        # spec 只给命中区下限；tokens.css 用 --icon-btn 表达图标按钮视觉尺寸（token 注释
        # 即「命中区 ≥24×24」），故断言视觉尺寸不低于该下限；实际命中区仍由规则 6 兜底。
        for theme in ("浅色", "深色"):
            raw = theme_value(theme, "--icon-btn")
            if raw is None:
                spec_fail(
                    f"tokens.css 缺少 --icon-btn（spec §3.5 图标按钮命中区下限 {icon_min:g}px）"
                )
                continue
            m = re.fullmatch(r"(\d+(?:\.\d+)?)px", norm(raw))
            if not m:
                spec_fail(f"--icon-btn 不是 px 值：{raw!r}（{theme}档）")
            elif float(m.group(1)) < icon_min:
                spec_fail(
                    f"--icon-btn={raw} < spec §3.5 命中区下限 {icon_min:g}px（{theme}档）"
                )
        spec_checked += 1

    # ④ 边框简写（spec §3.5「结构」「正文·引用」）：值级对拍
    hair_m = re.search(r"文档层与区域线\s*`(--hairline)`\s*（\s*`([^`]+)`\s*）", spec_35)
    if not hair_m:
        spec_fail("spec §3.5 结构条款找不到「文档层与区域线 --hairline（...）」")
    else:
        hair_parts = spec_shorthand(hair_m.group(2), "--hairline")
        if hair_parts is not None:
            check_shorthand("--hairline", *hair_parts, what="文档层与区域线")
        spec_checked += 1

    quote_m = re.search(r"`--quote-bar`\s*（\s*`([^`]+)`\s*）", spec_35)
    if not quote_m:
        spec_fail("spec §3.5 正文·引用条款找不到「--quote-bar（...）」")
    else:
        quote_parts = spec_shorthand(quote_m.group(1), "--quote-bar")
        if quote_parts is not None:
            check_shorthand("--quote-bar", *quote_parts, what="引用条")
        spec_checked += 1

    bc_tok_m = re.search(r"控件边界\s*`(--[a-z0-9-]+)`", spec_35)
    bc_color_m = re.search(
        r"边界用\s*`(--[a-z0-9-]+)`\s*以满足\s*WCAG\s*1\.4\.11\s*的\s*≥\s*([\d.]+):1", spec_35
    )
    hair_w_m = re.search(r"(\d+)px\s+发丝线", spec_35)
    bc_token: str | None = None
    bc_color_token: str | None = None
    non_text_min: float | None = None
    if not bc_tok_m:
        spec_fail("spec §3.5 结构条款找不到「控件边界 --border-control」")
    if not bc_color_m:
        spec_fail("spec §3.5 结构条款找不到「边界用 --text-secondary ... WCAG 1.4.11 的 ≥3:1」")
    if not hair_w_m:
        spec_fail("spec §3.5 结构条款找不到「1px 发丝线」宽度声明")
    if bc_tok_m and bc_color_m and hair_w_m:
        bc_token = bc_tok_m.group(1)
        bc_color_token = bc_color_m.group(1)
        non_text_min = float(bc_color_m.group(2))
        check_shorthand(
            bc_token,
            float(hair_w_m.group(1)),
            "solid",
            f"var({bc_color_token})",
            "功能性控件边界",
        )
        spec_checked += 1

    # ⑤ 对比度门槛（spec §3.5「界面尺度」「色」「结构」）
    ts_m = re.search(r"`--text-secondary`\s*，\s*≥\s*([\d.]+):1", spec_35)
    surf_m = re.search(
        r"可读次要文本在\s*([a-z]+)/([a-z]+)\s*上对比度\s*≥\s*([\d.]+):1", spec_35
    )
    muted_m = re.search(r"`--muted`\s*，\s*≥\s*([\d.]+):1", spec_35)
    surfaces = ["--paper", "--shell"]
    text_min: float | None = None
    if surf_m:
        surfaces = [f"--{surf_m.group(1)}", f"--{surf_m.group(2)}"]
    if not ts_m:
        spec_fail("spec §3.5 色条款找不到「--text-secondary，≥N:1」阈值")
    if not surf_m:
        spec_fail("spec §3.5 界面尺度找不到「可读次要文本在 shell/paper 上对比度 ≥N:1」")
    if not muted_m:
        spec_fail("spec §3.5 色条款找不到「--muted，≥N:1」阈值")
    if ts_m:
        text_min = float(ts_m.group(1))
        if surf_m and abs(float(surf_m.group(3)) - text_min) > 1e-9:
            spec_fail(
                f"spec §3.5 次要文字门槛两处不一致：--text-secondary {text_min:g}:1 vs "
                f"可读次要文本 {surf_m.group(3)}:1"
            )

    if text_min is not None:
        ts_ratios: list[str] = []
        for theme in ("浅色", "深色"):
            raw_ts = theme_value(theme, "--text-secondary")
            if raw_ts is None:
                spec_fail(f"tokens.css {theme}块缺少 --text-secondary（spec §3.5 色）")
                continue
            for surf in surfaces:
                ratio = color_contrast(theme, raw_ts, surf)
                if ratio is None:
                    spec_fail(
                        f"{theme}档 --text-secondary 或 {surf} 无法解析为颜色"
                        f"（无法校验 ≥{text_min:g}:1）"
                    )
                    continue
                ts_ratios.append(f"{theme} {surf.lstrip('-')} {ratio:.2f}:1")
                if ratio < text_min:
                    spec_fail(
                        f"--text-secondary 在 {surf.lstrip('-')} 上对比度 {ratio:.2f}:1 < "
                        f"{text_min:g}:1（{theme}档）——spec §3.5 要求可读次要文本 ≥{text_min:g}:1"
                    )
        if ts_ratios:
            spec_contrast_notes.append(
                "--text-secondary " + "、".join(ts_ratios) + f"（≥{text_min:g}:1）"
            )
        spec_checked += 1

    if muted_m:
        muted_min = float(muted_m.group(1))
        muted_ratios: list[str] = []
        for theme in ("浅色", "深色"):
            raw_muted = theme_value(theme, "--muted")
            if raw_muted is None:
                spec_fail(f"tokens.css {theme}块缺少 --muted（spec §3.5 色）")
                continue
            for surf in ("--paper", "--shell"):
                ratio = color_contrast(theme, raw_muted, surf)
                if ratio is None:
                    spec_fail(
                        f"{theme}档 --muted 或 {surf} 无法解析为颜色"
                        f"（无法校验 ≥{muted_min:g}:1）"
                    )
                    continue
                muted_ratios.append(f"{theme} {surf.lstrip('-')} {ratio:.2f}:1")
                if ratio < muted_min:
                    spec_fail(
                        f"--muted 在 {surf.lstrip('-')} 上对比度 {ratio:.2f}:1 < "
                        f"{muted_min:g}:1（{theme}档）——spec §3.5 要求图标与装饰 ≥{muted_min:g}:1"
                    )
        if muted_ratios:
            spec_contrast_notes.append(
                "--muted " + "、".join(muted_ratios) + f"（≥{muted_min:g}:1）"
            )
        spec_checked += 1

    if non_text_min is not None and bc_token is not None:
        bc_ratios: list[str] = []
        for theme in ("浅色", "深色"):
            raw_bc = theme_value(theme, bc_token)
            if raw_bc is None:
                spec_fail(f"tokens.css {theme}块缺少 {bc_token}（spec §3.5 结构）")
                continue
            parts = shorthand_parts(raw_bc)
            if parts is None:
                continue  # 值漂移/缺失已由 check_shorthand 报
            border_color = parts[2]
            for surf in surfaces:
                ratio = color_contrast(theme, border_color, surf)
                if ratio is None:
                    spec_fail(
                        f"{theme}档 {bc_token} 边界色 {border_color!r} 或 {surf} 无法解析为颜色"
                        f"（无法校验 ≥{non_text_min:g}:1）"
                    )
                    continue
                bc_ratios.append(f"{theme} {surf.lstrip('-')} {ratio:.2f}:1")
                if ratio < non_text_min:
                    spec_fail(
                        f"{bc_token} 边界色在 {surf.lstrip('-')} 上对比度 {ratio:.2f}:1 < "
                        f"{non_text_min:g}:1（{theme}档）——spec §3.5 功能边界 WCAG 1.4.11 "
                        f"要求 ≥{non_text_min:g}:1"
                    )
        if bc_ratios:
            spec_contrast_notes.append(
                f"{bc_token} " + "、".join(bc_ratios) + f"（≥{non_text_min:g}:1）"
            )
        spec_checked += 1

    # ⑥ 焦点环（spec §3.5「界面尺度」：焦点环统一 2px --focus-color，--ink 派生）
    # spec 只给宽度与颜色 token；焦点环 token 名 --focus-outline 由 B38 / tokens.css 固定，
    # 宽度与颜色断言均从 spec 解析，避免把 2px / --focus-color 再次写死在脚本里。
    focus_m = re.search(r"焦点环统一\s*(\d+)px\s*`(--[a-z0-9-]+)`", spec_35)
    focus_base_m = re.search(r"焦点环统一[^\n]*?（\s*`(--[a-z0-9-]+)`\s*派生", spec_35)
    if not focus_m:
        spec_fail("spec §3.5 界面尺度找不到「焦点环统一 Npx --focus-color」")
    else:
        focus_w = float(focus_m.group(1))
        focus_color_token = focus_m.group(2)
        check_shorthand(
            "--focus-outline", focus_w, "solid", f"var({focus_color_token})", "焦点环"
        )
        spec_checked += 1
        if not focus_base_m:
            spec_fail("spec §3.5 界面尺度找不到「焦点环 --focus-color 由 --ink 派生」")
        else:
            focus_base_token = focus_base_m.group(1)
            for theme in ("浅色", "深色"):
                raw_fc = theme_value(theme, focus_color_token)
                if raw_fc is None:
                    spec_fail(
                        f"tokens.css {theme}块缺少 {focus_color_token}（spec §3.5 焦点环颜色）"
                    )
                    continue
                if not re.search(
                    rf"var\(\s*{re.escape(focus_base_token)}\s*\)", raw_fc
                ):
                    spec_fail(
                        f"{focus_color_token}={raw_fc!r} 未由 {focus_base_token} 派生"
                        f"（{theme}档）——spec §3.5 要求焦点环为 --ink 派生"
                    )
                if "--accent" in raw_fc:
                    spec_fail(
                        f"{focus_color_token}={raw_fc!r} 引用了 --accent（{theme}档）——"
                        f"spec §3.5 要求焦点环去朱砂、由 {focus_base_token} 派生"
                    )
            spec_checked += 1

        # 焦点环可见度：把 --focus-outline 的颜色（含 alpha）合成到各面后算对比度。
        if non_text_min is not None:
            focus_ratios: list[str] = []
            for theme in ("浅色", "深色"):
                raw_fo = theme_value(theme, "--focus-outline")
                parts = shorthand_parts(raw_fo) if raw_fo else None
                if parts is None:
                    continue  # 值漂移/缺失已由 check_shorthand 报
                focus_color_raw = parts[2]
                for surf in surfaces:
                    ratio = color_contrast(theme, focus_color_raw, surf)
                    if ratio is None:
                        spec_fail(
                            f"{theme}档 --focus-outline 颜色 {focus_color_raw!r} 或 {surf} "
                            f"无法解析为颜色（无法校验焦点环 ≥{non_text_min:g}:1）"
                        )
                        continue
                    focus_ratios.append(f"{theme} {surf.lstrip('-')} {ratio:.2f}:1")
                    if ratio < non_text_min:
                        spec_fail(
                            f"--focus-outline 叠在 {surf.lstrip('-')} 上有效对比度 "
                            f"{ratio:.2f}:1 < {non_text_min:g}:1（{theme}档）——"
                            f"spec §3.5 焦点环须可见（WCAG 1.4.11 非文本 ≥{non_text_min:g}:1）"
                        )
            if focus_ratios:
                spec_contrast_notes.append(
                    "--focus-outline " + "、".join(focus_ratios) + f"（≥{non_text_min:g}:1）"
                )
            spec_checked += 1


check_spec_35()
print(f"  spec §3.5 ↔ tokens.css 值级对拍：{spec_checked} 项已核对（规则 26）")
for _note in spec_contrast_notes:
    print(f"    · {_note}")

# ── 规则 27：随包字体族名必须在 tokens.css 的某个 --font-* 栈里 ───────────────
# v0.11.0 的实现把随包字体的族名写成 `Noto Serif SC`（@font-face / typst-template.typ /
# 随包文件名三处一致），而 `--font-prose` 栈里是 `Noto Serif CJK SC` —— 两个族名都不在
# 栈里，随包字体在屏内零消费，而 `font-display: swap` + 回退链让失败无任何可见信号。
# 单一来源是 `src/shell/bundledFonts.ts` 的 `BUNDLED_FONTS[].family`。
bundled_path = root / "src/shell/bundledFonts.ts"
bundled_checked = 0
if bundled_path.exists():
    bundled_src = bundled_path.read_text(encoding="utf-8")
    arr = re.search(r"BUNDLED_FONTS[^=]*=\s*\[(.*?)\];", bundled_src, re.S)
    families = re.findall(r'family:\s*"([^"]+)"', arr.group(1)) if arr else []
    stack_families: set[str] = set()
    for _name, value in re.findall(r"(--font-[a-z0-9-]+)\s*:\s*([^;]+);", tokens_css):
        stack_families |= set(re.findall(r'"([^"]+)"', value))
    for fam in families:
        bundled_checked += 1
        if fam not in stack_families:
            failures.append(
                f"规则 27 · 随包字体族名 {fam!r} 不在 tokens.css 的任何 --font-* 栈里"
                f"（随包字体在屏内零消费）"
            )
print(f"  随包字体族名对拍：{bundled_checked} 款已核对（规则 27）")

if failures:
    print(f"设计一致性检查失败：{len(failures)} 处")
    for f in failures:
        print(f"  - {f}")
    sys.exit(1)

print("设计一致性检查通过")
PYEOF
}

if [ "${1:-}" = "--self-test" ]; then
  echo "== 设计一致性检查自检"
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  mkdir -p "$TMP/src/design" "$TMP/src/shell" "$TMP/src/editor" "$TMP/src/app" "$TMP/scripts"

  # —— 一致态：主体必须通过 ——
  cat >"$TMP/src/design/tokens.css" <<'CSS'
:root,
[data-theme="light"] {
  --ink: #1b1a18;
  --paper: #fefdfb;
  --shell: #e6e2da;
  --raised: #f2f0ea;
  --hover: rgba(0, 0, 0, 0.15);
  --cursor-ring: inset 0 0 0 1px var(--text-secondary);
  --accent: #a8352a;
  --line: rgba(27, 26, 24, 0.2);
  --hairline: 1px solid var(--line);
  --border-control: 1px solid var(--text-secondary);
  --quote-bar: 2px solid var(--line);
  --muted: #827d75;
  --text-secondary: #57534c;
  --text-marker: #3a3835;
  --focus-color: color-mix(in srgb, var(--ink) 60%, transparent);
  --focus-outline: 2px solid var(--focus-color);
  --fs-12: 12px;
  --fs-13: 13px;
  --fs-14: 14px;
  --fs-prose: 17px;
  --fs-28: 28px;
  --fs-40: 40px;
  --sp-2: 8px;
  --radius-sm: 6px;
  --row-h: 32px;
  --topbar-h: 44px;
  --tab-min-w: 120px;
  --tab-max-w: 230px;
  --panel-tab-h: 38px;
  --statusbar-h: 30px;
  --icon-btn: 28px;
  --dur-fast: 120ms;
  --dur-base: 160ms;
  --dur-slow: 200ms;
  --dur-enter: 160ms;
  --dur-exit: 120ms;
  --dur-caret: 1200ms;
  --ease: ease-out;
  --ease-in: cubic-bezier(0.4, 0, 1, 1);
  --ease-caret: ease-in-out;
  --border: 1px solid var(--hairline);
  --fw-semibold: 600;
  --lh-relaxed: 1.5;
  --control-h: 30px;
  --sidebar-w: 272px;
  --panel-w: 264px;
}
[data-theme="dark"] {
  --ink: #ece8e0;
  --paper: #2a2b30;
  --shell: #17181a;
  --raised: #34353a;
  --hover: rgba(255, 255, 255, 0.08);
  --cursor-ring: inset 0 0 0 1px var(--text-secondary);
  --text-secondary: #b7b2a8;
  --text-marker: #ece8e0;
  --muted: #8d887f;
}
CSS
  cat >"$TMP/src/editor/renderMermaid.ts" <<'TS'
export const MERMAID_TOKEN_FALLBACK: Readonly<Record<string, string>> = {
  "--ink": "#1b1a18",
  "--line": "rgba(27, 26, 24, 0.2)",
};
TS
  # 规则 24 夹具：CALLOUT_TYPES 定义（3 处类型 + 2 处标签）
  cat >"$TMP/src/editor/dialect.ts" <<'TS'
export const CALLOUT_TYPES = ["note", "tip", "important", "warning", "caution", "quote"] as const;
TS
  mkdir -p "$TMP/crates/iris-core/src" "$TMP/crates/iris-core/tests"
  cat >"$TMP/crates/iris-core/src/parser.rs" <<'RS'
pub const CALLOUT_TYPES: [&str; 6] = ["note", "tip", "important", "warning", "caution", "quote"];
RS
  cat >"$TMP/crates/iris-core/tests/m3_corpus.rs" <<'RS'
const CALLOUT_TYPES: [&str; 6] = ["note", "tip", "important", "warning", "caution", "quote"];
const CALLOUT_LABELS: [&str; 6] = ["提示", "技巧", "重要", "警告", "注意", "引言"];
RS
  cat >"$TMP/src/editor/longformViews.ts" <<'TS'
const CALLOUT_LABELS: Record<string, string> = {
  note: "提示",
  tip: "技巧",
  important: "重要",
  warning: "警告",
  caution: "注意",
  quote: "引言",
};
TS
  # 规则 26 夹具：spec §3.5 值
  mkdir -p "$TMP/docs"
  cat >"$TMP/docs/spec.md" <<'MD'
> v0.48 · 2026-12-10 · 状态：冻结

### 3.5 视觉与排版契约「砚」

- **结构**：... 输入框 / 下拉 / 复选框 / 单选，边界用 `--text-secondary` 以满足 WCAG 1.4.11 的 ≥3:1。**边框一律走简写 token**——文档层与区域线 `--hairline`（`1px solid var(--line)`）、控件边界 `--border-control`、引用条 `--quote-bar`；**1px 发丝线只保留在文档层**。
- **界面尺度**：窗口顶栏 44px；文档标签**自适应宽度 120–230px**（标题溢出省略，完整路径在 `title`）；右栏 tab 38px；树行/文件行 32px；状态栏 30px；可交互图标按钮命中区 ≥24×24px。**侧栏 / 右栏缺省宽度以 `tokens.css` 的 `--sidebar-w`（272px）/ `--panel-w`（264px）为唯一来源**。Windows 窗口控制按钮占满顶栏内容高度（44px）。可读次要文本在 shell/paper 上对比度 ≥4.5:1；焦点环统一 2px `--focus-color`（`--ink` 派生，v0.11.0 去朱砂）。
- **界面字号**：六档，UI 基准 13px——12（kbd / 徽标 / 元信息 / 状态栏）、13（UI 基准：侧栏行、按钮、标签）、14（面板标题、列表强调）、17（正文）、28（空态标题 / 文档标题）、40（首次启动标题）。
- **正文**：
  - **引用**：左 2px `--quote-bar`（`2px solid var(--line)`）+ `--text-secondary` 文字 + 左内边距 `--sp-3`；不缩进、不加底色。
- **色**：次要文字（`--text-secondary`，≥4.5:1）、图标与装饰（`--muted`，≥3:1，**只给图标与装饰，不得作可读文字色**）。
- **动效**：时长与缓动一律走 token——`--dur-fast` / `--dur-base` / `--dur-slow`（对应 120 / 160 / 200ms）、`--dur-enter` / `--dur-exit`（进场 / 退场）、`--ease` / `--ease-in`；组件不得写字面量时长或缓动。进场 120–200ms ease-out。
- **光标与当前行**：光标闪烁必须是渐隐渐显（不得硬切 `steps(1)`），且尊重「减少动态效果」。
MD
  mkdir -p "$TMP/docs/design/mockups"
  cat >"$TMP/docs/design/mockups/shared.css" <<'CSS'
/* 设计资产夹具（规则 21）：token 真实、字号 ≥12px、断点在三档内 */
.side { width: var(--sidebar-w); color: var(--ink); font-size: 12px; }
.page { background: var(--page-bg); }
@media (max-width: 880px) { .side { width: 200px; } }
@media (max-width: 520px) { .side { display: none; } }
CSS
  cat >"$TMP/docs/design/direction-v0.9.html" <<'HTML'
<!doctype html><style>
:root { --page-bg: #f3f2f0; --sidebar-w: 272px; }
.side { width: var(--sidebar-w); background: var(--page-bg); font-size: 13px; }
</style>
HTML
  cat >"$TMP/src/app/App.tsx" <<'TSX'
export const useWidths = () => [
  loadNumberPref("sidebarWidth", 272, 160, 480),
  loadNumberPref("panelWidth", 264, 200, 420),
];
TSX
  cat >"$TMP/src/shell/breakpoints.ts" <<'TS'
export const NARROW_MAX = 880;
export const COMPACT_MAX = 520;
TS
  # 死 token 规则要求每个 token 都有消费点；规则 16 要求外壳不画 --line 结构线
  cat >"$TMP/src/app/App.module.css" <<'CSS'
@media (max-width: 880px) { .a { color: red; } }
@media (max-width: 520px) { .b { color: red; } }
.btn {
  min-width: 24px;
  min-height: 24px;
  min-height: var(--row-h);
  padding: var(--sp-2);
  font-size: var(--fs-13);
  border-radius: var(--radius-sm);
  border: var(--border);
  box-shadow: inset 0 -1px 0 var(--hairline);
  color: var(--text-secondary);
  cursor: pointer;
  /* 新 token 必须有消费点，否则规则 8（死 token）会拦——夹具与真实仓库同一标准 */
  height: var(--control-h);
  font-weight: var(--fw-semibold);
  line-height: var(--lh-relaxed);
  background: var(--paper);
}
.shell { background: var(--shell); }
/* 规则 20 的两个宽度 token 需要消费点（规则 8 禁死 token） */
.side { width: var(--sidebar-w); }
.panel { width: var(--panel-w); }
.marker {
  color: var(--text-marker);
}
.link {
  color: var(--accent);
}
.btn svg {
  color: var(--muted);
}
/* 规则 26 夹具：字号 token 消费点 */
.fs12 { font-size: var(--fs-12); }
.fs13 { font-size: var(--fs-13); }
.fs14 { font-size: var(--fs-14); }
.fsprose { font-size: var(--fs-prose); }
.fs28 { font-size: var(--fs-28); }
.fs40 { font-size: var(--fs-40); }
.durfast { transition-duration: var(--dur-fast); }
.durbase { transition-duration: var(--dur-base); }
.durslow { transition-duration: var(--dur-slow); }
/* 规则 26 夹具：焦点环 / 边框简写 / 尺度 / 缓动 token 的消费点（规则 8 禁死 token） */
.focusRing { outline: var(--focus-outline); }
.input { border: var(--border-control); }
.quote { border-left: var(--quote-bar); }
.topbar { height: var(--topbar-h); }
.tab { min-width: var(--tab-min-w); max-width: var(--tab-max-w); }
.panelTab { height: var(--panel-tab-h); }
.statusbar { height: var(--statusbar-h); }
.iconSize { width: var(--icon-btn); height: var(--icon-btn); }
.fade { transition: opacity var(--dur-fast) var(--ease); }
.fadeOut { animation: fadeOut var(--dur-exit) var(--ease-in); }
.caret { animation-timing-function: var(--ease-caret); }
CSS
  # 文档层发丝线的消费点（规则 16 白名单：数据表格行）
  cat >"$TMP/src/editor/editor.css" <<'CSS'
.cm-table td {
  border-bottom: var(--hairline);
}
CSS
  cat >"$TMP/src/shell/StatusBar.module.css" <<'CSS'
@media (max-width: 880px) { .c { color: red; } }
CSS
  # 规则 22 的正向消费点：外壳 hover 与外壳选中（白名单内）
  cat >"$TMP/src/shell/TopBar.module.css" <<'CSS'
.iconButton:hover:not(:disabled) { background: var(--hover); }
CSS
  cat >"$TMP/src/shell/FileTree.module.css" <<'CSS'
.selectedDoc { background: var(--raised); }
.selectedDoc:hover { background: var(--raised); box-shadow: var(--cursor-ring); }
.dbItemSelected { background: var(--raised); }
.dbItemSelected:hover { background: var(--raised); box-shadow: var(--cursor-ring); }
CSS
  # 图标按钮豁免夹具：14×14 视觉盒 + <Button size="icon">（组件保证 24×24 命中区）
  cat >"$TMP/src/shell/Icon.module.css" <<'CSS'
.chipRemove {
  width: 14px;
  height: 14px;
  cursor: pointer;
}
CSS
  cat >"$TMP/src/shell/motion.ts" <<'TS'
export const MOTION_TOKEN_FALLBACK: Readonly<Record<string, string>> = {
  "--dur-enter": "160ms",
  "--dur-exit": "120ms",
  "--dur-caret": "1200ms",
};
TS
  cat >"$TMP/src/shell/Icon.tsx" <<'TSX'
import styles from "./Icon.module.css";
export const Icon = () => <Button size="icon" className={styles.chipRemove} aria-label="移除" />;
TSX
  # 自检用存量债覆盖：空清单（真实清单的键指向仓库文件，在临时根上必然全部失效）
  printf '[]' >"$TMP/legacy-empty.json"

  fail=0
  if run_main "$TMP" "$TMP/legacy-empty.json" >/dev/null 2>&1; then
    echo "  ✓ 一致态通过"
  else
    echo "  ✗ 一致态应当通过却失败"
    run_main "$TMP" "$TMP/legacy-empty.json" || true
    fail=1
  fi

  # BSD sed（macOS）用 `-i ""`，GNU sed（Linux / Git Bash）会把 "" 当成脚本并报错；
  # 统一走临时文件 + mv，两边语义一致（自检必须能在两种 sed 下都跑）。
  sed_i() { # sed_i <sed 表达式> <文件>
    local expr="$1" file="$2"
    sed "$expr" "$file" >"$file.tmp" && mv "$file.tmp" "$file"
  }

  # expect_fail <说明> <改动函数> <期望失败关键字> [存量债 JSON]
  # v0.12.20 B7c：第 3 参数是**失败归属关键字**——run_main 非 0 还不够，输出里必须出现
  # 该关键字，否则可能是被别的规则判红而假通过（例如规则 23 的夹具被规则 16 拦下，
  # 旧实现只看非 0 就会报「✓ 被拦下」）。关键字要取自该规则报错文案本身。
  expect_fail() {
    local name="$1" mutate="$2" want="${3:?expect_fail 需要期望失败关键字}"
    local legacy="${4:-$TMP/legacy-empty.json}"
    local snap="$TMP/.snap"
    rm -rf "$snap"
    mkdir -p "$snap"
    # v0.9.0 S9：设计资产夹具在 $TMP/docs 下（规则 21），也要进快照，否则改动会累积
    cp -R "$TMP/src" "$snap/src"
    [ -d "$TMP/docs" ] && cp -R "$TMP/docs" "$snap/docs"
    eval "$mutate"
    local out=""
    if out=$(run_main "$TMP" "$legacy" 2>&1); then
      echo "  ✗ ${name}：应当失败却通过"
      fail=1
    elif [[ "$out" != *"$want"* ]]; then
      echo "  ✗ ${name}：被拦下但失败归属不符（输出里没有「${want}」——可能被别的规则判红）"
      printf '%s\n' "$out" | sed 's/^/      /' | tail -n 8
      fail=1
    else
      echo "  ✓ $name 被拦下"
    fi
    rm -rf "$TMP/src" "$TMP/docs"
    cp -R "$snap/src" "$TMP/src"
    [ -d "$snap/docs" ] && cp -R "$snap/docs" "$TMP/docs"
    rm -rf "$snap"
  }

  expect_fail "mermaid 兜底值漂移" \
    'sed_i "s/--ink: #1b1a18/--ink: #000000/" "$TMP/src/design/tokens.css"' \
    "兜底值与 tokens.css 不一致"
  expect_fail "未登记断点" \
    'printf "@media (max-width: 700px) { .d { color: red; } }\n" >>"$TMP/src/app/App.module.css"' \
    "未登记断点"
  expect_fail "字面量 font-size" \
    'sed_i "s/font-size: var(--fs-13);/font-size: 12px;/" "$TMP/src/app/App.module.css"' \
    "含字面量"
  expect_fail "字面量 padding" \
    'sed_i "s/padding: var(--sp-2);/padding: 8px;/" "$TMP/src/app/App.module.css"' \
    "含字面量"
  expect_fail "字面量 border-radius" \
    'sed_i "s/border-radius: var(--radius-sm);/border-radius: 4px;/" "$TMP/src/app/App.module.css"' \
    "含字面量"
  expect_fail "未定义的自定义属性" \
    'sed_i "s/color: var(--text-secondary);/color: var(--danger, red);/" "$TMP/src/app/App.module.css"' \
    "引用未定义的自定义属性"
  expect_fail "--muted 作文字色" \
    'sed_i "s/color: var(--text-secondary);/color: var(--muted);/" "$TMP/src/app/App.module.css"' \
    "用 --muted 作 color"
  expect_fail "热区 < 24×24" \
    'sed_i "s/min-width: 24px;/min-width: 16px;/" "$TMP/src/app/App.module.css"' \
    "未给 ≥24×24 命中区"
  # —— v0.5.2 新增负向断言 ——
  expect_fail "发丝类字面量 outline: 2px（HAIRLINE_PROPS 此前是死代码）" \
    'printf ".focus { outline: 2px solid red; }\n" >>"$TMP/src/app/App.module.css"' \
    "含字面量"
  expect_fail "发丝类字面量 border-left: 3px" \
    'printf ".bar { border-left: 3px solid red; }\n" >>"$TMP/src/app/App.module.css"' \
    "含字面量"
  expect_fail "负 px 字面量 margin: -4px（PX_RE 负向先行漏检）" \
    'printf ".pull { margin: -4px; }\n" >>"$TMP/src/app/App.module.css"' \
    "含字面量"
  expect_fail "TS 侧引用未定义的自定义属性（规则 4 此前只扫 CSS）" \
    'printf "export const s = { color: \"var(--nope)\" };\n" >>"$TMP/src/shell/breakpoints.ts"' \
    "引用未定义的自定义属性"
  expect_fail "死 token（定义但零消费）" \
    'printf "  --z-modal: 50;\n" >>"$TMP/src/design/tokens.css"' \
    "死 token"
  expect_fail "标记与注释染色不可区分（规则 13）" \
    'sed_i "s|--text-marker: #3a3835;|--text-marker: #5f5b55;|" "$TMP/src/design/tokens.css"' \
    "对比度"
  expect_fail "标记色为派生值（规则 13）" \
    'sed_i "s|--text-marker: #3a3835;|--text-marker: color-mix(in srgb, var(--ink) 35%, var(--text-secondary));|" "$TMP/src/design/tokens.css"' \
    "必须是字面色值"
  expect_fail "存量债清单腐化（条目已失效）" \
    ':' \
    "LEGACY_ALLOW 条目已失效" \
    "$(printf '[["src/app/App.module.css",".btn","border","1px solid var(--hairline)","自检：故意失效"]]' >"$TMP/legacy-stale.json"; printf '%s' "$TMP/legacy-stale.json")"

  # —— v0.5.2 新增正向断言：发丝线 1px / -1px 与存量债豁免必须放行 ——
  expect_pass() {
    local name="$1" mutate="$2" legacy="${3:-$TMP/legacy-empty.json}"
    local snap="$TMP/.snap"
    rm -rf "$snap"
    mkdir -p "$snap"
    cp -R "$TMP/src" "$snap/src"
    # v0.12.20 B7c：docs 也要快照/还原——此前的 expect_pass 只快照 src，一条往
    # docs/design/mockups/shared.css 追加内容的夹具会污染后续所有用例（规则 21）。
    [ -d "$TMP/docs" ] && cp -R "$TMP/docs" "$snap/docs"
    eval "$mutate"
    if run_main "$TMP" "$legacy" >/dev/null 2>&1; then
      echo "  ✓ $name 放行"
    else
      echo "  ✗ ${name}：应当放行却失败"
      run_main "$TMP" "$legacy" || true
      fail=1
    fi
    rm -rf "$TMP/src" "$TMP/docs"
    cp -R "$snap/src" "$TMP/src"
    [ -d "$snap/docs" ] && cp -R "$snap/docs" "$TMP/docs"
    rm -rf "$snap"
  }

  expect_fail "未用组件的 14×14 图标按钮（组件豁免只覆盖 size=\"icon\"）" \
    'sed_i "s/<Button size=\"icon\" className={styles.chipRemove} aria-label=\"移除\" \/>/<span className={styles.chipRemove} \/>/" "$TMP/src/shell/Icon.tsx"' \
    "未给 ≥24×24 命中区"

  expect_fail "相邻面差 < 1.2:1（规则 14）" \
    'sed_i "s/--shell: #e6e2da/--shell: #f7f4ee/" "$TMP/src/design/tokens.css"' \
    "相邻面"
  expect_fail "hover 可见度 < 1.15:1（规则 15）" \
    'sed_i "s/--hover: rgba(0, 0, 0, 0.15)/--hover: rgba(255, 255, 255, 0.08)/" "$TMP/src/design/tokens.css"' \
    "hover 叠在"
  expect_fail "字号 token < 12px（规则 17）" \
    'sed_i "s/--fs-12: 12px/--fs-12: 11px/" "$TMP/src/design/tokens.css"' \
    "规则 17"
  expect_fail "状态 token 派生自 --accent（规则 18）" \
    'sed_i "s|--hover: rgba(0, 0, 0, 0.15)|--hover: color-mix(in srgb, var(--accent) 4%, transparent)|" "$TMP/src/design/tokens.css"' \
    "规则 18"
  expect_fail "外壳结构线用 --line（规则 16）" \
    'printf ".side { border-bottom: var(--line); }\n" >>"$TMP/src/app/App.module.css"' \
    "规则 16"
  # 规则 16 对 src/editor/ 整目录跳过，所以白名单要在**外壳**文件里验：
  # `.cm-table th` 命中 CHROME_LINE_OK，规则 19 也要求它用简写 token（--hairline）。
  expect_pass "数据表格行发丝线放行（规则 16 白名单）" \
    'printf ".cm-table th { border-bottom: var(--hairline); }\n" >>"$TMP/src/shell/StatusBar.module.css"'
  # —— v0.47：区域线白名单 + 三个漏洞（ADR-0033）——
  expect_fail "外壳结构线用 --hairline（规则 16 漏洞①：原正则不匹配 --hairline）" \
    'printf ".side { border-bottom: var(--hairline); }\n" >>"$TMP/src/app/App.module.css"' \
    "规则 16"
  expect_pass "区域线白名单放行（规则 16）" \
    'printf ".bar { border-bottom: var(--hairline); }\n" >>"$TMP/src/shell/StatusBar.module.css"'
  expect_fail "区域线用更重的线（规则 16：区域线必须 --hairline）" \
    'printf ".bar { border-bottom: var(--border-control); }\n" >>"$TMP/src/shell/StatusBar.module.css"' \
    "规则 16"
  expect_fail "background 画外壳线（规则 16 漏洞②）" \
    'printf ".side { height: 1px; background: var(--line); }\n" >>"$TMP/src/app/App.module.css"' \
    "规则 16"
  expect_pass "树父子引导竖线放行（规则 16）" \
    'printf ".kids::before { width: 2px; background: var(--line); }\n" >>"$TMP/src/shell/StatusBar.module.css"'
  expect_fail "字面色值 1px 边框（规则 16 漏洞③）" \
    'printf ".side { border-bottom: 1px solid #d0ccc4; }\n" >>"$TMP/src/app/App.module.css"' \
    "规则 16"
  expect_fail "边框字面量 1px solid var(--hairline)（规则 9）" \
    'printf ".b { border: 1px solid var(--hairline); }\n" >>"$TMP/src/app/App.module.css"' \
    "边框必须走 var(--hairline)"
  expect_fail "字面量 font-weight（规则 10）" \
    'printf ".b { font-weight: 600; }\n" >>"$TMP/src/app/App.module.css"' \
    "font-weight 必须走"
  expect_fail "字面量 line-height（规则 11）" \
    'printf ".b { line-height: 1.7; }\n" >>"$TMP/src/app/App.module.css"' \
    "line-height 必须走"
  expect_fail "字面量控件高 28px（规则 12）" \
    'printf ".b { height: 28px; }\n" >>"$TMP/src/app/App.module.css"' \
    "控件高必须走"
  expect_pass "line-height 0 / 1 豁免（规则 11）" \
    'printf ".b { line-height: 0; } .c { line-height: 1; }\n" >>"$TMP/src/app/App.module.css"'
  expect_pass "1px dashed 落区虚线放行（规则 9 只管 1px solid；规则 16 白名单含 .emptyColumn）" \
    'printf ".emptyColumn { border: 1px dashed var(--hairline); }\n" >>"$TMP/src/app/App.module.css"'
  # v0.47：虚线是功能性的（落区），但**位置**仍受规则 16 白名单约束——白名单外画虚线照样拦
  expect_fail "白名单外的 1px dashed（规则 16：虚线不是结构线，但位置仍受约束）" \
    'printf ".b { border: 1px dashed var(--hairline); }\n" >>"$TMP/src/app/App.module.css"' \
    "规则 16"
  # —— 规则 19：border 简写只给颜色 = 隐形边框（v0.9.0 S3 的真实缺陷）——
  # 放在 src/editor/ 下：规则 16 整目录跳过，只有规则 19 能拦它。
  # —— v0.10.1 新增：规则 16b / 22 / 4b ——
  # 注意：v0.10.2 起 16b 主动豁免状态选择器（`aria-selected` 等是动态指示线，不是静态
  # 结构线）；夹具须用**非状态**属性才能命中 16b 本体。旧夹具用 `aria-selected`，其实
  # 只是被规则 7 的 `2px` 字面量判红（新加的失败归属关键字断言把它揪了出来）。
  expect_fail "border-*-color 在 2px 基线边框上画结构线（规则 16b）" \
    'printf ".tab { border-bottom: 2px solid transparent; }\n.tab[data-probe=\"1\"] { border-bottom-color: var(--ink); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"' \
    "规则 16b"
  expect_fail "纸面 hover 用 --hover（规则 22）" \
    'printf ".paperRow:hover { background: var(--hover); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"' \
    "规则 22"
  expect_fail "纸面选中用 --raised（规则 22）" \
    'printf ".paperSel { background: var(--raised); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"' \
    "规则 22"
  expect_fail "TS 侧纸面用 --raised（规则 22 TS）" \
    'printf "export const theme = {\n  \".cm-paper-probe\": {\n    backgroundColor: \"var(--raised)\"\n  }\n};\n" >>"$TMP/src/shell/breakpoints.ts"' \
    "规则 22"
  expect_fail "tokens.css 之外定义全局 token（规则 4b）" \
    'printf ":root { --my-global: #123456; }\n" >>"$TMP/src/app/App.module.css"' \
    "规则 4b"
  expect_pass "1px 控件边框换色放行（规则 16b 只判 ≥2px 结构线）" \
    'printf ".chip { border: 1px solid var(--line); }\n.chip:hover { border-color: var(--text-secondary); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"'
  expect_pass "外壳 hover 放行（规则 22 白名单）" \
    'printf ".iconButton:focus-visible { background: var(--hover); }\n" >>"$TMP/src/shell/TopBar.module.css"'
  expect_fail "选中项 hover 零反馈（规则 23）" \
    'printf ".item[data-current=\"true\"] { background: var(--raised); }\n.item[data-current=\"true\"]:hover { box-shadow: none; }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"' \
    "规则 23"
  # —— v0.12.20 B7c：规则 23 级联安全判据的负向夹具（每条都校验失败归属关键字）——
  # 新 marker：`.selected` / `[aria-selected="true"]` / `[data-active="true"]`——旧
  # SELECTED_MARKERS 只认 3 个标记，这三种此前完全不进检查面。
  expect_fail "新 marker .selected 缺 hover 反馈（规则 23）" \
    'printf ".selected { background: var(--shell); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"' \
    "规则 23"
  expect_fail "新 marker [aria-selected=true] 缺 hover 反馈（规则 23）" \
    'printf ".tab[aria-selected=\"true\"] { background: var(--shell); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"' \
    "规则 23"
  expect_fail "新 marker [data-active=true] 缺 hover 反馈（规则 23）" \
    'printf ".tabShell[data-active=\"true\"] { background: var(--shell); }\n" >>"$TMP/src/shell/TopBar.module.css"' \
    "规则 23"
  # 「通用 hover 覆盖选中底色」= FileTree 现状：.dbItem:hover 与选中底色竞争，
  # 选中 hover 只加 box-shadow、不重申底色 → hover 时底色其实是 --hover 而非 --raised。
  expect_fail "通用 hover 覆盖选中底色（FileTree 现状，规则 23）" \
    'printf ".probe:hover { background: var(--shell); }\n.probe-selected { background: var(--raised); }\n.probe-selected:hover { box-shadow: var(--cursor-ring); }\n" >>"$TMP/src/shell/FileTree.module.css"' \
    "规则 23"
  expect_fail "选中 hover 只加 box-shadow 不重申底色（规则 23）" \
    'printf ".tone-selected { background: var(--raised); }\n.tone-selected:hover { box-shadow: var(--cursor-ring); }\n" >>"$TMP/src/shell/FileTree.module.css"' \
    "规则 23"
  expect_fail "选中 hover 重申底色但无可见反馈（规则 23）" \
    'printf ".flat-selected { background: var(--raised); }\n.flat-selected:hover { background: var(--raised); box-shadow: none; }\n" >>"$TMP/src/shell/FileTree.module.css"' \
    "规则 23"
  expect_fail "H 之后同 base 通用 hover 再改 background（规则 23 判据 3）" \
    'printf ".late-selected { background: var(--raised); }\n.late-selected:hover { background: var(--raised); box-shadow: var(--cursor-ring); }\n.late:hover { background: var(--shell); }\n" >>"$TMP/src/shell/FileTree.module.css"' \
    "规则 23"
  expect_fail "base + :hover 不算 R 的 H（规则 23 收紧）" \
    'printf ".baseonly-selected { background: var(--raised); }\n.baseonly:hover { background: var(--raised); box-shadow: var(--cursor-ring); }\n" >>"$TMP/src/shell/FileTree.module.css"' \
    "规则 23"
  # 选中态靠 color 表达（无 background）也必须被识别为 R，不能跳过。
  expect_fail "选中态靠 color 表达（无 background）仍须被识别（规则 23）" \
    'printf ".tone[data-current=\"true\"] { color: var(--ink); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"' \
    "规则 23"
  # 正向：R 有底色、H 显式重申同值底色 + 可见反馈。
  expect_pass "选中 hover 显式重申底色 + box-shadow 反馈放行（规则 23）" \
    'printf ".ok-selected { background: var(--raised); }\n.ok-selected:hover { background: var(--raised); box-shadow: var(--cursor-ring); }\n" >>"$TMP/src/shell/FileTree.module.css"'
  expect_pass "无底色选中态 hover 有可见反馈放行（规则 23）" \
    'printf ".ok-tone[aria-selected=\"true\"] { color: var(--ink); }\n.ok-tone[aria-selected=\"true\"]:hover { box-shadow: var(--cursor-ring); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"'
  # CodeMirror 内部 `cm-*` 呈现类豁免（spec §3.5「搜索命中属可跳转的引用」）：
  # `.cm-searchMatch-selected` 的朱砂底反白不是应用「选中项 = --raised 面」语言。
  expect_pass "CodeMirror 内部 cm-* 选中类豁免（规则 23）" \
    'printf ".cm-editor .cm-searchMatch.cm-searchMatch-selected { background-color: var(--accent); }\n" >>"$TMP/src/editor/editor.css"'
  expect_pass "组件局部变量放行（规则 4b 只判 :root/html/body）" \
    'printf ".row { --depth: 0; padding-left: calc(var(--sp-2) * var(--depth)); }\n" >>"$TMP/src/shell/BacklinksPanel.module.css"'
  expect_fail "border 简写只给颜色（规则 19）" \
    'printf ".x { border-bottom: var(--line); }\n" >>"$TMP/src/editor/editor.css"' \
    "规则 19"
  expect_pass "border 简写 token 放行（规则 19）" \
    'printf ".x { border-bottom: var(--hairline); }\n" >>"$TMP/src/editor/editor.css"'
  expect_fail "TS border 简写只给颜色（规则 19）" \
    'printf "export const T = { border: \"var(--line)\" };\n" >>"$TMP/src/shell/motion.ts"' \
    "规则 19"
  expect_fail "侧栏缺省宽度与 token 不一致（规则 20）" \
    'sed_i "s/loadNumberPref(\"sidebarWidth\", 272/loadNumberPref(\"sidebarWidth\", 260/" "$TMP/src/app/App.tsx"' \
    "规则 20"
  # —— 规则 21：设计资产与实现脱节 ——
  expect_fail "设计资产引用不存在的 token（规则 21）" \
    'printf ".x { color: var(--well); }\n" >>"$TMP/docs/design/mockups/shared.css"' \
    "规则 21"
  expect_fail "设计资产出现 <12px 字号（规则 21）" \
    'printf ".x { font-size: 11px; }\n" >>"$TMP/docs/design/mockups/shared.css"' \
    "规则 21"
  expect_fail "mockup 断点不在 spec 三档内（规则 21）" \
    'printf "@media (max-width: 900px) { .x { color: red; } }\n" >>"$TMP/docs/design/mockups/shared.css"' \
    "规则 21"
  expect_pass "演示页自身 --page- 前缀 token 放行（规则 21）" \
    'printf ".x { background: var(--page-bg); }\n" >>"$TMP/docs/design/mockups/shared.css"'

  expect_pass "发丝线 1px / -1px 放行（边框走 --border，负向发丝线仍豁免）" \
    'printf ".hair { border-top: var(--border); box-shadow: inset 0 -1px 0 var(--hairline); }\n" >>"$TMP/src/app/App.module.css"'
  expect_pass "存量债具名豁免放行" \
    'printf ".legacy { outline: 2px solid red; }\n" >>"$TMP/src/app/App.module.css"' \
    "$(printf '[["src/app/App.module.css",".legacy","outline","2px solid red","自检：具名豁免"]]' >"$TMP/legacy-ok.json"; printf '%s' "$TMP/legacy-ok.json")"

  # —— 规则 24：CALLOUT_TYPES 5 处对拍 ——
  expect_fail "CALLOUT_TYPES 漂移（规则 24：dialect.ts 与 parser.rs 不一致）" \
    'sed_i "s/\"quote\"/\"citation\"/" "$TMP/src/editor/dialect.ts"' \
    "规则 24"
  expect_pass "CALLOUT_TYPES 一致态放行（规则 24）" \
    'true'

  # —— 规则 26：spec §3.5 值级对拍 ——
  expect_fail "字号 token 值漂移（规则 26：--fs-13 不是 13px）" \
    'sed_i "s/--fs-13: 13px/--fs-13: 14px/" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_pass "spec §3.5 值一致态放行（规则 26）" \
    'true'
  # v0.12.20 B44/G5：真正解析 docs/spec.md §3.5（不再对拍脚本硬编码基线）
  expect_fail "spec §3.5 字号漂移（规则 26：spec 改 17（正文）→18，tokens 未改）" \
    'sed_i "s|17（正文）|18（正文）|" "$TMP/docs/spec.md"' \
    "规则 26"
  expect_fail "spec §3.5 动效漂移（规则 26：spec 改 160→180ms，tokens 未改）" \
    'sed_i "s|120 / 160 / 200ms|120 / 180 / 200ms|" "$TMP/docs/spec.md"' \
    "规则 26"
  expect_fail "spec §3.5 右栏 tab 38px 漂移（规则 26：tokens 未改）" \
    'sed_i "s|tab 38px|tab 36px|" "$TMP/docs/spec.md"' \
    "规则 26"
  expect_fail "spec §3.5 标签宽度 120–230px 漂移（规则 26：tokens 未改）" \
    'sed_i "s|120–230px|110–230px|" "$TMP/docs/spec.md"' \
    "规则 26"
  expect_fail "spec §3.5 侧栏宽度 272px 漂移（规则 26：tokens/App 未改）" \
    'sed_i "s|272px|260px|" "$TMP/docs/spec.md"' \
    "规则 26"
  expect_fail "spec §3.5 焦点环 2px 漂移（规则 26：tokens 未改）" \
    'sed_i "s|焦点环统一 2px|焦点环统一 1px|" "$TMP/docs/spec.md"' \
    "规则 26"
  expect_fail "spec §3.5 次要文字门槛漂移（规则 26：4.5→8:1，tokens 未改）" \
    'sed_i "s|≥4.5:1|≥8:1|g" "$TMP/docs/spec.md"' \
    "规则 26"
  expect_fail "spec §3.5 非文本门槛漂移（规则 26：3→8:1，tokens 未改）" \
    'sed_i "s|WCAG 1.4.11 的 ≥3:1|WCAG 1.4.11 的 ≥8:1|" "$TMP/docs/spec.md"' \
    "规则 26"
  expect_fail "spec §3.5 小节缺失（规则 26 只解析 §3.5，不做全文子串检查）" \
    'sed_i "s|### 3.5 |### 3.6 |" "$TMP/docs/spec.md"' \
    "规则 26"
  # v0.12.20 B38：值级检查（规则 4/8 此前只查名字）
  expect_fail "动效 --dur-enter 超出 spec 的 120–200ms 窗口（规则 26）" \
    'sed_i "s|--dur-enter: 160ms|--dur-enter: 400ms|" "$TMP/src/design/tokens.css"; sed_i "s|\"--dur-enter\": \"160ms\"|\"--dur-enter\": \"400ms\"|" "$TMP/src/shell/motion.ts"' \
    "规则 26"
  expect_fail "动效 --dur-base 值漂移（规则 26：spec 160ms / tokens 200ms）" \
    'sed_i "s|--dur-base: 160ms|--dur-base: 200ms|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "动效 --ease 不是 spec 的 ease-out（规则 26）" \
    'sed_i "s|--ease: ease-out|--ease: ease-in|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "光标缓动 --ease-caret 为 steps(1) 硬切（规则 26）" \
    'sed_i "s|--ease-caret: ease-in-out|--ease-caret: steps(1)|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "界面尺度 --panel-tab-h 不是 spec 的 38px（规则 26）" \
    'sed_i "s|--panel-tab-h: 38px|--panel-tab-h: 36px|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "界面尺度 --tab-max-w 不是 spec 的 230px（规则 26）" \
    'sed_i "s|--tab-max-w: 230px|--tab-max-w: 240px|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "界面尺度 --topbar-h 不是 spec 的 44px（规则 26）" \
    'sed_i "s|--topbar-h: 44px|--topbar-h: 40px|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "界面尺度 --row-h 不是 spec 的 32px（规则 26）" \
    'sed_i "s|--row-h: 32px|--row-h: 30px|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "图标按钮 --icon-btn < 命中区下限 24px（规则 26）" \
    'sed_i "s|--icon-btn: 28px|--icon-btn: 20px|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "边框简写 --hairline 值漂移（规则 26）" \
    'sed_i "s|--hairline: 1px solid var(--line)|--hairline: 2px solid var(--line)|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "引用条 --quote-bar 值漂移（规则 26）" \
    'sed_i "s|--quote-bar: 2px solid var(--line)|--quote-bar: 1px solid var(--line)|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "控件边界 --border-control 用了 --line 而非 --text-secondary（规则 26）" \
    'sed_i "s|--border-control: 1px solid var(--text-secondary)|--border-control: 1px solid var(--line)|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "控件边界 --border-control 线宽不是 spec 的 1px（规则 26）" \
    'sed_i "s|--border-control: 1px solid var(--text-secondary)|--border-control: 2px solid var(--text-secondary)|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "控件边界 --border-control 对比度 < 3:1（规则 26）" \
    'sed_i "s|--border-control: 1px solid var(--text-secondary)|--border-control: 1px solid #9a958c|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "--text-secondary 对比度 < 4.5:1（规则 26）" \
    'sed_i "s|--text-secondary: #57534c|--text-secondary: #7a756d|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "--muted 对比度 < 3:1（规则 26）" \
    'sed_i "s|--muted: #827d75|--muted: #a8a39a|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "焦点环 --focus-outline 不是 spec 的 2px（规则 26）" \
    'sed_i "s|--focus-outline: 2px solid var(--focus-color)|--focus-outline: 1px solid var(--focus-color)|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "焦点环 --focus-color 未由 --ink 派生（规则 26）" \
    'sed_i "s|--focus-color: color-mix(in srgb, var(--ink) 60%, transparent)|--focus-color: #1b1a18|" "$TMP/src/design/tokens.css"' \
    "规则 26"
  expect_fail "焦点环 --focus-outline 叠面可见度 < 3:1（规则 26）" \
    'sed_i "s|var(--ink) 60%, transparent|var(--ink) 10%, transparent|" "$TMP/src/design/tokens.css"' \
    "规则 26"

  # —— 规则 8b：setProperty 写入的 token 必须有 CSS var() 消费者 ——
  # v0.11.4 新增：设置面板的「段首缩进」开关写入 --paragraph-indent 却零 CSS 消费者，
  # 而规则 8 的消费面把 TS 字符串字面量也算消费，故一路全绿。
  expect_fail "setProperty 写入的 token 无 CSS 消费者（规则 8b）" \
    'printf "\nexport const probe = () => document.documentElement.style.setProperty(\"--probe-dead\", \"1\");\n" >>"$TMP/src/editor/dialect.ts"' \
    "setProperty 写入的"
  expect_pass "setProperty 写入的 token 有 CSS 消费者（规则 8b）" \
    'printf "\nexport const probe = () => document.documentElement.style.setProperty(\"--probe-live\", \"1\");\n" >>"$TMP/src/editor/dialect.ts"; printf "\n:root { --probe-live: 1px; }\n.probe { width: var(--probe-live); }\n" >>"$TMP/src/design/tokens.css"'

  # —— 规则 27：随包字体族名必须在 --font-* 栈里 ——
  # 夹具树本身没有 bundledFonts.ts（规则 27 跳过）；两条夹具各写一份进去。
  # 正向夹具同时补上 --font-prose 的定义与一个 var() 消费者，避免撞上规则 8（死 token）。
  expect_fail "随包字体族名不在 --font-* 栈里（规则 27）" \
    'printf "export const BUNDLED_FONTS = [{ family: \"Probe Serif\", file: \"p.ttf\" }];\n" >"$TMP/src/shell/bundledFonts.ts"' \
    "规则 27"
  expect_pass "随包字体族名在 --font-* 栈里（规则 27）" \
    'printf "export const BUNDLED_FONTS = [{ family: \"Probe Serif\", file: \"p.ttf\" }];\n" >"$TMP/src/shell/bundledFonts.ts"; printf "\n:root { --font-prose: \"Probe Serif\", serif; }\n.probe { font-family: var(--font-prose); }\n" >>"$TMP/src/design/tokens.css"'

  if [ "$fail" -ne 0 ]; then
    echo "设计一致性检查自检失败"
    exit 1
  fi
  echo "设计一致性检查自检通过"
  exit 0
fi

echo "== 设计一致性检查"
run_main "${1:-$ROOT}"
