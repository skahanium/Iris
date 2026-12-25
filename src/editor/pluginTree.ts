// 声明式渲染树的前端校验 / DOM 构建（M6-8G，`docs/plugins.md` §6）。
//
// 插件围栏渲染器返回的是一棵有界声明式树（`{kind:"text"|"element", …}`）。宿主 IPC
// `plugin_render` 已在返回前校验一次（`crates/iris-plugin-host/src/render_tree.rs`），
// 外壳在注入 DOM **之前**按同一套规则再校验一次：两侧都拒绝未通过校验的树，任何一侧
// 都不把原始树放进 DOM（契约：宿主先校验后渲染）。
//
// 规则逐项镜像 `render_tree.rs`（tag / 属性白名单、href scheme、span、lang、全部上限
// 与 path/reason 短词）。两侧各有一份白名单与上限：TS 侧由 `pluginTree.test.ts` 锁定，
// Rust 侧由 `render_tree.rs` 的单测锁定，**没有跨语言对拍测试**——改规则必须两侧同改，
// 并各自补断言。
//
// 渲染（`treeToDom`）只做三件事：`document.createElement`、`textContent`、
// `setAttribute`——**不用 innerHTML**，文本一律走文本节点。
//
// R7：本文件不做任何语法解析（不 import @lezer / markdownParser，不调用任何 parse 入口）。

import type { RenderNode } from "../ipc/bindings/RenderNode";

/** 允许的 tag 白名单（17 个，与 `render_tree.rs::ALLOWED_TAGS` 同序同集）。 */
export const ALLOWED_TAGS: readonly string[] = [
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
];

/** 上限（与 Rust 常量逐个对齐）。 */
export const MAX_DEPTH = 8;
export const MAX_NODES = 512;
export const MAX_TEXT_BYTES = 8 * 1024;
export const MAX_TREE_JSON_BYTES = 256 * 1024;
export const MAX_ATTRS = 4;
export const MAX_ATTR_VALUE_BYTES = 256;
export const MAX_CHILDREN = 64;
export const MAX_SPAN = 16;

/** 校验失败的两类（对应 IPC 错误码 `RENDER_TREE_INVALID` / `RENDER_TOO_LARGE`）。 */
export type TreeErrorKind = "invalid" | "too_large";

export interface TreeError {
  kind: TreeErrorKind;
  /** 首个问题节点的路径：根 `$`，子节点 `$.children[2]` … */
  path: string;
  /** 短词（与 Rust 侧 `reason` 同一个词表）。 */
  reason: string;
}

const fail = (
  kind: TreeErrorKind,
  path: string,
  reason: string,
): { ok: false; error: TreeError } => ({
  ok: false,
  error: { kind, path, reason },
});

export type TreeValidation =
  | { ok: true; node: RenderNode }
  | { ok: false; error: TreeError };

/** 镜像 Rust `char::is_control() || char::is_whitespace()`（不用带控制字符的 regex 字面量）。 */
function hasControlOrSpace(value: string): boolean {
  for (const ch of value) {
    const c = ch.codePointAt(0) ?? 0;
    const control = c <= 0x1f || (c >= 0x7f && c <= 0x9f);
    // Rust `is_whitespace` 覆盖 Unicode White_Space（含 NBSP 等）；JS `\s` 大致同集。
    if (control || /\s/.test(ch)) return true;
  }
  return false;
}

/** 属性名是否对某个 tag 放行（镜像 `render_tree.rs::attr_allowed`）。 */
export function attrAllowed(tag: string, name: string): boolean {
  switch (tag) {
    case "a":
      return name === "href" || name === "title";
    case "th":
    case "td":
      return name === "colspan" || name === "rowspan";
    case "code":
      return name === "lang";
    default:
      return false;
  }
}

/** UTF-8 字节数（Rust 侧的上限都是字节数，不是 UTF-16 长度）。 */
export function utf8Bytes(value: string): number {
  let n = 0;
  for (const ch of value) {
    const c = ch.codePointAt(0) ?? 0;
    n += c <= 0x7f ? 1 : c <= 0x7ff ? 2 : c <= 0xffff ? 3 : 4;
  }
  return n;
}

function checkAttrValue(tag: string, name: string, value: string): string | null {
  if (tag === "a" && name === "href") {
    const ok =
      value.startsWith("https://") ||
      value.startsWith("http://") ||
      value.startsWith("mailto:");
    if (!ok) return "href_scheme_not_allowed";
    if (hasControlOrSpace(value)) return "href_has_control_or_space";
    return null;
  }
  if (tag === "a" && name === "title") return null;
  if ((tag === "th" || tag === "td") && (name === "colspan" || name === "rowspan")) {
    // 镜像 Rust `u32::from_str`：空串 / 非十进制数字 / 超出 u32 → `span_not_integer`；
    // 解析成功但不在 1..=16 → `span_out_of_range`。
    if (value.length === 0 || !/^[0-9]+$/.test(value)) return "span_not_integer";
    const n = Number(value);
    if (!Number.isInteger(n) || n > 0xffffffff) return "span_not_integer";
    if (n < 1 || n > MAX_SPAN) return "span_out_of_range";
    return null;
  }
  if (tag === "code" && name === "lang") {
    const ok = value.length >= 1 && value.length <= 16 && /^[a-z0-9+#.-]+$/.test(value);
    return ok ? null : "lang_invalid";
  }
  return "attr_not_allowed";
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * 校验一整棵树。输入是 `unknown`（IPC 边界上什么都可能是），绝不信任形状。
 */
export function validateTree(value: unknown): TreeValidation {
  // 整树 JSON 字节上限：先用序列化长度粗判（与 Rust 同口径），超大的树不逐节点遍历。
  // 序列化失败（循环引用 / BigInt）→ 按非法树处理。
  let jsonLen: number;
  try {
    jsonLen = utf8Bytes(JSON.stringify(value) ?? "");
  } catch {
    return fail("invalid", "$", "node_not_object");
  }
  if (jsonLen > MAX_TREE_JSON_BYTES) return fail("too_large", "$", "tree_too_large");

  let nodes = 0;
  let failure: TreeError | null = null;

  const walk = (node: unknown, path: string, depth: number): void => {
    if (failure) return;
    if (depth > MAX_DEPTH) {
      failure = { kind: "too_large", path, reason: "too_deep" };
      return;
    }
    nodes += 1;
    if (nodes > MAX_NODES) {
      failure = { kind: "too_large", path, reason: "too_many_nodes" };
      return;
    }
    if (!isRecord(node)) {
      failure = { kind: "invalid", path, reason: "node_not_object" };
      return;
    }
    const kind = node.kind;
    if (typeof kind !== "string") {
      failure = { kind: "invalid", path, reason: "missing_kind" };
      return;
    }
    if (kind === "text") {
      const keys = Object.keys(node);
      // 只允许 kind + value 两个字段（字段顺序无关）。
      if (keys.length !== 2 || !keys.includes("kind") || !keys.includes("value")) {
        failure = { kind: "invalid", path, reason: "unexpected_field" };
        return;
      }
      if (typeof node.value !== "string") {
        failure = { kind: "invalid", path, reason: "value_not_string" };
        return;
      }
      if (utf8Bytes(node.value) > MAX_TEXT_BYTES) {
        failure = { kind: "too_large", path, reason: "text_too_large" };
      }
      return;
    }
    if (kind === "element") {
      for (const key of Object.keys(node)) {
        if (!["kind", "tag", "attrs", "children"].includes(key)) {
          failure = { kind: "invalid", path, reason: "unexpected_field" };
          return;
        }
      }
      if (typeof node.tag !== "string") {
        failure = { kind: "invalid", path, reason: "tag_not_string" };
        return;
      }
      if (!ALLOWED_TAGS.includes(node.tag)) {
        failure = { kind: "invalid", path, reason: "tag_not_allowed" };
        return;
      }
      if (node.attrs !== undefined) {
        if (!isRecord(node.attrs)) {
          failure = { kind: "invalid", path, reason: "attrs_not_object" };
          return;
        }
        // Rust 的 JSON map 迭代按 key 字典序（BTreeMap）；这里同样排序，保证「首个问题
        // 属性」在两侧是同一个。
        const entries = Object.entries(node.attrs).sort(([a], [b]) =>
          a < b ? -1 : a > b ? 1 : 0,
        );
        if (entries.length > MAX_ATTRS) {
          failure = { kind: "too_large", path, reason: "too_many_attrs" };
          return;
        }
        for (const [name, raw] of entries) {
          if (!attrAllowed(node.tag, name)) {
            failure = { kind: "invalid", path, reason: "attr_not_allowed" };
            return;
          }
          if (typeof raw !== "string") {
            failure = { kind: "invalid", path, reason: "attr_not_string" };
            return;
          }
          if (utf8Bytes(raw) > MAX_ATTR_VALUE_BYTES) {
            failure = { kind: "too_large", path, reason: "attr_too_large" };
            return;
          }
          const reason = checkAttrValue(node.tag, name, raw);
          if (reason !== null) {
            failure = { kind: "invalid", path, reason };
            return;
          }
        }
      }
      if (node.children !== undefined) {
        if (!Array.isArray(node.children)) {
          failure = { kind: "invalid", path, reason: "children_not_array" };
          return;
        }
        if (node.children.length > MAX_CHILDREN) {
          failure = { kind: "too_large", path, reason: "too_many_children" };
          return;
        }
        node.children.forEach((child, i) => {
          walk(child, `${path}.children[${i}]`, depth + 1);
        });
      }
      return;
    }
    failure = { kind: "invalid", path, reason: "unknown_kind" };
  };

  walk(value, "$", 1);
  if (failure) return { ok: false, error: failure };
  return { ok: true, node: value as RenderNode };
}

/**
 * 把**已通过 `validateTree`** 的树建成熟 DOM。只使用安全 API：
 * `createElement` / `textContent` / `setAttribute`——不拼 HTML，不写 `style`。
 *
 * 调用方必须先 `validateTree` 且只在 `ok` 分支调用；这里再守一道（防御性）：
 * 校验失败抛出，绝不把未校验树注入 DOM。
 */
export function treeToDom(node: RenderNode): Node {
  const check = validateTree(node);
  if (!check.ok) {
    throw new Error(`渲染树未通过校验：${check.error.path} ${check.error.reason}`);
  }
  return buildNode(check.node);
}

function buildNode(node: RenderNode): Node {
  if (node.kind === "text") return document.createTextNode(node.value);
  const el = document.createElement(node.tag);
  if (node.attrs) {
    for (const [name, value] of Object.entries(node.attrs)) {
      if (value === undefined) continue;
      el.setAttribute(name, value);
    }
  }
  for (const child of node.children ?? []) el.appendChild(buildNode(child));
  return el;
}
