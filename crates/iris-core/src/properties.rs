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
pub fn parse_doc_frontmatter(source: &str) -> Frontmatter {
    let parsed = crate::parser::parse_doc(source);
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
}

/// 注册表快照（`types_get` 返回形状，commands 冻结）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct TypesSnapshot {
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

/// 解析 `iris.yaml` 文本（缩进感知的严格子集）。
pub fn parse_registry(text: &str) -> Registry {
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
                if !inline.is_empty() {
                    return Err("plugins 应为映射".into());
                }
                i = parse_level_block(&rows, i + 1, *indent, reg, parse_plugin_level)?;
            }
            other => {
                reg.raw_keys.push(other.to_string());
                i += 1;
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

fn parse_plugin_level(
    key: &str,
    inline: &str,
    _grand: &[Row],
    reg: &mut Registry,
) -> Result<(), String> {
    if key == "enabled" {
        if !inline.is_empty() {
            match parse_flow_list(inline) {
                Ok(items) => reg.plugins_enabled = items,
                Err(FlowErr::Malformed(e)) => return Err(format!("`plugins.enabled`：{e}")),
                Err(FlowErr::Unsupported) => return Err("`plugins.enabled` 超出子集".into()),
            }
        }
    } else {
        reg.raw_keys.push(format!("plugins.{key}"));
    }
    Ok(())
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

/// 从解析条目 + 注册表构建读取快照（`properties_get` 与 golden 对拍共用）。
pub fn snapshot_from_entries(
    doc: &str,
    entries: &[PropertyEntry],
    registry: &Registry,
) -> PropertiesSnapshot {
    let items: Vec<(String, PropertyValue, bool)> = entries
        .iter()
        .map(|e| (e.key.clone(), e.value.clone(), e.unsupported))
        .collect();
    snapshot_from_rows(doc, &items, registry)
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
        let t = TypeDef { properties: props };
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
            unknown_top: keep\n";
        let reg = parse_registry(yaml);
        assert!(!reg.malformed, "{:?}", reg.warnings);
        assert_eq!(reg.dialect, Some(1));
        let src = reg.types.get("source").unwrap();
        assert_eq!(src.properties["authors"].type_, "text");
        assert_eq!(src.properties["rating"].label.as_deref(), Some("评分"));
        assert_eq!(src.properties["status"].options.as_ref().unwrap().len(), 2);
        assert!(reg.raw_keys.contains(&"unknown_top".to_string()));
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
