// 设置内搜索（v0.16.8）的共享类型、页签标签与匹配。
// 可搜索项由各页签组件导出、薄壳汇总：不新增数据源、不扫描 DOM。
// 索引范围 = 六页签入口（nav-*）与全部既有 `data-settings-control` 控件；
// 只读清单（命令、类型注册表、解析错误等）不逐项索引，只通过页签入口命中。
// 匹配 = 大小写不敏感的标题 / 说明子串；不排序、不做模糊匹配。

export type SettingsTab =
  | "appearance"
  | "files"
  | "index"
  | "commands"
  | "plugins"
  | "about";

export const SETTINGS_TAB_LABELS: Record<SettingsTab, string> = {
  appearance: "外观",
  files: "文件与库",
  index: "索引与维护",
  commands: "命令与快捷键",
  plugins: "插件",
  about: "关于与诊断",
};

export interface SettingsSearchItem {
  /** 结果列表的稳定键（React key 与测试定位）。 */
  id: string;
  /** 匹配与展示的标题。 */
  title: string;
  /** 匹配与展示的说明摘要。 */
  description: string;
  /** 所属页签；点击结果时切到这里。 */
  tab: SettingsTab;
  /** 点击后要定位的既有 `data-settings-control` 键；页签入口为 `nav-*`。 */
  controlKey: string;
}

/** 页签入口项：标题取页签标签，控件键为 `nav-<tab>`。 */
export function pageSearchItem(
  tab: SettingsTab,
  description: string,
): SettingsSearchItem {
  return {
    id: `nav-${tab}`,
    title: SETTINGS_TAB_LABELS[tab],
    description,
    tab,
    controlKey: `nav-${tab}`,
  };
}

/** 查询去首尾空白后，对标题与说明做大小写不敏感的子串匹配；空查询返回空。 */
export function matchSettingsItems(
  items: readonly SettingsSearchItem[],
  query: string,
): SettingsSearchItem[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return [];
  return items.filter(
    (item) =>
      item.title.toLowerCase().includes(needle) ||
      item.description.toLowerCase().includes(needle),
  );
}
