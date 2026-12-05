import js from "@eslint/js";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";

export default tseslint.config(
  { ignores: ["dist/", "target/", "src/ipc/bindings/"] },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  // v0.4.1：此前未装 react-hooks 插件，Rules of Hooks 与 exhaustive-deps 全部零拦截，
  // 多个依赖数组缺陷因此长期潜伏。jsx-a11y 暂缓：其最新版 peer 只支持到 eslint 9。
  {
    plugins: { "react-hooks": reactHooks },
    rules: {
      "react-hooks/rules-of-hooks": "error",
      "react-hooks/exhaustive-deps": "warn",
    },
  },
  {
    rules: {
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_" },
      ],
    },
  },
  {
    // Node 脚本（构建/验收工具）
    files: ["scripts/**/*.{js,mjs}"],
    languageOptions: {
      globals: {
        process: "readonly",
        console: "readonly",
        URL: "readonly",
        // 视觉回归脚本经 CDP 驱动 headless Chrome：Node 22+ 的内置 WebSocket、
        // fetch、Buffer 与定时器都是全局的，显式登记避免 no-undef 误报。
        WebSocket: "readonly",
        fetch: "readonly",
        Buffer: "readonly",
        setTimeout: "readonly",
        clearTimeout: "readonly",
      },
    },
  },
);
