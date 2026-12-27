// v0.15.0 阶段 3：粘贴处理器（spec §3.1「粘贴」）。
//
// 优先级：
// 1. 剪贴板含图片文件 → 经内核写入命令 `doc.saveAsset` 原子落盘到文档同级 `assets/`，
//    成功后插入标准图片链接 `![图片](<path>)`；落盘失败 / 不支持的类型显式提示且不插入
//    任何坏链接。
// 2. 剪贴板含 HTML 富文本 → 清洗为 CommonMark / GFM 后插入（直接丢弃样式与脚本）。
// 3. 纯文本 → 不拦截，交给 CM6 默认粘贴。
//
// 每次粘贴（含异步图片落盘完成后的插入）都是一次 CM6 事务，进入撤销栈并触发自动保存。

import { Prec, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { errorText } from "../shared/errorText";
import { htmlToMarkdown } from "./htmlToMarkdown";

/** 粘贴的跨层依赖：由 App 注入（editor 不 import ipc 的值）。 */
export interface PasteDeps {
  /** 当前文档 vault 相对路径；空串 = 无文档（图片粘贴显式失败）。 */
  docPath: string;
  /** 内核写入命令 `doc.saveAsset`：图片字节 base64 落盘并返回 vault 相对路径。 */
  saveAsset: (args: {
    doc: string;
    ext: string;
    data: string;
  }) => Promise<{ path: string }>;
  /** 失败提示（App 注入 → toast）；任何失败都不得静默。 */
  onError: (message: string) => void;
}

const IMAGE_MIME_EXT: Readonly<Record<string, string>> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/jpg": "jpg",
  "image/gif": "gif",
  "image/webp": "webp",
};

interface ClipboardItemLike {
  kind?: string;
  type?: string;
  getAsFile?: () => File | null;
}

function imageFromClipboard(data: DataTransfer): File | null {
  const items: ArrayLike<ClipboardItemLike> | null | undefined = data.items;
  if (items) {
    for (const item of Array.from(items)) {
      if (item.kind !== "file" || !item.type?.startsWith("image/")) continue;
      const file = item.getAsFile?.();
      if (file) return file;
    }
  }
  const files: ArrayLike<File> | null | undefined = data.files;
  if (files) {
    for (const file of Array.from(files)) {
      if (file.type?.startsWith("image/")) return file;
    }
  }
  return null;
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const out = String(reader.result ?? "");
      const comma = out.indexOf(",");
      resolve(comma >= 0 ? out.slice(comma + 1) : out);
    };
    reader.onerror = () => reject(reader.error ?? new Error("读取剪贴板图片失败"));
    reader.readAsDataURL(blob);
  });
}

function formatDestination(path: string): string {
  return /[\s()<>]/.test(path)
    ? `<${path.replace(/</g, "%3C").replace(/>/g, "%3E")}>`
    : path;
}

function insertReplacement(view: EditorView, insert: string, from: number, to: number): void {
  const len = view.state.doc.length;
  const safeFrom = Math.max(0, Math.min(from, len));
  const safeTo = Math.max(safeFrom, Math.min(to, len));
  view.dispatch({
    changes: { from: safeFrom, to: safeTo, insert },
    selection: { anchor: safeFrom + insert.length },
    userEvent: "input.paste",
    scrollIntoView: true,
  });
}

function imageExtension(file: File): string | null {
  const mime = (file.type || "").split(";")[0].trim().toLowerCase();
  return IMAGE_MIME_EXT[mime] ?? null;
}

async function insertImageFromClipboard(
  file: File,
  view: EditorView,
  deps: PasteDeps,
  selection: { from: number; to: number },
): Promise<void> {
  const ext = imageExtension(file);
  if (!ext) {
    deps.onError("不支持粘贴该图片格式（仅支持 png / jpg / gif / webp）；未插入链接");
    return;
  }
  if (!deps.docPath) {
    deps.onError("无法粘贴图片：当前没有打开的文档；未插入链接");
    return;
  }
  let base64: string;
  try {
    base64 = await blobToBase64(file);
  } catch (e: unknown) {
    deps.onError(`读取剪贴板图片失败：${errorText(e)}；未插入链接`);
    return;
  }
  if (!base64) {
    deps.onError("剪贴板图片为空；未插入链接");
    return;
  }
  let saved: { path: string };
  try {
    saved = await deps.saveAsset({ doc: deps.docPath, ext, data: base64 });
  } catch (e: unknown) {
    deps.onError(`图片保存失败：${errorText(e)}；未插入链接`);
    return;
  }
  const path = typeof saved?.path === "string" ? saved.path.trim() : "";
  if (!path) {
    deps.onError("图片保存失败：内核未返回附件路径；未插入链接");
    return;
  }
  if (!view.dom.isConnected) return;
  const snippet = `![图片](${formatDestination(path)})`;
  insertReplacement(view, snippet, selection.from, selection.to);
}

/**
 * 处理一次 paste 事件。返回 `true` 表示已接管（调用方 / CM6 不再执行默认粘贴）。
 * 导出纯函数便于单元测试直接驱动。
 */
export function handlePaste(
  event: ClipboardEvent,
  view: EditorView,
  deps: PasteDeps,
): boolean {
  if (view.composing) return false;
  const data = event.clipboardData;
  if (!data) return false;

  if (view.state.readOnly) {
    // 只读态（冲突 / 属性写回 / 导航锁）：不落盘、不改文档；阻止浏览器默认插入。
    const hasPayload =
      imageFromClipboard(data) !== null ||
      (data.getData("text/html") ?? "").trim() !== "" ||
      (data.getData("text/plain") ?? "") !== "";
    if (hasPayload) {
      event.preventDefault();
      return true;
    }
    return false;
  }

  const image = imageFromClipboard(data);
  if (image) {
    event.preventDefault();
    const { from, to } = view.state.selection.main;
    void insertImageFromClipboard(image, view, deps, { from, to });
    return true;
  }

  let html: string;
  try {
    html = data.getData("text/html") ?? "";
  } catch {
    html = "";
  }
  if (html.trim() !== "") {
    let markdown: string;
    try {
      markdown = htmlToMarkdown(html);
    } catch (e: unknown) {
      deps.onError(`富文本转换失败：${errorText(e)}；未插入内容`);
      event.preventDefault();
      return true;
    }
    if (markdown) {
      event.preventDefault();
      const { from, to } = view.state.selection.main;
      insertReplacement(view, markdown, from, to);
      return true;
    }
  }
  // 纯文本（或清洗后为空）：走 CM6 默认粘贴。
  return false;
}

/** 粘贴扩展：由 DocEditor 挂载；依赖经 App 注入。 */
export function pasteExtension(deps: PasteDeps): Extension {
  return Prec.highest(
    EditorView.domEventHandlers({
      paste: (event, view) => handlePaste(event, view, deps),
    }),
  );
}
