import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { StatusBar } from "../StatusBar";
import type { IndexStatus } from "../../ipc/bindings/IndexStatus";
import type { StatusBarSlot } from "../pluginSlots";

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
        index={base}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.queryByText(/块/)).toBeNull();
  });

  it("索引中显示进度，完成后显示索引完成", () => {
    const { rerender } = render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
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
        index={{ ...base, parse_errors: 1 }}
        parseErrors={[{ path: "bad.md", message: "frontmatter 未闭合" }]}
        saveState="未保存"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.getByTestId("parse-errors").textContent).toBe("解析错误 1 条");
    fireEvent.click(screen.getByTestId("parse-errors"));
    screen.getByText("bad.md");
    screen.getByText("frontmatter 未闭合");
  });

  it("零解析错误时不显示该段", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        index={base}
        parseErrors={[]}
        saveState="已保存"
        onOpenSettings={() => undefined}
      />,
    );
    expect(screen.queryByTestId("parse-errors")).toBeNull();
  });

  // v0.15.2 步骤 03：视图顶部「查看解析错误」入口复用本浮层 → 上层受控打开。
  it("受控 errorsOpen 打开浮层，点击按钮回调上层", () => {
    const onErrorsOpenChange = vi.fn();
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        index={{ ...base, parse_errors: 1 }}
        parseErrors={[{ path: "bad.md", message: "frontmatter 未闭合" }]}
        saveState="未保存"
        onOpenSettings={() => undefined}
        errorsOpen
        onErrorsOpenChange={onErrorsOpenChange}
      />,
    );
    // 受控为开：列表直接可见（上层从视图入口打开）
    screen.getByText("bad.md");
    expect(screen.getByTestId("parse-errors").getAttribute("aria-expanded")).toBe("true");
    // 点击切换交回上层（组件不自作主张）
    fireEvent.click(screen.getByTestId("parse-errors"));
    expect(onErrorsOpenChange).toHaveBeenCalledWith(false);
  });

  it("受控 errorsOpen 为 false 时不因内部点击自行展开", () => {
    const onErrorsOpenChange = vi.fn();
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
        index={{ ...base, parse_errors: 1 }}
        parseErrors={[{ path: "bad.md", message: "frontmatter 未闭合" }]}
        saveState="未保存"
        onOpenSettings={() => undefined}
        errorsOpen={false}
        onErrorsOpenChange={onErrorsOpenChange}
      />,
    );
    expect(screen.queryByText("bad.md")).toBeNull();
    fireEvent.click(screen.getByTestId("parse-errors"));
    expect(onErrorsOpenChange).toHaveBeenCalledWith(true);
    // 受控值未变 → 仍不展开
    expect(screen.queryByText("bad.md")).toBeNull();
  });

  it("右侧显示保存状态", () => {
    render(
      <StatusBar
        version="0.1.0"
        vaultName="v"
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
        index={null}
        parseErrors={[]}
        saveState="已保存 12:00:00"
        onOpenSettings={() => undefined}
      />,
    );
    screen.getByText("Iris 0.1.0");
    expect(screen.getByTestId("index-state").textContent).toBe("—");
    expect(screen.queryByText(/篇/)).toBeNull();
  });
});

describe("StatusBar · 插件插槽项（M6-8G）", () => {
  const slot = (over: Partial<StatusBarSlot> = {}): StatusBarSlot => ({
    pluginId: "com.example.alpha",
    contributionId: "com.example.alpha.item",
    label: "项",
    icon: null,
    ...over,
  });

  const baseProps = {
    version: "0.1.0",
    vaultName: "v",
    index: base,
    parseErrors: [],
    saveState: "已保存",
    onOpenSettings: () => undefined,
  };

  it("无插槽项时不渲染插件分组（零插件不占位）", () => {
    render(<StatusBar {...baseProps} />);
    expect(screen.queryByRole("group", { name: "插件状态栏项" })).toBeNull();
  });

  it("渲染 label，点击带上 pluginId / contributionId", () => {
    const onActivate = vi.fn();
    render(
      <StatusBar
        {...baseProps}
        pluginSlots={[slot({ label: "统计" })]}
        onActivateSlot={onActivate}
      />,
    );
    const group = screen.getByRole("group", { name: "插件状态栏项" });
    const button = screen.getByRole("button", { name: "统计" });
    expect(group.contains(button)).toBe(true);
    expect(button.getAttribute("data-plugin-slot")).toBe("com.example.alpha.item");
    fireEvent.click(button);
    expect(onActivate).toHaveBeenCalledWith("com.example.alpha", "com.example.alpha.item");
  });

  it("按传入顺序渲染多条（排序由准入筛选负责）", () => {
    render(
      <StatusBar
        {...baseProps}
        pluginSlots={[
          slot({ contributionId: "com.example.alpha.a", label: "甲" }),
          slot({ pluginId: "com.example.beta", contributionId: "com.example.beta.b", label: "乙" }),
        ]}
        onActivateSlot={() => undefined}
      />,
    );
    const buttons = screen.getAllByRole("button").filter((b) => b.hasAttribute("data-plugin-slot"));
    expect(buttons.map((b) => b.textContent)).toEqual(["甲", "乙"]);
  });

  it("icon token 映射到宿主图标；未知 token 不拿默认图标冒充", () => {
    const { container } = render(
      <StatusBar
        {...baseProps}
        pluginSlots={[
          slot({ contributionId: "com.example.alpha.gear", label: "齿轮", icon: "gear" }),
          slot({ contributionId: "com.example.alpha.info", label: "信息", icon: "info" }),
          slot({ contributionId: "com.example.alpha.warning", label: "警告", icon: "warning" }),
          slot({ contributionId: "com.example.alpha.check", label: "完成", icon: "check" }),
          slot({ contributionId: "com.example.alpha.clock", label: "时钟", icon: "clock" }),
          slot({ contributionId: "com.example.alpha.link", label: "链接", icon: "link" }),
          slot({ contributionId: "com.example.alpha.unknown", label: "未知", icon: "nope" }),
          slot({ contributionId: "com.example.alpha.none", label: "无" }),
        ]}
        onActivateSlot={() => undefined}
      />,
    );
    for (const [id, hasIcon] of [
      ["com.example.alpha.gear", true],
      ["com.example.alpha.info", true],
      ["com.example.alpha.warning", true],
      ["com.example.alpha.check", true],
      ["com.example.alpha.clock", true],
      ["com.example.alpha.link", true],
      ["com.example.alpha.unknown", false],
      ["com.example.alpha.none", false],
    ] as const) {
      const button = container.querySelector(`[data-plugin-slot="${id}"]`);
      expect(button, id).not.toBeNull();
      expect(button!.querySelector("svg") !== null, `${id} 的图标`).toBe(hasIcon);
    }
    // 图标一律 aria-hidden（可访问名来自 label）。
    for (const svg of container.querySelectorAll("[data-plugin-slot] svg")) {
      expect(svg.getAttribute("aria-hidden")).toBe("true");
    }
  });

  it("缺 onActivateSlot 时点击不报错（渲染面可单独使用）", () => {
    render(<StatusBar {...baseProps} pluginSlots={[slot({ label: "只读" })]} />);
    fireEvent.click(screen.getByRole("button", { name: "只读" }));
  });
});
