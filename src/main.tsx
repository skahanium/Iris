import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./design/tokens.css";
import App from "./App";
import { AppErrorBoundary } from "./shell/AppErrorBoundary";

const container = document.getElementById("root");
if (!container) throw new Error("#root 不存在");

createRoot(container).render(
  <StrictMode>
    <AppErrorBoundary>
      <App />
    </AppErrorBoundary>
  </StrictMode>,
);
