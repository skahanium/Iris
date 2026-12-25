import { describe, expect, it } from "vitest";
import {
  ALLOWED_TAGS,
  MAX_ATTRS,
  MAX_ATTR_VALUE_BYTES,
  MAX_CHILDREN,
  MAX_DEPTH,
  MAX_NODES,
  MAX_TEXT_BYTES,
  attrAllowed,
  treeToDom,
  utf8Bytes,
  validateTree,
} from "../pluginTree";
import type { RenderNode } from "../../ipc/bindings/RenderNode";

// 校验入口吃 `unknown`：刻意用缺口形状的树验证「缺省字段合法」，所以这里不绑
// 生成的 `RenderNode`（它要求 attrs/children 总在场，但线上 JSON 可以缺省）。
const text = (value: string): unknown => ({ kind: "text", value });
const el = (
  tag: string,
  attrs?: Record<string, string>,
  children?: unknown[],
): unknown => ({
  kind: "element",
  tag,
  ...(attrs ? { attrs } : {}),
  ...(children ? { children } : {}),
});

describe("声明式渲染树校验（M6-8G / docs/plugins.md §6）", () => {
  it("合法的最小子树（text / element）通过", () => {
    expect(validateTree(text("hi")).ok).toBe(true);
    expect(validateTree({ kind: "text", value: "" }).ok).toBe(true);
    const ok = validateTree(el("p", undefined, [text("a"), el("strong", undefined, [text("b")])]));
    expect(ok.ok).toBe(true);
  });

  it("17 个 tag 白名单一个不多一个不少", () => {
    expect([...ALLOWED_TAGS].sort()).toEqual(
      [
        "p",
        "span",
        "strong",
        "em",
        "code",
        "pre",
        "a",
        "ul",
        "ol",
        "li",
        "table",
        "thead",
        "tbody",
        "tr",
        "th",
        "td",
        "br",
      ].sort(),
    );
    for (const tag of ALLOWED_TAGS) expect(validateTree(el(tag)).ok).toBe(true);
    for (const tag of ["img", "script", "style", "iframe", "svg", "div"]) {
      expect(validateTree(el(tag))).toMatchObject({
        ok: false,
        error: { kind: "invalid", path: "$", reason: "tag_not_allowed" },
      });
    }
  });

  it("节点形状：kind / 未知字段 / 类型不符", () => {
    expect(validateTree(null)).toMatchObject({
      ok: false,
      error: { path: "$", reason: "node_not_object" },
    });
    expect(validateTree([])).toMatchObject({ error: { reason: "node_not_object" } });
    expect(validateTree({})).toMatchObject({ error: { reason: "missing_kind" } });
    expect(validateTree({ kind: "element", tag: "p", id: "x" })).toMatchObject({
      error: { reason: "unexpected_field" },
    });
    expect(validateTree({ kind: "text", value: "x", extra: 1 })).toMatchObject({
      error: { reason: "unexpected_field" },
    });
    expect(validateTree({ kind: "text", value: 1 })).toMatchObject({
      error: { reason: "value_not_string" },
    });
    expect(validateTree({ kind: "element", tag: 1 })).toMatchObject({
      error: { reason: "tag_not_string" },
    });
    expect(validateTree({ kind: "element", tag: "p", attrs: [] })).toMatchObject({
      error: { reason: "attrs_not_object" },
    });
    expect(validateTree({ kind: "element", tag: "p", attrs: { class: "x" } })).toMatchObject({
      error: { reason: "attr_not_allowed" },
    });
    expect(validateTree({ kind: "element", tag: "p", attrs: { title: 1 } })).toMatchObject({
      error: { reason: "attr_not_allowed" },
    });
    expect(validateTree({ kind: "element", tag: "a", attrs: { title: 1 } })).toMatchObject({
      error: { reason: "attr_not_string" },
    });
    expect(validateTree({ kind: "element", tag: "p", children: "x" })).toMatchObject({
      error: { reason: "children_not_array" },
    });
    expect(validateTree({ kind: "comment", value: "x" })).toMatchObject({
      error: { reason: "unknown_kind" },
    });
  });

  it("path 精确到首个问题节点（子节点下标）", () => {
    const bad = el("ul", undefined, [el("li"), el("li", undefined, [el("img")])]);
    expect(validateTree(bad)).toMatchObject({
      ok: false,
      error: { kind: "invalid", path: "$.children[1].children[0]", reason: "tag_not_allowed" },
    });
  });

  it("属性白名单：只有 a.href / a.title、th/td 的 colspan/rowspan、code.lang", () => {
    expect(attrAllowed("a", "href")).toBe(true);
    expect(attrAllowed("a", "title")).toBe(true);
    expect(attrAllowed("a", "target")).toBe(false);
    expect(attrAllowed("td", "colspan")).toBe(true);
    expect(attrAllowed("td", "rowspan")).toBe(true);
    expect(attrAllowed("td", "width")).toBe(false);
    expect(attrAllowed("code", "lang")).toBe(true);
    expect(attrAllowed("code", "class")).toBe(false);
    expect(attrAllowed("p", "style")).toBe(false);
    // 其它 tag 不允许这些属性
    expect(validateTree(el("p", { colspan: "2" }))).toMatchObject({
      error: { reason: "attr_not_allowed" },
    });
    expect(validateTree(el("a", { href: "https://example.com", title: "ok" })).ok).toBe(true);
    expect(validateTree(el("td", { colspan: "1", rowspan: "16" })).ok).toBe(true);
    expect(validateTree(el("code", { lang: "rs" })).ok).toBe(true);
    expect(validateTree(el("code", { lang: "c++" })).ok).toBe(true);
  });

  it("a.href 只放行 http / https / mailto，且不得含控制符或空白", () => {
    for (const href of ["https://a.example/x", "http://a.example/", "mailto:a@b.example"]) {
      expect(validateTree(el("a", { href })).ok).toBe(true);
    }
    for (const href of [
      "javascript:alert(1)",
      "data:text/html,<script>",
      "/relative",
      "ftp://a.example/",
      "",
      "HTTPS://A.example/",
    ]) {
      expect(validateTree(el("a", { href }))).toMatchObject({
        error: { reason: "href_scheme_not_allowed" },
      });
    }
    expect(validateTree(el("a", { href: "https://a.example/a b" }))).toMatchObject({
      error: { reason: "href_has_control_or_space" },
    });
    expect(validateTree(el("a", { href: "https://a.example/\nx" }))).toMatchObject({
      error: { reason: "href_has_control_or_space" },
    });
  });

  it("colspan / rowspan：十进制整数 1–16；超 u32 归 span_not_integer", () => {
    for (const v of ["1", "2", "16"]) {
      expect(validateTree(el("td", { colspan: v })).ok).toBe(true);
    }
    for (const v of ["0", "17", "99"]) {
      expect(validateTree(el("td", { colspan: v }))).toMatchObject({
        error: { reason: "span_out_of_range" },
      });
    }
    for (const v of ["", "x", "1.5", "-1", " 2", "4294967296", "999999999999999999999"]) {
      expect(validateTree(el("td", { colspan: v }))).toMatchObject({
        error: { reason: "span_not_integer" },
      });
    }
  });

  it("code.lang 词表 a-z0-9+#.-、长度 1–16", () => {
    expect(validateTree(el("code", { lang: "a" })).ok).toBe(true);
    expect(validateTree(el("code", { lang: "c#" })).ok).toBe(true);
    expect(validateTree(el("code", { lang: "0123456789abcdef" })).ok).toBe(true);
    for (const v of ["", "A", "a b", "a_b", "a/b", "0123456789abcdefg"]) {
      expect(validateTree(el("code", { lang: v }))).toMatchObject({
        error: { reason: "lang_invalid" },
      });
    }
  });

  it("上限：深度 ≤8、节点 ≤512、文本 ≤8 KiB（按 UTF-8 字节）、子节点 ≤64、属性 ≤4", () => {
    // depth：根 depth 1；depth 8 可以，9 拒绝
    let deep: unknown = text("x");
    for (let i = 1; i <= MAX_DEPTH - 1; i += 1) deep = el("span", undefined, [deep]);
    expect(validateTree(deep).ok).toBe(true);
    const tooDeep = el("span", undefined, [deep]);
    expect(validateTree(tooDeep)).toMatchObject({
      error: {
        kind: "too_large",
        path: "$.children[0].children[0].children[0].children[0].children[0].children[0].children[0].children[0]",
        reason: "too_deep",
      },
    });

    // nodes
    const nodes = Array.from({ length: MAX_NODES }, (_, i) => text(String(i)));
    expect(validateTree(el("p", undefined, nodes)).ok).toBe(false); // children 超 64 先触发
    let root: unknown = text("x");
    for (let i = 0; i < MAX_NODES; i += 1) root = el("span", undefined, [root]);
    expect(validateTree(root)).toMatchObject({ error: { reason: "too_deep" } });

    // text bytes：ASCII 与多字节都按 UTF-8 计
    expect(validateTree(text("a".repeat(MAX_TEXT_BYTES))).ok).toBe(true);
    expect(validateTree(text("a".repeat(MAX_TEXT_BYTES + 1)))).toMatchObject({
      error: { kind: "too_large", reason: "text_too_large" },
    });
    // 「汉」= 3 字节 → 2731 个就超过 8192
    expect(validateTree(text("汉".repeat(2731)))).toMatchObject({
      error: { reason: "text_too_large" },
    });
    expect(validateTree(text("汉".repeat(2730))).ok).toBe(true);

    // children
    expect(
      validateTree(el("p", undefined, Array.from({ length: MAX_CHILDREN }, () => text("x")))).ok,
    ).toBe(true);
    expect(
      validateTree(
        el("p", undefined, Array.from({ length: MAX_CHILDREN + 1 }, () => text("x"))),
      ),
    ).toMatchObject({ error: { kind: "too_large", reason: "too_many_children" } });

    // attrs
    expect(validateTree(el("a", { href: "https://a.example/", title: "t" })).ok).toBe(true);
    expect(
      validateTree(el("a", { href: "https://a.example/", title: "t", target: "x" })),
    ).toMatchObject({ error: { reason: "attr_not_allowed" } });
    // 超出 MAX_ATTRS 时先判数量（4 个白名单属性只有 a 有 2 个，用未知 key 也先数量）
    expect(validateTree(el("a", { href: "https://a.example/", title: "t", x: "1", y: "2", z: "3" }))).toMatchObject({
      error: { kind: "too_large", reason: "too_many_attrs" },
    });
    expect(MAX_ATTRS).toBe(4);

    // attr value bytes
    expect(validateTree(el("a", { title: "a".repeat(MAX_ATTR_VALUE_BYTES) })).ok).toBe(true);
    expect(validateTree(el("a", { title: "a".repeat(MAX_ATTR_VALUE_BYTES + 1) }))).toMatchObject({
      error: { kind: "too_large", reason: "attr_too_large" },
    });
  });

  it("整树 JSON > 256 KiB → tree_too_large（不逐节点遍历）", () => {
    // 用多个 8 KiB 文本拼出超过 256 KiB 的树（children ≤64 → 32 个 8KiB 文本 ≈ 256 KiB）
    const children = Array.from({ length: 33 }, () => text("x".repeat(MAX_TEXT_BYTES)));
    expect(validateTree(el("p", undefined, children))).toMatchObject({
      error: { kind: "too_large", reason: "tree_too_large" },
    });
  });

  it("UTF-8 字节计数（utf8Bytes）：ASCII 1、Latin 2、中日韩 3、emoji 4", () => {
    expect(utf8Bytes("abc")).toBe(3);
    expect(utf8Bytes("é")).toBe(2);
    expect(utf8Bytes("汉")).toBe(3);
    expect(utf8Bytes("😀")).toBe(4);
  });

  it("首个问题属性按 key 字典序（与 Rust BTreeMap 顺序一致）", () => {
    // a: href 合法、title 非法 → 第一个问题属性是 href? 不，按字典序 href < title。
    // 反过来：href 非法、title 非法时，先报 href。
    expect(validateTree(el("a", { title: "ok", href: "javascript:x" }))).toMatchObject({
      error: { reason: "href_scheme_not_allowed", path: "$" },
    });
    // 字典序上 colspan < rowspan：两者都非法时报 colspan
    expect(validateTree(el("td", { rowspan: "x", colspan: "y" }))).toMatchObject({
      error: { reason: "span_not_integer", path: "$" },
    });
  });
});

describe("treeToDom（声明式树 → DOM，安全 API）", () => {
  it("文本节点走 textContent：`<img onerror>` 不会变成元素", () => {
    const node = el("p", undefined, [text('<img src=x onerror="alert(1)">')]);
    const dom = treeToDom(node as RenderNode) as HTMLElement;
    expect(dom.querySelector("img")).toBeNull();
    expect(dom.querySelector("script")).toBeNull();
    expect(dom.textContent).toBe('<img src=x onerror="alert(1)">');
  });

  it("元素 + 属性 + 子节点按树构建", () => {
    const dom = treeToDom(
      el("a", { href: "https://example.com/", title: "标题" }, [text("链接")]) as RenderNode,
    ) as HTMLElement;
    expect(dom.tagName).toBe("A");
    expect(dom.getAttribute("href")).toBe("https://example.com/");
    expect(dom.getAttribute("title")).toBe("标题");
    expect(dom.textContent).toBe("链接");
    expect(dom.children.length).toBe(0);
  });

  it("未通过校验的树抛错（绝不注入 DOM）", () => {
    expect(() => treeToDom(el("a", { href: "javascript:alert(1)" }) as RenderNode)).toThrow(
      /href_scheme_not_allowed/,
    );
    expect(() => treeToDom(el("img") as RenderNode)).toThrow(/tag_not_allowed/);
    expect(() =>
      treeToDom({ kind: "text", value: "x", extra: true } as unknown as RenderNode),
    ).toThrow(/unexpected_field/);
  });

  it("table 结构（thead/tbody/tr/th/td + colspan/rowspan）可以建出来", () => {
    const dom = treeToDom(
      el("table", undefined, [
        el("thead", undefined, [el("tr", undefined, [el("th", { colspan: "2" }, [text("h")])])]),
        el("tbody", undefined, [
          el("tr", undefined, [
            el("td", { rowspan: "2" }, [text("a")]),
            el("td", undefined, [text("b")]),
          ]),
        ]),
      ]) as RenderNode,
    ) as HTMLElement;
    expect(dom.querySelector("th")?.getAttribute("colspan")).toBe("2");
    expect(dom.querySelector("td")?.getAttribute("rowspan")).toBe("2");
  });
});
