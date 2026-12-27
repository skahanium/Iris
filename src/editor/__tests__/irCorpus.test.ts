// B1 双侧 IR 语料（spec I11/I12；ADR-0048）。
//
// 两侧读同一份语料：
// 1. `syntax-constructs.json` 的全部 case 与 Rust 生成的 `syntax-constructs.ir.json`
//    （由 `cargo test -p iris-core --test syntax_corpus` 对拍，`IRIS_UPDATE_SYNTAX_IR=1` 重生成）
//    全量对拍 constructs / masks / diagnostics；
// 2. `tests/corpus/*.md` 与其 Rust `.expected.json`（块模型 + IR）对拍 constructs / masks。
//
// 允许字节坐标差异：TS 侧只保留 UTF-16 坐标，Rust 快照的字节字段在归一化时去掉。

import { describe, expect, it } from "vitest";
import sourceRaw from "../../../tests/corpus/syntax-constructs.json?raw";
import irRaw from "../../../tests/corpus/syntax-constructs.ir.json?raw";
import type { ConstructId } from "../../ipc/bindings/ConstructId";
import { buildSyntaxModel, type SyntaxModel } from "../ir";

interface Case {
  name: string;
  construct: string;
  source: string;
}

interface RawSyntax {
  dialect_version: number;
  constructs: Array<{
    id: ConstructId;
    start_byte?: number;
    end_byte?: number;
    start_utf16: number;
    end_utf16: number;
    owner: number | null;
    payload: unknown;
  }>;
  masks: Array<{
    kind: string;
    start_byte?: number;
    end_byte?: number;
    start_utf16: number;
    end_utf16: number;
  }>;
  diagnostics: SyntaxModel["diagnostics"];
}

const cases = (JSON.parse(sourceRaw) as { cases: Case[] }).cases;
const fixture = JSON.parse(irRaw) as {
  version: number;
  syntax_version: number;
  cases: Array<{ name: string; syntax: RawSyntax }>;
};

function normalize(syntax: RawSyntax) {
  return {
    dialect_version: syntax.dialect_version,
    constructs: syntax.constructs.map((c) => ({
      id: c.id,
      start_utf16: c.start_utf16,
      end_utf16: c.end_utf16,
      owner: c.owner,
      payload: c.payload,
    })),
    masks: syntax.masks.map((m) => ({
      kind: m.kind,
      start_utf16: m.start_utf16,
      end_utf16: m.end_utf16,
    })),
    diagnostics: syntax.diagnostics,
  };
}

function mdModel(actual: SyntaxModel) {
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

describe("编辑器 IR · 双侧语料", () => {
  it("Rust 快照与语法构造语料逐 case 对齐", () => {
    expect(fixture.version).toBe(1);
    expect(fixture.syntax_version).toBe(3);
    expect(fixture.cases.map((c) => c.name)).toEqual(cases.map((c) => c.name));
    // 构造集合精确锁定：语料声明的 construct 必须与 Rust 生成的 IR 快照里出现的
    // 构造 id 集合一致（注册表规模由 Rust 侧 syntax_registry 测试锁定），不再抄数字。
    const declared = new Set(cases.map((c) => c.construct));
    const produced = new Set(
      fixture.cases.flatMap((c) => c.syntax.constructs.map((x) => x.id as string)),
    );
    expect([...declared].sort()).toEqual([...produced].sort());

    for (const c of cases) {
      const entry = fixture.cases.find((x) => x.name === c.name);
      expect(entry, c.name).toBeDefined();
      const actual = buildSyntaxModel(c.source);
      expect(actual, c.name).toEqual(normalize(entry!.syntax));
    }
  });

  it("md 语料的 constructs / masks / diagnostics 与 Rust expected.json 一致", () => {
    const mdFiles = import.meta.glob("../../../tests/corpus/*.md", {
      eager: true,
      query: "?raw",
      import: "default",
    }) as Record<string, string>;
    const expectedFiles = import.meta.glob("../../../tests/corpus/*.expected.json", {
      eager: true,
      query: "?raw",
      import: "default",
    }) as Record<string, string>;

    let checked = 0;
    for (const [path, source] of Object.entries(mdFiles)) {
      const name = path.split("/").pop()!;
      const expPath = path.replace(/\.md$/, ".expected.json");
      const raw = expectedFiles[expPath];
      expect(raw, `${name} 缺 expected.json`).toBeDefined();
      const exp = JSON.parse(raw!) as {
        constructs: RawSyntax["constructs"];
        masks: RawSyntax["masks"];
        diagnostics: RawSyntax["diagnostics"];
      };
      const actual = buildSyntaxModel(source);
      expect(
        {
          constructs: mdModel(actual).constructs,
          masks: mdModel(actual).masks,
          diagnostics: mdModel(actual).diagnostics,
        },
        name,
      ).toEqual({
        constructs: exp.constructs.map((c) => ({
          id: c.id,
          start_utf16: c.start_utf16,
          end_utf16: c.end_utf16,
          owner: c.owner,
          payload: c.payload,
        })),
        masks: exp.masks.map((m) => ({
          kind: m.kind,
          start_utf16: m.start_utf16,
          end_utf16: m.end_utf16,
        })),
        diagnostics: exp.diagnostics,
      });
      checked++;
    }
    expect(checked).toBeGreaterThanOrEqual(60);
    // 高风险中文 / 边界用例必须在场（v0.15.0 阶段 4，spec §2.7.2）。
    const names = Object.keys(mdFiles).map((p) => p.split("/").pop()!);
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
      expect(names, required).toContain(required);
    }
  });
});
