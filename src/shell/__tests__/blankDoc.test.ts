// 空白文档判定与销毁（v0.12.16；spec §3.2「文档标签」）。
//
// 判据三条：默认名（与 `untitledName` 同源的正则）· 磁盘文本仅 ASCII 空白 · 读盘/删除
// 失败一律放行不阻塞关闭。这里锁住「宁可留着也不误删」的边界。

import { describe, expect, it, vi } from "vitest";
import {
  UNTITLED_NAME_RE,
  discardBlankDoc,
  isBlankText,
  isUntitledPath,
  untitledName,
} from "../blankDoc";

describe("untitledName / UNTITLED_NAME_RE 同源", () => {
  it("第 1 个是「未命名」，其后带序号", () => {
    expect(untitledName(1)).toBe("未命名");
    expect(untitledName(2)).toBe("未命名 2");
    expect(untitledName(100)).toBe("未命名 100");
  });

  it("生成的名字 + .md 一定匹配判定正则（n 取 1..100）", () => {
    for (let n = 1; n <= 100; n += 1) {
      expect(UNTITLED_NAME_RE.test(`${untitledName(n)}.md`)).toBe(true);
    }
  });
});

describe("isUntitledPath", () => {
  it("默认名（含目录前缀）算未改名", () => {
    expect(isUntitledPath("未命名.md")).toBe(true);
    expect(isUntitledPath("未命名 2.md")).toBe(true);
    expect(isUntitledPath("笔记/未命名 100.md")).toBe(true);
  });

  it("改过名 / 非 md / 序号写法不同都不算", () => {
    expect(isUntitledPath("笔记.md")).toBe(false);
    expect(isUntitledPath("未命名x.md")).toBe(false);
    expect(isUntitledPath("未命名 .md")).toBe(false);
    expect(isUntitledPath("未命名 2.txt")).toBe(false);
    expect(isUntitledPath("未命名.md.md")).toBe(false);
    expect(isUntitledPath("未命名 02.md")).toBe(true); // 数字串仍是默认名形态
  });
});

describe("isBlankText", () => {
  it("空串与纯 ASCII 空白算实质空白", () => {
    expect(isBlankText("")).toBe(true);
    expect(isBlankText("\n")).toBe(true);
    expect(isBlankText(" \t\r\n ")).toBe(true);
  });

  it("任何刻意输入都算内容（全角空格 / NBSP / BOM / frontmatter / 只有 ^id）", () => {
    expect(isBlankText("\u3000")).toBe(false);
    expect(isBlankText("\u00a0")).toBe(false);
    expect(isBlankText("\ufeff")).toBe(false);
    expect(isBlankText("a")).toBe(false);
    expect(isBlankText("---\ntitle: x\n---")).toBe(false);
    expect(isBlankText("^abc12")).toBe(false);
  });
});

describe("两条判据的组合（销毁条件）", () => {
  it("默认名 + 空白才可销毁", () => {
    const discardable = (path: string, text: string) =>
      isUntitledPath(path) && isBlankText(text);
    expect(discardable("未命名.md", "")).toBe(true);
    expect(discardable("未命名.md", "正文")).toBe(false);
    expect(discardable("笔记.md", "")).toBe(false);
  });
});

describe("discardBlankDoc", () => {
  const deps = (over: Partial<Parameters<typeof discardBlankDoc>[1]> = {}) => ({
    read: vi.fn(async () => ({ text: "", hash: "h-blank" })),
    remove: vi.fn(async () => undefined),
    ...over,
  });

  it("默认名 + 磁盘空白 → 物理删除（带磁盘 hash 作闸门）", async () => {
    const d = deps();
    await expect(discardBlankDoc("未命名.md", d)).resolves.toBe(true);
    expect(d.read).toHaveBeenCalledWith("未命名.md");
    expect(d.remove).toHaveBeenCalledWith("未命名.md", "h-blank");
  });

  it("改过名 → 连盘都不读", async () => {
    const d = deps();
    await expect(discardBlankDoc("笔记.md", d)).resolves.toBe(false);
    expect(d.read).not.toHaveBeenCalled();
    expect(d.remove).not.toHaveBeenCalled();
  });

  it("磁盘有内容（哪怕缓冲是空的）→ 保留，不吞外部写入", async () => {
    const d = deps({ read: vi.fn(async () => ({ text: "外部写入", hash: "h-ext" })) });
    await expect(discardBlankDoc("未命名.md", d)).resolves.toBe(false);
    expect(d.remove).not.toHaveBeenCalled();
  });

  it("读盘失败（文件已不在）→ 放行，交给既有缺失文档流程", async () => {
    const d = deps({
      read: vi.fn(async () => {
        throw new Error("NOT_FOUND");
      }),
    });
    await expect(discardBlankDoc("未命名.md", d)).resolves.toBe(false);
    expect(d.remove).not.toHaveBeenCalled();
  });

  it("删除失败（WRITE_CONFLICT）→ 保留文件，不阻塞关闭", async () => {
    const d = deps({
      remove: vi.fn(async () => {
        throw new Error("WRITE_CONFLICT");
      }),
    });
    await expect(discardBlankDoc("未命名.md", d)).resolves.toBe(false);
  });
});
