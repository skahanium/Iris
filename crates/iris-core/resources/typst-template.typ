// Iris PDF 模板 preamble（M3 S2，ADR-0016）。
// compile_pdf 将本文件拼接在 pandoc 产出的 typst 片段之前，构成完整文档。
// 标题编号与图/表题注已由上游过滤器烘焙进文本，此处一律 numbering: none。

#set text(font: ("Noto Sans CJK SC", "Libertinus Serif"), size: 10.5pt)
#set page(margin: 2.5cm)
#set heading(numbering: none)
#set figure(numbering: none)
#set par(justify: true, leading: 0.7em)

#show heading.where(level: 1): set text(size: 16pt, weight: "bold")
#show heading.where(level: 2): set text(size: 14pt, weight: "bold")
#show heading.where(level: 3): set text(size: 12.5pt, weight: "bold")

#show raw.where(block: true): set block(stroke: 0.5pt + gray, inset: 8pt, width: 100%)
