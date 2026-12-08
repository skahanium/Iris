// Iris 的共享 Markdown parser（v0.7.1 S1；ADR-0028）。
//
// 此前同一份文档在**两套语法**下解析：编辑器状态树用 `markdown({ extensions: GFM })`
// （CommonMark + GFM），而 blockIds / linkDisplay / linkHover / linkCompletion 各自用
// lang-markdown 的 `markdownLanguage.parser`（CommonMark + GFM **+ 上下标 + emoji 短码**）。
// spec §2.7.1（v0.44）明确「Iris 方言不含上标 / 下标 / emoji 短码」，两套语法会让
// 同一文档在两处得到不同节点（例如 `^x^` / `~x~` / `:smile:`），语义漂移。
//
// 本模块导出**唯一**的 grammar：CommonMark + GFM（表格 / 任务列表 / 删除线 / 自动链接）。
// 编辑器状态树用 `markdown({ extensions: GFM })` 装配出等价的 parser；下面四个模块
// 全部改用本模块的实例。任何一方改语法，必须同时改另一方——parity 由
// `src/editor/__tests__/markdownParser.test.ts` 锁住。

import { GFM, parser as baseParser } from "@lezer/markdown";

/** CommonMark + GFM；**不含**上标 / 下标 / emoji 短码（spec §2.7.1 v0.44）。 */
export const gfmParser = baseParser.configure([GFM]);
