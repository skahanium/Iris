import { describe, expect, it } from "vitest";
import { htmlToMarkdown } from "../htmlToMarkdown";

describe("htmlToMarkdown：块级结构", () => {
  it("标题与段落", () => {
    expect(htmlToMarkdown("<h1>标题</h1><h2>二级</h2><p>段落</p>")).toBe(
      "# 标题\n\n## 二级\n\n段落",
    );
  });

  it("段落内 <br> 保留为硬换行，不吞并相邻段落", () => {
    expect(
      htmlToMarkdown(
        "<p>第一段<br>换行</p><p>第二段 <strong>加粗</strong> 与 <em>斜体</em> 与 <del>删</del> 与 <code>code</code></p>",
      ),
    ).toBe("第一段\\\n换行\n\n第二段 **加粗** 与 *斜体* 与 ~~删~~ 与 `code`");
  });

  it("引用块逐行加 > 前缀，含硬换行与多段", () => {
    expect(
      htmlToMarkdown("<blockquote><p>甲</p><p>乙<br>丙</p></blockquote>"),
    ).toBe("> 甲\n>\n> 乙\\\n> 丙");
  });

  it("围栏代码块：识别 language- 类、动态围栏长度、保留内容", () => {
    expect(
      htmlToMarkdown('<pre><code class="language-js">const a = 1;\n</code></pre>'),
    ).toBe("```js\nconst a = 1;\n```");
    const tricky = htmlToMarkdown("<pre><code>a\n```\nb</code></pre>");
    expect(tricky).toBe("````\na\n```\nb\n````");
  });

  it("分隔线与未知容器", () => {
    expect(htmlToMarkdown("<hr><section><div>容器内文字</div></section>")).toBe(
      "---\n\n容器内文字",
    );
  });
});

describe("htmlToMarkdown：行内结构", () => {
  it("行内代码含反引号时自动加长围栏", () => {
    expect(htmlToMarkdown("<p><code>a`b</code></p>")).toBe("``a`b``");
    expect(htmlToMarkdown("<p><code>`x`</code></p>")).toBe("`` `x` ``");
  });

  it("链接：安全协议保留，javascript: 降级为纯文本", () => {
    const out = htmlToMarkdown(
      '<p><a href="https://example.com/a?b=1&amp;c=2">链接</a> <a href="javascript:alert(1)">坏</a></p>',
    );
    expect(out).toBe("[链接](https://example.com/a?b=1&c=2) 坏");
  });

  it("链接目标含空格时用尖括号目的地", () => {
    expect(htmlToMarkdown('<p><a href="https://example.com/a b">x</a></p>')).toBe(
      "[x](<https://example.com/a b>)",
    );
  });

  it("图片：http 与相对路径保留，data:/javascript: 丢弃", () => {
    expect(
      htmlToMarkdown(
        '<p><img src="https://example.com/a.png" alt="图"> <img src="data:image/png;base64,xx" alt="坏"> <img src="assets/b.png" alt=""></p>',
      ),
    ).toBe("![图](https://example.com/a.png) ![](assets/b.png)");
    expect(htmlToMarkdown('<p><img src="javascript:alert(1)" alt="x"></p>')).toBe("");
  });

  it("文本中的 * _ [ ] ~ 等 Markdown 特殊字符被转义", () => {
    expect(htmlToMarkdown("<p>a*b_c [d] ~e~ \\f</p>")).toBe(
      "a\\*b\\_c \\[d\\] \\~e\\~ \\\\f",
    );
  });
});

describe("htmlToMarkdown：列表", () => {
  it("无序列表与嵌套列表", () => {
    expect(
      htmlToMarkdown("<ul><li>甲</li><li>乙<ul><li>子</li></ul></li></ul>"),
    ).toBe("- 甲\n- 乙\n  - 子");
  });

  it("有序列表沿用 start 序号", () => {
    expect(
      htmlToMarkdown('<ol start="3"><li>三</li><li>四</li></ol>'),
    ).toBe("3. 三\n4. 四");
  });

  it("复选框转为 GFM 任务列表", () => {
    expect(
      htmlToMarkdown(
        '<ul><li><input type="checkbox"> 待办</li><li><input type="checkbox" checked> 完成</li></ul>',
      ),
    ).toBe("- [ ] 待办\n- [x] 完成");
  });

  it("列表项内多段", () => {
    expect(
      htmlToMarkdown("<ul><li>甲</li><li><p>乙</p><p>乙二</p></li></ul>"),
    ).toBe("- 甲\n- 乙\n\n  乙二");
  });
});

describe("htmlToMarkdown：表格与清洗", () => {
  it("GFM 表格：对齐、管道转义、单元格内 <br> 折成空格", () => {
    const html =
      '<table><thead><tr><th>A</th><th align="center">B</th></tr></thead><tbody><tr><td>x|y</td><td>z<br>w</td></tr></tbody></table>';
    expect(htmlToMarkdown(html)).toBe(
      "| A | B |\n| --- | :---: |\n| x\\|y | z w |",
    );
  });

  it("表格按列数补齐短行", () => {
    const html = "<table><tr><th>A</th><th>B</th></tr><tr><td>1</td></tr></table>";
    expect(htmlToMarkdown(html)).toBe("| A | B |\n| --- | --- |\n| 1 |  |");
  });

  it("脚本、样式、属性与未知标签一律丢弃", () => {
    expect(
      htmlToMarkdown("<p>安全<script>alert(1)</script><style>p{}</style>文本</p>"),
    ).toBe("安全文本");
    expect(
      htmlToMarkdown(
        '<div id="a" class="b" style="color:red"><span style="font-weight:700">样式丢弃</span></div>',
      ),
    ).toBe("样式丢弃");
    expect(htmlToMarkdown('<p style="color:red" onclick="x()">普通</p>')).toBe("普通");
  });

  it("段落行首的 Markdown 块标记被转义（不会被误判为标题/列表/引用）", () => {
    expect(
      htmlToMarkdown(
        "<p># 不是标题</p><p>- 不是列表</p><p>1. 不是有序列表</p><p>&gt; 不是引用</p>",
      ),
    ).toBe(
      "\\# 不是标题\n\n\\- 不是列表\n\n1\\. 不是有序列表\n\n\\> 不是引用",
    );
  });

  it("文本中的潜在 HTML 标签开头被转义", () => {
    expect(htmlToMarkdown("<p>a &lt;b&gt; c</p>")).toBe("a \\<b> c");
  });

  it("空 HTML 或只有脚本/样式时返回空串", () => {
    expect(htmlToMarkdown("")).toBe("");
    expect(htmlToMarkdown("<script>x</script><style>p{}</style>")).toBe("");
  });
});
