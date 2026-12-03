import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { StatusBar } from "../StatusBar";
import type { IndexStatus } from "../../ipc/bindings/IndexStatus";

const base: IndexStatus = {
  state: "ready",
  done: 0,
  total: 0,
  docs: 12,
  blocks: 40,
  parse_errors: 0,
  verified_docs: 0,
  verify_partial: false,
};

afterEach(cleanup);

describe("StatusBar", () => {
  it("展示 vault、文档数与块数", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="论文"
        docCount={12}
        blockCount={40}
        index={base}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        commandCount={7}
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByText(/12 篇/)).toBeTruthy();
    expect(screen.getByText(/40 块/)).toBeTruthy();
  });

  it("索引中显示进度，就绪显示就绪", () => {
    const { rerender } = render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        blockCount={2}
        index={{ ...base, state: "indexing", done: 30, total: 100 }}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        commandCount={7}
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("index-state").textContent).toBe("索引中 30/100");
    rerender(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        blockCount={2}
        index={base}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        commandCount={7}
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("index-state").textContent).toBe("就绪");
  });

  it("索引不可用时显示明确降级文案", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="只读"
        docCount={3}
        blockCount={0}
        index={{ ...base, state: "unavailable", reason: "只读 vault" }}
        parseErrors={[]}
        saveState=""
        commandCount={5}
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("index-state").textContent).toBe("索引不可用");
  });

  it("解析错误计数可展开列表", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        blockCount={2}
        index={{ ...base, parse_errors: 1 }}
        parseErrors={[{ path: "bad.md", message: "frontmatter 未闭合" }]}
        saveState="未保存"
        commandCount={7}
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("parse-errors").textContent).toBe("解析错误 1 条");
    fireEvent.click(screen.getByTestId("parse-errors"));
    expect(screen.getByText("bad.md")).toBeTruthy();
    expect(screen.getByText("frontmatter 未闭合")).toBeTruthy();
  });

  it("右侧显示保存状态", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        blockCount={2}
        index={base}
        parseErrors={[]}
        saveState="已保存 09:30:00"
        commandCount={7}
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("save-state").textContent).toBe("已保存 09:30:00");
  });

  it("最左侧齿轮可访问并触发设置入口", () => {
    let opened = 0;
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        blockCount={2}
        index={base}
        parseErrors={[]}
        saveState="已保存"
        commandCount={7}
        onOpenSettings={() => { opened += 1; }}
      />,
    );
    const gear = screen.getByRole("button", { name: "设置" });
    expect(gear.parentElement?.firstElementChild).toBe(gear);
    fireEvent.click(gear);
    expect(opened).toBe(1);
  });

  it("无 vault 时显示未打开", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName={null}
        docCount={0}
        blockCount={0}
        index={null}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        commandCount={7}
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByText("未打开库")).toBeTruthy();
    expect(screen.getByTestId("index-state").textContent).toBe("—");
  });
});
