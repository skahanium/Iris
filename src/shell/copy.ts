// UI 文案映射：枚举、错误与索引提示只在宿主层翻译，不污染内核错误。

import type { ScanWarningKind } from "../ipc/bindings/ScanWarningKind";

const WARNING_LABELS: Record<ScanWarningKind, string> = {
  duplicate_nfc: "NFC 重名",
  case_conflict: "大小写冲突",
  invalid_name: "名称非法",
  non_utf8_path: "非 UTF-8 路径",
  unreadable: "不可读",
  symlink_outside: "符号链接越界",
  dialect: "方言版本",
};

export function scanWarningLabel(kind: ScanWarningKind): string {
  return WARNING_LABELS[kind] ?? kind;
}

/** 后端错误是契约文本；这里只把常见的创建失败换成可操作提示。 */
export function newFolderErrorText(raw: string): string {
  if (raw.includes("目标已存在")) {
    return "已有同名文件夹，请换一个名称。";
  }
  if (raw.includes("名称非法")) {
    return "名称不可用：不能为空、不能以 . 开头，且不能包含 /。";
  }
  if (raw.includes("父目录") && raw.includes("不存在")) {
    return "当前位置已不存在，请重新选择文件夹。";
  }
  if (raw.includes("权限") || raw.toLowerCase().includes("permission")) {
    return "没有权限在这里创建文件夹。";
  }
  return raw;
}

/** Rust 错误已带“索引不可用：”前缀时不再重复。 */
export function indexErrorText(message: string | undefined): string {
  const text = message?.trim() || "请稍后重试";
  return text.startsWith("索引不可用") ? text : `索引不可用：${text}`;
}

/**
 * 重复出现的前置条件提示（v0.10.2，debt C18）。
 *
 * 此前「先打开一篇文档」在 9 处各写一遍，「先打开一个文件夹 / 库 / 文档」三种
 * 说法混用——同一件事在界面上有四种口径。这里收成常量，措辞统一：
 * `库` = vault（用户可见词），`文档` = 一篇 .md。
 */
export const UI_COPY = {
  needDoc: "先打开一篇文档",
  needVault: "先打开一个库",
  saveIncomplete: "保存未完成",
  indexUnavailable: "索引不可用",
} as const;
