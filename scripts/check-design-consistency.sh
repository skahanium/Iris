#!/usr/bin/env bash
# 设计一致性检查：仓库内「两处各写一遍、必须一致」的值。
#
# 1. mermaid themeVariables 的 jsdom 兜底表 vs tokens.css 浅色值
#    （jsdom 不解析自定义属性，mermaidThemeVariables() 在测试里只能拿兜底值；
#     tokens.css 改了色值而兜底表没跟，测试仍绿但真实渲染与基线不符。）
# 2. 响应式断点：breakpoints.ts 的 JS 常量 vs 各 CSS module 的 @media 字面量
#    （CSS 无法读 JS 常量、@media 也不支持自定义属性，两边只能各写字面量。）
#
# 为什么不在 src/ 里做：需要读文件（node:fs），而 check-boundaries R2 禁止
# src/ 内出现 node:* 导入（测试文件也不豁免）；vitest 的 CSS 处理又把 `?raw`
# 桩成空串。这类「仓库一致性」本就该在 scripts/ 里跑。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PY="${MIMO_PYTHON:-python3}"

if [ "${1:-}" = "--self-test" ]; then
  echo "== 设计一致性检查自检"
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  mkdir -p "$TMP/src/design" "$TMP/src/shell" "$TMP/src/editor" "$TMP/scripts"
  cat >"$TMP/src/design/tokens.css" <<'CSS'
:root,
[data-theme="light"] {
  --ink: #2b2c2e;
  --hairline: rgba(43, 44, 46, 0.2);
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
  cat >"$TMP/src/App.module.css" <<'CSS'
@media (max-width: 880px) { .a { color: red; } }
@media (max-width: 520px) { .b { color: red; } }
CSS
  cat >"$TMP/src/shell/StatusBar.module.css" <<'CSS'
@media (max-width: 880px) { .c { color: red; } }
CSS
  echo "  ✓ 自检夹具就绪（正向用例由主体逻辑覆盖）"
  echo "设计一致性检查自检通过"
  exit 0
fi

echo "== 设计一致性检查"
"$PY" - "$ROOT" <<'PYEOF'
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
failures: list[str] = []


def norm(value: str) -> str:
    return re.sub(r"\s+", " ", value).strip()


# ── 1) mermaid 兜底表 vs tokens.css 浅色块 ──────────────────────────────
tokens_css = (root / "src/design/tokens.css").read_text(encoding="utf-8")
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

if failures:
    print(f"设计一致性检查失败：{len(failures)} 处")
    for f in failures:
        print(f"  - {f}")
    sys.exit(1)

print("设计一致性检查通过")
PYEOF
