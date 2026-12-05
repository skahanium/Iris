import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";

// KaTeX 字体三种格式共约 1.1MB，浏览器只需 woff2：CSS 里裁掉 woff/ttf 源，
// 这些文件就不会进 dist（spec §4.1 冷启动预算）。
function katexWoff2Only(): Plugin {
  return {
    name: "iris-katex-woff2-only",
    enforce: "pre",
    transform(code, id) {
      if (!id.includes("katex") || !id.endsWith(".css")) return null;
      return code.replace(/src:([^;}]+)/g, (decl, sources: string) => {
        const woff2 = sources.split(",").find((s) => s.includes("woff2"));
        return woff2 ? `src:${woff2}` : decl;
      });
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
  },
});
