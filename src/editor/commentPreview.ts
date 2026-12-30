// HTML 注释徽记与预览（v0.15.2 步骤 09；spec §2.7.1 / §3.1 v0.61）。
//
// 正文注释与表格单元格内注释共用同一套 DOM 口径：
// - 默认折叠为一行「注释 · 首行预览」（超长截断，不占正文排版）；
// - 点击徽记展开多行纯文本预览（不可编辑），再点收起；
// - 预览内「编辑」入口交由调用方提供（正文 widget 进入源码区间，表格单元格由表格组件
//   进入单元格源码）；无编辑上下文时禁用，避免死控件。
//
// 徽记染色用 `--text-secondary`（与语法标记 `--text-marker` 可区分，规则 13）。

/** 折叠态首行预览的最大字符数（超出以「…」截断）。 */
export const COMMENT_PREVIEW_MAX = 36;

export interface CommentPreviewParts {
  /** 去掉 `<!--` / `-->` 后的多行正文（行尾归一、去公共缩进）。 */
  body: string;
  /** 折叠态展示的首行预览（空白折叠、超长截断）。 */
  preview: string;
}

function stripCommentMarkers(raw: string): string {
  const open = raw.indexOf("<!--");
  const start = open >= 0 ? open + 4 : 0;
  const close = raw.indexOf("-->", start);
  return raw.slice(start, close >= 0 ? close : raw.length);
}

function truncatePreview(line: string): string {
  const chars = [...line];
  if (chars.length <= COMMENT_PREVIEW_MAX) return line;
  return `${chars.slice(0, COMMENT_PREVIEW_MAX).join("")}…`;
}

export function parseCommentPreview(raw: string): CommentPreviewParts {
  const normalized = stripCommentMarkers(raw).replace(/\r\n?/g, "\n");
  const lines = normalized.split("\n");
  while (lines.length > 0 && lines[0].trim() === "") lines.shift();
  while (lines.length > 0 && lines[lines.length - 1].trim() === "") lines.pop();
  // 首行紧贴 `<!--` 时的空白是分隔空白，不是缩进（`<!-- 注释 -->`）。
  if (!normalized.startsWith("\n") && lines.length > 0) {
    lines[0] = lines[0].trimStart();
  }
  const indents = lines
    .filter((line) => line.trim() !== "")
    .map((line) => /^[\t ]*/.exec(line)?.[0].length ?? 0);
  const common = indents.length > 0 ? Math.min(...indents) : 0;
  const body = lines
    .map((line) => {
      if (line.trim() === "") return "";
      const dedented = line.slice(Math.min(common, line.length));
      return dedented.replace(/[\t ]+$/, "");
    })
    .join("\n");
  const firstLine = (body.split("\n").find((line) => line.trim() !== "") ?? "")
    .replace(/\s+/g, " ")
    .trim();
  return { body, preview: truncatePreview(firstLine) };
}

export interface CommentNodeOptions {
  /** 进入源码编辑的动作；不传表示当前上下文不可编辑（如脚注页边注）。 */
  onEdit?: () => void;
}

/**
 * 构建注释徽记 DOM。调用方负责把它放进编辑器 widget 或表格单元格。
 * 交互自持（toggle / keydown / 停止冒泡），不依赖 CodeMirror 的 domEventHandlers。
 */
export function createCommentNode(
  raw: string,
  options: CommentNodeOptions = {},
): HTMLElement {
  const { body, preview } = parseCommentPreview(raw);
  const root = document.createElement("span");
  root.className = "cm-ink-comment";
  root.setAttribute("data-comment-expanded", "false");

  const badge = document.createElement("button");
  badge.type = "button";
  badge.className = "cm-ink-comment-badge";
  badge.setAttribute("aria-expanded", "false");
  badge.setAttribute(
    "aria-label",
    preview ? `HTML 注释：${preview}，展开预览` : "HTML 注释，展开预览",
  );
  badge.title = "HTML 注释：不进入正文，导出不含。点击展开预览";

  const label = document.createElement("span");
  label.className = "cm-ink-comment-label";
  label.textContent = "注释";
  badge.appendChild(label);
  if (preview) {
    const sep = document.createElement("span");
    sep.className = "cm-ink-comment-sep";
    sep.textContent = " · ";
    badge.appendChild(sep);
    const previewEl = document.createElement("span");
    previewEl.className = "cm-ink-comment-preview";
    previewEl.textContent = preview;
    badge.appendChild(previewEl);
  }

  const panel = document.createElement("span");
  panel.className = "cm-ink-comment-panel";
  panel.hidden = true;
  // 纯文本预览不可编辑（不依赖外层 widget 的 contenteditable 行为）。
  panel.setAttribute("contenteditable", "false");

  const bodyEl = document.createElement("span");
  bodyEl.className = "cm-ink-comment-body";
  bodyEl.setAttribute("data-comment-readonly", "true");

  const actions = document.createElement("span");
  actions.className = "cm-ink-comment-actions";
  const edit = document.createElement("button");
  edit.type = "button";
  edit.className = "cm-ink-comment-edit";
  edit.textContent = "编辑";
  edit.setAttribute("aria-label", "编辑注释源码");
  edit.title = options.onEdit ? "进入源码编辑" : "当前上下文不可编辑";
  if (!options.onEdit) edit.disabled = true;
  actions.appendChild(edit);

  root.append(badge, panel);

  const setExpanded = (expanded: boolean): void => {
    root.setAttribute("data-comment-expanded", expanded ? "true" : "false");
    badge.setAttribute("aria-expanded", expanded ? "true" : "false");
    badge.title = expanded
      ? "HTML 注释：不进入正文，导出不含。点击收起预览"
      : "HTML 注释：不进入正文，导出不含。点击展开预览";
    panel.hidden = !expanded;
    // 默认态与收起后只暴露首行预览：完整正文与「编辑」入口只在展开时挂进 DOM。
    if (expanded) {
      bodyEl.textContent = body || "（空注释）";
      panel.replaceChildren(bodyEl, actions);
    } else {
      bodyEl.textContent = "";
      panel.replaceChildren();
    }
  };
  const toggle = (): void => setExpanded(panel.hidden);
  const activateEdit = (): void => {
    if (options.onEdit) options.onEdit();
  };

  badge.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    toggle();
  });
  badge.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    event.stopPropagation();
    toggle();
  });
  edit.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    activateEdit();
  });
  edit.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    event.stopPropagation();
    activateEdit();
  });
  // 不把 mousedown / keydown 冒泡给外层表格或编辑器：表格组件用根监听进入源码，
  // 徽记与编辑入口必须自己处理，否则展开徽记会被当成点选单元格。
  root.addEventListener("mousedown", (event) => {
    event.stopPropagation();
  });
  root.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !panel.hidden) {
      event.preventDefault();
      event.stopPropagation();
      setExpanded(false);
      badge.focus();
      return;
    }
    event.stopPropagation();
  });
  return root;
}
