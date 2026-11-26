import { describe, expect, it } from "vitest";
import type { ScanWarning } from "../../ipc/bindings/ScanWarning";
import { invalidNamePaths } from "../readonly";

const warning = (kind: ScanWarning["kind"], path: string): ScanWarning => ({
  kind,
  path,
  message: "",
});

describe("invalidNamePaths", () => {
  it("只收集 invalid_name 的路径", () => {
    const paths = invalidNamePaths([
      warning("invalid_name", "a<b>.md"),
      warning("case_conflict", "A.md"),
      warning("invalid_name", "CON.md"),
      warning("duplicate_nfc", "café.md"),
    ]);
    expect([...paths]).toEqual(["a<b>.md", "CON.md"]);
  });

  it("空警告返回空集合", () => {
    expect(invalidNamePaths([]).size).toBe(0);
  });
});
