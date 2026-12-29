//! 视图解析与查询（M2 S2/S4，spec §2.6）。
//!
//! `type: view` 笔记 = frontmatter（`name/layout/folder`）+ 正文 `iris` 查询块。
//! 本模块只做纯解析/求值：行集与字段值由索引层装配（`index.rs`），
//! 本模块不碰磁盘/SQLite，便于金样对拍与单测。
//!
//! DSL v0.5 全量（S4）：`where`（`= != > < >= <= contains starts_with
//! is_empty is_not_empty in`、`and or not`、括号）、`sort`、`columns`、
//! `limit`、`group`（解析收下，渲染归 S5）。
//!
//! 求值语义（spec §2.6）：缺失字段取空值（`null` ≠ `""`）；比较区分大小写
//! （UTF-8 字节序）；类型不符的条目标错而非丢弃（三值逻辑：假→丢弃，
//! 未知→保留+`error`）。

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

/// 比较/集合算子（DSL v0.5 全量）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Gt,
    Lt,
    Ge,
    Le,
    /// text 子串 / multi_select、note_refs 成员（spec §2.6）
    Contains,
    /// text 前缀
    StartsWith,
    /// 缺失/空串/空数组
    IsEmpty,
    IsNotEmpty,
    /// 标量等于列表任一项；数组时任一元素命中
    In,
}

/// 比较字面量（spec §2.6：字符串/数字/ISO 日期/布尔/列表）。
#[derive(Debug, Clone, PartialEq)]
pub enum Lit {
    Str(String),
    Num(f64),
    Bool(bool),
    /// `["a", "b"]` / `[1, 2]`，用于 `in`
    List(Vec<Lit>),
}

/// 谓词：比较、`and`/`or` 链、`not`、括号由递归下降消解。
#[derive(Debug, Clone, PartialEq)]
pub enum Pred {
    Cmp { field: String, op: CmpOp, lit: Lit },
    And(Vec<Pred>),
    Or(Vec<Pred>),
    Not(Box<Pred>),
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

/// 无 `limit` 子句时的服务端行数上限（spec §4.1）。
pub const MAX_VIEW_ROWS: usize = 5000;

/// 视图笔记解析结果。
#[derive(Debug, Clone, PartialEq)]
pub struct ViewSpec {
    pub name: Option<String>,
    pub layout: Layout,
    pub folder: Option<String>,
    /// 新建行的类型（可选）；缺省从 `where` 的 `type =` 唯一候选推导（ADR-0015）。
    pub row_type: Option<String>,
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
    /// 视图 frontmatter 的 `folder`（新建行落点）；缺失为 `null`，界面据此禁用「新建行」。
    pub folder: Option<String>,
    /// 视图 frontmatter 的 `row_type`；缺失为 `null`（此时由 `where` 推导）。
    pub row_type: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<RowOut>,
    pub errors: Vec<String>,
    /// 可降级说明（如未知 layout 回退 table）；非空**不**清行集（spec v0.29）。
    pub warnings: Vec<String>,
    pub truncated: bool,
    /// 因解析失败而未入集的笔记数（`documents.parse_status = 'error'`；与 `index_errors`
    /// 同谓词、同源）。**全库口径**——解析失败的笔记没有属性，无法判定它本应属于哪个视图，
    /// 故不做视图内收窄。界面据此在视图顶部提示并给出查看解析错误的入口（spec §2.6）。
    pub excluded_parse_errors: usize,
}

/// `view_note_model` 的 `iris` 块（v0.12.15 / B6b）：源码 + 围栏行的绝对行号。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct IrisBlockModel {
    /// 围栏内源码（不含围栏行）。
    pub query: String,
    /// 开栏行（1-based 全文行号）。
    pub start_line: usize,
    /// 闭栏行（1-based 全文行号；未闭合时等于开栏行）。
    pub end_line: usize,
}

/// `view_note_model` 返回（ADR-0043 决定 7）：视图笔记的结构模型，供外壳渲染
/// 摘要 / 说明 / 折叠态，不再由外壳自行扫描。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ViewNoteModel {
    pub name: String,
    pub layout: Layout,
    pub folder: Option<String>,
    pub row_type: Option<String>,
    /// `syntax::iris::scan` 的块；缺块/多块/未闭合时为 `None`（`errors` 非空）。
    pub iris: Option<IrisBlockModel>,
    /// 去 frontmatter、去 `iris` 块、去开头 H1 后的正文。
    pub explanation: String,
    /// 解析后的 `sort` 子句；解析失败为空。
    pub sort: Vec<(String, bool)>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// 行集收窄的「必要条件」（v0.4.1 下推）。
///
/// 只取**顶层 `and` 链**上的字符串等值 / `in` 谓词：它们是行必须满足的条件，
/// 可以安全地把候选集收窄；`or` / `not` 分支下的条件不是必要条件，不参与收窄。
/// 收窄只减少装配量，**不改变语义**——`eval_query` 仍对候选集跑完整谓词。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowNarrowing {
    /// `(字段, 允许的字符串值)`；值列表为空表示「该字段必须存在」。
    pub constraints: Vec<(String, Vec<String>)>,
    /// 查询是否引用 `backlinks` / `backlinks_count`（决定是否装载 links 表）。
    pub needs_backlinks: bool,
    /// 查询是否引用 `created` / `modified`（两者各做一次 `localtime_r` + 一次 String 分配）。
    pub needs_dates: bool,
    /// `columns` 缺省时 `eval_query` 走 `row.fields.clone()` 全量投影，
    /// `result_columns` 取行字段并集——此时**虚字段必须保留**，否则结果会少显示列。
    ///
    /// v0.11.8 的虚字段门控靠它保持零行为变化：只有 `columns` 显式给出时，
    /// 未被引用的虚字段才可以省掉（它们本来就只按 `wanted` 投影，省掉不改变输出）。
    pub all_columns: bool,
}

/// 虚字段：不是可写 frontmatter 键，不参与收窄。
const VIRTUAL_FIELDS: [&str; 6] = [
    "path",
    "created",
    "modified",
    "backlinks",
    "backlinks_count",
    "title",
];

pub fn derive_row_narrowing(query: &Query) -> RowNarrowing {
    let mut out = RowNarrowing::default();
    let mut stack: Vec<&Pred> = Vec::new();
    if let Some(pred) = &query.pred {
        stack.push(pred);
    }
    while let Some(pred) = stack.pop() {
        match pred {
            Pred::And(terms) => {
                for term in terms.iter().rev() {
                    stack.push(term);
                }
            }
            Pred::Cmp { field, op, lit } => {
                if VIRTUAL_FIELDS.contains(&field.as_str()) {
                    continue;
                }
                let values: Vec<String> = match (op, lit) {
                    (CmpOp::Eq, Lit::Str(s)) => vec![s.clone()],
                    (CmpOp::In, Lit::List(items)) => {
                        let all_str = items.iter().all(|i| matches!(i, Lit::Str(_)));
                        if !all_str {
                            continue;
                        }
                        items
                            .iter()
                            .filter_map(|i| match i {
                                Lit::Str(s) => Some(s.clone()),
                                _ => None,
                            })
                            .collect()
                    }
                    // 数字/布尔/其它算子不收窄：值侧 JSON 形态不唯一，收窄有误判风险。
                    _ => continue,
                };
                if !out.constraints.iter().any(|(f, _)| f == field) {
                    out.constraints.push((field.clone(), values));
                }
            }
            // `or` / `not` 下的条件不是必要条件。
            Pred::Or(_) | Pred::Not(_) => {}
        }
    }
    // backlinks 是否被引用（谓词 / 排序 / 列 / 分组任一处）。
    let mut referenced: Vec<String> = Vec::new();
    if let Some(pred) = &query.pred {
        collect_pred_fields(pred, &mut referenced);
    }
    for (f, _) in &query.sort {
        referenced.push(f.clone());
    }
    if let Some(cols) = &query.columns {
        referenced.extend(cols.iter().cloned());
    }
    if let Some(g) = &query.group {
        referenced.push(g.clone());
    }
    out.needs_backlinks = referenced
        .iter()
        .any(|f| f == "backlinks" || f == "backlinks_count");
    out.needs_dates = referenced.iter().any(|f| f == "created" || f == "modified");
    out.all_columns = query.columns.is_none();
    out
}

/// 新建行的类型与可预填等值条件（spec v0.31 / ADR-0015）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowPrefill {
    /// `row_type` 键，或 `where` 中 `type = "X"` 的唯一候选。
    pub row_type: Option<String>,
    /// 顶层 `and` 链上的 `=` 谓词（不含 `type` 与虚字段），按出现序。
    pub equalities: Vec<(String, Lit)>,
}

/// 从查询推导新建行的类型与等值预填。
///
/// 只在**顶层 `and` 链**上收集 `=` 谓词：`or` / `not` 分支下的条件与「行必须满足」
/// 不是同一回事，预填会让新行语义失真。虚字段（`path` / `created` / `modified` /
/// `backlinks*`）与 `title` 不预填——它们不是可写 frontmatter 键。
pub fn derive_row_prefill(query: &Query) -> RowPrefill {
    const VIRTUAL: [&str; 6] = [
        "path",
        "created",
        "modified",
        "backlinks",
        "backlinks_count",
        "title",
    ];
    let mut out = RowPrefill::default();
    let mut type_candidates: Vec<String> = Vec::new();
    let mut stack: Vec<&Pred> = Vec::new();
    if let Some(pred) = &query.pred {
        stack.push(pred);
    }
    while let Some(pred) = stack.pop() {
        match pred {
            Pred::And(terms) => {
                // 保持声明序：逆序压栈。
                for term in terms.iter().rev() {
                    stack.push(term);
                }
            }
            Pred::Cmp { field, op, lit } => {
                if *op != CmpOp::Eq {
                    continue;
                }
                if field == "type" {
                    if let Lit::Str(s) = lit
                        && !type_candidates.contains(s)
                    {
                        type_candidates.push(s.clone());
                    }
                    continue;
                }
                if VIRTUAL.contains(&field.as_str()) {
                    continue;
                }
                match lit {
                    Lit::Str(_) | Lit::Num(_) | Lit::Bool(_) => {
                        if !out.equalities.iter().any(|(f, _)| f == field) {
                            out.equalities.push((field.clone(), lit.clone()));
                        }
                    }
                    // 列表字面量只用于 `in`，`=` 右值须为标量。
                    Lit::List(_) => {}
                }
            }
            // `or` / `not` 下的条件不预填。
            Pred::Or(_) | Pred::Not(_) => {}
        }
    }
    if type_candidates.len() == 1 {
        out.row_type = type_candidates.into_iter().next();
    }
    out
}

// ---------------------------------------------------------------------------
// 解析
// ---------------------------------------------------------------------------

/// 解析 `iris` 查询块源码（最小集；未知子句/算子报错）。
/// `line_base` 为块内首行的全文 1-based 行号（块内相对传 1），报错行号 = `line_base + 行序`。
pub fn parse_query(iris: &str, line_base: usize) -> Result<Query, String> {
    if iris.len() > MAX_QUERY_BYTES {
        return Err(format!(
            "第 {line_base} 行：查询块超过 {} 字节上限（实际 {} 字节）",
            MAX_QUERY_BYTES,
            iris.len()
        ));
    }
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

/// 递归下降最大深度（防 `not`/括号炸弹栈溢出；结构化报错）。
const MAX_PRED_DEPTH: u32 = 64;
/// 查询块源码硬上限（字节）。深度上限只防嵌套，扁平长链（2000 项 `and`）不受保护；
/// 12KB 谓词实测 138ms、31KB 1.03s，足以卡死同步 IPC（v0.4.1）。
const MAX_QUERY_BYTES: usize = 64 * 1024;
/// 单个 `and` / `or` 链的项数上限。
const MAX_PRED_TERMS: usize = 512;

/// where 谓词递归下降：`or` → `and` → `not` → 括号/比较（DSL v0.5）。
/// 优先级 `not` > `and` > `or`；括号可分组（spec §2.6）。
fn parse_pred(src: &str) -> Result<Pred, String> {
    let s = src.trim();
    if s.is_empty() {
        return Err("空谓词".into());
    }
    parse_or(s, 0)
}

/// `and_expr ( "or" and_expr )*`
fn parse_or(src: &str, depth: u32) -> Result<Pred, String> {
    if depth >= MAX_PRED_DEPTH {
        return Err(format!("谓词嵌套过深（上限 {MAX_PRED_DEPTH}）"));
    }
    let parts = split_keyword(src, "or")?;
    if parts.len() == 1 {
        return parse_and(&parts[0], depth);
    }
    let mut terms = Vec::with_capacity(parts.len());
    for p in parts {
        terms.push(parse_and(&p, depth + 1)?);
    }
    Ok(Pred::Or(terms))
}

/// `not_expr ( "and" not_expr )*`
fn parse_and(src: &str, depth: u32) -> Result<Pred, String> {
    if depth >= MAX_PRED_DEPTH {
        return Err(format!("谓词嵌套过深（上限 {MAX_PRED_DEPTH}）"));
    }
    let parts = split_keyword(src, "and")?;
    if parts.len() == 1 {
        return parse_not(&parts[0], depth);
    }
    let mut terms = Vec::with_capacity(parts.len());
    for p in parts {
        terms.push(parse_not(&p, depth + 1)?);
    }
    Ok(Pred::And(terms))
}

/// `"not" not_expr | primary`
fn parse_not(src: &str, depth: u32) -> Result<Pred, String> {
    if depth >= MAX_PRED_DEPTH {
        return Err(format!("谓词嵌套过深（上限 {MAX_PRED_DEPTH}）"));
    }
    let s = src.trim();
    if let Some(rest) = strip_leading_keyword(s, "not") {
        let inner = parse_not(rest, depth + 1)?;
        return Ok(Pred::Not(Box::new(inner)));
    }
    parse_primary(s, depth)
}

/// `( or_expr ) | comparison`
fn parse_primary(src: &str, depth: u32) -> Result<Pred, String> {
    if depth >= MAX_PRED_DEPTH {
        return Err(format!("谓词嵌套过深（上限 {MAX_PRED_DEPTH}）"));
    }
    let s = src.trim();
    if let Some(inner) = strip_outer_parens(s) {
        return parse_or(inner, depth + 1);
    }
    parse_term(s)
}

/// 整串被一对配对括号包裹时剥掉；`(a) and (b)` 不剥。
fn strip_outer_parens(s: &str) -> Option<&str> {
    let b = s.as_bytes();
    if b.first() != Some(&b'(') {
        return None;
    }
    let mut depth = 0i32;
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
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth -= 1;
            if depth == 0 {
                return if i == s.len() - 1 {
                    Some(s[1..i].trim())
                } else {
                    None
                };
            }
        }
    }
    None
}

/// 剥掉前导关键字（词边界）；返回剩余源码。
fn strip_leading_keyword<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    if s.len() < kw.len() || !s.starts_with(kw) {
        return None;
    }
    let after = &s[kw.len()..];
    if after
        .chars()
        .next()
        .is_some_and(|c| c == '(' || is_ident_char(c))
    {
        // `notx` / `not(`  — `not(` 允许（无空格括号），`notx` 不是关键字
        if after.starts_with('(') {
            return Some(after.trim_start());
        }
        return None;
    }
    Some(after.trim_start())
}

/// 按词边界关键字切分（括号/引号内不切）；`a or (b or c)` → [`a`, `(b or c)`]。
///
/// 单次线性扫描：只在**当前字节位置**用 `src[i..]` 判断关键字，不再像旧实现那样
/// 每个字符位置重建剩余全文（那会让 12KB 谓词退化到百毫秒、31KB 到秒级）。
fn split_keyword(src: &str, kw: &str) -> Result<Vec<String>, String> {
    let mut parts = Vec::new();
    let mut seg_start = 0usize;
    let mut in_quote = false;
    let mut escaped = false;
    let mut depth = 0i32;
    let bytes = src.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        // 多字节字符整体跳过（只在 ASCII 特殊字符与关键字边界处做判断）。
        let c = match src[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        let clen = c.len_utf8();
        if in_quote && escaped {
            escaped = false;
            i += clen;
            continue;
        }
        if in_quote && c == '\\' {
            escaped = true;
            i += clen;
            continue;
        }
        if c == '"' {
            in_quote = !in_quote;
            i += clen;
            continue;
        }
        if !in_quote && c == '(' {
            depth += 1;
            i += clen;
            continue;
        }
        if !in_quote && c == ')' {
            depth -= 1;
            if depth < 0 {
                return Err("括号不配对".into());
            }
            i += clen;
            continue;
        }
        if !in_quote
            && depth == 0
            && let Some(after) = strip_leading_keyword(&src[i..], kw)
        {
            let trimmed = src[seg_start..i].trim();
            if trimmed.is_empty() {
                return Err(format!("`{kw}` 连接了空谓词"));
            }
            parts.push(trimmed.to_string());
            // after 是 src 的子切片：它相对 src 起点的偏移 = src.len() - after.len()，
            // 减去当前 i 才是在本段内消耗的字节数（不重建字符串）。
            let consumed = src.len() - after.len() - i;
            i += consumed;
            seg_start = i;
            continue;
        }
        i += clen;
    }
    if in_quote {
        return Err("引号未闭合".into());
    }
    if depth != 0 {
        return Err("括号不配对".into());
    }
    let trimmed = src[seg_start..].trim();
    if !trimmed.is_empty() {
        parts.push(trimmed.to_string());
    } else if !parts.is_empty() {
        return Err(format!("`{kw}` 连接了空谓词"));
    }
    if parts.is_empty() {
        return Err("空谓词".into());
    }
    if parts.len() > MAX_PRED_TERMS {
        return Err(format!(
            "`{kw}` 链超过 {MAX_PRED_TERMS} 项上限（实际 {} 项）",
            parts.len()
        ));
    }
    Ok(parts)
}

/// 是否标识符字符（Unicode 字母/数字/`_`/`.`，与 `parse_field` 同宽）。
fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

/// 单个比较项：`field op literal`、`field is_empty`、`field is_not_empty`、
/// `field contains/starts_with literal`、`field in [list]`。
fn parse_term(src: &str) -> Result<Pred, String> {
    let s = src.trim();
    if s.is_empty() {
        return Err("空谓词".into());
    }
    // 判定顺序：中缀算子 → 比较符 → 后缀空值（防 `f = is_empty` 被后缀劫持）。
    for (kw, op) in [
        ("contains", CmpOp::Contains),
        ("starts_with", CmpOp::StartsWith),
        ("in", CmpOp::In),
    ] {
        if let Some((field_src, lit_src)) = split_infix_keyword(s, kw) {
            // 字段名与算子同名时（`contains` / `in` / `starts_with` 都是合法属性键），
            // 中缀切分会切出空字段侧并误报「空字段名」。字段侧为空时回退到比较算子分支
            // （v0.4.1）。
            if field_src.trim().is_empty() {
                continue;
            }
            let field = parse_field(field_src.trim())?;
            let lit_raw = lit_src.trim();
            if lit_raw.is_empty() {
                return Err(format!("`{field}` 的 `{kw}` 缺少右操作数"));
            }
            let lit = parse_lit(lit_raw)?;
            match op {
                CmpOp::In => {
                    if !matches!(lit, Lit::List(_)) {
                        return Err("`in` 的右值须为列表 `[...]`".into());
                    }
                }
                _ => {
                    if matches!(lit, Lit::List(_)) {
                        return Err(format!("`{kw}` 的右值须为标量，不是列表"));
                    }
                }
            }
            return Ok(Pred::Cmp { field, op, lit });
        }
    }
    // 比较算子（最左最长，允许紧邻）
    if let Some((pos, op)) = find_first_cmp_op(s) {
        let field = parse_field(s[..pos].trim())?;
        let lit_raw = s[pos + op.len()..].trim();
        if lit_raw.is_empty() {
            return Err(format!("`{field}` 比较缺少右操作数"));
        }
        let lit = parse_lit(lit_raw)?;
        if matches!(lit, Lit::List(_)) {
            return Err("比较算子的右值须为标量，不是列表".into());
        }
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
    // 后缀空值算子：`field is_empty` / `field is_not_empty`（无右操作数）
    for (kw, op) in [
        ("is_not_empty", CmpOp::IsNotEmpty),
        ("is_empty", CmpOp::IsEmpty),
    ] {
        if let Some(field_src) = strip_trailing_keyword(s, kw) {
            let field = parse_field(field_src)?;
            return Ok(Pred::Cmp {
                field,
                op,
                lit: Lit::List(Vec::new()),
            });
        }
    }
    Err(format!("无法解析谓词 `{s}`"))
}

/// `field is_empty` 形态：剥掉尾部关键字，返回字段部分；词边界判定防 `xis_empty` 误判。
fn strip_trailing_keyword<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let s = s.trim_end();
    if !s.ends_with(kw) {
        return None;
    }
    let before = &s[..s.len() - kw.len()];
    // kw 前须是词边界（空白或行首）；`xis_empty` 不算
    if before.chars().next_back().is_some_and(is_ident_char) {
        return None;
    }
    let head = before.trim();
    if head.is_empty() {
        return None;
    }
    Some(head)
}

/// 在引号外、括号外按词边界找 `kw`，切成 (左, 右)；找不到返回 None。
fn split_infix_keyword<'a>(s: &'a str, kw: &str) -> Option<(&'a str, &'a str)> {
    let mut in_quote = false;
    let mut escaped = false;
    let mut depth = 0i32;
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
        if c == '(' {
            depth += 1;
            continue;
        }
        if c == ')' {
            depth -= 1;
            continue;
        }
        if depth != 0 || !s[i..].starts_with(kw) {
            continue;
        }
        let before_ok = i == 0 || !s[..i].chars().next_back().is_some_and(is_ident_char);
        let after = i + kw.len();
        let after_ok = after >= s.len() || !s[after..].chars().next().is_some_and(is_ident_char);
        if before_ok && after_ok {
            return Some((&s[..i], &s[after..]));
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
    if let Some(inner) = s.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
        // 列表字面量 `["a", "b"]` / `[1, 2]`，用于 `in`（spec §2.6）；不允许多级嵌套
        let mut items = Vec::new();
        for part in split_list_items(inner)? {
            let item = parse_lit(&part)?;
            if matches!(item, Lit::List(_)) {
                return Err("列表项不能是嵌套列表".into());
            }
            items.push(item);
        }
        return Ok(Lit::List(items));
    }
    if s.starts_with('"') {
        let body = s
            .strip_prefix('"')
            .and_then(|x| x.strip_suffix('"'))
            .ok_or_else(|| "字符串字面量未闭合".to_string())?;
        return Ok(Lit::Str(unescape(body)?));
    }
    // Rust 的 f64::from_str 接受 inf / -inf / infinity / NaN，会让 `where: title = infinity`
    // 静默变成数值比较、整表被标「字段类型不符」。这些不是 DSL 的数字字面量，
    // 交给下面的无引号文本分支（v0.4.1）。
    let numeric_candidate = {
        let lower = s.to_ascii_lowercase();
        let stripped = lower.strip_prefix(['-', '+']).unwrap_or(&lower);
        !matches!(stripped, "inf" | "infinity" | "nan")
    };
    if numeric_candidate && let Ok(n) = s.parse::<f64>() {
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

/// 按顶层逗号切分列表项（引号内不切）。
fn split_list_items(inner: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut escaped = false;
    for c in inner.chars() {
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
        if c == ',' && !in_quote {
            let t = cur.trim().to_string();
            if t.is_empty() {
                return Err("列表存在空项".into());
            }
            out.push(t);
            cur = String::new();
            continue;
        }
        cur.push(c);
    }
    if in_quote {
        return Err("引号未闭合".into());
    }
    let t = cur.trim().to_string();
    if !t.is_empty() {
        out.push(t);
    } else if !out.is_empty() {
        return Err("列表存在空项".into());
    }
    if out.is_empty() {
        return Err("列表不能为空".into());
    }
    Ok(out)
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
    let mut out: Vec<String> = Vec::new();
    for item in inner.split(',') {
        let t = item.trim();
        if t.is_empty() {
            continue;
        }
        let field = parse_field(t)?;
        // 重复列去重（保留首次出现序）：`columns: [a, a, b]` 会渲染出两个同名列。
        if !out.contains(&field) {
            out.push(field);
        }
    }
    if out.is_empty() {
        return Err("columns 不能为空列表".into());
    }
    Ok(out)
}

/// 从视图笔记全文抽取 `iris` 查询块（恰好一个）。
/// 返回 (块源码, 结构化错误列表, 块内容起始的 1-based 全文行号)；errors 非空时块源码为空串。
///
/// v0.12.0 S3：行扫描实现迁到 `syntax::iris`（内核与外壳单一实现），这里只做薄包装。
pub fn extract_iris_block(text: &str) -> (String, Vec<String>, usize) {
    let scan = crate::syntax::iris::scan(text);
    match scan.block {
        Some(block) => (block.query, scan.errors, block.content_start_line),
        None => (String::new(), scan.errors, 0),
    }
}

/// 是否 `type: view` 笔记（用于 view_query 的 `NOT_FOUND` 判定）。
///
/// v0.12.0 S3：改由语法模型判定（`view_note` 构造），与内核 IR 单一来源一致；
/// 走带语法模型的解析入口 `syntax::build::parse_document(text, true)`，一次解析，不额外解析。
pub fn is_view_note(text: &str) -> bool {
    crate::syntax::build::parse_document(text, true)
        .syntax
        .as_ref()
        .is_some_and(|s| {
            s.first(crate::syntax::registry::ConstructId::ViewNote)
                .is_some()
        })
}

/// 解析视图笔记全文（frontmatter + iris 块）。
/// `errors` 为结构化查询错误（非空时行集应清空）；`warnings` 为可降级说明（不清行集）。
pub fn parse_view_note(text: &str) -> (ViewSpec, Vec<String>, Vec<String>) {
    let parsed_doc = crate::parser::parse_doc(text);
    let fm = crate::properties::parse_doc_frontmatter(text, &parsed_doc);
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
            row_type: get("row_type"),
            query,
        },
        errors,
        warnings,
    )
}

/// 视图笔记模型（v0.12.15 / B6b）：与 `parse_view_note` 共用同一份 frontmatter 与 `iris`
/// 扫描，另给出块源码 / 行号 / 说明文字。说明文字口径沿用既有外壳行为：去 frontmatter、
/// 去 `iris` 块（含围栏行）、去开头 H1（视图名已在工具行）；其它围栏是正文，不剥。
pub fn view_note_model(text: &str) -> ViewNoteModel {
    let (spec, errors, warnings) = parse_view_note(text);
    let scan = crate::syntax::iris::scan(text);
    // frontmatter 之后的正文（`split_frontmatter` 与 parser 同口径）。
    let body_offset = crate::parser::parse_doc(text).body_offset;
    let iris = scan.block.as_ref().map(|b| {
        // 块总行数（含两行围栏）= 区间内换行数 + 1；开栏行 = 内容首行 - 1。
        let fence_lines = text[b.start_byte..b.end_byte.min(text.len())]
            .matches('\n')
            .count();
        IrisBlockModel {
            query: b.query.clone(),
            start_line: b.content_start_line.saturating_sub(1).max(1),
            end_line: b.content_start_line + fence_lines.saturating_sub(1),
        }
    });
    // 去 iris 块：按字节区间精确切除（闭栏行后的换行一并切除）。
    let body = &text[body_offset.min(text.len())..];
    let explanation_src = match scan.block.as_ref() {
        Some(b) => {
            let s = b.start_byte.saturating_sub(body_offset).min(body.len());
            let mut e = b.end_byte.saturating_sub(body_offset).min(body.len());
            if body[e..].starts_with('\n') {
                e += 1;
            }
            if body[e..].starts_with('\r') {
                e += 1;
            }
            format!("{}{}", &body[..s], &body[e..])
        }
        None => body.to_string(),
    };
    let explanation = strip_leading_h1(&explanation_src);
    ViewNoteModel {
        name: spec.name.unwrap_or_default(),
        layout: spec.layout,
        folder: spec.folder,
        row_type: spec.row_type,
        iris,
        explanation,
        sort: if errors.is_empty() {
            spec.query.sort.clone()
        } else {
            Vec::new()
        },
        errors,
        warnings,
    }
}

/// 去掉开头首个 H1（视图名已在工具行，不重复占位）。只看「首个非空行」：是 H1 才去。
fn strip_leading_h1(body: &str) -> String {
    let lines: Vec<&str> = body.split('\n').collect();
    match lines.iter().position(|l| !l.trim().is_empty()) {
        Some(i) if lines[i].trim_start().starts_with("# ") => {
            let mut out = String::new();
            if i > 0 {
                out.push_str(&lines[..i].join("\n"));
                out.push('\n');
            }
            out.push_str(&lines[i + 1..].join("\n"));
            out.trim().to_string()
        }
        _ => body.trim().to_string(),
    }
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
        Pred::Or(terms) => {
            // 优先级：True > Unknown > False（Kleene or）
            let mut unknown = false;
            for t in terms {
                match eval_pred(t, fields) {
                    Tri::True => return Tri::True,
                    Tri::Unknown => unknown = true,
                    Tri::False => {}
                }
            }
            if unknown { Tri::Unknown } else { Tri::False }
        }
        Pred::Not(inner) => match eval_pred(inner, fields) {
            Tri::True => Tri::False,
            Tri::False => Tri::True,
            Tri::Unknown => Tri::Unknown,
        },
        Pred::Cmp { field, op, lit } => {
            let val = fields.get(field);
            cmp_tri(val, *op, lit)
        }
    }
}

fn cmp_tri(val: Option<&serde_json::Value>, op: CmpOp, lit: &Lit) -> Tri {
    // 缺失字段 = 空值（null）；`null` ≠ `""`（spec v0.29）
    let empty = val.is_none_or(|v| v.is_null());
    if empty {
        return match op {
            CmpOp::Ne => Tri::True,
            CmpOp::IsEmpty => Tri::True,
            CmpOp::IsNotEmpty => Tri::False,
            // =/ordered/contains/starts_with/in 对空值一律假
            _ => Tri::False,
        };
    }
    let v = val.unwrap();
    match op {
        CmpOp::IsEmpty => {
            return if is_empty_value(v) {
                Tri::True
            } else {
                Tri::False
            };
        }
        CmpOp::IsNotEmpty => {
            return if is_empty_value(v) {
                Tri::False
            } else {
                Tri::True
            };
        }
        CmpOp::Contains => return contains_tri(v, lit),
        CmpOp::StartsWith => return starts_with_tri(v, lit),
        CmpOp::In => return in_tri(v, lit),
        _ => {}
    }
    // 数字/布尔同型比较；字符串（含 ISO 日期）按 UTF-8 字节序
    match (v, lit) {
        (serde_json::Value::Number(n), Lit::Num(m)) => tri_cmp(cmp_number(n, *m), op),
        (serde_json::Value::Bool(b), Lit::Bool(m)) => tri_cmp(Some(b.cmp(m)), op),
        (serde_json::Value::String(s), Lit::Str(m)) => {
            tri_cmp(Some(s.as_str().cmp(m.as_str())), op)
        }
        _ => Tri::Unknown, // 类型不符：标错而非丢弃
    }
}

/// 数值比较：值侧是整数时走精确路径。
///
/// `serde_json::Number` 保留 i64/u64 原值，但字面量侧是 f64；直接两边 `as_f64()` 会让
/// `9007199254740993` 与 `9007199254740992` 被判相等（> 2^53 丢精度）。值侧为整数且
/// 字面量是整数值的 f64 时按整数精确比较（v0.4.1）。
///
/// 残留限制：字面量本身 > 2^53 时在 `parse_lit` 就已丢精度，无法在比较层恢复。
fn cmp_number(n: &serde_json::Number, lit: f64) -> Option<std::cmp::Ordering> {
    if lit.is_finite() && lit.fract() == 0.0 {
        if let Some(i) = n.as_i64()
            && lit >= -(2f64.powi(63))
            && lit < 2f64.powi(63)
        {
            return Some(i.cmp(&(lit as i64)));
        }
        if let Some(u) = n.as_u64()
            && lit >= 0.0
            && lit < 2f64.powi(64)
        {
            return Some(u.cmp(&(lit as u64)));
        }
    }
    n.as_f64().and_then(|x| x.partial_cmp(&lit))
}

/// 空值判定：`""` 与 `[]` 为真；数字/布尔非空（spec v0.29）。
fn is_empty_value(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => true,
        serde_json::Value::String(s) => s.is_empty(),
        serde_json::Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

/// `contains`：text 子串；multi_select/note_refs（数组）成员（spec §2.6）。
fn contains_tri(v: &serde_json::Value, lit: &Lit) -> Tri {
    match (v, lit) {
        (serde_json::Value::String(s), Lit::Str(m)) => {
            if s.contains(m.as_str()) {
                Tri::True
            } else {
                Tri::False
            }
        }
        (serde_json::Value::Array(items), Lit::Str(m)) => {
            let hit = items.iter().any(|x| x.as_str() == Some(m.as_str()));
            if hit { Tri::True } else { Tri::False }
        }
        (serde_json::Value::Array(items), Lit::Num(m)) => {
            let hit = items.iter().any(|x| {
                x.as_number()
                    .is_some_and(|n| cmp_number(n, *m) == Some(std::cmp::Ordering::Equal))
            });
            if hit { Tri::True } else { Tri::False }
        }
        (serde_json::Value::Array(items), Lit::Bool(m)) => {
            let hit = items.iter().any(|x| x.as_bool() == Some(*m));
            if hit { Tri::True } else { Tri::False }
        }
        _ => Tri::Unknown,
    }
}

/// `starts_with`：text 前缀。
fn starts_with_tri(v: &serde_json::Value, lit: &Lit) -> Tri {
    match (v, lit) {
        (serde_json::Value::String(s), Lit::Str(m)) => {
            if s.starts_with(m.as_str()) {
                Tri::True
            } else {
                Tri::False
            }
        }
        _ => Tri::Unknown,
    }
}

/// `in`：标量等于列表任一项；数组时任一元素命中。
/// 三值（spec §2.6）：命中真；有类型相容候选但不中假；**无任何类型相容候选 → Unknown**（标错不丢行）。
fn in_tri(v: &serde_json::Value, lit: &Lit) -> Tri {
    let items = match lit {
        Lit::List(items) => items,
        _ => return Tri::Unknown,
    };
    // 0 = 类型不符，1 = 类型相容且相等，2 = 类型相容但不等
    let probe = |x: &serde_json::Value, l: &Lit| -> u8 {
        match (x, l) {
            (serde_json::Value::String(s), Lit::Str(m)) => {
                if s == m {
                    1
                } else {
                    2
                }
            }
            (serde_json::Value::Number(n), Lit::Num(m)) => match cmp_number(n, *m) {
                Some(std::cmp::Ordering::Equal) => 1,
                Some(_) => 2,
                None => 0,
            },
            (serde_json::Value::Bool(b), Lit::Bool(m)) => {
                if b == m {
                    1
                } else {
                    2
                }
            }
            _ => 0,
        }
    };
    let mut any_compatible = false;
    let mut hit = false;
    let mut consider = |x: &serde_json::Value| {
        for l in items {
            match probe(x, l) {
                1 => {
                    hit = true;
                    return;
                }
                2 => any_compatible = true,
                _ => {}
            }
        }
    };
    match v {
        // 空数组是合法值（该行确实没有该成员），不是「类型不符」：判不命中并丢弃。
        // 此前会落到 Unknown → 行被标「字段类型不符」保留，与 contains 的 False 不一致
        // （spec v0.31）。
        serde_json::Value::Array(arr) if arr.is_empty() => return Tri::False,
        serde_json::Value::Array(arr) => arr.iter().for_each(&mut consider),
        other => consider(other),
    }
    if hit {
        Tri::True
    } else if any_compatible {
        Tri::False
    } else {
        Tri::Unknown // 列表无类型相容候选：标错而非丢弃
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
        _ => return Tri::Unknown,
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
        // 整数走精确比较，避免 > 2^53 的值经 f64 丢精度后被判并列（v0.4.1）。
        (serde_json::Value::Number(x), serde_json::Value::Number(y)) => {
            match (x.as_i64(), y.as_i64()) {
                (Some(a), Some(b)) => a.cmp(&b),
                _ => match (x.as_u64(), y.as_u64()) {
                    (Some(a), Some(b)) => a.cmp(&b),
                    _ => x
                        .as_f64()
                        .partial_cmp(&y.as_f64())
                        .unwrap_or(Ordering::Equal),
                },
            }
        }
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
/// epoch 毫秒 → **本地时区**的 `(年, 月, 日, 时, 分, 秒)`（spec v0.31）。
///
/// 此前按 UTC 折算：东八区用户在本地 00:00–08:00 保存的笔记，`modified` 会显示
/// 前一天，`where: modified >= "今天"` 在当天早晨漏掉刚改的文件。
/// Unix 用 `localtime_r`；失败或非 Unix 时回退 UTC。
pub fn epoch_ms_to_local(ms: i64) -> (i64, u32, u32, u32, u32, u32) {
    #[cfg(unix)]
    {
        let secs = ms.div_euclid(1000);
        // SAFETY: localtime_r 只写我们提供的 tm，且 secs 是合法 time_t。
        unsafe {
            let t: libc::time_t = secs as libc::time_t;
            let mut tm: libc::tm = std::mem::zeroed();
            if !libc::localtime_r(&t, &mut tm).is_null() {
                return (
                    tm.tm_year as i64 + 1900,
                    tm.tm_mon as u32 + 1,
                    tm.tm_mday as u32,
                    tm.tm_hour as u32,
                    tm.tm_min as u32,
                    tm.tm_sec as u32,
                );
            }
        }
    }
    // 回退：UTC（Howard Hinnant civil_from_days）
    let days = ms.div_euclid(86_400_000);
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
    let rem = ms.rem_euclid(86_400_000) / 1000;
    (
        y,
        m as u32,
        d as u32,
        (rem / 3600) as u32,
        ((rem % 3600) / 60) as u32,
        (rem % 60) as u32,
    )
}

/// epoch 毫秒 → 本地时区的 `YYYY-MM-DD`（spec §2.6 `created` / `modified`）。
pub fn epoch_ms_to_date(ms: i64) -> String {
    let (y, m, d, _, _, _) = epoch_ms_to_local(ms);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 执行查询：过滤（三值）→ 排序 → 字段投影 → limit。
/// 返回 (行集, truncated)。
pub fn eval_query(query: &Query, rows: &[RowIn]) -> (Vec<RowOut>, bool) {
    // 谓词过滤：真/未知保留，未知标 error；假丢弃。
    // 接受切片而非 Vec：行集以 Arc 缓存（v0.4.1），按值传入会迫使整份深拷贝。
    let mut kept: Vec<(&RowIn, Option<String>)> = Vec::new();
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
        // v0.11.8：按引用比较，不再每比较一次深拷贝两个 `serde_json::Value`。
        //
        // 此前 `.cloned()` 对 `String` 是一次堆分配 + memcpy，对 `Array`（`tags` /
        // `note_refs` / `backlinks`）是整个 `Vec<Value>` 克隆。`sort_by` 是稳定归并排序，
        // 20k 行约 28.6 万次比较 × 2 次克隆 ≈ 57 万次分配；按 `backlinks` 排序时每次比较
        // 克隆整个数组。`cmp_sort` 本就收 `&Value`，克隆是纯浪费。
        kept.sort_by(|a, b| {
            for (field, desc) in sort {
                let va = a.0.fields.get(field);
                let vb = b.0.fields.get(field);
                // 字段缺失与字段值为 null 同等待遇（与原 `.unwrap_or(Null)` 语义一致）。
                let va_null = va.is_none_or(|v| v.is_null());
                let vb_null = vb.is_none_or(|v| v.is_null());
                let ord = match (va_null, vb_null) {
                    (true, true) => std::cmp::Ordering::Equal,
                    // 缺失值恒在尾部，不随 asc/desc 翻转（spec v0.31）：
                    // `sort: rating asc` 不应把没有 rating 的笔记顶到表头。
                    (true, false) => std::cmp::Ordering::Greater,
                    (false, true) => std::cmp::Ordering::Less,
                    (false, false) => {
                        // 两分支已排除缺失/为 null，故此处两者都存在且非 null。
                        let (Some(va), Some(vb)) = (va, vb) else {
                            unreachable!("va_null/vb_null 为 false 蕴含字段存在且非 null")
                        };
                        let o = cmp_sort(va, vb);
                        if *desc { o.reverse() } else { o }
                    }
                };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            a.0.path.cmp(&b.0.path)
        });
    }

    // 投影：columns ∪ where ∪ sort ∪ group 涉及字段（缺失以 null 出现）
    // group 必须进投影：看板靠 rows[i].fields[group] 分组，漏掉会让整列塌成「未分组」
    // （spec v0.31 / ADR-0015）。
    let mut wanted: Vec<String> = Vec::new();
    if let Some(cols) = &query.columns {
        for c in cols {
            if !wanted.contains(c) {
                wanted.push(c.clone());
            }
        }
    }
    if let Some(pred) = &query.pred {
        collect_pred_fields(pred, &mut wanted);
    }
    for (f, _) in &query.sort {
        if !wanted.contains(f) {
            wanted.push(f.clone());
        }
    }
    if let Some(g) = &query.group
        && !wanted.contains(g)
    {
        wanted.push(g.clone());
    }
    let mut truncated = false;
    if let Some(limit) = query.limit
        && kept.len() > limit
    {
        kept.truncate(limit);
        truncated = true;
    }
    // v0.11.8：无 `limit` 子句时的服务端 5000 行上限**在投影之前**截断。
    //
    // 此前 `session.rs` 在 `eval_query` 返回**之后**才 `out_rows.truncate(MAX_VIEW_ROWS)`
    // ——而 `eval_query` 此时已经把每一条命中行投影成 `RowOut`（`columns` 缺省时还是整个
    // `BTreeMap` 深拷贝）。20k 命中时为交付 5000 行先建 20000 个 `RowOut`，`RowIn` 与
    // `RowOut` 同时存活。实测 20k 无 limit 的 p95 是 limit:200 形态的 4 倍。
    //
    // `session.rs` 的后置截断保留为防御（理论上不再触发）。
    if query.limit.is_none() && kept.len() > MAX_VIEW_ROWS {
        kept.truncate(MAX_VIEW_ROWS);
        truncated = true;
    }
    let rows: Vec<RowOut> = kept
        .into_iter()
        .map(|(row, error)| {
            // 有 columns 时直接按 wanted 投影，不先整表克隆（行集可能是 Arc 缓存的共享数据）。
            let mut fields = if query.columns.is_none() {
                // 缺省 columns：保留全部行字段（列由 UI 并集）
                row.fields.clone()
            } else {
                let mut projected = BTreeMap::new();
                for f in &wanted {
                    projected.insert(
                        f.clone(),
                        row.fields
                            .get(f)
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    );
                }
                projected
            };
            // 确保 where/sort/group 字段即使无 columns 也可见（冻结形状要求）
            for f in &wanted {
                fields.entry(f.clone()).or_insert(serde_json::Value::Null);
            }
            RowOut {
                path: row.path.clone(),
                fields,
                error,
            }
        })
        .collect();
    (rows, truncated)
}

fn collect_pred_fields(pred: &Pred, out: &mut Vec<String>) {
    match pred {
        Pred::And(terms) | Pred::Or(terms) => {
            for t in terms {
                collect_pred_fields(t, out);
            }
        }
        Pred::Not(inner) => collect_pred_fields(inner, out),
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

    const VIEW: &str = "---\ntype: view\nlayout: table\nfolder: 文献\nrow_type: source\n---\n\n# 文献库\n\n```iris\nwhere: type = \"source\"\nsort: rating desc\n```\n\n评分 ≥4 的文献。\n";

    #[test]
    fn note_model_exposes_iris_block_explanation_and_sort() {
        let m = view_note_model(VIEW);
        assert_eq!(m.name, "");
        assert_eq!(m.layout, Layout::Table);
        assert_eq!(m.folder.as_deref(), Some("文献"));
        assert_eq!(m.row_type.as_deref(), Some("source"));
        let iris = m.iris.expect("iris block");
        assert_eq!(iris.query, "where: type = \"source\"\nsort: rating desc");
        // 行号 1-based 绝对：frontmatter 6 行 + 空行 + H1 + 空行 → 开栏在第 10 行。
        assert_eq!(iris.start_line, 10, "开栏行 1-based");
        assert_eq!(iris.end_line, 13, "闭栏行 1-based");
        assert_eq!(m.explanation, "评分 ≥4 的文献。", "去 H1、去 iris 块");
        assert_eq!(m.sort, vec![("rating".to_string(), true)]);
        assert!(m.errors.is_empty());
    }

    #[test]
    fn note_model_tilde_fence_and_leading_h1_only() {
        let m =
            view_note_model("---\ntype: view\n---\n\n~~~iris\nwhere: a = 1\n~~~\n\n# 标题\n正文");
        assert!(m.iris.is_some(), "~~~ 是合法围栏");
        // 口径与 v0.12.14 之前的外壳一致：去 H1 看的是「去块之后」正文的首个非空行。
        assert_eq!(m.explanation, "正文", "去块后开头若是 H1 则去（既有口径）");
    }

    #[test]
    fn note_model_multiple_blocks_is_error_not_first_block() {
        let m = view_note_model(
            "---\ntype: view\n---\n```iris\nwhere: a = 1\n```\n说明\n```iris\nwhere: b = 2\n```\n",
        );
        assert!(m.iris.is_none(), "多块不取第一块");
        assert!(!m.errors.is_empty());
        assert!(m.sort.is_empty());
    }

    #[test]
    fn note_model_missing_block_and_empty_block() {
        let none = view_note_model("---\ntype: view\n---\n只有说明。\n");
        assert!(none.iris.is_none());
        assert!(!none.errors.is_empty(), "缺块是结构化错误");
        assert_eq!(none.explanation, "只有说明。");
        let empty = view_note_model("---\ntype: view\n---\n```iris\n```\n说明\n");
        assert!(empty.iris.is_some());
        assert_eq!(empty.iris.unwrap().query, "");
        assert!(empty.errors.is_empty(), "空块合法");
    }

    #[test]
    fn note_model_other_fences_stay_in_explanation() {
        let m = view_note_model(
            "---\ntype: view\n---\n```iris\nwhere: a = 1\n```\n\n```ts\nconst a = 1\n```\n",
        );
        assert_eq!(m.explanation, "```ts\nconst a = 1\n```");
    }

    #[test]
    fn note_model_query_syntax_error_clears_sort() {
        let m = view_note_model(
            "---\ntype: view\n---\n```iris\nsort: rating desc\nwhere: type ==\n```\n",
        );
        assert!(!m.errors.is_empty());
        assert!(m.sort.is_empty(), "解析失败不暴露半截 sort");
    }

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
        let (out, _) = eval_query(&q, &rows);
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
        let (out, _) = eval_query(&q, &rows);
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
        let (out, _) = eval_query(&q, &rows);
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
        let (out, truncated) = eval_query(&q, &rows);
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
    fn parse_query_v05_operators_and_bad_syntax() {
        // DSL v0.5 全量：contains/starts_with/is_empty/is_not_empty/in、not/or/括号
        let q = parse_query("where: tags contains \"x\"", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::Cmp {
                field: "tags".into(),
                op: CmpOp::Contains,
                lit: Lit::Str("x".into()),
            })
        );
        let q = parse_query("where: title starts_with \"前\"", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::Cmp {
                field: "title".into(),
                op: CmpOp::StartsWith,
                lit: Lit::Str("前".into()),
            })
        );
        let q = parse_query("where: 备注 is_empty", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::Cmp {
                field: "备注".into(),
                op: CmpOp::IsEmpty,
                lit: Lit::List(Vec::new()),
            })
        );
        let q = parse_query("where: 备注 is_not_empty", 1).unwrap();
        assert!(matches!(
            q.pred,
            Some(Pred::Cmp {
                op: CmpOp::IsNotEmpty,
                ..
            })
        ));
        let q = parse_query("where: status in [\"待读\", \"在读\"]", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::Cmp {
                field: "status".into(),
                op: CmpOp::In,
                lit: Lit::List(vec![Lit::Str("待读".into()), Lit::Str("在读".into())]),
            })
        );
        // 坏语法仍结构化报错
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
        assert!(
            parse_query("where: status in \"x\"", 1)
                .unwrap_err()
                .contains("列表")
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
    fn parse_query_not_or_parens_precedence() {
        // not > and > or；括号可分组
        let q = parse_query("where: not a = 1 and b = 2", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::And(vec![
                Pred::Not(Box::new(Pred::Cmp {
                    field: "a".into(),
                    op: CmpOp::Eq,
                    lit: Lit::Num(1.0),
                })),
                Pred::Cmp {
                    field: "b".into(),
                    op: CmpOp::Eq,
                    lit: Lit::Num(2.0),
                },
            ]))
        );
        let q = parse_query("where: a = 1 or b = 2 and c = 3", 1).unwrap();
        // a = 1 or (b = 2 and c = 3)
        assert_eq!(
            q.pred,
            Some(Pred::Or(vec![
                Pred::Cmp {
                    field: "a".into(),
                    op: CmpOp::Eq,
                    lit: Lit::Num(1.0),
                },
                Pred::And(vec![
                    Pred::Cmp {
                        field: "b".into(),
                        op: CmpOp::Eq,
                        lit: Lit::Num(2.0),
                    },
                    Pred::Cmp {
                        field: "c".into(),
                        op: CmpOp::Eq,
                        lit: Lit::Num(3.0),
                    },
                ]),
            ]))
        );
        let q = parse_query("where: (a = 1 or b = 2) and c = 3", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::And(vec![
                Pred::Or(vec![
                    Pred::Cmp {
                        field: "a".into(),
                        op: CmpOp::Eq,
                        lit: Lit::Num(1.0),
                    },
                    Pred::Cmp {
                        field: "b".into(),
                        op: CmpOp::Eq,
                        lit: Lit::Num(2.0),
                    },
                ]),
                Pred::Cmp {
                    field: "c".into(),
                    op: CmpOp::Eq,
                    lit: Lit::Num(3.0),
                },
            ]))
        );
        // 句首 not + 括号
        let q = parse_query("where: not (a = 1 or b = 2)", 1).unwrap();
        assert!(matches!(q.pred, Some(Pred::Not(_))));
    }

    #[test]
    fn parse_query_edge_cases() {
        // 全角空格（U+3000）分隔的 and/or 不得错位跳词
        let q = parse_query("where: a = 1 and\u{3000}b = 2", 1).unwrap();
        let Some(Pred::And(terms)) = q.pred else {
            panic!("应是 and 链：{q:?}");
        };
        assert_eq!(terms.len(), 2);
        let q = parse_query("where: a = 1 or\u{3000}b = 2", 1).unwrap();
        assert!(matches!(q.pred, Some(Pred::Or(_))));
        // 双重否定
        let q = parse_query("where: not not a = 1", 1).unwrap();
        assert!(matches!(q.pred, Some(Pred::Not(_))));
        // not 紧邻括号
        let q = parse_query("where: not(a = 1)", 1).unwrap();
        assert!(matches!(q.pred, Some(Pred::Not(_))));
        // 括号不配对
        assert!(
            parse_query("where: (a = 1", 1)
                .unwrap_err()
                .contains("括号")
        );
        assert!(
            parse_query("where: a = 1)", 1)
                .unwrap_err()
                .contains("括号")
        );
        // in 数字列表
        let q = parse_query("where: year in [2019, 2020]", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::Cmp {
                field: "year".into(),
                op: CmpOp::In,
                lit: Lit::List(vec![Lit::Num(2019.0), Lit::Num(2020.0)]),
            })
        );
        // 列表项内引号含逗号不切分
        let q = parse_query("where: title in [\"a, b\", \"c\"]", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::Cmp {
                field: "title".into(),
                op: CmpOp::In,
                lit: Lit::List(vec![Lit::Str("a, b".into()), Lit::Str("c".into())]),
            })
        );
        // in 右值非列表
        assert!(
            parse_query("where: a in 1", 1)
                .unwrap_err()
                .contains("列表")
        );
        // 空列表
        assert!(parse_query("where: a in []", 1).is_err());
        // `xis_empty` 不是 is_empty
        assert!(parse_query("where: xis_empty", 1).is_err());
        // `f = is_empty` 是字面量比较，不被后缀劫持
        let q = parse_query("where: f = is_empty", 1).unwrap();
        assert_eq!(
            q.pred,
            Some(Pred::Cmp {
                field: "f".into(),
                op: CmpOp::Eq,
                lit: Lit::Str("is_empty".into()),
            })
        );
        // 列表右值只允许 `in`；contains/比较符拒绝列表；禁止嵌套列表
        assert!(
            parse_query("where: tags contains [\"a\"]", 1)
                .unwrap_err()
                .contains("标量")
        );
        assert!(
            parse_query("where: a = [1]", 1)
                .unwrap_err()
                .contains("标量")
        );
        assert!(
            parse_query("where: a in [[1]]", 1)
                .unwrap_err()
                .contains("嵌套")
        );
    }

    #[test]
    fn parse_query_depth_limit_and_in_type_mismatch() {
        // 递归深度上限：结构化报错，不栈溢出
        let deep = format!("where: {}a = 1", "not ".repeat(200));
        assert!(
            parse_query(&deep, 1).unwrap_err().contains("嵌套过深"),
            "not 链应报嵌套过深"
        );
        let deep = format!("where: {}a = 1{}", "(".repeat(200), ")".repeat(200));
        assert!(
            parse_query(&deep, 1).unwrap_err().contains("嵌套过深"),
            "括号链应报嵌套过深"
        );
        // `in` 类型不符 → Unknown 保留标错，不丢行（spec §2.6）
        let rows = vec![RowIn {
            path: "a.md".into(),
            fields: fields(&[("status", "待读".into())]),
        }];
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "status".into(),
                op: CmpOp::In,
                lit: Lit::List(vec![Lit::Num(1.0), Lit::Num(2.0)]),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let (out, _) = eval_query(&q, &rows);
        assert_eq!(out.len(), 1, "类型不符不得丢行");
        assert_eq!(out[0].error.as_deref(), Some("字段类型不符"));
    }

    #[test]
    fn eval_dates_and_contains_missing() {
        // created/modified 为 YYYY-MM-DD 字符串，字节序即日期序
        let rows = vec![
            RowIn {
                path: "new.md".into(),
                fields: fields(&[("created", "2024-06-01".into())]),
            },
            RowIn {
                path: "old.md".into(),
                fields: fields(&[("created", "2019-01-02".into())]),
            },
        ];
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "created".into(),
                op: CmpOp::Ge,
                lit: Lit::Str("2020-01-01".into()),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let (out, _) = eval_query(&q, &rows);
        assert_eq!(
            out.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["new.md"]
        );
        // contains 对缺失字段为假；is_empty 对缺失为真
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "tags".into(),
                op: CmpOp::Contains,
                lit: Lit::Str("x".into()),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let (out, _) = eval_query(&q, &rows);
        assert!(out.is_empty());
        let q = Query {
            pred: Some(Pred::Cmp {
                field: "tags".into(),
                op: CmpOp::IsEmpty,
                lit: Lit::List(Vec::new()),
            }),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let (out, _) = eval_query(&q, &rows);
        assert_eq!(out.len(), 2);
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
        let (out, _) = eval_query(&q, &rows);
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
        let (out, _) = eval_query(&q, &rows);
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
        let (out, _) = eval_query(&q, &rows);
        let paths: Vec<&str> = out.iter().map(|r| r.path.as_str()).collect();
        // 真 + 未知保留（默认 path 升序），假/缺失丢弃（缺失有序比较为假）
        assert_eq!(paths, vec!["bad.md", "ok.md"]);
        let bad = out.iter().find(|r| r.path == "bad.md").unwrap();
        let ok = out.iter().find(|r| r.path == "ok.md").unwrap();
        assert_eq!(bad.error.as_deref(), Some("字段类型不符"));
        assert!(ok.error.is_none());
    }

    #[test]
    fn eval_contains_starts_with_empty_in() {
        let rows = vec![
            RowIn {
                path: "a.md".into(),
                fields: fields(&[
                    ("title", "深度学习综述".into()),
                    ("tags", serde_json::json!(["综述", "注意力"])),
                    ("advisor", "mentor.md".into()),
                ]),
            },
            RowIn {
                path: "b.md".into(),
                fields: fields(&[
                    ("title", "图神经网络".into()),
                    ("tags", serde_json::json!(["图"])),
                ]),
            },
            RowIn {
                path: "c.md".into(),
                fields: BTreeMap::new(),
            },
        ];
        let run = |pred: Pred| {
            let q = Query {
                pred: Some(pred),
                sort: Vec::new(),
                columns: None,
                limit: None,
                group: None,
            };
            let (out, _) = eval_query(&q, &rows);
            out.iter().map(|r| r.path.clone()).collect::<Vec<_>>()
        };
        // contains：text 子串
        assert_eq!(
            run(Pred::Cmp {
                field: "title".into(),
                op: CmpOp::Contains,
                lit: Lit::Str("学习".into()),
            }),
            vec!["a.md"]
        );
        // contains：multi_select 成员
        assert_eq!(
            run(Pred::Cmp {
                field: "tags".into(),
                op: CmpOp::Contains,
                lit: Lit::Str("注意力".into()),
            }),
            vec!["a.md"]
        );
        // starts_with：前缀
        assert_eq!(
            run(Pred::Cmp {
                field: "title".into(),
                op: CmpOp::StartsWith,
                lit: Lit::Str("图".into()),
            }),
            vec!["b.md"]
        );
        // is_empty / is_not_empty（缺失为空）
        assert_eq!(
            run(Pred::Cmp {
                field: "advisor".into(),
                op: CmpOp::IsEmpty,
                lit: Lit::List(Vec::new()),
            }),
            vec!["b.md", "c.md"]
        );
        assert_eq!(
            run(Pred::Cmp {
                field: "advisor".into(),
                op: CmpOp::IsNotEmpty,
                lit: Lit::List(Vec::new()),
            }),
            vec!["a.md"]
        );
        // in：标量列表
        assert_eq!(
            run(Pred::Cmp {
                field: "title".into(),
                op: CmpOp::In,
                lit: Lit::List(vec![Lit::Str("图神经网络".into()), Lit::Str("无".into())]),
            }),
            vec!["b.md"]
        );
        // in：数组字段任一元素命中
        assert_eq!(
            run(Pred::Cmp {
                field: "tags".into(),
                op: CmpOp::In,
                lit: Lit::List(vec![Lit::Str("注意力".into())]),
            }),
            vec!["a.md"]
        );
    }

    #[test]
    fn eval_or_not_three_valued() {
        let rows = vec![
            RowIn {
                path: "num.md".into(),
                fields: fields(&[("rating", serde_json::Value::from(5.0))]),
            },
            RowIn {
                path: "str.md".into(),
                fields: fields(&[("rating", serde_json::Value::from("x"))]),
            },
            RowIn {
                path: "miss.md".into(),
                fields: BTreeMap::new(),
            },
        ];
        let q = Query {
            // rating = 5 or rating = 2 → num 真；str 未知 or 假 = 未知；miss 假 or 假 = 假
            pred: Some(Pred::Or(vec![
                Pred::Cmp {
                    field: "rating".into(),
                    op: CmpOp::Eq,
                    lit: Lit::Num(5.0),
                },
                Pred::Cmp {
                    field: "rating".into(),
                    op: CmpOp::Eq,
                    lit: Lit::Num(2.0),
                },
            ])),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let (out, _) = eval_query(&q, &rows);
        let paths: Vec<&str> = out.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(paths, vec!["num.md", "str.md"]);
        assert_eq!(
            out.iter().find(|r| r.path == "str.md").unwrap().error,
            Some("字段类型不符".into())
        );

        // not：真/假翻转，未知保持
        let q = Query {
            pred: Some(Pred::Not(Box::new(Pred::Cmp {
                field: "rating".into(),
                op: CmpOp::Eq,
                lit: Lit::Num(5.0),
            }))),
            sort: Vec::new(),
            columns: None,
            limit: None,
            group: None,
        };
        let (out, _) = eval_query(&q, &rows);
        let paths: Vec<&str> = out.iter().map(|r| r.path.as_str()).collect();
        // not True=False 丢弃 num；not Unknown=Unknown 保留 str；not False=True 保留 miss
        assert_eq!(paths, vec!["miss.md", "str.md"]);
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
        let (out, truncated) = eval_query(&q, &rows);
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

    /// v0.4.1：`in` 对空数组判不命中（False），不再标「字段类型不符」。
    #[test]
    fn in_on_empty_array_is_false_not_unknown() {
        let q = parse_query("where: tags in [\"x\"]\n", 1).unwrap();
        let mut row = BTreeMap::new();
        row.insert("tags".to_string(), serde_json::json!([]));
        assert_eq!(eval_pred(q.pred.as_ref().unwrap(), &row), Tri::False);
        // contains 口径一致
        let q2 = parse_query("where: tags contains \"x\"\n", 1).unwrap();
        assert_eq!(eval_pred(q2.pred.as_ref().unwrap(), &row), Tri::False);
        // 非空数组仍按成员判断
        let mut row2 = BTreeMap::new();
        row2.insert("tags".to_string(), serde_json::json!(["x", "y"]));
        assert_eq!(eval_pred(q.pred.as_ref().unwrap(), &row2), Tri::True);
    }

    /// v0.4.1：字段名与算子同名时仍可查询（`contains` / `in` / `starts_with` 是合法属性键）。
    #[test]
    fn field_named_like_operator_is_queryable() {
        for (src, field) in [
            ("where: contains = \"x\"\n", "contains"),
            ("where: in = \"x\"\n", "in"),
            ("where: starts_with = \"x\"\n", "starts_with"),
        ] {
            let q = parse_query(src, 1).unwrap_or_else(|e| panic!("{src} 应可解析：{e}"));
            match q.pred.as_ref().unwrap() {
                Pred::Cmp { field: f, op, .. } => {
                    assert_eq!(f, field, "{src}");
                    assert_eq!(*op, CmpOp::Eq, "{src}");
                }
                other => panic!("{src} 应为比较谓词，实际 {other:?}"),
            }
        }
    }

    /// v0.4.1：`inf` / `nan` / `infinity` 不是数字字面量，按无引号文本处理。
    #[test]
    fn inf_and_nan_are_not_numeric_literals() {
        for src in [
            "where: rating > inf\n",
            "where: title = nan\n",
            "where: title = infinity\n",
            "where: title = NaN\n",
        ] {
            let q = parse_query(src, 1).unwrap_or_else(|e| panic!("{src} 应可解析：{e}"));
            match q.pred.as_ref().unwrap() {
                Pred::Cmp { lit, .. } => {
                    assert!(
                        matches!(lit, Lit::Str(_)),
                        "{src} 应为字符串字面量，实际 {lit:?}"
                    )
                }
                other => panic!("{src}：{other:?}"),
            }
        }
        // 真正的数字仍解析为 Num
        let q = parse_query("where: rating > 4\n", 1).unwrap();
        assert!(matches!(
            q.pred.as_ref().unwrap(),
            Pred::Cmp {
                lit: Lit::Num(_),
                ..
            }
        ));
    }

    /// v0.4.1：值侧整数走精确比较，> 2^53 不再被判相等。
    #[test]
    fn large_integers_compare_exactly() {
        let q = parse_query("where: id = 9007199254740992\n", 1).unwrap();
        let mut row = BTreeMap::new();
        row.insert("id".to_string(), serde_json::json!(9007199254740993i64));
        assert_eq!(
            eval_pred(q.pred.as_ref().unwrap(), &row),
            Tri::False,
            "9007199254740993 不应等于 9007199254740992"
        );
        let mut row2 = BTreeMap::new();
        row2.insert("id".to_string(), serde_json::json!(9007199254740992i64));
        assert_eq!(eval_pred(q.pred.as_ref().unwrap(), &row2), Tri::True);
    }

    /// v0.4.1：查询块与 `and`/`or` 链有硬上限，长谓词不再能打爆同步 IPC。
    #[test]
    fn oversized_query_is_rejected() {
        let big = "x".repeat(MAX_QUERY_BYTES + 1);
        let err = parse_query(&format!("where: a = \"{big}\"\n"), 1).unwrap_err();
        assert!(err.contains("上限"), "{err}");

        let terms = (0..MAX_PRED_TERMS + 1)
            .map(|i| format!("f{i} = 1"))
            .collect::<Vec<_>>()
            .join(" and ");
        let err = parse_query(&format!("where: {terms}\n"), 1).unwrap_err();
        assert!(err.contains("上限"), "{err}");
    }

    /// v0.4.1：`split_keyword` 线性扫描后，长 `or` 链不再退化（回归护栏）。
    #[test]
    fn long_or_chain_parses_quickly() {
        let terms = (0..400)
            .map(|i| format!("f{i} = {i}"))
            .collect::<Vec<_>>()
            .join(" or ");
        let started = std::time::Instant::now();
        let q = parse_query(&format!("where: {terms}\n"), 1).unwrap();
        assert!(
            started.elapsed() < std::time::Duration::from_millis(500),
            "400 项 or 链解析耗时 {:?}",
            started.elapsed()
        );
        assert!(matches!(q.pred.as_ref().unwrap(), Pred::Or(_)));
    }

    /// v0.4.1：排序缺失值恒在尾部，不随 asc/desc 翻转（spec v0.31）。
    #[test]
    fn missing_values_sort_last_in_both_directions() {
        fn row(path: &str, rating: Option<f64>) -> RowIn {
            let mut fields = BTreeMap::new();
            if let Some(r) = rating {
                fields.insert("rating".to_string(), serde_json::json!(r));
            }
            RowIn {
                path: path.to_string(),
                fields,
            }
        }
        let rows = vec![
            row("a.md", None),
            row("b.md", Some(3.0)),
            row("c.md", Some(5.0)),
        ];
        for (src, expect) in [
            (
                "where: rating > 0\nsort: rating asc\n",
                vec!["b.md", "c.md", "a.md"],
            ),
            (
                "where: rating > 0\nsort: rating desc\n",
                vec!["c.md", "b.md", "a.md"],
            ),
        ] {
            let q = parse_query(src, 1).unwrap();
            // where 会把 a.md（rating 缺失）丢掉，这里直接测排序：改用无 where 的查询
            let q = if q.pred.is_some() {
                parse_query(src.replace("where: rating > 0\n", "").as_str(), 1).unwrap()
            } else {
                q
            };
            let (out, _) = eval_query(&q, &rows);
            let got: Vec<&str> = out.iter().map(|r| r.path.as_str()).collect();
            assert_eq!(got, expect, "{src}");
        }
    }

    /// v0.4.1：`created` / `modified` 按本地时区折算（spec v0.31），不再是 UTC。
    ///
    /// 本地偏移依运行环境而定（CI 可能是 UTC），因此这里断言「格式正确 + 与
    /// `epoch_ms_to_local` 一致 + UTC 折算在跨日边界上确实可能不同」，
    /// 而不硬编码某个时区的具体日期。
    #[test]
    fn epoch_ms_to_date_uses_local_timezone() {
        for ms in [0i64, 1_793_851_800_000, 1_793_913_600_000] {
            let s = epoch_ms_to_date(ms);
            assert_eq!(s.len(), 10, "{s}");
            assert_eq!(&s[4..5], "-", "{s}");
            assert_eq!(&s[7..8], "-", "{s}");
            let (y, m, d, _, _, _) = epoch_ms_to_local(ms);
            assert_eq!(s, format!("{y:04}-{m:02}-{d:02}"));
        }
        // 跨日边界：UTC 00:30 与 UTC 23:30 在非零偏移下至少有一个会跨日。
        let a = epoch_ms_to_date(1_793_851_800_000);
        let b = epoch_ms_to_date(1_793_851_800_000 + 23 * 3600 * 1000);
        assert_ne!(a, b, "相隔 23 小时必然跨日：{a} vs {b}");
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
        ViewNoteModel::export_all_to(&dir).unwrap();
        IrisBlockModel::export_all_to(&dir).unwrap();
    }
}
