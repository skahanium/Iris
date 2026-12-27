// 人工冻结断言集（v0.15.0 阶段 4；spec §2.7.2）。
//
// `tests/frozen/zh-boundary.json` 是人工冻结的高风险中文与边界语料 IR 期望，
// **不受任何 `IRIS_UPDATE_*` 覆盖**（`.expected.json` 可被重新生成，本文件不能）。
// Rust 侧同源测试：`crates/iris-core/tests/frozen_corpus.rs`；两侧读同一份文件，
// 防止语料自生成与「双侧同时漂移」被静默放过。

import { describe, expect, it } from "vitest";
import frozenRaw from "../../../tests/frozen/zh-boundary.json?raw";
import type { ConstructId } from "../../ipc/bindings/ConstructId";
import { buildSyntaxModel, type SyntaxModel } from "../ir";

interface FrozenCase {
  name: string;
  file: string;
  constructs: Array<{
    id: ConstructId;
    start_utf16: number;
    end_utf16: number;
    owner: number | null;
    payload: unknown;
  }>;
  masks: Array<{ kind: string; start_utf16: number; end_utf16: number }>;
  diagnostics: SyntaxModel["diagnostics"];
}

interface FrozenSet {
  version: number;
  syntax_version: number;
  cases: FrozenCase[];
}

const frozen = JSON.parse(frozenRaw) as FrozenSet;
const mdFiles = import.meta.glob("../../../tests/corpus/*.md", {
  eager: true,
  query: "?raw",
  import: "default",
}) as Record<string, string>;

function project(actual: SyntaxModel) {
  return {
    constructs: actual.constructs.map((c) => ({
      id: c.id,
      start_utf16: c.start_utf16,
      end_utf16: c.end_utf16,
      owner: c.owner,
      payload: c.payload,
    })),
    masks: actual.masks.map((m) => ({
      kind: m.kind,
      start_utf16: m.start_utf16,
      end_utf16: m.end_utf16,
    })),
    diagnostics: actual.diagnostics,
  };
}

describe("编辑器 IR · 人工冻结边界断言集", () => {
  it("冻结文件结构完整且规模达标", () => {
    expect(frozen.version).toBe(1);
    expect(frozen.syntax_version).toBe(3);
    expect(frozen.cases.length).toBeGreaterThanOrEqual(20);
    const names = new Set(frozen.cases.map((c) => c.name));
    expect(names.size).toBe(frozen.cases.length);
  });

  it("冻结断言与 TS 语法模型逐字段一致", () => {
    for (const c of frozen.cases) {
      const source = mdFiles[`../../../tests/corpus/${c.file}`];
      expect(source, `冻结断言引用的语料不存在：${c.file}`).toBeDefined();
      const actual = project(buildSyntaxModel(source!));
      expect(actual, c.name).toEqual({
        constructs: c.constructs,
        masks: c.masks,
        diagnostics: c.diagnostics,
      });
    }
  });

  it("冻结断言覆盖计划要求的代表形态与非空诊断", () => {
    const files = new Set(frozen.cases.map((c) => c.file));
    for (const required of [
      "zh-single-newline-paragraph.md",
      "zh-fullwidth-space-line.md",
      "zh-punct-adjacent-bold.md",
      "zh-punct-adjacent-url.md",
      "zh-standalone-url.md",
      "zh-single-tilde.md",
      "zh-dots-frontmatter.md",
      "zh-four-backtick-fence.md",
      "zh-quote-fence.md",
      "zh-quote-table.md",
      "zh-quote-heading.md",
      "zh-multiline-setext.md",
      "zh-empty-atx-heading.md",
      "zh-link-code-bracket.md",
      "zh-paragraph-then-ordered2.md",
      "zh-frontmatter-unclosed.md",
      "zh-refdef-in-paragraph.md",
    ]) {
      expect(files, required).toContain(required);
    }
    const withDiagnostics = frozen.cases.filter((c) => c.diagnostics.length > 0);
    expect(withDiagnostics.length).toBeGreaterThanOrEqual(2);
  });
});
