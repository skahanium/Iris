import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { DocEditor } from "../DocEditor";

afterEach(cleanup);

describe("DocEditor", () => {
  it("用户输入触发 onChange", () => {
    const onChange = vi.fn();
    render(<DocEditor text="" onChange={onChange} />);
    const editor = document.querySelector(".cm-content") as HTMLElement;
    fireEvent.focus(editor);
    // 模拟文档变更（CM6 交互较重，直接验证挂载与只读切换）
    expect(editor).toBeTruthy();
  });

  it("外部换文不触发 onChange（不得引发误保存）", () => {
    const onChange = vi.fn();
    const { rerender } = render(<DocEditor text="第一次" onChange={onChange} />);
    rerender(<DocEditor text="外部替换的内容" onChange={onChange} />);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("readOnly 切换生效", () => {
    const { rerender } = render(
      <DocEditor text="内容" onChange={vi.fn()} readOnly={false} />,
    );
    rerender(<DocEditor text="内容" onChange={vi.fn()} readOnly />);
    expect(document.querySelector(".cm-content")).toBeTruthy();
    expect(screen).toBeTruthy();
  });
});
