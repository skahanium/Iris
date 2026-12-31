// 视觉回归用的 Tauri IPC mock（注入到页面的 init script 源码）。
//
// 真实应用需要 Rust 内核与 OS 窗口；视觉回归只关心「给定 IPC 响应下前端渲染成什么」，
// 所以注入 window.__TAURI_INTERNALS__ 把 23 个命令 handler + 4 个 plugin 桩 + 事件 + 对话框桩掉。
// 做法沿用 docs/m2/evidence/v0.4.0/browser-render-notes.md（当时是手工 DevTools，
// 仓库未留脚本），此处固化为可复跑资产。
//
// 模式由 URL 查询参数 ?vr=<mode> 选择：
//   （缺省）           库已打开、未选文档
//   board              视图 query 返回看板布局
//   error              properties_get 抛错（用于验证面板级错误边界）
//   render-error       properties_get 返回含 null 的数组（触发局部渲染期异常）
//   export-progress    export.docx 永不 resolve（浮层停在进度态，可确定性截图）
//   export-error       export.docx 以 IO 拒绝（浮层失败态）
//   parse-errors       index_errors 返回两条解析错误（设置「索引与维护」解析错误组）
//   no-plugins         app.pluginList 返回空数组（设置「插件」空态指引）
//   no-views           views_list 返回空（侧栏「视图」分区整段隐藏的**新行为**——
//                      v0.9.0 之前这里恒返回 1 个视图，空态从不被视觉回归覆盖）
//
// 刻意**不**桩 test_config / test_marker：App 依赖 testConfig() 返回 null 才不会
// 自动驱动（App.tsx 的 IRIS_TEST_HOOK 分支）。未实现的命令一律抛错，由调用方
// try/catch 消化——这与真实「命令不存在」的行为一致。

/**
 * @param {string} [platform] 注入给 app.about 的 platform（决定前端走哪个平台分支）。
 *   默认 darwin（macOS 基线）；Windows 基线传 windows-x86_64，让前端渲染 Windows 分支
 *   （自绘标题栏的窗口控制簇等），否则 Windows 基线拍到的是 macOS 形态。
 * @returns {string} 注入源码
 */
export function mockIpcSource(platform = "darwin") {
  return `(() => {
  // ── 冻结墙钟：视觉回归必须可复现 ────────────────────────────────────────
  // App 的保存态显示 \`已保存 HH:MM:SS\`（autosave.ts formatTime() 取 new Date()
  // 的本地时分秒），冲突副本名也带时间戳。墙钟会让基线每次运行都不同——
  // 16-link-completion 实测两次运行间抖动 0.042%，变化区域恰是状态栏右下角
  // 153×22 的 save-state 文本（**不是**补全弹窗，一度被误判为弹窗定位抖动）。
  // 冻结整个 Date 是安全的：src 内**零** Date.now() 使用（防抖/节流走 setTimeout
  // 与 performance.now()，不受影响），new Date() 仅 3 处且都是显示/命名用途。
  const FIXED_NOW = new Date(2026, 0, 1, 9, 30, 0).getTime();
  const RealDate = Date;
  const FrozenDate = function (...args) {
    if (!new.target) return new RealDate(FIXED_NOW).toString();
    return args.length === 0 ? new RealDate(FIXED_NOW) : new RealDate(...args);
  };
  FrozenDate.prototype = RealDate.prototype;
  FrozenDate.now = () => FIXED_NOW;
  FrozenDate.parse = RealDate.parse;
  FrozenDate.UTC = RealDate.UTC;
  window.Date = FrozenDate;

  const MODE = new URLSearchParams(location.search).get("vr") ?? "";
  const now = Date.now();
  const DOCS = [
    { rel_path: "文献/注意力机制.md", title: "注意力机制", size: 2048, mtime_ms: now },
    { rel_path: "文献/S4渲染.md", title: "S4 渲染", size: 3072, mtime_ms: now },
    { rel_path: "文献/S5表格.md", title: "S5 表格", size: 2048, mtime_ms: now },
    { rel_path: "文献/知识图谱.md", title: "知识图谱", size: 4096, mtime_ms: now },
    { rel_path: "文献/强化学习基础.md", title: "强化学习基础", size: 1024, mtime_ms: now },
    { rel_path: "我的笔记/长上下文方法综述.md", title: "长上下文方法综述", size: 8192, mtime_ms: now },
    { rel_path: "文献库.md", title: "文献库", size: 512, mtime_ms: now },
  ];
  const TEXT = {
    "文献/注意力机制.md": "---\\ntype: source\\ntitle: 注意力机制\\nyear: 2017\\nrating: 5\\nstatus: 已读\\ntags: [注意力, 架构]\\n---\\n\\n# 注意力机制\\n\\n**加粗** 与 *斜体* 与 \`行内代码\` 与 ~~删除线~~。\\n\\n- [ ] 未完成任务\\n- [x] 已完成任务\\n\\n- 无序列表项\\n+ 加号标记项\\n\\n3. 有序第一项\\n4. 有序第二项\\n   1) 嵌套子项\\n\\n- 续行对齐\\n  续行文本\\n\\n<!-- 这是 HTML 注释 -->\\n\\n<div>原生 HTML 块</div>\\n\\nTransformer 用注意力替代循环与卷积。[[知识图谱]] 与 [[强化学习基础]] 都引用了它。\\n\\n## 缩放点积\\n\\n行内公式 $e = mc^2$ 与 $\\\\sqrt{d_k}$ 正常渲染。\\n\\n$$Attention(Q,K,V) = softmax\\\\left(\\\\frac{QK^T}{\\\\sqrt{d_k}}\\\\right)V$$\\n\\n\`\`\`mermaid\\nflowchart LR\\n  A[源码] --> B[SVG]\\n\`\`\`\\n\\n> [!note] 提示\\n> 这是一个 callout 块。\\n\\n| 模型 | 年份 | 评分 |\\n| --- | --- | --- |\\n| **Transformer** | 2017 | 5 |\\n| BERT | 2018 | 4 |\\n\\n脚注引用[^1]。\\n\\n[^1]: 这是脚注内容。\\n\\n### 三级标题\\n\\n#### 四级标题\\n\\n链接形态：<https://example.com/angle>、https://example.com/bare、a@b.com、[引用式][ref]、[无定义][missing]、[[知识图谱]] 与 ![示意图][noref]。\\n\\n[ref]: https://example.com/ref\\n",
    "文献/S4渲染.md": "---\\ntype: report\\ntitle: S4 长文组件\\n---\\n\\n# 第一章 {#sec:one}\\n\\n## 未编号摘要 {-#sec:abs}\\n\\n> [!note] 提示标题\\n> note 卡片正文。\\n\\n> [!warning] 显存\\n> 警告正文：如 [@fig:flow] 所示。\\n\\n> [!weird] 未知类型\\n> 未知类型退化为引用块并标注。\\n\\n![流程示意](assets/fig-attention-flow.png){#fig:flow}\\n\\n图引用 [@fig:flow]、表引用 [@tbl:cmp]、节引用 [@sec:one] 与未编号 [@sec:abs]、悬空 [@fig:gone]。\\n\\nTable: 参数量对比 {#tbl:cmp}\\n\\n| 模型 | 参数量 |\\n|---|---|\\n| A | 7B |\\n\\n正文脚注[^a]与重复[^a]、[^b]。\\n\\n[^a]: 甲——第一条脚注。\\n[^b]: 乙——第二条脚注。\\n",
    "文献/S5表格.md": "# 表格组件\\n\\n前言段落。\\n\\nTable: 参数对比 {#tbl:cmp}\\n\\n| 甲 | 乙 |\\n|---|---|\\n| 1 | 2 |\\n| 3 | 4 |\\n\\n正文段落引用 [@tbl:cmp]。\\n\\n<table>\\n  <tr><th>模型</th><th colspan=\\"2\\">参数量</th></tr>\\n  <tr><td>A</td><td>7B</td><td rowspan=\\"2\\">备注</td></tr>\\n  <tr><td>B</td><td>13B</td></tr>\\n</table>\\n\\n坏表如下。\\n\\n<table></table>\\n\\n后记段落。\\n\\n对齐表：\\n\\n| 左 | 中 | 右 |\\n|:--|:-:|--:|\\n| a | b | c |\\n\\n表后紧跟分割线：\\n\\n| 甲 | 乙 |\\n|---|---|\\n| 1 | 2 |\\n---\\n\\n\`\`\`iris\\nwhere: type = \\"source\\"\\nsort: rating desc\\n\`\`\`\\n",
    "文献/知识图谱.md": "---\\ntype: source\\ntitle: 知识图谱\\nyear: 2019\\nrating: 4.5\\nstatus: 待读\\ntags: [图, 知识]\\n---\\n\\n# 知识图谱\\n\\n图结构知识表示。参见 [[注意力机制]]。\\n",
    "文献/强化学习基础.md": "---\\ntype: source\\ntitle: 强化学习基础\\nyear: 2015\\nrating: 4\\nstatus: 在读\\ntags: [强化]\\n---\\n\\n# 强化学习基础\\n\\nMDP 与策略梯度。\\n",
    "我的笔记/长上下文方法综述.md": "# 长上下文方法综述\\n\\n这是一篇较长的笔记。\\n\\n## 背景\\n\\n上下文窗口的扩展方法。\\n",
    "文献库.md": "---\\ntype: view\\nname: 文献库\\nlayout: table\\nfolder: 文献\\nrow_type: source\\n---\\n\\n# 文献库\\n\\n\`\`\`iris\\nwhere: type = \\"source\\" and rating >= 4\\nsort: rating desc, title asc\\ncolumns: [title, authors, year, rating, status, tags]\\n\`\`\`\\n\\n评分 ≥4 的文献。\\n",
  };
  const outline = (path) => {
    const items = [];
    let off = 0;
    for (const line of (TEXT[path] || "").split("\\n")) {
      const m = /^(#{1,6})\\s+(.*)$/.exec(line);
      if (m) {
        items.push({
          level: m[1].length,
          text: m[2],
          block_id: null,
          address: "#" + (items.length + 1),
          start_utf16: off,
        });
      }
      off += line.length + 1;
    }
    return items;
  };
  const linksFor = (path) => {
    const out = [];
    const re = /\\[\\[([^\\]]+)\\]\\]/g;
    let m;
    let i = 0;
    while ((m = re.exec(TEXT[path] || ""))) {
      const target = DOCS.find((d) => d.title === m[1]);
      out.push({
        source_doc: path,
        source_block: "#1/¶" + (i + 1),
        source_text: "Transformer 用注意力替代循环与卷积。",
        target_doc: target ? target.rel_path : null,
        target_block: null,
        kind: "link",
        raw: m[0],
        snapshot: m[1],
        status: target ? "ok" : "dangling",
      });
      i += 1;
    }
    return out;
  };
  const backlinks = (path) => {
    const out = [];
    for (const d of DOCS) {
      if (d.rel_path === path) continue;
      for (const l of linksFor(d.rel_path)) if (l.target_doc === path) out.push(l);
    }
    return out;
  };
  const entries = DOCS.map((d) => ({
    rel_path: d.rel_path,
    kind: "md",
    size: d.size,
    mtime_ms: d.mtime_ms,
    tags: [],
  }));
  entries.push({ rel_path: "assets/fig-3.png", kind: "attachment", size: 20480, mtime_ms: now, tags: [] });
  entries.push({ rel_path: "assets/参考文献.pdf", kind: "attachment", size: 102400, mtime_ms: now, tags: [] });

  const props = (path) => {
    const fm = /^---\\n([\\s\\S]*?)\\n---/.exec(TEXT[path] || "");
    const out = [];
    if (fm) {
      for (const line of fm[1].split("\\n")) {
        const i = line.indexOf(":");
        if (i < 0) continue;
        const k = line.slice(0, i).trim();
        const v = line.slice(i + 1).trim();
        let type = "text";
        let value = v;
        if (/^\\d+$/.test(v)) { type = "number"; value = Number(v); }
        else if (/^\\[.*\\]$/.test(v)) {
          type = "multi_select";
          value = v.slice(1, -1).split(",").map((s) => s.trim());
        }
        out.push({ key: k, type, value });
      }
    }
    return { doc: path, type: "source", properties: out, warnings: [] };
  };

  const ROWS = [
    { path: "文献/注意力机制.md", fields: { title: "注意力机制", authors: null, year: 2017, rating: 5, status: "已读", tags: ["注意力", "架构"] } },
    { path: "文献/知识图谱.md", fields: { title: "知识图谱", authors: null, year: 2019, rating: 4.5, status: "待读", tags: ["图", "知识"] } },
    { path: "文献/强化学习基础.md", fields: { title: "强化学习基础", authors: null, year: 2015, rating: 4, status: "在读", tags: ["强化"] } },
  ];

  // v0.10.1（debt B8/B9）：与 crates/iris-core/src/commands.rs::registry() 逐条镜像——
  // 此前只有 8 条桩且 3/7 条标题与注册表不一致，60 张基线对命令面板文案层永久失效
  // （规则 23 现在机械对拍 id + title）。
  // 与 crates/iris-core/src/commands.rs::registry() 逐条镜像（规则 10 机械对拍 id + title）。
  // 与 crates/iris-core/src/commands.rs::registry() 逐条镜像（规则 10 机械对拍 id + title）。
  const COMMANDS = [
    { id: "app.about", title: "关于 Iris", description: "版本与构建信息", visibility: "public", origin: "host", milestone: "M0", shortcut: null, when: null, params: [], cancelable: false },
    { id: "app.openSettings", title: "设置", description: "打开设置（主题 / 字号 / 栏宽 / 章节编号 / 关于）", visibility: "internal", origin: "host", milestone: "M2", shortcut: null, when: null, params: [], cancelable: false },
    { id: "app.openVault", title: "打开文件夹…", description: "选择一个文件夹作为库", visibility: "internal", origin: "host", milestone: "M0", shortcut: "Cmd+O", when: null, params: [], cancelable: false },
    { id: "doc.create", title: "新建文档", description: "新建一篇文档", visibility: "public", origin: "host", milestone: "M0", shortcut: "Cmd+N", when: null, params: [], cancelable: false },
    { id: "folder.create", title: "新建文件夹", description: "在当前文件夹下新建文件夹", visibility: "internal", origin: "host", milestone: "M1a", shortcut: null, when: null, params: [], cancelable: false },
    { id: "doc.openQuickly", title: "快速打开", description: "按标题打开文档", visibility: "internal", origin: "host", milestone: "M0", shortcut: "Cmd+P", when: null, params: [], cancelable: false },
    { id: "search.fullText", title: "全文检索", description: "全库检索正文与标题", visibility: "public", origin: "host", milestone: "M1b", shortcut: "Cmd+Shift+F", when: null, params: [], cancelable: false },
    { id: "doc.rename", title: "重命名", description: "重命名并更新引用它的链接", visibility: "public", origin: "host", milestone: "M1b", shortcut: null, when: null, params: [], cancelable: false },
    { id: "doc.move", title: "移动", description: "移动到别的文件夹并更新链接", visibility: "public", origin: "host", milestone: "M1b", shortcut: null, when: null, params: [], cancelable: false },
    { id: "doc.delete", title: "删除笔记", description: "物理删除指定笔记（不可恢复）", visibility: "public", origin: "host", milestone: "M4", shortcut: null, when: null, params: [{ name: "path", type: "string", required: true }, { name: "expectedHash", type: "string", required: true }], cancelable: false },
    { id: "links.rewrite", title: "重写链接", description: "把指向旧路径的链接改为新路径", visibility: "internal", origin: "host", milestone: "M1b", shortcut: null, when: null, params: [], cancelable: false },
    { id: "doc.save", title: "保存", description: "保存当前文档", visibility: "public", origin: "host", milestone: "M0", shortcut: "Cmd+S", when: null, params: [], cancelable: false },
    { id: "doc.reload", title: "重新载入", description: "放弃未保存修改，从磁盘重新读取", visibility: "internal", origin: "host", milestone: "M0", shortcut: null, when: null, params: [], cancelable: false },
    { id: "editor.toggleSource", title: "切换源码模式", description: "显示或隐藏语法标记（只改显示）", visibility: "public", origin: "host", milestone: "M1a", shortcut: null, when: null, params: [], cancelable: false },
    { id: "editor.focusMode", title: "专注模式", description: "隐藏侧栏/右栏/状态栏，只留正文", visibility: "public", origin: "host", milestone: "M4", shortcut: null, when: null, params: [], cancelable: false },
    { id: "editor.normalizeParagraphs", title: "段落规范化", description: "把选区或全篇普通段落内的软换行转为空行（可撤销）", visibility: "public", origin: "host", milestone: "v0.15.0", shortcut: null, when: null, params: [], cancelable: false },
    { id: "doc.saveAsset", title: "保存附件", description: "把剪贴板图片落盘到文档同级 assets/（写入闸门）", visibility: "internal", origin: "host", milestone: "v0.15.0", shortcut: null, when: "hasDoc", params: [{ name: "doc", type: "string", required: true }, { name: "ext", type: "string", required: true }, { name: "data", type: "string", required: true }], cancelable: false },
    { id: "link.insert", title: "插入链接", description: "插入指向文档或段落的链接", visibility: "public", origin: "host", milestone: "M1a", shortcut: null, when: null, params: [], cancelable: false },
    { id: "block.copyLink", title: "复制段链", description: "复制指向当前段落的链接", visibility: "public", origin: "host", milestone: "M1a", shortcut: null, when: null, params: [], cancelable: false },
    { id: "block.freeze", title: "固定段落编号", description: "给段落分配一个可被引用的固定编号", visibility: "internal", origin: "host", milestone: "M1a", shortcut: null, when: null, params: [], cancelable: false },
    { id: "panel.toggleBacklinks", title: "切换反链面板", description: "打开或关闭右侧面板", visibility: "internal", origin: "host", milestone: "M1a", shortcut: "Cmd+Shift+B", when: null, params: [], cancelable: false },
    { id: "property.set", title: "写入属性", description: "修改笔记的属性字段", visibility: "internal", origin: "host", milestone: "M1b", shortcut: null, when: null, params: [], cancelable: false },
    { id: "view.state", title: "保存视图状态", description: "记住列宽、排序与折叠", visibility: "internal", origin: "host", milestone: "M2 S3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "view.create", title: "新建视图", description: "在所选文件夹新建视图（表格或看板）", visibility: "public", origin: "host", milestone: "M2 S5", shortcut: null, when: null, params: [], cancelable: false },
    { id: "view.addRow", title: "新建行", description: "在视图所属文件夹新建一行笔记", visibility: "public", origin: "host", milestone: "M2 S5", shortcut: null, when: null, params: [], cancelable: false },
    { id: "index.rebuild", title: "重建索引", description: "重新扫描全库并重建索引", visibility: "internal", origin: "host", milestone: "M0", shortcut: null, when: null, params: [], cancelable: false },
    { id: "index.verify", title: "校验索引", description: "核对索引与文件是否一致", visibility: "internal", origin: "host", milestone: "v0.4.1", shortcut: null, when: null, params: [], cancelable: false },
    { id: "export.docx", title: "导出 Word", description: "导出为 .docx", visibility: "public", origin: "host", milestone: "M3 S2", shortcut: null, when: null, params: [], cancelable: false },
    { id: "export.pdf", title: "导出 PDF", description: "导出为 .pdf", visibility: "public", origin: "host", milestone: "M3 S2", shortcut: null, when: null, params: [], cancelable: false },
    { id: "export.typst", title: "导出 Typst 源", description: "导出排版源文件（调试用）", visibility: "internal", origin: "host", milestone: "M3 S2", shortcut: null, when: null, params: [], cancelable: false },
    { id: "table.mergeCells", title: "合并单元格", description: "合并选中的单元格", visibility: "public", origin: "host", milestone: "M3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "table.splitCell", title: "拆分单元格", description: "拆开合并的单元格", visibility: "public", origin: "host", milestone: "M3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "table.insertRowAbove", title: "上方插入行", description: "在上方插入一行", visibility: "public", origin: "host", milestone: "M3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "table.insertRowBelow", title: "下方插入行", description: "在下方插入一行", visibility: "public", origin: "host", milestone: "M3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "table.deleteRow", title: "删除行", description: "删除当前行", visibility: "public", origin: "host", milestone: "M3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "table.insertColLeft", title: "左插一列", description: "在左侧插入一列", visibility: "public", origin: "host", milestone: "M3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "table.insertColRight", title: "右插一列", description: "在右侧插入一列", visibility: "public", origin: "host", milestone: "M3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "table.deleteCol", title: "删除列", description: "删除当前列", visibility: "public", origin: "host", milestone: "M3", shortcut: null, when: null, params: [], cancelable: false },
    { id: "app.pluginList", title: "插件列表", description: "列出已发现的插件及其启用、准入与授权状态", visibility: "internal", origin: "host", milestone: "M6-8", shortcut: null, when: "hasVault", params: [], cancelable: false },
    { id: "app.pluginSetEnabled", title: "启用或停用插件", description: "写 vault 根 iris.yaml 的 plugins.enabled（经写入闸门）", visibility: "internal", origin: "host", milestone: "M6-8", shortcut: null, when: "hasVault", params: [{ name: "pluginId", type: "string", required: true }, { name: "enabled", type: "boolean", required: true }], cancelable: false },
    { id: "app.pluginGrant", title: "授予插件能力", description: "授予某插件一项能力（写宿主 app data，不进 vault）", visibility: "internal", origin: "host", milestone: "M6-8", shortcut: null, when: "hasVault", params: [{ name: "pluginId", type: "string", required: true }, { name: "capability", type: "string", required: true }], cancelable: false },
    { id: "app.pluginRevoke", title: "撤销插件能力", description: "撤销某插件的一项能力（下一次网关调用前生效）", visibility: "internal", origin: "host", milestone: "M6-8", shortcut: null, when: "hasVault", params: [{ name: "pluginId", type: "string", required: true }, { name: "capability", type: "string", required: true }], cancelable: false },
  ];

  // M6-8H：设置页插件管理面的 fixture（确定性：一条已准入已启用、一条未准入带原因）。
  const PLUGIN_LIST = [
    {
      pluginId: "com.example.chart",
      enabled: true,
      admitted: true,
      declared: ["editor:decorate", "fs-read"],
      granted: ["editor:decorate"],
      effective: ["editor:decorate"],
      refusal: null,
    },
    {
      pluginId: "com.example.broken",
      enabled: false,
      admitted: false,
      declared: [],
      granted: [],
      effective: [],
      refusal: "manifest 缺失",
    },
  ];

  const TYPES = {
    dialect: null,
    types: {
      source: {
        properties: {
          title: { type: "text", label: "标题" },
          year: { type: "number", label: "年份" },
          rating: { type: "number", label: "评分" },
          status: { type: "select", label: "状态", options: ["已读", "在读", "待读"] },
          tags: { type: "multi_select", label: "标签" },
        },
        property_order: ["title", "year", "rating", "status", "tags"],
      },
    },
    warnings: [],
  };

  const block = (doc) => ({
    doc,
    address: "#1/¶1",
    block_id: null,
    kind: "paragraph",
    text: "块内容",
    start_byte: 0,
    end_byte: 12,
    start_utf16: 0,
    end_utf16: 4,
  });

  const handlers = {
    export_assets_get: () => [],
    command_list: () => COMMANDS,
    command_execute: (args) => {
      const id = args && args.request && args.request.id;
      if (id === "app.about") {
        // 版本号用**中性占位**，不写真实版本：
        //   - 写死旧版本（此前是 "0.5.1"）是虚假声称——v0.5.2 的基线图里状态栏
        //     仍显示「Iris 0.5.1」，而视觉回归永远测不出版本漂移；
        //   - 写真实版本又会让**每次版本号提升都强制重建全部基线**，把「像素/布局
        //     对拍」和「发版流程」耦在一起。
        // 视觉回归的职责是像素与布局，不是版本号；版本一致性由 check-version.sh 管。
        return { ok: true, value: { name: "Iris", version: "0.0.0-vr", build: "visual-regression", platform: ${JSON.stringify(platform)} } };
      }
      if (id === "app.openVault") {
        return { ok: true, value: { root: "/tmp/vault", name: "vault", docs: DOCS, warnings: [] } };
      }
      if (id === "app.openSettings") return { ok: true, value: { action: "openSettings" } };
      // M6-8H：插件管理面四条内部命令（设置页入口；视觉回归只拍呈现，不做真实启停）。
      if (id === "app.pluginList") {
        return { ok: true, value: MODE === "no-plugins" ? [] : PLUGIN_LIST };
      }
      if (id === "app.pluginSetEnabled" || id === "app.pluginGrant" || id === "app.pluginRevoke") {
        return { ok: true, value: { ...(args.request.params || {}) } };
      }
      // 源码模式：内核返回宿主意图，外壳自己切装饰（不写盘、不触发保存）。
      if (id === "editor.toggleSource") return { ok: true, value: { action: "toggleSource" } };
      // 段落规范化：内核返回宿主意图，改写由外壳驱动当前编辑器事务（v0.15.0）。
      if (id === "editor.normalizeParagraphs") {
        return { ok: true, value: { action: "normalizeParagraphs" } };
      }
      // 粘贴图片落盘：返回 vault 相对路径（视觉回归只拍呈现，不落真实附件）。
      if (id === "doc.saveAsset") {
        return { ok: true, value: { path: "assets/1700000000000-vr.png" } };
      }
      // doc.save 返回 { hash }（docSaveExecutor 契约）；缺它会让状态栏常驻「保存失败」，
      // 污染所有含编辑动作的状态截图。
      if (id === "doc.save") {
        return { ok: true, value: { hash: "vr-saved-" + now } };
      }
      // 导出浮层三态：exportDoc 经 executeCommand → command_execute（不是独立命令）。
      //   export-progress：永不 resolve → 浮层确定性停在进度态
      //   export-error：   以 IO 拒绝 → 失败态（可执行指引 + 折叠明细）
      if (id === "export.docx" || id === "export.pdf") {
        if (MODE === "export-progress") return new Promise(() => {});
        if (MODE === "export-error") {
          return Promise.reject({
            code: "IO",
            message: "目标只读：/tmp/out/综述.docx（permission denied）",
          });
        }
        const format = id === "export.docx" ? "docx" : "pdf";
        return { ok: true, value: { path: "/tmp/out/综述." + format, format } };
      }
      // M4 新能力面：专注模式返回宿主意图，doc.delete 静默成功。
      if (id === "editor.focusMode") return { ok: true, value: { action: "toggleFocusMode" } };
      if (id === "doc.delete") return { ok: true, value: null };
      return { ok: true, value: null };
    },
    doc_read: (a) => ({
      rel_path: a.relPath,
      text: TEXT[a.relPath] || "",
      hash: "hash-" + a.relPath,
      mtime_ms: now,
      original_line_ending: "lf",
    }),
    doc_list: () => DOCS,
    file_list: () => ({ entries, folders: ["文献", "我的笔记", "assets"], warnings: [] }),
    index_status: () => ({
      state: "ready",
      done: 0,
      total: 0,
      docs: DOCS.length,
      blocks: 42,
      parse_errors: 0,
      verified_docs: DOCS.length,
      verify_partial: false,
    }),
    index_errors: () =>
      MODE === "parse-errors"
        ? [
            { path: "坏笔记.md", message: "frontmatter 无法解析" },
            { path: "文献/S4 渲染.md", message: "解析失败：未闭合的围栏" },
          ]
        : [],
    views_list: () =>
      MODE === "no-views"
        ? []
        : [{ path: "文献库.md", name: "文献库", layout: MODE === "board" ? "board" : "table" }],
    view_query: () => ({
      name: "文献库",
      layout: MODE === "board" ? "board" : "table",
      group: MODE === "board" ? "status" : null,
      folder: "文献",
      row_type: "source",
      columns: ["title", "authors", "year", "rating", "status", "tags"],
      rows: ROWS,
      errors: [],
      warnings: [],
      truncated: false,
    }),
    // v0.12.15 / B6b：视图笔记模型（与 view_query 同源）
    view_note_model: () => ({
      name: "文献库",
      layout: MODE === "board" ? "board" : "table",
      folder: "文献",
      row_type: "source",
      iris: {
        query:
          'where: type = "source" and rating >= 4\\nsort: rating desc, title asc\\ncolumns: [title, authors, year, rating, status, tags]',
        start_line: 9,
        end_line: 13,
      },
      explanation: "评分 ≥4 的文献。",
      sort: [
        ["rating", true],
        ["title", false],
      ],
      errors: [],
      warnings: [],
    }),
    view_state_get: () => ({ version: 1, views: {} }),
    outline: (a) => outline(a.doc),
    backlinks_for: (a) => backlinks(a.doc),
    links_for_source: (a) => linksFor(a.doc),
    missing_assets: () => [],
    // 图题注：返回可被 headless 浏览器加载的 URL（dev server 提供仓库内图片）
    asset_url: (a) =>
      a.rel === "assets/fig-attention-flow.png"
        ? "http://localhost:5173/tests/golden/m3-export/assets/fig-attention-flow.png"
        : null,
    invalid_links: () => [],
    link_candidates: () =>
      DOCS.slice(0, 3).map((d) => ({
        doc: d.rel_path,
        title: d.title,
        block_id: null,
        snapshot: d.title,
        kind: "link",
      })),
    properties_get: (a) => {
      // error：IPC 抛错 → 面板自身的 loadError 路径（14-panel-error）
      if (MODE === "error") throw { code: "MOCK_ERROR", message: "视觉回归注入的属性读取失败" };
      // render-error：返回结构损坏的快照 → 面板**渲染期**抛错 → ScopedErrorBoundary
      // （21-panel-render-error）。这两条路径必须分别覆盖：前者面板自己消化，
      // 后者只有局部边界能救（否则整个应用被替换）。
      if (MODE === "render-error") {
        // properties 必须是数组（否则 usePropertiesPanel 的 snap.properties.length
        // 先抛，被它自己的 catch 消化成 loadError——那就测不到局部边界了）。
        // 数组里放 null：buildRows 的 properties.map((p) => [p.key, p]) 在
        // PropertiesPanel 的 useMemo 里抛错 → 真正的渲染期异常。
        return { doc: a.doc, type: "source", properties: [null], warnings: [] };
      }
      // type-null：笔记没有信息字段 → PropertiesPanel 走「类型引导」，渲染
      // <select id="property-type-pick"> + 主按钮「设置」（.primary）。该按钮只在
      // snapshot.type === null 时出现，常规状态拍不到（v0.5.2 S7 补覆盖）。
      if (MODE === "type-null") {
        return { doc: a.doc, type: null, properties: [], warnings: [] };
      }
      return props(a.doc);
    },
    types_get: () => TYPES,
    block_get: (a) => block(a.doc),
    block_get_by_id: () => block(""),
    block_at: (a) => block(a.doc),
    search_full_text: (a) => {
      const q = ((a && a.query) || "").trim();
      if (!q) return [];
      return [
        {
          path: "文献/注意力机制.md",
          title: "注意力机制",
          address: "#1/¶1",
          snippet: "Transformer 用" + q + "替代循环与卷积。",
          ranges: [{ start: 11, end: 11 + q.length }],
          score: 1,
          short_query: false,
        },
      ];
    },
    // M6-8H：准入快照保持**空**——贡献面（插件围栏 / 状态栏插槽）不进视觉基线，
    // 既有状态不因插件贡献而变；设置页管理面走上面的 app.pluginList。
    plugin_admission: () => ({
      enabledPluginIds: [],
      admittedPluginIds: [],
      grants: [],
      renderers: [],
      slots: [],
    }),
    // M6-8H：安全模式状态与两个入口（确定性回包，不含时间戳）。
    plugin_safe_mode: () => ({ active: false, nextLaunch: false }),
    plugin_safe_mode_apply: (a) => ({
      active: a?.action === "unloadAll",
      nextLaunch: a?.action === "nextLaunch" ? !!a.enabled : false,
      purgedKeys: a?.action === "unloadAll" ? 2 : 0,
      purgeError: null,
    }),
    "plugin:event|listen": () => 1,
    "plugin:event|unlisten": () => null,
    "plugin:dialog|open": () => "/tmp/vault",
    // v0.10.2：@tauri-apps/plugin-dialog 的 confirm() 实际走 message（带自定义按钮），
    // 不是 confirm——此前只桩了后者，导致 index.rebuild 的确认框在 mock 环境 reject
    // （手工验收项 11b 首跑即暴露）。两者都保留：mock 要继续兼容旧调用形态。
    // 真实协议返回被点按钮的 label 字符串；confirm() 判断 === okLabel。
    // 返回 true 会让确认永远解析为 false（v0.10.2 11b 首跑实测）。
    "plugin:dialog|message": (args) =>
      args?.buttons?.OkCancelCustom?.[0] ?? args?.buttons?.YesNoCustom?.[0] ?? "Ok",
    "plugin:dialog|confirm": () => true,
  };

  let cbSeq = 1;
  const callbacks = new Map();
  // @tauri-apps/api 的 _unlisten 会读 window.__TAURI_EVENT_PLUGIN_INTERNALS__
  // .unregisterListener（event.js:100）；缺它会在组件卸载时报 TypeError，
  // 污染页面错误信号。
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: () => undefined,
  };
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => {
      const h = handlers[cmd];
      if (!h) throw { code: "NOT_IMPLEMENTED", message: "visual-regression mock 未实现 " + cmd };
      return h(args || {});
    },
    transformCallback: (cb) => {
      const id = cbSeq++;
      callbacks.set(id, cb);
      return id;
    },
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { label: "main", windowLabel: "main" },
    },
  };
})();`;
}
