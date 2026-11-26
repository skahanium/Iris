// 非法文件名文档在 M0 只读：扫描已经给出 invalid_name 警告，
// 但严格写入校验会拒绝保存；UI 据此禁用编辑，重命名流程留到 M1。

import type { ScanWarning } from "../ipc/bindings/ScanWarning";

export function invalidNamePaths(warnings: readonly ScanWarning[]): Set<string> {
  return new Set(
    warnings.filter((w) => w.kind === "invalid_name").map((w) => w.path),
  );
}
