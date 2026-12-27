//! M3 S2 导出管线集成（黄金样例 + 失败注入；E2/E3）。
//!
//! 依赖随包物：`cargo run -p xtask -- export-deps`（Pandoc 3.14 + OFL 字体）。
//! 黄金三件套再生成：`IRIS_UPDATE_GOLDEN=1 cargo test -p iris-core --test export_pipeline`
//! （生成后人工复核再提交；升级 Pandoc/typst 必须重跑，铁律 8）。
//! 现场产物同时写到 `<repo>/target/m3-golden/`（`xtask gates --tier behavior` 用它做
//! 「现场 PDF vs 入库文本基线」的真对拍）。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use iris_core::export::{
    ExportAsset, ExportInputs, check_pandoc, export_docx_to, export_pdf_to, export_typst_to,
    resolve_pandoc,
};
use iris_core::session::Session;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pandoc() -> PathBuf {
    if let Ok(p) = std::env::var("IRIS_PANDOC") {
        return PathBuf::from(p);
    }
    repo_root().join("deps/pandoc/pandoc-3.14-arm64/bin/pandoc")
}

fn require_deps() -> PathBuf {
    let p = pandoc();
    assert!(
        p.is_file(),
        "缺少随包 Pandoc：{}（先运行 cargo run -p xtask -- export-deps）",
        p.display()
    );
    check_pandoc(&p).expect("Pandoc 版本校验");
    // v0.11.4：校验 pins 里声明的**全部**字体，而非只查 NotoSansSC-VF.ttf。
    // v0.11.0 把 `Noto Serif SC` 加进 `typst-template.typ` 的首选族名并加入 pins，
    // 而这里只断言无衬线一款——缺衬线时测试照常进入 PDF 编译，再以「未知字体族告警
    // 按失败处理」的形式炸在 compile_pdf 里，而不是这条可执行的前置提示。
    let pins =
        fs::read_to_string(repo_root().join("export-pins.json")).expect("读取 export-pins.json");
    let pins: serde_json::Value =
        serde_json::from_str(&pins).expect("export-pins.json 不是合法 JSON");
    let fonts = pins
        .get("fonts")
        .and_then(|v| v.as_object())
        .expect("export-pins.json 缺 fonts 对象");
    assert!(
        !fonts.is_empty(),
        "export-pins.json 的 fonts 为空——没有可校验的字体"
    );
    for name in fonts.keys() {
        let path = repo_root().join("deps/fonts").join(name);
        assert!(
            path.is_file(),
            "缺少随包字体 {name}：{}（先运行 cargo run -p xtask -- export-deps）",
            path.display()
        );
    }
    p
}

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "iris-s2-export-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    fs::create_dir_all(root.join("res")).unwrap();
    root
}

/// 黄金样例的 mermaid 资源：CI 无 WebView，用入库的真实 SVG 夹具（res/mermaid.svg）。
fn golden_assets(fixture: &str) -> Vec<ExportAsset> {
    let svg = fs::read_to_string(repo_root().join("tests/golden/m3-export/res/mermaid.svg"))
        .expect("mermaid SVG 夹具");
    iris_core::export::mermaid_sources(fixture)
        .into_iter()
        .map(|(key, source)| {
            assert!(
                !source.contains("```"),
                "mermaid 清单必须是裸源码（外壳直接交给 mermaid）：{source}"
            );
            ExportAsset {
                key,
                svg: svg.clone(),
            }
        })
        .collect()
}

#[test]
fn docx_and_typst_pipeline_smoke() {
    require_deps();
    let root = temp_dir("smoke");
    fs::write(root.join("a.png"), tiny_png()).unwrap();
    let src = "# 标题\n\n![图](a.png){#fig:a}\n\n见 [@fig:a]。\n";
    fs::write(root.join("main.md"), src).unwrap();
    let before = fs::read(root.join("main.md")).unwrap();

    let dest = root.join("out.docx");
    export_docx_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &dest,
        ExportInputs {
            assets: &[],
            resource_dir: &root.join("res"),
            numbering: false,
        },
    )
    .unwrap();
    assert!(dest.is_file());
    let head = fs::read(&dest).unwrap();
    assert_eq!(&head[..2], b"PK", "docx = zip 容器");

    let dest = root.join("out.typst");
    export_typst_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &dest,
        ExportInputs {
            assets: &[],
            resource_dir: &root.join("res"),
            numbering: false,
        },
    )
    .unwrap();
    let typst = fs::read_to_string(&dest).unwrap();
    assert!(typst.contains("图 1"), "{typst}");
    assert!(typst.contains("<fig:a>"), "{typst}");
    // 图片已物化：产物里只有临时目录的 bare 名
    assert!(typst.contains("asset-"), "{typst}");
    assert!(!typst.contains("a.png\""), "{typst}");

    // vault 零写入
    assert_eq!(before, fs::read(root.join("main.md")).unwrap());
}

/// v0.7.0 S3（spec §2.7.1「HTML 注释」三形态）：注释不进产物，且不影响正文与编号。
///
/// 此前导出侧无任何注释相关断言——注释是否泄漏到 docx / typst 全靠 Pandoc 的
/// raw HTML 默认行为，没有测试锁住。
#[test]
fn html_comment_not_exported() {
    require_deps();
    let root = temp_dir("comment");
    fs::write(root.join("a.png"), tiny_png()).unwrap();
    let src = "# 标题\n\n<!-- 块级注释 SECRET_BLOCK -->\n\n![图](a.png){#fig:a}\n\n见 [@fig:a] 与 <!-- 行内注释 SECRET_INLINE --> 继续。\n\n## 二级\n";
    fs::write(root.join("main.md"), src).unwrap();
    let before = fs::read(root.join("main.md")).unwrap();

    let dest = root.join("out.docx");
    export_docx_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &dest,
        ExportInputs {
            assets: &[],
            resource_dir: &root.join("res"),
            numbering: false,
        },
    )
    .unwrap();
    let text = docx_text_layer(&dest);
    assert!(
        !text.contains("SECRET_BLOCK"),
        "docx 不应含块级注释：{text}"
    );
    assert!(
        !text.contains("SECRET_INLINE"),
        "docx 不应含行内注释：{text}"
    );
    assert!(text.contains("标题"), "正文必须保留：{text}");
    assert!(text.contains("继续"), "注释前后的正文必须保留：{text}");

    let dest = root.join("out.typst");
    export_typst_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &dest,
        ExportInputs {
            assets: &[],
            resource_dir: &root.join("res"),
            numbering: false,
        },
    )
    .unwrap();
    let typst = fs::read_to_string(&dest).unwrap();
    assert!(
        !typst.contains("SECRET_BLOCK"),
        "typst 不应含块级注释：{typst}"
    );
    assert!(
        !typst.contains("SECRET_INLINE"),
        "typst 不应含行内注释：{typst}"
    );
    // 编号不受注释影响：图题注仍计为「图 1」且锚点保留
    assert!(typst.contains("图 1"), "{typst}");
    assert!(typst.contains("<fig:a>"), "{typst}");

    // vault 零写入
    assert_eq!(before, fs::read(root.join("main.md")).unwrap());
}

/// v0.7.1 S10（spec §2.7.1 三形态的导出侧）：GFM 内联构造必须真的进产物。
///
/// 此前导出侧只锁了「注释不进产物」，`~~` / 任务列表 / 自动链接 / 单元格内联**没有任何
/// 断言**——编辑器把它们渲染出来、导出却静默丢失也不会有人发现（审查 P1-5）。
/// 口径取 spec §2.7.1 各行的「导出映射」列：
/// - 删除线 → Typst `#strike[…]` / docx `w:strike`；
/// - 任务列表 → Typst `☐` `☒` 字符 / docx `numbering.xml` 的 `lvlText`（正文文本层里没有）；
/// - 自动链接 `<url>` → Typst `#link("…")` / docx `w:hyperlink`；
/// - 单元格内联子集 → 单元格里的 `**加粗**` / `` `代码` `` / `~~删除~~` 同样映射。
#[test]
fn gfm_inline_constructs_exported() {
    require_deps();
    let root = temp_dir("gfm-inline");
    let src = "# 标题\n\n正文含 ~~删除线~~ 与 **加粗** 与 `行内代码`，自动链接 <https://example.com/a>。\n\n- [ ] 未完成任务\n- [x] 已完成任务\n\n| 单元格 | 说明 |\n| --- | --- |\n| **加粗** 与 `代码` | ~~删除~~ |\n";
    fs::write(root.join("main.md"), src).unwrap();
    let before = fs::read(root.join("main.md")).unwrap();

    let dest = root.join("out.typst");
    export_typst_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &dest,
        ExportInputs {
            assets: &[],
            resource_dir: &root.join("res"),
            numbering: false,
        },
    )
    .unwrap();
    let typst = fs::read_to_string(&dest).unwrap();
    assert!(typst.contains("#strike[删除线]"), "删除线：{typst}");
    assert!(typst.contains("#strong[加粗]"), "加粗：{typst}");
    assert!(typst.contains("`行内代码`"), "行内代码：{typst}");
    assert!(
        typst.contains("#link(\"https://example.com/a\")"),
        "尖括号自动链接：{typst}"
    );
    assert!(typst.contains("☐ 未完成任务"), "未勾选：{typst}");
    assert!(typst.contains("☒ 已完成任务"), "已勾选：{typst}");
    // 单元格内联子集：表格单元格里同样映射（不是原样源码）
    assert!(
        typst.contains("[#strong[加粗] 与 `代码`]"),
        "单元格内联：{typst}"
    );
    assert!(typst.contains("[#strike[删除]]"), "单元格删除线：{typst}");

    let dest = root.join("out.docx");
    export_docx_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &dest,
        ExportInputs {
            assets: &[],
            resource_dir: &root.join("res"),
            numbering: false,
        },
    )
    .unwrap();
    let text = docx_text_layer(&dest);
    for want in ["删除线", "加粗", "行内代码", "未完成任务", "已完成任务"] {
        assert!(text.contains(want), "docx 文本层缺 {want}：{text}");
    }
    let docx_xml = unzip_entry(&dest, "word/document.xml");
    assert!(docx_xml.contains("w:strike"), "docx 删除线属性缺失");
    assert!(docx_xml.contains("w:hyperlink"), "docx 自动链接缺失");
    // 任务复选框在 docx 里由编号定义承载（正文文本层看不到）
    let numbering = unzip_entry(&dest, "word/numbering.xml");
    assert!(numbering.contains('☐'), "docx 未勾选复选框缺失");
    assert!(numbering.contains('☒'), "docx 已勾选复选框缺失");

    // vault 零写入
    assert_eq!(before, fs::read(root.join("main.md")).unwrap());
}

/// 阶段 1（v0.15.0）：软换行保留真实换行、裸 URL 边界 / 非嵌入、列表打断按 IR。
#[test]
fn soft_break_cjk_autolink_and_list_interruption_exported() {
    require_deps();
    let root = temp_dir("unified-export");
    let res = root.join("res");
    let src = "第一行中文\n第二行中文\n\n见 https://example.com，后面\n\nhttps://standalone.example/path\n\n段落\n2. 二\n";
    fs::write(root.join("main.md"), src).unwrap();
    let inputs = || ExportInputs {
        assets: &[],
        resource_dir: &res,
        numbering: false,
    };

    let dest = root.join("out.typst");
    export_typst_to(&pandoc(), &root, "main.md", src, &dest, inputs()).unwrap();
    let typst = fs::read_to_string(&dest).unwrap();
    assert!(
        typst.contains("第一行中文 \\ 第二行中文"),
        "中文软换行必须保留为真实换行，不得合并 / 插空格：{typst}"
    );
    assert!(
        typst.contains("#link(\"https://example.com\")，后面"),
        "裸 URL 只链到中文标点前的 URL：{typst}"
    );
    assert!(
        !typst.contains("缺失嵌入"),
        "独占段落的自动链接不得被当嵌入：{typst}"
    );
    assert!(
        typst.contains("#link(\"https://standalone.example/path\")"),
        "独占段落 URL 应正常导出为链接：{typst}"
    );
    assert!(
        !typst.contains("#enum"),
        "`段落\\n2. 二` 是同一段落，不得被拆成有序列表：{typst}"
    );
    assert!(typst.contains("2. 二"), "字面 `2. 二` 应保留：{typst}");

    let dest = root.join("out.docx");
    export_docx_to(&pandoc(), &root, "main.md", src, &dest, inputs()).unwrap();
    let xml = unzip_entry(&dest, "word/document.xml");
    assert!(xml.contains("<w:br"), "docx 软换行应保留 `<w:br>`：{xml}");
    assert!(
        !xml.contains("<w:numPr"),
        "`段落\\n2. 二` 在 docx 中不得变成列表：{xml}"
    );
    let text = docx_text_layer(&dest);
    assert!(
        text.contains("第一行中文") && text.contains("第二行中文"),
        "{text}"
    );
    assert!(
        text.contains("https://example.com") && text.contains("2. 二"),
        "{text}"
    );
}

/// 阶段 4（v0.15.0）：共享中文边界语料走 **filter → 真实 Pandoc 3.14 → Typst / docx**
/// 全链路，断言实际产物（此前导出门禁只测 filter 字符串，不测 Pandoc 产物）。
///
/// 每条语料同时校验：Typst 源非空且含预期正文 / 不得泄漏构造 / 不得出现缺失嵌入；
/// docx 是合法 zip、文本层非空且含预期正文、特定结构不得出现（如列表打断）。
#[test]
fn zh_boundary_corpus_filtered_reaches_pandoc_typst_and_docx() {
    require_deps();
    struct Case {
        file: &'static str,
        typst_has: &'static [&'static str],
        typst_not: &'static [&'static str],
        docx_text_has: &'static [&'static str],
        docx_xml_not: &'static [&'static str],
    }
    let cases = [
        Case {
            file: "zh-single-newline-paragraph.md",
            typst_has: &[
                "中文段内第一行，",
                "这一行也是同一段落的一部分",
                "最后一行结尾。",
                "#strong[加粗]",
            ],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["中文段内第一行，", "这一行也是同一段落的一部分"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-single-newline-law.md",
            typst_has: &["第一条 为了规范", "第二条 本法适用于", "第三条 施行日期。"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["第一条 为了规范", "第二条 本法适用于"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-fullwidth-space-line.md",
            typst_has: &["第一段", "第二段"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["第一段", "第二段"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-punct-adjacent-bold.md",
            typst_has: &["#strong[", "加粗", "括注"],
            typst_not: &["缺失嵌入", "**"],
            docx_text_has: &["加粗", "括注"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-punct-adjacent-url.md",
            typst_has: &[
                "#link(\"https://example.com\")，后续中文。",
                "#link(\"https://example.com/path，后续中文。\")",
                "后续中文",
            ],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["后续中文"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-standalone-url.md",
            typst_has: &["#link(\"https://example.com/only\")", "第二段。"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["第二段。"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-single-tilde.md",
            typst_has: &["\\~单波浪线\\~", "#strike[删除线]"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["~单波浪线~", "删除线"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-dots-frontmatter.md",
            typst_has: &["标题", "正文。"],
            typst_not: &["缺失嵌入", "title: 点闭合"],
            docx_text_has: &["标题", "正文。"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-four-backtick-fence.md",
            typst_has: &["const x = 1;"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["const x = 1;"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-quote-fence.md",
            typst_has: &["const x = 1;", "引用段落。"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["const x = 1;", "引用段落。"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-quote-table.md",
            typst_has: &["#table(", "1", "2"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["1", "2"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-quote-heading.md",
            typst_has: &["引用标题", "嵌套标题", "列表项"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["引用标题", "嵌套标题", "列表项"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-multiline-setext.md",
            typst_has: &["第一行标题", "第二行标题", "续行标题", "另一行"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["第一行标题", "第二行标题", "续行标题"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-empty-atx-heading.md",
            typst_has: &["文本"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["文本"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-link-code-bracket.md",
            typst_has: &["#link(\"https://example.com/a\")[含 `]` 的标签]", "代码\\]"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["含 ] 的标签", "代码]"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-paragraph-then-ordered2.md",
            typst_has: &["段落", "2. 二"],
            typst_not: &["缺失嵌入", "#enum"],
            docx_text_has: &["段落", "2. 二"],
            docx_xml_not: &["<w:numPr"],
        },
        Case {
            file: "zh-frontmatter-unclosed.md",
            typst_has: &["正文。"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["正文。"],
            docx_xml_not: &[],
        },
        Case {
            file: "zh-refdef-in-paragraph.md",
            typst_has: &["正文"],
            typst_not: &["缺失嵌入"],
            docx_text_has: &["正文"],
            docx_xml_not: &[],
        },
    ];

    let root = temp_dir("zh-corpus-export");
    let res = root.join("res");
    let inputs = || ExportInputs {
        assets: &[],
        resource_dir: &res,
        numbering: false,
    };
    let mut failures: Vec<String> = Vec::new();
    for case in cases {
        let src = fs::read_to_string(repo_root().join("tests/corpus").join(case.file))
            .unwrap_or_else(|e| panic!("读语料 {} 失败：{e}", case.file));
        fs::write(root.join("main.md"), &src).unwrap();

        let typst_dest = root.join("out.typst");
        match export_typst_to(&pandoc(), &root, "main.md", &src, &typst_dest, inputs()) {
            Ok(()) => {
                let typst = fs::read_to_string(&typst_dest).unwrap();
                if typst.trim().is_empty() {
                    failures.push(format!("{} Typst 产物为空", case.file));
                }
                for want in case.typst_has {
                    if !typst.contains(want) {
                        failures.push(format!(
                            "{} Typst 产物缺 {want:?}；实测：{typst}",
                            case.file
                        ));
                    }
                }
                for banned in case.typst_not {
                    if typst.contains(banned) {
                        failures.push(format!(
                            "{} Typst 产物不应含 {banned:?}；实测：{typst}",
                            case.file
                        ));
                    }
                }
            }
            Err(e) => failures.push(format!("{} filter→Pandoc→Typst 失败：{e}", case.file)),
        }

        let docx_dest = root.join("out.docx");
        match export_docx_to(&pandoc(), &root, "main.md", &src, &docx_dest, inputs()) {
            Ok(()) => {
                let head = fs::read(&docx_dest).unwrap();
                if &head[..2] != b"PK" {
                    failures.push(format!("{} docx 不是 zip 容器", case.file));
                }
                let text = docx_text_layer(&docx_dest);
                if text.trim().is_empty() {
                    failures.push(format!("{} docx 文本层为空", case.file));
                }
                for want in case.docx_text_has {
                    if !text.contains(want) {
                        failures.push(format!(
                            "{} docx 文本层缺 {want:?}；实测：{text}",
                            case.file
                        ));
                    }
                }
                if !case.docx_xml_not.is_empty() {
                    let xml = unzip_entry(&docx_dest, "word/document.xml");
                    for banned in case.docx_xml_not {
                        if xml.contains(banned) {
                            failures.push(format!("{} docx XML 不应含 {banned:?}", case.file));
                        }
                    }
                }
            }
            Err(e) => failures.push(format!("{} filter→Pandoc→docx 失败：{e}", case.file)),
        }
    }
    assert!(
        failures.is_empty(),
        "中文边界语料 filter → Pandoc 3.14 → Typst / docx 断言失败：\n{}",
        failures.join("\n")
    );
}

#[test]
#[cfg(feature = "export-pdf")]
fn golden_fixture_three_outputs() {
    // C41（v0.13.4）：只重算文本层基线——从**已入库**的 `.docx` 重算 `.docx.txt`，
    // 不重新导出、不触碰 `.docx` / `.typst` / `.pdf`，也不需要导出依赖。
    if std::env::var("IRIS_UPDATE_GOLDEN_TEXT_ONLY").is_ok() {
        let expected = repo_root().join("tests/golden/m3-export/expected");
        let text = docx_text_layer(&expected.join("fixture.docx"));
        fs::write(expected.join("fixture.docx.txt"), text).unwrap();
        eprintln!(
            "docx 文本层基线已更新（人工复核后再提交）：{}",
            expected.display()
        );
        return;
    }
    require_deps();
    let golden = repo_root().join("tests/golden/m3-export");
    let fixture = fs::read_to_string(golden.join("fixture.md")).unwrap();
    let root = golden.clone(); // fixture 引用 assets/ 与 notes/（自包含）
    let res = temp_dir("golden").join("res");
    let update = std::env::var("IRIS_UPDATE_GOLDEN").is_ok();
    let expected = golden.join("expected");
    let assets = golden_assets(&fixture);
    assert!(!assets.is_empty(), "fixture 必须含 mermaid 围栏");

    // 现场产物落稳定目录（accept 脚本据此做「现场 PDF vs 入库基线」真对拍）
    let out_dir = repo_root().join("target/m3-golden");
    fs::create_dir_all(&out_dir).unwrap();
    println!("GOLDEN_OUT_DIR={}", out_dir.display());

    export_typst_to(
        &pandoc(),
        &root,
        "fixture.md",
        &fixture,
        &out_dir.join("fixture.typst"),
        ExportInputs {
            assets: &assets,
            resource_dir: &res,
            numbering: false,
        },
    )
    .unwrap();
    export_docx_to(
        &pandoc(),
        &root,
        "fixture.md",
        &fixture,
        &out_dir.join("fixture.docx"),
        ExportInputs {
            assets: &assets,
            resource_dir: &res,
            numbering: false,
        },
    )
    .unwrap();
    export_pdf_to(
        &pandoc(),
        &root,
        "fixture.md",
        &fixture,
        &out_dir.join("fixture.pdf"),
        ExportInputs {
            assets: &assets,
            resource_dir: &res,
            numbering: false,
        },
    )
    .unwrap();

    if update {
        fs::create_dir_all(&expected).unwrap();
        for f in ["fixture.typst", "fixture.docx"] {
            fs::copy(out_dir.join(f), expected.join(f)).unwrap();
        }
        // 文本层基线：docx 由本测试重算；PDF 文本层由 accept 脚本 --update 重算
        let docx_text = docx_text_layer(&out_dir.join("fixture.docx"));
        fs::write(expected.join("fixture.docx.txt"), docx_text).unwrap();
        eprintln!(
            "黄金三件套已更新：{}（PDF 文本层请跑 `bash IRIS_UPDATE_GOLDEN=1 cargo test -p iris-core --test export_pipeline`；人工复核后再提交）",
            expected.display()
        );
        return;
    }

    assert!(
        expected.join("fixture.typst").is_file(),
        "缺黄金基线（IRIS_UPDATE_GOLDEN=1 生成）"
    );
    // typst 源逐行 diff（规范化行尾后零 diff）
    let want = fs::read_to_string(expected.join("fixture.typst"))
        .unwrap()
        .replace("\r\n", "\n");
    let got = fs::read_to_string(out_dir.join("fixture.typst"))
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(want, got, "Typst 源与黄金样例不一致");

    // docx 文本层 diff（含 word/footnotes.xml：脚注正文与页底内容必须纳入对拍）
    let want_txt = fs::read_to_string(expected.join("fixture.docx.txt")).unwrap();
    let got_txt = docx_text_layer(&out_dir.join("fixture.docx"));
    assert_eq!(want_txt, got_txt, "docx 文本层与黄金样例不一致");

    // docx 结构断言：文本层看不见的东西（REF 域 / 书签唯一 / 合并单元格 / 脚注条数）
    let docx_xml = unzip_entry(&out_dir.join("fixture.docx"), "word/document.xml");
    let footnotes_xml = unzip_entry(&out_dir.join("fixture.docx"), "word/footnotes.xml");
    assert!(
        docx_xml.matches("w:fldSimple").count() >= 3,
        "交叉引用必须是 REF 域"
    );
    let mut names: Vec<&str> = docx_xml
        .match_indices("w:name=\"")
        .map(|(i, _)| {
            let rest = &docx_xml[i + 8..];
            &rest[..rest.find('"').unwrap_or(0)]
        })
        .collect();
    let total = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(total, names.len(), "书签名必须唯一：{names:?}");
    assert!(
        docx_xml.contains("w:gridSpan"),
        "合并单元格 gridSpan 必须在"
    );
    assert!(
        docx_xml.contains("w:vMerge w:val=\"restart\"") && docx_xml.contains("<w:vMerge/>"),
        "纵向合并必须有 restart + 续格"
    );
    // 脚注：两个定义各一条（重复引用只写同号上标，不再重复生成脚注）
    let real_footnotes = footnotes_xml
        .match_indices("<w:footnote ")
        .filter(|(i, _)| {
            let rest = &footnotes_xml[*i..];
            let id = rest
                .split("w:id=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap_or("");
            id.parse::<i32>().is_ok_and(|v| v > 0)
        })
        .count();
    assert_eq!(
        real_footnotes, 2,
        "重复引用不得生成额外脚注：{real_footnotes}"
    );

    // PDF 断言（v0.12.21：文本层对拍已删除，[ADR-0055]；保留编译成功 / 非空 / 字体嵌入）
    let pdf = fs::read(out_dir.join("fixture.pdf")).unwrap();
    assert_eq!(&pdf[..4], b"%PDF");
    assert!(pdf.len() > 20_000, "PDF 过小：{}", pdf.len());
    let pdf_text = String::from_utf8_lossy(&pdf);
    assert!(
        pdf_text.contains("/FontFile"),
        "PDF 必须嵌入字体（/FontFile）——否则换机器会缺字形"
    );
    assert!(
        pdf_text.contains("/ToUnicode"),
        "PDF 必须带 ToUnicode 映射——否则文本层不可复制/检索"
    );
}

fn unzip_entry(docx: &Path, entry: &str) -> String {
    let out = Command::new("unzip")
        .arg("-p")
        .arg(docx)
        .arg(entry)
        .output()
        .expect("unzip -p");
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// docx 文本层：`word/document.xml` + `word/footnotes.xml` 去标签 + 实体还原。
/// C32（v0.12.15 / B6b）：视图笔记导出金样——`iris` 块退化为代码块（spec §2.8）、说明
/// 文字照常、frontmatter 作为元数据（`type: view` 的键集不进正文）。只对拍 typst 源与
/// docx 文本层两件；**不进** PDF 三件套与 accept 脚本基线（无 mermaid / 图片 / 脚注）。
#[test]
fn golden_view_note_two_outputs() {
    // C41（v0.13.4）：同 `golden_fixture_three_outputs` 的 text-only 重算分支。
    if std::env::var("IRIS_UPDATE_GOLDEN_TEXT_ONLY").is_ok() {
        let expected = repo_root().join("tests/golden/m3-export/expected");
        let text = docx_text_layer(&expected.join("fixture-view.docx"));
        fs::write(expected.join("fixture-view.docx.txt"), text).unwrap();
        eprintln!(
            "视图笔记 docx 文本层基线已更新（人工复核后再提交）：{}",
            expected.display()
        );
        return;
    }
    require_deps();
    let golden = repo_root().join("tests/golden/m3-export");
    let fixture = fs::read_to_string(golden.join("fixture-view.md")).unwrap();
    let root = golden.clone();
    let out_dir = temp_dir("golden-view");
    fs::create_dir_all(&out_dir).unwrap();
    let expected = golden.join("expected");
    let update = std::env::var("IRIS_UPDATE_GOLDEN").is_ok();
    let assets: Vec<ExportAsset> = Vec::new();
    let res = temp_dir("golden-view-res");
    fs::create_dir_all(&res).unwrap();

    export_typst_to(
        &pandoc(),
        &root,
        "fixture-view.md",
        &fixture,
        &out_dir.join("fixture-view.typst"),
        ExportInputs {
            assets: &assets,
            resource_dir: &res,
            numbering: false,
        },
    )
    .unwrap();
    export_docx_to(
        &pandoc(),
        &root,
        "fixture-view.md",
        &fixture,
        &out_dir.join("fixture-view.docx"),
        ExportInputs {
            assets: &assets,
            resource_dir: &res,
            numbering: false,
        },
    )
    .unwrap();

    if update {
        for f in ["fixture-view.typst", "fixture-view.docx"] {
            fs::copy(out_dir.join(f), expected.join(f)).unwrap();
        }
        fs::write(
            expected.join("fixture-view.docx.txt"),
            docx_text_layer(&out_dir.join("fixture-view.docx")),
        )
        .unwrap();
        eprintln!(
            "视图笔记导出金样已更新（人工复核后再提交）：{}",
            expected.display()
        );
        return;
    }

    let want = fs::read_to_string(expected.join("fixture-view.typst"))
        .unwrap()
        .replace("\r\n", "\n");
    let got = fs::read_to_string(out_dir.join("fixture-view.typst"))
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(want, got, "视图笔记 Typst 源与黄金样例不一致");
    let want_txt = fs::read_to_string(expected.join("fixture-view.docx.txt")).unwrap();
    assert_eq!(
        want_txt,
        docx_text_layer(&out_dir.join("fixture-view.docx")),
        "视图笔记 docx 文本层与黄金样例不一致"
    );

    // 结构断言：iris 块以代码块形态进入产物（raw 块），而不是被执行 / 被剥离。
    assert!(
        got.contains("where: type = \"source\" and rating >= 4"),
        "iris 查询源码必须进入 typst 产物"
    );
    assert!(got.contains("评分 ≥4 的文献。"), "说明文字必须照常导出");
    assert!(
        !got.contains("row_type: source"),
        "frontmatter 键集不得进入正文"
    );
}

fn docx_text_layer(docx: &Path) -> String {
    let mut text = String::new();
    for entry in ["word/document.xml", "word/footnotes.xml"] {
        let xml = unzip_entry(docx, entry);
        for piece in xml.split("</w:p>") {
            let mut s = piece.to_string();
            // C41（v0.13.4）：`w:br` 改在下面的标签扫描里处理——Pandoc 实际产出
            // `<w:br />`（带空格），此前只认字面 `<w:br/>`，多行代码块被粘成一行。
            for (a, b) in [
                ("&lt;", "<"),
                ("&gt;", ">"),
                ("&amp;", "&"),
                ("&quot;", "\""),
                ("&apos;", "'"),
            ] {
                s = s.replace(a, b);
            }
            let mut plain = String::new();
            let mut inside = false;
            let mut tag = String::new();
            for c in s.chars() {
                match c {
                    '<' => {
                        inside = true;
                        tag.clear();
                    }
                    '>' => {
                        inside = false;
                        if tag.starts_with("w:tab") {
                            plain.push('\t');
                        }
                        // `<w:br/>` / `<w:br />` / `<w:br w:type="page"/>` 一律插行。
                        if tag.starts_with("w:br") {
                            plain.push('\n');
                        }
                    }
                    _ if inside => tag.push(c),
                    _ => plain.push(c),
                }
            }
            text.push_str(plain.trim());
            text.push('\n');
        }
    }
    text.trim().to_string()
}

#[test]
#[cfg(feature = "export-pdf")]
fn failure_injection_explicit() {
    require_deps();
    let root = temp_dir("fail");
    let out_dir = temp_dir("fail-out"); // 导出目标必须在 vault 外
    let src = "# 标题\n\n```mermaid\nflowchart LR\n  A --> B\n```\n";
    fs::write(root.join("main.md"), src).unwrap();
    let res = root.join("res");

    // 缺 mermaid 资源 → EXPORT_FAILED
    let err = export_docx_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &out_dir.join("out.docx"),
        ExportInputs {
            assets: &[],
            resource_dir: &res,
            numbering: false,
        },
    )
    .unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");

    // 非法 SVG → EXPORT_FAILED
    let key = iris_core::export::mermaid_sources(src)[0].0.clone();
    let bad = vec![ExportAsset {
        key: key.clone(),
        svg: "not svg".into(),
    }];
    let err = export_docx_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &out_dir.join("out.docx"),
        ExportInputs {
            assets: &bad,
            resource_dir: &res,
            numbering: false,
        },
    )
    .unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");

    // 坏 SVG（以 <svg 开头但 XML 损坏）→ typst 编译失败必须显式报错，不落空图
    let broken = vec![ExportAsset {
        key: key.clone(),
        svg: "<svg".into(),
    }];
    let err = export_pdf_to(
        &pandoc(),
        &root,
        "main.md",
        src,
        &out_dir.join("out.pdf"),
        ExportInputs {
            assets: &broken,
            resource_dir: &res,
            numbering: false,
        },
    )
    .unwrap_err();
    assert_eq!(err.code(), "EXPORT_FAILED");
    assert!(!out_dir.join("out.pdf").exists(), "不得落半截产物");

    // Pandoc 缺失/版本不符 → EXPORT_DEPENDENCY + 可执行指引
    let fake = root.join("fake-pandoc");
    fs::write(&fake, "#!/bin/sh\necho 'pandoc 9.99'\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let err = check_pandoc(&fake).unwrap_err();
    assert_eq!(err.code(), "EXPORT_DEPENDENCY");
    assert!(
        err.to_string()
            .contains("cargo run -p xtask -- export-deps"),
        "{err}"
    );
    let missing = check_pandoc(&root.join("no-such-pandoc")).unwrap_err();
    assert_eq!(missing.code(), "EXPORT_DEPENDENCY");

    // session 层目标校验
    let mut session = Session::new();
    fs::write(root.join("doc.md"), "# 文档\n").unwrap();
    fs::write(root.join("iris.yaml"), "dialect: 1\n").unwrap();
    session.open_vault(&root.to_string_lossy()).unwrap();

    // dest 为目录 → INVALID_PARAMS
    let err = session
        .export_doc(
            "doc.md",
            &out_dir.display().to_string(),
            "docx",
            vec![],
            false,
        )
        .unwrap_err();
    assert_eq!(err.code(), "INVALID_PARAMS", "dest 为目录应拒绝");

    // dest 落在 vault 内 → INVALID_PARAMS（vault 零写入）
    let err = session
        .export_doc(
            "doc.md",
            &root.join("inside.docx").display().to_string(),
            "docx",
            vec![],
            false,
        )
        .unwrap_err();
    assert_eq!(err.code(), "INVALID_PARAMS", "dest 不得落在 vault 内");
    assert!(!root.join("inside.docx").exists());

    // 扩展名与格式不符 → INVALID_PARAMS（防覆盖源文档）
    let err = session
        .export_doc(
            "doc.md",
            &out_dir.join("out.md").display().to_string(),
            "docx",
            vec![],
            false,
        )
        .unwrap_err();
    assert_eq!(err.code(), "INVALID_PARAMS");

    // 目标只读（vault 外）→ 显式失败且无半截产物
    let ro_dir = out_dir.join("readonly");
    fs::create_dir(&ro_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o555)).unwrap();
    }
    let err = session
        .export_doc(
            "doc.md",
            &ro_dir.join("out.docx").display().to_string(),
            "docx",
            vec![],
            false,
        )
        .unwrap_err();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert!(
        matches!(err.code(), "IO" | "EXPORT_FAILED"),
        "只读目标应显式失败：{err:?}"
    );
    assert!(!ro_dir.join("out.docx").exists(), "不得落半截产物");
}

/// `asset_url` 只读查询：vault 内解析为绝对路径；越界 / 符号链接 / 缺失 → None（§2.9）。
#[test]
fn asset_url_resolves_within_vault_only() {
    let root = temp_dir("asset-url");
    fs::write(root.join("a.png"), tiny_png()).unwrap();
    let outside = temp_dir("asset-url-outside");
    fs::write(outside.join("secret.png"), tiny_png()).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.join("secret.png"), root.join("link.png")).unwrap();

    let mut session = Session::new();
    fs::write(root.join("iris.yaml"), "dialect: 1\n").unwrap();
    session.open_vault(&root.to_string_lossy()).unwrap();

    let abs = session
        .asset_url("a.png")
        .unwrap()
        .expect("vault 内附件可解析");
    assert!(abs.ends_with("a.png"), "{abs}");
    assert!(
        session.asset_url("gone.png").unwrap().is_none(),
        "缺失附件 → None"
    );
    assert!(
        session
            .asset_url("../asset-url-outside-x/secret.png")
            .unwrap()
            .is_none(),
        "越界路径 → None"
    );
    #[cfg(unix)]
    assert!(
        session.asset_url("link.png").unwrap().is_none(),
        "符号链接 → None"
    );
}

/// E3 导出预算（spec §4.1：3 万字 + 20 图 PDF <10s、docx <5s）。
/// 显式运行：`cargo test --release -p iris-core --test export_pipeline perf_export_budget -- --ignored`。
#[test]
#[cfg(feature = "export-pdf")]
#[ignore = "perf：显式运行（xtask perf，v0.11.0 的 C24 归档已移入 archive/）"]
fn perf_export_budget() {
    require_deps();
    let root = temp_dir("perf");
    // 20 张真实尺寸图片（取黄金样例资产，代表真实图文报告的图片载荷）
    let sample = repo_root().join("tests/golden/m3-export/assets/fig-attention-flow.png");
    for i in 0..20 {
        fs::copy(&sample, root.join(format!("fig{i}.png"))).unwrap();
    }
    let svg =
        fs::read_to_string(repo_root().join("tests/golden/m3-export/res/mermaid.svg")).unwrap();
    let mut src = String::from("---\ntype: report\ntitle: 性能基准\n---\n\n# 性能基准\n\n");
    let para = "这是一段用于导出性能基准的中文正文，包含若干公式 $e=mc^2$ 与引用。";
    let mut i = 0;
    while src.chars().count() < 30_000 {
        src.push_str(&format!("## 小节 {}\n\n{para}\n\n{para}\n\n", i + 1));
        if i < 20 {
            src.push_str(&format!("![图](fig{i}.png){{#fig:f{i}}}\n\n"));
        }
        // 昂贵分支也要进计时：callout、交叉引用、脚注、mermaid、HTML 合并表
        if i % 25 == 0 {
            src.push_str("> [!note] 提示\n> 如 [@fig:f0] 所示。\n\n");
            src.push_str("正文带脚注[^n] 与重复引用[^n]。\n\n");
            src.push_str("```mermaid\nflowchart LR\n  A --> B\n```\n\n");
            src.push_str(
                "<table>\n  <tr><th colspan=\"2\">合并</th></tr>\n  <tr><td rowspan=\"2\">纵</td><td>甲</td></tr>\n  <tr><td>乙</td></tr>\n</table>\n\n",
            );
        }
        i += 1;
    }
    src.push_str("[^n]: 脚注内容。\n");
    fs::write(root.join("perf.md"), &src).unwrap();
    let assets: Vec<ExportAsset> = iris_core::export::mermaid_sources(&src)
        .into_iter()
        .map(|(key, _)| ExportAsset {
            key,
            svg: svg.clone(),
        })
        .collect();

    let docx_dest = root.join("perf.docx");
    let t = Instant::now();
    export_docx_to(
        &pandoc(),
        &root,
        "perf.md",
        &src,
        &docx_dest,
        ExportInputs {
            assets: &assets,
            resource_dir: &root.join("res"),
            numbering: false,
        },
    )
    .unwrap();
    let docx_ms = t.elapsed().as_millis();
    let pdf_dest = root.join("perf.pdf");
    let t = Instant::now();
    export_pdf_to(
        &pandoc(),
        &root,
        "perf.md",
        &src,
        &pdf_dest,
        ExportInputs {
            assets: &assets,
            resource_dir: &root.join("res"),
            numbering: false,
        },
    )
    .unwrap();
    let pdf_ms = t.elapsed().as_millis();
    eprintln!("导出预算：docx {docx_ms}ms（预算 5000）/ pdf {pdf_ms}ms（预算 10000）");
    // 产物必须真的含图与正文（防止「空壳导出也达标」）
    assert!(
        fs::metadata(&pdf_dest).unwrap().len() > 200_000,
        "PDF 过小，疑似未嵌入图片"
    );
    assert!(
        fs::metadata(&docx_dest).unwrap().len() > 200_000,
        "docx 过小，疑似未嵌入图片"
    );
    assert!(docx_ms < 5000, "docx 超预算：{docx_ms}ms");
    assert!(pdf_ms < 10_000, "pdf 超预算：{pdf_ms}ms");
}

fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

#[allow(unused)]
fn resolve_pandoc_smoke() {
    let _ = resolve_pandoc();
}
