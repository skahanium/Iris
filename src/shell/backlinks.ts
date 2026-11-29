// S3：反链面板的数据整理。分组与摘录是纯函数，便于测试。

import type { LinkRecord } from "../ipc/bindings/LinkRecord";

export interface BacklinkGroup {
  sourceDoc: string;
  items: LinkRecord[];
}

export interface BacklinkExcerpt {
  before: string;
  ref: string;
  after: string;
}

const TERMINAL_ID_RE = /\s+\^[a-z0-9]{5}\s*$/;

/** 按来源文档分组；索引查询已按 source_doc 排序，分组保持该顺序。 */
export function groupBacklinks(items: LinkRecord[]): BacklinkGroup[] {
  const groups: BacklinkGroup[] = [];
  for (const item of items) {
    const last = groups[groups.length - 1];
    if (last && last.sourceDoc === item.source_doc) {
      last.items.push(item);
    } else {
      groups.push({ sourceDoc: item.source_doc, items: [item] });
    }
  }
  return groups;
}

/** 上下文摘录：把原始链接替换成朱砂内联引用标记，去掉块尾 ID。 */
export function backlinkExcerpt(item: LinkRecord): BacklinkExcerpt {
  const text = item.source_text.replace(TERMINAL_ID_RE, "").trim();
  const marker = item.snapshot ? `［${item.snapshot}］` : "［引用］";
  const at = item.raw ? text.indexOf(item.raw) : -1;
  if (at < 0) return { before: text, ref: marker, after: "" };
  return {
    before: text.slice(0, at),
    ref: marker,
    after: text.slice(at + item.raw.length),
  };
}

/** 当前光标块的反链用朱砂左线区分。 */
export function isCurrentBlock(
  item: LinkRecord,
  currentBlockId: string | null,
): boolean {
  return !!currentBlockId && item.target_block === currentBlockId;
}

/** 来源文档显示名：优先标题，退回路径。 */
export function sourceTitle(
  sourceDoc: string,
  titles: Record<string, string>,
): string {
  return titles[sourceDoc] || sourceDoc;
}
