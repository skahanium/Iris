import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { AppErrorBoundary } from "../AppErrorBoundary";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function Boom(): never {
  throw new Error("render failed");
}

describe("AppErrorBoundary", () => {
  it("渲染异常显示可恢复界面，而不是空白", () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    render(
      <AppErrorBoundary>
        <Boom />
      </AppErrorBoundary>,
    );
    expect(screen.getByRole("alert")).toBeTruthy();
    expect(screen.getByText("界面暂时无法渲染")).toBeTruthy();
    expect(screen.getByRole("button", { name: "清除界面偏好并重载" })).toBeTruthy();
  });
});
