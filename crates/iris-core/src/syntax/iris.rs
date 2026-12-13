//! `iris` 查询块识别（spec §2.6 三形态）。
//!
//! S3 起是**内核与外壳共用的单一扫描实现**：`view.rs` 的 `extract_iris_block` 只是本模块的
//! 薄包装，避免两处行扫描各写一套（A53）。
//!
//! 口径（v0.12.0）：canonical 形态 = 行首（trim 后）`iris` 围栏（``` 后接 `iris`）、
//! 闭合行为独立一行的 ```；全文恰好一个。v0.12.3 起按 spec §2.6 收紧为「顶层、
//! info string trim 后为 `iris`、围栏字符可为 `~`」——届时只改本模块与语料。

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

/// 扫描全文，抽取恰好一个 `iris` 块。
pub fn scan(text: &str) -> IrisScan {
    let mut blocks: Vec<IrisQueryBlock> = Vec::new();
    let mut cur: Option<(Vec<&str>, usize, usize)> = None; // (lines, start_line, start_byte)
    let mut offset = 0usize;
    for (idx, raw_line) in text.split_inclusive('\n').enumerate() {
        let line_no = idx + 1;
        let stripped = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let line = stripped.strip_suffix('\r').unwrap_or(stripped);
        let line_start = offset;
        offset += raw_line.len();
        let t = line.trim();
        if t == "```iris" {
            if cur.is_some() {
                return IrisScan {
                    block: None,
                    errors: vec!["存在多个 iris 查询块".into()],
                };
            }
            cur = Some((Vec::new(), line_no + 1, line_start));
            continue;
        }
        if t == "```" {
            if let Some((lines, start_line, start_byte)) = cur.take() {
                blocks.push(IrisQueryBlock {
                    query: lines.join("\n"),
                    start_byte,
                    end_byte: line_start + line.len(),
                    content_start_line: start_line,
                });
            }
            continue;
        }
        if let Some((lines, _, _)) = cur.as_mut() {
            lines.push(line);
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
}
