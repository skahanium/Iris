#!/usr/bin/env bash
# 设计一致性检查：仓库内「两处各写一遍、必须一致」的值，以及组件样式的 token 纪律。
#
# 1. mermaid themeVariables 的 jsdom 兜底表 vs tokens.css 浅色值
#    （jsdom 不解析自定义属性，mermaidThemeVariables() 在测试里只能拿兜底值；
#     tokens.css 改了色值而兜底表没跟，测试仍绿但真实渲染与基线不符。）
# 2. 响应式断点：breakpoints.ts 的 JS 常量 vs 各 CSS module 的 @media 字面量
#    （CSS 无法读 JS 常量、@media 也不支持自定义属性，两边只能各写字面量。）
# 3. 组件样式不得出现字面量 font-size / border-radius / padding / margin / gap
# 4. 不得引用 tokens.css 未定义的自定义属性（拦住 --danger 这类死 token）
# 5. --muted 不得作 color 值或被 color 消费的中间变量（tokens.css:38「只留给图标与装饰」）
# 6. 可交互控件（cursor: pointer）热区不得 < 24×24，除非有伪元素外扩
#
# 3–6 是 S3.5 建立、S4/S5/S6 各自复发的硬纪律：三态约定、--muted 不当正文、热区
# 24×24、token 纪律此前只靠人工评审把关，没有门禁——所以 S4（figure 状态、quote
# 标签色、脚注热区）、S5（--danger 死 token、表格无 hover/cursor）、S6（--muted
# 回归、ExportDialog 零 token）各复发一次。
#
# 为什么不在 src/ 里做：需要读文件（node:fs），而 check-boundaries R2 禁止
# src/ 内出现 node:* 导入（测试文件也不豁免）；vitest 的 CSS 处理又把 `?raw`
# 桩成空串。这类「仓库一致性」本就该在 scripts/ 里跑。
#
# 用法：bash scripts/check-design-consistency.sh [--self-test | <root>]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"

run_main() { # run_main <root>
  "$PY" - "$1" <<'PYEOF'
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
failures: list[str] = []


def norm(value: str) -> str:
    return re.sub(r"\s+", " ", value).strip()


def report(rel: str, line_no: int, msg: str) -> None:
    failures.append(f"{rel}:{line_no} {msg}")


# ── 1) mermaid 兜底表 vs tokens.css 浅色块 ──────────────────────────────
tokens_path = root / "src/design/tokens.css"
tokens_css = tokens_path.read_text(encoding="utf-8")
start = tokens_css.index(':root,\n[data-theme="light"]')
open_brace = tokens_css.index("{", start)
close_brace = tokens_css.index("\n}", open_brace)
light_block = tokens_css[open_brace + 1 : close_brace]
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
        rel = str(path.relative_to(root))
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

# ── 3–6) 组件样式 token 纪律 ───────────────────────────────────────────
# tokens.css 是色 / 字 / 间距 / 动效的唯一来源；组件只消费变量，不写死数值。
#
# 白名单（其余 px 字面量一律违规）：
#   - 相对单位 em/rem/%/vh/vw/ch/vmin/vmax/fr
#   - 0 / auto / inherit / initial / unset / none
#   - var() / calc() / min() / max() / clamp() 内部
#   - border / border-*-width / outline / box-shadow 的 1px（发丝线）
#   - border-radius 的 50%（脏标记圆点）
REL_UNITS = ("em", "rem", "%", "vh", "vw", "ch", "vmin", "vmax", "fr")
FUNC_RE = re.compile(r"\b(?:var|calc|min|max|clamp)\([^()]*\)")
PX_RE = re.compile(r"(?<![\w.-])(\d+(?:\.\d+)?)px\b")
HAIRLINE_PROPS = ("border", "border-width", "border-top", "border-right", "border-bottom",
                  "border-left", "border-top-width", "border-right-width",
                  "border-bottom-width", "border-left-width", "outline", "box-shadow")
# 属性 → 允许的额外字面量
EXTRA_ALLOW = {"border-radius": {"50"}}

# 已知 --muted 合规用途：图标 / 装饰线 / 禁用态（docs/design/README.md:83）
MUTED_OK_SELECTOR = re.compile(r"(?::disabled|\.caret|\.caretSpacer|svg|\.outlineToggle|icon|Icon)")

css_paths = sorted(root.glob("src/**/*.css"))
ts_paths = sorted(list(root.glob("src/**/*.ts")) + list(root.glob("src/**/*.tsx")))

literal_hits = 0
undefined_hits = 0
muted_hits = 0
hotzone_hits = 0
interactive_checked = 0

# 已定义的自定义属性全集（浅色 + 深色 + 局部定义）
all_defined = set(re.findall(r"(--[a-z0-9-]+)\s*:", tokens_css))
for path in css_paths:
    all_defined |= set(re.findall(r"(--[a-z0-9-]+)\s*:", path.read_text(encoding="utf-8")))


def strip_funcs(value: str) -> str:
    """去掉 var()/calc() 等函数调用，只留裸字面量。"""
    prev = None
    while prev != value:
        prev = value
        value = FUNC_RE.sub("", value)
    return value


def check_value(rel: str, line_no: int, prop: str, value: str) -> int:
    """返回该声明的违规 px 个数。"""
    bare = strip_funcs(value)
    n = 0
    for m in PX_RE.finditer(bare):
        num = m.group(1)
        if prop in HAIRLINE_PROPS and num == "1":
            continue
        if num in EXTRA_ALLOW.get(prop, set()):
            continue
        n += 1
        report(rel, line_no, f"{prop}: {value.strip()} 含字面量 {num}px（应走 token）")
    return n


# —— 3) 字面量字号 / 圆角 / 间距（CSS 规则块）——
RULE_RE = re.compile(r"([^{}]+)\{([^{}]*)\}", re.S)
DECL_RE = re.compile(r"([a-z-]+)\s*:\s*([^;]+);")
SPACING_PROPS = ("font-size", "border-radius", "padding", "margin", "gap",
                 "padding-top", "padding-right", "padding-bottom", "padding-left",
                 "margin-top", "margin-right", "margin-bottom", "margin-left",
                 "row-gap", "column-gap")

# 每个文件的 `cursor: pointer` 选择器 → 是否有尺寸保证 / 伪元素外扩
pointer_selectors: dict[str, list[str]] = {}
pseudo_expand: dict[str, set[str]] = {}

for path in css_paths:
    css = path.read_text(encoding="utf-8")
    rel = str(path.relative_to(root))
    # 剥离注释：否则 `/* —— xxx —— */ .sel` 的注释会被当成选择器的一部分
    css_nc = re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), css, flags=re.S)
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
        line_no = css_nc[: m.start()].count("\n") + 1
        if "cursor: pointer" in body:
            pointer_selectors.setdefault(rel, []).append((sel, body, line_no))
        for dm in DECL_RE.finditer(body):
            prop = dm.group(1).strip()
            value = dm.group(2).strip()
            if prop in SPACING_PROPS:
                literal_hits += check_value(rel, line_no, prop, value)
            # —— 4) 引用未定义的自定义属性 ——
            for vm in re.finditer(r"var\(\s*(--[a-z0-9-]+)", value):
                name = vm.group(1)
                if name not in all_defined:
                    undefined_hits += 1
                    report(rel, line_no, f"{prop} 引用未定义的自定义属性 {name}")
            # —— 5) --muted 作文字色 ——
            if prop == "color" and re.search(r"var\(\s*--muted", value):
                if not MUTED_OK_SELECTOR.search(sel):
                    muted_hits += 1
                    report(rel, line_no, f"{sel} 用 --muted 作 color（tokens.css:38 只留给图标与装饰）")

# —— 3) TS 侧 StyleModule / 样式对象里的字面量 ——
TS_STYLE_RE = re.compile(
    r"\b(fontSize|borderRadius|padding|margin|gap)\s*:\s*\"([^\"]+)\""
)
for path in ts_paths:
    src = path.read_text(encoding="utf-8")
    rel = str(path.relative_to(root))
    for m in TS_STYLE_RE.finditer(src):
        prop = m.group(1)
        value = m.group(2)
        line_no = src[: m.start()].count("\n") + 1
        bare = strip_funcs(value)
        for pm in PX_RE.finditer(bare):
            num = pm.group(1)
            if prop == "borderRadius" and num in EXTRA_ALLOW.get("border-radius", set()):
                continue
            literal_hits += 1
            report(rel, line_no, f"{prop}: \"{value}\" 含字面量 {num}px（应走 token）")

# —— 5b) --muted 被 color 消费的中间变量 ——
for path in css_paths:
    css = path.read_text(encoding="utf-8")
    rel = str(path.relative_to(root))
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

# —— 6) 可交互控件热区 ≥ 24×24 ——
#
# 契约是「可交互**图标按钮** 24×24px」（docs/design/README.md 契约合规修正表），不是
# 「所有 cursor:pointer 元素」——行 / tab / 列表项的高度来自 --row-h 等父级约定，规则体
# 里本就没有显式宽高，静态判它们是误报。故只拦两类：
#   A. 显式声明了 width/height/min-* 且其中任一 < 24px（可静态判定，零误报）；
#   B. 上标类标记（line-height: 0 或 vertical-align: super）——高度必然塌到字号，
#      必须显式给命中区；
#   C. 已知图标按钮选择器清单——必须显式给 ≥24×24 或伪元素外扩。
# 伪元素外扩（SEL::after / ::before 带负 inset）一律豁免（视觉尺寸保持处用伪元素
# 外扩命中区，是 S3.5 既有手法：FileTree .caret、PropertiesPanel .chipRemove）。
MIN_HIT = 24
SIZE_RE = re.compile(r"\b(min-width|min-height|width|height)\s*:\s*(\d+(?:\.\d+)?)px")
SUPERSCRIPT_RE = re.compile(r"line-height\s*:\s*0\b|vertical-align\s*:\s*super")
ICON_BUTTON_SELECTORS = (
    ".cm-fn-marker",
    ".cm-fn-end-num",
    ".cm-crossref",
    ".gear",
    ".close",
    ".iconButton",
    ".rowAction",
    ".chipRemove",
    ".caret",
    ".outlineToggle",
    ".warnToggle",
    ".dirtyDot",
)


def has_size_guarantee(body: str) -> bool:
    sizes = {m.group(1): float(m.group(2)) for m in SIZE_RE.finditer(body)}
    if sizes.get("min-width", 0) >= MIN_HIT and sizes.get("min-height", 0) >= MIN_HIT:
        return True
    if sizes.get("width", 0) >= MIN_HIT and sizes.get("height", 0) >= MIN_HIT:
        return True
    return False


for path in css_paths:
    css = path.read_text(encoding="utf-8")
    rel = str(path.relative_to(root))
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
        is_icon_button = any(sel.startswith(s) or f" {s}" in f" {sel}" for s in ICON_BUTTON_SELECTORS)
        if not (explicit_small or is_superscript or is_icon_button):
            continue
        if has_size_guarantee(body):
            continue
        hotzone_hits += 1
        why = (
            f"显式声明了小于 {MIN_HIT}px 的尺寸（{', '.join(explicit_small)}）"
            if explicit_small
            else ("上标类标记（line-height:0 / vertical-align:super）高度必然塌到字号"
                  if is_superscript
                  else "已知图标按钮")
        )
        report(
            rel,
            line_no,
            f"{sel} 是 cursor:pointer 且{why}，但未给 ≥{MIN_HIT}×{MIN_HIT} 命中区，"
            f"也无 ::after/::before 负 inset 外扩",
        )

print(
    f"  token 纪律：字面量 {literal_hits} 处、未定义 token {undefined_hits} 处、"
    f"--muted 文字色 {muted_hits} 处、热区不足 {hotzone_hits}/{interactive_checked} 个可交互选择器"
)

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
  --ink: #2b2c2e;
  --hairline: rgba(43, 44, 46, 0.2);
  --muted: rgba(43, 44, 46, 0.55);
  --text-secondary: #5f5b55;
  --fs-sm: 12px;
  --sp-2: 8px;
  --radius-sm: 4px;
  --row-h: 28px;
}
CSS
  cat >"$TMP/src/editor/renderMermaid.ts" <<'TS'
export const MERMAID_TOKEN_FALLBACK: Readonly<Record<string, string>> = {
  "--ink": "#2b2c2e",
  "--hairline": "rgba(43, 44, 46, 0.2)",
};
TS
  cat >"$TMP/src/shell/breakpoints.ts" <<'TS'
export const NARROW_MAX = 880;
export const COMPACT_MAX = 520;
TS
  cat >"$TMP/src/app/App.module.css" <<'CSS'
@media (max-width: 880px) { .a { color: red; } }
@media (max-width: 520px) { .b { color: red; } }
.btn {
  min-width: 24px;
  min-height: 24px;
  padding: var(--sp-2);
  font-size: var(--fs-sm);
  border-radius: var(--radius-sm);
  border: 1px solid var(--hairline);
  color: var(--text-secondary);
  cursor: pointer;
}
CSS
  cat >"$TMP/src/shell/StatusBar.module.css" <<'CSS'
@media (max-width: 880px) { .c { color: red; } }
CSS

  fail=0
  if run_main "$TMP" >/dev/null 2>&1; then
    echo "  ✓ 一致态通过"
  else
    echo "  ✗ 一致态应当通过却失败"
    run_main "$TMP" || true
    fail=1
  fi

  # expect_fail <说明> <改动函数>
  expect_fail() {
    local name="$1" mutate="$2"
    local snap="$TMP/.snap"
    rm -rf "$snap"
    cp -R "$TMP/src" "$snap"
    eval "$mutate"
    if run_main "$TMP" >/dev/null 2>&1; then
      echo "  ✗ $name：应当失败却通过"
      fail=1
    else
      echo "  ✓ $name 被拦下"
    fi
    rm -rf "$TMP/src"
    cp -R "$snap" "$TMP/src"
    rm -rf "$snap"
  }

  expect_fail "mermaid 兜底值漂移" \
    'sed -i "" "s/--ink: #2b2c2e/--ink: #000000/" "$TMP/src/design/tokens.css"'
  expect_fail "未登记断点" \
    'printf "@media (max-width: 700px) { .d { color: red; } }\n" >>"$TMP/src/app/App.module.css"'
  expect_fail "字面量 font-size" \
    'sed -i "" "s/font-size: var(--fs-sm);/font-size: 12px;/" "$TMP/src/app/App.module.css"'
  expect_fail "字面量 padding" \
    'sed -i "" "s/padding: var(--sp-2);/padding: 8px;/" "$TMP/src/app/App.module.css"'
  expect_fail "字面量 border-radius" \
    'sed -i "" "s/border-radius: var(--radius-sm);/border-radius: 4px;/" "$TMP/src/app/App.module.css"'
  expect_fail "未定义的自定义属性" \
    'sed -i "" "s/color: var(--text-secondary);/color: var(--danger, red);/" "$TMP/src/app/App.module.css"'
  expect_fail "--muted 作文字色" \
    'sed -i "" "s/color: var(--text-secondary);/color: var(--muted);/" "$TMP/src/app/App.module.css"'
  expect_fail "热区 < 24×24" \
    'sed -i "" "s/min-width: 24px;/min-width: 16px;/; s/min-height: 24px;/min-height: 16px;/" "$TMP/src/app/App.module.css"'

  if [ "$fail" -ne 0 ]; then
    echo "设计一致性检查自检失败"
    exit 1
  fi
  echo "设计一致性检查自检通过"
  exit 0
fi

echo "== 设计一致性检查"
run_main "${2:-$ROOT}"
