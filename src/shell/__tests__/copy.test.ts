import { describe, expect, it } from "vitest";
import {
  indexErrorText,
  newFolderErrorText,
  scanWarningLabel,
} from "../copy";

describe("UI 文案映射", () => {
  it("扫描警告类别显示中文", () => {
    expect(scanWarningLabel("case_conflict")).toBe("大小写冲突");
    expect(scanWarningLabel("duplicate_nfc")).toBe("NFC 重名");
    expect(scanWarningLabel("unreadable")).toBe("不可读");
  });

  it("新建文件夹错误给出可操作提示", () => {
    expect(newFolderErrorText("目标已存在")).toContain("同名文件夹");
    expect(newFolderErrorText("名称非法")).toContain("不能包含 /");
    expect(newFolderErrorText("父目录不存在")).toContain("重新选择");
    expect(newFolderErrorText("其它错误")).toBe("其它错误");
  });

  it("索引错误不重复前缀", () => {
    expect(indexErrorText("索引不可用：只读")).toBe("索引不可用：只读");
    expect(indexErrorText("数据库忙")).toBe("索引不可用：数据库忙");
    expect(indexErrorText(undefined)).toBe("索引不可用：请稍后重试");
  });
});
