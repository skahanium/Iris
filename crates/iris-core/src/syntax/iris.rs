//! `iris` 查询块识别（spec §2.6 三形态）。
//!
//! S3 起是**内核与外壳共用的单一扫描实现**：`view.rs` 的 `extract_iris_block` 只是本模块的
//! 薄包装，避免两处行扫描各写一套（A53）。
//!
//! 口径（v0.12.0 收口，对齐 spec §2.6）：**顶层**围栏代码块，info string（trim 后）为
//! `iris`，围栏字符可为反引号或 `~`（GFM 合法形态），全文恰好一个；空块合法。
//! 非顶层（引用块内）与**位于其它围栏代码块内部**的 ````iris``` 一律不认
//! （后者是文档里写 iris 语法示例的常见写法，旧实现会误判成查询块）。
//!
//! 已知残余：列表项内的围栏（缩进 ≤3、无 `>` 前缀）无法在纯文本扫描里与顶层围栏区分，
//! 仍按顶层处理；区分需要块级上下文，v0.12.1 编辑器接入 IR 后由语法树裁定。

/// 一个合法的 `iris` 查询块。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrisQueryBlock {
    /// 块源码（行间以 `\n` 连接，尾部无换行）。
    pub query: String,
    /// 开围栏行首字节。
    pub start_byte: usize,
    /// 闭合围栏行末字节（不含换行）。
    pub end_byte: usize,
    /// 块内容起始的 1-based 全文行号。
    pub content_start_line: usize,
}

/// 扫描结果：`block` 为 `None` 时 `errors` 必非空。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrisScan {
    pub block: Option<IrisQueryBlock>,
    pub errors: Vec<String>,
}

/// 一行围栏（开栏或闭栏）的解析结果。
struct FenceLine {
    /// 围栏字符（` 或 ~）。
    ch: u8,
    /// 围栏 run 长度（≥ 3）。
    run: usize,
    /// 围栏之后的 info string（未 trim）。
    info: String,
    /// 是否顶层（无 `>` 引用前缀，且缩进 ≤ 3）。
    top_level: bool,
}

/// 解析一行是否为围栏。缩进 ≥ 4（缩进代码块）与列表标记行都不算围栏。
fn parse_fence_line(line: &str) -> Option<FenceLine> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut indent = 0usize;
    let mut in_quote = false;
    loop {
        match bytes.get(i) {
            Some(b'>') => {
                in_quote = true;
                i += 1;
                while bytes.get(i) == Some(&b' ') {
                    i += 1;
                }
                indent = 0;
            }
            Some(b' ') if indent < 3 => {
                i += 1;
                indent += 1;
            }
            _ => break,
        }
    }
    let ch = *bytes.get(i)?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let mut run = 0usize;
    while bytes.get(i + run) == Some(&ch) {
        run += 1;
    }
    if run < 3 {
        return None;
    }
    Some(FenceLine {
        ch,
        run,
        info: line[i + run..].to_string(),
        top_level: !in_quote,
    })
}

/// 闭栏判据：同字符、run ≥ 开栏、且围栏后只有空白。
fn closes(f: &FenceLine, ch: u8, run: usize) -> bool {
    f.ch == ch && f.run >= run && f.info.trim().is_empty()
}

/// 扫描全文，抽取恰好一个 `iris` 块。
pub fn scan(text: &str) -> IrisScan {
    let mut blocks: Vec<IrisQueryBlock> = Vec::new();
    // 当前打开的 iris 块：(内容行, 开栏行首, 内容起始行号, 围栏字符, run)
    let mut cur: Option<(Vec<String>, usize, usize, u8, usize)> = None;
    // 其它围栏代码块：跳过其内容，避免把代码示例里的 ````iris``` 误判为查询块
    let mut code_fence: Option<(u8, usize)> = None;

    let mut offset = 0usize;
    for (idx, raw_line) in text.split_inclusive('\n').enumerate() {
        let line_no = idx + 1;
        let stripped = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let line = stripped.strip_suffix('\r').unwrap_or(stripped);
        let line_start = offset;
        offset += raw_line.len();

        // iris 块内：只认闭合围栏，其余按内容原样累积
        if let Some((lines, start_byte, content_start_line, ch, run)) = cur.as_mut() {
            if let Some(f) = parse_fence_line(line)
                && closes(&f, *ch, *run)
            {
                blocks.push(IrisQueryBlock {
                    query: lines.join("\n"),
                    start_byte: *start_byte,
                    end_byte: line_start + line.len(),
                    content_start_line: *content_start_line,
                });
                cur = None;
                continue;
            }
            lines.push(line.to_string());
            continue;
        }

        // 其它围栏内：只认闭合围栏
        if let Some((ch, run)) = code_fence {
            if let Some(f) = parse_fence_line(line)
                && closes(&f, ch, run)
            {
                code_fence = None;
            }
            continue;
        }

        // 顶层围栏开栏
        let Some(f) = parse_fence_line(line) else {
            continue;
        };
        if f.top_level && f.info.trim() == "iris" {
            if !blocks.is_empty() {
                return IrisScan {
                    block: None,
                    errors: vec!["存在多个 iris 查询块".into()],
                };
            }
            cur = Some((Vec::new(), line_start, line_no + 1, f.ch, f.run));
        } else {
            code_fence = Some((f.ch, f.run));
        }
    }

    if cur.is_some() {
        return IrisScan {
            block: None,
            errors: vec!["iris 查询块未闭合".into()],
        };
    }
    match blocks.len() {
        0 => IrisScan {
            block: None,
            errors: vec!["缺少 iris 查询块".into()],
        },
        1 => IrisScan {
            block: blocks.pop(),
            errors: Vec::new(),
        },
        _ => IrisScan {
            block: None,
            errors: vec!["存在多个 iris 查询块".into()],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_single_block_with_offsets() {
        let text = "---\ntype: view\n---\n\n```iris\nwhere: a = 1\n```\n\n说明\n";
        let scan = scan(text);
        assert!(scan.errors.is_empty());
        let block = scan.block.unwrap();
        assert_eq!(block.query, "where: a = 1");
        assert_eq!(block.content_start_line, 6);
        assert_eq!(
            &text[block.start_byte..block.end_byte],
            "```iris\nwhere: a = 1\n```"
        );
    }

    #[test]
    fn reports_missing_multiple_and_unclosed() {
        assert_eq!(scan("no block").errors, vec!["缺少 iris 查询块"]);
        let two = scan("```iris\na: 1\n```\n```iris\nb: 2\n```\n");
        assert_eq!(two.errors, vec!["存在多个 iris 查询块"]);
        assert_eq!(scan("```iris\na: 1\n").errors, vec!["iris 查询块未闭合"]);
    }

    #[test]
    fn tolerates_crlf() {
        let block = scan("```iris\r\nwhere: a = 1\r\n```\r\n").block.unwrap();
        assert_eq!(block.query, "where: a = 1");
    }

    /// spec §2.6：info string trim 后为 `iris`、围栏字符可为 `~`、空块合法。
    #[test]
    fn accepts_tilde_fence_spaced_info_and_empty_block() {
        let tilde = scan("~~~iris\nwhere: a = 1\n~~~\n").block.unwrap();
        assert_eq!(tilde.query, "where: a = 1");
        let spaced = scan("``` iris \nwhere: a = 1\n```\n").block.unwrap();
        assert_eq!(spaced.query, "where: a = 1");
        let empty = scan("```iris\n```\n").block.unwrap();
        assert_eq!(empty.query, "");
    }

    /// 非顶层（引用块内）与其它围栏内部的 ````iris``` 一律不认。
    #[test]
    fn rejects_quoted_and_code_nested_iris() {
        assert_eq!(
            scan("> ```iris\n> a = 1\n> ```\n").errors,
            vec!["缺少 iris 查询块"]
        );
        // 文档里写 iris 语法示例：外层围栏未闭合前，内层不参与识别
        let sample = "```text\n```iris\nfoo\n```\n```\n";
        assert_eq!(scan(sample).errors, vec!["缺少 iris 查询块"]);
    }
}
