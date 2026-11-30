import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Resizer } from "../Resizer";

afterEach(cleanup);

describe("Resizer", () => {
  it("暴露 separator 语义与当前值", () => {
    render(
      <Resizer
        orientation="vertical"
        value={240}
        min={200}
        max={420}
        label="调整面板宽度"
        onChange={() => undefined}
      />,
    );
    const separator = screen.getByRole("separator", { name: "调整面板宽度" });
    expect(separator.getAttribute("aria-orientation")).toBe("vertical");
    expect(separator.getAttribute("aria-valuemin")).toBe("200");
    expect(separator.getAttribute("aria-valuemax")).toBe("420");
    expect(separator.getAttribute("aria-valuenow")).toBe("240");
  });

  it("方向键、Home/End 提交夹取后的值", () => {
    const onChange = vi.fn();
    render(
      <Resizer
        orientation="vertical"
        value={240}
        min={200}
        max={420}
        label="调整面板宽度"
        onChange={onChange}
      />,
    );
    const separator = screen.getByRole("separator");
    fireEvent.keyDown(separator, { key: "ArrowLeft" });
    expect(onChange).toHaveBeenLastCalledWith(232);
    fireEvent.keyDown(separator, { key: "ArrowRight" });
    expect(onChange).toHaveBeenLastCalledWith(248);
    fireEvent.keyDown(separator, { key: "Home" });
    expect(onChange).toHaveBeenLastCalledWith(200);
    fireEvent.keyDown(separator, { key: "End" });
    expect(onChange).toHaveBeenLastCalledWith(420);
  });

  it("横向分隔条用上下键", () => {
    const onChange = vi.fn();
    render(
      <Resizer
        orientation="horizontal"
        value={180}
        min={80}
        max={400}
        label="调整高度"
        onChange={onChange}
      />,
    );
    const separator = screen.getByRole("separator");
    fireEvent.keyDown(separator, { key: "ArrowUp" });
    expect(onChange).toHaveBeenLastCalledWith(172);
    fireEvent.keyDown(separator, { key: "ArrowDown" });
    expect(onChange).toHaveBeenLastCalledWith(188);
  });
});
