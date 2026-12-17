// 空白文档的判定与销毁（v0.12.16；spec §3.2「文档标签」）。
//
// 背景：`createDoc` 在点「+」的那一刻就 `doc.create` 落盘（名 `未命名` / `未命名 N`、
// content `""`），而关闭标签只清 tab 与 session、从不碰文件——无意义的空白文件会
// 永久堆积。规则（用户口径）：**文档实质空白且文件名仍是被自动生成的默认名**时，
// 关闭标签即物理销毁（不进回收站、不弹确认）。
//
// 判定口径（长期主义，三条都刻意从严，宁可留着也不误删）：
//   1. 名称：basename 匹配 `UNTITLED_NAME_RE`——正则与 `untitledName` **同源同文件**，
//      命名方案若改动，判定自动跟着走，不会两处漂移；
//   2. 内容：**磁盘**文本仅由 ASCII 空白（空格 / 制表符 / CR / LF）组成。U+3000 全角
//      空格、NBSP、零宽字符、BOM 一律算「有内容」——与 `isBlockGapLine` 的 blank line
//      判据同口径（Tab 缩进会写入 U+3000×2）。任何一次刻意输入都算内容；
//   3. 时点：关闭时先走既有冲刷（`flushBeforeNavigate`），再读盘判定；磁盘有内容
//      （哪怕缓冲是空的）就不销毁，避免吞掉外部写入。
//
// 销毁复用既有 `doc.delete`（物理删除 + expectedHash 写入闸门 + 索引清理 + 事件），
// 不新增命令面。已知边界：用户手动建的空 `未命名.md` 同样会被销毁——按名字 + 内容
// 无从区分来源，而内容为空意味着没有数据损失。

/** 自动生成的默认名：与 `untitledName` 同源。 */
export const UNTITLED_NAME_RE = /^未命名(?: \d+)?\.md$/;

/** 第 n 个自动生成的默认名（n ≥ 1）。 */
export function untitledName(n: number): string {
  return n === 1 ? "未命名" : `未命名 ${n}`;
}

/** 文本是否「实质空白」：仅 ASCII 空白（全角空格 / NBSP / BOM 都算内容）。 */
export function isBlankText(text: string): boolean {
  return /^[ \t\r\n]*$/.test(text);
}

/** 该相对路径是否仍是被自动生成的默认名。 */
export function isUntitledPath(relPath: string): boolean {
  const base = relPath.split("/").pop() ?? relPath;
  return UNTITLED_NAME_RE.test(base);
}

/** 默认名 + 磁盘内容空白 → 关闭时可以销毁。 */
export function isDiscardable(relPath: string, diskText: string): boolean {
  return isUntitledPath(relPath) && isBlankText(diskText);
}

export interface DiscardDeps {
  /** 读盘（返回磁盘文本与 hash）；失败由调用方兜底。 */
  read: (relPath: string) => Promise<{ text: string; hash: string }>;
  /** 物理删除（`doc.delete`，带 expectedHash 闸门）。 */
  remove: (relPath: string, expectedHash: string) => Promise<unknown>;
}

/**
 * 关闭标签时调用：默认名 + 磁盘空白 → 物理删除，返回 true；否则（含读盘 / 删除失败）
 * 返回 false，**绝不阻塞关闭流程**。
 */
export async function discardBlankDoc(relPath: string, deps: DiscardDeps): Promise<boolean> {
  if (!isUntitledPath(relPath)) return false;
  let disk: { text: string; hash: string };
  try {
    disk = await deps.read(relPath);
  } catch {
    return false; // 文件已不在 / 读不到：交给既有「缺失文档」流程
  }
  if (!isBlankText(disk.text)) return false;
  try {
    await deps.remove(relPath, disk.hash);
    return true;
  } catch {
    return false; // 外部改写（WRITE_CONFLICT）等：保留文件，不阻塞关闭
  }
}
