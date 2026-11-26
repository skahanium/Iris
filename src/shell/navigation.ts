// 导航守卫（S2 修复）：换 vault、新建、切换文档、reload 前统一冲刷。
// 纯逻辑，便于用真实 SaveCoordinator 做单元测试。

import type { SaveCoordinator } from "../editor/autosave";

export type NavigationPolicy = "never" | "confirm";
export type ConfirmDiscard = (message: string) => Promise<boolean>;

/**
 * 返回 true 表示可以继续导航。
 * - 无协调器或当前不脏：true
 * - 保存后仍脏且 policy = never：false
 * - policy = confirm：询问用户是否丢弃未保存更改
 */
export async function flushBeforeNavigate(
  coordinator: Pick<SaveCoordinator, "requestSave" | "isDirty"> | null,
  policy: NavigationPolicy,
  confirm: ConfirmDiscard,
): Promise<boolean> {
  if (!coordinator) return true;
  if (!coordinator.isDirty()) return true;

  try {
    await coordinator.requestSave();
  } catch {
    return false;
  }
  if (!coordinator.isDirty()) return true;
  if (policy === "never") return false;

  try {
    return await confirm(
      "保存失败或存在写入冲突，仍有未保存的更改。继续将丢弃这些更改，是否继续？",
    );
  } catch {
    return false;
  }
}
