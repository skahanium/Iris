// 表格单元格内联子集（v0.7.0 S5；v0.7.1 S7 收口；spec §2.7.1 v0.61）。
//
// 此前单元格一律 `td.textContent = a.text`（纯文本）：单元格内的强调 / 行内代码 /
// 删除线 / 链接既无呈现也无测试，表内公式则静默显示源码。

import { describe, expect, it } from "vitest";
import { renderCellInline, type CellInlineOptions } from "../tableCellInline";

function host(text: string, options?: CellInlineOptions): HTMLElement {
  const el = document.createElement("td");
  el.appendChild(renderCellInline(text, options));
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

  it("实体按 §2.7 解码显示为字符", () => {
    const el = host("A &amp; B &#65; &lt;tag&gt;");
    expect(el.textContent).toBe("A & B A <tag>");
  });

  it("命名实体覆盖完整表（textarea 安全解码），非法数值实体保持原文", () => {
    expect(host("&copy; &mdash;").textContent).toBe("© —");
    // NUL 与孤立代理项不得写进 DOM
    expect(host("&#0;").textContent).toBe("&#0;");
    expect(host("&#xD800;").textContent).toBe("&#xD800;");
    // 越界码点同样保持原文
    expect(host("&#x110000;").textContent).toBe("&#x110000;");
  });

  it("纯文本原样输出", () => {
    const el = host("普通文本 123");
    expect(el.textContent).toBe("普通文本 123");
    expect(el.querySelector(".cm-ink-cell-hint")).toBeNull();
  });

  it("块级构造超出子集：按原文显示 + 显式提示", () => {
    const el = host("# 标题");
    expect(el.textContent).toContain("# 标题");
    expect(el.querySelector(".cm-ink-cell-hint")?.textContent).toContain("子集外");
  });

  it("列表 / 引用 / 围栏同样超出子集", () => {
    for (const src of ["- 列表项", "> 引用", "```\ncode\n```"]) {
      const el = host(src);
      expect(el.querySelector(".cm-ink-cell-hint")).toBeTruthy();
      expect(el.textContent).toContain(src.slice(0, 2));
    }
  });

  it("图片 / 行内 HTML / 引用式链接：原文 + 提示，不静默改写", () => {
    for (const src of ["![alt](x.png)", "<b>x</b>", "[文字][ref]"]) {
      const el = host(src);
      expect(el.textContent).toContain(src);
      expect(el.querySelector(".cm-ink-cell-hint")).toBeTruthy();
    }
  });

  it("单元格内公式不渲染，但必须显式提示（不得静默显示源码）", () => {
    const el = host("行内 $e=mc^2$ 公式");
    expect(el.textContent).toContain("$e=mc^2$");
    expect(el.querySelector(".cm-ink-cell-hint")?.textContent).toContain("公式");
  });

  it("行内代码与转义里的 $ 不算公式（语法树判定，非纯文本正则）", () => {
    const code = host("`$x$`");
    expect(code.querySelector(".cm-ink-cell-hint")).toBeNull();
    expect(code.querySelector(".cm-ink-inline-code")?.textContent).toBe("$x$");
    const esc = host("\\$5 到 \\$10");
    expect(esc.querySelector(".cm-ink-cell-hint")).toBeNull();
    expect(esc.textContent).toBe("\\$5 到 \\$10");
  });

  it("单元格内注释折叠为「注释 · 首行预览」徽记（不进入正文呈现）", () => {
    const el = host("前文 <!-- 注释 --> 后文");
    expect(el.textContent).not.toContain("<!--");
    expect(el.textContent).not.toContain("-->");
    expect(el.querySelector(".cm-ink-comment-badge")?.textContent).toBe("注释 · 注释");
    expect(el.querySelector(".cm-ink-comment-panel")?.hasAttribute("hidden")).toBe(true);
    expect(el.querySelector(".cm-ink-comment-edit")).toBeNull();
    expect(el.textContent).toContain("前文");
    expect(el.textContent).toContain("后文");
  });

  it("单元格内注释与正文同口径：展开多行预览、再点收起", () => {
    const el = host("<!-- 第一行\n第二行 -->");
    const root = el.querySelector<HTMLElement>(".cm-ink-comment")!;
    const badge = root.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!;
    expect(badge.textContent).toBe("注释 · 第一行");
    expect(el.textContent).not.toContain("第二行");
    badge.click();
    expect(root.getAttribute("data-comment-expanded")).toBe("true");
    expect(badge.getAttribute("aria-expanded")).toBe("true");
    expect(root.querySelector(".cm-ink-comment-panel")?.hasAttribute("hidden")).toBe(false);
    expect(root.querySelector(".cm-ink-comment-body")?.textContent).toBe("第一行\n第二行");
    badge.click();
    expect(root.getAttribute("data-comment-expanded")).toBe("false");
    expect(root.querySelector(".cm-ink-comment-panel")?.hasAttribute("hidden")).toBe(true);
    expect(root.querySelector(".cm-ink-comment-body")).toBeNull();
  });

  it("单元格内注释预览的「编辑」入口调用宿主回调；无编辑上下文时禁用", () => {
    let edits = 0;
    const el = host("前文 <!-- 待编辑 --> 后文", {
      onCommentEdit: () => {
        edits += 1;
      },
    });
    const root = el.querySelector<HTMLElement>(".cm-ink-comment")!;
    root.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!.click();
    const edit = root.querySelector<HTMLButtonElement>(".cm-ink-comment-edit")!;
    expect(edit.disabled).toBe(false);
    edit.click();
    expect(edits).toBe(1);

    const readonly = host("前文 <!-- 不可编辑 --> 后文");
    readonly.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!.click();
    const disabled = readonly.querySelector<HTMLButtonElement>(".cm-ink-comment-edit")!;
    expect(disabled.disabled).toBe(true);
    disabled.click();
    expect(edits).toBe(1);
  });

  it("链接 label 内的注释同样折叠为徽记（不原样显示 <!-- -->）", () => {
    let edits = 0;
    const el = host("[前文 <!-- 链接注释 --> 后文](target.md)", {
      onCommentEdit: () => {
        edits += 1;
      },
    });
    expect(el.textContent).not.toContain("<!--");
    expect(el.querySelector(".cm-ink-comment-badge")?.textContent).toBe(
      "注释 · 链接注释",
    );
    const root = el.querySelector<HTMLElement>(".cm-ink-comment")!;
    root.querySelector<HTMLButtonElement>(".cm-ink-comment-badge")!.click();
    root.querySelector<HTMLButtonElement>(".cm-ink-comment-edit")!.click();
    expect(edits).toBe(1);
  });
});
