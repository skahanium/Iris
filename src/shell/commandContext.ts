// 命令上下文（S4 §4.1）：外壳断言 `when` 谓词所需的事实，随命令请求发往后端复核。

import type { CommandContext } from "../ipc/commands";

export type { CommandContext };

export function buildCommandContext(
  selected: string | null,
  isDirty: boolean,
): CommandContext {
  return { hasDoc: selected !== null, isDirty };
}
