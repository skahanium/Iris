import { invoke } from "@tauri-apps/api/core";
import type { CommandDescriptor } from "./bindings/CommandDescriptor";
import type { CommandResult } from "./bindings/CommandResult";
import type { DocContent } from "./bindings/DocContent";

// 唯一 invoke 入口：任何功能不得绕过此处直接 invoke（边界脚本强制）。
// 只读查询直连；写操作一律走 command_execute（architecture S2）。

export async function listCommands(): Promise<CommandDescriptor[]> {
  return invoke<CommandDescriptor[]>("command_list", { context: null });
}

/** 执行命令，返回结果载荷；失败抛出 { code, message }。 */
export async function executeCommand(
  id: string,
  params: unknown = null,
): Promise<unknown> {
  const result = await invoke<CommandResult>("command_execute", {
    request: { id, params },
  });
  return result.value;
}

/** 只读：读取当前 vault 中的文档（S1）。 */
export async function readDoc(relPath: string): Promise<DocContent> {
  return invoke<DocContent>("doc_read", { relPath });
}
