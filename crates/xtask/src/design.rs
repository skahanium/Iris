//! 设计一致性检查（取代 `check-design-consistency.sh` 的内嵌 Python）。
//!
//! 规则编号沿用旧脚本注释：
//!   1 / 1b / 1c  mermaid、motion 兜底表与导出墨色对拍 tokens.css
//!   2            响应式断点 breakpoints.ts ↔ CSS @media
//!   3–8          组件样式 token 纪律（字面量 px、未定义 token、--muted 文字色、
//!                热区 ≥24×24、死 token、setProperty 无消费者）
//!   9–12         硬编码收敛（边框简写 / font-weight / line-height / 控件高）
//!   13           --text-marker 字面色值且与 --text-secondary 对比度 ≥1.5:1
//!   14–18        感知质量（相邻面差、hover 可见度、结构线白名单、字号 ≥12px、
//!                状态 token 不得派生自 --accent）
//!   16b          border-*-color / border-*-style 结构线补盲
//!   19           border 简写只给颜色 = 隐形边框
//!   20           侧栏 / 右栏缺省宽度 App.tsx ↔ tokens.css
//!   21           设计资产（方向稿 / mockup）不得与实现脱节
//!   22           --raised / --hover 只允许出现在外壳层（白名单）
//!   23           选中项 hover 必须级联安全且有可见反馈
//!   24           CALLOUT_TYPES 5 处对拍
//!   26           spec §3.5 ↔ tokens.css 值级对拍
//!   27           随包字体族名必须在 --font-* 栈里
//!
//! Python 的 14 处 lookaround 已改为手工判断前一个字符 / 手工截段（`regex` crate
//! 不支持 lookahead/lookbehind）。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::util;

// ────────────────────────────── 通用工具 ──────────────────────────────

/// Python `re.sub(r"\s+", " ", value).strip()` 的等价实现。
fn norm(value: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for c in value.chars() {
        if c.is_whitespace() {
            if !out.is_empty() {
                pending_space = true;
            }
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(c);
        }
    }
    out
}

/// Python `repr(str)` 的近似（单引号，必要时用双引号）。
fn py_repr(s: &str) -> String {
    if s.contains('\'') && !s.contains('"') {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                _ => out.push(c),
            }
        }
        out.push('"');
        out
    } else {
        let mut out = String::from("'");
        for c in s.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '\'' => out.push_str("\\'"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                _ => out.push(c),
            }
        }
        out.push('\'');
        out
    }
}

/// Python `repr(list[str])` 的近似。
fn py_list(items: &[String]) -> String {
    let parts: Vec<String> = items.iter().map(|s| py_repr(s)).collect();
    format!("[{}]", parts.join(", "))
}

/// Python `repr(list[str])`，但元素是数字字符串（如断点）。
fn py_int_list(items: &[i64]) -> String {
    let parts: Vec<String> = items.iter().map(|n| n.to_string()).collect();
    format!("[{}]", parts.join(", "))
}

/// 数字格式化：Python 的 `:g` 在这些取值上等价于最短十进制表示。
fn g(x: f64) -> String {
    format!("{x}")
}

fn f2(x: f64) -> String {
    format!("{x:.2}")
}

/// `/* … */` 注释替换为等量换行（保持行号不变）。
fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let bytes = css.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'/'
            && i + 1 < bytes.len()
            && bytes[i + 1] == b'*'
            && let Some(rel_end) = css[i + 2..].find("*/")
        {
            let end = i + 2 + rel_end + 2;
            let newlines = css[i..end].bytes().filter(|b| *b == b'\n').count();
            for _ in 0..newlines {
                out.push('\n');
            }
            i = end;
            continue;
        }
        // 按 UTF-8 字符复制
        let ch = css[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 去掉 `var()/calc()/min()/max()/clamp()` 函数调用，只留裸字面量。
fn strip_funcs(value: &str) -> String {
    let mut v = value.to_string();
    loop {
        let next = func_re().replace_all(&v, "").to_string();
        if next == v {
            return v;
        }
        v = next;
    }
}

/// 手工判断前一个字符是否落在被排除的字符类里。
fn bounded_matches<'a>(
    re: &Regex,
    text: &'a str,
    forbid: fn(char) -> bool,
) -> Vec<(usize, regex::Captures<'a>)> {
    let mut out = Vec::new();
    for c in re.captures_iter(text) {
        let Some(m) = c.get(0) else { continue };
        let ok = match text[..m.start()].chars().next_back() {
            Some(ch) => !forbid(ch),
            None => true,
        };
        if ok {
            out.push((m.start(), c));
        }
    }
    out
}

fn forbid_word_dot_hyphen(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.' || c == '-'
}

fn forbid_word_dot(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

fn forbid_word_hyphen(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// Python `re.fullmatch` 等价（要求匹配覆盖整串）。
fn full_match<'a>(re: &Regex, text: &'a str) -> Option<regex::Captures<'a>> {
    let c = re.captures(text)?;
    let m = c.get(0)?;
    if m.start() == 0 && m.end() == text.len() {
        Some(c)
    } else {
        None
    }
}

/// 返回字符串内所有 px 字面量（按 Python 的顺序：先正后负）。
fn px_matches(bare: &str) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    for (_, c) in bounded_matches(px_re(), bare, forbid_word_dot_hyphen) {
        out.push((c[1].to_string(), ""));
    }
    for (_, c) in bounded_matches(neg_px_re(), bare, forbid_word_dot) {
        out.push((c[1].to_string(), "-"));
    }
    out
}

// ────────────────────────────── 静态正则 ──────────────────────────────

fn px_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+(?:\.\d+)?)px\b").unwrap());
    &R
}
fn neg_px_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-(\d+(?:\.\d+)?)px\b").unwrap());
    &R
}
fn func_re() -> &'static Regex {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(?:var|calc|min|max|clamp)\([^()]*\)").unwrap());
    &R
}
fn var_ref_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"var\(\s*(--[a-z0-9-]+)").unwrap());
    &R
}
fn muted_var_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"var\(\s*--muted").unwrap());
    &R
}
fn muted_ok_selector() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?::disabled|\.caret|\.caretSpacer|svg|\.outlineToggle|icon|Icon)").unwrap()
    });
    &R
}
fn rule_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)([^{}]+)\{([^{}]*)\}").unwrap());
    &R
}
fn decl_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z-]+)\s*:\s*([^;]+);").unwrap());
    &R
}
fn size_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(min-width|min-height|width|height)\s*:\s*(\d+(?:\.\d+)?)px").unwrap()
    });
    &R
}
fn superscript_re() -> &'static Regex {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"line-height\s*:\s*0\b|vertical-align\s*:\s*super").unwrap());
    &R
}
fn ts_style_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"\b(fontSize|borderRadius|padding|margin|gap|border|borderWidth|borderTop|borderRight|borderBottom|borderLeft|outline|outlineWidth|boxShadow)\s*:\s*"([^"]+)""#,
        )
        .unwrap()
    });
    &R
}
fn ts_key_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)^\s*(?:"([^"]+)"|([A-Za-z_$][\w$]*))\s*:\s*\{\s*$"#).unwrap()
    });
    &R
}
fn line_token_re() -> &'static Regex {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"var\(\s*--(?:line|hairline)\b").unwrap());
    &R
}
fn background_line_re() -> &'static Regex {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"var\(\s*--(?:line|hairline)\b").unwrap());
    &R
}
fn chrome_line_ok_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?:\.cm-table|\bth\b|\btd\b|\.headerCell|\.row\b|\bpre\b|\.querySource|\.failDetail|\.chip|\.emptyColumn|dashed|\.app\[data-platform="windows"\])"#,
        )
        .unwrap()
    });
    &R
}
fn bg_line_ok_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?:\.menuSep|\.kids::before|\.guideLine|\.guideTail|\.indexTrack|\.progressTrack|::-webkit-slider-runnable-track|::-moz-range-track)",
        )
        .unwrap()
    });
    &R
}
fn region_value_re() -> &'static Regex {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:var\(\s*--hairline\s*\)|0|none)$").unwrap());
    &R
}
fn literal_line_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"\d*\.?\d+px\s+(?:solid|dashed|dotted|double)\s+(?:#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\()"#)
            .unwrap()
    });
    &R
}
fn transparent_ok_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:transparent|currentColor|inherit|unset|initial)$").unwrap()
    });
    &R
}
fn state_sel_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\[(?:aria-selected|aria-current|aria-pressed|data-current|data-active|data-over|data-dragging|data-error|data-open|data-collapsed|data-selected)",
        )
        .unwrap()
    });
    &R
}
fn selected_state_attr_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\[(?:data-current|aria-current|aria-selected|data-active|data-selected)(?:[~|^$*]?=[^\]]*)?\]",
        )
        .unwrap()
    });
    &R
}
fn selected_state_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\[(?:data-current|aria-current|aria-selected|data-active|data-selected)(?:[~|^$*]?=[^\]]*)?\]|\.(?:selected[A-Za-z0-9_-]*|[A-Za-z0-9_-]*[-_]selected[A-Za-z0-9_-]*|dbItemSelected[A-Za-z0-9_-]*)",
        )
        .unwrap()
    });
    &R
}
fn interaction_pseudo_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r":(?:hover|focus-visible|focus|active|focus-within)(?:\([^)]*\))?").unwrap()
    });
    &R
}
fn pseudo_element_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"::[A-Za-z-]+|:(?:before|after|first-line|first-letter)\b").unwrap()
    });
    &R
}
fn cm_internal_class_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.cm-[A-Za-z0-9_]+").unwrap());
    &R
}
fn hover_state_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r":(?:hover|focus-visible|focus|active)(?:\([^)]*\))?").unwrap()
    });
    &R
}
fn important_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s*!important\s*$").unwrap());
    &R
}
fn px_token_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+(?:\.\d+)?)px$").unwrap());
    &R
}
fn ms_token_re() -> &'static Regex {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+(?:\.\d+)?)ms$").unwrap());
    &R
}

// ────────────────────────────── 常量 ──────────────────────────────

const SPACING_PROPS: &[&str] = &[
    "font-size",
    "border-radius",
    "padding",
    "margin",
    "gap",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "row-gap",
    "column-gap",
];
const HAIRLINE_PROPS: &[&str] = &[
    "border",
    "border-width",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-top-width",
    "border-right-width",
    "border-bottom-width",
    "border-left-width",
    "outline",
    "outline-width",
    "outline-offset",
    "box-shadow",
];
const TS_HAIRLINE_PROPS: &[&str] = &[
    "border",
    "borderWidth",
    "borderTop",
    "borderRight",
    "borderBottom",
    "borderLeft",
    "outline",
    "outlineWidth",
    "boxShadow",
];
const MIN_HIT: f64 = 24.0;
const LH_EXEMPT: &[&str] = &["0", "1"];
const MARKER_MIN_CONTRAST: f64 = 1.5;
const SURFACE_MIN_CONTRAST: f64 = 1.2;
const SURFACE_INNER_CONTRAST: f64 = 1.1;
const HOVER_MIN_CONTRAST: f64 = 1.15;

const BORDER_PROPS: &[&str] = &[
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-width",
    "border-color",
    "border-style",
    "border-top-width",
    "border-right-width",
    "border-bottom-width",
    "border-left-width",
    "border-top-color",
    "border-right-color",
    "border-bottom-color",
    "border-left-color",
    "border-top-style",
    "border-right-style",
    "border-bottom-style",
    "border-left-style",
];
const SHORTHAND_PROPS: &[&str] = &[
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
];
const STATE_TOKENS: &[&str] = &[
    "--hover",
    "--press",
    "--selection",
    "--cursor-ring",
    "--state-hover",
    "--state-cursor",
    "--state-selected",
    "--state-active",
    "--state-active-line",
    "--selected-line",
    "--focus-color",
];

const REGION_LINES: &[(&str, &str)] = &[
    ("src/shell/TopBar.module.css", ".bar"),
    ("src/shell/StatusBar.module.css", ".bar"),
    ("src/App.module.css", ".sidebar"),
    ("src/shell/BacklinksPanel.module.css", ".panel"),
    ("src/shell/FileTree.module.css", ".dbSection"),
];

const RAISED_OK: &[(&str, &str)] = &[("src/shell/EditorRail.module.css", ".rail")];
const RAISED_SELECTED_OK_FILES: &[&str] = &[
    "src/shell/TopBar.module.css",
    "src/shell/StatusBar.module.css",
    "src/shell/FileTree.module.css",
    "src/shell/BacklinksPanel.module.css",
    "src/shell/SettingsPanel.module.css",
];
const HOVER_SHELL_OK: &[(&str, &str)] = &[
    (
        "src/shell/TopBar.module.css",
        ".iconButton:hover:not(:disabled)",
    ),
    ("src/shell/TopBar.module.css", ".iconButton:focus-visible"),
    ("src/shell/TopBar.module.css", ".close:hover"),
    ("src/shell/TopBar.module.css", ".close:focus-visible"),
    (
        "src/shell/TopBar.module.css",
        ".captionButton:hover:not(:disabled)",
    ),
    (
        "src/shell/TopBar.module.css",
        ".captionButton:focus-visible",
    ),
    ("src/shell/StatusBar.module.css", ".gear:hover"),
    ("src/shell/StatusBar.module.css", ".gear:focus-visible"),
    // M6-8G：状态栏插件插槽项与齿轮同层（--shell 面），hover 底同样走 --hover。
    ("src/shell/StatusBar.module.css", ".slotButton:hover"),
    (
        "src/shell/StatusBar.module.css",
        ".slotButton:focus-visible",
    ),
    ("src/shell/FileTree.module.css", ".toolButton:hover"),
    ("src/shell/FileTree.module.css", ".toolButton:focus-visible"),
    ("src/shell/FileTree.module.css", ".focusBack:hover"),
    ("src/shell/FileTree.module.css", ".folder:hover"),
    ("src/shell/FileTree.module.css", ".doc:hover"),
    ("src/shell/FileTree.module.css", ".rowAction:hover"),
    ("src/shell/FileTree.module.css", ".dbItem:hover"),
    ("src/shell/FileTree.module.css", ".dbItem:focus-visible"),
    // v0.15.2 步骤 04：视图分区标题折叠开关与高度拖拽条与树同层（--shell 面）。
    ("src/shell/FileTree.module.css", ".secToggle:hover"),
    ("src/shell/FileTree.module.css", ".secToggle:focus-visible"),
    ("src/shell/FileTree.module.css", ".dbResizer:hover"),
    ("src/shell/FileTree.module.css", ".dbResizer:focus-visible"),
    // v0.15.2 步骤 01 起「新建视图」入口不再禁用（无选中文件夹走落点选择），
    // 选择器随之去掉 :not(:disabled)；仍在 --shell 面的侧栏内，hover 走 --hover。
    ("src/shell/FileTree.module.css", ".dbCreate:hover"),
    (
        "src/shell/FileTree.module.css",
        ".treeScroll:focus-within .cursorFolder",
    ),
    (
        "src/shell/FileTree.module.css",
        ".treeScroll:focus-within .cursorDoc",
    ),
    ("src/shell/BacklinksPanel.module.css", ".tab:hover"),
    ("src/shell/BacklinksPanel.module.css", ".item:hover"),
    ("src/shell/BacklinksPanel.module.css", ".item:focus-visible"),
    ("src/shell/BacklinksPanel.module.css", ".outlineItem:hover"),
    (
        "src/shell/BacklinksPanel.module.css",
        ".outlineItem:focus-visible",
    ),
    ("src/shell/SettingsPanel.module.css", ".navItem:hover"),
    ("src/shell/PropertiesPanel.module.css", ".delete:hover"),
    // v0.15.2 步骤 03：解析失败未入集提示条是纸面上的 --shell 面，按钮悬停在其上走 --hover。
    ("src/shell/ViewPane.module.css", ".excludedButton:hover"),
    // v0.15.2 步骤 07：看板列是壳层面（--shell），拖放目标悬停压暗走 --hover。
    (
        "src/shell/BoardPane.module.css",
        ".column[data-over=\"true\"]",
    ),
];
const HOVER_PAPER_OK: &[(&str, &str)] = &[
    ("src/shell/CommandPalette.module.css", ".item:hover"),
    ("src/shell/UnifiedSearch.module.css", ".item:hover"),
    ("src/shell/FileTree.module.css", ".searchTrigger:hover"),
    ("src/shell/PropertiesPanel.module.css", ".addItem:hover"),
    ("src/shell/ExportDialog.module.css", ".formatChip:hover"),
    ("src/shell/ViewPane.module.css", ".sourceButton:hover"),
    // v0.15.2 步骤 08：错误条 / 空态里的「编辑源码」「重试」按钮在纸面上，悬停走 --hover。
    ("src/shell/ViewPane.module.css", ".retry:hover"),
    ("src/shell/ViewPane.module.css", ".errorAction:hover"),
    ("src/shell/ViewPane.module.css", ".emptyAction:hover"),
    ("src/shell/ViewPane.module.css", ".row:hover td"),
    ("src/shell/BoardPane.module.css", ".card:hover"),
    ("src/shell/BoardPane.module.css", ".card:focus-visible"),
    ("src/shell/CellEditor.module.css", ".chip:hover"),
    ("src/shell/CellEditor.module.css", ".chip:focus-visible"),
    (
        "src/shell/components/Button.module.css",
        ".ghost:hover:not(:disabled)",
    ),
    (
        "src/shell/components/Button.module.css",
        ".secondary:hover:not(:disabled)",
    ),
    (
        "src/shell/EditorRail.module.css",
        ".railButton:hover:not(:disabled)",
    ),
    (
        "src/shell/EditorRail.module.css",
        ".railButton:focus-visible",
    ),
];

type LegacyKey = (String, String, String, String);
type LegacyRow = (String, String, String, String, String);

fn builtin_legacy() -> Vec<LegacyRow> {
    vec![
        (
            "src/shell/CommandPalette.module.css".into(),
            ".srTitle".into(),
            "margin".into(),
            "-1px".into(),
            "屏幕阅读器专用标题的 visually-hidden 标准写法（1px clip + -1px margin）".into(),
        ),
        (
            "src/shell/UnifiedSearch.module.css".into(),
            ".srTitle".into(),
            "margin".into(),
            "-1px".into(),
            "同上".into(),
        ),
        (
            "src/shell/ViewPane.module.css".into(),
            ".row[data-error=\"true\"] td:first-child".into(),
            "box-shadow".into(),
            "inset 2px 0 0 var(--danger)".into(),
            "错误标记非选中；S1 已归 --danger；v0.6.0 S6 列为「不应统一」".into(),
        ),
        (
            "src/shell/BacklinksPanel.module.css".into(),
            ".tab".into(),
            "border-bottom".into(),
            "2px solid transparent".into(),
            "v0.10.2 复核保留：2px 是透明占位（提供线宽），颜色由 [aria-selected] 状态规则给；删掉会让激活线塌成 0".into(),
        ),
        (
            "src/shell/BacklinksPanel.module.css".into(),
            ".item".into(),
            "border-left".into(),
            "2px solid transparent".into(),
            "S6：左边界改透明占位（选中态走 --selected-line，实线会与它叠成 4px）；2px 宽度保留以免内容左移".into(),
        ),
        (
            "src/editor/editor.css".into(),
            ".cm-callout".into(),
            "border-left".into(),
            "3px solid var(--callout-bar)".into(),
            "callout 色条（3px 装饰）；v0.6.0 S1 判语义色".into(),
        ),
        (
            "src/editor/editor.css".into(),
            ".cm-margin-note".into(),
            "border-left".into(),
            "2px solid var(--accent)".into(),
            "v0.10.2 复核保留：spec §3.5「页边槽」批准的朱砂语义线（与 --selected-line 不同用途）".into(),
        ),
        (
            "src/shell/BoardPane.module.css".into(),
            ".column[data-over=\"true\"]".into(),
            "outline".into(),
            "2px dashed var(--text-secondary)".into(),
            "v0.15.2 步骤 07：拖放目标虚线环改中性色（朱砂唯一且克制，状态不用 --accent）；2px 是拖放可见性宽度，保留".into(),
        ),
        (
            "src/shell/BoardPane.module.css".into(),
            ".card[data-dragging=\"true\"]".into(),
            "outline".into(),
            "2px dashed var(--text-secondary)".into(),
            "v0.15.2 步骤 07：拖拽抬起虚线环改中性色（状态不用 --accent）；2px 是拖拽可见性宽度，保留".into(),
        ),
        (
            "src/editor/DocEditor.tsx".into(),
            ".cm-embed".into(),
            "borderLeft".into(),
            "2px solid var(--accent)".into(),
            "v0.10.2 复核保留：嵌入块的朱砂语义线（spec §2.3 嵌入渲染），与选中语言无关".into(),
        ),
    ]
}

// ────────────────────────────── 上下文 ──────────────────────────────

struct Ctx {
    root: PathBuf,
    failures: Vec<String>,
    stats: Vec<String>,
    legacy_allow: BTreeMap<LegacyKey, String>,
    legacy_hits: BTreeSet<LegacyKey>,
    tokens_css: String,
    all_defined: BTreeSet<String>,
    css_paths: Vec<PathBuf>,
    ts_paths: Vec<PathBuf>,
    light_block: String,
    declared: BTreeMap<String, String>,
    literal_hits: usize,
    undefined_hits: usize,
    muted_hits: usize,
    hotzone_hits: usize,
    interactive_checked: usize,
    converge_hits: usize,
    chrome_line_hits: usize,
    chrome_extra_hits: usize,
    paper_token_hits: usize,
    selected_hover_checked: usize,
    shorthand_hits: usize,
    width_checked: usize,
    design_hits: usize,
    design_checked: usize,
    global_token_hits: usize,
    marker_contrast: Vec<(String, f64)>,
    surface_contrast: Vec<(String, f64)>,
    hover_contrast: Vec<(String, f64)>,
    spec_checked: usize,
    spec_contrast_notes: Vec<String>,
    bundled_checked: usize,
    component_icon: BTreeMap<String, BTreeSet<String>>,
    pending_fix: BTreeMap<(String, String, String), String>,
    pending_fix_hits: BTreeSet<(String, String, String)>,
    real: bool,
}

impl Ctx {
    fn new(root: &Path, legacy_rows: Vec<LegacyRow>, real: bool) -> Self {
        let mut legacy_allow = BTreeMap::new();
        for row in legacy_rows {
            let key = (row.0, row.1, row.2, row.3);
            legacy_allow.insert(key, row.4);
        }
        Ctx {
            root: root.to_path_buf(),
            failures: Vec::new(),
            stats: Vec::new(),
            legacy_allow,
            legacy_hits: BTreeSet::new(),
            tokens_css: String::new(),
            all_defined: BTreeSet::new(),
            css_paths: Vec::new(),
            ts_paths: Vec::new(),
            light_block: String::new(),
            declared: BTreeMap::new(),
            literal_hits: 0,
            undefined_hits: 0,
            muted_hits: 0,
            hotzone_hits: 0,
            interactive_checked: 0,
            converge_hits: 0,
            chrome_line_hits: 0,
            chrome_extra_hits: 0,
            paper_token_hits: 0,
            selected_hover_checked: 0,
            shorthand_hits: 0,
            width_checked: 0,
            design_hits: 0,
            design_checked: 0,
            global_token_hits: 0,
            marker_contrast: Vec::new(),
            surface_contrast: Vec::new(),
            hover_contrast: Vec::new(),
            spec_checked: 0,
            spec_contrast_notes: Vec::new(),
            bundled_checked: 0,
            component_icon: BTreeMap::new(),
            pending_fix: BTreeMap::new(),
            pending_fix_hits: BTreeSet::new(),
            real,
        }
    }

    fn fail(&mut self, msg: impl Into<String>) {
        self.failures.push(msg.into());
    }

    fn report(&mut self, rel: &str, line_no: usize, msg: impl Into<String>) {
        self.failures
            .push(format!("{rel}:{line_no} {}", msg.into()));
    }

    fn stat(&mut self, line: impl Into<String>) {
        self.stats.push(line.into());
    }

    fn note_pending(&mut self, key: (String, String, String)) -> bool {
        if self.pending_fix.contains_key(&key) {
            self.pending_fix_hits.insert(key);
            true
        } else {
            false
        }
    }

    fn check_value(
        &mut self,
        rel: &str,
        sel: &str,
        line_no: usize,
        prop: &str,
        value: &str,
    ) -> usize {
        let bare = strip_funcs(value);
        let key: LegacyKey = (
            rel.to_string(),
            sel.to_string(),
            prop.to_string(),
            norm(value),
        );
        let legacy_reason = self.legacy_allow.get(&key).cloned();
        let mut n = 0usize;
        for (num, sign) in px_matches(&bare) {
            if HAIRLINE_PROPS.contains(&prop) && num == "1" {
                continue;
            }
            if legacy_reason.is_some() {
                self.legacy_hits.insert(key.clone());
                continue;
            }
            n += 1;
            self.report(
                rel,
                line_no,
                format!(
                    "{sel} {prop}: {} 含字面量 {sign}{num}px（应走 token）",
                    value.trim()
                ),
            );
        }
        n
    }
}

struct Report {
    stats: Vec<String>,
    failures: Vec<String>,
}

/// 从 tokens.css 抽取主题块（花括号配平）。
fn block_of(tokens_css: &str, selector_re: &Regex) -> String {
    let Some(m) = selector_re.find(tokens_css) else {
        return String::new();
    };
    let bytes = tokens_css.as_bytes();
    let mut idx = m.end();
    let mut depth = 1i32;
    while idx < bytes.len() && depth > 0 {
        match bytes[idx] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        idx += 1;
    }
    let end = idx.saturating_sub(1);
    if end < m.end() {
        String::new()
    } else {
        tokens_css[m.end()..end].to_string()
    }
}

fn theme_light_re() -> &'static Regex {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#":root\s*,\s*\[data-theme="light"\]\s*\{"#).unwrap());
    &R
}
fn theme_dark_re() -> &'static Regex {
    static R: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"\[data-theme="dark"\]\s*\{"#).unwrap());
    &R
}

/// 取 token 在某个主题块里的定义值。
fn token_value(block: &str, name: &str) -> Option<String> {
    let pat = format!(r"{}\s*:\s*([^;]+);", regex::escape(name));
    let re = Regex::new(&pat).ok()?;
    re.captures(block).map(|c| c[1].trim().to_string())
}

/// 加载旧脚本自检用的 legacy 覆盖 JSON（`[[file, sel, prop, value, reason], …]`）。
fn load_legacy(path: &Path) -> Result<Vec<LegacyRow>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let arr = v
        .as_array()
        .ok_or_else(|| "legacy 覆盖必须是 JSON 数组".to_string())?;
    let mut rows = Vec::new();
    for item in arr {
        let parts = item
            .as_array()
            .ok_or_else(|| "legacy 每行必须是字符串数组".to_string())?;
        if parts.len() < 5 {
            return Err("legacy 每行需要 5 个字符串".into());
        }
        let mut s = Vec::new();
        for p in parts.iter().take(5) {
            s.push(
                p.as_str()
                    .ok_or_else(|| "legacy 元素必须是字符串".to_string())?
                    .to_string(),
            );
        }
        rows.push((
            s[0].clone(),
            s[1].clone(),
            s[2].clone(),
            s[3].clone(),
            s[4].clone(),
        ));
    }
    Ok(rows)
}

// ────────────────────────────── 入口 ──────────────────────────────

pub fn run(args: &[String]) -> i32 {
    let mut positional: Vec<String> = Vec::new();
    for a in args {
        match a.as_str() {
            "-h" | "--help" => {
                println!("用法：xtask design-check [<root> [legacy-override.json]]");
                return 0;
            }
            "--self-test" => {
                eprintln!(
                    "design-check 的自检在 `cargo test -p xtask` 中；--self-test 不再单独提供"
                );
                return 2;
            }
            _ => positional.push(a.clone()),
        }
    }
    let root = positional
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(util::root);
    let legacy_arg = positional.get(1).map(PathBuf::from);
    let real = legacy_arg.is_none();
    let legacy_rows = match &legacy_arg {
        Some(p) => match load_legacy(p) {
            Ok(rows) => rows,
            Err(e) => {
                eprintln!("design-check: legacy 覆盖读取失败：{e}");
                return 1;
            }
        },
        None => builtin_legacy(),
    };
    let report = check(&root, legacy_rows, real);
    for s in &report.stats {
        println!("{s}");
    }
    if !report.failures.is_empty() {
        eprintln!("设计一致性检查失败：{} 处", report.failures.len());
        for f in &report.failures {
            eprintln!("{f}");
        }
        1
    } else {
        println!("设计一致性检查通过");
        0
    }
}

// ────────────────────────────── 主流程 ──────────────────────────────

fn check(root: &Path, legacy_rows: Vec<LegacyRow>, real: bool) -> Report {
    let mut cx = Ctx::new(root, legacy_rows, real);

    let tokens_path = root.join("src/design/tokens.css");
    let tokens_css = strip_comments(&util::read(&tokens_path));
    cx.tokens_css = tokens_css.clone();

    // ── 1) mermaid 兜底表 vs tokens.css 浅色块 ──
    if let Some(m) = theme_light_re().find(&tokens_css) {
        let _ = m;
        cx.light_block = block_of(&tokens_css, theme_light_re());
    } else {
        cx.fail("tokens.css 找不到浅色块选择器 `:root, [data-theme=\"light\"] {`");
    }
    if !cx.light_block.is_empty() || theme_light_re().is_match(&tokens_css) {
        let decl_re = Regex::new(r"(--[a-z0-9-]+)\s*:\s*([^;]+);").unwrap();
        let mut declared = BTreeMap::new();
        for c in decl_re.captures_iter(&cx.light_block) {
            declared.insert(c[1].to_string(), norm(&c[2]));
        }
        cx.declared = declared;
    }

    let mermaid_src = util::read(&root.join("src/editor/renderMermaid.ts"));
    let table_re = Regex::new(r"(?s)MERMAID_TOKEN_FALLBACK[^=]*=\s*\{(.*?)\n\};").unwrap();
    if let Some(table) = table_re.captures(&mermaid_src) {
        let entry_re = Regex::new(r#"(?m)"(--[a-z0-9-]+)"\s*:\s*(.+?),\s*$"#).unwrap();
        let mut fallbacks: Vec<(String, String)> = Vec::new();
        for c in entry_re.captures_iter(&table[1]) {
            let raw = c[2]
                .trim()
                .trim_matches(',')
                .trim_matches(|ch| ch == '\'' || ch == '"')
                .trim();
            fallbacks.push((c[1].to_string(), norm(raw)));
        }
        if fallbacks.is_empty() {
            cx.fail("MERMAID_TOKEN_FALLBACK 表解析为空（正则未匹配）");
        }
        for (name, fallback) in &fallbacks {
            match cx.declared.get(name) {
                None => cx.fail(format!("tokens.css 浅色块缺少 {name}（兜底表里有）")),
                Some(actual) if actual != fallback => cx.fail(format!(
                    "{name} 兜底值与 tokens.css 不一致：兜底 {} vs tokens {}",
                    py_repr(fallback),
                    py_repr(actual)
                )),
                _ => {}
            }
        }
        cx.stat(format!("  mermaid 兜底表：{} 项已对拍", fallbacks.len()));
    } else {
        cx.fail("renderMermaid.ts 找不到 MERMAID_TOKEN_FALLBACK 表");
    }

    // ── 1b) motion.ts 的 MOTION_TOKEN_FALLBACK vs tokens.css 浅色块 ──
    let motion_src = util::read(&root.join("src/shell/motion.ts"));
    let motion_table_re = Regex::new(r"(?s)MOTION_TOKEN_FALLBACK[^=]*=\s*\{(.*?)\n\};").unwrap();
    if let Some(table) = motion_table_re.captures(&motion_src) {
        let entry_re = Regex::new(r#"(?m)"(--[a-z0-9-]+)"\s*:\s*(.+?)\s*,?\s*$"#).unwrap();
        let mut fallbacks: Vec<(String, String)> = Vec::new();
        for c in entry_re.captures_iter(&table[1]) {
            let raw = c[2]
                .trim()
                .trim_matches(',')
                .trim_matches(|ch| ch == '\'' || ch == '"')
                .trim();
            fallbacks.push((c[1].to_string(), norm(raw)));
        }
        if fallbacks.is_empty() {
            cx.fail("MOTION_TOKEN_FALLBACK 表解析为空（正则未匹配）");
        }
        for (name, fallback) in &fallbacks {
            match cx.declared.get(name) {
                None => cx.fail(format!("tokens.css 浅色块缺少 {name}（motion 兜底表里有）")),
                Some(actual) if actual != fallback => cx.fail(format!(
                    "{name} 兜底值与 tokens.css 不一致：兜底 {} vs tokens {}",
                    py_repr(fallback),
                    py_repr(actual)
                )),
                _ => {}
            }
        }
        cx.stat(format!("  motion 兜底表：{} 项已对拍", fallbacks.len()));
    } else {
        cx.fail("motion.ts 找不到 MOTION_TOKEN_FALLBACK 表");
    }

    // ── 2) 断点：breakpoints.ts vs CSS @media ──
    let bp_src = util::read(&root.join("src/shell/breakpoints.ts"));
    let const_re = Regex::new(r"export const ([A-Z_]+) = (\d+);").unwrap();
    let mut consts: BTreeMap<String, i64> = BTreeMap::new();
    for c in const_re.captures_iter(&bp_src) {
        if let Ok(v) = c[2].parse::<i64>() {
            consts.insert(c[1].to_string(), v);
        }
    }
    let narrow = consts.get("NARROW_MAX").copied();
    let compact = consts.get("COMPACT_MAX").copied();
    if let (Some(narrow), Some(compact)) = (narrow, compact) {
        let mut allowed: BTreeSet<i64> = BTreeSet::new();
        allowed.insert(narrow);
        allowed.insert(compact);
        allowed.insert(720);
        let allowed_list: Vec<i64> = allowed.iter().copied().collect();
        let css_files = util::walk_ext(&root.join("src"), &["css"], &[]);
        let media_re = Regex::new(r"@media\s*\(max-width:\s*(\d+)px\)").unwrap();
        let mut seen_narrow: Vec<String> = Vec::new();
        let mut seen_compact: Vec<String> = Vec::new();
        for path in &css_files {
            let css = util::read(path);
            let rel = util::rel_posix(root, path);
            for c in media_re.captures_iter(&css) {
                let width = c[1].parse::<i64>().unwrap_or(-1);
                if !allowed.contains(&width) {
                    cx.report(
                        &rel,
                        util::line_of(&css, c.get(0).unwrap().start()),
                        format!(
                            "出现未登记断点 {width}px（允许：{}）",
                            py_int_list(&allowed_list)
                        ),
                    );
                }
                if width == narrow {
                    seen_narrow.push(rel.clone());
                }
                if width == compact {
                    seen_compact.push(rel.clone());
                }
            }
        }
        if seen_narrow.len() < 2 {
            cx.fail(format!(
                "880px 窄屏断点只在 {} 个 CSS 出现（应 ≥2）",
                seen_narrow.len()
            ));
        }
        if seen_compact.is_empty() {
            cx.fail("520px 紧凑断点未在任何 CSS 出现（<520px 必然横向溢出）");
        }
        cx.stat(format!(
            "  断点：880px × {} 文件、520px × {} 文件；已扫描 {} 个 CSS",
            seen_narrow.len(),
            seen_compact.len(),
            css_files.len()
        ));
    } else {
        cx.fail("breakpoints.ts 缺少 NARROW_MAX / COMPACT_MAX");
    }

    // ── 3–8) 组件样式 token 纪律 ──
    cx.css_paths = util::walk_ext(&root.join("src"), &["css"], &[]);
    let mut ts = util::walk_ext(&root.join("src"), &["ts"], &[]);
    ts.extend(util::walk_ext(&root.join("src"), &["tsx"], &[]));
    ts.sort();
    cx.ts_paths = ts;

    let all_defined_re = Regex::new(r"(--[a-z0-9-]+)\s*:").unwrap();
    let mut all_defined: BTreeSet<String> = BTreeSet::new();
    for c in all_defined_re.captures_iter(&cx.tokens_css) {
        all_defined.insert(c[1].to_string());
    }
    for path in &cx.css_paths {
        let stripped = strip_comments(&util::read(path));
        for c in all_defined_re.captures_iter(&stripped) {
            all_defined.insert(c[1].to_string());
        }
    }
    cx.all_defined = all_defined;

    let mut pointer_selectors: BTreeMap<String, Vec<(String, String, usize)>> = BTreeMap::new();
    let mut pseudo_expand: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    let css_paths = cx.css_paths.clone();
    let all_defined = cx.all_defined.clone();

    // 第一遍：伪元素外扩
    let expand_re = Regex::new(r"::(?:after|before).*$").unwrap();
    let inset_re = Regex::new(r"inset\s*:\s*-\d").unwrap();
    let margin_re = Regex::new(r"margin\s*:\s*-\d").unwrap();
    for path in &css_paths {
        let css = util::read(path);
        let rel = util::rel_posix(root, path);
        let css_nc = strip_comments(&css);
        for m in rule_re().captures_iter(&css_nc) {
            let sel = norm(&m[1]);
            let body = &m[2];
            if (sel.contains("::after") || sel.contains("::before"))
                && (inset_re.is_match(body) || margin_re.is_match(body))
            {
                let base = expand_re.replace(&sel, "").trim().to_string();
                pseudo_expand.entry(rel.clone()).or_default().insert(base);
            }
        }
    }

    // 第二遍：规则块 / 声明
    for path in &css_paths {
        let css = util::read(path);
        let rel = util::rel_posix(root, path);
        let css_nc = strip_comments(&css);
        for m in rule_re().captures_iter(&css_nc) {
            let g1 = m.get(1).unwrap().as_str();
            let body = m.get(2).unwrap().as_str();
            let sel = norm(g1);
            let lead = g1.len() - g1.trim_start().len();
            let sel_offset = m.get(1).unwrap().start() + lead;
            let line_no = util::line_of(&css_nc, sel_offset);
            if body.contains("cursor: pointer") {
                pointer_selectors.entry(rel.clone()).or_default().push((
                    sel.clone(),
                    body.to_string(),
                    line_no,
                ));
            }
            for dm in decl_re().captures_iter(body) {
                let prop = dm[1].trim();
                let value = dm[2].trim();
                let decl_line = util::line_of(
                    &css_nc,
                    m.get(2).unwrap().start() + dm.get(0).unwrap().start(),
                );
                if SPACING_PROPS.contains(&prop) || HAIRLINE_PROPS.contains(&prop) {
                    cx.literal_hits += cx.check_value(&rel, &sel, decl_line, prop, value);
                }
                for vm in var_ref_re().captures_iter(value) {
                    let name = &vm[1];
                    if !all_defined.contains(name) {
                        cx.undefined_hits += 1;
                        cx.report(
                            &rel,
                            decl_line,
                            format!("{prop} 引用未定义的自定义属性 {name}"),
                        );
                    }
                }
                if prop == "color"
                    && muted_var_re().is_match(value)
                    && !muted_ok_selector().is_match(&sel)
                {
                    cx.muted_hits += 1;
                    cx.report(
                        &rel,
                        decl_line,
                        format!("{sel} 用 --muted 作 color（tokens.css:38 只留给图标与装饰）"),
                    );
                }
            }
        }
    }

    // ── 3/7) TS 侧 StyleModule / 样式对象里的字面量 ──
    let ts_paths = cx.ts_paths.clone();
    for path in &ts_paths {
        let src = util::read(path);
        let rel = util::rel_posix(root, path);
        for m in ts_style_re().captures_iter(&src) {
            let prop = &m[1];
            let value = &m[2];
            let line_no = util::line_of(&src, m.get(0).unwrap().start());
            let sel = enclosing_key(&src, m.get(0).unwrap().start());
            let bare = strip_funcs(value);
            let key: LegacyKey = (rel.clone(), sel.clone(), prop.to_string(), norm(value));
            let legacy_reason = cx.legacy_allow.get(&key).cloned();
            for (num, sign) in px_matches(&bare) {
                if TS_HAIRLINE_PROPS.contains(&prop) && num == "1" {
                    continue;
                }
                if legacy_reason.is_some() {
                    cx.legacy_hits.insert(key.clone());
                    continue;
                }
                cx.literal_hits += 1;
                cx.report(
                    &rel,
                    line_no,
                    format!("{sel} {prop}: \"{value}\" 含字面量 {sign}{num}px（应走 token）"),
                );
            }
        }
        // ── 4) 引用未定义的自定义属性（TS/TSX 侧） ──
        for vm in var_ref_re().captures_iter(&src) {
            let name = &vm[1];
            if !all_defined.contains(name) {
                cx.undefined_hits += 1;
                let line_no = util::line_of(&src, vm.get(0).unwrap().start());
                cx.report(
                    &rel,
                    line_no,
                    format!("引用未定义的自定义属性 {name}（TS/TSX 侧）"),
                );
            }
        }
    }

    // ── 5b) --muted 被 color 消费的中间变量 ──
    let muted_def_re = Regex::new(r"(--[a-z0-9-]+)\s*:\s*([^;]*var\(\s*--muted[^;]*);").unwrap();
    for path in &css_paths {
        let css = util::read(path);
        let rel = util::rel_posix(root, path);
        for m in muted_def_re.captures_iter(&css) {
            let var_name = &m[1];
            let line_no = util::line_of(&css, m.get(0).unwrap().start());
            let consumer_re =
                Regex::new(&format!(r"color\s*:\s*var\(\s*{}", regex::escape(var_name))).unwrap();
            let mut consumers: Vec<String> = Vec::new();
            for cm in rule_re().captures_iter(&css) {
                if consumer_re.is_match(cm.get(0).unwrap().as_str()) {
                    consumers.push(norm(&cm[1]));
                }
            }
            if !consumers.is_empty() {
                cx.muted_hits += 1;
                cx.report(
                    &rel,
                    line_no,
                    format!(
                        "{var_name} 派生自 --muted 且被 color 消费（{}）——可读文本应用 --text-secondary",
                        consumers[0]
                    ),
                );
            }
        }
    }

    // ── 8) 死 token：定义了但全仓零消费 ──
    let mut consumed: BTreeSet<String> = BTreeSet::new();
    let mut css_var_consumed: BTreeSet<String> = BTreeSet::new();
    for path in &css_paths {
        let stripped = strip_comments(&util::read(path));
        for c in var_ref_re().captures_iter(&stripped) {
            let name = c[1].to_string();
            consumed.insert(name.clone());
            css_var_consumed.insert(name);
        }
    }
    let string_literal_re = Regex::new(r#"["'`](--[a-z0-9-]+)["'`]"#).unwrap();
    for path in &ts_paths {
        let src = util::read(path);
        for c in var_ref_re().captures_iter(&src) {
            let name = c[1].to_string();
            consumed.insert(name.clone());
            css_var_consumed.insert(name);
        }
        for c in string_literal_re.captures_iter(&src) {
            consumed.insert(c[1].to_string());
        }
    }
    let mut extras: Vec<PathBuf> = Vec::new();
    let index_html = root.join("index.html");
    if index_html.exists() {
        extras.push(index_html);
    }
    extras.extend(util::walk_ext(
        &root.join("docs/design/mockups"),
        &["html"],
        &[],
    ));
    for extra in &extras {
        let text = util::read(extra);
        for c in var_ref_re().captures_iter(&text) {
            let name = c[1].to_string();
            consumed.insert(name.clone());
            css_var_consumed.insert(name);
        }
        for c in string_literal_re.captures_iter(&text) {
            consumed.insert(c[1].to_string());
        }
    }
    let dead_tokens: Vec<String> = cx
        .all_defined
        .iter()
        .filter(|t| !consumed.contains(*t))
        .cloned()
        .collect();
    for name in &dead_tokens {
        cx.fail(format!(
            "死 token：{name} 已定义但零消费（CSS var() / TS var() / TS 字符串 / index.html / mockup 均未引用）——删掉它，或给它一个真实使用点"
        ));
    }

    // ── 8b) setProperty 写入的 token 必须有 CSS var() 消费者 ──
    let set_property_re = Regex::new(r#"setProperty\(\s*["'`](--[a-z0-9-]+)["'`]"#).unwrap();
    let mut set_property_tokens: BTreeSet<String> = BTreeSet::new();
    for path in &ts_paths {
        let src = util::read(path);
        for c in set_property_re.captures_iter(&src) {
            set_property_tokens.insert(c[1].to_string());
        }
    }
    for name in set_property_tokens
        .iter()
        .filter(|n| !css_var_consumed.contains(*n))
    {
        cx.fail(format!(
            "setProperty 写入的 {name} 无 CSS var() 消费者——对应的设置项是空操作（用户在设置里打开它，界面毫无变化）"
        ));
    }

    // ── 存量债清单腐化检测 ──
    let stale: Vec<LegacyKey> = cx
        .legacy_allow
        .keys()
        .filter(|k| !cx.legacy_hits.contains(*k))
        .cloned()
        .collect();
    for key in &stale {
        let reason = cx.legacy_allow.get(key).cloned().unwrap_or_default();
        cx.fail(format!(
            "LEGACY_ALLOW 条目已失效（清单腐化，必须删除该条）：{} {} {}: {} —— 原原因：{}",
            key.0, key.1, key.2, key.3, reason
        ));
    }

    // ── 6) 可交互控件热区 ≥ 24×24 ──
    let mut component_icon: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let import_re = Regex::new(r#"import styles from "\./(\w+)\.module\.css""#).unwrap();
    let button_re = Regex::new(r#"(?s)<Button\b[^>]*\bsize="icon"[^>]*>"#).unwrap();
    let class_re = Regex::new(r"className=\{?\s*styles\.(\w+)").unwrap();
    for path in &ts_paths {
        let src = util::read(path);
        if !src.contains("size=\"icon\"") {
            continue;
        }
        let Some(im) = import_re.captures(&src) else {
            continue;
        };
        let css_rel = util::rel_posix(
            root,
            &path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(format!("{}.module.css", &im[1])),
        );
        for m in button_re.captures_iter(&src) {
            if let Some(cm) = class_re.captures(&m[0]) {
                component_icon
                    .entry(css_rel.clone())
                    .or_default()
                    .insert(cm[1].to_string());
            }
        }
    }
    for path in &css_paths {
        let rel = util::rel_posix(root, path);
        let expanded = pseudo_expand.get(&rel).cloned().unwrap_or_default();
        let Some(selectors) = pointer_selectors.get(&rel).cloned() else {
            continue;
        };
        for (sel, body, line_no) in &selectors {
            cx.interactive_checked += 1;
            let base = sel.split(',').next().unwrap_or("").trim().to_string();
            if expanded
                .iter()
                .any(|e| base == *e || base.starts_with(e.as_str()))
            {
                continue;
            }
            let explicit_small: Vec<String> = size_re()
                .captures_iter(body)
                .filter(|m| m[2].parse::<f64>().unwrap_or(0.0) < MIN_HIT)
                .map(|m| format!("{}={}px", &m[1], &m[2]))
                .collect();
            let is_superscript = superscript_re().is_match(body);
            let base_cls = base.trim_start_matches('.');
            if component_icon
                .get(&rel)
                .map(|s| s.contains(base_cls))
                .unwrap_or(false)
            {
                continue;
            }
            if explicit_small.is_empty() && !is_superscript {
                continue;
            }
            if has_size_guarantee(body) {
                continue;
            }
            cx.hotzone_hits += 1;
            let why = if !explicit_small.is_empty() {
                format!(
                    "显式声明了小于 {MIN_HIT}px 的尺寸（{}）",
                    explicit_small.join(", ")
                )
            } else {
                "上标类标记（line-height:0 / vertical-align:super）高度必然塌到字号".to_string()
            };
            cx.report(
                &rel,
                *line_no,
                format!(
                    "{sel} 是 cursor:pointer 且{why}，但未给 ≥{MIN_HIT}×{MIN_HIT} 命中区，也无 ::after/::before 负 inset 外扩"
                ),
            );
        }
    }
    cx.component_icon = component_icon;

    // ── 9–12) v0.6.0 S5 硬编码收敛 ──
    let border_literal_ts_re = Regex::new(
        r#"(?:border|borderTop|borderRight|borderBottom|borderLeft)\s*:\s*"1px solid var\(--hairline\)""#,
    )
    .unwrap();
    let fw_literal_re = Regex::new(r"font-weight\s*:\s*\d+").unwrap();
    let fw_literal_ts_re = Regex::new(r#"fontWeight\s*:\s*"\d+""#).unwrap();
    let lh_literal_re = Regex::new(r"line-height\s*:\s*([0-9.]+)\s*;").unwrap();
    let lh_literal_ts_re = Regex::new(r#"lineHeight\s*:\s*"([0-9.]+)""#).unwrap();
    let ctrl_h_re = Regex::new(r"(height|min-height|line-height)\s*:\s*(28|30|32|36)px\b").unwrap();
    let ctrl_h_ts_re =
        Regex::new(r#"(?:height|minHeight|lineHeight)\s*:\s*"(?:28|30|32|36)px""#).unwrap();

    let border_re_for_css = Regex::new(
        r"border(?:-(?:top|right|bottom|left))?\s*:\s*1px\s+solid\s+var\(\s*--hairline\s*\)",
    )
    .unwrap();
    for path in &css_paths {
        let css = strip_comments(&util::read(path));
        let rel = util::rel_posix(root, path);
        for (rx, label) in [
            (
                &border_re_for_css,
                "边框必须走 var(--hairline) / --border-control / --quote-bar（三者均为含线宽线型的简写 token）",
            ),
            (&fw_literal_re, "font-weight 必须走 var(--fw-*)"),
            (
                &ctrl_h_re,
                "控件高必须走 var(--control-h) / --control-h-lg / --table-row-h / --panel-tab-h",
            ),
        ] {
            for (start, c) in bounded_matches(rx, &css, forbid_word_hyphen) {
                let _ = start;
                cx.converge_hits += 1;
                cx.report(
                    &rel,
                    util::line_of(&css, c.get(0).unwrap().start()),
                    format!("{label}：{}", c[0].trim()),
                );
            }
        }
        for m in lh_literal_re.captures_iter(&css) {
            if LH_EXEMPT.contains(&&m[1]) {
                continue;
            }
            cx.converge_hits += 1;
            cx.report(
                &rel,
                util::line_of(&css, m.get(0).unwrap().start()),
                format!(
                    "line-height 必须走 var(--lh-*)（豁免 0 / 1）：{}",
                    m[0].trim()
                ),
            );
        }
    }
    for path in &ts_paths {
        let src = util::read(path);
        let rel = util::rel_posix(root, path);
        for (rx, label) in [
            (
                &border_literal_ts_re,
                "边框必须走 var(--hairline) / --border-control / --quote-bar（三者均为含线宽线型的简写 token）",
            ),
            (&fw_literal_ts_re, "fontWeight 必须走 var(--fw-*)"),
            (&ctrl_h_ts_re, "控件高必须走 token"),
        ] {
            for (_, c) in bounded_matches(rx, &src, forbid_word_hyphen) {
                cx.converge_hits += 1;
                cx.report(
                    &rel,
                    util::line_of(&src, c.get(0).unwrap().start()),
                    format!("{label}：{}", c[0].trim()),
                );
            }
        }
        for m in lh_literal_ts_re.captures_iter(&src) {
            if LH_EXEMPT.contains(&&m[1]) {
                continue;
            }
            cx.converge_hits += 1;
            cx.report(
                &rel,
                util::line_of(&src, m.get(0).unwrap().start()),
                format!(
                    "lineHeight 必须走 var(--lh-*)（豁免 0 / 1）：{}",
                    m[0].trim()
                ),
            );
        }
    }
    cx.stat(format!(
        "  token 纪律：字面量 {} 处、未定义 token {} 处、--muted 文字色 {} 处、热区不足 {}/{} 个可交互选择器",
        cx.literal_hits, cx.undefined_hits, cx.muted_hits, cx.hotzone_hits, cx.interactive_checked
    ));
    cx.stat(format!(
        "  硬编码收敛：{} 处（--border / --fw-* / --lh-* / 控件高；豁免 line-height 0 与 1）",
        cx.converge_hits
    ));
    cx.stat(format!(
        "  图标按钮：<Button size=\"icon\"> 覆盖 {} 个 class（{} 个 CSS module）；命中区由组件 .icon::after 保证 ≥24×24",
        cx.component_icon.values().map(|v| v.len()).sum::<usize>(),
        cx.component_icon.len()
    ));
    cx.stat(format!(
        "  发丝类属性：受检 {} 个属性（含 border/outline/box-shadow）；存量债豁免 {}/{} 条命中",
        SPACING_PROPS.len() + HAIRLINE_PROPS.len(),
        cx.legacy_hits.len(),
        cx.legacy_allow.len()
    ));
    cx.stat(format!(
        "  死 token：定义 {} 个、零消费 {} 个（消费面含 CSS/TS var()、TS 字符串、index.html、mockup）",
        cx.all_defined.len(),
        dead_tokens.len()
    ));

    // ── 13) --text-marker 必须是字面色值且与 --text-secondary 对比度 ≥1.5:1 ──
    let light_block = block_of(&cx.tokens_css, theme_light_re());
    let dark_block = block_of(&cx.tokens_css, theme_dark_re());
    for (label, sel) in [("浅色", theme_light_re()), ("深色", theme_dark_re())] {
        let block = block_of(&cx.tokens_css, sel);
        if block.is_empty() {
            cx.fail(format!(
                "tokens.css 找不到{label}块（规则 13 无法校验 --text-marker）"
            ));
            continue;
        }
        let marker = token_value(&block, "--text-marker");
        let secondary = token_value(&block, "--text-secondary");
        let (Some(marker), Some(secondary)) = (marker, secondary) else {
            cx.fail(format!(
                "tokens.css {label}块缺少 --text-marker 或 --text-secondary（规则 13）"
            ));
            continue;
        };
        let m_rgb = parse_hex(&marker);
        let s_rgb = parse_hex(&secondary);
        let Some(m_rgb) = m_rgb else {
            cx.fail(format!(
                "--text-marker 必须是字面色值（#rgb / #rrggbb），{label}档当前为 {}——派生值（color-mix / var）无法机械校验「与注释可区分」",
                py_repr(&marker)
            ));
            continue;
        };
        let Some(s_rgb) = s_rgb else {
            cx.fail(format!(
                "--text-secondary 必须是字面色值，{label}档当前为 {}",
                py_repr(&secondary)
            ));
            continue;
        };
        let ratio = contrast(m_rgb, s_rgb);
        cx.marker_contrast.push((label.to_string(), ratio));
        if ratio < MARKER_MIN_CONTRAST {
            cx.fail(format!(
                "--text-marker 与 --text-secondary 的对比度 {}:1 < {}:1（{label}档）——spec §3.5 要求标记与注释的染色可区分",
                f2(ratio),
                g(MARKER_MIN_CONTRAST)
            ));
        }
    }
    cx.stat(format!(
        "  标记染色：--text-marker vs --text-secondary 对比度 {}（门槛 ≥ {}:1）",
        cx.marker_contrast
            .iter()
            .map(|(k, v)| format!("{k} {}:1", f2(*v)))
            .collect::<Vec<_>>()
            .join("、"),
        g(MARKER_MIN_CONTRAST)
    ));

    // ── 1c) 导出 SVG 的墨色 vs tokens.css 浅色 --ink ──
    let export_src = root.join("src/ipc/exportAssets.ts");
    if export_src.exists() {
        let exp_src = util::read(&export_src);
        let exp_re = Regex::new(r#"EXPORT_INK\s*=\s*"([^"]+)""#).unwrap();
        let exp = exp_re.captures(&exp_src);
        let ink = token_value(&light_block, "--ink");
        match (exp, ink) {
            (None, _) => cx.fail("exportAssets.ts 找不到 EXPORT_INK 常量（规则 1c）"),
            (Some(exp), Some(ink)) => {
                let got = exp[1].to_string();
                if norm(&got).to_lowercase() != norm(&ink).to_lowercase() {
                    cx.fail(format!(
                        "导出 SVG 墨色 EXPORT_INK={} 与浅色 --ink={} 不一致（规则 1c）——导出恒为浅色纸面，必须用浅色 --ink",
                        py_repr(&got),
                        py_repr(&ink)
                    ));
                }
            }
            _ => {}
        }
    }

    // ── 14–18) 感知质量 ──
    let theme_defs: [(&str, String); 2] = [
        ("浅色", light_block.clone()),
        ("深色", format!("{dark_block}\n{light_block}")),
    ];
    let surface_pairs: [(&str, &str, f64); 3] = [
        ("--paper", "--shell", SURFACE_MIN_CONTRAST),
        ("--raised", "--shell", SURFACE_INNER_CONTRAST),
        ("--paper", "--raised", SURFACE_INNER_CONTRAST),
    ];
    for (label, _combined) in &theme_defs {
        let block_here = block_of(
            &cx.tokens_css,
            if *label == "浅色" {
                theme_light_re()
            } else {
                theme_dark_re()
            },
        );
        if block_here.is_empty() {
            cx.fail(format!(
                "tokens.css 找不到{label}块（规则 14 无法校验面差）"
            ));
            continue;
        }
        for (a_name, b_name, threshold) in surface_pairs {
            let a_raw = token_value(&block_here, a_name);
            let b_raw = token_value(&block_here, b_name);
            let (Some(a_raw), Some(b_raw)) = (a_raw, b_raw) else {
                cx.fail(format!(
                    "tokens.css {label}块缺少 {a_name} 或 {b_name}（规则 14）"
                ));
                continue;
            };
            let a = resolve_color(&a_raw, &block_here, 0);
            let b = resolve_color(&b_raw, &block_here, 0);
            let (Some(a), Some(b)) = (a, b) else {
                cx.fail(format!(
                    "tokens.css {label}块 {a_name}/{b_name} 的值无法解析为颜色（规则 14）：{} / {}",
                    py_repr(&a_raw),
                    py_repr(&b_raw)
                ));
                continue;
            };
            let ratio = contrast(a.0, b.0);
            cx.surface_contrast
                .push((format!("{label} {a_name}↔{b_name}"), ratio));
            if ratio < threshold {
                cx.fail(format!(
                    "相邻面 {a_name} ↔ {b_name} 对比度 {}:1 < {}:1（{label}档）——低于 {}:1 时肉眼不可分辨（spec §3.5「结构」/ ADR-0036）",
                    f2(ratio),
                    g(threshold),
                    g(threshold)
                ));
            }
        }
    }
    cx.stat(format!(
        "  面差：{}（门槛 ≥ {}:1）",
        cx.surface_contrast
            .iter()
            .map(|(k, v)| format!("{k} {}:1", f2(*v)))
            .collect::<Vec<_>>()
            .join("、"),
        g(SURFACE_MIN_CONTRAST)
    ));

    for (label, _combined) in &theme_defs {
        let block_here = block_of(
            &cx.tokens_css,
            if *label == "浅色" {
                theme_light_re()
            } else {
                theme_dark_re()
            },
        );
        if block_here.is_empty() {
            continue;
        }
        let hover_raw = token_value(&block_here, "--hover");
        let shell_raw = token_value(&block_here, "--shell");
        let paper_raw = token_value(&block_here, "--paper");
        let (Some(hover_raw), Some(shell_raw), Some(paper_raw)) = (hover_raw, shell_raw, paper_raw)
        else {
            cx.fail(format!(
                "tokens.css {label}块缺少 --hover / --shell / --paper（规则 15）"
            ));
            continue;
        };
        let hover = resolve_color(&hover_raw, &block_here, 0);
        let shell = resolve_color(&shell_raw, &block_here, 0);
        let paper = resolve_color(&paper_raw, &block_here, 0);
        let (Some(hover), Some(shell), Some(paper)) = (hover, shell, paper) else {
            cx.fail(format!(
                "tokens.css {label}块 --hover 无法解析为颜色（规则 15）：{}",
                py_repr(&hover_raw)
            ));
            continue;
        };
        for (bg_name, bg) in [("--shell", shell), ("--paper", paper)] {
            let ratio = contrast(over(hover, bg.0), bg.0);
            cx.hover_contrast
                .push((format!("{label} {bg_name}"), ratio));
            if ratio < HOVER_MIN_CONTRAST {
                cx.fail(format!(
                    "--hover 叠在 {bg_name} 上的可见度 {}:1 < {}:1（{label}档）——等于没有 hover 反馈（spec §3.5「色」/ ADR-0036）",
                    f2(ratio),
                    g(HOVER_MIN_CONTRAST)
                ));
            }
        }
    }
    cx.stat(format!(
        "  hover 可见度：{}（门槛 ≥ {}:1）；外壳结构线违规 {} 处（白名单：区域线 5 处 + 数据表格 / chips / 落区虚线 / 窗口边缘）",
        cx.hover_contrast
            .iter()
            .map(|(k, v)| format!("{k} {}:1", f2(*v)))
            .collect::<Vec<_>>()
            .join("、"),
        g(HOVER_MIN_CONTRAST),
        cx.chrome_line_hits + cx.chrome_extra_hits
    ));

    // ── 17) 字号 token ≥ 12px ──
    let fs_re = Regex::new(r"(--fs-[a-z0-9-]+)\s*:\s*([\d.]+)px").unwrap();
    let fs_hits: Vec<(String, String)> = fs_re
        .captures_iter(&cx.tokens_css)
        .map(|m| (m[1].to_string(), m[2].to_string()))
        .collect();
    for (name, num) in fs_hits {
        let val = num.parse::<f64>().unwrap_or(0.0);
        if val < 12.0 {
            cx.fail(format!(
                "{name} = {num}px < 12px（规则 17）——11px 及以下只够徽标，读起来是「看不清」而不是「克制」（spec §3.5「界面字号」）"
            ));
        }
    }

    // ── 18) 状态 token 不得派生自 --accent ──
    for (label, _block) in &theme_defs {
        let block_here = block_of(
            &cx.tokens_css,
            if *label == "浅色" {
                theme_light_re()
            } else {
                theme_dark_re()
            },
        );
        if block_here.is_empty() {
            continue;
        }
        for name in STATE_TOKENS {
            let Some(raw) = token_value(&block_here, name) else {
                continue;
            };
            if raw.contains("--accent") {
                cx.fail(format!(
                    "{name} 派生自 --accent（{label}档，当前 {}）——状态与选中一律由面表达，不得派生自品牌强调色（规则 18 / spec §3.5「色」）",
                    py_repr(&raw)
                ));
            }
        }
    }

    // ── 16) 外壳 1px 结构线只允许出现在区域线白名单上 ──
    for path in &css_paths {
        let rel = util::rel_posix(root, path);
        if rel.starts_with("src/editor/") {
            continue;
        }
        let css_nc = strip_comments(&util::read(path));
        let region_sels: Vec<&str> = REGION_LINES
            .iter()
            .filter(|(f, _)| *f == rel)
            .map(|(_, s)| *s)
            .collect();
        for m in rule_re().captures_iter(&css_nc) {
            let sel = norm(&m[1]);
            let region = region_sels.contains(&first_compound(&sel).as_str());
            let chrome_ok = chrome_line_ok_re().is_match(&sel);
            for dm in decl_re().captures_iter(&m[2]) {
                let prop = dm[1].trim();
                let value = dm[2].trim();
                let decl_line = util::line_of(
                    &css_nc,
                    m.get(2).unwrap().start() + dm.get(0).unwrap().start(),
                );
                if BORDER_PROPS.contains(&prop) {
                    if region {
                        if !region_value_re().is_match(value) {
                            cx.chrome_line_hits += 1;
                            cx.report(
                                &rel,
                                decl_line,
                                format!("{sel} 的区域线必须写 var(--hairline)（规则 16 / spec §3.5「结构」v0.47），当前 {value}"),
                            );
                        }
                        continue;
                    }
                    if chrome_ok {
                        continue;
                    }
                    if line_token_re().is_match(value) {
                        cx.chrome_line_hits += 1;
                        cx.report(
                            &rel,
                            decl_line,
                            format!("{sel} 用 --line / --hairline 画外壳结构线——外壳 1px 结构线只允许出现在区域线白名单（TopBar/StatusBar 的 .bar、App 的 .sidebar、BacklinksPanel 的 .panel、FileTree 的 .dbSection）上（规则 16 / spec §3.5「结构」v0.47）"),
                        );
                    } else if literal_line_re().is_match(value) {
                        cx.chrome_line_hits += 1;
                        cx.report(
                            &rel,
                            decl_line,
                            format!("{sel} 用字面色值画 1px 边框——外壳结构线一律走 var(--hairline) 且只允许在区域线白名单上（规则 16 / spec §3.5「结构」v0.47）"),
                        );
                    }
                } else if prop == "background"
                    && background_line_re().is_match(value)
                    && !(bg_line_ok_re().is_match(&sel) || chrome_ok)
                {
                    cx.chrome_line_hits += 1;
                    cx.report(
                        &rel,
                        decl_line,
                        format!("{sel} 用 background: var(--line) 画块——只有控件轨道 / 菜单内分隔 / 树父子引导竖线（.menuSep / .kids::before / .indexTrack / .progressTrack / 滑杆轨道）放行（规则 16 / spec §3.5「结构」v0.47）"),
                    );
                }
            }
        }
    }

    // ── 16b) border-*-color / border-*-style 与 box-shadow 画的结构线 ──
    for path in &css_paths {
        let rel = util::rel_posix(root, path);
        if rel.starts_with("src/editor/") {
            continue;
        }
        let css_nc = strip_comments(&util::read(path));
        let region_sels: Vec<&str> = REGION_LINES
            .iter()
            .filter(|(f, _)| *f == rel)
            .map(|(_, s)| *s)
            .collect();
        for m in rule_re().captures_iter(&css_nc) {
            let sel = norm(&m[1]);
            let base = first_compound(&sel);
            if region_sels.contains(&base.as_str()) || chrome_line_ok_re().is_match(&sel) {
                continue;
            }
            let base_px = base_border_px(&css_nc, &base);
            if state_sel_re().is_match(&sel) {
                continue;
            }
            for dm in decl_re().captures_iter(&m[2]) {
                let prop = dm[1].trim();
                let value = dm[2].trim();
                let decl_line = util::line_of(
                    &css_nc,
                    m.get(2).unwrap().start() + dm.get(0).unwrap().start(),
                );
                let is_border_color_style = prop == "border-color"
                    || prop == "border-style"
                    || ((prop.ends_with("-color") || prop.ends_with("-style"))
                        && prop.starts_with("border-"));
                if is_border_color_style {
                    if base_px < 2 {
                        continue;
                    }
                    if prop.ends_with("-color") {
                        if transparent_ok_re().is_match(&norm(value)) {
                            continue;
                        }
                        if cx.note_pending((rel.clone(), sel.clone(), prop.to_string())) {
                            continue;
                        }
                        cx.chrome_extra_hits += 1;
                        cx.report(
                            &rel,
                            decl_line,
                            format!("{sel} 只改 {prop} 在有 {base_px}px 基线边框的元素上画出一条结构线（{value}）——外壳结构线只允许区域线白名单（规则 16b / spec §3.5「结构」v0.47）"),
                        );
                    } else {
                        if ["none", "dashed", "dotted", "hidden"].contains(&norm(value).as_str()) {
                            continue;
                        }
                        if cx.note_pending((rel.clone(), sel.clone(), prop.to_string())) {
                            continue;
                        }
                        cx.chrome_extra_hits += 1;
                        cx.report(
                            &rel,
                            decl_line,
                            format!("{sel} 的 {prop}: {value} 会画出结构线——外壳结构线只允许区域线白名单（规则 16b / spec §3.5「结构」v0.47）"),
                        );
                    }
                }
            }
        }
    }

    // ── 22) --raised / --hover 只允许出现在外壳层 ──
    for path in &css_paths {
        let rel = util::rel_posix(root, path);
        let css_nc = strip_comments(&util::read(path));
        for m in rule_re().captures_iter(&css_nc) {
            let sels: Vec<String> = m[1]
                .split(',')
                .map(norm)
                .filter(|s| !s.is_empty())
                .collect();
            let sel = sels.first().cloned().unwrap_or_default();
            let all_selected = !sels.is_empty() && sels.iter().all(|s| is_selected_selector(s));
            for dm in decl_re().captures_iter(&m[2]) {
                let value = &dm[2];
                let decl_line = util::line_of(
                    &css_nc,
                    m.get(2).unwrap().start() + dm.get(0).unwrap().start(),
                );
                for token in ["--raised", "--hover"] {
                    let pat = format!(r"var\(\s*{}\b", regex::escape(token));
                    let re = Regex::new(&pat).unwrap();
                    if !re.is_match(value) {
                        continue;
                    }
                    let in_allowed = if token == "--raised" {
                        RAISED_OK.contains(&(rel.as_str(), sel.as_str()))
                    } else {
                        HOVER_SHELL_OK.contains(&(rel.as_str(), sel.as_str()))
                            || HOVER_PAPER_OK.contains(&(rel.as_str(), sel.as_str()))
                    };
                    if in_allowed {
                        continue;
                    }
                    if token == "--raised"
                        && all_selected
                        && RAISED_SELECTED_OK_FILES.contains(&rel.as_str())
                    {
                        continue;
                    }
                    if cx.note_pending((rel.clone(), sel.clone(), token.to_string())) {
                        continue;
                    }
                    cx.paper_token_hits += 1;
                    cx.report(
                        &rel,
                        decl_line,
                        format!("{sel} 在纸面/浮层上用 var({token})——{token} 在 --paper 底上是空操作（浅色 1.00–1.01:1）；纸面选中 / hover 改用 var(--shell)（规则 22 / spec §3.5「选中语言」v0.46 / ADR-0034）"),
                    );
                }
            }
        }
    }
    // 规则 22 TS 侧
    let ts_paper_re = Regex::new(r"var\(\s*(--raised|--hover)\b").unwrap();
    for path in &ts_paths {
        let rel = util::rel_posix(root, path);
        let src = util::read(path);
        for vm in ts_paper_re.captures_iter(&src) {
            let token = &vm[1];
            let sel = enclosing_key(&src, vm.get(0).unwrap().start());
            if sel.is_empty() {
                continue;
            }
            if cx.note_pending((rel.clone(), sel.clone(), token.to_string())) {
                continue;
            }
            cx.paper_token_hits += 1;
            cx.report(
                &rel,
                util::line_of(&src, vm.get(0).unwrap().start()),
                format!("{sel} 在 TS 侧用 var({token})——纸面上是 1.00–1.01:1 空操作；纸面选中改用 var(--selection) / var(--shell)（规则 22 / spec §3.5 v0.46 / ADR-0034）"),
            );
        }
    }

    // ── 23) 选中项 hover 必须级联安全且有可见反馈 ──
    let border_color_props = [
        "border-color",
        "border-top-color",
        "border-right-color",
        "border-bottom-color",
        "border-left-color",
    ];
    for path in &css_paths {
        let rel = util::rel_posix(root, path);
        let css_nc = strip_comments(&util::read(path));
        let mut rules: Vec<(Vec<String>, String, usize)> = Vec::new();
        for m in rule_re().captures_iter(&css_nc) {
            let sels: Vec<String> = m[1]
                .split(',')
                .map(norm)
                .filter(|s| !s.is_empty())
                .collect();
            let g1 = m.get(1).unwrap().as_str();
            let lead = g1.len() - g1.trim_start().len();
            let sel_off = m.get(1).unwrap().start() + lead;
            let line_no = util::line_of(&css_nc, sel_off);
            rules.push((sels, m[2].to_string(), line_no));
        }
        for idx in 0..rules.len() {
            let sels = rules[idx].0.clone();
            let body = rules[idx].1.clone();
            let line_no = rules[idx].2;
            for sel in &sels {
                if !is_resting_selected_rule(sel) {
                    continue;
                }
                let mut r_bg: Option<String> = None;
                for dm in decl_re().captures_iter(&body) {
                    if &dm[1] == "background" || &dm[1] == "background-color" {
                        r_bg = Some(css_value(&dm[2]));
                    }
                }
                let hover_idxs: Vec<usize> = (idx + 1..rules.len())
                    .filter(|j| {
                        rules[*j]
                            .0
                            .iter()
                            .any(|hs| hover_selector_matches_r(hs, sel))
                    })
                    .collect();
                cx.selected_hover_checked += 1;
                if hover_idxs.is_empty() {
                    cx.report(
                        &rel,
                        line_no,
                        format!("{sel} 选中态 hover 无可见反馈（R 之后必须有选择器一致的同选择器 :hover，显式重申选中底色 + 叠加可见反馈；规则 23 / spec §3.5「选中语言」）"),
                    );
                    continue;
                }
                let mut last_bg: Option<String> = None;
                let mut h_box_shadow: Option<String> = None;
                let mut h_outline: Option<String> = None;
                let mut h_border: BTreeMap<String, String> = BTreeMap::new();
                for j in &hover_idxs {
                    for dm in decl_re().captures_iter(&rules[*j].1) {
                        let prop = dm[1].trim().to_string();
                        let val = css_value(&dm[2]);
                        if prop == "background" || prop == "background-color" {
                            last_bg = Some(val);
                        } else if prop == "box-shadow" {
                            h_box_shadow = Some(val);
                        } else if prop == "outline" {
                            h_outline = Some(val);
                        } else if border_color_props.contains(&prop.as_str()) {
                            h_border.insert(prop, val);
                        }
                    }
                }
                let mut r_border: BTreeMap<String, String> = BTreeMap::new();
                for dm in decl_re().captures_iter(&body) {
                    let prop = dm[1].trim().to_string();
                    if border_color_props.contains(&prop.as_str()) {
                        r_border.insert(prop, css_value(&dm[2]));
                    }
                }
                let border_changed = h_border.iter().any(|(p, v)| {
                    let vl = v.to_lowercase();
                    vl != "transparent" && vl != "none" && r_border.get(p) != Some(v)
                });
                let feedback = h_box_shadow
                    .as_ref()
                    .map(|v| v.to_lowercase() != "none")
                    .unwrap_or(false)
                    || h_outline
                        .as_ref()
                        .map(|v| !["none", "0", "0px"].contains(&v.to_lowercase().as_str()))
                        .unwrap_or(false)
                    || border_changed;
                let bg_ok = match &r_bg {
                    None => true,
                    Some(rbg) => last_bg.as_ref() == Some(rbg),
                };
                if !bg_ok {
                    cx.report(
                        &rel,
                        line_no,
                        format!("{sel} 选中态 hover 未显式重申选中底色（R 之后需有同选择器的 :hover，background/background-color 与 R 相同（{}）+ 叠加可见反馈：必须显式重申选中底色 + 叠加可见反馈；规则 23 / spec §3.5「选中语言」）", r_bg.clone().unwrap_or_default()),
                    );
                } else if !feedback {
                    cx.report(
                        &rel,
                        line_no,
                        format!("{sel} 选中态 hover 无可见反馈（R 之后需有同选择器的 :hover，提供 box-shadow ≠ none / outline ≠ none/0 / border-color 变化；无 background 的选中态同样适用；有 background 时必须显式重申选中底色 + 叠加可见反馈；规则 23 / spec §3.5「选中语言」）"),
                    );
                }
                // 判据 3：取最后一个命中 H 的源序位置，之后不得再有同 base 的通用 :hover 改 background
                let last_hover_idx = *hover_idxs.last().unwrap();
                if let Some(base_sel) = selected_base(sel) {
                    for j in last_hover_idx + 1..rules.len() {
                        let later_sels = &rules[j].0;
                        let later_body = &rules[j].1;
                        let later_line = rules[j].2;
                        let generic_hit = later_sels.iter().any(|hs| {
                            hs.contains(":hover")
                                && !is_selected_selector(&hover_base(hs))
                                && hover_base(hs) == base_sel
                        });
                        if !generic_hit {
                            continue;
                        }
                        let later_bg: Vec<String> = decl_re()
                            .captures_iter(later_body)
                            .filter(|dm| &dm[1] == "background" || &dm[1] == "background-color")
                            .map(|dm| css_value(&dm[2]))
                            .collect();
                        if !later_bg.is_empty() {
                            cx.report(
                                &rel,
                                later_line,
                                format!("{sel} 的选中 hover 规则（第 {} 行）之后，又有同 base 的通用 :hover 规则（{base_sel}:hover）改 background（{}）——会以同特异度后写吃掉刚重申的选中底色；把通用 hover 移到 H 之前或去掉 background；规则 23 / spec §3.5「选中语言」", rules[last_hover_idx].2, later_bg.last().unwrap()),
                            );
                        }
                    }
                }
            }
        }
    }
    cx.stat(format!(
        "选中态 hover 反馈：{} 处已核对（规则 23）",
        cx.selected_hover_checked
    ));

    // PENDING_FIX 腐化检测（只在真实仓库上判）
    if cx.real && !cx.pending_fix.is_empty() {
        let stale: Vec<(String, String, String)> = cx
            .pending_fix
            .keys()
            .filter(|k| !cx.pending_fix_hits.contains(*k))
            .cloned()
            .collect();
        for key in stale {
            let plan = cx.pending_fix.get(&key).cloned().unwrap_or_default();
            cx.fail(format!(
                "PENDING_FIX 条目已失效（必须删除）：{} {} {} —— 原计划：{plan}",
                key.0, key.1, key.2
            ));
        }
    }

    // ── 4b) 全局 token 只在 tokens.css 定义 ──
    let global_scope_re = Regex::new(r"^(?::root|html|body)").unwrap();
    let in_global_scope = |sel: &str| -> bool {
        sel.split(',').any(|part| {
            let n = norm(part);
            if !global_scope_re.is_match(&n) {
                return false;
            }
            // Python `(?![\w-])`：紧接 :root/html/body 的下一字符不能是词字符或 '-'
            match global_scope_re.find(&n) {
                Some(m) => match n[m.end()..].chars().next() {
                    Some(ch) => !(ch.is_alphanumeric() || ch == '_' || ch == '-'),
                    None => true,
                },
                None => false,
            }
        })
    };
    for path in &css_paths {
        let rel = util::rel_posix(root, path);
        if rel == "src/design/tokens.css" {
            continue;
        }
        let css_nc = strip_comments(&util::read(path));
        for m in rule_re().captures_iter(&css_nc) {
            let sel = norm(&m[1]);
            if !in_global_scope(&sel) {
                continue;
            }
            for dm in decl_re().captures_iter(&m[2]) {
                let name = dm[1].trim();
                if !name.starts_with("--") {
                    continue;
                }
                if !cx.all_defined.contains(name) {
                    continue;
                }
                cx.global_token_hits += 1;
                cx.report(
                    &rel,
                    util::line_of(
                        &css_nc,
                        m.get(2).unwrap().start() + dm.get(0).unwrap().start(),
                    ),
                    format!("{sel} 在 tokens.css 之外定义全局 token {name}——tokens.css 是唯一来源，组件局部变量请挂在具体选择器上（规则 4b / debt B31）"),
                );
            }
        }
    }

    // ── 19) border 简写不得只给颜色 ──
    let line_width_re = Regex::new(r"\d*\.?\d+(?:px|em|rem|pt)\b").unwrap();
    let line_style_re =
        Regex::new(r"\b(solid|dashed|dotted|double|groove|ridge|inset|outset)\b").unwrap();
    let full_var_re = Regex::new(r"var\(\s*--[\w-]+\s*\)").unwrap();
    let any_var_re = Regex::new(r"var\(\s*(--[\w-]+)\s*\)").unwrap();
    let resolve_shorthand = |value: &str, depth: usize| -> String {
        if depth > 4 {
            return value.to_string();
        }
        let re = any_var_re.clone();
        re.replace_all(value, |caps: &regex::Captures| {
            let inner = token_value(&light_block, &caps[1]);
            match inner {
                Some(v) => resolve_shorthand_fn(&v, depth + 1, &light_block),
                None => caps[0].to_string(),
            }
        })
        .to_string()
    };
    for path in &css_paths {
        let rel = util::rel_posix(root, path);
        let css_nc = strip_comments(&util::read(path));
        for m in rule_re().captures_iter(&css_nc) {
            let sel = norm(&m[1]);
            for dm in decl_re().captures_iter(&m[2]) {
                let prop = dm[1].trim();
                if !SHORTHAND_PROPS.contains(&prop) {
                    continue;
                }
                let value = dm[2].trim();
                if full_match(&full_var_re, value).is_none() {
                    continue;
                }
                let resolved = resolve_shorthand(value, 0);
                let has_width =
                    !bounded_matches(&line_width_re, &resolved, forbid_word_dot_hyphen).is_empty();
                if has_width && line_style_re.is_match(&resolved) {
                    continue;
                }
                cx.shorthand_hits += 1;
                cx.report(
                    &rel,
                    util::line_of(
                        &css_nc,
                        m.get(2).unwrap().start() + dm.get(0).unwrap().start(),
                    ),
                    format!("{sel} 的 `{prop}: {value}` 展开为 {}——缺线宽或线型，CSS 简写会把 border-style 置为 none，得到一条**不渲染的隐形边框**（规则 19）；边框用简写 token `var(--hairline)` / `var(--border-control)` / `var(--quote-bar)`，或写全 `1px solid <颜色>`", py_repr(&resolved)),
                );
            }
        }
    }
    // 规则 19 TS 侧
    let ts_border_re = Regex::new(r#"\bborder(?:Top|Right|Bottom|Left)?\s*:\s*"([^"]*)""#).unwrap();
    for path in &ts_paths {
        let rel = util::rel_posix(root, path);
        if !(rel.ends_with(".ts") || rel.ends_with(".tsx")) {
            continue;
        }
        let src = util::read(path);
        for m in ts_border_re.captures_iter(&src) {
            let value = m[1].trim();
            if full_match(&full_var_re, value).is_none() {
                continue;
            }
            let resolved = resolve_shorthand(value, 0);
            let has_width =
                !bounded_matches(&line_width_re, &resolved, forbid_word_dot_hyphen).is_empty();
            if has_width && line_style_re.is_match(&resolved) {
                continue;
            }
            cx.shorthand_hits += 1;
            cx.report(
                &rel,
                util::line_of(&src, m.get(0).unwrap().start()),
                format!("border: {} 展开为 {}——缺线宽或线型，CSS 简写会把 border-style 置为 none，得到一条**不渲染的隐形边框**（规则 19）", py_repr(value), py_repr(&resolved)),
            );
        }
    }
    cx.stat(format!(
        "  border 简写：只给颜色的隐形边框 {} 处（规则 19）",
        cx.shorthand_hits
    ));

    // ── 20) 侧栏 / 右栏缺省宽度：App.tsx vs tokens.css ──
    let mut app_src = String::new();
    let app_candidates = util::walk_ext(&root.join("src"), &["tsx"], &[]);
    for cand in &app_candidates {
        if cand.file_name().and_then(|s| s.to_str()) != Some("App.tsx") {
            continue;
        }
        let text = util::read(cand);
        if text.contains("loadNumberPref") {
            app_src = text;
            break;
        }
    }
    if app_src.is_empty() {
        cx.fail("找不到含 loadNumberPref 的 App.tsx（规则 20 无法对拍侧栏 / 右栏缺省宽度）");
    }
    for (pref, token) in [("sidebarWidth", "--sidebar-w"), ("panelWidth", "--panel-w")] {
        let re = Regex::new(&format!(
            r#"loadNumberPref\(\s*"{pref}"\s*,\s*([0-9]+(?:\.[0-9]+)?)"#
        ))
        .unwrap();
        let Some(m) = re.captures(&app_src) else {
            cx.fail(format!(
                "App.tsx 找不到 loadNumberPref(\"{pref}\", …) 的缺省宽度"
            ));
            continue;
        };
        let actual = m[1].parse::<f64>().unwrap_or(0.0);
        let Some(raw) = cx.declared.get(token).cloned() else {
            cx.fail(format!("tokens.css 缺少 {token}（App.tsx 用它作缺省宽度）"));
            continue;
        };
        let Some(px) = full_match(px_token_re(), &raw) else {
            cx.fail(format!("{token} 不是 px 值：{}", py_repr(&raw)));
            continue;
        };
        cx.width_checked += 1;
        let expected = px[1].parse::<f64>().unwrap_or(0.0);
        if (actual - expected).abs() > 0.01 {
            cx.fail(format!(
                "{pref} 缺省宽度 {}px 与 tokens.css 的 {token} = {}px 不一致——两处各写一遍必然漂移（规则 20）",
                g(actual),
                g(expected)
            ));
        }
    }
    cx.stat(format!(
        "  侧栏 / 右栏缺省宽度：{} 项已对拍（规则 20）",
        cx.width_checked
    ));

    // ── 21) 设计资产不得与实现脱节 ──
    let mut design_assets: Vec<PathBuf> = Vec::new();
    let direction = root.join("docs/design/direction-v0.9.html");
    if direction.exists() {
        design_assets.push(direction);
    }
    for ext in ["html", "css"] {
        design_assets.extend(util::walk_ext(
            &root.join("docs/design/mockups"),
            &[ext],
            &[],
        ));
    }
    let iris_token_re = Regex::new(r"(--[a-z0-9-]+)\s*:").unwrap();
    let mut iris_token_names: BTreeSet<String> = BTreeSet::new();
    for c in iris_token_re.captures_iter(&cx.tokens_css) {
        iris_token_names.insert(c[1].to_string());
    }
    let design_fs_re = Regex::new(r"font-size\s*:\s*([0-9]+(?:\.[0-9]+)?)px").unwrap();
    for path in &design_assets {
        let rel = util::rel_posix(root, path);
        let text = util::read(path);
        for m in var_ref_re().captures_iter(&text) {
            let name = &m[1];
            cx.design_checked += 1;
            if iris_token_names.contains(name) || name.starts_with("--page-") {
                continue;
            }
            cx.design_hits += 1;
            cx.report(
                &rel,
                util::line_of(&text, m.get(0).unwrap().start()),
                format!("设计资产引用了实现里不存在的 token {name}——方向稿 / mockup 是视觉参照，与实现分叉会重演「拿假红绿灯当像素真相」（规则 21）；演示页自身的 token 用 --page- 前缀"),
            );
        }
        for m in design_fs_re.captures_iter(&text) {
            if m[1].parse::<f64>().unwrap_or(0.0) >= 12.0 {
                continue;
            }
            cx.design_hits += 1;
            cx.report(
                &rel,
                util::line_of(&text, m.get(0).unwrap().start()),
                format!(
                    "设计资产出现 {}px 字号——spec §3.5 禁 < 12px（规则 21）",
                    &m[1]
                ),
            );
        }
    }
    let shared = root.join("docs/design/mockups/shared.css");
    if shared.exists() {
        let text = util::read(&shared);
        let media_re = Regex::new(r"@media\s*\(\s*max-width\s*:\s*([0-9]+)px").unwrap();
        for m in media_re.captures_iter(&text) {
            cx.design_checked += 1;
            if &m[1] == "880" || &m[1] == "520" {
                continue;
            }
            cx.design_hits += 1;
            cx.report(
                "docs/design/mockups/shared.css",
                util::line_of(&text, m.get(0).unwrap().start()),
                format!("mockup 断点 {}px 不在 spec §3.5 的三档里（宽屏 >880 / 窄屏 ≤880 / 紧凑 ≤520）——按 mockup 调窗口会得到与实现不同的形态（规则 21）", &m[1]),
            );
        }
    }
    cx.stat(format!(
        "  设计资产：{} 处 token / 断点已对拍，违规 {} 处（规则 21）",
        cx.design_checked, cx.design_hits
    ));

    // ── 规则 24：CALLOUT_TYPES 5 处对拍 ──
    let mut callout_types_ts: Option<Vec<String>> = None;
    let mut callout_types_rs: Option<Vec<String>> = None;
    let mut callout_types_corpus: Option<Vec<String>> = None;
    let mut callout_labels_corpus: Option<Vec<String>> = None;
    let mut callout_labels_ts: Option<BTreeMap<String, String>> = None;

    let dialect_path = root.join("src/editor/dialect.ts");
    if dialect_path.exists() {
        let src = util::read(&dialect_path);
        let re = Regex::new(r"CALLOUT_TYPES\s*=\s*\[([^\]]+)\]").unwrap();
        if let Some(m) = re.captures(&src) {
            callout_types_ts = Some(parse_callout_list(&m[1]));
        } else {
            cx.fail("dialect.ts 找不到 CALLOUT_TYPES 定义（规则 24）");
        }
    }
    let parser_path = root.join("crates/iris-core/src/parser.rs");
    if parser_path.exists() {
        let src = util::read(&parser_path);
        let re = Regex::new(r"CALLOUT_TYPES\s*:\s*\[&str;\s*\d+\]\s*=\s*\[([^\]]+)\]").unwrap();
        if let Some(m) = re.captures(&src) {
            callout_types_rs = Some(parse_callout_list(&m[1]));
        } else {
            cx.fail("parser.rs 找不到 CALLOUT_TYPES 定义（规则 24）");
        }
    }
    let corpus_path = root.join("crates/iris-core/tests/m3_corpus.rs");
    if corpus_path.exists() {
        let src = util::read(&corpus_path);
        let re = Regex::new(r"CALLOUT_TYPES\s*:\s*\[&str;\s*\d+\]\s*=\s*\[([^\]]+)\]").unwrap();
        if let Some(m) = re.captures(&src) {
            callout_types_corpus = Some(parse_callout_list(&m[1]));
        } else {
            cx.fail("m3_corpus.rs 找不到 CALLOUT_TYPES 定义（规则 24）");
        }
        let re = Regex::new(r"CALLOUT_LABELS\s*:\s*\[&str;\s*\d+\]\s*=\s*\[([^\]]+)\]").unwrap();
        if let Some(m) = re.captures(&src) {
            callout_labels_corpus = Some(parse_callout_list(&m[1]));
        } else {
            cx.fail("m3_corpus.rs 找不到 CALLOUT_LABELS 定义（规则 24）");
        }
    }
    let lf_path = root.join("src/editor/longformViews.ts");
    if lf_path.exists() {
        let src = util::read(&lf_path);
        let re =
            Regex::new(r"CALLOUT_LABELS\s*:\s*Record<string,\s*string>\s*=\s*\{([^}]+)\}").unwrap();
        if let Some(m) = re.captures(&src) {
            let pairs_re = Regex::new(r#"(\w+)\s*:\s*"([^"]+)""#).unwrap();
            let mut map = BTreeMap::new();
            for p in pairs_re.captures_iter(&m[1]) {
                map.insert(p[1].to_string(), p[2].to_string());
            }
            callout_labels_ts = Some(map);
        } else {
            cx.fail("longformViews.ts 找不到 CALLOUT_LABELS 定义（规则 24）");
        }
    }
    let non_empty = |v: &Option<Vec<String>>| v.as_ref().map(|x| !x.is_empty()).unwrap_or(false);
    let labels_ts_non_empty = callout_labels_ts
        .as_ref()
        .map(|m| !m.is_empty())
        .unwrap_or(false);
    if let (Some(ts), Some(rs), Some(corpus)) =
        (&callout_types_ts, &callout_types_rs, &callout_types_corpus)
        && non_empty(&callout_types_ts)
        && non_empty(&callout_types_rs)
        && non_empty(&callout_types_corpus)
    {
        if ts != rs {
            cx.fail(format!(
                "规则 24 · CALLOUT_TYPES 漂移：dialect.ts={} / parser.rs={}",
                py_list(ts),
                py_list(rs)
            ));
        }
        if ts != corpus {
            cx.fail(format!(
                "规则 24 · CALLOUT_TYPES 漂移：dialect.ts={} / m3_corpus.rs={}",
                py_list(ts),
                py_list(corpus)
            ));
        }
    }
    if let (Some(labels_corpus), Some(types_ts), Some(labels_ts)) = (
        &callout_labels_corpus,
        &callout_types_ts,
        &callout_labels_ts,
    ) && non_empty(&callout_labels_corpus)
        && non_empty(&callout_types_ts)
        && labels_ts_non_empty
    {
        if labels_corpus.len() != types_ts.len() {
            cx.fail(format!(
                "规则 24 · CALLOUT_LABELS 数量不一致：corpus={} / types={}",
                labels_corpus.len(),
                types_ts.len()
            ));
        } else {
            for t in types_ts {
                if !labels_ts.contains_key(t) {
                    cx.fail(format!(
                        "规则 24 · longformViews.ts CALLOUT_LABELS 缺少类型 {t}"
                    ));
                }
            }
            for (i, t) in types_ts.iter().enumerate() {
                let expected_label = &labels_corpus[i];
                if let Some(actual) = labels_ts.get(t)
                    && actual != expected_label
                {
                    cx.fail(format!(
                        "规则 24 · 标签漂移：{t} corpus={expected_label} / longformViews={actual}"
                    ));
                }
            }
        }
    }
    let callout_checked = [
        non_empty(&callout_types_ts),
        non_empty(&callout_types_rs),
        non_empty(&callout_types_corpus),
        non_empty(&callout_labels_corpus),
        labels_ts_non_empty,
    ]
    .iter()
    .filter(|b| **b)
    .count();
    cx.stat(format!(
        "  CALLOUT_TYPES 对拍：{callout_checked}/5 处已核对（规则 24）"
    ));

    // ── 规则 26：spec §3.5 ↔ tokens.css 值级对拍 ──
    check_spec_35(&mut cx, &light_block, &dark_block);

    // ── 规则 27：随包字体族名必须在 tokens.css 的某个 --font-* 栈里 ──
    let bundled_path = root.join("src/shell/bundledFonts.ts");
    if bundled_path.exists() {
        let src = util::read(&bundled_path);
        let arr_re = Regex::new(r"(?s)BUNDLED_FONTS[^=]*=\s*\[(.*?)\];").unwrap();
        let arr = arr_re.captures(&src);
        let families: Vec<String> = arr
            .map(|a| {
                let fam_re = Regex::new(r#"family:\s*"([^"]+)""#).unwrap();
                fam_re
                    .captures_iter(&a[1])
                    .map(|c| c[1].to_string())
                    .collect()
            })
            .unwrap_or_default();
        let mut stack_families: BTreeSet<String> = BTreeSet::new();
        let font_re = Regex::new(r"(--font-[a-z0-9-]+)\s*:\s*([^;]+);").unwrap();
        let quote_re = Regex::new(r#""([^"]+)""#).unwrap();
        for m in font_re.captures_iter(&cx.tokens_css) {
            for q in quote_re.captures_iter(&m[2]) {
                stack_families.insert(q[1].to_string());
            }
        }
        for fam in &families {
            cx.bundled_checked += 1;
            if !stack_families.contains(fam) {
                cx.fail(format!(
                    "规则 27 · 随包字体族名 {} 不在 tokens.css 的任何 --font-* 栈里（随包字体在屏内零消费）",
                    py_repr(fam)
                ));
            }
        }
    }
    cx.stat(format!(
        "  随包字体族名对拍：{} 款已核对（规则 27）",
        cx.bundled_checked
    ));

    Report {
        stats: cx.stats,
        failures: cx.failures,
    }
}

/// 向上找最近的 `"选择器": {`（TS 样式对象的归属）。
fn enclosing_key(src: &str, pos: usize) -> String {
    let prefix = &src[..pos];
    let mut found: Option<(String, String)> = None;
    for c in ts_key_re().captures_iter(prefix) {
        let g1 = c.get(1).map(|m| m.as_str().to_string());
        let g2 = c.get(2).map(|m| m.as_str().to_string());
        found = Some((g1.unwrap_or_default(), g2.unwrap_or_default()));
    }
    match found {
        Some((a, b)) => {
            if !a.is_empty() {
                a
            } else {
                b
            }
        }
        None => String::new(),
    }
}

fn parse_callout_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|x| x.trim().trim_matches('"').trim_matches('\'').to_string())
        .collect()
}

fn has_size_guarantee(body: &str) -> bool {
    let mut sizes: BTreeMap<String, f64> = BTreeMap::new();
    for m in size_re().captures_iter(body) {
        sizes.insert(m[1].to_string(), m[2].parse::<f64>().unwrap_or(0.0));
    }
    let get = |k: &str| sizes.get(k).copied().unwrap_or(0.0);
    if get("min-width") >= MIN_HIT && get("min-height") >= MIN_HIT {
        return true;
    }
    if get("width") >= MIN_HIT && get("height") >= MIN_HIT {
        return true;
    }
    false
}

/// 选择器的第一个复合选择器（`.bar[data-platform="x"]` → `.bar`）。
fn first_compound(sel: &str) -> String {
    let head: Vec<&str> = sel
        .split(',')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .collect();
    let Some(first) = head.first() else {
        return String::new();
    };
    let mut out = first.to_string();
    for sep in [":", "["] {
        if let Some(i) = out.find(sep) {
            out = out[..i].to_string();
        }
    }
    out
}

/// 同文件内基线选择器的最大边框线宽（px）；无边框声明返回 0。
fn base_border_px(css_nc: &str, base: &str) -> i32 {
    let mut best = 0i32;
    let px_re = Regex::new(r"(\d+(?:\.\d+)?)px").unwrap();
    for m in rule_re().captures_iter(css_nc) {
        let sel = norm(&m[1]);
        if first_compound(&sel) != base {
            continue;
        }
        for dm in decl_re().captures_iter(&m[2]) {
            let prop = dm[1].trim();
            let val = dm[2].trim();
            if [
                "border",
                "border-width",
                "border-top",
                "border-right",
                "border-bottom",
                "border-left",
                "border-top-width",
                "border-right-width",
                "border-bottom-width",
                "border-left-width",
            ]
            .contains(&prop)
            {
                for (_, pm) in bounded_matches(&px_re, val, forbid_word_dot_hyphen) {
                    let v = pm[1].parse::<f64>().unwrap_or(0.0) as i32;
                    best = best.max(v);
                }
            }
        }
    }
    best
}

/// 取选择器最后一个 compound（主体），跳过属性值 / :not(...) 内的空格与组合符。
fn selector_subject(sel: &str) -> String {
    let chars: Vec<char> = sel.chars().collect();
    let n = chars.len();
    let mut depth = 0i32;
    let mut quote = '\0';
    let mut start = 0usize;
    let mut i = 0usize;
    while i < n {
        let ch = chars[i];
        if quote != '\0' {
            if ch == '\\' {
                i += 2;
                continue;
            }
            if ch == quote {
                quote = '\0';
            }
        } else if ch == '"' || ch == '\'' {
            quote = ch;
        } else if ch == '[' || ch == '(' {
            depth += 1;
        } else if ch == ']' || ch == ')' {
            depth = (depth - 1).max(0);
        } else if depth == 0 && (ch.is_whitespace() || matches!(ch, '>' | '+' | '~')) {
            let mut j = i;
            while j < n && (chars[j].is_whitespace() || matches!(chars[j], '>' | '+' | '~')) {
                j += 1;
            }
            start = j;
            i = j.saturating_sub(1);
        }
        i += 1;
    }
    let s: String = chars[start.min(n)..].iter().collect();
    s.trim().to_string()
}

fn is_selected_selector(sel: &str) -> bool {
    selected_state_re().is_match(&selector_subject(sel))
}

fn is_resting_selected_rule(sel: &str) -> bool {
    if pseudo_element_re().is_match(sel) {
        return false;
    }
    if interaction_pseudo_re().is_match(sel) {
        return false;
    }
    if cm_internal_class_re().is_match(&selector_subject(sel)) {
        return false;
    }
    is_selected_selector(sel)
}

fn selected_class_base(token: &str) -> Option<String> {
    if token == "selected" {
        return None;
    }
    let re1 = Regex::new(r"^selected([A-Za-z0-9_-]+)$").unwrap();
    if let Some(m) = re1.captures(token) {
        let rest = &m[1];
        let mut chars = rest.chars();
        let first = chars.next()?;
        return Some(format!("{}{}", first.to_lowercase(), chars.as_str()));
    }
    let re2 = Regex::new(r"^(.+?)(?:[-_])selected([A-Za-z0-9_-]*)$").unwrap();
    if let Some(m) = re2.captures(token) {
        return Some(format!(
            "{}{}",
            &m[1],
            m.get(2).map(|x| x.as_str()).unwrap_or("")
        ));
    }
    let re3 = Regex::new(r"^(.+?)Selected$").unwrap();
    if let Some(m) = re3.captures(token) {
        return Some(m[1].to_string());
    }
    None
}

/// 选中态的「通用 base」选择器（判据 3 用来找同 base 的通用 :hover）。
fn selected_base(sel: &str) -> Option<String> {
    let mut removed = selected_state_attr_re().is_match(sel);
    let b = norm(&selected_state_attr_re().replace_all(sel, ""));
    let class_re = Regex::new(r"\.([A-Za-z_][A-Za-z0-9_-]*)").unwrap();
    let b2 = class_re
        .replace_all(&b, |caps: &regex::Captures| {
            let token = &caps[1];
            match selected_class_base(token) {
                None => {
                    if token == "selected" {
                        removed = true;
                        String::new()
                    } else {
                        caps[0].to_string()
                    }
                }
                Some(base) => {
                    removed = true;
                    format!(".{base}")
                }
            }
        })
        .to_string();
    let b3 = norm(&b2);
    if removed && !b3.is_empty() && b3 != "." {
        Some(b3)
    } else {
        None
    }
}

fn css_value(value: &str) -> String {
    let stripped = important_re().replace(value.trim(), "");
    norm(&stripped)
}

fn hover_base(hs: &str) -> String {
    norm(&hover_state_re().replace_all(hs, ""))
}

fn hover_selector_matches_r(hs: &str, rsel: &str) -> bool {
    if !hs.contains(":hover") {
        return false;
    }
    norm(&hover_state_re().replace_all(hs, "")) == norm(rsel)
}

fn resolve_shorthand_fn(value: &str, depth: usize, light_block: &str) -> String {
    if depth > 4 {
        return value.to_string();
    }
    let re = Regex::new(r"var\(\s*(--[\w-]+)\s*\)").unwrap();
    re.replace_all(value, |caps: &regex::Captures| {
        match token_value(light_block, &caps[1]) {
            Some(inner) => resolve_shorthand_fn(&inner, depth + 1, light_block),
            None => caps[0].to_string(),
        }
    })
    .to_string()
}

// ────────────────────────────── 颜色 / 对比度 ──────────────────────────────

fn parse_hex(value: &str) -> Option<(f64, f64, f64)> {
    let re = Regex::new(r"^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$").unwrap();
    let m = full_match(&re, value)?;
    let mut h = m[1].to_string();
    if h.len() == 3 {
        h = h.chars().flat_map(|c| [c, c]).collect();
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()? as f64 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).ok()? as f64 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).ok()? as f64 / 255.0;
    Some((r, g, b))
}

fn luminance(rgb: (f64, f64, f64)) -> f64 {
    let ch = |c: f64| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(rgb.0) + 0.7152 * ch(rgb.1) + 0.0722 * ch(rgb.2)
}

fn contrast(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

type Color = ((f64, f64, f64), f64);

fn parse_rgb(value: &str) -> Option<Color> {
    let v = value.trim();
    if v == "transparent" {
        return Some(((0.0, 0.0, 0.0), 0.0));
    }
    let hex_re = Regex::new(r"^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$").unwrap();
    if let Some(m) = full_match(&hex_re, v) {
        let mut h = m[1].to_string();
        if h.len() == 3 {
            h = h.chars().flat_map(|c| [c, c]).collect();
        }
        let r = u8::from_str_radix(&h[0..2], 16).ok()? as f64 / 255.0;
        let g = u8::from_str_radix(&h[2..4], 16).ok()? as f64 / 255.0;
        let b = u8::from_str_radix(&h[4..6], 16).ok()? as f64 / 255.0;
        return Some(((r, g, b), 1.0));
    }
    let rgb_re = Regex::new(r"^rgba?\(\s*([^)]+)\)$").unwrap();
    if let Some(m) = full_match(&rgb_re, v) {
        let parts: Vec<String> = m[1].split(',').map(|x| x.trim().to_string()).collect();
        if parts.len() != 3 && parts.len() != 4 {
            return None;
        }
        let r = parts[0].parse::<f64>().ok()? / 255.0;
        let g = parts[1].parse::<f64>().ok()? / 255.0;
        let b = parts[2].parse::<f64>().ok()? / 255.0;
        let a = if parts.len() == 4 {
            parts[3].parse::<f64>().ok()?
        } else {
            1.0
        };
        return Some(((r, g, b), a));
    }
    None
}

/// token 值 → (rgb, alpha)；支持 `var()` 与 `color-mix(in srgb, A p%, B)`（预乘 alpha）。
fn resolve_color(value: &str, block: &str, depth: usize) -> Option<Color> {
    if depth > 4 {
        return None;
    }
    let v = value.trim();
    let var_re = Regex::new(r"^var\(\s*(--[a-z0-9-]+)\s*\)$").unwrap();
    if let Some(m) = full_match(&var_re, v) {
        let inner = token_value(block, &m[1])?;
        return resolve_color(&inner, block, depth + 1);
    }
    let mix_re =
        Regex::new(r"^color-mix\(\s*in\s+srgb\s*,\s*(.+?)\s+([\d.]+)%\s*,\s*(.+?)\s*\)$").unwrap();
    if let Some(m) = full_match(&mix_re, v) {
        let a = resolve_color(&m[1], block, depth + 1)?;
        let b = resolve_color(&m[3], block, depth + 1)?;
        let pct = m[2].parse::<f64>().ok()? / 100.0;
        let q = 1.0 - pct;
        let alpha = pct * a.1 + q * b.1;
        if alpha == 0.0 {
            return Some(((0.0, 0.0, 0.0), 0.0));
        }
        let rgb = (
            (pct * a.1 * a.0.0 + q * b.1 * b.0.0) / alpha,
            (pct * a.1 * a.0.1 + q * b.1 * b.0.1) / alpha,
            (pct * a.1 * a.0.2 + q * b.1 * b.0.2) / alpha,
        );
        return Some((rgb, alpha));
    }
    parse_rgb(v)
}

/// 把带 alpha 的前景合成到不透明背景上。
fn over(fg: Color, bg: (f64, f64, f64)) -> (f64, f64, f64) {
    let a = fg.1;
    (
        a * fg.0.0 + (1.0 - a) * bg.0,
        a * fg.0.1 + (1.0 - a) * bg.1,
        a * fg.0.2 + (1.0 - a) * bg.2,
    )
}

// ────────────────────────────── 规则 26：spec §3.5 ↔ tokens.css ──────────────────────────────

fn spec_shorthand_parts(value: &str) -> Option<(f64, String, String)> {
    let re = Regex::new(
        r"^(\d+(?:\.\d+)?)px\s+(solid|dashed|dotted|double|groove|ridge|inset|outset)\s+(.+)$",
    )
    .unwrap();
    let nv = norm(value);
    let m = full_match(&re, &nv)?;
    Some((m[1].parse::<f64>().ok()?, m[2].to_string(), norm(&m[3])))
}

struct Spec35<'a> {
    cx: &'a mut Ctx,
    light_block: String,
    dark_block: String,
}

impl<'a> Spec35<'a> {
    fn fail(&mut self, msg: impl Into<String>) {
        self.cx.fail(format!("规则 26 · {}", msg.into()));
    }

    fn theme_defs(&self, theme: &str) -> String {
        if theme == "深色" {
            format!("{}\n{}", self.dark_block, self.light_block)
        } else {
            self.light_block.clone()
        }
    }

    fn theme_value(&self, theme: &str, name: &str) -> Option<String> {
        token_value(&self.theme_defs(theme), name)
    }

    fn spec_shorthand(&mut self, value: &str, label: &str) -> Option<(f64, String, String)> {
        let parts = spec_shorthand_parts(value);
        if parts.is_none() {
            self.fail(format!(
                "spec §3.5 {label} 的声明 {} 不是可解析的 border 简写（<宽度> <线型> <颜色>）",
                py_repr(value)
            ));
        }
        parts
    }

    fn check_shorthand(
        &mut self,
        token: &str,
        expected_w: f64,
        expected_style: &str,
        expected_color: &str,
        what: &str,
    ) -> bool {
        let mut ok = true;
        for theme in ["浅色", "深色"] {
            let Some(raw) = self.theme_value(theme, token) else {
                self.fail(format!("tokens.css 缺少 {token}（spec §3.5 {what}）"));
                ok = false;
                continue;
            };
            let Some(parts) = spec_shorthand_parts(&raw) else {
                self.fail(format!(
                    "{token}={} 不是可解析的 border 简写（{what}）",
                    py_repr(&raw)
                ));
                ok = false;
                continue;
            };
            let (w, style, color) = parts;
            if (w - expected_w).abs() > 1e-9
                || style != expected_style
                || color != norm(expected_color)
            {
                self.fail(format!(
                    "{token} 值漂移：spec §3.5 要求 {}px {expected_style} {expected_color}，tokens.css={raw}（{theme}档；{what}）",
                    g(expected_w)
                ));
                ok = false;
            }
        }
        ok
    }

    fn check_px_token(&mut self, token: &str, expected: f64, what: &str) {
        for theme in ["浅色", "深色"] {
            let Some(raw) = self.theme_value(theme, token) else {
                self.fail(format!(
                    "tokens.css 缺少 {token}（spec §3.5 {what} 声明 {}px）",
                    g(expected)
                ));
                continue;
            };
            let nraw = norm(&raw);
            let Some(m) = full_match(px_token_re(), &nraw) else {
                self.fail(format!(
                    "{token} 不是 px 值：{}（spec §3.5 {what} 要求 {}px）",
                    py_repr(&raw),
                    g(expected)
                ));
                continue;
            };
            let actual = m[1].parse::<f64>().unwrap_or(0.0);
            if (actual - expected).abs() > 1e-9 {
                self.fail(format!(
                    "{token} 值漂移：spec §3.5={}px / tokens.css={raw}（{theme}档；{what}）",
                    g(expected)
                ));
            }
        }
    }

    fn color_contrast(
        &self,
        theme: &str,
        raw_color: Option<&str>,
        surface_token: &str,
    ) -> Option<f64> {
        let raw_color = raw_color?;
        let defs = self.theme_defs(theme);
        let fg = resolve_color(raw_color, &defs, 0)?;
        let bg_raw = self.theme_value(theme, surface_token)?;
        let bg = resolve_color(&bg_raw, &defs, 0)?;
        Some(contrast(over(fg, bg.0), bg.0))
    }
}

fn check_spec_35(cx: &mut Ctx, light_block: &str, dark_block: &str) {
    let spec_path = cx.root.join("docs/spec.md");
    let mut spec_35 = String::new();
    if !spec_path.exists() {
        cx.fail("规则 26 · 找不到 docs/spec.md（无法对拍 spec §3.5 ↔ tokens.css）");
    } else {
        let spec_src = util::read(&spec_path);
        let sec_re = Regex::new(r"(?m)^### 3\.5[^\n]*\n").unwrap();
        if let Some(sec_m) = sec_re.find(&spec_src) {
            let rest = &spec_src[sec_m.end()..];
            let next_re = Regex::new(r"(?m)^#{2,3} ").unwrap();
            spec_35 = match next_re.find(rest) {
                Some(n) => rest[..n.start()].to_string(),
                None => rest.to_string(),
            };
            if spec_35.trim().is_empty() {
                cx.fail("规则 26 · docs/spec.md §3.5 小节为空（无法解析）");
            }
        } else {
            cx.fail("规则 26 · docs/spec.md 找不到 `### 3.5` 小节（无法解析视觉契约声明值）");
        }
    }
    if dark_block.is_empty() {
        cx.fail("tokens.css 找不到深色块 [data-theme=\"dark\"]（规则 26 无法做浅/深双档对拍）");
    }

    let mut s = Spec35 {
        cx,
        light_block: light_block.to_string(),
        dark_block: dark_block.to_string(),
    };
    s.run(&spec_35);
    let checked = s.cx.spec_checked;
    let notes = std::mem::take(&mut s.cx.spec_contrast_notes);
    s.cx.stat(format!(
        "  spec §3.5 ↔ tokens.css 值级对拍：{checked} 项已核对（规则 26）"
    ));
    for note in notes {
        s.cx.stat(format!("    · {note}"));
    }
}

impl<'a> Spec35<'a> {
    fn run(&mut self, spec_35: &str) {
        if spec_35.is_empty() {
            return;
        }
        // ① 界面字号六档
        let font_line_re = Regex::new(r"界面字号[^\n]*").unwrap();
        if let Some(font_line_m) = font_line_re.find(spec_35) {
            let font_line = font_line_m.as_str();
            let body_re = Regex::new(r"六档[^\n]*?——(.+?)。").unwrap();
            let pairs: Vec<(String, String)> = body_re
                .captures(font_line)
                .map(|bm| {
                    let pair_re = Regex::new(r"(\d+)\s*（([^）]+)）").unwrap();
                    pair_re
                        .captures_iter(&bm[1])
                        .map(|p| (p[1].to_string(), p[2].trim().to_string()))
                        .collect()
                })
                .unwrap_or_default();
            if pairs.len() != 6 {
                self.fail(format!(
                    "spec §3.5 界面字号解析出 {} 档（应为六档）：[{}]",
                    pairs.len(),
                    pairs
                        .iter()
                        .map(|p| p.0.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            let mut font_decl: BTreeMap<String, String> = BTreeMap::new();
            for (num, desc) in &pairs {
                let token = if desc == "正文" {
                    "--fs-prose".to_string()
                } else {
                    format!("--fs-{num}")
                };
                if font_decl.contains_key(&token) {
                    self.fail(format!("spec §3.5 界面字号重复映射到 {token}"));
                }
                font_decl.insert(token, format!("{num}px"));
            }
            let ui_re = Regex::new(r"UI 基准\s*(\d+)px").unwrap();
            let ui_m = ui_re.captures(spec_35).map(|m| m[1].to_string());
            let base_pair = pairs
                .iter()
                .find(|(_, desc)| desc.contains("UI 基准"))
                .map(|(num, _)| num.clone());
            if ui_m.is_none() {
                self.fail("spec §3.5 界面字号条款缺「UI 基准 Npx」声明");
            } else if base_pair.is_none() {
                self.fail("spec §3.5 界面字号六档找不到「UI 基准」档");
            } else if ui_m.as_ref() != base_pair.as_ref() {
                self.fail(format!(
                    "spec §3.5 界面字号内部不一致：UI 基准 {}px vs 六档中 UI 基准档 {}px",
                    ui_m.unwrap_or_default(),
                    base_pair.unwrap_or_default()
                ));
            }
            let defined_fs_re = Regex::new(r"(--fs-[a-z0-9-]+)\s*:").unwrap();
            let defined_fs: BTreeSet<String> = defined_fs_re
                .captures_iter(&self.cx.tokens_css)
                .map(|c| c[1].to_string())
                .collect();
            for (token, expected) in &font_decl {
                for theme in ["浅色", "深色"] {
                    match self.theme_value(theme, token) {
                        None => self.fail(format!(
                            "tokens.css 缺少 {token}（spec §3.5 界面字号声明 {expected}）"
                        )),
                        Some(actual) if norm(&actual) != *expected => self.fail(format!(
                            "{token} 值漂移：spec §3.5={expected} / tokens.css={actual}（{theme}档）"
                        )),
                        _ => {}
                    }
                }
                self.cx.spec_checked += 1;
            }
            let decl_set: BTreeSet<String> = font_decl.keys().cloned().collect();
            let extra_fs: Vec<String> = defined_fs.difference(&decl_set).cloned().collect();
            let missing_fs: Vec<String> = decl_set.difference(&defined_fs).cloned().collect();
            if !extra_fs.is_empty() {
                self.fail(format!(
                    "tokens.css 多出 spec §3.5 未声明的字号 token：{}（界面字号只有六档）",
                    py_list(&extra_fs)
                ));
            }
            if !missing_fs.is_empty() {
                self.fail(format!(
                    "tokens.css 缺少 spec §3.5 声明的字号 token：{}",
                    py_list(&missing_fs)
                ));
            }
        } else {
            self.fail("spec §3.5 找不到「界面字号」条款（无法对拍六档字号）");
        }

        // ② 动效
        let motion_re =
            Regex::new(r"((?:`--dur-[a-z0-9-]+`(?:\s*/\s*)?)+)\s*（对应\s*([^）]+)）").unwrap();
        if let Some(motion_m) = motion_re.captures(spec_35) {
            let tok_re = Regex::new(r"`(--dur-[a-z0-9-]+)`").unwrap();
            let motion_tokens: Vec<String> = tok_re
                .captures_iter(&motion_m[1])
                .map(|c| c[1].to_string())
                .collect();
            let num_re = Regex::new(r"\d+(?:\.\d+)?").unwrap();
            let motion_ms: Vec<String> = num_re
                .find_iter(&motion_m[2])
                .map(|m| m.as_str().to_string())
                .collect();
            if motion_tokens.is_empty() || motion_tokens.len() != motion_ms.len() {
                self.fail(format!(
                    "spec §3.5 动效 token 与时长数量不匹配：{} vs [{}]",
                    py_list(&motion_tokens),
                    motion_ms.join(", ")
                ));
            } else {
                for (token, num) in motion_tokens.iter().zip(motion_ms.iter()) {
                    let expected = format!("{num}ms");
                    for theme in ["浅色", "深色"] {
                        match self.theme_value(theme, token) {
                            None => self.fail(format!(
                                "tokens.css 缺少 {token}（spec §3.5 动效声明 {expected}）"
                            )),
                            Some(actual) if norm(&actual) != expected => self.fail(format!(
                                "{token} 值漂移：spec §3.5={expected} / tokens.css={actual}（{theme}档）"
                            )),
                            _ => {}
                        }
                    }
                    self.cx.spec_checked += 1;
                }
            }
        } else {
            self.fail("spec §3.5 动效条款找不到「--dur-*（对应 N / N / Nms）」声明");
        }

        let enter_re = Regex::new(r"`--dur-enter`\s*/\s*`--dur-exit`").unwrap();
        let range_re = Regex::new(r"进场\s*(\d+)\s*[–—\-~～]\s*(\d+)\s*ms\s+([a-z-]+)").unwrap();
        let enter_m = enter_re.is_match(spec_35);
        let range_m = range_re.captures(spec_35);
        if !enter_m {
            self.fail("spec §3.5 动效条款找不到「--dur-enter / --dur-exit」声明");
        }
        if range_m.is_none() {
            self.fail("spec §3.5 动效条款找不到「进场 N–Nms ease」窗口");
        }
        if enter_m && let Some(range_m) = &range_m {
            {
                let lo = range_m[1].parse::<f64>().unwrap_or(0.0);
                let hi = range_m[2].parse::<f64>().unwrap_or(0.0);
                let ease_expected = range_m[3].to_string();
                for token in ["--dur-enter", "--dur-exit"] {
                    for theme in ["浅色", "深色"] {
                        let Some(actual) = self.theme_value(theme, token) else {
                            self.fail(format!(
                                "tokens.css 缺少 {token}（spec §3.5 动效进场/退场声明）"
                            ));
                            continue;
                        };
                        match full_match(ms_token_re(), &norm(&actual)) {
                            None => self.fail(format!(
                                "{token} 不是 ms 时长：{}（{theme}档）",
                                py_repr(&actual)
                            )),
                            Some(ms) => {
                                let v = ms[1].parse::<f64>().unwrap_or(0.0);
                                if !(lo <= v && v <= hi) {
                                    self.fail(format!(
                                        "{token}={actual} 超出 spec §3.5 动效窗口 {}–{}ms（{theme}档）",
                                        g(lo),
                                        g(hi)
                                    ));
                                }
                            }
                        }
                    }
                    self.cx.spec_checked += 1;
                }
                for theme in ["浅色", "深色"] {
                    match self.theme_value(theme, "--ease") {
                        None => self.fail("tokens.css 缺少 --ease（spec §3.5 动效缓动 token）"),
                        Some(actual) if norm(&actual) != ease_expected => self.fail(format!(
                            "--ease 值漂移：spec §3.5={ease_expected} / tokens.css={actual}（{theme}档）"
                        )),
                        _ => {}
                    }
                    match self.theme_value(theme, "--ease-in") {
                        None => self.fail("tokens.css 缺少 --ease-in（spec §3.5 动效缓动 token）"),
                        Some(actual) if norm(&actual).contains("steps(") => self.fail(format!(
                            "--ease-in={actual} 是台阶式硬切；spec §3.5 要求渐隐渐显"
                        )),
                        _ => {}
                    }
                }
                self.cx.spec_checked += 1;
            }
        }

        let mut caret_ok = false;
        for theme in ["浅色", "深色"] {
            let Some(caret_dur) = self.theme_value(theme, "--dur-caret") else {
                self.fail(format!(
                    "tokens.css {theme}块缺少 --dur-caret（光标闪烁时长 token）"
                ));
                continue;
            };
            match full_match(ms_token_re(), &norm(&caret_dur)) {
                Some(m) if m[1].parse::<f64>().unwrap_or(0.0) > 0.0 => caret_ok = true,
                _ => self.fail(format!(
                    "--dur-caret={} 必须是正的 ms 时长（光标闪烁不得为 0 或非时长；{theme}档）",
                    py_repr(&caret_dur)
                )),
            }
        }
        if caret_ok {
            self.cx.spec_checked += 1;
        }
        for theme in ["浅色", "深色"] {
            match self.theme_value(theme, "--ease-caret") {
                None => self.fail("tokens.css 缺少 --ease-caret（光标闪烁缓动 token）"),
                Some(actual) if norm(&actual).contains("steps(") => self.fail(format!(
                    "--ease-caret={actual} 是台阶式硬切；spec §3.5 光标要求渐隐渐显"
                )),
                _ => {}
            }
        }
        self.cx.spec_checked += 1;

        // ③ 界面尺度
        let topbar_re = Regex::new(r"窗口顶栏\s*(\d+)px").unwrap();
        if let Some(topbar_m) = topbar_re.captures(spec_35) {
            let topbar_px = topbar_m[1].parse::<f64>().unwrap_or(0.0);
            self.check_px_token("--topbar-h", topbar_px, "窗口顶栏");
            self.cx.spec_checked += 1;
            let win_re = Regex::new(r"窗口控制按钮占满顶栏内容高度（(\d+)px）").unwrap();
            if let Some(win_m) = win_re.captures(spec_35)
                && win_m[1].parse::<f64>().unwrap_or(0.0) != topbar_px
            {
                self.fail(format!(
                    "spec §3.5 界面尺度内部不一致：窗口顶栏 {}px vs Windows 窗口控制按钮 {}px",
                    g(topbar_px),
                    &win_m[1]
                ));
            }
        } else {
            self.fail("spec §3.5 界面尺度找不到「窗口顶栏 Npx」");
        }

        let tab_re = Regex::new(r"自适应宽度\s*(\d+)\s*[–—\-~～]\s*(\d+)\s*px").unwrap();
        if let Some(tab_m) = tab_re.captures(spec_35) {
            self.check_px_token(
                "--tab-min-w",
                tab_m[1].parse::<f64>().unwrap_or(0.0),
                "文档标签自适应宽度下限",
            );
            self.check_px_token(
                "--tab-max-w",
                tab_m[2].parse::<f64>().unwrap_or(0.0),
                "文档标签自适应宽度上限",
            );
            self.cx.spec_checked += 2;
        } else {
            self.fail("spec §3.5 界面尺度找不到「文档标签自适应宽度 N–Npx」");
        }

        let panel_tab_re = Regex::new(r"右栏\s*tab\s*(\d+)px").unwrap();
        if let Some(m) = panel_tab_re.captures(spec_35) {
            self.check_px_token(
                "--panel-tab-h",
                m[1].parse::<f64>().unwrap_or(0.0),
                "右栏 tab 高",
            );
            self.cx.spec_checked += 1;
        } else {
            self.fail("spec §3.5 界面尺度找不到「右栏 tab Npx」（38 无断言）");
        }

        let row_re = Regex::new(r"树行/文件行\s*(\d+)px").unwrap();
        if let Some(m) = row_re.captures(spec_35) {
            self.check_px_token(
                "--row-h",
                m[1].parse::<f64>().unwrap_or(0.0),
                "树行/文件行高",
            );
            self.cx.spec_checked += 1;
        } else {
            self.fail("spec §3.5 界面尺度找不到「树行/文件行 Npx」");
        }

        let statusbar_re = Regex::new(r"状态栏\s*(\d+)px").unwrap();
        if let Some(m) = statusbar_re.captures(spec_35) {
            self.check_px_token(
                "--statusbar-h",
                m[1].parse::<f64>().unwrap_or(0.0),
                "状态栏高",
            );
            self.cx.spec_checked += 1;
        } else {
            self.fail("spec §3.5 界面尺度找不到「状态栏 Npx」");
        }

        let sidebar_re = Regex::new(r"`--sidebar-w`\s*（\s*(\d+)px\s*）").unwrap();
        let panel_w_re = Regex::new(r"`--panel-w`\s*（\s*(\d+)px\s*）").unwrap();
        if let Some(m) = sidebar_re.captures(spec_35) {
            self.check_px_token(
                "--sidebar-w",
                m[1].parse::<f64>().unwrap_or(0.0),
                "侧栏缺省宽度",
            );
            self.cx.spec_checked += 1;
        } else {
            self.fail("spec §3.5 界面尺度找不到「--sidebar-w（Npx）」");
        }
        if let Some(m) = panel_w_re.captures(spec_35) {
            self.check_px_token(
                "--panel-w",
                m[1].parse::<f64>().unwrap_or(0.0),
                "右栏缺省宽度",
            );
            self.cx.spec_checked += 1;
        } else {
            self.fail("spec §3.5 界面尺度找不到「--panel-w（Npx）」");
        }

        let icon_re = Regex::new(r"命中区\s*≥\s*(\d+)\s*×\s*(\d+)\s*px").unwrap();
        if let Some(m) = icon_re.captures(spec_35) {
            let icon_min = m[1]
                .parse::<f64>()
                .unwrap_or(0.0)
                .min(m[2].parse::<f64>().unwrap_or(0.0));
            for theme in ["浅色", "深色"] {
                let Some(raw) = self.theme_value(theme, "--icon-btn") else {
                    self.fail(format!(
                        "tokens.css 缺少 --icon-btn（spec §3.5 图标按钮命中区下限 {}px）",
                        g(icon_min)
                    ));
                    continue;
                };
                match full_match(px_token_re(), &norm(&raw)) {
                    None => self.fail(format!(
                        "--icon-btn 不是 px 值：{}（{theme}档）",
                        py_repr(&raw)
                    )),
                    Some(mm) => {
                        let v = mm[1].parse::<f64>().unwrap_or(0.0);
                        if v < icon_min {
                            self.fail(format!(
                                "--icon-btn={raw} < spec §3.5 命中区下限 {}px（{theme}档）",
                                g(icon_min)
                            ));
                        }
                    }
                }
            }
            self.cx.spec_checked += 1;
        } else {
            self.fail("spec §3.5 界面尺度找不到「命中区 ≥N×Npx」");
        }

        // ④ 边框简写
        let hair_re = Regex::new(r"文档层与区域线\s*`(--hairline)`\s*（\s*`([^`]+)`\s*）").unwrap();
        if let Some(m) = hair_re.captures(spec_35) {
            if let Some(parts) = self.spec_shorthand(&m[2], "--hairline") {
                self.check_shorthand("--hairline", parts.0, &parts.1, &parts.2, "文档层与区域线");
            }
            self.cx.spec_checked += 1;
        } else {
            self.fail("spec §3.5 结构条款找不到「文档层与区域线 --hairline（...）」");
        }

        let quote_re = Regex::new(r"`--quote-bar`\s*（\s*`([^`]+)`\s*）").unwrap();
        if let Some(m) = quote_re.captures(spec_35) {
            if let Some(parts) = self.spec_shorthand(&m[1], "--quote-bar") {
                self.check_shorthand("--quote-bar", parts.0, &parts.1, &parts.2, "引用条");
            }
            self.cx.spec_checked += 1;
        } else {
            self.fail("spec §3.5 正文·引用条款找不到「--quote-bar（...）」");
        }

        let bc_tok_re = Regex::new(r"控件边界\s*`(--[a-z0-9-]+)`").unwrap();
        let bc_color_re = Regex::new(
            r"边界用\s*`(--[a-z0-9-]+)`\s*以满足\s*WCAG\s*1\.4\.11\s*的\s*≥\s*([\d.]+):1",
        )
        .unwrap();
        let hair_w_re = Regex::new(r"(\d+)px\s+发丝线").unwrap();
        let bc_tok_m = bc_tok_re.captures(spec_35);
        let bc_color_m = bc_color_re.captures(spec_35);
        let hair_w_m = hair_w_re.captures(spec_35);
        if bc_tok_m.is_none() {
            self.fail("spec §3.5 结构条款找不到「控件边界 --border-control」");
        }
        if bc_color_m.is_none() {
            self.fail(
                "spec §3.5 结构条款找不到「边界用 --text-secondary ... WCAG 1.4.11 的 ≥3:1」",
            );
        }
        if hair_w_m.is_none() {
            self.fail("spec §3.5 结构条款找不到「1px 发丝线」宽度声明");
        }
        let mut bc_token: Option<String> = None;
        let mut non_text_min: Option<f64> = None;
        if let (Some(tok), Some(col), Some(hw)) = (&bc_tok_m, &bc_color_m, &hair_w_m) {
            let t = tok[1].to_string();
            let color_tok = col[1].to_string();
            let min = col[2].parse::<f64>().unwrap_or(0.0);
            bc_token = Some(t.clone());
            non_text_min = Some(min);
            let w = hw[1].parse::<f64>().unwrap_or(0.0);
            self.check_shorthand(
                &t,
                w,
                "solid",
                &format!("var({color_tok})"),
                "功能性控件边界",
            );
            self.cx.spec_checked += 1;
        }

        // ⑤ 对比度门槛
        let ts_re = Regex::new(r"`--text-secondary`\s*，\s*≥\s*([\d.]+):1").unwrap();
        let surf_re =
            Regex::new(r"可读次要文本在\s*([a-z]+)/([a-z]+)\s*上对比度\s*≥\s*([\d.]+):1").unwrap();
        let muted_re = Regex::new(r"`--muted`\s*，\s*≥\s*([\d.]+):1").unwrap();
        let mut surfaces = vec!["--paper".to_string(), "--shell".to_string()];
        let ts_m = ts_re.captures(spec_35);
        let surf_m = surf_re.captures(spec_35);
        let muted_m = muted_re.captures(spec_35);
        if let Some(sm) = &surf_m {
            surfaces = vec![format!("--{}", &sm[1]), format!("--{}", &sm[2])];
        }
        if ts_m.is_none() {
            self.fail("spec §3.5 色条款找不到「--text-secondary，≥N:1」阈值");
        }
        if surf_m.is_none() {
            self.fail("spec §3.5 界面尺度找不到「可读次要文本在 shell/paper 上对比度 ≥N:1」");
        }
        if muted_m.is_none() {
            self.fail("spec §3.5 色条款找不到「--muted，≥N:1」阈值");
        }
        let mut text_min: Option<f64> = None;
        if let Some(tm) = &ts_m {
            let v = tm[1].parse::<f64>().unwrap_or(0.0);
            text_min = Some(v);
            if let Some(sm) = &surf_m {
                let sv = sm[3].parse::<f64>().unwrap_or(0.0);
                if (sv - v).abs() > 1e-9 {
                    self.fail(format!(
                        "spec §3.5 次要文字门槛两处不一致：--text-secondary {}:1 vs 可读次要文本 {}:1",
                        g(v),
                        &sm[3]
                    ));
                }
            }
        }

        if let Some(text_min) = text_min {
            let mut ts_ratios: Vec<String> = Vec::new();
            for theme in ["浅色", "深色"] {
                let Some(raw_ts) = self.theme_value(theme, "--text-secondary") else {
                    self.fail(format!(
                        "tokens.css {theme}块缺少 --text-secondary（spec §3.5 色）"
                    ));
                    continue;
                };
                for surf in &surfaces {
                    match self.color_contrast(theme, Some(&raw_ts), surf) {
                        None => self.fail(format!(
                            "{theme}档 --text-secondary 或 {surf} 无法解析为颜色（无法校验 ≥{}:1）",
                            g(text_min)
                        )),
                        Some(ratio) => {
                            ts_ratios.push(format!(
                                "{theme} {} {}:1",
                                surf.trim_start_matches('-'),
                                f2(ratio)
                            ));
                            if ratio < text_min {
                                self.fail(format!(
                                    "--text-secondary 在 {} 上对比度 {}:1 < {}:1（{theme}档）——spec §3.5 要求可读次要文本 ≥{}:1",
                                    surf.trim_start_matches('-'),
                                    f2(ratio),
                                    g(text_min),
                                    g(text_min)
                                ));
                            }
                        }
                    }
                }
            }
            if !ts_ratios.is_empty() {
                self.cx.spec_contrast_notes.push(format!(
                    "--text-secondary {}（≥{}:1）",
                    ts_ratios.join("、"),
                    g(text_min)
                ));
            }
            self.cx.spec_checked += 1;
        }

        if let Some(mm) = &muted_m {
            let muted_min = mm[1].parse::<f64>().unwrap_or(0.0);
            let mut muted_ratios: Vec<String> = Vec::new();
            for theme in ["浅色", "深色"] {
                let Some(raw_muted) = self.theme_value(theme, "--muted") else {
                    self.fail(format!("tokens.css {theme}块缺少 --muted（spec §3.5 色）"));
                    continue;
                };
                for surf in ["--paper", "--shell"] {
                    match self.color_contrast(theme, Some(&raw_muted), surf) {
                        None => self.fail(format!(
                            "{theme}档 --muted 或 {surf} 无法解析为颜色（无法校验 ≥{}:1）",
                            g(muted_min)
                        )),
                        Some(ratio) => {
                            muted_ratios.push(format!(
                                "{theme} {} {}:1",
                                surf.trim_start_matches('-'),
                                f2(ratio)
                            ));
                            if ratio < muted_min {
                                self.fail(format!(
                                    "--muted 在 {} 上对比度 {}:1 < {}:1（{theme}档）——spec §3.5 要求图标与装饰 ≥{}:1",
                                    surf.trim_start_matches('-'),
                                    f2(ratio),
                                    g(muted_min),
                                    g(muted_min)
                                ));
                            }
                        }
                    }
                }
            }
            if !muted_ratios.is_empty() {
                self.cx.spec_contrast_notes.push(format!(
                    "--muted {}（≥{}:1）",
                    muted_ratios.join("、"),
                    g(muted_min)
                ));
            }
            self.cx.spec_checked += 1;
        }

        if let (Some(non_text_min), Some(bc_token)) = (non_text_min, &bc_token) {
            let mut bc_ratios: Vec<String> = Vec::new();
            for theme in ["浅色", "深色"] {
                let Some(raw_bc) = self.theme_value(theme, bc_token) else {
                    self.fail(format!(
                        "tokens.css {theme}块缺少 {bc_token}（spec §3.5 结构）"
                    ));
                    continue;
                };
                let Some(parts) = spec_shorthand_parts(&raw_bc) else {
                    continue;
                };
                let border_color = parts.2;
                for surf in &surfaces {
                    match self.color_contrast(theme, Some(&border_color), surf) {
                        None => self.fail(format!(
                            "{theme}档 {bc_token} 边界色 {} 或 {surf} 无法解析为颜色（无法校验 ≥{}:1）",
                            py_repr(&border_color),
                            g(non_text_min)
                        )),
                        Some(ratio) => {
                            bc_ratios.push(format!(
                                "{theme} {} {}:1",
                                surf.trim_start_matches('-'),
                                f2(ratio)
                            ));
                            if ratio < non_text_min {
                                self.fail(format!(
                                    "{bc_token} 边界色在 {} 上对比度 {}:1 < {}:1（{theme}档）——spec §3.5 功能边界 WCAG 1.4.11 要求 ≥{}:1",
                                    surf.trim_start_matches('-'),
                                    f2(ratio),
                                    g(non_text_min),
                                    g(non_text_min)
                                ));
                            }
                        }
                    }
                }
            }
            if !bc_ratios.is_empty() {
                self.cx.spec_contrast_notes.push(format!(
                    "{bc_token} {}（≥{}:1）",
                    bc_ratios.join("、"),
                    g(non_text_min)
                ));
            }
            self.cx.spec_checked += 1;
        }

        // ⑥ 焦点环
        let focus_re = Regex::new(r"焦点环统一\s*(\d+)px\s*`(--[a-z0-9-]+)`").unwrap();
        let focus_base_re = Regex::new(r"焦点环统一[^\n]*?（\s*`(--[a-z0-9-]+)`\s*派生").unwrap();
        let focus_m = focus_re.captures(spec_35);
        let focus_base_m = focus_base_re.captures(spec_35);
        if let Some(fm) = &focus_m {
            let focus_w = fm[1].parse::<f64>().unwrap_or(0.0);
            let focus_color_token = fm[2].to_string();
            self.check_shorthand(
                "--focus-outline",
                focus_w,
                "solid",
                &format!("var({focus_color_token})"),
                "焦点环",
            );
            self.cx.spec_checked += 1;
            if let Some(fbm) = &focus_base_m {
                let focus_base_token = fbm[1].to_string();
                let derived_re = Regex::new(&format!(
                    r"var\(\s*{}\s*\)",
                    regex::escape(&focus_base_token)
                ))
                .unwrap();
                for theme in ["浅色", "深色"] {
                    let Some(raw_fc) = self.theme_value(theme, &focus_color_token) else {
                        self.fail(format!(
                            "tokens.css {theme}块缺少 {focus_color_token}（spec §3.5 焦点环颜色）"
                        ));
                        continue;
                    };
                    if !derived_re.is_match(&raw_fc) {
                        self.fail(format!(
                            "{focus_color_token}={} 未由 {focus_base_token} 派生（{theme}档）——spec §3.5 要求焦点环为 --ink 派生",
                            py_repr(&raw_fc)
                        ));
                    }
                    if raw_fc.contains("--accent") {
                        self.fail(format!(
                            "{focus_color_token}={} 引用了 --accent（{theme}档）——spec §3.5 要求焦点环去朱砂、由 {focus_base_token} 派生",
                            py_repr(&raw_fc)
                        ));
                    }
                }
                self.cx.spec_checked += 1;
            } else {
                self.fail("spec §3.5 界面尺度找不到「焦点环 --focus-color 由 --ink 派生」");
            }

            if let Some(non_text_min) = non_text_min {
                let mut focus_ratios: Vec<String> = Vec::new();
                for theme in ["浅色", "深色"] {
                    let Some(raw_fo) = self.theme_value(theme, "--focus-outline") else {
                        continue;
                    };
                    let Some(parts) = spec_shorthand_parts(&raw_fo) else {
                        continue;
                    };
                    let focus_color_raw = parts.2;
                    for surf in &surfaces {
                        match self.color_contrast(theme, Some(&focus_color_raw), surf) {
                            None => self.fail(format!(
                                "{theme}档 --focus-outline 颜色 {} 或 {surf} 无法解析为颜色（无法校验焦点环 ≥{}:1）",
                                py_repr(&focus_color_raw),
                                g(non_text_min)
                            )),
                            Some(ratio) => {
                                focus_ratios.push(format!(
                                    "{theme} {} {}:1",
                                    surf.trim_start_matches('-'),
                                    f2(ratio)
                                ));
                                if ratio < non_text_min {
                                    self.fail(format!(
                                        "--focus-outline 叠在 {} 上有效对比度 {}:1 < {}:1（{theme}档）——spec §3.5 焦点环须可见（WCAG 1.4.11 非文本 ≥{}:1）",
                                        surf.trim_start_matches('-'),
                                        f2(ratio),
                                        g(non_text_min),
                                        g(non_text_min)
                                    ));
                                }
                            }
                        }
                    }
                }
                if !focus_ratios.is_empty() {
                    self.cx.spec_contrast_notes.push(format!(
                        "--focus-outline {}（≥{}:1）",
                        focus_ratios.join("、"),
                        g(non_text_min)
                    ));
                }
                self.cx.spec_checked += 1;
            }
        } else {
            self.fail("spec §3.5 界面尺度找不到「焦点环统一 Npx --focus-color」");
        }
    }
}

#[cfg(test)]
#[path = "design_tests.rs"]
mod tests;
