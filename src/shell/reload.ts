// 整页重载的宿主封装（v0.16.6）。
// 界面偏好清除后由设置页与错误边界共用；集中一处也便于单测注入，不依赖 jsdom 的
// location.reload 行为。重载会丢弃未保存的编辑，调用方须先冲刷保存（设置页的
// 清除流程由 App 的 ensureSaved 负责）。

export function reloadPage(): void {
  window.location.reload();
}
