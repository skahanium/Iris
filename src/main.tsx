import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./design/tokens.css";
import App from "./App";
import { AppErrorBoundary } from "./shell/AppErrorBoundary";
import { initPlatform } from "./shell/platform";

const container = document.getElementById("root");
if (!container) throw new Error("#root 不存在");

// 平台判据必须在首帧前就位：Windows 自绘标题栏（decorations:false）下顶栏就是窗口栏，
// 先渲染 macOS 形态会出现没有窗口控制按钮的窗口（ADR-0026）。
void initPlatform().then(() => {
  createRoot(container).render(
    <StrictMode>
      <AppErrorBoundary>
        <App />
      </AppErrorBoundary>
    </StrictMode>,
  );
});
