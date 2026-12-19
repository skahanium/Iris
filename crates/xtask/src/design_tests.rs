//! `design` 模块的 Rust 单测：现场构造小型夹具树，不依赖真实仓库。
//!
//! 夹具内容沿用旧脚本 `--self-test` 的一致态，再逐条做定向变异，
//! 覆盖未定义 token、字面量 px / 发丝线、对比度阈值、结构线白名单、
//! CALLOUT_TYPES 对拍与 spec §3.5 值级对拍等关键规则。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{builtin_legacy, check};

static SEQ: AtomicUsize = AtomicUsize::new(0);

const FILES: &[(&str, &str)] = &[
    (
        "crates/iris-core/src/parser.rs",
        r####"pub const CALLOUT_TYPES: [&str; 6] = ["note", "tip", "important", "warning", "caution", "quote"];"####,
    ),
    (
        "crates/iris-core/tests/m3_corpus.rs",
        r####"const CALLOUT_TYPES: [&str; 6] = ["note", "tip", "important", "warning", "caution", "quote"];
const CALLOUT_LABELS: [&str; 6] = ["提示", "技巧", "重要", "警告", "注意", "引言"];"####,
    ),
    (
        "docs/design/direction-v0.9.html",
        r####"<!doctype html><style>
:root { --page-bg: #f3f2f0; --sidebar-w: 272px; }
.side { width: var(--sidebar-w); background: var(--page-bg); font-size: 13px; }
</style>"####,
    ),
    (
        "docs/design/mockups/shared.css",
        r####"/* 设计资产夹具（规则 21）：token 真实、字号 ≥12px、断点在三档内 */
.side { width: var(--sidebar-w); color: var(--ink); font-size: 12px; }
.page { background: var(--page-bg); }
@media (max-width: 880px) { .side { width: 200px; } }
@media (max-width: 520px) { .side { display: none; } }"####,
    ),
    (
        "docs/spec.md",
        r####"> v0.48 · 2026-12-10 · 状态：冻结

### 3.5 视觉与排版契约「砚」

- **结构**：... 输入框 / 下拉 / 复选框 / 单选，边界用 `--text-secondary` 以满足 WCAG 1.4.11 的 ≥3:1。**边框一律走简写 token**——文档层与区域线 `--hairline`（`1px solid var(--line)`）、控件边界 `--border-control`、引用条 `--quote-bar`；**1px 发丝线只保留在文档层**。
- **界面尺度**：窗口顶栏 44px；文档标签**自适应宽度 120–230px**（标题溢出省略，完整路径在 `title`）；右栏 tab 38px；树行/文件行 32px；状态栏 30px；可交互图标按钮命中区 ≥24×24px。**侧栏 / 右栏缺省宽度以 `tokens.css` 的 `--sidebar-w`（272px）/ `--panel-w`（264px）为唯一来源**。Windows 窗口控制按钮占满顶栏内容高度（44px）。可读次要文本在 shell/paper 上对比度 ≥4.5:1；焦点环统一 2px `--focus-color`（`--ink` 派生，v0.11.0 去朱砂）。
- **界面字号**：六档，UI 基准 13px——12（kbd / 徽标 / 元信息 / 状态栏）、13（UI 基准：侧栏行、按钮、标签）、14（面板标题、列表强调）、17（正文）、28（空态标题 / 文档标题）、40（首次启动标题）。
- **正文**：
  - **引用**：左 2px `--quote-bar`（`2px solid var(--line)`）+ `--text-secondary` 文字 + 左内边距 `--sp-3`；不缩进、不加底色。
- **色**：次要文字（`--text-secondary`，≥4.5:1）、图标与装饰（`--muted`，≥3:1，**只给图标与装饰，不得作可读文字色**）。
- **动效**：时长与缓动一律走 token——`--dur-fast` / `--dur-base` / `--dur-slow`（对应 120 / 160 / 200ms）、`--dur-enter` / `--dur-exit`（进场 / 退场）、`--ease` / `--ease-in`；组件不得写字面量时长或缓动。进场 120–200ms ease-out。
- **光标与当前行**：光标闪烁必须是渐隐渐显（不得硬切 `steps(1)`），且尊重「减少动态效果」。"####,
    ),
    (
        "src/app/App.module.css",
        r####"@media (max-width: 880px) { .a { color: red; } }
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
.caret { animation-timing-function: var(--ease-caret); }"####,
    ),
    (
        "src/app/App.tsx",
        r####"export const useWidths = () => [
  loadNumberPref("sidebarWidth", 272, 160, 480),
  loadNumberPref("panelWidth", 264, 200, 420),
];"####,
    ),
    (
        "src/design/tokens.css",
        r####":root,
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
}"####,
    ),
    (
        "src/editor/dialect.ts",
        r####"export const CALLOUT_TYPES = ["note", "tip", "important", "warning", "caution", "quote"] as const;"####,
    ),
    (
        "src/editor/editor.css",
        r####".cm-table td {
  border-bottom: var(--hairline);
}"####,
    ),
    (
        "src/editor/longformViews.ts",
        r####"const CALLOUT_LABELS: Record<string, string> = {
  note: "提示",
  tip: "技巧",
  important: "重要",
  warning: "警告",
  caution: "注意",
  quote: "引言",
};"####,
    ),
    (
        "src/editor/renderMermaid.ts",
        r####"export const MERMAID_TOKEN_FALLBACK: Readonly<Record<string, string>> = {
  "--ink": "#1b1a18",
  "--line": "rgba(27, 26, 24, 0.2)",
};"####,
    ),
    (
        "src/shell/FileTree.module.css",
        r####".selectedDoc { background: var(--raised); }
.selectedDoc:hover { background: var(--raised); box-shadow: var(--cursor-ring); }
.dbItemSelected { background: var(--raised); }
.dbItemSelected:hover { background: var(--raised); box-shadow: var(--cursor-ring); }"####,
    ),
    (
        "src/shell/Icon.module.css",
        r####".chipRemove {
  width: 14px;
  height: 14px;
  cursor: pointer;
}"####,
    ),
    (
        "src/shell/Icon.tsx",
        r####"import styles from "./Icon.module.css";
export const Icon = () => <Button size="icon" className={styles.chipRemove} aria-label="移除" />;"####,
    ),
    (
        "src/shell/StatusBar.module.css",
        r####"@media (max-width: 880px) { .c { color: red; } }"####,
    ),
    (
        "src/shell/TopBar.module.css",
        r####".iconButton:hover:not(:disabled) { background: var(--hover); }"####,
    ),
    (
        "src/shell/breakpoints.ts",
        r####"export const NARROW_MAX = 880;
export const COMPACT_MAX = 520;"####,
    ),
    (
        "src/shell/motion.ts",
        r####"export const MOTION_TOKEN_FALLBACK: Readonly<Record<string, string>> = {
  "--dur-enter": "160ms",
  "--dur-exit": "120ms",
  "--dur-caret": "1200ms",
};"####,
    ),
];

/// 在临时目录里落一份一致态夹具树。
fn fixture(name: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!(
        "iris-design-test-{}-{name}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (rel, content) in FILES {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, content).unwrap();
    }
    root
}

fn cleanup(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

fn replace_in(root: &Path, rel: &str, old: &str, new: &str) {
    let p = root.join(rel);
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains(old), "夹具 {rel} 里找不到要替换的片段：{old}");
    std::fs::write(&p, text.replacen(old, new, 1)).unwrap();
}

fn append_to(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    let mut cur = std::fs::read_to_string(&p).unwrap();
    cur.push_str(text);
    std::fs::write(&p, cur).unwrap();
}

/// 一致态夹具 + 空 legacy 清单（与旧脚本 `--self-test` 的 `legacy-empty.json` 同口径）。
fn run_fixture(root: &Path) -> Vec<String> {
    check(root, Vec::new(), false).failures
}

fn assert_blocked(name: &str, mutate: impl FnOnce(&Path), want: &str) {
    let root = fixture(name);
    mutate(&root);
    let failures = run_fixture(&root);
    cleanup(&root);
    assert!(
        failures.iter().any(|f| f.contains(want)),
        "{name}: 应被拦下且失败归属含「{want}」，实际：{failures:#?}"
    );
}

fn assert_passes(name: &str, mutate: impl FnOnce(&Path)) {
    let root = fixture(name);
    mutate(&root);
    let failures = run_fixture(&root);
    cleanup(&root);
    assert!(failures.is_empty(), "{name}: 应当放行却失败：{failures:#?}");
}

#[test]
fn clean_fixture_passes() {
    let root = fixture("clean");
    let failures = run_fixture(&root);
    cleanup(&root);
    assert!(failures.is_empty(), "一致态夹具应当通过：{failures:#?}");
}

#[test]
fn undefined_token_is_blocked() {
    assert_blocked(
        "undefined-token",
        |root| {
            append_to(
                root,
                "src/app/App.module.css",
                ".bad { color: var(--does-not-exist); }\n",
            );
        },
        "引用未定义的自定义属性",
    );
}

#[test]
fn ts_undefined_token_is_blocked() {
    assert_blocked(
        "ts-undefined-token",
        |root| {
            append_to(
                root,
                "src/shell/breakpoints.ts",
                "export const s = { color: \"var(--nope)\" };\n",
            );
        },
        "引用未定义的自定义属性",
    );
}

#[test]
fn literal_px_is_blocked_and_hairline_allowed() {
    assert_blocked(
        "literal-font-size",
        |root| {
            replace_in(
                root,
                "src/app/App.module.css",
                "font-size: var(--fs-13);",
                "font-size: 12px;",
            )
        },
        "含字面量",
    );
    assert_blocked(
        "literal-outline",
        |root| {
            append_to(
                root,
                "src/app/App.module.css",
                ".focus { outline: 2px solid red; }\n",
            )
        },
        "含字面量",
    );
    assert_blocked(
        "literal-negative-margin",
        |root| append_to(root, "src/app/App.module.css", ".pull { margin: -4px; }\n"),
        "含字面量",
    );
    // 发丝线 1px / -1px 在 HAIRLINE_PROPS 上豁免
    assert_passes("hairline-allowed", |root| {
        append_to(
            root,
            "src/app/App.module.css",
            ".hair { border-top: var(--border); box-shadow: inset 0 -1px 0 var(--hairline); }\n",
        );
    });
}

#[test]
fn contrast_thresholds_are_enforced() {
    // 规则 13：--text-marker 与 --text-secondary 的对比度 < 1.5:1
    assert_blocked(
        "marker-contrast",
        |root| {
            replace_in(
                root,
                "src/design/tokens.css",
                "--text-marker: #3a3835;",
                "--text-marker: #5f5b55;",
            )
        },
        "对比度",
    );
    // 规则 14：相邻面差 < 1.2:1
    assert_blocked(
        "surface-contrast",
        |root| {
            replace_in(
                root,
                "src/design/tokens.css",
                "--shell: #e6e2da",
                "--shell: #f7f4ee",
            )
        },
        "相邻面",
    );
    // 规则 15：hover 叠面可见度 < 1.15:1
    assert_blocked(
        "hover-contrast",
        |root| {
            replace_in(
                root,
                "src/design/tokens.css",
                "--hover: rgba(0, 0, 0, 0.15)",
                "--hover: rgba(255, 255, 255, 0.08)",
            );
        },
        "hover 叠在",
    );
}

#[test]
fn structure_line_whitelist() {
    // 外壳结构线只能出现在区域线白名单上
    assert_blocked(
        "chrome-line",
        |root| {
            append_to(
                root,
                "src/app/App.module.css",
                ".side { border-bottom: var(--line); }\n",
            )
        },
        "规则 16",
    );
    // 区域线白名单放行
    assert_passes("region-line-allowed", |root| {
        append_to(
            root,
            "src/shell/StatusBar.module.css",
            ".bar { border-bottom: var(--hairline); }\n",
        );
    });
    // 白名单内也必须写 --hairline
    assert_blocked(
        "region-line-too-heavy",
        |root| {
            append_to(
                root,
                "src/shell/StatusBar.module.css",
                ".bar { border-bottom: var(--border-control); }\n",
            );
        },
        "规则 16",
    );
    // 字面色值画外壳 1px 边框
    assert_blocked(
        "chrome-literal-line",
        |root| {
            append_to(
                root,
                "src/app/App.module.css",
                ".side { border-bottom: 1px solid #d0ccc4; }\n",
            );
        },
        "规则 16",
    );
}

#[test]
fn callout_types_must_match() {
    assert_blocked(
        "callout-drift",
        |root| replace_in(root, "src/editor/dialect.ts", "\"quote\"", "\"citation\""),
        "规则 24",
    );
    assert_passes("callout-consistent", |_| {});
}

#[test]
fn spec_35_values_must_match() {
    // tokens.css 的值漂移（--fs-13 不是 13px）
    assert_blocked(
        "spec35-fs-token",
        |root| {
            replace_in(
                root,
                "src/design/tokens.css",
                "--fs-13: 13px",
                "--fs-13: 14px",
            )
        },
        "规则 26",
    );
    // spec §3.5 自身漂移（17（正文）→18，tokens 未改）
    assert_blocked(
        "spec35-fs-spec",
        |root| replace_in(root, "docs/spec.md", "17（正文）", "18（正文）"),
        "规则 26",
    );
    // 标签宽度 120–230px 漂移
    assert_blocked(
        "spec35-tab-width",
        |root| replace_in(root, "docs/spec.md", "120–230px", "110–230px"),
        "规则 26",
    );
    // 焦点环 2px 漂移
    assert_blocked(
        "spec35-focus",
        |root| replace_in(root, "docs/spec.md", "焦点环统一 2px", "焦点环统一 1px"),
        "规则 26",
    );
    // 次要文字门槛漂移
    assert_blocked(
        "spec35-text-threshold",
        |root| {
            let p = root.join("docs/spec.md");
            let text = std::fs::read_to_string(&p).unwrap();
            std::fs::write(&p, text.replace("≥4.5:1", "≥8:1")).unwrap();
        },
        "规则 26",
    );
    // 小节缺失
    assert_blocked(
        "spec35-missing",
        |root| replace_in(root, "docs/spec.md", "### 3.5 ", "### 3.6 "),
        "规则 26",
    );
}

#[test]
fn dead_token_and_set_property_consumer() {
    assert_blocked(
        "dead-token",
        |root| append_to(root, "src/design/tokens.css", "  --z-modal: 50;\n"),
        "死 token",
    );
    assert_blocked(
        "set-property-dead",
        |root| {
            append_to(
                root,
                "src/editor/dialect.ts",
                "export const probe = () => document.documentElement.style.setProperty(\"--probe-dead\", \"1\");\n",
            );
        },
        "setProperty 写入的",
    );
}

#[test]
fn legacy_allow_list_rot_is_detected() {
    let root = fixture("legacy-stale");
    let rows = vec![(
        "src/app/App.module.css".to_string(),
        ".btn".to_string(),
        "border".to_string(),
        "1px solid var(--hairline)".to_string(),
        "自检：故意失效".to_string(),
    )];
    let failures = check(&root, rows, false).failures;
    cleanup(&root);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("LEGACY_ALLOW 条目已失效")),
        "存量债清单腐化应被拦下：{failures:#?}"
    );
}

#[test]
fn builtin_legacy_rows_all_hit_on_fixture() {
    // 夹具里的 10 条存量债来自真实仓库，夹具只含部分文件；这里只验证清单本身的形状。
    let rows = builtin_legacy();
    assert_eq!(rows.len(), 10);
    let root = fixture("legacy-builtin");
    let failures = check(&root, rows, false).failures;
    cleanup(&root);
    assert!(
        failures
            .iter()
            .any(|f| f.contains("LEGACY_ALLOW 条目已失效")),
        "夹具上真实存量债清单必然失效（与旧脚本自检同口径）：{failures:#?}"
    );
}

// ── 补齐其余保留规则的正/负夹具（1 / 1b / 1c / 2 / 5 / 6 / 9 / 10 / 11 / 12 /
//    17 / 18 / 19 / 20 / 21 / 22 / 23 / 27）。正向由 `clean_fixture_passes` 统一保证
//    （一致态夹具不得误报），这里逐条给负向变异。

fn write_new(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, content).unwrap();
}

#[test]
fn rule1_mermaid_fallback_must_match_tokens() {
    assert_blocked(
        "mermaid-fallback",
        |root| {
            replace_in(
                root,
                "src/editor/renderMermaid.ts",
                "\"--ink\": \"#1b1a18\"",
                "\"--ink\": \"#000000\"",
            )
        },
        "--ink 兜底值与 tokens.css 不一致",
    );
}

#[test]
fn rule1b_motion_fallback_must_match_tokens() {
    assert_blocked(
        "motion-fallback",
        |root| {
            replace_in(
                root,
                "src/shell/motion.ts",
                "\"--dur-enter\": \"160ms\"",
                "\"--dur-enter\": \"150ms\"",
            )
        },
        "--dur-enter 兜底值与 tokens.css 不一致",
    );
}

#[test]
fn rule1c_export_ink_must_match_light_ink() {
    assert_blocked(
        "export-ink",
        |root| {
            write_new(
                root,
                "src/ipc/exportAssets.ts",
                "export const EXPORT_INK = \"#000000\";\n",
            )
        },
        "规则 1c",
    );
}

#[test]
fn rule2_breakpoints_must_exist() {
    assert_blocked(
        "breakpoints-missing",
        |root| {
            replace_in(
                root,
                "src/shell/breakpoints.ts",
                "export const NARROW_MAX = 880;",
                "",
            )
        },
        "breakpoints.ts 缺少 NARROW_MAX / COMPACT_MAX",
    );
}

#[test]
fn rule5_muted_must_not_be_text_color() {
    assert_blocked(
        "muted-as-text",
        |root| {
            append_to(
                root,
                "src/app/App.module.css",
                ".mutedText { color: var(--muted); }\n",
            )
        },
        "用 --muted 作 color",
    );
}

#[test]
fn rule6_hit_area_must_be_at_least_24() {
    assert_blocked(
        "hit-area",
        |root| {
            append_to(
                root,
                "src/app/App.module.css",
                ".tinyToggle { width: 12px; height: 12px; cursor: pointer; }\n",
            )
        },
        "命中区，也无 ::after/::before 负 inset 外扩",
    );
}

#[test]
fn rule9_border_must_use_shorthand_token() {
    assert_blocked(
        "border-literal",
        |root| {
            append_to(
                root,
                "src/app/App.module.css",
                ".x { border: 1px solid var(--hairline); }\n",
            )
        },
        "边框必须走 var(--hairline)",
    );
}

#[test]
fn rule10_font_weight_must_use_token() {
    assert_blocked(
        "font-weight-literal",
        |root| append_to(root, "src/app/App.module.css", ".x { font-weight: 600; }\n"),
        "font-weight 必须走 var(--fw-*)",
    );
}

#[test]
fn rule11_line_height_must_use_token() {
    assert_blocked(
        "line-height-literal",
        |root| append_to(root, "src/app/App.module.css", ".x { line-height: 1.5; }\n"),
        "line-height 必须走 var(--lh-*)",
    );
}

#[test]
fn rule12_control_height_must_use_token() {
    assert_blocked(
        "control-height-literal",
        |root| append_to(root, "src/app/App.module.css", ".x { height: 30px; }\n"),
        "控件高必须走",
    );
}

#[test]
fn rule17_font_size_token_must_be_at_least_12px() {
    assert_blocked(
        "font-size-below-12",
        |root| {
            replace_in(
                root,
                "src/design/tokens.css",
                "--fs-12: 12px;",
                "--fs-12: 11px;",
            )
        },
        "规则 17",
    );
}

#[test]
fn rule18_state_token_must_not_derive_from_accent() {
    assert_blocked(
        "state-from-accent",
        |root| {
            replace_in(
                root,
                "src/design/tokens.css",
                "--hover: rgba(0, 0, 0, 0.15);",
                "--hover: color-mix(in srgb, var(--accent) 15%, transparent);",
            )
        },
        "派生自 --accent",
    );
}

#[test]
fn rule19_border_shorthand_must_carry_width_and_style() {
    assert_blocked(
        "border-color-only",
        |root| {
            append_to(
                root,
                "src/app/App.module.css",
                ".x { border: var(--line); }\n",
            )
        },
        "规则 19",
    );
}

#[test]
fn rule20_sidebar_default_width_must_match_tokens() {
    assert_blocked(
        "sidebar-width-drift",
        |root| {
            replace_in(
                root,
                "src/app/App.tsx",
                "loadNumberPref(\"sidebarWidth\", 272",
                "loadNumberPref(\"sidebarWidth\", 260",
            )
        },
        "规则 20",
    );
}

#[test]
fn rule21_design_assets_must_not_drift_from_tokens() {
    assert_blocked(
        "design-asset-token",
        |root| {
            append_to(
                root,
                "docs/design/mockups/shared.css",
                ".x { color: var(--nope-asset); }\n",
            )
        },
        "设计资产引用了实现里不存在的 token",
    );
}

#[test]
fn rule22_raised_and_hover_only_on_shell_layer() {
    assert_blocked(
        "paper-raised",
        |root| {
            append_to(
                root,
                "src/editor/editor.css",
                ".paperSel { background: var(--raised); }\n",
            )
        },
        "在纸面/浮层上用 var(--raised)",
    );
}

#[test]
fn rule23_selected_hover_must_have_visible_feedback() {
    assert_blocked(
        "selected-hover-no-feedback",
        |root| {
            replace_in(
                root,
                "src/shell/FileTree.module.css",
                ".selectedDoc:hover { background: var(--raised); box-shadow: var(--cursor-ring); }",
                ".selectedDoc:hover { background: var(--raised); }",
            )
        },
        "规则 23",
    );
}

#[test]
fn rule27_bundled_font_family_must_be_consumed() {
    assert_blocked(
        "bundled-font-unused",
        |root| {
            write_new(
                root,
                "src/shell/bundledFonts.ts",
                "export const BUNDLED_FONTS = [{ family: \"Noto Serif SC\" }];\n",
            )
        },
        "规则 27",
    );
}
