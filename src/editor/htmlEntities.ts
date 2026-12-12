// HTML 实体解码（表格网格、表格单元格内联、标记显隐共用，v0.11.21）。
//
// 为什么单独成模块：`tableGrid` 是纯模型层，`tableCellInline` 是渲染层，
// `markerHide` 是标记显隐层；三处都需要同一套实体口径。此前表格网格只认
// 6 个命名实体，`&copy;` 解析后仍是字面，结构命令重写时 escapeHtmlText 又把
// `&` 转成 `&amp;` → 写盘变成 `&amp;copy;`，不可逆。
//
// 命名实体用 `textarea` 解码（不解析元素、不执行脚本，覆盖完整 HTML5 实体表）；
// 数值实体显式校验并拒绝 0（NUL）、孤立代理项与越界码点——这些字符写进 DOM
// 或文件都会破坏文本层。

/** 实体解码（spec §2.7.1：实体按 §2.7 解码口径显示为字符）；未知/非法实体保持原文。 */
export function decodeEntity(src: string): string {
  const num = /^&#(x[0-9a-f]+|[0-9]+);$/i.exec(src);
  if (num) {
    const raw = num[1];
    const code = raw.toLowerCase().startsWith("x")
      ? Number.parseInt(raw.slice(1), 16)
      : Number.parseInt(raw, 10);
    if (!Number.isFinite(code) || code <= 0 || code > 0x10ffff) return src;
    if (code >= 0xd800 && code <= 0xdfff) return src; // 孤立代理项
    try {
      return String.fromCodePoint(code);
    } catch {
      return src;
    }
  }
  if (/^&[a-z][a-z0-9]*;$/i.test(src)) {
    const el = document.createElement("textarea");
    el.innerHTML = src;
    const decoded = el.value;
    return decoded.length > 0 ? decoded : src;
  }
  return src;
}

const ENTITY_RE = /&#[xX][0-9a-fA-F]+;|&#[0-9]+;|&[a-zA-Z][a-zA-Z0-9]*;/g;

/**
 * 一段文本里的实体全解码；**数值实体非法时抛错**（表格网格 fail-closed）。
 *
 * 未知命名实体按 HTML 语义保留字面（随后 `escapeHtmlText` 会把它转成
 * `&amp;unknown;`，再解析仍是字面 `&unknown;`，语义稳定）。
 */
export function decodeEntitiesStrict(src: string): string {
  return src.replace(ENTITY_RE, (token) => {
    const decoded = decodeEntity(token);
    if (decoded === token && /^&#/i.test(token)) {
      throw new Error(`HTML 表格实体越界：${token}`);
    }
    return decoded;
  });
}
