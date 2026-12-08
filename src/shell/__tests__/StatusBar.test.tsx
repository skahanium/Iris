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
  it("展示库名与文档数，不展示块数", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="论文"
        docCount={12}
        index={base}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByText(/12 篇/)).toBeTruthy();
    expect(screen.queryByText(/块/)).toBeNull();
  });

  it("索引中显示进度，完成后显示索引完成", () => {
    const { rerender } = render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        index={{ ...base, state: "indexing", done: 30, total: 100 }}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("index-state").textContent).toBe("索引中 30/100");
    rerender(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        index={base}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("index-state").textContent).toBe("索引完成");
  });

  it("索引不可用时显示明确降级文案", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="只读"
        docCount={3}
        index={{ ...base, state: "unavailable", reason: "只读 vault" }}
        parseErrors={[]}
        saveState=""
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
        index={{ ...base, parse_errors: 1 }}
        parseErrors={[{ path: "bad.md", message: "frontmatter 未闭合" }]}
        saveState="未保存"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("parse-errors").textContent).toBe("解析错误 1 条");
    fireEvent.click(screen.getByTestId("parse-errors"));
    expect(screen.getByText("bad.md")).toBeTruthy();
    expect(screen.getByText("frontmatter 未闭合")).toBeTruthy();
  });

  it("零解析错误时不显示该段", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        index={base}
        parseErrors={[]}
        saveState="已保存"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.queryByTestId("parse-errors")).toBeNull();
  });

  it("右侧显示保存状态", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        docCount={1}
        index={base}
        parseErrors={[]}
        saveState="已保存 09:30:00"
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
        index={base}
        parseErrors={[]}
        saveState="已保存"
        onOpenSettings={() => { opened += 1; }}
      />,
    );
    const gear = screen.getByRole("button", { name: "设置" });
    expect(gear.parentElement?.firstElementChild).toBe(gear);
    fireEvent.click(gear);
    expect(opened).toBe(1);
  });

  it("无 vault 时只显示版本与索引占位", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName={null}
        docCount={0}
        index={null}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByText("Iris 0.1.0")).toBeTruthy();
    expect(screen.getByTestId("index-state").textContent).toBe("—");
    expect(screen.queryByText(/篇/)).toBeNull();
  });
});
