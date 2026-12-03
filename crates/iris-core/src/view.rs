//! 视图解析与查询（M2 S2，spec §2.6）。
//!
//! `type: view` 笔记 = frontmatter（`name/layout/folder`）+ 正文 `iris` 查询块。
//! 本模块只做纯解析/求值：行集与字段值由索引层装配（`index.rs`），
//! 本模块不碰磁盘/SQLite，便于金样对拍与单测。
//!
//! DSL v0.5 分层：S2 最小集 = `where`（`= != > < >= <=` + `and`）、`sort`、
//! `columns`、`limit`、`group`（解析收下，渲染归 S5）；`not`/括号/
//! `contains/starts_with/is_empty/is_not_empty/in` 归 S4，遇到报
//! 「未支持的算子」结构化错误。
//!
//! 求值语义（spec §2.6）：缺失字段取空值；比较区分大小写（UTF-8 字节序）；
//! 类型不符的条目标错而非丢弃（三值逻辑：假→丢弃，未知→保留+`error`）。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 视图布局（frontmatter `layout`，缺省 table）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Table,
    Board,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Gt,
    Lt,
    Ge,
    Le,
}

/// 比较字面量（spec §2.6：字符串/数字/ISO 日期/布尔）。
#[derive(Debug, Clone, PartialEq)]
pub enum Lit {
    Str(String),
    Num(f64),
    Bool(bool),
}

/// S2 谓词：比较与 `and` 链（`or`/`not`/括号归 S4）。
#[derive(Debug, Clone, PartialEq)]
pub enum Pred {
    Cmp { field: String, op: CmpOp, lit: Lit },
    And(Vec<Pred>),
}

/// `iris` 查询块解析结果。
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    pub pred: Option<Pred>,
    /// `(字段, 是否降序)`
    pub sort: Vec<(String, bool)>,
    pub columns: Option<Vec<String>>,
    pub limit: Option<usize>,
    pub group: Option<String>,
}

/// 视图笔记解析结果。
#[derive(Debug, Clone, PartialEq)]
pub struct ViewSpec {
    pub name: Option<String>,
    pub layout: Layout,
    pub folder: Option<String>,
    pub query: Query,
}

/// 行输入：路径 + 字段值（frontmatter 键 + 虚字段，缺失字段不出现）。
#[derive(Debug, Clone, PartialEq)]
pub struct RowIn {
    pub path: String,
    pub fields: BTreeMap<String, serde_json::Value>,
}

/// 行输出：`fields` 含 `columns` ∪ where/sort 涉及字段（缺失以 null 出现）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct RowOut {
    pub path: String,
    /// 值形态 = 属性值形态（commands 冻结）
    #[ts(type = "Record<string, string | number | boolean | Array<string> | null>")]
    pub fields: BTreeMap<String, serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
}

/// `view_query` 返回（commands 冻结形状）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ViewQueryResult {
    pub name: String,
    pub layout: Layout,
    pub group: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<RowOut>,
    pub errors: Vec<String>,
    /// 可降级说明（如未知 layout 回退 table）；非空**不**清行集（spec v0.29）。
    pub warnings: Vec<String>,
    pub truncated: bool,
}

// ---------------------------------------------------------------------------
// 解析
// ---------------------------------------------------------------------------

/// 解析 `iris` 查询块源码（最小集；未知子句/算子报错）。
/// `line_base` 为块内首行的全文 1-based 行号（块内相对传 1），报错行号 = `line_base + 行序`。
pub fn parse_query(iris: &str, line_base: usize) -> Result<Query, String> {
    let mut pred = None;
    let mut sort: Option<Vec<(String, bool)>> = None;
    let mut columns: Option<Vec<String>> = None;
    let mut limit: Option<usize> = None;
    let mut group: Option<String> = None;

    for (i, raw) in iris.lines().enumerate() {
        let line_no = line_base + i;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(colon) = line.find(':') else {
            return Err(format!("第 {line_no} 行不是 `子句: 值` 形态"));
        };
        let clause = line[..colon].trim();
        let value = line[colon + 1..].trim();
        match clause {
            "where" => {
                if pred.is_some() {
                    return Err(format!("第 {line_no} 行：重复的 where 子句"));
                }
                pred = Some(parse_pred(value).map_err(|e| format!("第 {line_no} 行 where：{e}"))?);
            }
            "sort" => {
                if sort.is_some() {
                    return Err(format!("第 {line_no} 行：重复的 sort 子句"));
                }
                sort = Some(parse_sort(value).map_err(|e| format!("第 {line_no} 行 sort：{e}"))?);
            }
            "columns" => {
                if columns.is_some() {
                    return Err(format!("第 {line_no} 行：重复的 columns 子句"));
                }
                columns = Some(
                    parse_columns(value).map_err(|e| format!("第 {line_no} 行 columns：{e}"))?,
                );
            }
            "limit" => {
                if limit.is_some() {
                    return Err(format!("第 {line_no} 行：重复的 limit 子句"));
                }
                let n: usize = value
                    .parse()
                    .map_err(|_| format!("第 {line_no} 行 limit：须为正整数"))?;
                if n == 0 {
                    return Err(format!("第 {line_no} 行 limit：须为正整数"));
                }
                limit = Some(n);
            }
            "group" => {
                if group.is_some() {
                    return Err(format!("第 {line_no} 行：重复的 group 子句"));
                }
                let f = parse_field(value).map_err(|e| format!("第 {line_no} 行 group：{e}"))?;
                group = Some(f);
            }
            other => return Err(format!("第 {line_no} 行：未支持的子句 `{other}`")),
        }
    }
    Ok(Query {
        pred,
        sort: sort.unwrap_or_default(),
        columns,
        limit,
        group,
    })
}

/// where 谓词：`term (and term)*`（S2 最小集）。
fn parse_pred(src: &str) -> Result<Pred, String> {
    for name in ["or", "not"] {
        if find_keyword_outside_quotes(src, name).is_some() {
            return Err(format!("逻辑算子 `{name}` 归 M2 S4，S2 最小集仅支持 `and`"));
        }
    }
    if find_outside_quotes(src, "(").is_some() || find_outside_quotes(src, ")").is_some() {
        return Err("括号归 M2 S4，S2 最小集仅支持 `and` 链".into());
    }
    let mut terms = Vec::new();
    for part in split_and(src)? {
        terms.push(parse_term(&part)?);
    }
    if terms.is_empty() {
        return Err("空谓词".into());
    }
    if terms.len() == 1 {
        Ok(terms.pop().unwrap())
    } else {
        Ok(Pred::And(terms))
    }
}

/// 是否标识符字符（Unicode 字母/数字/`_`/`.`，与 `parse_field` 同宽）。
fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

/// 在引号外按**词边界**查找 ASCII 关键字（`or`/`not`/`and` 等）。
/// 词边界 = 字符串首尾，或两侧均非标识符字符——句首 `not x = 1` 也能命中。
fn find_keyword_outside_quotes(hay: &str, kw: &str) -> Option<usize> {
    let mut in_quote = false;
    let mut escaped = false;
    let bytes = hay.as_bytes();
    for (i, c) in hay.char_indices() {
        if in_quote && escaped {
            escaped = false;
            continue;
        }
        if in_quote && c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote || !hay[i..].starts_with(kw) {
            continue;
        }
        let before_ok = i == 0 || !hay[..i].chars().next_back().is_some_and(is_ident_char);
        let after = i + kw.len();
        let after_ok =
            after >= hay.len() || !hay[after..].chars().next().is_some_and(is_ident_char);
        let _ = bytes;
        if before_ok && after_ok {
            return Some(i);
        }
    }
    None
}

/// 按 ` and ` 切分（S2 无括号/`or`，引号内不切）。
fn split_and(src: &str) -> Result<Vec<String>, String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut escaped = false;
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quote && escaped {
            escaped = false;
            cur.push(c);
            continue;
        }
        if in_quote && c == '\\' {
            escaped = true;
            cur.push(c);
            continue;
        }
        if c == '"' {
            in_quote = !in_quote;
            cur.push(c);
            continue;
        }
        if !in_quote && c == ' ' {
            // 候选 and
            let rest: String = chars.clone().take(3).collect();
            if rest.starts_with("and ") || rest == "and" {
                for _ in 0..3 {
                    chars.next();
                }
                if chars.peek() == Some(&' ') {
                    chars.next();
                }
                let trimmed = cur.trim().to_string();
                if trimmed.is_empty() {
                    return Err("and 连接了空谓词".into());
                }
                parts.push(trimmed);
                cur = String::new();
                continue;
            }
        }
        cur.push(c);
    }
    if in_quote {
        return Err("引号未闭合".into());
    }
    let trimmed = cur.trim().to_string();
    if !trimmed.is_empty() {
        parts.push(trimmed);
    } else if src.trim_end().ends_with("and") {
        // `a = 1 and`：and 后缺项
        return Err("and 连接了空谓词".into());
    }
    if parts.is_empty() {
        return Err("空谓词".into());
    }
    Ok(parts)
}

fn parse_term(src: &str) -> Result<Pred, String> {
    let s = src.trim();
    if let Some((pos, op)) = find_first_cmp_op(s) {
        let field = parse_field(s[..pos].trim())?;
        let lit_raw = s[pos + op.len()..].trim();
        if lit_raw.is_empty() {
            return Err(format!("`{field}` 比较缺少右操作数"));
        }
        let lit = parse_lit(lit_raw)?;
        let op = match op {
            "=" => CmpOp::Eq,
            "!=" => CmpOp::Ne,
            ">" => CmpOp::Gt,
            "<" => CmpOp::Lt,
            ">=" => CmpOp::Ge,
            _ => CmpOp::Le,
        };
        return Ok(Pred::Cmp { field, op, lit });
    }
    for unsupported in ["contains", "starts_with", "is_empty", "is_not_empty", "in"] {
        if find_keyword_outside_quotes(s, unsupported).is_some() {
            return Err(format!(
                "算子 `{unsupported}` 归 M2 S4，S2 最小集仅支持 = != > < >= <= 与 and"
            ));
        }
    }
    Err(format!("无法解析谓词 `{s}`"))
}

fn find_outside_quotes(hay: &str, needle: &str) -> Option<usize> {
    let mut in_quote = false;
    let mut escaped = false;
    for (i, c) in hay.char_indices() {
        if in_quote && escaped {
            escaped = false;
            continue;
        }
        if in_quote && c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            in_quote = !in_quote;
            continue;
        }
        if !in_quote && hay[i..].starts_with(needle) {
            return Some(i);
        }
    }
    None
}

/// 找比较算子位置：引号外**最左最长**命中（`>=` 优先于 `>`），允许与字段/字面量紧邻。
/// 返回 `(字节位置, 算子)`；`a = 1>=2` 取第一个 `=`（右值非法另行报错），`评分>=4` 取 `>=`。
fn find_first_cmp_op(s: &str) -> Option<(usize, &'static str)> {
    let mut in_quote = false;
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if in_quote && escaped {
            escaped = false;
            continue;
        }
        if in_quote && c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        let rest = &s[i..];
        for op in [">=", "<=", "!=", "=", ">", "<"] {
            if rest.starts_with(op) {
                return Some((i, op));
            }
        }
    }
    None
}

/// 字段名：首字符为 Unicode 字母或 `_`，其余为 Unicode 字母/数字/`_`/`.`。
/// 允许 CJK 等非 ASCII 键（spec v0.29，与属性键同宽）。
fn parse_field(src: &str) -> Result<String, String> {
    let s = src.trim();
    if s.is_empty() {
        return Err("空字段名".into());
    }
    let mut chars = s.chars();
    let first = chars.next().unwrap();
    if !(first.is_alphabetic() || first == '_') {
        return Err(format!("非法字段名 `{s}`"));
    }
    if !chars.all(is_ident_char) {
        return Err(format!("非法字段名 `{s}`"));
    }
    Ok(s.to_string())
}

fn parse_lit(src: &str) -> Result<Lit, String> {
    let s = src.trim();
    if s == "true" {
        return Ok(Lit::Bool(true));
    }
    if s == "false" {
        return Ok(Lit::Bool(false));
    }
    if s.starts_with('"') {
        let body = s
            .strip_prefix('"')
            .and_then(|x| x.strip_suffix('"'))
            .ok_or_else(|| "字符串字面量未闭合".to_string())?;
        return Ok(Lit::Str(unescape(body)?));
    }
    if let Ok(n) = s.parse::<f64>() {
        return Ok(Lit::Num(n));
    }
    // 无引号的日期/文本字面量（ISO 日期等）
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == ':')
    {
        return Ok(Lit::Str(s.to_string()));
    }
    Err(format!("无法解析字面量 `{s}`"))
}

fn unescape(body: &str) -> Result<String, String> {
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
            Some(other) => return Err(format!("不支持的转义 `\\{other}`")),
            None => return Err("字符串以转义符结尾".into()),
        }
    }
    Ok(out)
}

fn parse_sort(src: &str) -> Result<Vec<(String, bool)>, String> {
    let mut out = Vec::new();
    for part in src.split(',') {
        let p = part.trim();
        if p.is_empty() {
            return Err("sort 子句存在空项".into());
        }
        let (f, desc) = if let Some(f) = p.strip_suffix(" desc") {
            (f.trim(), true)
        } else if let Some(f) = p.strip_suffix(" asc") {
            (f.trim(), false)
        } else {
            (p, false)
        };
        out.push((parse_field(f)?, desc));
    }
    if out.is_empty() {
        return Err("空 sort 子句".into());
    }
    Ok(out)
}

fn parse_columns(src: &str) -> Result<Vec<String>, String> {
    let inner = src
        .trim()
        .strip_prefix('[')
        .and_then(|x| x.strip_suffix(']'))
        .ok_or("columns 须为 `[...]` 列表")?;
    let mut out = Vec::new();
    for item in inner.split(',') {
        let t = item.trim();
        if t.is_empty() {
            continue;
        }
        out.push(parse_field(t)?);
    }
    if out.is_empty() {
        return Err("columns 不能为空列表".into());
    }
    Ok(out)
}

/// 从视图笔记全文抽取 `iris` 查询块（恰好一个）。
/// 返回 (块源码, 结构化错误列表, 块内容起始的 1-based 全文行号)；errors 非空时块源码为空串。
pub fn extract_iris_block(text: &str) -> (String, Vec<String>, usize) {
    let mut blocks: Vec<(String, usize)> = Vec::new();
    let mut cur: Option<(Vec<&str>, usize)> = None;
    for (idx, line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let t = line.trim();
        if t == "```iris" {
            if cur.is_some() {
                return (String::new(), vec!["存在多个 iris 查询块".into()], 0);
            }
            cur = Some((Vec::new(), line_no + 1));
            continue;
        }
        if t == "```" {
            if let Some((lines, start)) = cur.take() {
                blocks.push((lines.join("\n"), start));
            }
            continue;
        }
        if let Some((lines, _)) = cur.as_mut() {
            lines.push(line);
        }
    }
    if cur.is_some() {
        return (String::new(), vec!["iris 查询块未闭合".into()], 0);
    }
    match blocks.len() {
        0 => (String::new(), vec!["缺少 iris 查询块".into()], 0),
        1 => {
            let (src, start) = blocks.pop().unwrap();
            (src, Vec::new(), start)
        }
        _ => (String::new(), vec!["存在多个 iris 查询块".into()], 0),
    }
}

/// 是否 `type: view` 笔记（用于 view_query 的 `NOT_FOUND` 判定）。
pub fn is_view_note(text: &str) -> bool {
    let fm = crate::properties::parse_doc_frontmatter(text);
    fm.entries.iter().any(|e| {
        e.key == "type"
            && matches!(&e.value, crate::properties::PropertyValue::Text(s) if s == "view")
    })
}

/// 解析视图笔记全文（frontmatter + iris 块）。
/// `errors` 为结构化查询错误（非空时行集应清空）；`warnings` 为可降级说明（不清行集）。
pub fn parse_view_note(text: &str) -> (ViewSpec, Vec<String>, Vec<String>) {
    let fm = crate::properties::parse_doc_frontmatter(text);
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    if fm.error.is_some() {
        errors.push("frontmatter 无法解析".to_string());
    }
    let get = |key: &str| -> Option<String> {
        fm.entries
            .iter()
            .find(|e| e.key == key)
            .and_then(|e| match &e.value {
                crate::properties::PropertyValue::Text(s) => Some(s.clone()),
                _ => None,
            })
    };
    let name = get("name");
    let folder = get("folder");
    let layout = match get("layout").as_deref() {
        Some("board") => Layout::Board,
        Some("table") | None => Layout::Table,
        Some(other) => {
            // 未知布局可降级为 table：警告，不清行集（spec v0.29）。
            warnings.push(format!("未知布局 `{other}`，按 table 处理"));
            Layout::Table
        }
    };

    let (iris, mut block_errors, line_base) = extract_iris_block(text);
    errors.append(&mut block_errors);
    let query = if iris.is_empty() {
        Query {
            pred: None,
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        }
    } else {
        match parse_query(&iris, line_base) {
            Ok(q) => q,
            Err(e) => {
                errors.push(e);
                Query {
                    pred: None,
                    sort: Vec::new(),
                    columns: None,
                    limit: None,
                    group: None,
                }
            }
        }
    };
    if layout == Layout::Board && query.group.is_none() {
        errors.push("看板视图缺少 group 子句".into());
    }
    (
        ViewSpec {
            name,
            layout,
            folder,
            query,
        },
        errors,
        warnings,
    )
}

// ---------------------------------------------------------------------------
// 求值（三值逻辑）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tri {
    True,
    False,
    Unknown,
}

fn eval_pred(pred: &Pred, fields: &BTreeMap<String, serde_json::Value>) -> Tri {
    match pred {
        Pred::And(terms) => {
            let mut unknown = false;
            for t in terms {
                match eval_pred(t, fields) {
                    Tri::False => return Tri::False,
                    Tri::Unknown => unknown = true,
                    Tri::True => {}
                }
            }
            if unknown { Tri::Unknown } else { Tri::True }
        }
        Pred::Cmp { field, op, lit } => {
            let val = fields.get(field);
            cmp_tri(val, *op, lit)
        }
    }
}

fn cmp_tri(val: Option<&serde_json::Value>, op: CmpOp, lit: &Lit) -> Tri {
    // 缺失字段 = 空值（null）：= 假、!= 真、有序比较假
    let Some(v) = val else {
        return match op {
            CmpOp::Eq => Tri::False,
            CmpOp::Ne => Tri::True,
            _ => Tri::False,
        };
    };
    if v.is_null() {
        return match op {
            CmpOp::Eq => Tri::False,
            CmpOp::Ne => Tri::True,
            _ => Tri::False,
        };
    }
    // 数字/布尔同型比较；字符串（含 ISO 日期）按 UTF-8 字节序
    match (v, lit) {
        (serde_json::Value::Number(n), Lit::Num(m)) => {
            let x = n.as_f64();
            tri_cmp(x.and_then(|x| x.partial_cmp(m)), op)
        }
        (serde_json::Value::Bool(b), Lit::Bool(m)) => tri_cmp(Some(b.cmp(m)), op),
        (serde_json::Value::String(s), Lit::Str(m)) => {
            tri_cmp(Some(s.as_str().cmp(m.as_str())), op)
        }
        _ => Tri::Unknown, // 类型不符：标错而非丢弃
    }
}

fn tri_cmp(ord: Option<std::cmp::Ordering>, op: CmpOp) -> Tri {
    let Some(ord) = ord else {
        return Tri::Unknown; // NaN 等不可比
    };
    use std::cmp::Ordering::*;
    let b = match op {
        CmpOp::Eq => ord == Equal,
        CmpOp::Ne => ord != Equal,
        CmpOp::Gt => ord == Greater,
        CmpOp::Lt => ord == Less,
        CmpOp::Ge => ord != Less,
        CmpOp::Le => ord != Greater,
    };
    if b { Tri::True } else { Tri::False }
}

/// 字段值排序比较：null 最小；同类按值；跨类型按 bool < number < string。
fn cmp_sort(a: &serde_json::Value, b: &serde_json::Value) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn rank(v: &serde_json::Value) -> u8 {
        match v {
            serde_json::Value::Null => 0,
            serde_json::Value::Bool(_) => 1,
            serde_json::Value::Number(_) => 2,
            serde_json::Value::String(_) => 3,
            serde_json::Value::Array(_) => 4,
            serde_json::Value::Object(_) => 5,
        }
    }
    match (a, b) {
        (serde_json::Value::Null, serde_json::Value::Null) => Ordering::Equal,
        (serde_json::Value::Number(x), serde_json::Value::Number(y)) => x
            .as_f64()
            .partial_cmp(&y.as_f64())
            .unwrap_or(Ordering::Equal),
        (serde_json::Value::Bool(x), serde_json::Value::Bool(y)) => x.cmp(y),
        (serde_json::Value::String(x), serde_json::Value::String(y)) => x.cmp(y),
        (serde_json::Value::Array(x), serde_json::Value::Array(y)) => {
            for (a, b) in x.iter().zip(y.iter()) {
                let ord = cmp_sort(a, b);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            x.len().cmp(&y.len())
        }
        _ => rank(a).cmp(&rank(b)),
    }
}

/// 纪元毫秒 → `YYYY-MM-DD`（**UTC 日期**；与 date 属性同形态，可与 ISO
/// 日期字面量比较。不引入时区库，跨时区边界可能与本地日差一天，M2 已知口径）。
pub fn epoch_ms_to_date(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    // 民用日历算法（Howard Hinnant civil_from_days）
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// 执行查询：过滤（三值）→ 排序 → 字段投影 → limit。
/// 返回 (行集, truncated)。
pub fn eval_query(query: &Query, rows: Vec<RowIn>) -> (Vec<RowOut>, bool) {
    // 谓词过滤：真/未知保留，未知标 error；假丢弃
    let mut kept: Vec<(RowIn, Option<String>)> = Vec::new();
    for row in rows {
        match query.pred.as_ref() {
            None => kept.push((row, None)),
            Some(pred) => match eval_pred(pred, &row.fields) {
                Tri::True => kept.push((row, None)),
                Tri::False => {}
                Tri::Unknown => kept.push((row, Some("字段类型不符".to_string()))),
            },
        }
    }

    // 排序：无 sort 按 path 升序；否则多键 + path 兜底（稳定）
    if query.sort.is_empty() {
        kept.sort_by(|a, b| a.0.path.cmp(&b.0.path));
    } else {
        let sort = &query.sort;
        kept.sort_by(|a, b| {
            for (field, desc) in sort {
                let va =
                    a.0.fields
                        .get(field)
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);
                let vb =
                    b.0.fields
                        .get(field)
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);
                let ord = cmp_sort(&va, &vb);
                let ord = if *desc { ord.reverse() } else { ord };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            a.0.path.cmp(&b.0.path)
        });
    }

    // 投影：columns ∪ where/sort 涉及字段（缺失以 null 出现）
    let mut wanted: Vec<String> = Vec::new();
    if let Some(cols) = &query.columns {
        wanted.extend(cols.iter().cloned());
    }
    if let Some(pred) = &query.pred {
        collect_pred_fields(pred, &mut wanted);
    }
    for (f, _) in &query.sort {
        if !wanted.contains(f) {
            wanted.push(f.clone());
        }
    }
    let mut truncated = false;
    if let Some(limit) = query.limit
        && kept.len() > limit
    {
        kept.truncate(limit);
        truncated = true;
    }
    let rows: Vec<RowOut> = kept
        .into_iter()
        .map(|(row, error)| {
            let mut fields = row.fields;
            if query.columns.is_none() {
                // 缺省 columns：保留全部行字段（列由 UI 并集）
            } else {
                let mut projected = BTreeMap::new();
                for f in &wanted {
                    projected.insert(
                        f.clone(),
                        fields.get(f).cloned().unwrap_or(serde_json::Value::Null),
                    );
                }
                fields = projected;
            }
            // 确保 where/sort 字段即使无 columns 也可见（冻结形状要求）
            for f in &wanted {
                fields.entry(f.clone()).or_insert(serde_json::Value::Null);
            }
            RowOut {
                path: row.path,
                fields,
                error,
            }
        })
        .collect();
    (rows, truncated)
}

fn collect_pred_fields(pred: &Pred, out: &mut Vec<String>) {
    match pred {
        Pred::And(terms) => {
            for t in terms {
                collect_pred_fields(t, out);
            }
        }
        Pred::Cmp { field, .. } => {
            if !out.contains(field) {
                out.push(field.clone());
            }
        }
    }
}

/// 结果的 `columns`：显式子句，或行字段并集（稳定序）。
pub fn result_columns(query: &Query, rows: &[RowOut]) -> Vec<String> {
    if let Some(cols) = &query.columns {
        return cols.clone();
    }
    let mut out: Vec<String> = Vec::new();
    for row in rows {
        for k in row.fields.keys() {
            if !out.contains(k) {
                out.push(k.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(pairs: &[(&str, serde_json::Value)]) -> BTreeMap<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    #[test]
    fn comparisons_are_case_sensitive_and_empty_values_distinct() {
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "status".into(),
                op: CmpOp::Eq,
                lit: Lit::Str("Source".into()),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let rows = vec![
            RowIn {
                path: "lower.md".into(),
                fields: fields(&[("status", serde_json::Value::from("source"))]),
            },
            RowIn {
                path: "exact.md".into(),
                fields: fields(&[("status", serde_json::Value::from("Source"))]),
            },
            RowIn {
                path: "empty.md".into(),
                fields: fields(&[("status", serde_json::Value::from(""))]),
            },
        ];
        let (out, _) = eval_query(&q, rows);
        assert_eq!(
            out.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["exact.md"]
        );

        // 缺失字段 != 字面量 为真；空字符串 = 空字符串 为真。
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "status".into(),
                op: CmpOp::Ne,
                lit: Lit::Str("source".into()),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let rows = vec![
            RowIn {
                path: "missing.md".into(),
                fields: BTreeMap::new(),
            },
            RowIn {
                path: "empty.md".into(),
                fields: fields(&[("status", serde_json::Value::from(""))]),
            },
            RowIn {
                path: "same.md".into(),
                fields: fields(&[("status", serde_json::Value::from("source"))]),
            },
        ];
        let (out, _) = eval_query(&q, rows);
        assert_eq!(
            out.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["empty.md", "missing.md"]
        );
    }

    #[test]
    fn projection_includes_predicate_and_sort_fields_as_null() {
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "status".into(),
                op: CmpOp::Eq,
                lit: Lit::Str("在读".into()),
            }),
            sort: vec![("year".into(), true)],
            columns: Some(vec!["title".into()]),
            limit: None,
            group: None,
        };
        let rows = vec![RowIn {
            path: "b.md".into(),
            fields: fields(&[
                ("title", serde_json::Value::from("乙")),
                ("status", serde_json::Value::from("在读")),
            ]),
        }];
        let (out, _) = eval_query(&q, rows);
        assert_eq!(out[0].fields.get("title").unwrap(), "乙");
        assert!(out[0].fields.contains_key("status"));
        assert_eq!(out[0].fields.get("year"), Some(&serde_json::Value::Null));
        assert_eq!(result_columns(&q, &out), vec!["title"]);
    }

    #[test]
    fn sort_is_stable_with_path_tiebreaker_and_truncation() {
        let q = Query {
            pred: None,
            sort: vec![("rating".into(), true)],
            columns: None,
            limit: Some(1),
            group: None,
        };
        let rows = vec![
            RowIn {
                path: "b.md".into(),
                fields: fields(&[("rating", serde_json::Value::from(4.0))]),
            },
            RowIn {
                path: "a.md".into(),
                fields: fields(&[("rating", serde_json::Value::from(4.0))]),
            },
        ];
        let (out, truncated) = eval_query(&q, rows);
        assert!(truncated);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].path, "a.md");
    }

    #[test]
    fn parse_query_minimal_set() {
        let q = parse_query(
            "where: type = \"source\" and rating >= 4\nsort: rating desc, title asc\ncolumns: [title, year]\nlimit: 50\ngroup: status\n",
        1,
        )
        .unwrap();
        assert!(matches!(q.pred, Some(Pred::And(_))));
        assert_eq!(
            q.sort,
            vec![("rating".into(), true), ("title".into(), false)]
        );
        assert_eq!(q.columns.unwrap(), vec!["title", "year"]);
        assert_eq!(q.limit, Some(50));
        assert_eq!(q.group.as_deref(), Some("status"));
    }

    #[test]
    fn parse_query_handles_escaped_quotes_inside_literals() {
        let q = parse_query("where: title = \"a\\\" and b\" and rating = 3\n", 1).unwrap();
        let Some(Pred::And(terms)) = q.pred else {
            panic!("应是 and 链：{q:?}");
        };
        assert_eq!(terms.len(), 2);
        assert_eq!(
            terms[0],
            Pred::Cmp {
                field: "title".into(),
                op: CmpOp::Eq,
                lit: Lit::Str("a\" and b".into()),
            }
        );
    }

    #[test]
    fn parse_query_rejects_s4_operators_and_bad_syntax() {
        assert!(
            parse_query("where: tags contains \"x\"", 1)
                .unwrap_err()
                .contains("S4")
        );
        assert!(
            parse_query("where: rating >=", 1)
                .unwrap_err()
                .contains("右操作数")
        );
        assert!(
            parse_query("where: a = 1 and", 1)
                .unwrap_err()
                .contains("空谓词")
        );
        assert!(
            parse_query("bogus: 1", 1)
                .unwrap_err()
                .contains("未支持的子句")
        );
    }

    #[test]
    fn parse_query_supports_cjk_fields_and_adjacent_ops() {
        let q = parse_query("where: 评分>=4 and 作者=\"张三\"\nsort: 评分 desc\n", 1).unwrap();
        let Some(Pred::And(terms)) = q.pred else {
            panic!("应是 and 链：{q:?}");
        };
        assert_eq!(terms.len(), 2);
        assert_eq!(
            terms[0],
            Pred::Cmp {
                field: "评分".into(),
                op: CmpOp::Ge,
                lit: Lit::Num(4.0),
            }
        );
        assert_eq!(
            terms[1],
            Pred::Cmp {
                field: "作者".into(),
                op: CmpOp::Eq,
                lit: Lit::Str("张三".into()),
            }
        );
        assert_eq!(q.sort, vec![("评分".into(), true)]);
    }

    #[test]
    fn parse_query_rejects_leading_not_with_s4_message() {
        // 句首 `not` 也必须命中 S4 守卫，不能退化成「非法字段名」（spec v0.29）。
        let err = parse_query("where: not type = \"a\"", 1).unwrap_err();
        assert!(err.contains("not") && err.contains("S4"), "{err}");
        let err = parse_query("where: not x = 1 and y = 2", 1).unwrap_err();
        assert!(err.contains("S4"), "{err}");
    }

    #[test]
    fn parse_query_line_numbers_use_line_base() {
        // line_base = 块首行全文行号；报错行号 = line_base + 行序（0-based）。
        let err = parse_query("where: a = 1\nbogus: 2\n", 10).unwrap_err();
        assert!(err.contains("第 11 行"), "{err}");
        let err = parse_query("bogus: 2\n", 1).unwrap_err();
        assert!(err.contains("第 1 行"), "{err}");
    }

    #[test]
    fn missing_field_is_not_empty_string() {
        // 缺失字段为 null，`=` 空串为假；`!=` 空串为真（spec v0.29）。
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "title".into(),
                op: CmpOp::Eq,
                lit: Lit::Str(String::new()),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let rows = vec![RowIn {
            path: "a.md".into(),
            fields: BTreeMap::new(),
        }];
        let (out, _) = eval_query(&q, rows);
        assert!(out.is_empty(), "缺失字段不应等于空串：{out:?}");

        let q = Query {
            pred: Some(Pred::Cmp {
                field: "title".into(),
                op: CmpOp::Ne,
                lit: Lit::Str(String::new()),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let rows = vec![RowIn {
            path: "a.md".into(),
            fields: BTreeMap::new(),
        }];
        let (out, _) = eval_query(&q, rows);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn three_valued_eval_keeps_type_mismatch_rows() {
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "rating".into(),
                op: CmpOp::Ge,
                lit: Lit::Num(4.0),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let rows = vec![
            RowIn {
                path: "ok.md".into(),
                fields: fields(&[("rating", serde_json::Value::from(5.0))]),
            },
            RowIn {
                path: "low.md".into(),
                fields: fields(&[("rating", serde_json::Value::from(2.0))]),
            },
            RowIn {
                path: "bad.md".into(),
                fields: fields(&[("rating", serde_json::Value::from("abc"))]),
            },
            RowIn {
                path: "miss.md".into(),
                fields: BTreeMap::new(),
            },
        ];
        let (out, _) = eval_query(&q, rows);
        let paths: Vec<&str> = out.iter().map(|r| r.path.as_str()).collect();
        // 真 + 未知保留（默认 path 升序），假/缺失丢弃（缺失有序比较为假）
        assert_eq!(paths, vec!["bad.md", "ok.md"]);
        let bad = out.iter().find(|r| r.path == "bad.md").unwrap();
        let ok = out.iter().find(|r| r.path == "ok.md").unwrap();
        assert_eq!(bad.error.as_deref(), Some("字段类型不符"));
        assert!(ok.error.is_none());
    }

    #[test]
    fn sort_multikey_and_default_path() {
        let q = Query {
            pred: None,
            sort: vec![("rating".into(), true), ("title".into(), false)],
            columns: None,
            limit: Some(2),
            group: None,
        };
        let rows = vec![
            RowIn {
                path: "b.md".into(),
                fields: fields(&[
                    ("rating", serde_json::Value::from(4.0)),
                    ("title", "乙".into()),
                ]),
            },
            RowIn {
                path: "a.md".into(),
                fields: fields(&[
                    ("rating", serde_json::Value::from(4.0)),
                    ("title", "甲".into()),
                ]),
            },
            RowIn {
                path: "c.md".into(),
                fields: fields(&[("rating", serde_json::Value::from(5.0))]),
            },
        ];
        let (out, truncated) = eval_query(&q, rows);
        assert!(truncated);
        // 并列按 title UTF-8 字节序：乙(U+4E59) < 甲(U+7532) → b.md 先
        assert_eq!(
            out.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["c.md", "b.md"]
        );
        // 投影含 where/sort 字段缺失补 null
        assert!(out[0].fields.contains_key("rating"));
        assert!(out[1].fields.contains_key("title"));
    }

    #[test]
    fn extract_iris_block_count_rules() {
        let (iris, errs, _start) = extract_iris_block("正文\n\n```iris\nwhere: a = 1\n```\n");
        assert!(errs.is_empty());
        assert_eq!(iris, "where: a = 1");
        let (_, errs, _start) = extract_iris_block("没有块");
        assert_eq!(errs.len(), 1);
        let (_, errs, _start) = extract_iris_block("```iris\na = 1\n```\n```iris\nb = 2\n```");
        assert_eq!(errs[0], "存在多个 iris 查询块");
    }

    #[test]
    fn parse_view_note_reads_frontmatter_and_board_needs_group() {
        let text = "---\ntype: view\nname: 文献库\nlayout: board\nfolder: library/\n---\n```iris\nwhere: a = 1\n```\n";
        let (spec, errors, warnings) = parse_view_note(text);
        assert!(errors.iter().any(|e| e.contains("group")), "{errors:?}");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(spec.name.as_deref(), Some("文献库"));
        assert_eq!(spec.layout, Layout::Board);
        assert_eq!(spec.folder.as_deref(), Some("library/"));
    }

    #[test]
    fn parse_view_note_unknown_layout_is_warning_not_error() {
        // 未知布局回退 table：警告不清行集（spec v0.29）。
        let text = "---\ntype: view\nname: x\nlayout: diagram\n---\n```iris\nwhere: a = 1\n```\n";
        let (spec, errors, warnings) = parse_view_note(text);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(
            warnings.iter().any(|w| w.contains("未知布局")),
            "{warnings:?}"
        );
        assert_eq!(spec.layout, Layout::Table);
    }

    #[test]
    fn parse_view_note_error_lines_are_document_absolute() {
        // 全文第 5 行进 iris 块，第 6 行坏语法 → 报「第 6 行」（非块内第 1 行）。
        let text = "---\ntype: view\nname: x\nlayout: table\n---\n```iris\nbogus: 1\n```\n";
        let (_spec, errors, _warnings) = parse_view_note(text);
        assert!(errors.iter().any(|e| e.contains("第 7 行")), "{errors:?}");
    }

    #[test]
    fn ts_bindings_export() {
        use ts_rs::TS as _;
        let dir =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        Layout::export_all_to(&dir).unwrap();
        RowOut::export_all_to(&dir).unwrap();
        ViewQueryResult::export_all_to(&dir).unwrap();
    }
}
