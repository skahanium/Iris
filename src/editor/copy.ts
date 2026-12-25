// M3 S3：长文组件（公式 / mermaid）的界面文案集中处。
// 编辑器内联提示只在这里定义一次，避免散落与口径漂移；内核契约文本不在此翻译。

export const LONGFORM_COPY = {
  /** 渲染器异步加载期间的占位。 */
  rendering: "渲染中…",
  mathError: (message: string): string => `公式解析失败：${message}`,
  mermaidError: (message: string): string => `mermaid 渲染失败：${message}`,
  mermaidNotSvg: "mermaid 产出非 SVG",
  /** M6-8G：插件围栏渲染失败（`plugin_render` 拒绝 / 校验失败时的就地提示）。 */
  pluginFenceError: (message: string): string => `插件渲染器失败：${message}`,
  mermaidTooLong: (length: number, limit: number): string =>
    `mermaid 源码 ${length} 字符超过上限 ${limit}，未渲染`,
  mermaidDirectiveDenied: (key: string): string =>
    `mermaid 图内指令试图修改受保护配置 ${key}，已拒绝渲染`,
} as const;
