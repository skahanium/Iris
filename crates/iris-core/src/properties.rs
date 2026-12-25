//! frontmatter 属性与类型注册表（M1b S1，spec §2.5）。
//!
//! 严格 YAML 子集（frontmatter）：
//! - 顶层 mapping、字符串键；值为标量或字符串元素的列表（单层 flow/block）；
//! - 锚点/别名/自定义 tag/多行块/嵌套结构：保留原文并标记 `unsupported`，S2 拒绝写回；
//! - 坏 YAML（语法破损、重复键等）：整篇属性置空并报 `error`，不阻断正文索引。
//!
//! 值归一化按 YAML 形态（不按声明类型）：引号标量一律字符串；数字样/布尔样裸标量
//! 归一为 number/bool；`YYYY-MM-DD` 裸标量归一为字符串（date 形态）；列表元素
//! 归一为字符串。声明类型不符时保留原值并给警告（面板标红）。
//!
//! span 语义（S2 单键写回消费）：
//! - `entry_span` = [键首字节, 值末字节)：整个顶层条目（不含行尾换行与行尾注释）；
//! - `value_span` = [冒号后一字节, 值末字节)：替换区含键后空白/续行；行尾注释与
//!   值后留白保留原字节。`null` 值的 `value_span` 为空区间（冒号后）。

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::CoreError;

/// 属性值：与 IPC 契约一致（commands 冻结：`string|number|boolean|string[]|null`）。
/// serde 采用无标签 JSON 形态（null/bool/number/string/string[]）。
#[derive(Debug, Clone, PartialEq, TS)]
#[ts(type = "string | number | boolean | Array<string> | null")]
pub enum PropertyValue {
    Text(String),
    Number(serde_json::Number),
    Bool(bool),
    List(Vec<String>),
    Null,
}

impl Serialize for PropertyValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.json().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PropertyValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(deserializer)?;
        Ok(PropertyValue::from_json(&v))
    }
}

impl PropertyValue {
    pub fn json(&self) -> serde_json::Value {
        match self {
            PropertyValue::Text(s) => serde_json::Value::String(s.clone()),
            PropertyValue::Number(n) => serde_json::Value::Number(n.clone()),
            PropertyValue::Bool(b) => serde_json::Value::Bool(*b),
            PropertyValue::List(items) => serde_json::Value::Array(
                items
                    .iter()
                    .map(|s| serde_json::Value::String(s.clone()))
                    .collect(),
            ),
            PropertyValue::Null => serde_json::Value::Null,
        }
    }

    pub fn from_json(v: &serde_json::Value) -> Self {
        match v {
            serde_json::Value::Null => PropertyValue::Null,
            serde_json::Value::Bool(b) => PropertyValue::Bool(*b),
            serde_json::Value::Number(n) => PropertyValue::Number(n.clone()),
            serde_json::Value::String(s) => PropertyValue::Text(s.clone()),
            serde_json::Value::Array(items) => PropertyValue::List(
                items
                    .iter()
                    .map(|i| i.as_str().unwrap_or_default().to_string())
                    .collect(),
            ),
            other => PropertyValue::Text(other.to_string()),
        }
    }
}

/// 顶层条目（解析输出；S0 语料 golden 的 `value_text`/`unsupported` 同源）。
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyEntry {
    pub key: String,
    /// 原样值文本（含引号/锚点标记；null 为空串；续行保留缩进）
    pub value_text: String,
    pub value: PropertyValue,
    /// 锚点/别名/自定义 tag/多行块/嵌套结构：保留原文、写回拒绝
    pub unsupported: bool,
    /// [键首字节, 值末字节)
    pub entry_span: (usize, usize),
    /// [冒号后一字节, 值末字节)
    pub value_span: (usize, usize),
}

/// frontmatter 解析结果。`error` 为坏 YAML（与定界的 `frontmatter_error` 分开）。
#[derive(Debug, Clone, PartialEq)]
pub struct Frontmatter {
    pub entries: Vec<PropertyEntry>,
    pub error: Option<String>,
}

/// 解析 frontmatter 属性（严格子集）。
///
/// `source` 为磁盘文本（已去 BOM、LF 归一）；`body_offset` 来自 `parse_doc`。
/// `body_offset == 0`（无 frontmatter 或未闭合）返回空 entries。span 为绝对字节偏移。
pub fn parse(source: &str, body_offset: usize) -> Frontmatter {
    if body_offset == 0 || body_offset > source.len() {
        return Frontmatter {
            entries: Vec::new(),
            error: None,
        };
    }
    let region = &source[..body_offset];
    let mut lines: Vec<(usize, &str)> = Vec::new();
    let mut pos = 0usize;
    for line in region.split_inclusive('\n') {
        lines.push((pos, line));
        pos += line.len();
    }
    // 首行 `---` 与末行闭合符（`---`/`...`）之间是属性区
    let body: &[(usize, &str)] = if lines.len() >= 2 {
        &lines[1..lines.len() - 1]
    } else {
        &[]
    };
    parse_entries(source, body)
}

/// 供调用方复用：整篇文档 → frontmatter 属性（定界错误时不解析）。
///
/// `parsed` 由调用方用 `parser::parse_doc(source)`（或带语法模型的入口）产出；
/// properties 不再自己调用 `parse_doc`（生产环单向）。
pub fn parse_doc_frontmatter(source: &str, parsed: &crate::parser::ParsedDoc) -> Frontmatter {
    if parsed.frontmatter_error.is_some() {
        return Frontmatter {
            entries: Vec::new(),
            error: None,
        };
    }
    parse(source, parsed.body_offset)
}

/// 扫描顶层条目。`lines` 为（绝对起点, 含换行原文）序列。
fn parse_entries(source: &str, lines: &[(usize, &str)]) -> Frontmatter {
    let mut entries: Vec<PropertyEntry> = Vec::new();
    let mut error: Option<String> = None;
    let mut i = 0usize;

    while i < lines.len() {
        let (start, raw) = lines[i];
        let text = raw.trim_end_matches('\n').trim_end_matches('\r');
        let trimmed = text.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        if text.starts_with(' ') || text.starts_with('\t') {
            error = Some(format!("顶层出现缩进行（字节 {start}）"));
            break;
        }
        let Some(colon) = text.find(':') else {
            error = Some(format!("顶层行不是 `key: value` 形态（字节 {start}）"));
            break;
        };
        let key_raw = &text[..colon];
        let key = key_raw.trim_end();
        if key.is_empty() || key != key_raw.trim() || key.contains('#') {
            error = Some(format!("非法键（字节 {start}）"));
            break;
        }
        let after_colon = colon + 1;
        let rest = &text[after_colon..];
        if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
            // `key:value` 不是合法块映射条目（需 `key: ` 或 `key:` 行尾）
            error = Some(format!("键 `{key}` 的 `:` 后缺少空格"));
            break;
        }

        // 续行：缩进内容（其间空行/注释行从属）；遇到列 0 行结束
        let mut j = i + 1;
        let mut cont: Vec<(usize, &str)> = Vec::new();
        while j < lines.len() {
            let (cstart, craw) = lines[j];
            let ctext = craw.trim_end_matches('\n').trim_end_matches('\r');
            let ctrim = ctext.trim_start();
            if ctrim.is_empty() {
                if cont_looks_like_value(&lines[j + 1..]) {
                    cont.push((cstart, craw));
                    j += 1;
                    continue;
                }
                break;
            }
            if ctext.starts_with(' ') || ctext.starts_with('\t') {
                cont.push((cstart, craw));
                j += 1;
                continue;
            }
            break;
        }

        match parse_entry(source, key, start, after_colon, rest, &cont) {
            Ok(e) => {
                entries.push(e);
                i = j;
            }
            Err(msg) => {
                error = Some(msg);
                break;
            }
        }
    }

    if error.is_none() {
        let mut seen = std::collections::BTreeSet::new();
        for e in &entries {
            if !seen.insert(e.key.clone()) {
                error = Some(format!("重复键 `{}`", e.key));
                break;
            }
        }
    }
    if error.is_some() {
        entries.clear();
    }
    Frontmatter { entries, error }
}

/// 空行之后是否还有缩进内容（决定空行是否从属于值区）。
fn cont_looks_like_value(lines: &[(usize, &str)]) -> bool {
    for (_, lraw) in lines {
        let l = lraw.trim_end_matches('\n').trim_end_matches('\r');
        if l.trim().is_empty() {
            continue;
        }
        return l.starts_with(' ') || l.starts_with('\t');
    }
    false
}

/// 解析单个条目。`rest` 为冒号后整段（含前导空格/行尾注释）。
fn parse_entry(
    source: &str,
    key: &str,
    key_start: usize,
    after_colon: usize,
    rest: &str,
    cont: &[(usize, &str)],
) -> Result<PropertyEntry, String> {
    let value_region_start = key_start + after_colon;
    let (commentless, _comment) = split_trailing_comment(rest);
    let inline = commentless.trim_end();
    let inline_t = inline.trim();
    // 行内值末（不含行尾注释与尾白）；续行场景由 entry_end_with_cont 接管
    let inline_end = value_region_start + inline.len();

    let has_cont = cont.iter().any(|(_, l)| {
        let t = l.trim_end_matches('\n').trim_end_matches('\r');
        !t.trim().is_empty() && !t.trim_start().starts_with('#')
    });

    let finish = |value_text: String, value: PropertyValue, unsupported: bool, value_end: usize| {
        PropertyEntry {
            key: key.to_string(),
            value_text,
            value,
            unsupported,
            entry_span: (key_start, value_end),
            value_span: (value_region_start, value_end),
        }
    };

    // 值区末（含续行原文）：unsupported/多行场景用；行尾注释不进 span
    let raw_end = entry_end_with_cont(inline_end, cont);

    // 块标量 / 锚点 / 别名 / 自定义 tag / flow 映射：unsupported
    if inline_t
        .chars()
        .next()
        .map(|c| matches!(c, '|' | '>' | '&' | '*' | '!' | '{'))
        .unwrap_or(false)
    {
        let value_text = raw_value_text(source, value_region_start, raw_end);
        return Ok(finish(value_text, PropertyValue::Null, true, raw_end));
    }

    // 行内标量带缩进续行 = 多行值：unsupported
    if !inline_t.is_empty() && has_cont {
        let value_text = raw_value_text(source, value_region_start, raw_end);
        return Ok(finish(value_text, PropertyValue::Null, true, raw_end));
    }

    if inline_t.is_empty() {
        if !has_cont {
            // null（键存在无值）
            return Ok(finish(
                String::new(),
                PropertyValue::Null,
                false,
                value_region_start,
            ));
        }
        return parse_block_value(source, key_start, value_region_start, cont, &finish);
    }

    // 单行标量或 flow 列表
    if inline_t.starts_with('[') {
        // 嵌套结构：超子集 → unsupported
        let inner_flow = inline_t.strip_prefix('[').unwrap_or(inline_t);
        if inner_flow.contains('[') || inner_flow.contains('{') {
            let value_text = raw_value_text(source, value_region_start, raw_end);
            return Ok(finish(value_text, PropertyValue::Null, true, raw_end));
        }
        return match parse_flow_list(inline_t) {
            Ok(items) => {
                let value_end = value_region_start + inline.len();
                Ok(finish(
                    inline_t.to_string(),
                    PropertyValue::List(items),
                    false,
                    value_end,
                ))
            }
            Err(FlowErr::Unsupported) => {
                let value_text = raw_value_text(source, value_region_start, raw_end);
                Ok(finish(value_text, PropertyValue::Null, true, raw_end))
            }
            Err(FlowErr::Malformed(msg)) => Err(msg),
        };
    }
    let value = parse_scalar(inline_t)?;
    let value_end = value_region_start + inline.len();
    Ok(finish(inline_t.to_string(), value, false, value_end))
}

/// 值区（块列表/嵌套/块标量）解析。只有单层块列表是 supported。
fn parse_block_value(
    source: &str,
    key_start: usize,
    value_region_start: usize,
    cont: &[(usize, &str)],
    finish: &dyn Fn(String, PropertyValue, bool, usize) -> PropertyEntry,
) -> Result<PropertyEntry, String> {
    let _ = key_start;
    let raw_end = entry_end_with_cont(value_region_start, cont);
    let unsupported_entry =
        |text: String| -> PropertyEntry { finish(text, PropertyValue::Null, true, raw_end) };

    let Some(&(first_start, first_raw)) = cont.iter().find(|(_, l)| {
        let t = l.trim_end_matches('\n').trim_end_matches('\r');
        !t.trim().is_empty() && !t.trim_start().starts_with('#')
    }) else {
        return Ok(finish(
            String::new(),
            PropertyValue::Null,
            false,
            value_region_start,
        ));
    };
    let first = first_raw.trim_end_matches('\n').trim_end_matches('\r');
    let first_trim = first.trim_start();

    // 块标量 / 锚点 / tag / flow 映射 / 非列表续行（嵌套 mapping）→ unsupported
    if first_trim
        .chars()
        .next()
        .map(|c| matches!(c, '|' | '>' | '&' | '*' | '!' | '{'))
        .unwrap_or(false)
        || !(first_trim.starts_with("- ") || first_trim == "-")
    {
        return Ok(unsupported_entry(raw_value_text(
            source,
            value_region_start,
            raw_end,
        )));
    }

    let indent = first.len() - first_trim.len();
    let mut items: Vec<String> = Vec::new();
    let mut value_end = value_region_start;
    for (cstart, craw) in cont {
        let ct = craw.trim_end_matches('\n').trim_end_matches('\r');
        let ctrim = ct.trim_start();
        if ctrim.is_empty() || ctrim.starts_with('#') {
            continue;
        }
        let cindent = ct.len() - ctrim.len();
        if cindent < indent {
            break;
        }
        if cindent > indent {
            // 嵌套结构 → unsupported
            return Ok(unsupported_entry(raw_value_text(
                source,
                value_region_start,
                raw_end,
            )));
        }
        if !(ctrim.starts_with("- ") || ctrim == "-") {
            return Ok(unsupported_entry(raw_value_text(
                source,
                value_region_start,
                raw_end,
            )));
        }
        let item_raw = if ctrim == "-" { "" } else { &ctrim[2..] };
        let (item_val, _c) = split_trailing_comment(item_raw);
        let item_val = item_val.trim_end().trim();
        if item_val.contains(": ") || item_val.starts_with('{') {
            // 列表项是嵌套 mapping → unsupported
            return Ok(unsupported_entry(raw_value_text(
                source,
                value_region_start,
                raw_end,
            )));
        }
        let item = parse_scalar(item_val)?;
        match item {
            PropertyValue::Text(s) => items.push(s),
            PropertyValue::Number(n) => items.push(n.to_string()),
            PropertyValue::Bool(b) => items.push(b.to_string()),
            PropertyValue::Null => return Err("列表元素不能为 null".into()),
            PropertyValue::List(_) => {
                return Ok(unsupported_entry(raw_value_text(
                    source,
                    value_region_start,
                    raw_end,
                )));
            }
        }
        value_end = cstart + ct.len();
    }
    let value_text = raw_value_text(source, value_region_start, value_end);
    let _ = first_start;
    Ok(finish(
        value_text,
        PropertyValue::List(items),
        false,
        value_end,
    ))
}

/// 值区末字节（含续行原文；忽略纯空行/注释尾）。
fn entry_end_with_cont(key_line_end: usize, cont: &[(usize, &str)]) -> usize {
    for (cstart, craw) in cont.iter().rev() {
        let ct = craw.trim_end_matches('\n').trim_end_matches('\r');
        if !ct.trim().is_empty() {
            return cstart + ct.len();
        }
    }
    key_line_end
}

/// 原样值文本：去首行前导空白，保留续行缩进，去尾部空白。
fn raw_value_text(source: &str, start: usize, end: usize) -> String {
    let s = source
        .get(start.min(source.len())..end.min(source.len()))
        .unwrap_or_default();
    let s = s.trim_end();
    match s.find('\n') {
        Some(n) => format!("{}{}", s[..n].trim_start(), &s[n..]),
        None => s.trim_start().to_string(),
    }
}

/// 行内注释剥离：空白 + `#` 起注释；引号内不剥。
fn split_trailing_comment(inline: &str) -> (&str, &str) {
    let bytes = inline.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => {
                if !(in_double && i > 0 && bytes[i - 1] == b'\\') {
                    in_double = !in_double;
                }
            }
            b'#' if !in_single && !in_double => {
                if i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t' {
                    return (inline[..i].trim_end(), inline[i..].trim_start());
                }
            }
            _ => {}
        }
        i += 1;
    }
    (inline, "")
}

/// 标量归一化（引号/数字/布尔/日期样/null/普通串）。
fn parse_scalar(text: &str) -> Result<PropertyValue, String> {
    let t = text.trim();
    if t.is_empty() || t == "null" || t == "~" {
        return Ok(PropertyValue::Null);
    }
    if t.starts_with('"') {
        let body = t
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .ok_or_else(|| "双引号字符串未闭合".to_string())?;
        return Ok(PropertyValue::Text(unescape_double(body)?));
    }
    if t.starts_with('\'') {
        let body = t
            .strip_prefix('\'')
            .and_then(|s| s.strip_suffix('\''))
            .ok_or_else(|| "单引号字符串未闭合".to_string())?;
        return Ok(PropertyValue::Text(body.replace("''", "'")));
    }
    if t == "true" {
        return Ok(PropertyValue::Bool(true));
    }
    if t == "false" {
        return Ok(PropertyValue::Bool(false));
    }
    if t.contains(": ") {
        return Err("裸标量含 `: `（需加引号）".into());
    }
    if let Ok(n) = t.parse::<serde_json::Number>() {
        return Ok(PropertyValue::Number(n));
    }
    Ok(PropertyValue::Text(t.to_string()))
}

fn unescape_double(body: &str) -> Result<String, String> {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => return Err(format!("不支持的转义 `\\{other}`")),
            None => return Err("字符串以转义符结尾".into()),
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
enum FlowErr {
    /// 语法破损（未闭合、引号、空元素）
    Malformed(String),
    /// 超出严格子集（嵌套、锚点/别名/tag）
    Unsupported,
}

/// flow 列表：`[a, "b", 3]`，单层、字符串元素。
fn parse_flow_list(text: &str) -> Result<Vec<String>, FlowErr> {
    let inner = text
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| FlowErr::Malformed("flow 列表未闭合".into()))?;
    let parts = split_flow_parts(inner).map_err(FlowErr::Malformed)?;
    let mut items = Vec::new();
    for part in parts {
        let t = part.trim();
        if t.is_empty() {
            return Err(FlowErr::Malformed("flow 列表存在空元素".into()));
        }
        if t.starts_with('[') || t.starts_with('{') {
            return Err(FlowErr::Unsupported);
        }
        if t.starts_with('&') || t.starts_with('*') || t.starts_with('!') {
            return Err(FlowErr::Unsupported);
        }
        let v = parse_scalar(t).map_err(FlowErr::Malformed)?;
        match v {
            PropertyValue::Text(s) => items.push(s),
            PropertyValue::Number(n) => items.push(n.to_string()),
            PropertyValue::Bool(b) => items.push(b.to_string()),
            PropertyValue::Null => {
                return Err(FlowErr::Malformed("列表元素不能为 null".into()));
            }
            PropertyValue::List(_) => return Err(FlowErr::Unsupported),
        }
    }
    Ok(items)
}

/// 按深度 0 的逗号切分 flow 容器内容（引号与 `[]`/`{}` 感知）。
fn split_flow_parts(inner: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for c in inner.chars() {
        if in_double {
            cur.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_double = false;
            }
            continue;
        }
        if in_single {
            cur.push(c);
            if c == '\'' {
                in_single = false;
            }
            continue;
        }
        match c {
            '\'' => {
                in_single = true;
                cur.push(c);
            }
            '"' => {
                in_double = true;
                cur.push(c);
            }
            '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return Err("flow 容器提前闭合".into());
                }
                cur.push(c);
            }
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    if in_single || in_double {
        return Err("flow 内引号未闭合".into());
    }
    if depth != 0 {
        return Err("flow 容器未闭合".into());
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// 类型注册表（vault 根 `iris.yaml`，spec §2.5 / ADR-0009）
// ---------------------------------------------------------------------------

/// 八类。
pub const PROPERTY_TYPES: [&str; 8] = [
    "text",
    "number",
    "date",
    "checkbox",
    "select",
    "multi_select",
    "note_ref",
    "note_refs",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PropDef {
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub options: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct TypeDef {
    pub properties: BTreeMap<String, PropDef>,
    /// `iris.yaml` 中的声明顺序（面板/视图展示用；`properties` 仍是查找表）。
    #[serde(default)]
    pub property_order: Vec<String>,
}

/// 注册表快照（`types_get` 返回形状，commands 冻结）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct TypesSnapshot {
    /// JSON 传输为 number（commands 冻结：`dialect: number|null`）
    #[ts(type = "number | null")]
    pub dialect: Option<i64>,
    pub types: BTreeMap<String, TypeDef>,
    pub warnings: Vec<String>,
}

/// 类型注册表：`iris.yaml` 的内存快照。未知键保留在 `raw_keys`（M2 写回不得删）。
#[derive(Debug, Clone, Default)]
pub struct Registry {
    pub dialect: Option<i64>,
    pub types: BTreeMap<String, TypeDef>,
    pub plugins_enabled: Vec<String>,
    pub raw_keys: Vec<String>,
    pub warnings: Vec<String>,
    /// malformed：`types_get` 返回 `INVALID_REGISTRY`，类型化写入禁用
    pub malformed: bool,
    /// 存在 `dialect` 键但无法解析为整数（未知方言版本）：调用方按只读处理
    pub dialect_unparsed: bool,
}

impl Registry {
    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    pub fn prop_def(&self, note_type: Option<&str>, key: &str) -> Option<&PropDef> {
        let t = note_type?;
        self.types.get(t)?.properties.get(key)
    }

    pub fn snapshot(&self) -> TypesSnapshot {
        TypesSnapshot {
            dialect: self.dialect,
            types: self.types.clone(),
            warnings: self.warnings.clone(),
        }
    }
}

/// 读取 `vault/iris.yaml`。缺失 → 空注册表（不是错误）；不写任何文件。
pub fn load_registry(root: &Path) -> Registry {
    match std::fs::read_to_string(root.join("iris.yaml")) {
        Ok(text) => parse_registry(&text),
        Err(_) => Registry::default(),
    }
}

/// 文本里是否存在顶层 `dialect` 键（用于「键存在但解析失败」的 fail-closed 判定）。
fn has_dialect_key(text: &str) -> bool {
    text.lines().any(|line| {
        let t = line.trim_end();
        !line.starts_with([' ', '\t']) && t.starts_with("dialect:")
    })
}

/// 解析 `iris.yaml` 文本（缩进感知的严格子集）。
pub fn parse_registry(text: &str) -> Registry {
    let mut reg = parse_registry_inner(text);
    // fail-closed：存在 `dialect` 键但没解析出整数（坏 YAML / 非整数 / 带引号）时
    // 标记为「未知方言版本」，由调用方按只读处理（不得在未知方言上写入）。
    if reg.dialect.is_none() && has_dialect_key(text) {
        reg.dialect_unparsed = true;
        reg.warnings
            .push("iris.yaml 的 dialect 无法解析为整数（按未知方言只读处理）".to_string());
    }
    reg
}

fn parse_registry_inner(text: &str) -> Registry {
    let mut reg = Registry::default();
    match parse_registry_rows(&text.lines().collect::<Vec<_>>(), &mut reg) {
        Ok(()) => {
            let mut extra = Vec::new();
            for (tname, tdef) in &mut reg.types {
                for (key, def) in &mut tdef.properties {
                    if !PROPERTY_TYPES.contains(&def.type_.as_str()) {
                        extra.push(format!("`{tname}.{key}` 类型 `{}` 非法", def.type_));
                        def.type_ = "text".into();
                    }
                    if def.type_ == "select"
                        && !matches!(def.options.as_ref(), Some(o) if !o.is_empty())
                    {
                        extra.push(format!("`{tname}.{key}` 为 select 但缺少 options"));
                        def.options = Some(Vec::new());
                    }
                }
            }
            reg.warnings.extend(extra);
        }
        Err(msg) => {
            reg.warnings.push(msg);
            reg.malformed = true;
            reg.types.clear();
            reg.plugins_enabled.clear();
        }
    }
    reg
}

/// 行（行号, 缩进, 内容）。
type Row = (usize, usize, String);

fn rows_of(lines: &[&str]) -> Vec<Row> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#')
        })
        .map(|(n, l)| {
            let indent = l.len() - l.trim_start().len();
            (n + 1, indent, l.trim().to_string())
        })
        .collect()
}

fn split_entry(text: &str, ln: usize) -> Result<(String, String), String> {
    let Some(colon) = text.find(':') else {
        return Err(format!("第 {ln} 行不是 `key:` 形态"));
    };
    let key = text[..colon].trim().to_string();
    if key.is_empty() {
        return Err(format!("第 {ln} 行空键"));
    }
    let inline = text[colon + 1..].trim().to_string();
    Ok((key, inline))
}

fn parse_registry_rows(lines: &[&str], reg: &mut Registry) -> Result<(), String> {
    let rows = rows_of(lines);
    let mut i = 0usize;
    while i < rows.len() {
        let (ln, indent, text) = &rows[i];
        if *indent != 0 {
            return Err(format!("顶层缩进行（第 {ln} 行）"));
        }
        let (key, inline) = split_entry(text, *ln)?;
        match key.as_str() {
            "dialect" => {
                reg.dialect = Some(
                    inline
                        .parse()
                        .map_err(|_| format!("dialect 非整数（第 {ln} 行）"))?,
                );
                i += 1;
            }
            "types" => {
                if !inline.is_empty() {
                    return Err("types 应为映射".into());
                }
                i = parse_level_block(&rows, i + 1, *indent, reg, parse_type_level)?;
            }
            "plugins" => {
                // 插件块的语法错误只让插件侧 fail-closed（清空 enabled + 告警），
                // 不得使整份注册表 malformed、不得清空 `types`（plugins.md §2）。
                // `plugins: # 注释` 仍是块形态：行尾注释不是值。
                let comment_only = inline.starts_with('#');
                if !inline.is_empty() && !comment_only {
                    reg.warnings
                        .push("`plugins` 应为映射（已忽略）".to_string());
                    reg.plugins_enabled.clear();
                    // 跳过它的**整个**缩进块：只跳一行的话，缩进的子行会在下一轮被当成
                    // 「顶层缩进行」，把整份注册表误判为 malformed 并清空 `types`。
                    let mut j = i + 1;
                    while j < rows.len() && rows[j].1 > *indent {
                        j += 1;
                    }
                    i = j;
                } else {
                    i = parse_plugins_block(&rows, i + 1, *indent, reg);
                }
            }
            other => {
                // 未知顶层键是数据，不是错误：跳过它的整个缩进块（子配置
                // 对 M1b 不透明），继续解析后面的核心键；否则任何带嵌套的
                // 未知配置都会把整份注册表误判为 malformed。
                reg.raw_keys.push(other.to_string());
                let mut j = i + 1;
                while j < rows.len() && rows[j].1 > *indent {
                    j += 1;
                }
                i = j;
            }
        }
    }
    Ok(())
}

/// 解析一层块（children 缩进 > parent）；`f` 处理每个 (key, inline, 子块)。
fn parse_level_block(
    rows: &[Row],
    start: usize,
    parent_indent: usize,
    reg: &mut Registry,
    mut f: impl FnMut(&str, &str, &[Row], &mut Registry) -> Result<(), String>,
) -> Result<usize, String> {
    let mut i = start;
    while i < rows.len() {
        let (ln, indent, text) = &rows[i];
        if *indent <= parent_indent {
            break;
        }
        let child_indent = *indent;
        let (key, inline) = split_entry(text, *ln)?;
        // 子块：连续的更深缩进行
        let mut j = i + 1;
        while j < rows.len() && rows[j].1 > child_indent {
            j += 1;
        }
        // j 之前、i 之后、缩进 > child_indent 的行是孙层；
        // 直接子层（缩进 == child_indent 的后续行）留给下一个循环
        // 这里收集「缩进 > child_indent」的行作为孙块
        let grand: Vec<Row> = rows[i + 1..j].to_vec();
        f(&key, &inline, &grand, reg)?;
        // 前进到下一个直接子层行（跳过孙层与更深）
        let mut k = i + 1;
        while k < rows.len() && rows[k].1 > child_indent {
            k += 1;
        }
        i = k;
    }
    Ok(i)
}

fn parse_type_level(
    key: &str,
    inline: &str,
    grand: &[Row],
    reg: &mut Registry,
) -> Result<(), String> {
    if !inline.is_empty() {
        return Err(format!("`types.{key}` 应为映射"));
    }
    if reg.types.contains_key(key) {
        reg.warnings.push(format!("重复类型 `{key}`"));
    }
    let mut tdef = TypeDef {
        properties: BTreeMap::new(),
        property_order: Vec::new(),
    };
    // grand 中只认 `properties:`；未知键保留
    let mut i = 0usize;
    while i < grand.len() {
        let (ln, indent, text) = &grand[i];
        let (k, inline) = split_entry(text, *ln)?;
        if k == "properties" {
            if !inline.is_empty() {
                return Err(format!("`{key}.properties` 应为映射"));
            }
            // properties 条目：缩进 > indent
            let mut j = i + 1;
            let mut props: Vec<Row> = Vec::new();
            while j < grand.len() && grand[j].1 > *indent {
                props.push(grand[j].clone());
                j += 1;
            }
            for (pln, _, ptext) in &props {
                let (pkey, pval) = split_entry(ptext, *pln)?;
                if tdef.properties.contains_key(&pkey) {
                    reg.warnings
                        .push(format!("`{key}.properties` 重复键 `{pkey}`"));
                }
                let def = if pval.starts_with('{') {
                    parse_flow_prop_def(&pval).map_err(|e| format!("`{key}.{pkey}`：{e}"))?
                } else if pval.is_empty() {
                    return Err(format!("`{key}.{pkey}` 缺类型"));
                } else if pval.starts_with(['[', '&', '*', '!', '|', '>']) {
                    // 属性定义只接受 `key: <type>` 或 `{...}`；其他形态 = 结构破损
                    return Err(format!("`{key}.{pkey}` 属性定义形态不支持（坏 YAML）"));
                } else {
                    PropDef {
                        type_: pval,
                        label: None,
                        options: None,
                    }
                };
                if !tdef.properties.contains_key(&pkey) {
                    tdef.property_order.push(pkey.clone());
                }
                tdef.properties.insert(pkey, def);
            }
            i = j;
        } else {
            reg.raw_keys.push(format!("types.{key}.{k}"));
            let mut j = i + 1;
            while j < grand.len() && grand[j].1 > *indent {
                j += 1;
            }
            i = j;
        }
    }
    reg.types.insert(key.to_string(), tdef);
    Ok(())
}

fn is_sequence_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ") || text.starts_with("-\t")
}

/// 去掉行尾注释（` #` / `\t#` 之后）。插件 ID 不含 `#`，引号内也不允许，
/// 因此这里不做引号感知——与 `set_plugin_enabled` 的写回口径一致。
fn strip_inline_comment(text: &str) -> &str {
    match text.find(" #").or_else(|| text.find("\t#")) {
        Some(idx) => &text[..idx],
        None => text,
    }
}

/// 解析 `plugins:` 块。返回下一个顶层行的下标。
///
/// 与 `types` 块不同：这里的任何语法错误都**不冒泡**——只记警告并清空
/// `plugins.enabled`（插件侧 fail-closed），`types` 与 `malformed` 不受影响。
/// `enabled` 同时接受内联 flow 列表与两种 block 序列（缩进 / 与键同缩进）。
fn parse_plugins_block(
    rows: &[Row],
    start: usize,
    parent_indent: usize,
    reg: &mut Registry,
) -> usize {
    let mut i = start;
    let mut error: Option<String> = None;
    let mut enabled: Vec<String> = Vec::new();
    while i < rows.len() {
        let (ln, indent, text) = &rows[i];
        if *indent <= parent_indent {
            break;
        }
        if is_sequence_item(text) {
            error.get_or_insert(format!("`plugins` 第 {ln} 行的序列项没有所属键"));
            i += 1;
            continue;
        }
        let (key, inline) = match split_entry(text, *ln) {
            Ok(v) => v,
            Err(e) => {
                error.get_or_insert(e);
                i += 1;
                continue;
            }
        };
        let child_indent = *indent;
        // 该键的子块：更深缩进的行，或与键同缩进的序列项（YAML 允许两种写法）。
        let mut items: Vec<String> = Vec::new();
        let mut k = i + 1;
        while k < rows.len() {
            let (item_ln, ind, t) = &rows[k];
            let seq = is_sequence_item(t);
            if *ind > child_indent || (*ind == child_indent && seq) {
                if seq {
                    let raw = strip_inline_comment(t.trim_start_matches('-').trim());
                    match parse_scalar(raw) {
                        Ok(PropertyValue::Text(s)) => items.push(s),
                        Ok(PropertyValue::Number(n)) => items.push(n.to_string()),
                        Ok(PropertyValue::Bool(b)) => items.push(b.to_string()),
                        Ok(_) => {
                            error.get_or_insert(format!(
                                "`plugins` 第 {item_ln} 行的序列项超出子集"
                            ));
                        }
                        Err(e) => {
                            error.get_or_insert(format!("`plugins` 第 {item_ln} 行：{e}"));
                        }
                    }
                }
                k += 1;
            } else {
                break;
            }
        }
        if key == "enabled" {
            let inline = strip_inline_comment(&inline);
            if !inline.is_empty() {
                match parse_flow_list(inline) {
                    Ok(v) => enabled = v,
                    Err(FlowErr::Malformed(e)) => {
                        error.get_or_insert(format!("`plugins.enabled`：{e}"));
                    }
                    Err(FlowErr::Unsupported) => {
                        error.get_or_insert("`plugins.enabled` 超出子集".to_string());
                    }
                }
            } else {
                enabled = items;
            }
        } else {
            reg.raw_keys.push(format!("plugins.{key}"));
        }
        i = k;
    }
    if let Some(e) = error {
        reg.warnings.push(e);
        reg.plugins_enabled.clear();
    } else {
        reg.plugins_enabled = normalize_enabled(enabled, reg);
    }
    i
}

/// 去重（保序）并对不像插件 ID 的条目告警（含被字符串化的数字 / 布尔）。
fn normalize_enabled(items: Vec<String>, reg: &mut Registry) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in items {
        if !crate::commands::is_valid_command_id(&id) {
            reg.warnings.push(format!(
                "`plugins.enabled` 的 `{id}` 不是合法插件 ID（不会匹配任何插件）"
            ));
        }
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// flow 映射：`{ type: select, label: 状态, options: [a, b] }`
fn parse_flow_prop_def(text: &str) -> Result<PropDef, String> {
    let inner = text
        .trim()
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or("flow 映射未闭合")?;
    let mut type_: Option<String> = None;
    let mut label: Option<String> = None;
    let mut options: Option<Vec<String>> = None;
    for part in split_flow_parts(inner)? {
        let Some(colon) = part.find(':') else {
            return Err("flow 映射项缺少 `:`".into());
        };
        let k = part[..colon].trim();
        let v = part[colon + 1..].trim();
        match k {
            "type" => type_ = Some(unquote(v)),
            "label" => label = Some(unquote(v)),
            "options" => {
                options = Some(parse_flow_list(v).map_err(|e| match e {
                    FlowErr::Malformed(m) => m,
                    FlowErr::Unsupported => "options 超出子集".to_string(),
                })?);
            }
            _ => {} // 未知键保留
        }
    }
    let type_ = type_.ok_or("flow 映射缺少 `type`")?;
    Ok(PropDef {
        type_,
        label,
        options,
    })
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
    {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

// ---------------------------------------------------------------------------
// 读取侧归一化（properties_get）：注册表解析类型 + 值校验
// ---------------------------------------------------------------------------

/// 解析后的属性行（IPC `properties[i]`）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PropertyRecord {
    pub key: String,
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub type_: String,
    #[ts(type = "string | number | boolean | Array<string> | null")]
    pub value: PropertyValue,
}

/// `properties_get` 返回形状（commands 冻结）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PropertiesSnapshot {
    pub doc: String,
    /// 笔记 `type` 属性值（可为 null）
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub type_: Option<String>,
    pub properties: Vec<PropertyRecord>,
    pub warnings: Vec<String>,
}

/// 解析属性的声明类型（`type` 键固定 text；其余按注册表）。
pub fn resolve_type(registry: &Registry, note_type: Option<&str>, key: &str) -> String {
    if key == "type" {
        return "text".to_string();
    }
    match registry.prop_def(note_type, key) {
        Some(def) => def.type_.clone(),
        None => "unknown".to_string(),
    }
}

/// 值与声明类型是否相符（null 视为无值，不告警）。
pub fn value_matches_type(type_: &str, value: &PropertyValue) -> bool {
    match value {
        PropertyValue::Null => true,
        PropertyValue::Text(_) => {
            matches!(type_, "text" | "date" | "select" | "note_ref" | "unknown")
        }
        PropertyValue::Number(_) => type_ == "number",
        PropertyValue::Bool(_) => type_ == "checkbox",
        PropertyValue::List(_) => matches!(type_, "multi_select" | "note_refs" | "unknown"),
    }
}

/// 单条属性的读取警告（mismatch / options）。
pub fn value_warnings(
    registry: &Registry,
    note_type: Option<&str>,
    key: &str,
    type_: &str,
    value: &PropertyValue,
) -> Vec<String> {
    let mut out = Vec::new();
    if !value_matches_type(type_, value) {
        out.push("值与声明类型不符".to_string());
    }
    if type_ == "select"
        && !matches!(value, PropertyValue::Null)
        && let Some(def) = registry.prop_def(note_type, key)
        && let Some(options) = &def.options
    {
        let text = match value {
            PropertyValue::Text(s) => s.clone(),
            other => other.json().to_string().trim_matches('"').to_string(),
        };
        if !options.iter().any(|o| o == &text) {
            out.push("值不在 options 内".to_string());
        }
    }
    out
}

/// 从属性行（key, value, unsupported）+ 注册表构建读取快照。
/// 读取时按当前注册表重解析类型并校验值（spec §2.5「读取时按新注册表重新校验」）。
pub fn snapshot_from_rows(
    doc: &str,
    rows: &[(String, PropertyValue, bool)],
    registry: &Registry,
) -> PropertiesSnapshot {
    let note_type = rows
        .iter()
        .find(|(k, _, _)| k == "type")
        .and_then(|(_, v, _)| match v {
            PropertyValue::Text(s) => Some(s.clone()),
            _ => None,
        });
    let mut warnings = Vec::new();
    if let Some(t) = &note_type
        && !registry.is_empty()
        && !registry.types.contains_key(t)
    {
        warnings.push(format!("笔记类型 `{t}` 不在注册表，属性只读"));
    }
    let mut properties = Vec::new();
    for (key, value, unsupported) in rows {
        let type_ = resolve_type(registry, note_type.as_deref(), key);
        if *unsupported {
            warnings.push(format!(
                "键 `{key}` 含不支持结构（锚点/别名/多行块/自定义 tag），只读"
            ));
            properties.push(PropertyRecord {
                key: key.clone(),
                type_,
                value: PropertyValue::Null,
            });
        } else {
            for w in value_warnings(registry, note_type.as_deref(), key, &type_, value) {
                warnings.push(format!("键 `{key}`：{w}"));
            }
            properties.push(PropertyRecord {
                key: key.clone(),
                type_,
                value: value.clone(),
            });
        }
    }
    PropertiesSnapshot {
        doc: doc.to_string(),
        type_: note_type,
        properties,
        warnings,
    }
}

// ---------------------------------------------------------------------------
// 写回（M1b S2）：canonical 序列化 + 单键 span 写回器
// ---------------------------------------------------------------------------

/// YAML 双引号字符串转义。
fn escape_double(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// 裸标量是否会改变读回语义（数字/布尔/null/date 样、`#`、前导空白、`: ` 等）。
pub fn needs_yaml_quotes(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.starts_with(' ') || s.starts_with('\t') || s.ends_with(' ') || s.ends_with('\t') {
        return true;
    }
    if s.contains("#") || s.contains(": ") || s.contains("\n") || s.contains("\r") {
        return true;
    }
    if s.starts_with(['&', '*', '!', '|', '>', '{', '[', '\'', '"']) {
        return true;
    }
    matches!(
        s,
        "null" | "~" | "true" | "false" | "True" | "False" | "TRUE" | "FALSE"
    ) || s.parse::<serde_json::Number>().is_ok()
        || is_date_like(s)
}

/// `YYYY-MM-DD` 形态（spec §2.5 date）。
pub fn is_date_like(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[..4].iter().all(|b| b.is_ascii_digit())
        && bytes[5..7].iter().all(|b| b.is_ascii_digit())
        && bytes[8..].iter().all(|b| b.is_ascii_digit())
}

/// 字符串的 canonical YAML 形态（裸或双引号）。
pub fn canonical_scalar_string(s: &str) -> String {
    if needs_yaml_quotes(s) {
        escape_double(s)
    } else {
        s.to_string()
    }
}

/// note_ref 路径：vault 内安全 + NFC 归一（spec §2.5 / §2.9）。
/// 路径不安全按“非法值”报 `INVALID_PROPERTY`（commands 冻结）。
pub fn validate_note_ref(path: &str) -> Result<String, CoreError> {
    crate::path::validate_link_rel(path).map_err(|_| CoreError::InvalidProperty)?;
    Ok(crate::path::normalize_nfc(path))
}

/// 校验值并生成 canonical 写回文本（commands 冻结的类型规则）。
/// 返回 `(canonical YAML 文本, 归一化 echo 值)`——note_ref 路径按 NFC 归一。
///
/// `value` 为 null 的删除语义不经此处（走 `apply_property(.., None)`）。
pub fn canonical_for_write(
    registry: &Registry,
    note_type: Option<&str>,
    key: &str,
    value: &PropertyValue,
) -> Result<(String, PropertyValue), CoreError> {
    if matches!(value, PropertyValue::Null) {
        return Err(CoreError::InvalidParams);
    }
    if key == "type" {
        // type 引导：值必须是注册表类型；注册表为空时 type 亦不可写
        let PropertyValue::Text(name) = value else {
            return Err(CoreError::InvalidProperty);
        };
        if registry.is_empty() || !registry.types.contains_key(name) {
            return Err(CoreError::InvalidProperty);
        }
        return Ok((canonical_scalar_string(name), value.clone()));
    }
    let Some(def) = registry.prop_def(note_type, key) else {
        // 未知属性 / 未知类型的类型化写入
        return Err(CoreError::InvalidProperty);
    };
    let type_ = def.type_.as_str();
    match type_ {
        "text" => {
            let PropertyValue::Text(s) = value else {
                return Err(CoreError::InvalidProperty);
            };
            if s.contains('\n') || s.contains('\r') {
                return Err(CoreError::InvalidProperty);
            }
            Ok((canonical_scalar_string(s), value.clone()))
        }
        "number" => {
            let PropertyValue::Number(n) = value else {
                return Err(CoreError::InvalidProperty);
            };
            Ok((n.to_string(), value.clone()))
        }
        "checkbox" => {
            let PropertyValue::Bool(b) = value else {
                return Err(CoreError::InvalidProperty);
            };
            Ok((b.to_string(), value.clone()))
        }
        "date" => {
            let PropertyValue::Text(s) = value else {
                return Err(CoreError::InvalidProperty);
            };
            if !is_date_like(s) {
                return Err(CoreError::InvalidProperty);
            }
            Ok((s.clone(), value.clone()))
        }
        "select" => {
            let PropertyValue::Text(s) = value else {
                return Err(CoreError::InvalidProperty);
            };
            if let Some(options) = &def.options
                && !options.iter().any(|o| o == s)
            {
                return Err(CoreError::InvalidProperty);
            }
            Ok((canonical_scalar_string(s), value.clone()))
        }
        "multi_select" => {
            let PropertyValue::List(items) = value else {
                return Err(CoreError::InvalidProperty);
            };
            Ok((canonical_flow_list(items), value.clone()))
        }
        "note_ref" => {
            let PropertyValue::Text(s) = value else {
                return Err(CoreError::InvalidProperty);
            };
            let norm = validate_note_ref(s)?;
            Ok((canonical_scalar_string(&norm), PropertyValue::Text(norm)))
        }
        "note_refs" => {
            let PropertyValue::List(items) = value else {
                return Err(CoreError::InvalidProperty);
            };
            let mut norm = Vec::with_capacity(items.len());
            for item in items {
                norm.push(validate_note_ref(item)?);
            }
            Ok((canonical_flow_list(&norm), PropertyValue::List(norm)))
        }
        _ => Err(CoreError::InvalidProperty),
    }
}

/// flow 列表 canonical 形态：`[a, b]`（元素按字符串引号规则）。
pub fn canonical_flow_list(items: &[String]) -> String {
    if items.is_empty() {
        return "[]".to_string();
    }
    let inner: Vec<String> = items.iter().map(|s| canonical_scalar_string(s)).collect();
    format!("[{}]", inner.join(", "))
}

/// 单键写回（S1 span 的消费者）：`Some(canonical)` 设置/插入，`None` 删除。
///
/// 输入为 LF 归一文本（`read_doc` 同口径）；CRLF 由 `write_doc` 写回时恢复。
/// 只改目标键的值区/独占行，其余字节原样保留；无 frontmatter 且需插入时在文首建块。
pub fn apply_property(
    source: &str,
    parsed: &crate::parser::ParsedDoc,
    key: &str,
    new_value: Option<&str>,
) -> Result<String, CoreError> {
    if parsed.frontmatter_error.is_some() {
        return Err(CoreError::InvalidFrontmatter);
    }
    if parsed.body_offset == 0 {
        // 无 frontmatter：建块插入；删除无 frontmatter 等价于键不存在（no-op）
        return Ok(match new_value {
            Some(canonical) => format!("---\n{key}: {canonical}\n---\n{source}"),
            None => source.to_string(),
        });
    }
    let fm = parse(source, parsed.body_offset);
    if fm.error.is_some() {
        return Err(CoreError::InvalidFrontmatter);
    }
    let Some(entry) = fm.entries.iter().find(|e| e.key == key) else {
        // 键不存在：插入到闭合 `---` / `...` 前（新键排末尾）；删除为 no-op
        return Ok(match new_value {
            Some(canonical) => {
                let closer_start = closer_line_start(source, parsed.body_offset);
                format!(
                    "{}{key}: {canonical}\n{}",
                    &source[..closer_start],
                    &source[closer_start..]
                )
            }
            None => source.to_string(),
        });
    };
    if entry.unsupported {
        return Err(CoreError::InvalidFrontmatter);
    }
    match new_value {
        Some(canonical) => {
            // 只替换值区（含键后空白/续行）；行尾注释与值后留白保留
            Ok(format!(
                "{} {}{}",
                &source[..entry.value_span.0]
                    .trim_end_matches(' ')
                    .trim_end_matches('\t'),
                canonical,
                &source[entry.value_span.1..]
            ))
        }
        None => {
            // 删除该键的独占行（含行尾注释/续行）与行尾换行
            let start = entry.entry_span.0;
            let mut end = entry.entry_span.1;
            // 扩到行尾（含行尾注释）
            end = source[end..]
                .find('\n')
                .map(|i| end + i + 1)
                .unwrap_or(source.len());
            // 续行（块值）已在 entry_span.1 覆盖到最后内容字节，再吃掉其后同条目行
            // entry_span.1 是最后值字节；上面已把该行吃完。若条目带续行，
            // entry_span.1 已是最后续行的内容末 → 上面扩展只吃最后一行的换行，
            // 但 key 行到续行之间的行要一并删除：用行首定位 start 即可整段删除。
            Ok(format!("{}{}", &source[..start], &source[end..]))
        }
    }
}

/// 命令边界严格反序列化（commands 冻结：`string|number|boolean|string[]|null`）。
pub fn property_value_from_json(v: &serde_json::Value) -> Result<PropertyValue, CoreError> {
    Ok(match v {
        serde_json::Value::Null => PropertyValue::Null,
        serde_json::Value::Bool(b) => PropertyValue::Bool(*b),
        serde_json::Value::Number(n) => PropertyValue::Number(n.clone()),
        serde_json::Value::String(s) => PropertyValue::Text(s.clone()),
        serde_json::Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match item.as_str() {
                    Some(s) => out.push(s.to_string()),
                    None => return Err(CoreError::InvalidParams),
                }
            }
            PropertyValue::List(out)
        }
        _ => return Err(CoreError::InvalidParams),
    })
}

/// 属性键合法性（写回序列化安全：不得含 `:`/`#`/换行、不得有边缘空白）。
pub fn validate_property_key(key: &str) -> Result<(), CoreError> {
    if key.is_empty()
        || key.trim() != key
        || key.contains(':')
        || key.contains('#')
        || key.contains('\n')
        || key.contains('\r')
    {
        return Err(CoreError::InvalidParams);
    }
    Ok(())
}

/// 闭合定界行（`---` / `...`）的行首偏移。
fn closer_line_start(source: &str, body_offset: usize) -> usize {
    let region = &source[..body_offset];
    let mut pos = 0usize;
    let mut last_start = 0usize;
    for line in region.split_inclusive('\n') {
        last_start = pos;
        pos += line.len();
    }
    last_start
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// ts-rs 导出属性/注册表类型到前端绑定目录。
    #[test]
    fn export_ts_bindings() {
        use ts_rs::TS as _;
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        PropertyValue::export_all_to(&dir).unwrap();
        PropertyRecord::export_all_to(&dir).unwrap();
        PropertiesSnapshot::export_all_to(&dir).unwrap();
        PropDef::export_all_to(&dir).unwrap();
        TypeDef::export_all_to(&dir).unwrap();
        TypesSnapshot::export_all_to(&dir).unwrap();
    }

    // ---------- S2 写回 ----------

    fn mini_registry() -> Registry {
        parse_registry(
            "types:\n  source:\n    properties:\n      title: text\n      year: number\n      read: checkbox\n      published: date\n      status: { type: select, options: [待读, 在读, 已读] }\n      tags: multi_select\n      advisor: note_ref\n      authors: note_refs\n",
        )
    }

    /// canonical 写回形态对拍（tests/corpus/m1b-properties.json 写方向）。
    #[test]
    fn canonical_write_matches_golden() {
        let text = std::fs::read_to_string(corpus_path().join("m1b-properties.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        for case in v["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let declared = case["declared"].as_str().unwrap_or("text");
            let key = case.get("key").and_then(|k| k.as_str()).unwrap_or("title");
            let options: Option<Vec<String>> = case["options"]
                .as_array()
                .map(|a| a.iter().map(|s| s.as_str().unwrap().to_string()).collect());
            // 用与 golden declared 匹配的属性名分派
            let (reg, key) = match declared {
                "number" => (number_registry(), "year"),
                "checkbox" => (mini_registry(), "read"),
                "date" => (mini_registry(), "published"),
                "select" => (select_registry(options.as_deref()), "status"),
                "multi_select" => (mini_registry(), "tags"),
                "note_ref" => (mini_registry(), "advisor"),
                "note_refs" => (mini_registry(), "authors"),
                _ if key == "type" => (mini_registry(), "type"),
                _ => (text_registry(), "title"),
            };
            let value = PropertyValue::from_json(&case["value"]);
            let write = case.get("write").and_then(|w| w.as_str());
            let note_type = Some("source");
            match write {
                Some("delete-key") => continue,
                Some("reject") => {
                    assert!(
                        canonical_for_write(&reg, note_type, key, &value).is_err(),
                        "{name} 应拒绝"
                    );
                }
                _ => {
                    let want = case["canonical"].as_str().unwrap();
                    let (got, _echo) = canonical_for_write(&reg, note_type, key, &value).unwrap();
                    assert_eq!(got, want, "{name} canonical 不符");
                }
            }
        }
    }

    fn text_registry() -> Registry {
        parse_registry("types:\n  source:\n    properties:\n      title: text\n")
    }
    fn number_registry() -> Registry {
        parse_registry("types:\n  source:\n    properties:\n      year: number\n")
    }
    fn select_registry(options: Option<&[String]>) -> Registry {
        let opts = options
            .map(|o| {
                let inner: Vec<String> = o.iter().map(|s| format!("\"{s}\"")).collect();
                format!("[{}]", inner.join(", "))
            })
            .unwrap_or_else(|| "[待读, 在读, 已读]".into());
        parse_registry(&format!(
            "types:\n  source:\n    properties:\n      status: {{ type: select, options: {opts} }}\n"
        ))
    }

    #[test]
    fn apply_property_replaces_span_only() {
        let src = "---\ntype: source        # c\nrating: 5\n---\n正文\n";
        let out = apply_property(src, &crate::parser::parse_doc(src), "rating", Some("4")).unwrap();
        assert_eq!(out, "---\ntype: source        # c\nrating: 4\n---\n正文\n");
        // 值替换不动行尾注释
        let out =
            apply_property(src, &crate::parser::parse_doc(src), "type", Some("diary")).unwrap();
        assert_eq!(out, "---\ntype: diary        # c\nrating: 5\n---\n正文\n");
    }

    #[test]
    fn apply_property_insert_before_both_closers() {
        let src = "---\nk: v\n---\n正文\n";
        let out = apply_property(src, &crate::parser::parse_doc(src), "note", Some("x")).unwrap();
        assert_eq!(out, "---\nk: v\nnote: x\n---\n正文\n");
        let src = "---\nk: v\n...\n正文\n";
        let out = apply_property(src, &crate::parser::parse_doc(src), "note", Some("x")).unwrap();
        assert_eq!(out, "---\nk: v\nnote: x\n...\n正文\n");
    }

    #[test]
    fn apply_property_deletes_line_including_comment() {
        let src = "---\na: 1\nb: 2   # 删我\nc: 3\n---\n";
        let out = apply_property(src, &crate::parser::parse_doc(src), "b", None).unwrap();
        assert_eq!(out, "---\na: 1\nc: 3\n---\n");
        // 删除缺失键为 no-op
        assert_eq!(
            apply_property(src, &crate::parser::parse_doc(src), "zz", None).unwrap(),
            src
        );
    }

    #[test]
    fn apply_property_deletes_block_value_lines() {
        let src = "---\ntags:\n  - a\n  - b\nk: v\n---\n";
        let out = apply_property(src, &crate::parser::parse_doc(src), "tags", None).unwrap();
        assert_eq!(out, "---\nk: v\n---\n");
    }

    #[test]
    fn apply_property_block_value_replace_is_inline() {
        let src = "---\ntags:\n  - a\n  - b\nk: v\n---\n";
        let out =
            apply_property(src, &crate::parser::parse_doc(src), "tags", Some("[a, b]")).unwrap();
        assert_eq!(out, "---\ntags: [a, b]\nk: v\n---\n");
    }

    #[test]
    fn apply_property_creates_frontmatter_block() {
        let src = "正文。\n";
        let out =
            apply_property(src, &crate::parser::parse_doc(src), "type", Some("source")).unwrap();
        assert_eq!(out, "---\ntype: source\n---\n正文。\n");
    }

    #[test]
    fn apply_property_rejects_unsupported_and_broken() {
        let src = "---\ntitle: &t x\n---\n";
        assert_eq!(
            apply_property(src, &crate::parser::parse_doc(src), "title", Some("y"))
                .unwrap_err()
                .code(),
            "INVALID_FRONTMATTER"
        );
        let src = "---\nk: [a\n---\n";
        assert_eq!(
            apply_property(src, &crate::parser::parse_doc(src), "k", Some("y"))
                .unwrap_err()
                .code(),
            "INVALID_FRONTMATTER"
        );
        let src = "---\nk: v\n"; // 未闭合
        assert_eq!(
            apply_property(src, &crate::parser::parse_doc(src), "k", Some("y"))
                .unwrap_err()
                .code(),
            "INVALID_FRONTMATTER"
        );
    }

    #[test]
    fn type_bootstrap_and_strict_params() {
        let reg = mini_registry();
        // type 引导：注册表类型名 OK
        let (got, _) = canonical_for_write(
            &reg,
            Some("source"),
            "type",
            &PropertyValue::Text("source".into()),
        )
        .unwrap();
        assert_eq!(got, "source");
        // 非注册表类型名拒绝
        assert_eq!(
            canonical_for_write(&reg, None, "type", &PropertyValue::Text("diary".into()))
                .unwrap_err()
                .code(),
            "INVALID_PROPERTY"
        );
        // 空注册表 type 拒绝
        let empty = Registry::default();
        assert_eq!(
            canonical_for_write(&empty, None, "type", &PropertyValue::Text("source".into()))
                .unwrap_err()
                .code(),
            "INVALID_PROPERTY"
        );
        // 未声明属性拒绝
        assert_eq!(
            canonical_for_write(
                &reg,
                Some("source"),
                "mine",
                &PropertyValue::Text("x".into())
            )
            .unwrap_err()
            .code(),
            "INVALID_PROPERTY"
        );
        // text 换行拒绝
        assert_eq!(
            canonical_for_write(
                &reg,
                Some("source"),
                "title",
                &PropertyValue::Text("a\nb".into())
            )
            .unwrap_err()
            .code(),
            "INVALID_PROPERTY"
        );
        // 键合法性
        assert_eq!(
            validate_property_key("a:b").unwrap_err().code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            validate_property_key(" ").unwrap_err().code(),
            "INVALID_PARAMS"
        );
        // 严格反序列化：对象/数组内非字符串拒绝
        assert_eq!(
            property_value_from_json(&serde_json::json!({"a": 1}))
                .unwrap_err()
                .code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            property_value_from_json(&serde_json::json!([1, 2]))
                .unwrap_err()
                .code(),
            "INVALID_PARAMS"
        );
    }

    /// IPC JSON 字段名契约：`type`（不是 `type_`）、`dialect: number|null`、
    /// `label`/`options` 缺省缺席（commands 冻结）。
    #[test]
    fn ipc_json_field_names_match_freeze() {
        let snap = PropertiesSnapshot {
            doc: "a.md".into(),
            type_: None,
            properties: vec![PropertyRecord {
                key: "k".into(),
                type_: "text".into(),
                value: PropertyValue::Null,
            }],
            warnings: vec![],
        };
        let v = serde_json::to_value(&snap).unwrap();
        assert!(v.get("type").is_some(), "{v}");
        assert!(v.get("type_").is_none(), "{v}");
        assert_eq!(v["type"], serde_json::Value::Null);
        assert_eq!(v["properties"][0]["type"], "text");

        let mut props = BTreeMap::new();
        props.insert(
            "authors".to_string(),
            PropDef {
                type_: "text".into(),
                label: None,
                options: None,
            },
        );
        let t = TypeDef {
            properties: props,
            property_order: vec!["authors".into()],
        };
        let v = serde_json::to_value(&t).unwrap();
        let def = &v["properties"]["authors"];
        assert_eq!(def["type"], "text");
        assert!(def.get("label").is_none(), "{def}");
        assert!(def.get("options").is_none(), "{def}");

        let ts = TypesSnapshot {
            dialect: None,
            types: BTreeMap::new(),
            warnings: vec![],
        };
        let v = serde_json::to_value(&ts).unwrap();
        assert_eq!(v["dialect"], serde_json::Value::Null);
    }

    fn corpus_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus")
    }

    /// 共享归一化契约（tests/corpus/m1b-properties.json）：读取方向对拍。
    #[test]
    fn normalization_contract_matches_golden() {
        let text = std::fs::read_to_string(corpus_path().join("m1b-properties.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let cases = v["cases"].as_array().unwrap();
        assert!(!cases.is_empty());
        for case in cases {
            let name = case["name"].as_str().unwrap();
            let write = case.get("write").and_then(|w| w.as_str());
            if write == Some("reject") || write == Some("delete-key") {
                continue; // 写回方向归 S2
            }
            let value_text = case["value_text"].as_str().unwrap();
            let want = case["value"].clone();
            let got = if value_text.trim_start().starts_with('[') {
                PropertyValue::List(parse_flow_list(value_text.trim()).unwrap())
            } else {
                parse_scalar(value_text).unwrap()
            };
            assert_eq!(
                got.json(),
                want,
                "{name}：value_text {value_text:?} 归一化不符"
            );
        }
    }

    /// 写回 reject 方向的值读取一致性（换行文本仍是 Text，S2 再拒）。
    #[test]
    fn reject_cases_parse_to_raw_text() {
        let text = std::fs::read_to_string(corpus_path().join("m1b-properties.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        for case in v["cases"].as_array().unwrap() {
            if case.get("write").and_then(|w| w.as_str()) != Some("reject") {
                continue;
            }
            let name = case["name"].as_str().unwrap();
            // 拒绝的是写入；读取侧对非法形态保持可展示原值
            if let Some(val) = case["value"].as_str() {
                let parsed = parse_scalar(val);
                assert!(parsed.is_ok() || name.contains("newline"), "{name}");
            }
        }
    }

    fn fm(source: &str) -> Frontmatter {
        let parsed = crate::parser::parse_doc(source);
        assert!(parsed.frontmatter_error.is_none(), "语料定界应正常");
        parse(source, parsed.body_offset)
    }

    #[test]
    fn inline_spans_and_comment_preserved() {
        let src = "---\ntype: source        # c\nrating: 5\n---\n正文\n";
        let f = fm(src);
        assert!(f.error.is_none(), "{:?}", f.error);
        let t = &f.entries[0];
        assert_eq!(t.key, "type");
        assert_eq!(t.value_text, "source");
        assert_eq!(t.value, PropertyValue::Text("source".into()));
        // value_span = 冒号后到值末（含前导空格），注释与留白在外
        let vs = &src[t.value_span.0..t.value_span.1];
        assert_eq!(vs, " source");
        // entry_span 同样止于值末
        assert_eq!(&src[t.entry_span.0..t.entry_span.1], "type: source");
    }

    #[test]
    fn null_value_span_is_empty_after_colon() {
        let src = "---\nnote:\nempty_str: \"\"\n---\n";
        let f = fm(src);
        assert_eq!(f.entries[0].value, PropertyValue::Null);
        assert_eq!(f.entries[0].value_span.0, f.entries[0].value_span.1);
        assert_eq!(f.entries[1].value, PropertyValue::Text(String::new()));
    }

    #[test]
    fn unsupported_structures_preserve_raw() {
        let src = "---\ntitle: &t x\nsub: *t\ntags: |\n  a\n  b\nn: !!t 1\n---\n";
        let f = fm(src);
        assert!(f.error.is_none(), "{:?}", f.error);
        for e in &f.entries {
            assert!(e.unsupported, "{} 应 unsupported", e.key);
            assert_eq!(e.value, PropertyValue::Null);
        }
        assert_eq!(f.entries[0].value_text, "&t x");
        assert_eq!(f.entries[2].value_text, "|\n  a\n  b");
    }

    /// 行尾注释不得进 value_text/span（与 supported 路径同口径）。
    #[test]
    fn unsupported_entry_excludes_trailing_comment() {
        let src = "---\ntitle: &t x   # 保留我\nk: v\n---\n";
        let f = fm(src);
        assert!(f.error.is_none(), "{:?}", f.error);
        assert_eq!(f.entries[0].value_text, "&t x");
        assert_eq!(
            &src[f.entries[0].entry_span.0..f.entries[0].entry_span.1],
            "title: &t x"
        );
        assert_eq!(
            &src[f.entries[0].value_span.0..f.entries[0].value_span.1],
            " &t x"
        );
    }

    #[test]
    fn block_list_supported_and_nested_unsupported() {
        let src = "---\ntags:\n  - a\n  - b\nbad:\n  x: 1\n---\n";
        let f = fm(src);
        assert!(f.error.is_none(), "{:?}", f.error);
        assert_eq!(
            f.entries[0].value,
            PropertyValue::List(vec!["a".into(), "b".into()])
        );
        assert!(!f.entries[0].unsupported);
        assert!(f.entries[1].unsupported, "嵌套 mapping 应 unsupported");
    }

    #[test]
    fn malformed_yaml_clears_entries() {
        for src in [
            "---\nauthors: [a, b\n---\n",
            "---\nk: v\nk: v2\n---\n",
            "---\nbad line\n---\n",
            "---\nk:v\n---\n",
        ] {
            let f = fm(src);
            assert!(f.error.is_some(), "{src:?} 应报坏 YAML");
            assert!(f.entries.is_empty(), "{src:?} 坏 YAML 应置空属性");
        }
    }

    #[test]
    fn registry_parses_shorthand_and_flow_def() {
        let yaml = "dialect: 1\n\
            types:\n\
            \x20 source:\n\
            \x20   properties:\n\
            \x20     authors: text\n\
            \x20     rating: { type: number, label: 评分 }\n\
            \x20     status: { type: select, options: [待读, 在读] }\n\
            plugins:\n\
            \x20 enabled: []\n\
            unknown_top: keep\n\
            unknown_nested:\n\
            \x20 child: leave me\n\
            \x20 deeper:\n\
            \x20   x: 1\n\
            tail: after\n";
        let reg = parse_registry(yaml);
        assert!(!reg.malformed, "{:?}", reg.warnings);
        assert_eq!(reg.dialect, Some(1));
        let src = reg.types.get("source").unwrap();
        assert_eq!(src.properties["authors"].type_, "text");
        assert_eq!(src.properties["rating"].label.as_deref(), Some("评分"));
        assert_eq!(src.properties["status"].options.as_ref().unwrap().len(), 2);
        assert_eq!(
            src.property_order,
            vec![
                "authors".to_string(),
                "rating".to_string(),
                "status".to_string()
            ]
        );
        assert!(reg.raw_keys.contains(&"unknown_top".to_string()));
        assert!(reg.raw_keys.contains(&"unknown_nested".to_string()));
        assert!(reg.raw_keys.contains(&"tail".to_string()));
        assert_eq!(reg.dialect, Some(1), "未知嵌套键后的核心键仍须解析");
    }

    #[test]
    fn registry_malformed_and_select_without_options() {
        let bad = parse_registry("types:\n  source:\n    properties:\n      title: [未闭合\n");
        assert!(bad.malformed);
        let warn = parse_registry(
            "types:\n  source:\n    properties:\n      s: { type: select }\n      x: weird\n",
        );
        assert!(!warn.malformed);
        assert!(
            warn.warnings.iter().any(|w| w.contains("缺少 options")),
            "{:?}",
            warn.warnings
        );
        assert!(
            warn.warnings
                .iter()
                .any(|w| w.contains("类型 `weird` 非法"))
        );
    }
}

#[cfg(test)]
mod plugins_block_tests {
    use super::parse_registry;

    const TYPES: &str = "dialect: 1\ntypes:\n  source:\n    properties:\n      a: text\n";

    #[test]
    fn enabled_accepts_flow_and_both_block_forms() {
        for (name, yaml, expect) in [
            (
                "flow",
                format!("{TYPES}plugins:\n  enabled: [com.a.x]\n"),
                vec!["com.a.x"],
            ),
            (
                "block-indented",
                format!("{TYPES}plugins:\n  enabled:\n    - com.a.x\n"),
                vec!["com.a.x"],
            ),
            (
                "block-same-indent",
                format!("{TYPES}plugins:\n  enabled:\n  - com.a.x\n  - com.b.y\n"),
                vec!["com.a.x", "com.b.y"],
            ),
            ("empty", format!("{TYPES}plugins:\n  enabled:\n"), vec![]),
        ] {
            let reg = parse_registry(&yaml);
            assert!(!reg.malformed, "{name} 不应 malformed：{:?}", reg.warnings);
            assert_eq!(reg.types.len(), 1, "{name} 不得清空 types");
            assert_eq!(reg.plugins_enabled, expect, "{name}");
        }
    }

    #[test]
    fn trailing_comments_do_not_break_enabled() {
        let reg = parse_registry(&format!("{TYPES}plugins:\n  enabled: [com.a.x] # 备注\n"));
        assert!(!reg.malformed, "{:?}", reg.warnings);
        assert_eq!(reg.plugins_enabled, vec!["com.a.x"]);
        let reg = parse_registry(&format!(
            "{TYPES}plugins:\n  enabled:\n    - com.a.x # 备注\n"
        ));
        assert_eq!(reg.plugins_enabled, vec!["com.a.x"], "{:?}", reg.warnings);
    }

    #[test]
    fn plugins_syntax_error_is_fail_closed_for_plugins_only() {
        let reg = parse_registry(&format!("{TYPES}plugins:\n  - oops\n"));
        assert!(!reg.malformed, "plugins 块错误不得使注册表 malformed");
        assert_eq!(reg.types.len(), 1, "plugins 块错误不得清空 types");
        assert!(reg.plugins_enabled.is_empty(), "插件侧必须 fail-closed");
        assert!(reg.warnings.iter().any(|w| w.contains("plugins")));
    }

    #[test]
    fn enabled_dedupes_and_warns_on_non_id_entries() {
        let reg = parse_registry(&format!(
            "{TYPES}plugins:\n  enabled: [1, true, com.a.x, com.a.x]\n"
        ));
        assert_eq!(reg.plugins_enabled, vec!["1", "true", "com.a.x"]);
        assert!(
            reg.warnings.iter().any(|w| w.contains("`1`")),
            "非字符串项应告警：{:?}",
            reg.warnings
        );
    }

    #[test]
    fn unknown_plugins_key_keeps_enabled() {
        let reg = parse_registry(&format!(
            "{TYPES}plugins:\n  grants:\n    x: 1\n  enabled: [com.a.x]\n"
        ));
        assert!(!reg.malformed);
        assert_eq!(reg.plugins_enabled, vec!["com.a.x"]);
        assert!(reg.raw_keys.iter().any(|k| k == "plugins.grants"));
    }
}

/// 在 `iris.yaml` 文本里增删 `plugins.enabled` 的一个插件 ID。
///
/// **只改该键的值**：注释、顺序、未知键、行尾（LF / CRLF）按原字节保留；
/// 没有 `plugins` 块时在末尾追加最小块。M6-8B 的 `app.pluginSetEnabled` 用它生成新文本，
/// 再经写入闸门落盘。
pub fn set_plugin_enabled(text: &str, plugin_id: &str, enabled: bool) -> String {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let had_trailing_newline = text.ends_with('\n');
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    // (内容不含行尾, 行尾)
    let parsed: Vec<(String, String)> = lines
        .iter()
        .map(|l| {
            let content = l.trim_end_matches(['\r', '\n']).to_string();
            let ending = l[content.len()..].to_string();
            (content, ending)
        })
        .collect();
    let indent_of = |c: &str| c.len() - c.trim_start().len();
    let unquote = |s: &str| s.trim().trim_matches(['"', '\\']).to_string();
    // `plugins:` 行：行尾注释不算值；`plugins: {}`（空映射）也认作块起点。
    let is_plugins_line = |c: &str| {
        let key = strip_inline_comment(c.trim_end()).trim_end();
        key == "plugins:" || key == "plugins: {}"
    };

    let plugins_at = parsed
        .iter()
        .position(|(c, _)| !c.starts_with([' ', '\t']) && is_plugins_line(c));

    let mut out: Vec<String> = parsed.iter().map(|(c, e)| format!("{c}{e}")).collect();

    match plugins_at {
        None => {
            // 末尾追加最小块（保证前一行有换行）。
            if !out.is_empty() && !out.last().map(|l| l.ends_with('\n')).unwrap_or(false) {
                let last = out.len() - 1;
                out[last].push_str(eol);
            }
            out.push(format!("plugins:{eol}"));
            out.push(format!(
                "  enabled: [{}]{eol}",
                if enabled { plugin_id } else { "" }
            ));
        }
        Some(p) => {
            // `plugins: {}` 带不了子行：只把这一行改写成块形态。
            if strip_inline_comment(parsed[p].0.trim_end()).trim_end() == "plugins: {}" {
                out[p] = format!("plugins:{eol}");
            }
            // `plugins:` 在文件末尾且无换行：先补行尾，插入的子行才不会粘在一起。
            if !out[p].ends_with('\n') {
                out[p].push_str(eol);
            }
            // 在 plugins 块内找 enabled: 行（缩进 > 0）。
            let mut enabled_at: Option<usize> = None;
            let mut block_end = parsed.len();
            for (i, (c, _)) in parsed.iter().enumerate().skip(p + 1) {
                if c.trim().is_empty() || c.trim_start().starts_with('#') {
                    continue;
                }
                let indent = indent_of(c);
                if indent == 0 {
                    block_end = i;
                    break;
                }
                if c.trim_start().starts_with("enabled:") && enabled_at.is_none() {
                    enabled_at = Some(i);
                }
            }
            match enabled_at {
                None => {
                    // plugins 块存在但没有 enabled：紧随其后插入一行。
                    let child_indent = parsed
                        .get(p + 1)
                        .map(|(c, _)| {
                            let ind = indent_of(c);
                            if ind > 0 { ind } else { 2 }
                        })
                        .unwrap_or(2);
                    out.insert(
                        p + 1,
                        format!(
                            "{:indent$}enabled: [{}]{}",
                            "",
                            if enabled { plugin_id } else { "" },
                            eol,
                            indent = child_indent
                        ),
                    );
                }
                Some(e) => {
                    let (content, ending) = &parsed[e];
                    let indent = indent_of(content);
                    let rest = content.trim_start();
                    let inline = rest["enabled:".len()..].trim();
                    if !inline.is_empty() {
                        // 内联 flow 列表：只替换方括号内的内容，保留引号写法与行尾注释。
                        let (list_part, tail) = match inline.find(']') {
                            Some(idx) => (&inline[..=idx], &inline[idx + 1..]),
                            None => (inline, ""),
                        };
                        let inner = list_part.trim_start_matches('[').trim_end_matches(']');
                        let mut items: Vec<String> = inner
                            .split(',')
                            .map(|s| strip_inline_comment(s.trim()).trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        items = toggle_item(items, plugin_id, enabled, &unquote);
                        let rendered = format!("[{}]", items.join(", "));
                        out[e] = format!(
                            "{:indent$}enabled: {rendered}{tail}{ending}",
                            "",
                            indent = indent
                        );
                    } else {
                        // block 序列：**最小改动**——启用只在序列末尾追加一行，停用只删匹配项，
                        // 其余行（含行尾注释、引号写法）按原字节保留。
                        let mut item_idx: Vec<usize> = Vec::new();
                        let mut j = e + 1;
                        while j < parsed.len() && j < block_end {
                            let (c, _) = &parsed[j];
                            let ind = indent_of(c);
                            let is_item = c.trim_start().starts_with("- ") || c.trim_start() == "-";
                            if is_item && ind >= indent {
                                item_idx.push(j);
                                j += 1;
                            } else if c.trim().is_empty() {
                                j += 1;
                            } else {
                                break;
                            }
                        }
                        let item_id = |i: usize| {
                            unquote(parsed[i].0.trim_start().trim_start_matches('-').trim())
                        };
                        let present: Vec<usize> = item_idx
                            .iter()
                            .copied()
                            .filter(|&i| item_id(i) == plugin_id)
                            .collect();
                        if enabled && present.is_empty() {
                            let (at, ind) = match item_idx.last() {
                                Some(&last) => (last + 1, indent_of(&parsed[last].0)),
                                None => (e + 1, indent.max(2)),
                            };
                            // 前一行必须有行尾（序列末项在文件末尾且无换行时）。
                            if !out[at - 1].ends_with('\n') {
                                out[at - 1].push_str(eol);
                            }
                            out.insert(at, format!("{:ind$}- {plugin_id}{eol}", "", ind = ind));
                        } else if !enabled {
                            for &i in present.iter().rev() {
                                out.remove(i);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut result = out.concat();
    // 文件原本没有末尾换行：写回后也不添加（只替换目标键的值，其余按原字节保留）。
    if !had_trailing_newline && result.ends_with(eol) {
        result.truncate(result.len() - eol.len());
    }
    result
}

fn toggle_item(
    items: Vec<String>,
    plugin_id: &str,
    enabled: bool,
    unquote: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let present = items.iter().any(|i| unquote(i) == plugin_id);
    if enabled && !present {
        let mut out = items;
        out.push(plugin_id.to_string());
        out
    } else if !enabled && present {
        items
            .into_iter()
            .filter(|i| unquote(i) != plugin_id)
            .collect()
    } else {
        items
    }
}

#[cfg(test)]
mod set_enabled_tests {
    use super::{parse_registry, set_plugin_enabled};

    #[test]
    fn flow_list_add_and_remove_preserve_comment_and_other_lines() {
        let yaml = "# 头部注释\ndialect: 1\ntypes:\n  source:\n    properties:\n      a: text\nplugins:\n  enabled: [com.a.x] # 尾部注释\nunknown: keep\n";
        let added = set_plugin_enabled(yaml, "com.b.y", true);
        assert!(
            added.contains("enabled: [com.a.x, com.b.y] # 尾部注释"),
            "{added}"
        );
        assert!(added.contains("# 头部注释"));
        assert!(added.contains("unknown: keep"));
        assert_eq!(
            parse_registry(&added).plugins_enabled,
            vec!["com.a.x", "com.b.y"]
        );

        let removed = set_plugin_enabled(&added, "com.a.x", false);
        assert_eq!(parse_registry(&removed).plugins_enabled, vec!["com.b.y"]);
        assert!(removed.contains("# 尾部注释"));
    }

    /// `plugins:` 带行尾注释仍是块：不得把整份注册表判成 malformed 并清空 `types`
    /// （`plugins.md` §2 反例）。
    #[test]
    fn trailing_comment_on_the_plugins_line_keeps_the_registry_intact() {
        let yaml = "dialect: 1\ntypes:\n  note:\n    properties:\n      title: text\nplugins: # 插件\n  enabled: [com.a.x]\n";
        let reg = parse_registry(yaml);
        assert!(!reg.malformed, "{:?}", reg.warnings);
        assert_eq!(reg.types.len(), 1, "types 不得被清空");
        assert_eq!(reg.plugins_enabled, vec!["com.a.x"]);
    }

    /// `plugins: # 注释` 必须被认作已有的 plugins 块：不得在文件末尾追加第二个块。
    #[test]
    fn trailing_comment_on_the_plugins_line_is_not_a_missing_block() {
        let yaml = "dialect: 1\nplugins: # 插件\n  enabled: [com.a.x]\nunknown: keep\n";
        let out = set_plugin_enabled(yaml, "com.b.y", true);
        assert_eq!(out.matches("plugins:").count(), 1, "{out}");
        assert_eq!(
            parse_registry(&out).plugins_enabled,
            vec!["com.a.x", "com.b.y"]
        );
        assert!(
            out.contains("# 插件") && out.contains("unknown: keep"),
            "{out}"
        );
    }

    /// 文件末尾无换行：插入/追加的行不得与原行粘连，且写回后仍不添加末尾换行。
    #[test]
    fn missing_final_newline_is_handled_without_gluing_lines() {
        for (yaml, expected) in [
            (
                "dialect: 1\nplugins:\n  enabled:\n    - com.a.x",
                vec!["com.a.x", "com.b.y"],
            ),
            ("dialect: 1\nplugins:", vec!["com.b.y"]),
            ("dialect: 1\nunknown: keep", vec!["com.b.y"]),
        ] {
            let out = set_plugin_enabled(yaml, "com.b.y", true);
            assert_eq!(parse_registry(&out).plugins_enabled, expected, "{out:?}");
            assert!(
                !out.ends_with('\n'),
                "原文件无末尾换行，写回也不添加：{out:?}"
            );
            assert!(
                out.lines().count() > yaml.lines().count(),
                "新行必须独立成行：{out:?}"
            );
        }
    }

    /// `plugins: {}`（空映射）带不了子行：改写成块形态，而不是追加第二个块。
    #[test]
    fn empty_inline_mapping_is_rewritten_as_a_block() {
        let yaml = "dialect: 1\nplugins: {}\nunknown: keep\n";
        let out = set_plugin_enabled(yaml, "com.b.y", true);
        assert_eq!(out.matches("plugins:").count(), 1, "{out}");
        assert_eq!(parse_registry(&out).plugins_enabled, vec!["com.b.y"]);
        assert!(out.contains("unknown: keep"), "{out}");
    }

    /// block 序列的最小改动：未改动的项按原字节保留（行尾注释、引号写法）。
    #[test]
    fn block_items_keep_their_bytes_when_another_item_is_toggled() {
        let yaml = "dialect: 1\nplugins:\n  enabled:\n    - com.a.x # keep me\n    - \"com.c.z\"\n";
        let added = set_plugin_enabled(yaml, "com.b.y", true);
        assert!(added.contains("    - com.a.x # keep me"), "{added}");
        assert!(added.contains("    - \"com.c.z\""), "{added}");
        assert!(added.contains("    - com.b.y"), "{added}");
        assert_eq!(
            parse_registry(&added).plugins_enabled,
            vec!["com.a.x", "com.c.z", "com.b.y"]
        );
        let removed = set_plugin_enabled(&added, "com.c.z", false);
        assert!(removed.contains("    - com.a.x # keep me"), "{removed}");
        assert!(!removed.contains("com.c.z"), "{removed}");
        assert_eq!(
            parse_registry(&removed).plugins_enabled,
            vec!["com.a.x", "com.b.y"]
        );
    }

    #[test]
    fn block_sequence_add_and_remove() {
        let yaml = "dialect: 1\nplugins:\n  enabled:\n    - com.a.x\n";
        let added = set_plugin_enabled(yaml, "com.b.y", true);
        assert_eq!(
            parse_registry(&added).plugins_enabled,
            vec!["com.a.x", "com.b.y"]
        );
        let removed = set_plugin_enabled(&added, "com.a.x", false);
        assert_eq!(parse_registry(&removed).plugins_enabled, vec!["com.b.y"]);
    }

    #[test]
    fn same_indent_block_sequence_is_supported() {
        let yaml = "dialect: 1\nplugins:\n  enabled:\n  - com.a.x\n";
        let added = set_plugin_enabled(yaml, "com.b.y", true);
        assert_eq!(
            parse_registry(&added).plugins_enabled,
            vec!["com.a.x", "com.b.y"]
        );
    }

    #[test]
    fn missing_enabled_and_missing_plugins_block_are_created() {
        let with_block = "dialect: 1\nplugins:\n  grants: {}\n";
        let out = set_plugin_enabled(with_block, "com.a.x", true);
        assert_eq!(parse_registry(&out).plugins_enabled, vec!["com.a.x"]);

        let no_block = "dialect: 1\ntypes:\n  source:\n    properties:\n      a: text\n";
        let out = set_plugin_enabled(no_block, "com.a.x", true);
        assert_eq!(parse_registry(&out).plugins_enabled, vec!["com.a.x"]);
        assert!(out.contains("types:"), "既有内容必须保留：{out}");
    }

    #[test]
    fn crlf_is_preserved() {
        let yaml = "dialect: 1\r\nplugins:\r\n  enabled: [com.a.x]\r\n";
        let out = set_plugin_enabled(yaml, "com.b.y", true);
        assert!(out.contains("\r\n"));
        assert!(
            !out.replace("\r\n", "").contains('\n'),
            "不得混入 LF：{out:?}"
        );
        assert_eq!(
            parse_registry(&out).plugins_enabled,
            vec!["com.a.x", "com.b.y"]
        );
    }

    #[test]
    fn disabling_absent_plugin_is_a_no_op() {
        let yaml = "dialect: 1\nplugins:\n  enabled: [com.a.x]\n";
        assert_eq!(set_plugin_enabled(yaml, "com.z.z", false), yaml);
    }
}
