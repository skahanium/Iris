// 表格单元格内联子集（v0.7.0 S5；spec §2.7.1）。
//
// 此前单元格一律 `td.textContent = a.text`（纯文本）：单元格内的强调 / 行内代码 /
// 删除线 / 链接既无呈现也无测试，表内公式则静默显示源码。

import { describe, expect, it } from "vitest";
import { renderCellInline } from "../tableCellInline";

function host(text: string): HTMLElement {
  const el = document.createElement("td");
  el.appendChild(renderCellInline(text));
  return el;
}

describe("表格单元格内联子集", () => {
  it("strong / em / 行内代码 / 删除线渲染为对应样式，标记不进入呈现", () => {
    const el = host("**粗** *斜* `代码` ~~删~~");
    expect(el.textContent).toBe("粗 斜 代码 删");
    expect(el.querySelector(".cm-ink-strong")?.textContent).toBe("粗");
    expect(el.querySelector(".cm-ink-em")?.textContent).toBe("斜");
    expect(el.querySelector(".cm-ink-inline-code")?.textContent).toBe("代码");
    expect(el.querySelector(".cm-ink-strike")?.textContent).toBe("删");
  });

  it("链接渲染为链接样式并带目标提示（不导航）", () => {
    const el = host("[文字](target.md) 与 [[双链]]");
    const links = el.querySelectorAll(".cm-ink-cell-link");
    expect(links.length).toBe(2);
    expect(links[0].textContent).toBe("文字");
    expect(links[0].getAttribute("title")).toBe("target.md");
    expect(links[1].textContent).toBe("双链");
    expect(el.querySelector("a")).toBeNull();
  });

  it("转义不被当作强调，且转义符按契约保持可见", () => {
    const el = host("\\*不是强调\\*");
    expect(el.textContent).toBe("\\*不是强调\\*");
    expect(el.querySelector(".cm-ink-em")).toBeNull();
  });

  it("实体按 §2.7 解码口径显示为字符", () => {
    const el = host("A &amp; B &#65; &lt;tag&gt;");
    expect(el.textContent).toBe("A & B A <tag>");
  });

  it("纯文本原样输出", () => {
    const el = host("普通文本 123");
    expect(el.textContent).toBe("普通文本 123");
    expect(el.querySelector(".cm-ink-cell-hint")).toBeNull();
  });

  it("块级构造超出子集：按原文显示 + 显式提示", () => {
    const el = host("# 标题");
    expect(el.textContent).toContain("# 标题");
    expect(el.querySelector(".cm-ink-cell-hint")?.textContent).toContain("块级构造");
  });

  it("列表 / 引用 / 围栏同样超出子集", () => {
    for (const src of ["- 列表项", "> 引用", "```\ncode\n```"]) {
      const el = host(src);
      expect(el.querySelector(".cm-ink-cell-hint")).toBeTruthy();
      expect(el.textContent).toContain(src.slice(0, 2));
    }
  });

  it("单元格内公式不渲染，但必须显式提示（不得静默显示源码）", () => {
    const el = host("行内 $e=mc^2$ 公式");
    expect(el.textContent).toContain("$e=mc^2$");
    expect(el.querySelector(".cm-ink-cell-hint")?.textContent).toContain("公式");
  });
});
