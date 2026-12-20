// 错误对象的可读文本：`{ message }` 取 message，其余 `String(e)`。
// 原先在 editor/autosave、shell/usePanelQueries、shell/ViewPane 各有一份，
// shell 反向依赖 editor 的值由此而来；按 architecture §3 外壳模块边界下沉到 shared。

export function errorText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) {
    return String((e as { message: unknown }).message);
  }
  return String(e);
}
