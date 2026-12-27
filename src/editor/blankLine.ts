// 空行口径（spec §3.1「拆分 / 合并」、§3.5「块分隔」）：CommonMark 的 blank line 只由
// ASCII 空格（U+0020）与制表符组成。`U+3000` 全角空格与 `NBSP` 是正文内容——Tab 缩进
// 会写入 U+3000×2，`.trim() === ""` 会把它们误当空行（M-03）。
//
// 全栈统一走本模块，不再各写 `text.trim() === ""`。

/** 该行是否只由 ASCII 空格 / 制表符（可带行尾 `\r`）组成——即 CommonMark 空行。 */
export function isBlankLine(text: string): boolean {
  return /^[ \t]*\r?$/.test(text);
}

/** 字符串是否全是 ASCII 空白（空格 / 制表符 / 换行 / 回车）——块间空隙判据。 */
export function isAsciiWhitespace(text: string): boolean {
  return /^[ \t\r\n]*$/.test(text);
}
