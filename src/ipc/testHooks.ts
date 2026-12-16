import { invoke } from "@tauri-apps/api/core";

export interface TestConfig {
  hook: boolean;
  vault?: string | null;
  doc?: string | null;
  /** 可选：启动后自动查询的块地址（默认 #1/¶1）。 */
  block?: string | null;
  /** 可选：启动后自动查询反链的目标文档。 */
  backlink_doc?: string | null;
  perf?: boolean;
  input?: boolean;
  /** 可选：无窗口 E1 驱动设置，格式 `light|dark:fontSize:contentWidth[:numbering]`（第四段 `on|off|true|false`，缺省关；v0.8.0 起）。 */
  settings_drive?: string | null;
  /** 可选：无窗口 E1 抽样查询，格式 `viewPath` 或 `viewPath|tag:<值>`（M2 S4）。 */
  query_drive?: string | null;
  /** 可选：无窗口 E1 抽样编辑，格式 `viewPath|field=value`（M2 S5）。 */
  edit_drive?: string | null;
  /** 可选：渲染稳定后滚动到该 CSS 选择器（S4 E1：页边脚注入镜）。 */
  scroll_to?: string | null;
  /** 可选：表格组件操作序列 JSON（S5 E1：合并/拆分往返，格式见 App onReady）。 */
  table_ops?: string | null;
  /** 可选：导出浮层驱动（S6 E1），格式 `docx:<dest>` 或 `pdf:<dest>`。 */
  export_drive?: string | null;
}

// v0.12.12 / B5-G：前端唯一门。Rust 侧 test_hook_enabled（debug/perf-probe + IRIS_TEST_HOOK=1）
// 仍是真门；这里再加一道模块级开关，`testMarker` 不再依赖每个调用点记得写 `?.hook` 检查。
// 未调用过成功的 testConfig(hook=true) 前，testMarker 连 invoke 都不发（零 IPC 噪音）。
let enabled = false;

/** 测试构建专用；未启用 IRIS_TEST_HOOK=1 时返回 null。成功后按 hook 值打开/关闭标记出口。 */
export async function testConfig(): Promise<TestConfig | null> {
  try {
    const config = await invoke<TestConfig>("test_config");
    enabled = config?.hook === true;
    return config;
  } catch {
    enabled = false;
    return null;
  }
}

/** 追加一行证据标记；未启用或失败时静默，不影响应用行为。 */
export async function testMarker(
  step: string,
  data?: unknown,
): Promise<void> {
  if (!enabled) return;
  try {
    await invoke("test_marker", { step, data: data ?? null });
  } catch {
    // 非测试运行或 evidence 目录不可写时静默。
  }
}
