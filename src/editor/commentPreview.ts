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

interface CommentPreviewParts {
  /** 去掉 `<!--` / `-->` 后的多行正文（行尾归一、去公共缩进）。 */
  body: string;
  /** 折叠态展示的首行预览（空白折叠、超长截断）。 */
  preview: string;
}

function stripCommentMarkers(raw: string): string {
  const open = raw.indexOf("<!--");
  let content = open >= 0 ? raw.slice(open + 4) : raw;
  // 块级注释节点可能覆盖「<!-- a --> 尾随文本」或「<!-- a --> <!-- b -->」整段：
  // 只在整段以 `-->` 收尾时剥掉最后一个闭合标记，中间内容原样保留——按第一个
  // `-->` 截断会把尾随文本 / 第二条注释静默丢掉，用户从预览看不出块里还有内容。
  const trimmedEnd = content.replace(/[ \t\r\n]+$/, "");
  if (trimmedEnd.endsWith("-->")) {
    const end = content.lastIndexOf("-->");
    content = content.slice(0, end) + content.slice(end + 3);
  }
  return content;
}

function truncatePreview(line: string): string {
  const chars = [...line];
  if (chars.length <= COMMENT_PREVIEW_MAX) return line;
  return `${chars.slice(0, COMMENT_PREVIEW_MAX).join("")}…`;
}

export function parseCommentPreview(raw: string): CommentPreviewParts {
  const normalized = stripCommentMarkers(raw).replace(/\r\n?/g, "\n");
  const rawLines = normalized.split("\n");
  // 空行只由 ASCII 空格与制表符组成（spec §3.1）：U+3000 全角空格与 NBSP 属于正文，
  // 不得当作空行，也不能在预览里被折叠掉。
  const isBlank = (line: string): boolean => /^[ \t]*$/.test(line);
  // 索引裁剪而非 `shift()`：k 个前导空行时前者 O(n)、后者 O(k·n)。
  let first = 0;
  let last = rawLines.length;
  while (first < last && isBlank(rawLines[first])) first += 1;
  while (last > first && isBlank(rawLines[last - 1])) last -= 1;
  const lines = rawLines.slice(first, last);
  // 首行紧贴 `<!--` 时的空白是分隔空白，不是缩进（`<!-- 注释 -->`）。
  if (!normalized.startsWith("\n") && lines.length > 0) {
    lines[0] = lines[0].replace(/^[ \t]+/, "");
  }
  // 逐行求最小缩进而不是 `Math.min(...indents)`：后者把每行摊成一个参数，
  // 超长注释会触发 `RangeError: Maximum call stack size exceeded`。
  let common = Number.POSITIVE_INFINITY;
  for (const line of lines) {
    if (isBlank(line)) continue;
    const indent = /^[\t ]*/.exec(line)?.[0].length ?? 0;
    if (indent < common) common = indent;
  }
  if (!Number.isFinite(common)) common = 0;
  const body = lines
    .map((line) => {
      if (isBlank(line)) return "";
      const dedented = line.slice(Math.min(common, line.length));
      return dedented.replace(/[\t ]+$/, "");
    })
    .join("\n");
  const firstLine = (body.split("\n").find((line) => !isBlank(line)) ?? "")
    .replace(/[ \t]+/g, " ")
    // 只裁 ASCII 空白：String#trim() 会把 U+3000 / NBSP 也裁掉，与 spec §3.1 冲突。
    .replace(/^[ \t]+|[ \t]+$/g, "");
  return { body, preview: truncatePreview(firstLine) };
}

interface CommentNodeOptions {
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
  const badgeLabel = (expanded: boolean): string =>
    preview
      ? `HTML 注释：${preview}，${expanded ? "收起预览" : "展开预览"}`
      : `HTML 注释，${expanded ? "收起预览" : "展开预览"}`;
  badge.setAttribute("aria-label", badgeLabel(false));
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
    // 无障碍名称随展开态同步，避免「已展开」却仍播报「展开预览」的自相矛盾。
    badge.setAttribute("aria-label", badgeLabel(expanded));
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
