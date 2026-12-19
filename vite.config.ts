import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";

// KaTeX 字体三种格式共约 1.1MB，浏览器只需 woff2：CSS 里裁掉 woff/ttf 源，
// 这些文件就不会进 dist（spec §4.1 冷启动预算）。
//
// v0.6.0 S9 追加 `font-display`：katex.min.css 里 **0 处** font-display，全走 UA
// 默认 `auto`——各浏览器实现不同（多数等价 block，但也有 swap 的），行为不可预期。
// 显式写 `block`：短不可见期 + 不闪回退字形；配合 index.html 的字体预热，
// 常见公式在首屏就绪。不用 `swap`：回退字形会让公式先以错误字形闪一下。
function katexWoff2Only(): Plugin {
  return {
    name: "iris-katex-woff2-only",
    enforce: "pre",
    transform(code, id) {
      if (!id.includes("katex") || !id.endsWith(".css")) return null;
      const cropped = code.replace(/src:([^;}]+)/g, (decl, sources: string) => {
        const woff2 = sources.split(",").find((s) => s.includes("woff2"));
        return woff2 ? `src:${woff2}` : decl;
      });
      // 只给已裁成 woff2 的 @font-face 补 font-display（没裁掉的保持原样）
      return cropped.replace(/(@font-face\{[^}]*?src:[^}]*?woff2[^}]*?)(\})/g, "$1;font-display:block$2");
    },
  };
}

export default defineConfig({
  plugins: [katexWoff2Only(), react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
  },
  build: {
    target: "es2022",
    rolldownOptions: {
      output: {
        // Vite 8 / rolldown：`manualChunks` 已废弃，等价写法是 codeSplitting.groups。
        // katex 单独成组；mermaid 不分组——它内部有 29 个按需加载的图表渲染器，
        // 整组会压成一个 2.3MB 的单块，动态 import 已经把它移出首屏。
        codeSplitting: {
          groups: [{ name: "katex", test: /node_modules[\\/]katex[\\/]/ }],
        },
      },
    },
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
    setupFiles: ["./src/testSetup.ts"],
    // v0.12.21 复核轮：默认 5s 用例预算与 App.test.tsx 内层 waitFor 的 5s 预算相同——
    // 机器有负载时「等满 5s」必然撞上「整体 5s」，表现为全量偶发红（2026-12-19 实测
    // 「⌘+点击内部链接跳到目标文档」超时）。内层等待各自仍 5s 封顶，这里只放宽用例总预算。
    testTimeout: 15000,
  },
});
