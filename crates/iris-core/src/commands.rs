//! 命令注册表：一切功能的唯一入口（architecture S2）。
//!
//! 命令先登记在 docs/commands.md 再实现（AGENTS 规则 9）；此处是登记表的代码形态。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::error::CoreError;
use crate::model::{Actor, Capability, CommandVisibility, PluginAccess, PluginDenyReason};
use crate::parser::is_valid_block_id;
use crate::path::{is_md, normalize_nfc, validate_link_rel};
use crate::resolver::{block_snapshot, format_block_link, format_doc_link};
use crate::session::Session;

/// 命令描述符。IPC 类型的唯一定义处：ipc 层只 re-export，不另写同名字段。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct CommandDescriptor {
    pub id: String,
    pub title: String,
    pub description: String,
    pub visibility: CommandVisibility,
    /// 命令来源：宿主静态注册表，还是活动插件贡献的动态命令（M6-8D 复核补齐）。
    /// 插件命令在加载后并入命令清单、停用即撤回；它们没有宿主侧的用户可见元数据
    /// （无参数 schema、无说明），外壳据此把它们与宿主命令分开处理。
    pub origin: CommandOrigin,
    pub milestone: String,
    pub shortcut: Option<String>,
    /// 简单上下文谓词；不满足时面板隐藏、后端拒绝（UNAVAILABLE）
    pub when: Option<WhenPredicate>,
    /// 参数 schema（仅描述，M0 不生成表单）
    pub params: Vec<ParamSpec>,
    /// 是否可取消（M6-7 起：提交点前有真实取消检查点的长任务为 true；内核签名仍同步）
    pub cancelable: bool,
    /// 长任务执行元数据（v0.12.11 / B4 / ADR-0049）：`true` 表示该命令的慢工作
    /// 可在 session 锁外执行（IPC 只按本字段分派，不再维护 `LONG_OPS` 名单）。
    pub long_running: bool,
}

/// 命令来源。宿主静态命令与插件贡献的动态命令共用同一个 `CommandDescriptor` 形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum CommandOrigin {
    Host,
    Plugin,
}

/// 命令可用性谓词（S4 §4.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum WhenPredicate {
    HasVault,
    HasIndex,
    HasDoc,
    IsDirty,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct ParamSpec {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub required: bool,
}

/// 校验 `when`：`hasVault` 以后端会话为真相；`hasDoc`/`isDirty` 由外壳上下文断言、后端复核。
pub fn when_satisfied(
    when: Option<WhenPredicate>,
    has_vault: bool,
    has_index: bool,
    ctx: &Value,
) -> bool {
    let flag = |key: &str| ctx.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    match when {
        None => true,
        Some(WhenPredicate::HasVault) => has_vault,
        Some(WhenPredicate::HasIndex) => has_vault && has_index,
        Some(WhenPredicate::HasDoc) => has_vault && flag("hasDoc"),
        Some(WhenPredicate::IsDirty) => flag("isDirty"),
    }
}

fn param(name: &str, type_name: &str, required: bool) -> ParamSpec {
    ParamSpec {
        name: name.to_string(),
        type_name: type_name.to_string(),
        required,
    }
}

/// 命令 ID 规则：`^[a-z][a-z0-9]*(\.[a-z][a-zA-Z0-9]*)+$`。
pub fn is_valid_command_id(id: &str) -> bool {
    let mut segments = id.split('.');
    let Some(first) = segments.next() else {
        return false;
    };
    if !is_first_segment(first) {
        return false;
    }
    let mut rest = 0;
    for segment in segments {
        if !is_dot_segment(segment) {
            return false;
        }
        rest += 1;
    }
    rest > 0
}

fn is_first_segment(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn is_dot_segment(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric())
}

/// 已注册命令（S4：元数据补全；与 docs/commands.md 的 M0 清单对齐）。
///
/// v0.11.8：返回 `&'static [CommandDescriptor]` 而非 `Vec`——此前每次调用都从零构造
/// 36 个描述符（150 次 `.into()` + 55 个 `param()` 各 2 次 `to_string()` + 21 个
/// `Vec<ParamSpec>` ≈ **282 次堆分配**），而 `execute` 每次命令分发只为读一个 `when`
/// 字段就付这份代价。改为 `OnceLock` 后热路径零分配。
///
/// 返回不可变切片而非 `Vec` 是刻意的：注册表是编译期常量，不应被调用方改写；未来的
/// 插件 SDK（S5）拿到的也应是只读视图。所有既有调用点源码兼容——`into_iter()` 在
/// `&[T]` 上产出 `&T`，`iter()` / `len()` / 下标访问行为不变。
pub fn registry() -> &'static [CommandDescriptor] {
    static REGISTRY: std::sync::OnceLock<Vec<CommandDescriptor>> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(build_registry)
}

/// 构造注册表（只应由 `registry()` 调用一次）。
fn build_registry() -> Vec<CommandDescriptor> {
    vec![
        CommandDescriptor {
            id: "app.about".into(),
            title: "关于 Iris".into(),
            description: "版本与构建信息".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M0".into(),
            shortcut: None,
            when: None,
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "app.openSettings".into(),
            title: "设置".into(),
            description:
                "打开设置（主题 / 字号 / 栏宽 / 章节编号 / 字体 / 强调色 / 段首缩进 / 关于）".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M2".into(),
            shortcut: None,
            when: None,
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "app.openVault".into(),
            title: "打开文件夹…".into(),
            description: "选择一个文件夹作为库".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M0".into(),
            shortcut: Some("Cmd+O".into()),
            when: None,
            params: vec![param("path", "string", true)],
            cancelable: true,
            long_running: true,
        },
        CommandDescriptor {
            id: "doc.create".into(),
            title: "新建文档".into(),
            description: "新建一篇文档".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M0".into(),
            shortcut: Some("Cmd+N".into()),
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("folder", "string", true),
                param("name", "string", true),
                param("content", "string", false),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "folder.create".into(),
            title: "新建文件夹".into(),
            description: "在当前文件夹下新建文件夹".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M1a".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("folder", "string", false),
                param("name", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "doc.openQuickly".into(),
            title: "快速打开".into(),
            description: "按标题打开文档".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M0".into(),
            shortcut: Some("Cmd+P".into()),
            when: Some(WhenPredicate::HasVault),
            params: vec![param("query", "string", false)],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "search.fullText".into(),
            title: "全文检索".into(),
            description: "全库检索正文与标题".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M1b".into(),
            shortcut: Some("Cmd+Shift+F".into()),
            // 有 vault 即可调用；索引不可用时由 session 返回 INDEX_UNAVAILABLE。
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("query", "string", true),
                param("limit", "number", false),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "doc.rename".into(),
            title: "重命名".into(),
            description: "重命名并更新引用它的链接".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M1b".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("path", "string", true),
                param("newName", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "doc.move".into(),
            title: "移动".into(),
            description: "移动到别的文件夹并更新链接".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M1b".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("path", "string", true),
                param("newFolder", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "links.rewrite".into(),
            title: "重写链接".into(),
            description: "把指向旧路径的链接改为新路径".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M1b".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("oldPath", "string", true),
                param("newPath", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "doc.save".into(),
            title: "保存".into(),
            description: "保存当前文档".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M0".into(),
            shortcut: Some("Cmd+S".into()),
            // M6-8D 复核补齐：`doc.save` 升为公共命令后对插件开放。它的前置条件
            // （path + expectedHash）自足，不需要 UI 上下文——`when` 不能是 HasDoc，
            // 否则插件（context = null）永远不可达。
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("path", "string", true),
                param("content", "string", true),
                param("expectedHash", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "doc.reload".into(),
            title: "重新载入".into(),
            description: "放弃未保存修改，从磁盘重新读取".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M0".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![param("path", "string", true)],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "editor.toggleSource".into(),
            title: "切换源码模式".into(),
            description: "显示或隐藏语法标记（只改显示）".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M1a".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "link.insert".into(),
            title: "插入链接".into(),
            description: "插入指向文档或段落的链接".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M1a".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("sourceDoc", "string", true),
                param("targetDoc", "string", true),
                param("targetBlock", "string", false),
                param("text", "string", false),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "block.copyLink".into(),
            title: "复制段链".into(),
            description: "复制指向当前段落的链接".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M1a".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("doc", "string", true),
                param("blockId", "string", true),
                param("sourceDoc", "string", false),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "block.freeze".into(),
            title: "固定段落编号".into(),
            description: "给段落分配一个可被引用的固定编号".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M1a".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("doc", "string", true),
                param("address", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "panel.toggleBacklinks".into(),
            title: "切换反链面板".into(),
            description: "打开或关闭右侧面板".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M1a".into(),
            shortcut: Some("Cmd+Shift+B".into()),
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "property.set".into(),
            title: "写入属性".into(),
            description: "修改笔记的属性字段".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M1b".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("doc", "string", true),
                param("key", "string", true),
                param("value", "string|number|boolean|string[]|null", true),
                param("expectedHash", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "view.state".into(),
            title: "保存视图状态".into(),
            description: "记住列宽、排序与折叠".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M2 S3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("viewPath", "string", true),
                param("columns", "object", false),
                param("sort", "object", false),
                param("clearSort", "boolean", false),
                param("collapse", "object", false),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "view.create".into(),
            title: "新建视图".into(),
            description: "在所选文件夹新建视图（表格或看板）".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M2 S5".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("folder", "string", true),
                param("name", "string", true),
                param("row_type", "string", false),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "view.addRow".into(),
            title: "新建行".into(),
            description: "在视图所属文件夹新建一行笔记".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M2 S5".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![param("viewPath", "string", true)],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "index.rebuild".into(),
            title: "重建索引".into(),
            description: "重新扫描全库并重建索引".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M0".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasIndex),
            params: vec![],
            cancelable: true,
            long_running: true,
        },
        CommandDescriptor {
            id: "index.verify".into(),
            title: "校验索引".into(),
            description: "核对索引与文件是否一致".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "v0.4.1".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasIndex),
            params: vec![],
            cancelable: true,
            long_running: true,
        },
        CommandDescriptor {
            id: "export.docx".into(),
            title: "导出 Word".into(),
            description: "导出为 .docx".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3 S2".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("doc", "string", true),
                param("dest", "string", true),
                param("assets", "array", false),
                // v0.8.0（spec v0.45 §2.8）：是否写章节编号；缺省 false。
                param("numbering", "boolean", false),
            ],
            cancelable: true,
            long_running: true,
        },
        CommandDescriptor {
            id: "export.pdf".into(),
            title: "导出 PDF".into(),
            description: "导出为 .pdf".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3 S2".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("doc", "string", true),
                param("dest", "string", true),
                param("assets", "array", false),
                // v0.8.0（spec v0.45 §2.8）：是否写章节编号；缺省 false。
                param("numbering", "boolean", false),
            ],
            cancelable: true,
            long_running: true,
        },
        CommandDescriptor {
            id: "export.typst".into(),
            title: "导出 Typst 源".into(),
            description: "导出排版源文件（调试用）".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M3 S2".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("doc", "string", true),
                param("dest", "string", true),
                param("assets", "array", false),
                // v0.8.0（spec v0.45 §2.8）：是否写章节编号；缺省 false。
                param("numbering", "boolean", false),
            ],
            cancelable: true,
            long_running: true,
        },
        // M3 S5 表格组件（commands.md M3 登记）：内核无 UI，一律返回宿主意图，
        // 由表格组件重写表块字节（spec §2.7 升格/降格，合并不丢）。
        CommandDescriptor {
            id: "table.mergeCells".into(),
            title: "合并单元格".into(),
            description: "合并选中的单元格".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "table.splitCell".into(),
            title: "拆分单元格".into(),
            description: "拆开合并的单元格".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "table.insertRowAbove".into(),
            title: "上方插入行".into(),
            description: "在上方插入一行".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "table.insertRowBelow".into(),
            title: "下方插入行".into(),
            description: "在下方插入一行".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "table.deleteRow".into(),
            title: "删除行".into(),
            description: "删除当前行".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "table.insertColLeft".into(),
            title: "左插一列".into(),
            description: "在左侧插入一列".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "table.insertColRight".into(),
            title: "右插一列".into(),
            description: "在右侧插入一列".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "table.deleteCol".into(),
            title: "删除列".into(),
            description: "删除当前列".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M3".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        // M4 新能力面（commands.md M4 登记）：物理删除笔记。
        CommandDescriptor {
            id: "doc.delete".into(),
            title: "删除笔记".into(),
            description: "物理删除指定笔记（不可恢复；写入闸门 actor/expectedHash）".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M4".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("path", "string", true),
                // spec I9：删除也是写入，必须声明调用方看到的那一版。外部改写后删除
                // 返回 WRITE_CONFLICT，不静默销毁较新内容。
                param("expectedHash", "string", true),
            ],
            // 同步不可逆操作：execute 里 remove_file 之后才返回，不存在可取消窗口。
            // 标 true 等于向未来的插件 SDK 承诺一个不存在的取消点（v0.11.4 订正）。
            cancelable: false,
            long_running: false,
        },
        // M4 新能力面（commands.md M4 登记）：专注模式，宿主布局意图。
        CommandDescriptor {
            id: "editor.focusMode".into(),
            title: "专注模式".into(),
            description: "隐藏侧栏/右栏/状态栏，只留正文".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "M4".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        // v0.15.0：段落规范化，宿主意图；改写由外壳驱动当前编辑器事务（commands.md）。
        CommandDescriptor {
            id: "editor.normalizeParagraphs".into(),
            title: "段落规范化".into(),
            description: "把选区或全篇普通段落内的软换行转为空行（可撤销）".into(),
            visibility: CommandVisibility::Public,
            origin: CommandOrigin::Host,
            milestone: "v0.15.0".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        // v0.15.0（阶段 3，commands.md）：剪贴板图片落盘，内部命令（宿主粘贴图片时调用）。
        CommandDescriptor {
            id: "doc.saveAsset".into(),
            title: "保存附件".into(),
            description: "把剪贴板图片落盘到文档同级 assets/（写入闸门）".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "v0.15.0".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasDoc),
            params: vec![
                param("doc", "string", true),
                param("ext", "string", true),
                param("data", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        // M6-8B 宿主管理面（commands.md「插件命令」节）：内部命令，不进 ⌘K 面板，
        // 入口是设置页；插件不可调用（内部命令对插件不可达）。
        CommandDescriptor {
            id: "app.pluginList".into(),
            title: "插件列表".into(),
            description: "列出已发现的插件及其启用、准入与授权状态".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M6-8".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "app.pluginSetEnabled".into(),
            title: "启用或停用插件".into(),
            description: "写 vault 根 iris.yaml 的 plugins.enabled（经写入闸门）".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M6-8".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("pluginId", "string", true),
                param("enabled", "boolean", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "app.pluginGrant".into(),
            title: "授予插件能力".into(),
            description: "授予某插件一项能力（写宿主 app data，不进 vault）".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M6-8".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("pluginId", "string", true),
                param("capability", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
        CommandDescriptor {
            id: "app.pluginRevoke".into(),
            title: "撤销插件能力".into(),
            description: "撤销某插件的一项能力（下一次网关调用前生效）".into(),
            visibility: CommandVisibility::Internal,
            origin: CommandOrigin::Host,
            milestone: "M6-8".into(),
            shortcut: None,
            when: Some(WhenPredicate::HasVault),
            params: vec![
                param("pluginId", "string", true),
                param("capability", "string", true),
            ],
            cancelable: false,
            long_running: false,
        },
    ]
}

/// 公共命令的插件可达性分类。默认拒绝：每条公共命令必须在此明确登记。
/// 这个表不是 IPC 契约，不改变 `CommandDescriptor`；M6-8 扩展插件面时逐条补齐。
///
/// 口径（`docs/plugins.md` §5 / commands.md「插件命令」节）：
/// - **能力**：读走 `fs-read`；写走 `fs-write`；导出读源文档 + 写导出目标（`fs-read` + `fs-write`）；
/// - **不得是空能力表**（那等于给插件一条零门槛命令）；
/// - **UI 上下文命令仍宿主专属**：`when` 需要 `HasDoc` / `IsDirty`（外壳上下文）的一律
///   `HostOnly`，插件调用没有 UI 上下文；
/// - **写**：改写与删除带 `expectedHash` 前置条件（`doc.save` / `doc.delete`）；创建类
///   （`doc.create` / `view.create` / `view.addRow`）以 must-not-exist 为前置条件
///   （不会覆盖既有内容），写入者记 `Actor::Plugin`；`view.addRow` 先读视图笔记再
///   写新行，故同时要求 `fs-read`；
/// - **长任务**：M6-8D 起对插件开放（`export.*`），走锁外分派 + 预算超时 + 取消令牌。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PluginExposure {
    HostOnly,
    Allowed(&'static [Capability]),
}

fn plugin_exposure(command: &str) -> Option<PluginExposure> {
    use Capability::{FsRead, FsWrite};
    use PluginExposure::HostOnly;

    Some(match command {
        // 读：fs-read。
        "search.fullText" => PluginExposure::Allowed(&[FsRead]),
        // 写：fs-write。改写与删除带 expectedHash；创建类以 must-not-exist 保护（不会覆盖）。
        "doc.save" | "doc.delete" | "doc.create" | "view.create" => {
            PluginExposure::Allowed(&[FsWrite])
        }
        // view.addRow 先读视图笔记（folder / row_type）再以 must-not-exist 建行：读写都要。
        "view.addRow" => PluginExposure::Allowed(&[FsRead, FsWrite]),
        // 导出：读源文档 + 写导出目标。长任务，锁外分派、超时与取消与宿主同口径。
        "export.docx" | "export.pdf" => PluginExposure::Allowed(&[FsRead, FsWrite]),
        // 公共但对插件不可达——逐条列出：
        // - UI 上下文命令（`when` 需要 HasDoc）：doc.rename / doc.move / editor.* /
        //   link.insert / block.copyLink / table.*
        // - 无对应能力的宿主信息命令：app.about
        // - 写命令缺 expectedHash 前置条件：doc.rename / doc.move（与上面的 UI 上下文重叠）
        "app.about"
        | "doc.rename"
        | "doc.move"
        | "editor.toggleSource"
        | "editor.focusMode"
        | "editor.normalizeParagraphs"
        | "link.insert"
        | "block.copyLink"
        | "table.mergeCells"
        | "table.splitCell"
        | "table.insertRowAbove"
        | "table.insertRowBelow"
        | "table.deleteRow"
        | "table.insertColLeft"
        | "table.insertColRight"
        | "table.deleteCol" => HostOnly,
        _ => return None,
    })
}

fn plugin_denied(
    reason: PluginDenyReason,
    command: &str,
    capabilities: Vec<Capability>,
) -> CoreError {
    CoreError::PluginAccessDenied {
        reason,
        command: command.to_string(),
        capabilities,
    }
}

/// 授权在 `when` 与处理分支之前完成：拒绝不读取可用性、不产生副作用。
///
/// 每次分发都重读 `iris.yaml` 的 `plugins.enabled`：插件调用不是热路径，用一次读盘换
/// 「禁用立即生效」，缓存的授权不能替代这一步。
fn authorize_plugin(
    session: &Session,
    access: &PluginAccess,
    desc: &CommandDescriptor,
) -> Result<(), CoreError> {
    let enabled = session
        .vault()
        .map(|vault| {
            crate::properties::load_registry(vault.root())
                .plugins_enabled
                .iter()
                .any(|id| id == access.plugin_id())
        })
        .unwrap_or(false);
    if !enabled {
        return Err(plugin_denied(
            PluginDenyReason::PluginDisabled,
            &desc.id,
            Vec::new(),
        ));
    }
    if desc.visibility != CommandVisibility::Public {
        return Err(plugin_denied(
            PluginDenyReason::CommandNotPublic,
            &desc.id,
            Vec::new(),
        ));
    }
    // 走到这里必然是公共命令：宿主专用与未登记一律拒绝（未登记由完备性测试挡住）。
    let required = match plugin_exposure(&desc.id) {
        Some(PluginExposure::Allowed(required)) => required,
        Some(PluginExposure::HostOnly) | None => {
            return Err(plugin_denied(
                PluginDenyReason::CommandNotExposed,
                &desc.id,
                Vec::new(),
            ));
        }
    };
    let missing: Vec<Capability> = required
        .iter()
        .copied()
        .filter(|capability| !access.has(*capability))
        .collect();
    if !missing.is_empty() {
        return Err(plugin_denied(
            PluginDenyReason::CapabilityNotGranted,
            &desc.id,
            missing,
        ));
    }
    Ok(())
}

/// 写入者只由经准入的调用身份产生；宿主保留原有的 Editor/User 语义。
fn write_actor(plugin: Option<&PluginAccess>, host_default: Actor) -> Actor {
    match plugin {
        Some(access) => Actor::Plugin(access.plugin_id().to_string()),
        None => host_default,
    }
}

/// 宿主执行入口：宿主可列出并执行全部命令，可见性约束的是下方插件入口。
pub fn execute(
    session: &mut Session,
    id: &str,
    params: Value,
    context: &Value,
) -> Result<Value, CoreError> {
    execute_inner(session, None, id, params, context)
}

/// 插件执行入口（已准入身份）：身份与授权由宿主直接传入，绝不从命令请求或参数反序列化。
/// 未登记的公共命令同样拒绝；能力检查先于 `when` 和任何处理分支。
/// 外部调用方拿不到可伪造的 `PluginAccess`（构造函数是 crate 内可见），应改用
/// [`execute_for_plugin_id`] 现场准入。
pub fn execute_for_plugin(
    session: &mut Session,
    access: &PluginAccess,
    id: &str,
    params: Value,
    context: &Value,
) -> Result<Value, CoreError> {
    execute_inner(session, Some(access), id, params, context)
}

/// 插件执行入口（推荐）：**每次调用现场准入**——`plugin::admit` 重读启用状态、manifest
/// 与授权，因此撤权 / 禁用在下一次网关调用前生效；`PluginAccess` 只能由此产生。
pub fn execute_for_plugin_id(
    session: &mut Session,
    plugin_id: &str,
    grants_dir: Option<&std::path::Path>,
    id: &str,
    params: Value,
    context: &Value,
) -> Result<Value, CoreError> {
    let access = plugin_access(session, plugin_id, grants_dir, id)?;
    execute_for_plugin(session, &access, id, params, context)
}

/// 现场准入（M6-8B）：`manifest ∩ grant ∩ enabled` → 不可伪造的 `PluginAccess`。
/// 拒绝原因映射到 `CoreError::PluginAccessDenied`（`command` 用于错误详情）。
fn plugin_access(
    session: &Session,
    plugin_id: &str,
    grants_dir: Option<&std::path::Path>,
    command: &str,
) -> Result<PluginAccess, CoreError> {
    let Ok(vault) = session.vault() else {
        return Err(plugin_denied(
            PluginDenyReason::PluginDisabled,
            command,
            Vec::new(),
        ));
    };
    let root = vault.root().to_path_buf();
    match crate::plugin::admit(&root, plugin_id, grants_dir) {
        Ok(access) => Ok(access),
        Err(crate::plugin::AdmitError::Disabled) => Err(plugin_denied(
            PluginDenyReason::PluginDisabled,
            command,
            Vec::new(),
        )),
        Err(crate::plugin::AdmitError::NotAdmitted(reason)) => {
            tracing::warn!(plugin = plugin_id, %reason, "插件未通过准入");
            Err(plugin_denied(
                PluginDenyReason::NotAdmitted,
                command,
                Vec::new(),
            ))
        }
        Err(crate::plugin::AdmitError::GrantsUnavailable) => Err(CoreError::Unavailable),
    }
}

/// 只做「准入 + 授权」检查、不执行命令（M6-8D）：长任务插件调用在锁外分派前先过这道闸。
/// 顺序与 [`execute_for_plugin_id`] 相同：准入 → 启用 → 公共 → 可达性 → 能力。
pub fn authorize_plugin_command(
    session: &Session,
    plugin_id: &str,
    grants_dir: Option<&std::path::Path>,
    command_id: &str,
) -> Result<(), CoreError> {
    let Some(desc) = registry().iter().find(|d| d.id == command_id) else {
        return Err(CoreError::InvalidCommand);
    };
    let access = plugin_access(session, plugin_id, grants_dir, command_id)?;
    authorize_plugin(session, &access, desc)
}

fn execute_inner(
    session: &mut Session,
    plugin: Option<&PluginAccess>,
    id: &str,
    params: Value,
    context: &Value,
) -> Result<Value, CoreError> {
    let Some(desc) = registry().iter().find(|d| d.id == id) else {
        return Err(CoreError::InvalidCommand);
    };
    if let Some(access) = plugin {
        authorize_plugin(session, access, desc)?;
    }
    if !when_satisfied(desc.when, session.has_vault(), session.has_index(), context) {
        return Err(CoreError::Unavailable);
    }
    // M6-8D：长任务对插件开放，但必须走锁外分派（IPC 的 `dispatch_plugin_long`：
    // 授权 → 取 parts → 释放 session 锁 → 超时 / 取消令牌）。本入口是锁内同步执行，
    // 插件调它等于把长任务占在 session 锁上——到达这里说明调用路径错了，显式拒绝。
    if plugin.is_some() && desc.long_running {
        return Err(CoreError::Internal(format!(
            "long_running 命令 `{id}` 对插件的调用须走锁外分派"
        )));
    }
    match id {
        // M6-8B 宿主管理面（内部命令；插件不可调用）。
        "app.pluginList" => {
            let root = session.vault()?.root_string();
            let dir = crate::plugin::grants::app_data_dir();
            let entries = crate::plugin::list_plugins(std::path::Path::new(&root), dir);
            serde_json::to_value(entries).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "app.pluginSetEnabled" => {
            let plugin_id = str_param(&params, "pluginId")?;
            if !is_valid_command_id(plugin_id) {
                return Err(CoreError::InvalidParams);
            }
            let enabled = params
                .get("enabled")
                .and_then(|v| v.as_bool())
                .ok_or(CoreError::InvalidParams)?;
            // 只读 vault（dialect 无法解析 / 高于支持版）下全部 vault 写命令 `READ_ONLY`；
            // `plugins.enabled` 的写回例外只是「注册表只读」的例外，不是只读闸门的例外。
            session.ensure_writable()?;
            let root = session.vault()?.root_string();
            // 只能启停 vault 内真实存在的插件：否则会写入永不生效的幽灵启用项。
            if !crate::plugin::manifest::discover(std::path::Path::new(&root))
                .iter()
                .any(|id| id == plugin_id)
            {
                return Err(CoreError::NotFound);
            }
            let path = std::path::Path::new(&root).join("iris.yaml");
            let current = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(CoreError::Io(e)),
            };
            // 条件写：文件存在则必须等于刚读到的那一版；不存在则必须仍不存在。
            let expected = if path.exists() {
                Some(blake3::hash(current.as_bytes()).to_hex().to_string())
            } else {
                None
            };
            let next = crate::properties::set_plugin_enabled(&current, plugin_id, enabled);
            crate::write::write_registry_file(&root, &next, expected.as_deref(), &Actor::User)?;
            Ok(serde_json::json!({ "pluginId": plugin_id, "enabled": enabled }))
        }
        "app.pluginGrant" | "app.pluginRevoke" => {
            let plugin_id = str_param(&params, "pluginId")?;
            let wire = str_param(&params, "capability")?;
            let capability = crate::plugin::manifest::parse_capability(wire)
                .map_err(|_| CoreError::InvalidParams)?;
            let root = session.vault()?.root_string();
            let root_path = std::path::Path::new(&root);
            if !crate::plugin::manifest::discover(root_path)
                .iter()
                .any(|id| id == plugin_id)
            {
                return Err(CoreError::NotFound);
            }
            if id == "app.pluginGrant" {
                // 授权只给「已通过准入」且「manifest 声明了该能力」的插件：effective 本就是
                // manifest ∩ grant ∩ enabled，其余授权永远不会生效，只会留下误导性记录。
                // 撤销不设前提——撤权永远应当成功。
                let admission = crate::plugin::manifest::admit_all(root_path);
                let declared = admission
                    .admitted
                    .iter()
                    .find(|m| m.id == plugin_id)
                    .map(|m| m.permissions.contains(&capability));
                if declared != Some(true) {
                    return Err(CoreError::InvalidParams);
                }
            }
            let Some(dir) = crate::plugin::grants::app_data_dir() else {
                return Err(CoreError::Unavailable);
            };
            let store = crate::plugin::grants::GrantStore::new(dir);
            let granting = id == "app.pluginGrant";
            if granting {
                store.grant(root_path, plugin_id, capability)?;
            } else {
                store.revoke(root_path, plugin_id, capability)?;
            }
            Ok(serde_json::json!({
                "pluginId": plugin_id,
                "capability": wire,
                "granted": granting,
            }))
        }
        "app.about" => {
            let _ = &params;
            // 构建信息只描述构建形态，不含机器/用户信息；M2 设置「关于」消费。
            let build = option_env!("IRIS_BUILD_ID").unwrap_or(if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            });
            Ok(serde_json::json!({
                "name": "Iris",
                "version": env!("CARGO_PKG_VERSION"),
                "build": build,
                "platform": format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            }))
        }
        // 内核无 UI：返回宿主意图，由外壳打开设置浮层；偏好读写失败在面板内提示。
        "app.openSettings" => Ok(serde_json::json!({ "action": "openSettings" })),
        "app.openVault" => {
            let path = params
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or(CoreError::InvalidParams)?;
            let info = session.open_vault(path)?;
            serde_json::to_value(&info).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "doc.save" => {
            // expectedHash 必填（commands.md）
            let path = str_param(&params, "path")?;
            let content = params
                .get("content")
                .and_then(|v| v.as_str())
                .ok_or(CoreError::InvalidParams)?;
            let expected = str_param(&params, "expectedHash")?;
            let actor = write_actor(plugin, Actor::Editor);
            let result = session.save_doc(path, content, expected, &actor)?;
            Ok(serde_json::json!({ "hash": result.hash, "mtime_ms": result.mtime_ms }))
        }
        "doc.saveAsset" => {
            // v0.15.0（阶段 3，commands.md）：剪贴板图片经写入闸门落盘到目标文档同级
            // assets/。doc 必须是已存在的 .md；ext 白名单严格小写；data 是不带 data:
            // 前缀的 base64，解码失败 / 空数据 → INVALID_PARAMS。
            let doc = str_param(&params, "doc")?;
            let ext = str_param(&params, "ext")?;
            let data = str_param(&params, "data")?;
            validate_md_path(doc)?;
            if !crate::write::is_valid_asset_ext(ext) || data.is_empty() {
                return Err(CoreError::InvalidParams);
            }
            let bytes = {
                use base64::Engine as _;
                base64::engine::general_purpose::STANDARD
                    .decode(data)
                    .map_err(|_| CoreError::InvalidParams)?
            };
            if bytes.is_empty() {
                return Err(CoreError::InvalidParams);
            }
            let actor = write_actor(plugin, Actor::User);
            let path = session.save_asset(doc, ext, &bytes, &actor)?;
            Ok(serde_json::json!({ "path": path }))
        }
        "doc.create" => {
            let folder = str_param(&params, "folder")?;
            let name = str_param(&params, "name")?;
            let content = optional_str(&params, "content")?.unwrap_or("");
            let actor = write_actor(plugin, Actor::User);
            let (rel_path, result) =
                session.create_doc_with_actor(folder, name, content, &actor)?;
            Ok(serde_json::json!({
                "rel_path": rel_path,
                "hash": result.hash,
                "mtime_ms": result.mtime_ms,
            }))
        }
        "doc.rename" => {
            let path = str_param(&params, "path")?;
            validate_md_path(path)?;
            let new_name = str_param(&params, "newName")?;
            let result = session.rename_doc(path, new_name)?;
            serde_json::to_value(result).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "doc.move" => {
            let path = str_param(&params, "path")?;
            validate_md_path(path)?;
            let new_folder = str_param(&params, "newFolder")?;
            let result = session.move_doc(path, new_folder)?;
            serde_json::to_value(result).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "doc.delete" => {
            let path = str_param(&params, "path")?;
            validate_md_path(path)?;
            // expectedHash 必填（commands.md / spec I9）：删除不可恢复，必须声明看到的那一版。
            let expected = str_param(&params, "expectedHash")?;
            let actor = write_actor(plugin, Actor::User);
            session.delete_doc(path, expected, &actor)?;
            Ok(Value::Null)
        }
        "editor.focusMode" => {
            // 宿主布局意图：内核无 UI，返回 action 由外壳切换侧栏/右栏/状态栏可见性。
            Ok(serde_json::json!({ "action": "toggleFocusMode" }))
        }
        "links.rewrite" => {
            let old_path = str_param(&params, "oldPath")?;
            let new_path = str_param(&params, "newPath")?;
            validate_md_path(old_path)?;
            validate_md_path(new_path)?;
            let result = session.rewrite_links(old_path, new_path)?;
            serde_json::to_value(result).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "folder.create" => {
            let folder = optional_str(&params, "folder")?.unwrap_or("");
            let name = str_param(&params, "name")?;
            let rel_path = session.create_folder(folder, name)?;
            Ok(serde_json::json!({ "rel_path": rel_path }))
        }
        "doc.openQuickly" => {
            let query = optional_str(&params, "query")?;
            Ok(serde_json::json!({ "action": "quickOpen", "query": query }))
        }
        "search.fullText" => {
            let query = str_param(&params, "query")?;
            let limit = optional_limit(&params)?;
            serde_json::to_value(session.search(query, limit)?)
                .map_err(|e| CoreError::Internal(e.to_string()))
        }
        // 内核无 UI：返回宿主意图，由外壳切换装饰；不触碰文档与保存。
        "editor.toggleSource" => Ok(serde_json::json!({ "action": "toggleSource" })),
        // v0.15.0：只返回宿主意图，选区判定与事务由外壳驱动当前编辑器完成。
        // 参数 schema 为空：null 或空对象视为无参；其余形态一律 INVALID_PARAMS。
        "editor.normalizeParagraphs" => match &params {
            Value::Null => Ok(serde_json::json!({ "action": "normalizeParagraphs" })),
            Value::Object(map) if map.is_empty() => {
                Ok(serde_json::json!({ "action": "normalizeParagraphs" }))
            }
            _ => Err(CoreError::InvalidParams),
        },
        "panel.toggleBacklinks" => Ok(serde_json::json!({ "action": "toggleBacklinks" })),
        // M3 S5 表格组件：意图对象，表块重写由前端组件执行（commands.md M3 登记）。
        "table.mergeCells" => Ok(serde_json::json!({ "action": "table.mergeCells" })),
        "table.splitCell" => Ok(serde_json::json!({ "action": "table.splitCell" })),
        "table.insertRowAbove" => Ok(serde_json::json!({ "action": "table.insertRowAbove" })),
        "table.insertRowBelow" => Ok(serde_json::json!({ "action": "table.insertRowBelow" })),
        "table.deleteRow" => Ok(serde_json::json!({ "action": "table.deleteRow" })),
        "table.insertColLeft" => Ok(serde_json::json!({ "action": "table.insertColLeft" })),
        "table.insertColRight" => Ok(serde_json::json!({ "action": "table.insertColRight" })),
        "table.deleteCol" => Ok(serde_json::json!({ "action": "table.deleteCol" })),
        "link.insert" => {
            let source = str_param(&params, "sourceDoc")?;
            let target = str_param(&params, "targetDoc")?;
            validate_md_path(source)?;
            validate_md_path(target)?;
            let target_block = optional_str(&params, "targetBlock")?;
            let text = optional_str(&params, "text")?;

            if let Some(block_ref) = target_block {
                // 兼容 `#^id`、`^id` 与纯 id；`#h/¶o` 才是块地址。
                let is_block_address = block_ref.starts_with('#') && !block_ref.starts_with("#^");
                if is_block_address {
                    // 块地址：首次引用经 block.freeze 写入 ID（唯一跨块写路径）。
                    let result = session.freeze_block(target, block_ref)?;
                    let snapshot = text
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| result.snapshot.clone());
                    let markdown = format_block_link(source, target, &result.block_id, &snapshot);
                    return Ok(serde_json::json!({
                        "markdown": markdown,
                        "kind": "block",
                        "target_doc": target,
                        "target_block": result.block_id,
                        "snapshot": snapshot,
                        "status": "ok",
                        "frozen": true,
                        "hash": result.hash,
                        "mtime_ms": result.mtime_ms,
                    }));
                }
                let id = block_ref
                    .strip_prefix("#^")
                    .or_else(|| block_ref.strip_prefix('^'))
                    .unwrap_or(block_ref);
                if !is_valid_block_id(id) {
                    return Err(CoreError::InvalidParams);
                }
                match session.block_get_by_id(id) {
                    Ok(record) => {
                        if normalize_nfc(&record.doc) != normalize_nfc(target) {
                            return Err(CoreError::InvalidParams);
                        }
                        let snapshot = text
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| block_snapshot(&record.text));
                        let markdown = format_block_link(source, &record.doc, id, &snapshot);
                        return Ok(serde_json::json!({
                            "markdown": markdown,
                            "kind": "block",
                            "target_doc": record.doc,
                            "target_block": id,
                            "snapshot": snapshot,
                            "status": "ok",
                            "frozen": false,
                        }));
                    }
                    Err(CoreError::NotFound) => {
                        let Some(text) = text else {
                            return Err(CoreError::InvalidParams);
                        };
                        let markdown = format_block_link(source, target, id, text);
                        return Ok(serde_json::json!({
                            "markdown": markdown,
                            "kind": "block",
                            "target_doc": target,
                            "target_block": id,
                            "snapshot": text,
                            "status": "dangling",
                            "frozen": false,
                        }));
                    }
                    Err(e) => return Err(e),
                }
            }

            let resolved = session.doc_path_unique(target)?;
            let exists = resolved.is_some();
            let title = doc_title(session, resolved.as_deref().unwrap_or(target))?;
            let snapshot = text.map(|s| s.to_string()).unwrap_or(title);
            let markdown = format_doc_link(source, target, &snapshot);
            Ok(serde_json::json!({
                "markdown": markdown,
                "kind": "doc",
                "target_doc": target,
                "target_block": null,
                "snapshot": snapshot,
                "status": if exists { "ok" } else { "dangling" },
                "frozen": false,
            }))
        }
        "block.copyLink" => {
            let doc = str_param(&params, "doc")?;
            let source = optional_str(&params, "sourceDoc")?.unwrap_or(doc);
            validate_md_path(doc)?;
            validate_md_path(source)?;
            let id_param = str_param(&params, "blockId")?;
            let id = id_param.strip_prefix('^').unwrap_or(id_param);
            if !is_valid_block_id(id) {
                return Err(CoreError::InvalidParams);
            }
            let record = session.block_get_by_id(id)?;
            if normalize_nfc(&record.doc) != normalize_nfc(doc) {
                return Err(CoreError::InvalidParams);
            }
            let snapshot = block_snapshot(&record.text);
            let markdown = format_block_link(source, &record.doc, id, &snapshot);
            Ok(serde_json::json!({
                "markdown": markdown,
                "block_id": id,
                "snapshot": snapshot,
                "target_doc": record.doc,
                "status": "ok",
            }))
        }
        "block.freeze" => {
            let doc = str_param(&params, "doc")?;
            validate_md_path(doc)?;
            let address = str_param(&params, "address")?;
            let result = session.freeze_block(doc, address)?;
            serde_json::to_value(&result).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "property.set" => {
            let doc = str_param(&params, "doc")?;
            validate_md_path(doc)?;
            let key = str_param(&params, "key")?;
            let value_raw = params.get("value").ok_or(CoreError::InvalidParams)?;
            let value = crate::properties::property_value_from_json(value_raw)?;
            let expected = str_param(&params, "expectedHash")?;
            let result = session.set_property(doc, key, &value, expected)?;
            Ok(serde_json::json!({
                "hash": result.hash,
                "key": key,
                "value": result.value.json(),
            }))
        }
        "view.state" => {
            let view_path = str_param(&params, "viewPath")?;
            validate_md_path(view_path)?;
            // 列宽：数值一律钳制 60–800，不报错（commands.md / spec §2.6）；
            // 只有「非数值」才 INVALID_PARAMS。此前按 u32 反序列化，小数 / 负数
            // 都会报错，与「宽度越界钳制不报错」矛盾（v0.4.1）。
            let columns = match params.get("columns") {
                None | Some(Value::Null) => None,
                Some(value) => {
                    let obj = value.as_object().ok_or(CoreError::InvalidParams)?;
                    let mut out: std::collections::BTreeMap<String, u32> =
                        std::collections::BTreeMap::new();
                    for (field, width) in obj {
                        let n = width.as_f64().ok_or(CoreError::InvalidParams)?;
                        if !n.is_finite() {
                            return Err(CoreError::InvalidParams);
                        }
                        // 钳制在 view_state::clamp_width 里做；这里只做类型与有限性校验，
                        // 负数/小数/越界都交给钳制（负数先取绝对值再钳制，避免 u32 溢出）。
                        let clamped = if n < 0.0 { n.abs() } else { n };
                        out.insert(
                            field.clone(),
                            clamped.round().clamp(0.0, u32::MAX as f64) as u32,
                        );
                    }
                    Some(out)
                }
            };
            let sort = match params.get("sort") {
                None | Some(Value::Null) => None,
                Some(value) => Some(
                    serde_json::from_value::<crate::view_state::ViewSort>(value.clone())
                        .map_err(|_| CoreError::InvalidParams)?,
                ),
            };
            let clear_sort = match params.get("clearSort") {
                None | Some(Value::Null) => false,
                Some(value) => value.as_bool().ok_or(CoreError::InvalidParams)?,
            };
            let collapse = match params.get("collapse") {
                None | Some(Value::Null) => None,
                Some(value) => Some(
                    serde_json::from_value::<crate::view_state::ViewCollapse>(value.clone())
                        .map_err(|_| CoreError::InvalidParams)?,
                ),
            };
            let store = session.view_state_update(
                view_path,
                crate::view_state::ViewStatePatch {
                    columns,
                    sort,
                    clear_sort,
                    collapse,
                },
            )?;
            serde_json::to_value(store).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "view.create" => {
            let folder = str_param(&params, "folder")?;
            let name = str_param(&params, "name")?;
            let row_type = optional_str(&params, "row_type")?;
            let actor = write_actor(plugin, Actor::User);
            let (rel_path, result) =
                session.view_create_with_actor(folder, name, row_type, &actor)?;
            Ok(serde_json::json!({
                "rel_path": rel_path,
                "hash": result.hash,
            }))
        }
        "view.addRow" => {
            let view_path = str_param(&params, "viewPath")?;
            validate_md_path(view_path)?;
            let actor = write_actor(plugin, Actor::User);
            let (rel_path, result, visible) = session.view_add_row_with_actor(view_path, &actor)?;
            Ok(serde_json::json!({
                "rel_path": rel_path,
                "hash": result.hash,
                "visible": visible,
            }))
        }
        "index.rebuild" => {
            let status = session.rebuild_index()?;
            serde_json::to_value(&status).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "index.verify" => {
            let status = session.verify_index()?;
            serde_json::to_value(&status).map_err(|e| CoreError::Internal(e.to_string()))
        }
        "doc.reload" => {
            let path = str_param(&params, "path")?;
            validate_md_path(path)?;
            let doc = session.vault()?.read_doc(path)?;
            serde_json::to_value(&doc).map_err(|e| CoreError::Internal(e.to_string()))
        }
        // M3 S2 导出（commands.md M3 冻结）：assets 为 mermaid SVG 资源（可选）。
        "export.docx" | "export.pdf" | "export.typst" => {
            // v0.12.11 / B4：参数解析抽成 `export_args`，IPC 长任务路径（锁外执行）
            // 与 commands::execute 共用同一校验，避免两套口径。
            let args = export_args(&params)?;
            let format = id.rsplit('.').next().unwrap_or_default();
            let (path, format) =
                session.export_doc(&args.doc, &args.dest, format, args.assets, args.numbering)?;
            Ok(serde_json::json!({ "path": path, "format": format }))
        }
        _ => Err(CoreError::NotImplemented),
    }
}

/// 可选布尔参数：缺省 `None`；存在但非布尔 → `INVALID_PARAMS`（不静默视为缺省）。
fn bool_param(params: &Value, key: &str) -> Result<Option<bool>, CoreError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(CoreError::InvalidParams),
    }
}

fn str_param<'a>(params: &'a Value, key: &str) -> Result<&'a str, CoreError> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .ok_or(CoreError::InvalidParams)
}

fn optional_str<'a>(params: &'a Value, key: &str) -> Result<Option<&'a str>, CoreError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_str().map(Some).ok_or(CoreError::InvalidParams),
    }
}

/// `export.*` 的参数（v0.12.11 / B4：commands::execute 与 IPC 锁外长任务路径共用）。
pub struct ExportArgs {
    pub doc: String,
    pub dest: String,
    pub assets: Vec<crate::export::ExportAsset>,
    pub numbering: bool,
}

/// 解析并校验导出参数：doc/dest 必填、doc 必须是合法 md 路径、assets 可缺省、
/// numbering 可选布尔（类型错 → INVALID_PARAMS，不静默视为缺省）。
pub fn export_args(params: &Value) -> Result<ExportArgs, CoreError> {
    let doc = str_param(params, "doc")?.to_string();
    validate_md_path(&doc)?;
    let dest = str_param(params, "dest")?.to_string();
    let assets = parse_export_assets(params)?;
    let numbering = bool_param(params, "numbering")?.unwrap_or(false);
    Ok(ExportArgs {
        doc,
        dest,
        assets,
        numbering,
    })
}

/// `assets?: [{key, svg}]`（commands.md M3 冻结）：缺省空；类型错 `INVALID_PARAMS`。
fn parse_export_assets(params: &Value) -> Result<Vec<crate::export::ExportAsset>, CoreError> {
    match params.get("assets") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            let mut out = Vec::new();
            for item in items {
                let key = item
                    .get("key")
                    .and_then(|v| v.as_str())
                    .ok_or(CoreError::InvalidParams)?;
                let svg = item
                    .get("svg")
                    .and_then(|v| v.as_str())
                    .ok_or(CoreError::InvalidParams)?;
                out.push(crate::export::ExportAsset {
                    key: key.to_string(),
                    svg: svg.to_string(),
                });
            }
            Ok(out)
        }
        Some(_) => Err(CoreError::InvalidParams),
    }
}

fn optional_limit(params: &Value) -> Result<usize, CoreError> {
    match params.get("limit") {
        None | Some(Value::Null) => Ok(50),
        Some(value) => value
            .as_u64()
            .map(|n| n as usize)
            .ok_or(CoreError::InvalidParams),
    }
}

fn validate_md_path(path: &str) -> Result<(), CoreError> {
    if !is_md(path) {
        return Err(CoreError::InvalidParams);
    }
    validate_link_rel(path)
}

fn doc_title(session: &Session, target: &str) -> Result<String, CoreError> {
    if let Some(meta) = session
        .doc_list()?
        .into_iter()
        .find(|d| normalize_nfc(&d.rel_path) == normalize_nfc(target))
    {
        return Ok(meta.title);
    }
    let name = target.rsplit('/').next().unwrap_or(target);
    Ok(crate::path::normalize_nfc(
        name.strip_suffix(".md").unwrap_or(name),
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        CommandDescriptor, PluginExposure, WhenPredicate, execute, execute_for_plugin,
        execute_for_plugin_id, is_valid_command_id, plugin_exposure, registry, when_satisfied,
        write_actor,
    };
    use crate::error::CoreError;
    use crate::model::{Actor, Capability, CommandVisibility, PluginAccess, PluginDenyReason};
    use crate::session::Session;
    use serde_json::Value;
    use ts_rs::TS;

    fn temp_root(label: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "iris-plugin-seam-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn plugin(capabilities: impl IntoIterator<Item = Capability>) -> PluginAccess {
        PluginAccess::from_admitted("com.example.plugin", capabilities)
    }

    fn write_enabled_plugins(root: &std::path::Path, ids: &str) {
        std::fs::write(
            root.join("iris.yaml"),
            format!("plugins:\n  enabled: [{ids}]\n"),
        )
        .unwrap();
    }

    #[test]
    fn registry_ids_are_unique() {
        let registry = registry();
        let ids: Vec<&str> = registry.iter().map(|d| d.id.as_str()).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len(), "命令 ID 重复");
    }

    #[test]
    fn registry_ids_match_format_rule() {
        for d in registry() {
            assert!(is_valid_command_id(&d.id), "命令 ID 不符合规则：{}", d.id);
        }
    }

    #[test]
    fn registry_metadata_is_valid() {
        for d in registry() {
            assert!(!d.title.is_empty(), "{} 缺 title", d.id);
            assert!(!d.description.is_empty(), "{} 缺 description", d.id);
            assert!(!d.milestone.is_empty(), "{} 缺 milestone", d.id);
            // 可见性必为两种之一，并能以约定的小写形式序列化
            let s = serde_json::to_string(&d.visibility).unwrap();
            assert!(
                s == "\"public\"" || s == "\"internal\"",
                "{} 可见性非法",
                d.id
            );
            // M6-7：只有走异步取消入口、在提交前有真实检查点的长任务能声明可取消——
            // 导出在提交点前检查；index.rebuild / index.verify 在影子库上执行；
            // app.openVault 的候选在提交点前可整体丢弃。
            assert!(
                !d.cancelable
                    || (d.long_running
                        && matches!(
                            d.id.as_str(),
                            "export.docx"
                                | "export.pdf"
                                | "export.typst"
                                | "index.rebuild"
                                | "index.verify"
                                | "app.openVault"
                        )),
                "{} 声明了 cancelable，但没有可取消的长任务路径",
                d.id
            );
        }
    }

    #[test]
    fn command_id_rule_rejects_bad_forms() {
        assert!(is_valid_command_id("app.about"));
        assert!(is_valid_command_id("app.openVault"));
        assert!(is_valid_command_id("com.acme.doThing"));
        assert!(!is_valid_command_id(""));
        assert!(!is_valid_command_id("app"));
        assert!(!is_valid_command_id(".about"));
        assert!(!is_valid_command_id("app."));
        assert!(!is_valid_command_id("App.about"));
        assert!(!is_valid_command_id("app.About"));
        assert!(!is_valid_command_id("app.open_vault"));
        assert!(!is_valid_command_id("app.open.vault2x!"));
    }

    #[test]
    fn execute_unknown_command_fails() {
        let mut session = Session::new();
        let err = execute(
            &mut session,
            "app.nope",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidCommand));
        assert_eq!(err.code(), "INVALID_COMMAND");
    }

    #[test]
    fn execute_app_about_returns_version() {
        let mut session = Session::new();
        let value = execute(
            &mut session,
            "app.about",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["name"], "Iris");
        assert!(value["version"].is_string());
    }

    #[test]
    fn folder_create_command_creates_empty_folder() {
        let root = std::env::temp_dir().join(format!(
            "iris-folder-create-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let value = execute(
            &mut session,
            "folder.create",
            serde_json::json!({ "folder": "", "name": "资料" }),
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["rel_path"], "资料");
        assert!(root.join("资料").is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn link_insert_escapes_hash_in_filename() {
        let (root, mut session) = linked_session(&[("a.md", "# A\n"), ("C#.md", "# C\n")]);
        let value = run_link(
            &mut session,
            "link.insert",
            serde_json::json!({ "sourceDoc": "a.md", "targetDoc": "C#.md" }),
        );
        assert_eq!(value["markdown"], "[C#](C%23.md)");
        assert_eq!(value["status"], "ok");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn search_command_returns_hits_and_validates_limit() {
        let (root, mut session) = linked_session(&[
            ("a.md", "# A\n\n中文段落包含注意力机制。\n"),
            ("b.md", "# B\n\n其他内容。\n"),
        ]);
        let value = execute(
            &mut session,
            "search.fullText",
            serde_json::json!({ "query": "注意力机制" }),
            &serde_json::json!({ "hasVault": true, "hasDoc": true }),
        )
        .unwrap();
        let rows = value.as_array().unwrap();
        assert!(!rows.is_empty(), "{value}");
        assert_eq!(rows[0]["path"], "a.md");
        assert_eq!(rows[0]["short_query"], false);
        assert!(rows[0]["address"].is_string());

        let empty = execute(
            &mut session,
            "search.fullText",
            serde_json::json!({ "query": "" }),
            &serde_json::json!({ "hasVault": true, "hasDoc": true }),
        )
        .unwrap();
        assert_eq!(empty, serde_json::json!([]));

        let err = execute(
            &mut session,
            "search.fullText",
            serde_json::json!({ "query": "x", "limit": "bad" }),
            &serde_json::json!({ "hasVault": true, "hasDoc": true }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn table_commands_return_host_intents() {
        let (root, mut session) = linked_session(&[("a.md", "# A\n")]);
        let ctx = serde_json::json!({ "hasVault": true, "hasDoc": true });
        for id in [
            "table.mergeCells",
            "table.splitCell",
            "table.insertRowAbove",
            "table.insertRowBelow",
            "table.deleteRow",
            "table.insertColLeft",
            "table.insertColRight",
            "table.deleteCol",
        ] {
            let value = execute(&mut session, id, serde_json::Value::Null, &ctx).unwrap();
            assert_eq!(value, serde_json::json!({ "action": id }), "{id}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn optional_params_wrong_type_are_invalid() {
        let (root, mut session) = linked_session(&[("a.md", "# A\n"), ("b.md", "# B\n")]);

        let err = execute(
            &mut session,
            "folder.create",
            serde_json::json!({ "folder": 3, "name": "x" }),
            &serde_json::json!({ "hasVault": true }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        let err = execute(
            &mut session,
            "link.insert",
            serde_json::json!({ "sourceDoc": "a.md", "targetDoc": "b.md", "targetBlock": 3 }),
            &serde_json::json!({ "hasVault": true, "hasDoc": true }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn open_quickly_is_host_intent_and_settings_command_is_registered() {
        // M2 S1：app.openSettings 已登记并可执行，无 vault 亦可打开。
        let desc = registry()
            .iter()
            .find(|d| d.id == "app.openSettings")
            .expect("app.openSettings 已登记");
        assert_eq!(desc.milestone, "M2");
        assert_eq!(desc.visibility, CommandVisibility::Internal);
        assert!(desc.when.is_none(), "应用级命令不依赖 vault");
        assert!(desc.params.is_empty());

        let mut session = Session::new();
        let value = execute(
            &mut session,
            "app.openSettings",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["action"], "openSettings");

        let about = execute(
            &mut session,
            "app.about",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap();
        assert!(about["version"].as_str().is_some_and(|v| !v.is_empty()));
        assert!(about["build"].as_str().is_some_and(|v| !v.is_empty()));
        assert!(about["platform"].as_str().is_some_and(|v| !v.is_empty()));

        let err = execute(
            &mut session,
            "doc.openQuickly",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");

        let root = std::env::temp_dir().join(format!(
            "iris-quick-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "doc.openQuickly",
            serde_json::json!({ "query": "文献" }),
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["action"], "quickOpen");
        assert_eq!(value["query"], "文献");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn open_settings_is_side_effect_free() {
        let root = std::env::temp_dir().join(format!(
            "iris-settings-no-write-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.md"), "---\ntype: note\n---\n正文。\n").unwrap();
        let before = std::fs::read(root.join("a.md")).unwrap();
        let mut session = Session::new();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "app.openSettings",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["action"], "openSettings");
        assert_eq!(std::fs::read(root.join("a.md")).unwrap(), before);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// v0.4.1：列宽对数值一律钳制，不报错；非数值才 INVALID_PARAMS
    /// （commands.md / spec §2.6；此前按 u32 反序列化，小数与负数都会报错）。
    #[test]
    fn view_state_columns_clamp_numeric_and_reject_non_numeric() {
        let root = std::env::temp_dir().join(format!(
            "iris-view-state-clamp-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("文献库.md"),
            "---\ntype: view\nname: 文献库\nlayout: table\n---\n```iris\n```\n",
        )
        .unwrap();
        let mut session = Session::new();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();

        // 小数 / 负数 / 越界 → 钳制，不报错
        let value = execute(
            &mut session,
            "view.state",
            serde_json::json!({
                "viewPath": "文献库.md",
                "columns": { "title": 123.6, "rating": -20, "year": 9000 },
            }),
            &Value::Null,
        )
        .unwrap();
        let cols = &value["views"]["文献库.md"]["columns"];
        assert_eq!(cols["title"], 124, "小数四舍五入后钳制：{cols}");
        assert_eq!(cols["rating"], 60, "负数取绝对值后钳到下界：{cols}");
        assert_eq!(cols["year"], 800, "越界钳到上界：{cols}");

        // 非数值 → INVALID_PARAMS
        let err = execute(
            &mut session,
            "view.state",
            serde_json::json!({
                "viewPath": "文献库.md",
                "columns": { "title": "宽" },
            }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS", "{err}");

        // 非法列名仍必须报错（不静默丢弃）
        let err = execute(
            &mut session,
            "view.state",
            serde_json::json!({
                "viewPath": "文献库.md",
                "columns": { "bad field": 100 },
            }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS", "{err}");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn view_state_command_roundtrip_merge_and_validation() {
        let root = std::env::temp_dir().join(format!(
            "iris-view-state-cmd-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("文献库.md"),
            "---\ntype: view\nname: 文献库\nlayout: table\n---\n```iris\nwhere: type = \"note\"\n```\n说明。\n",
        )
        .unwrap();
        std::fs::write(
            root.join("a.md"),
            "---\ntype: note\ntitle: A\n---\n正文。\n",
        )
        .unwrap();
        let before = std::fs::read(root.join("a.md")).unwrap();

        let mut session = Session::new();
        // 无 vault：when=HasVault 拒绝。
        let err = execute(
            &mut session,
            "view.state",
            serde_json::json!({ "viewPath": "文献库.md" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");

        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "view.state",
            serde_json::json!({
                "viewPath": "文献库.md",
                "columns": { "title": 220, "rating": 9999 },
                "sort": { "field": "rating", "dir": "desc" },
                "clearSort": false
            }),
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["views"]["文献库.md"]["columns"]["title"], 220);
        assert_eq!(value["views"]["文献库.md"]["columns"]["rating"], 800);
        assert_eq!(
            value["views"]["文献库.md"]["sort"],
            serde_json::json!({ "field": "rating", "dir": "desc" })
        );
        let stored: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".iris/view_state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(stored, value, "返回值与落盘一致");

        // 只改列宽：排序保留；随后 clearSort 清除排序但保留列宽。
        execute(
            &mut session,
            "view.state",
            serde_json::json!({
                "viewPath": "文献库.md",
                "columns": { "title": 180 }
            }),
            &Value::Null,
        )
        .unwrap();
        let after_width = session.view_state_get().unwrap();
        assert_eq!(after_width.views["文献库.md"].columns["title"], 180);
        assert!(after_width.views["文献库.md"].sort.is_some());
        execute(
            &mut session,
            "view.state",
            serde_json::json!({ "viewPath": "文献库.md", "clearSort": true }),
            &Value::Null,
        )
        .unwrap();
        let cleared = session.view_state_get().unwrap();
        assert!(cleared.views["文献库.md"].sort.is_none());
        assert_eq!(cleared.views["文献库.md"].columns["title"], 180);
        assert_eq!(
            std::fs::read(root.join("a.md")).unwrap(),
            before,
            "vault 零写入"
        );

        let err = execute(
            &mut session,
            "view.state",
            serde_json::json!({ "viewPath": "文献库.md", "columns": "bad" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        let err = execute(
            &mut session,
            "view.state",
            serde_json::json!({ "viewPath": "../文献库.md", "clearSort": true }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PATH");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn view_create_and_add_row_commands() {
        let root = std::env::temp_dir().join(format!(
            "iris-view-create-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("library")).unwrap();
        std::fs::write(root.join("iris.yaml"), "dialect: 1\ntypes:\n  note:\n    properties:\n      title: text\nplugins:\n  enabled: []\n").unwrap();

        let mut session = Session::new();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();

        // view.create（无 row_type）：最小 frontmatter + 带 columns 的最小 iris 块
        let value = execute(
            &mut session,
            "view.create",
            serde_json::json!({ "folder": "library", "name": "文献库" }),
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["rel_path"], "library/文献库.md");
        assert!(value["hash"].as_str().unwrap().len() == 64);
        let text = std::fs::read_to_string(root.join("library/文献库.md")).unwrap();
        assert!(text.contains("type: view"));
        assert!(text.contains("name: 文献库"));
        assert!(text.contains("layout: table"));
        assert!(text.contains("folder: library"));
        assert!(
            text.contains("columns: [title]"),
            "模板须给最小 columns：{text}"
        );
        assert!(
            !text.contains("row_type"),
            "未传 row_type 时不写该键：{text}"
        );
        // v0.15.2 步骤 05：模板给可读示例查询 + 改查询引导，磁盘形态不变（唯一 iris 块）。
        assert_eq!(
            text.matches("```iris").count(),
            1,
            "必须恰好一个 iris 块：{text}"
        );
        let (spec, errors, _warnings) = crate::view::parse_view_note(&text);
        assert!(errors.is_empty(), "模板必须可解析：{errors:?}\n{text}");
        assert_eq!(
            spec.query.limit,
            Some(20),
            "示例查询须带 limit（不得新建即全库扫描）：{text}"
        );
        assert_eq!(
            spec.query.sort,
            vec![("created".to_string(), true), ("title".to_string(), false)],
            "示例查询须按 created desc、title asc（与 commands.md 一致）：{text}"
        );
        assert!(
            text.contains("编辑源码"),
            "块后须给「改查询」的引导：{text}"
        );
        // 引导在 iris 块之后 → 内核把它当视图说明（explanation）。
        let model = session.view_note_model("library/文献库.md").unwrap();
        assert!(
            model.explanation.contains("编辑源码"),
            "引导应成为视图说明：{:?}",
            model.explanation
        );

        // 重名 → DOC_EXISTS
        let err = execute(
            &mut session,
            "view.create",
            serde_json::json!({ "folder": "library", "name": "文献库" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "DOC_EXISTS");

        // 空 folder/name → INVALID_PARAMS
        let err = execute(
            &mut session,
            "view.create",
            serde_json::json!({ "folder": "", "name": "x" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        // row_type 未在注册表声明 → INVALID_PARAMS（不得建出不可编辑的行）
        let err = execute(
            &mut session,
            "view.create",
            serde_json::json!({ "folder": "library", "name": "未知类型视图", "row_type": "不存在" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        // 未声明行类型且 where 无 type 等值 → view.addRow 显式失败（ADR-0015）
        let err = execute(
            &mut session,
            "view.addRow",
            serde_json::json!({ "viewPath": "library/文献库.md" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS", "{err}");

        // 带 row_type 的视图：新建行开箱可用
        execute(
            &mut session,
            "view.create",
            serde_json::json!({ "folder": "library", "name": "笔记库", "row_type": "note" }),
            &Value::Null,
        )
        .unwrap();
        let row_view_text = std::fs::read_to_string(root.join("library/笔记库.md")).unwrap();
        let (row_spec, row_errors, _row_warnings) = crate::view::parse_view_note(&row_view_text);
        assert!(
            row_errors.is_empty(),
            "带 row_type 的模板必须可解析：{row_errors:?}\n{row_view_text}"
        );
        assert_eq!(
            row_spec.query.limit,
            Some(20),
            "带 row_type 的模板同样须带 limit"
        );
        assert_eq!(
            row_spec.query.sort,
            vec![("created".to_string(), true), ("title".to_string(), false)],
            "带 row_type 的模板排序须与无 row_type 一致"
        );
        assert!(
            row_view_text.contains("where: type = note"),
            "row_type 须写入 where（canonical YAML 标量）：{row_view_text}"
        );
        let value = execute(
            &mut session,
            "view.addRow",
            serde_json::json!({ "viewPath": "library/笔记库.md" }),
            &Value::Null,
        )
        .unwrap();
        let row_path = value["rel_path"].as_str().unwrap().to_string();
        assert!(
            row_path.starts_with("library/未命名-") && row_path.ends_with(".md"),
            "{row_path}"
        );
        assert_eq!(
            value["visible"],
            serde_json::json!(true),
            "类型等值视图的新行应可见"
        );
        let row_text = std::fs::read_to_string(root.join(&row_path)).unwrap();
        assert!(
            row_text.contains("type: note"),
            "行须带推导出的行类型：{row_text}"
        );

        // 无 folder 的视图 → INVALID_PARAMS
        std::fs::write(
            root.join("无夹.md"),
            "---\ntype: view\nname: 无夹\nlayout: table\n---\n```iris\n```\n",
        )
        .unwrap();
        let err = execute(
            &mut session,
            "view.addRow",
            serde_json::json!({ "viewPath": "无夹.md" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        // 非视图笔记 → NOT_FOUND
        std::fs::write(root.join("a.md"), "---\ntype: note\n---\nhi\n").unwrap();
        let err = execute(
            &mut session,
            "view.addRow",
            serde_json::json!({ "viewPath": "a.md" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "NOT_FOUND");

        let _ = std::fs::remove_dir_all(&root);
    }

    /// v0.15.2 步骤 05：新建视图的示例查询受 `limit` 约束（不得新建即全库量级行集）；
    /// `created` 是本地日期粒度，同日并列由 `title asc` 决定——超过 limit 时新建行落在
    /// 行集之外，`view.addRow` 必须如实返回 `visible=false`（界面据此提示并给打开入口）。
    #[test]
    fn view_create_template_bounds_rows_and_reports_new_row_visibility() {
        let root = std::env::temp_dir().join(format!(
            "iris-view-template-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("library")).unwrap();
        std::fs::write(
            root.join("iris.yaml"),
            "dialect: 1\ntypes:\n  note:\n    properties:\n      title: text\nplugins:\n  enabled: []\n",
        )
        .unwrap();
        // 25 篇同类型笔记 > limit 20；标题用 ASCII，按 UTF-8 码点序排在「未命名-…」之前。
        // 若仍用「笔记NN」，新建行会因「未」(U+672A) < 「笔」(U+7B14) 而侥幸排到前面，
        // 掩盖 `created` 只有日期粒度、同日并列由 title asc 决定的真实次序。
        for i in 0..25 {
            std::fs::write(
                root.join(format!("library/A{i:02}.md")),
                format!("---\ntype: note\ntitle: A{i:02}\n---\n正文。\n"),
            )
            .unwrap();
        }

        let mut session = Session::new();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        execute(
            &mut session,
            "view.create",
            serde_json::json!({ "folder": "library", "name": "最近", "row_type": "note" }),
            &Value::Null,
        )
        .unwrap();
        session.rebuild_index().unwrap();

        let q = session.view_query("library/最近.md").unwrap();
        assert!(q.errors.is_empty(), "{:?}", q.errors);
        assert_eq!(q.rows.len(), 20, "行数须受模板的 limit 约束");
        // 模板自带 limit：超出部分如实标 truncated（界面据此显示「已截断」），不是服务端上限。
        assert!(q.truncated, "limit 生效时应如实标 truncated");

        // 同日 25 篇且标题都排在「未命名-…」之前 → 模板的 limit 把新建行挤出行集；
        // API 如实报告 visible=false（不是静默成功），界面据此提示并提供打开入口。
        let value = execute(
            &mut session,
            "view.addRow",
            serde_json::json!({ "viewPath": "library/最近.md" }),
            &Value::Null,
        )
        .unwrap();
        assert_eq!(
            value["visible"],
            serde_json::json!(false),
            "同日标题序把新建行挤出 limit 时，visible 须如实为 false"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_open_vault_dispatches() {
        let mut session = Session::new();
        // 缺参 → INVALID_PARAMS
        let err = execute(
            &mut session,
            "app.openVault",
            serde_json::Value::Null,
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        // 路径不存在 → VAULT_NOT_FOUND
        let err = execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": "/nonexistent-iris-vault" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "VAULT_NOT_FOUND");
    }

    fn linked_session(files: &[(&str, &str)]) -> (std::path::PathBuf, Session) {
        // v0.11.10：加原子计数器。`pid + as_nanos()` 在并行测试负载下会撞名——两个 Session
        // 抢同一个 vault 时 `ensure_schema` 的 DROP/CREATE 会互相打断，`open_vault` 随机失败
        // （实测 `table_commands_return_host_intents` 在全量并行跑时偶发 panic，单跑必过）。
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "iris-link-cmd-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&root).unwrap();
        for (path, content) in files {
            let p = root.join(path);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(p, content).unwrap();
        }
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        (root, session)
    }

    fn run_link(session: &mut Session, id: &str, params: Value) -> Value {
        execute(
            session,
            id,
            params,
            &serde_json::json!({ "hasDoc": true, "isDirty": false }),
        )
        .unwrap()
    }

    #[test]
    fn link_insert_formats_doc_links_with_relative_paths() {
        let (root, mut session) = linked_session(&[
            (
                "note.md",
                "# 笔记
",
            ),
            (
                "lit.md",
                "# 文献
",
            ),
            (
                "dir/n.md", "正文
",
            ),
        ]);
        let value = run_link(
            &mut session,
            "link.insert",
            serde_json::json!({ "sourceDoc": "dir/n.md", "targetDoc": "lit.md" }),
        );
        assert_eq!(value["markdown"], "[lit](../lit.md)");
        assert_eq!(value["kind"], "doc");
        assert_eq!(value["status"], "ok");
        assert_eq!(value["target_block"], Value::Null);

        let value = run_link(
            &mut session,
            "link.insert",
            serde_json::json!({
                "sourceDoc": "note.md", "targetDoc": "lit.md", "text": "自定义"
            }),
        );
        assert_eq!(value["markdown"], "[自定义](lit.md)");

        let value = run_link(
            &mut session,
            "link.insert",
            serde_json::json!({ "sourceDoc": "note.md", "targetDoc": "missing.md", "text": "缺失" }),
        );
        assert_eq!(value["markdown"], "[缺失](missing.md)");
        assert_eq!(value["status"], "dangling");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn link_insert_freezes_first_block_reference_then_reuses_id() {
        let (root, mut session) = linked_session(&[
            (
                "note.md",
                "# 笔记
",
            ),
            (
                "lit.md",
                "# 文献

关键段落
",
            ),
        ]);
        let value = run_link(
            &mut session,
            "link.insert",
            serde_json::json!({
                "sourceDoc": "note.md", "targetDoc": "lit.md", "targetBlock": "#1/¶2"
            }),
        );
        let id = value["target_block"].as_str().unwrap().to_string();
        assert_eq!(id.len(), 5);
        assert_eq!(value["frozen"], true);
        assert_eq!(value["status"], "ok");
        assert_eq!(value["markdown"], format!("[关键段落](lit.md#^{id})"));
        let text = std::fs::read_to_string(root.join("lit.md")).unwrap();
        assert!(text.contains(&format!("关键段落 ^{id}")));
        assert!(session.block_get_by_id(&id).is_ok());

        let again = run_link(
            &mut session,
            "link.insert",
            serde_json::json!({
                "sourceDoc": "note.md", "targetDoc": "lit.md", "targetBlock": id
            }),
        );
        assert_eq!(again["frozen"], false);
        assert_eq!(again["markdown"], value["markdown"]);
        assert_eq!(
            std::fs::read_to_string(root.join("lit.md")).unwrap(),
            text,
            "二次引用不得重复写入"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn link_insert_and_copy_support_same_doc_block_refs() {
        let (root, mut session) = linked_session(&[(
            "note.md",
            "# 笔记 ^n0t0e
",
        )]);
        let value = run_link(
            &mut session,
            "link.insert",
            serde_json::json!({
                "sourceDoc": "note.md", "targetDoc": "note.md", "targetBlock": "n0t0e"
            }),
        );
        assert_eq!(value["markdown"], "[笔记](#^n0t0e)");

        let hashed = run_link(
            &mut session,
            "link.insert",
            serde_json::json!({
                "sourceDoc": "note.md", "targetDoc": "note.md", "targetBlock": "#^n0t0e"
            }),
        );
        assert_eq!(hashed["markdown"], "[笔记](#^n0t0e)");

        let copied = run_link(
            &mut session,
            "block.copyLink",
            serde_json::json!({ "doc": "note.md", "blockId": "n0t0e" }),
        );
        assert_eq!(copied["markdown"], "[笔记](#^n0t0e)");
        assert_eq!(copied["block_id"], "n0t0e");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn block_copy_link_cross_doc_and_validation() {
        let (root, mut session) = linked_session(&[
            (
                "note.md",
                "# 笔记
",
            ),
            (
                "sub/lit.md",
                "# 文献 ^l1t1t
",
            ),
        ]);
        let copied = run_link(
            &mut session,
            "block.copyLink",
            serde_json::json!({
                "doc": "sub/lit.md", "blockId": "^l1t1t", "sourceDoc": "note.md"
            }),
        );
        assert_eq!(copied["markdown"], "[文献](sub/lit.md#^l1t1t)");
        assert_eq!(copied["snapshot"], "文献");

        assert_eq!(
            execute(
                &mut session,
                "block.copyLink",
                serde_json::json!({ "doc": "note.md", "blockId": "bad" }),
                &serde_json::json!({ "hasDoc": true }),
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        assert_eq!(
            execute(
                &mut session,
                "block.copyLink",
                serde_json::json!({ "doc": "note.md", "blockId": "abc12" }),
                &serde_json::json!({ "hasDoc": true }),
            )
            .unwrap_err()
            .code(),
            "NOT_FOUND"
        );
        assert_eq!(
            execute(
                &mut session,
                "block.copyLink",
                serde_json::json!({ "doc": "note.md", "blockId": "l1t1t" }),
                &serde_json::json!({ "hasDoc": true }),
            )
            .unwrap_err()
            .code(),
            "INVALID_PARAMS"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn link_commands_reject_invalid_paths_and_missing_block_text() {
        let (root, mut session) = linked_session(&[(
            "note.md",
            "# 笔记
",
        )]);
        for target in ["../x.md", "/abs.md", "x.txt"] {
            let err = execute(
                &mut session,
                "link.insert",
                serde_json::json!({ "sourceDoc": "note.md", "targetDoc": target }),
                &serde_json::json!({ "hasDoc": true }),
            )
            .unwrap_err();
            assert!(
                matches!(err.code(), "INVALID_PARAMS" | "INVALID_PATH"),
                "{target} -> {err:?}"
            );
        }
        let err = execute(
            &mut session,
            "link.insert",
            serde_json::json!({
                "sourceDoc": "note.md", "targetDoc": "missing.md", "targetBlock": "abc12"
            }),
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS", "悬空块引用必须提供快照文本");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_block_freeze_returns_id() {
        let root = std::env::temp_dir().join(format!(
            "iris-freeze-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.md"), "# A\n\n段落\n").unwrap();
        let mut session = Session::new();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "block.freeze",
            serde_json::json!({ "doc": "a.md", "address": "#1/¶2" }),
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap();
        let id = value["block_id"].as_str().unwrap();
        assert_eq!(id.len(), 5);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn backlink_panel_command_returns_host_intent() {
        let mut session = Session::new();
        assert_eq!(
            execute(
                &mut session,
                "panel.toggleBacklinks",
                serde_json::Value::Null,
                &Value::Null,
            )
            .unwrap_err()
            .code(),
            "UNAVAILABLE"
        );

        let root = std::env::temp_dir().join(format!(
            "iris-backlinks-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.md"), "# A\n").unwrap();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "panel.toggleBacklinks",
            serde_json::Value::Null,
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap();
        assert_eq!(value["action"], "toggleBacklinks");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn link_commands_are_registered_with_public_contract() {
        let registry = registry();
        let link = registry.iter().find(|d| d.id == "link.insert").unwrap();
        assert_eq!(link.visibility, CommandVisibility::Public);
        assert_eq!(link.milestone, "M1a");
        assert_eq!(link.when, Some(WhenPredicate::HasDoc));
        let names: Vec<&str> = link.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["sourceDoc", "targetDoc", "targetBlock", "text"]);
        assert!(link.params[0].required && link.params[1].required);
        assert!(!link.params[2].required && !link.params[3].required);

        let copy = registry.iter().find(|d| d.id == "block.copyLink").unwrap();
        assert_eq!(copy.visibility, CommandVisibility::Public);
        assert_eq!(copy.when, Some(WhenPredicate::HasDoc));
        let names: Vec<&str> = copy.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["doc", "blockId", "sourceDoc"]);
        assert!(
            registry
                .iter()
                .any(|d| d.id == "block.freeze" && d.visibility == CommandVisibility::Internal)
        );

        let panel = registry
            .iter()
            .find(|d| d.id == "panel.toggleBacklinks")
            .expect("panel.toggleBacklinks 必须登记");
        assert_eq!(panel.visibility, CommandVisibility::Internal);
        assert_eq!(panel.shortcut.as_deref(), Some("Cmd+Shift+B"));
        assert_eq!(panel.when, Some(WhenPredicate::HasDoc));
        assert!(panel.params.is_empty());
    }

    #[test]
    fn rename_move_and_rewrite_commands_are_registered_and_execute() {
        let registry = registry();
        for (id, params) in [
            ("doc.rename", vec!["path", "newName"]),
            ("doc.move", vec!["path", "newFolder"]),
            ("links.rewrite", vec!["oldPath", "newPath"]),
        ] {
            let desc = registry.iter().find(|d| d.id == id).expect(id);
            assert_eq!(
                desc.visibility,
                if id == "links.rewrite" {
                    CommandVisibility::Internal
                } else {
                    CommandVisibility::Public
                }
            );
            assert_eq!(desc.milestone, "M1b");
            assert_eq!(
                desc.when,
                Some(if id == "links.rewrite" {
                    WhenPredicate::HasVault
                } else {
                    WhenPredicate::HasDoc
                })
            );
            let names: Vec<&str> = desc.params.iter().map(|p| p.name.as_str()).collect();
            assert_eq!(names, params);
            assert!(desc.params.iter().all(|p| p.required));
        }

        let (root, mut session) = linked_session(&[
            ("a.md", "# A\n\n见 [B](b.md)。\n"),
            ("b.md", "# B\n\n正文。\n"),
        ]);
        let value = execute(
            &mut session,
            "doc.rename",
            serde_json::json!({ "path": "b.md", "newName": "b2.md" }),
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap();
        assert_eq!(value["path"], "b2.md");
        assert_eq!(value["partial"], false);
        assert_eq!(value["rewritten"], serde_json::json!(["a.md"]));
        assert!(root.join("b2.md").exists());
        assert!(
            std::fs::read_to_string(root.join("a.md"))
                .unwrap()
                .contains("[B](b2.md)")
        );

        // links.rewrite 不要求 oldPath 存在；按解析目标重写。
        let value = execute(
            &mut session,
            "links.rewrite",
            serde_json::json!({ "oldPath": "b2.md", "newPath": "b3.md" }),
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap();
        assert_eq!(value["rewritten"], serde_json::json!(["a.md"]));
        assert_eq!(value["failed"], serde_json::json!([]));
        assert!(
            std::fs::read_to_string(root.join("a.md"))
                .unwrap()
                .contains("[B](b3.md)")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn toggle_source_is_registered_public_and_returns_host_intent() {
        let desc = registry()
            .iter()
            .find(|d| d.id == "editor.toggleSource")
            .expect("editor.toggleSource 必须登记");
        assert_eq!(desc.visibility, CommandVisibility::Public);
        assert_eq!(desc.milestone, "M1a");
        assert_eq!(desc.when, Some(WhenPredicate::HasDoc));

        let mut session = Session::new();
        // 无文档上下文：后端拒绝
        assert_eq!(
            execute(
                &mut session,
                "editor.toggleSource",
                serde_json::Value::Null,
                &Value::Null,
            )
            .unwrap_err()
            .code(),
            "UNAVAILABLE"
        );

        let root = std::env::temp_dir().join(format!(
            "iris-toggle-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.md"), "# A\n").unwrap();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let value = execute(
            &mut session,
            "editor.toggleSource",
            serde_json::Value::Null,
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap();
        assert_eq!(value["action"], "toggleSource");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn normalize_paragraphs_is_registered_public_and_returns_host_intent() {
        let desc = registry()
            .iter()
            .find(|d| d.id == "editor.normalizeParagraphs")
            .expect("editor.normalizeParagraphs 必须登记");
        assert_eq!(desc.visibility, CommandVisibility::Public);
        assert_eq!(desc.origin, crate::commands::CommandOrigin::Host);
        assert_eq!(desc.milestone, "v0.15.0");
        assert_eq!(desc.when, Some(WhenPredicate::HasDoc));
        assert!(desc.params.is_empty());
        assert!(!desc.cancelable);
        assert!(!desc.long_running);
        assert!(matches!(
            plugin_exposure("editor.normalizeParagraphs"),
            Some(PluginExposure::HostOnly)
        ));

        let mut session = Session::new();
        // 无文档上下文：后端拒绝
        assert_eq!(
            execute(
                &mut session,
                "editor.normalizeParagraphs",
                serde_json::Value::Null,
                &Value::Null,
            )
            .unwrap_err()
            .code(),
            "UNAVAILABLE"
        );

        let root = temp_root("normalize-paragraphs");
        std::fs::write(root.join("a.md"), "# A\n").unwrap();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let context = serde_json::json!({ "hasDoc": true });
        let value = execute(
            &mut session,
            "editor.normalizeParagraphs",
            serde_json::Value::Null,
            &context,
        )
        .unwrap();
        assert_eq!(value["action"], "normalizeParagraphs");
        // 空对象等价于无参
        let value = execute(
            &mut session,
            "editor.normalizeParagraphs",
            serde_json::json!({}),
            &context,
        )
        .unwrap();
        assert_eq!(value["action"], "normalizeParagraphs");
        // 参数非空：INVALID_PARAMS，不静默视为缺省
        let err = execute(
            &mut session,
            "editor.normalizeParagraphs",
            serde_json::json!({ "scope": "all" }),
            &context,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        let err = execute(
            &mut session,
            "editor.normalizeParagraphs",
            serde_json::json!(["x"]),
            &context,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_doc_save_requires_expected_hash() {
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "iris-cmd-hash-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({ "hasDoc": true });

        // 缺 expectedHash → INVALID_PARAMS（commands.md：hash 必填）
        let err = execute(
            &mut session,
            "doc.save",
            serde_json::json!({ "path": "a.md", "content": "x" }),
            &ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        let _ = fs::remove_dir_all(&root);
    }

    /// doc.delete 的 expectedHash 必填（v0.11.4，spec I9）：删除不可恢复，调用方必须
    /// 声明它看到的那一版。v0.11.0 引入时 registry 只声明了 `path`，三处文档却都写着
    /// 「写入闸门 actor/expectedHash」。
    #[test]
    fn execute_doc_delete_requires_expected_hash() {
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "iris-cmd-del-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), b"x").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({ "hasDoc": true });

        // 缺 expectedHash → INVALID_PARAMS
        let err = execute(
            &mut session,
            "doc.delete",
            serde_json::json!({ "path": "a.md" }),
            &ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        assert!(root.join("a.md").exists(), "参数缺失时不得删除");

        // hash 不符 → WRITE_CONFLICT，文件保留
        let err = execute(
            &mut session,
            "doc.delete",
            serde_json::json!({ "path": "a.md", "expectedHash": "deadbeef" }),
            &ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), "WRITE_CONFLICT");
        assert!(root.join("a.md").exists(), "冲突时不得销毁较新内容");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_when_unsatisfied_returns_unavailable() {
        let mut session = Session::new();
        // hasDoc 谓词未满足 → UNAVAILABLE（后端再校验）
        let err = execute(
            &mut session,
            "doc.rename",
            serde_json::json!({ "path": "a.md", "newName": "b" }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");

        // hasVault 谓词：未打开 vault → UNAVAILABLE
        let err = execute(&mut session, "index.rebuild", Value::Null, &Value::Null).unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");
    }

    #[test]
    fn when_predicates_evaluate() {
        assert!(when_satisfied(None, false, false, &Value::Null));
        assert!(!when_satisfied(
            Some(WhenPredicate::HasVault),
            false,
            false,
            &Value::Null
        ));
        assert!(when_satisfied(
            Some(WhenPredicate::HasVault),
            true,
            false,
            &Value::Null
        ));
        assert!(when_satisfied(
            Some(WhenPredicate::HasIndex),
            true,
            true,
            &Value::Null
        ));
        assert!(!when_satisfied(
            Some(WhenPredicate::HasIndex),
            true,
            false,
            &Value::Null
        ));
        let ctx = serde_json::json!({ "hasDoc": true });
        assert!(when_satisfied(
            Some(WhenPredicate::HasDoc),
            true,
            true,
            &ctx
        ));
        assert!(!when_satisfied(
            Some(WhenPredicate::HasDoc),
            true,
            true,
            &Value::Null
        ));
        let dirty = serde_json::json!({ "isDirty": true });
        assert!(when_satisfied(
            Some(WhenPredicate::IsDirty),
            false,
            false,
            &dirty
        ));
    }

    #[test]
    fn execute_uses_session_vault() {
        use std::fs;

        let root = std::env::temp_dir().join(format!(
            "iris-command-session-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), b"hello").unwrap();

        let mut session = Session::new();
        let value = execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        assert_eq!(value["docs"][0]["rel_path"], "a.md");

        let doc = execute(
            &mut session,
            "doc.reload",
            serde_json::json!({ "path": "a.md" }),
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap();
        assert_eq!(doc["text"], "hello");
        let _ = fs::remove_dir_all(&root);
    }

    /// v0.12.11 / B4：长任务执行元数据。IPC 只按 `long_running` 分派（ADR-0049），
    /// 名单必须准确覆盖 index.rebuild/verify、export.* 与 app.openVault。
    #[test]
    fn long_running_metadata_declares_exact_slow_commands() {
        let mut ids: Vec<&str> = registry()
            .iter()
            .filter(|d| d.long_running)
            .map(|d| d.id.as_str())
            .collect();
        ids.sort();
        assert_eq!(
            ids,
            vec![
                "app.openVault",
                "export.docx",
                "export.pdf",
                "export.typst",
                "index.rebuild",
                "index.verify",
            ],
            "long_running 元数据只能声明真正走锁外/分片执行的慢命令"
        );
        for d in registry() {
            let should_cancel = matches!(
                d.id.as_str(),
                "export.docx"
                    | "export.pdf"
                    | "export.typst"
                    | "index.rebuild"
                    | "index.verify"
                    | "app.openVault"
            );
            assert_eq!(
                d.cancelable, should_cancel,
                "{} 的取消能力声明与真实检查点不一致",
                d.id
            );
        }
    }

    #[test]
    fn every_public_command_is_classified_for_plugins() {
        for desc in registry()
            .iter()
            .filter(|d| d.visibility == CommandVisibility::Public)
        {
            assert!(
                plugin_exposure(&desc.id).is_some(),
                "公共命令未登记插件可达性：{}",
                desc.id
            );
            if let Some(PluginExposure::Allowed(required)) = plugin_exposure(&desc.id) {
                assert!(
                    !required.is_empty(),
                    "{} 对插件开放却不需要任何能力",
                    desc.id
                );
                // M6-8D：长任务对插件开放（锁外分派 + 超时 + 取消）。长任务需要「读 + 写」
                // 两种能力——导出读源文档、写导出目标。
                if desc.long_running {
                    assert!(
                        required.contains(&Capability::FsRead)
                            && required.contains(&Capability::FsWrite),
                        "{} 是长任务且对插件开放，需同时要求 fs-read + fs-write",
                        desc.id
                    );
                }
                // UI 上下文命令仍宿主专属：when 需要外壳上下文（HasDoc / IsDirty）的命令
                // 不得对插件开放——插件调用没有 UI 上下文。
                assert!(
                    !matches!(
                        desc.when,
                        Some(WhenPredicate::HasDoc) | Some(WhenPredicate::IsDirty)
                    ),
                    "{} 需要 UI 上下文（when = HasDoc / IsDirty），不得对插件开放",
                    desc.id
                );
            }
        }
        assert!(matches!(
            plugin_exposure("search.fullText"),
            Some(PluginExposure::Allowed([Capability::FsRead]))
        ));
        assert!(matches!(
            plugin_exposure("doc.delete"),
            Some(PluginExposure::Allowed([Capability::FsWrite]))
        ));
        assert!(
            matches!(
                plugin_exposure("doc.save"),
                Some(PluginExposure::Allowed([Capability::FsWrite]))
            ),
            "doc.save 应以 fs-write 对插件开放（带 expectedHash 的改写）"
        );
        for id in ["doc.create", "view.create"] {
            assert!(
                matches!(
                    plugin_exposure(id),
                    Some(PluginExposure::Allowed([Capability::FsWrite]))
                ),
                "{id} 应作为 fs-write 写命令对插件开放"
            );
        }
        assert!(
            matches!(
                plugin_exposure("view.addRow"),
                Some(PluginExposure::Allowed([
                    Capability::FsRead,
                    Capability::FsWrite
                ]))
            ),
            "view.addRow 读视图笔记再建行，应同时要求 fs-read + fs-write"
        );
        for id in ["export.docx", "export.pdf"] {
            assert!(
                matches!(
                    plugin_exposure(id),
                    Some(PluginExposure::Allowed([
                        Capability::FsRead,
                        Capability::FsWrite
                    ]))
                ),
                "{id} 应作为长任务对插件开放（读 + 写）"
            );
        }
        for id in [
            "doc.rename",
            "doc.move",
            "editor.toggleSource",
            "editor.focusMode",
            "link.insert",
            "block.copyLink",
            "table.mergeCells",
            "app.about",
        ] {
            assert!(
                matches!(plugin_exposure(id), Some(PluginExposure::HostOnly)),
                "{id} 应保持宿主专属"
            );
        }
    }

    #[test]
    fn plugin_admission_does_not_bypass_the_write_contract() {
        let root = temp_root("write-contract");
        let file = root.join("a.md");
        std::fs::write(&file, "原始内容").unwrap();
        write_enabled_plugins(&root, "com.example.plugin");
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let writer = plugin([Capability::FsWrite]);
        let ctx = serde_json::json!({ "hasDoc": true });

        // 缺 expectedHash：授权通过后仍按原契约失败
        let err = execute_for_plugin(
            &mut session,
            &writer,
            "doc.delete",
            serde_json::json!({ "path": "a.md" }),
            &ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");

        // hash 不符：冲突显式失败，不静默销毁较新内容
        let err = execute_for_plugin(
            &mut session,
            &writer,
            "doc.delete",
            serde_json::json!({ "path": "a.md", "expectedHash": "deadbeef" }),
            &ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), "WRITE_CONFLICT");
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_entry_is_closed_unless_the_vault_says_enabled() {
        let writer = plugin([Capability::FsWrite]);
        let ctx = serde_json::json!({ "hasDoc": true });
        let params = serde_json::json!({ "path": "a.md", "expectedHash": "x" });

        // 没有 vault：插件入口不成立
        let mut no_vault = Session::new();
        let err = execute_for_plugin(&mut no_vault, &writer, "doc.delete", params.clone(), &ctx)
            .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::PluginDisabled,
                ..
            }
        ));

        // 空身份：即使配置里出现空项也不成立（解析器本就拒绝空元素，这里锁住性质）
        let blank = PluginAccess::from_admitted("  ", [Capability::FsWrite]);
        let err = execute_for_plugin(&mut no_vault, &blank, "doc.delete", params.clone(), &ctx)
            .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::PluginDisabled,
                ..
            }
        ));

        // 没有 iris.yaml：等价于「没有启用的插件」
        let root = temp_root("no-config");
        std::fs::write(root.join("a.md"), "内容").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let err = execute_for_plugin(&mut session, &writer, "doc.delete", params.clone(), &ctx)
            .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::PluginDisabled,
                ..
            }
        ));

        // 损坏的 iris.yaml：插件入口关闭，宿主照常可用
        std::fs::write(root.join("iris.yaml"), "plugins:\n  enabled: [a\n").unwrap();
        let err =
            execute_for_plugin(&mut session, &writer, "doc.delete", params, &ctx).unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::PluginDisabled,
                ..
            }
        ));
        assert!(root.join("a.md").exists());
        execute(
            &mut session,
            "doc.create",
            serde_json::json!({ "folder": "", "name": "host", "content": "宿主仍可写" }),
            &ctx,
        )
        .unwrap();
        assert!(root.join("host.md").exists(), "宿主路径不受插件配置影响");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_capability_gate_is_checked_before_any_effect() {
        let root = temp_root("gate");
        let file = root.join("a.md");
        std::fs::write(&file, "原始内容").unwrap();
        write_enabled_plugins(&root, "com.example.plugin");
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let doc = crate::vault::read_doc(root.to_str().unwrap(), "a.md").unwrap();
        let params = serde_json::json!({ "path": "a.md", "expectedHash": doc.hash });
        let ctx = serde_json::json!({ "hasDoc": true });

        let read_only = plugin([Capability::FsRead]);
        let err = execute_for_plugin(&mut session, &read_only, "doc.delete", params.clone(), &ctx)
            .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::CapabilityNotGranted,
                ref capabilities,
                ..
            } if capabilities == &vec![Capability::FsWrite]
        ));
        assert!(file.exists(), "能力不足的插件不得删除文件");

        let writer = plugin([Capability::FsRead, Capability::FsWrite]);
        // doc.save 自 M6-8D 复核起对插件开放：缺 expectedHash 是参数错误（不是权限拒绝），
        // 且不得产生任何写入。
        let err = execute_for_plugin(
            &mut session,
            &writer,
            "doc.save",
            serde_json::json!({}),
            &ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), "INVALID_PARAMS");
        // 带 expectedHash 的改写成功，写入者由准入身份产生（Actor::Plugin）。
        execute_for_plugin(
            &mut session,
            &writer,
            "doc.save",
            serde_json::json!({
                "path": "a.md",
                "content": "插件改写",
                "expectedHash": doc.hash,
            }),
            &ctx,
        )
        .unwrap();
        assert_eq!(
            crate::vault::read_doc(root.to_str().unwrap(), "a.md")
                .unwrap()
                .text,
            "插件改写"
        );
        // 旧 hash 的插件写回被拒（WRITE_CONFLICT），且不覆盖较新内容。
        let err = execute_for_plugin(
            &mut session,
            &writer,
            "doc.save",
            serde_json::json!({
                "path": "a.md",
                "content": "基于旧版本的改写",
                "expectedHash": doc.hash,
            }),
            &ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), "WRITE_CONFLICT");
        assert_eq!(
            crate::vault::read_doc(root.to_str().unwrap(), "a.md")
                .unwrap()
                .text,
            "插件改写"
        );
        let err = execute_for_plugin(
            &mut session,
            &writer,
            "app.about",
            serde_json::json!({}),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::CommandNotExposed,
                ..
            }
        ));

        write_enabled_plugins(&root, "");
        let err = execute_for_plugin(&mut session, &writer, "doc.delete", params.clone(), &ctx)
            .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::PluginDisabled,
                ..
            }
        ));
        assert!(file.exists(), "禁用后的插件不得使用之前持有的授权");

        write_enabled_plugins(&root, "com.example.plugin");
        // 内容已被上面的插件改写，删除要用当前 hash。
        let current = crate::vault::read_doc(root.to_str().unwrap(), "a.md").unwrap();
        execute_for_plugin(
            &mut session,
            &writer,
            "doc.delete",
            serde_json::json!({ "path": "a.md", "expectedHash": current.hash }),
            &ctx,
        )
        .unwrap();
        assert!(!file.exists(), "已授权且启用的插件通过真实写入闸门");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_write_actor_is_derived_only_from_admitted_access() {
        let access = plugin([Capability::FsWrite]);
        assert_eq!(
            write_actor(Some(&access), Actor::User),
            Actor::Plugin("com.example.plugin".into())
        );
        assert_eq!(write_actor(None, Actor::User), Actor::User);
        assert_eq!(write_actor(None, Actor::Editor), Actor::Editor);
    }

    #[test]
    fn zero_plugin_host_flow_remains_complete() {
        let root = temp_root("zero");
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({ "hasDoc": true });

        let created = execute(
            &mut session,
            "doc.create",
            serde_json::json!({ "folder": "", "name": "zero", "content": "# 零插件\n" }),
            &ctx,
        )
        .unwrap();
        let path = created["rel_path"].as_str().unwrap().to_string();
        let hash = created["hash"].as_str().unwrap().to_string();
        execute(
            &mut session,
            "doc.delete",
            serde_json::json!({ "path": path, "expectedHash": hash }),
            &ctx,
        )
        .unwrap();
        assert!(!root.join(path).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// ts-rs 导出：`cargo test` 生成 `src/ipc/bindings/`，供前端 typecheck。
    #[test]
    fn export_ts_bindings() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        CommandVisibility::export_all_to(&dir).unwrap();
        Actor::export_all_to(&dir).unwrap();
        Capability::export_all_to(&dir).unwrap();
        PluginDenyReason::export_all_to(&dir).unwrap();
        CommandDescriptor::export_all_to(&dir).unwrap();
        use super::{CommandOrigin, ParamSpec, WhenPredicate};
        CommandOrigin::export_all_to(&dir).unwrap();
        WhenPredicate::export_all_to(&dir).unwrap();
        ParamSpec::export_all_to(&dir).unwrap();
        crate::plugin::PluginAdmission::export_all_to(&dir).unwrap();
        crate::plugin::PluginGrantEntry::export_all_to(&dir).unwrap();
        crate::plugin::PluginListEntry::export_all_to(&dir).unwrap();
        crate::plugin::PluginRendererDecl::export_all_to(&dir).unwrap();
        crate::plugin::PluginSlotDecl::export_all_to(&dir).unwrap();
    }

    /// 装一个带插件的 vault：a.md + iris.yaml（启用）+ plugins/<id>/manifest.json + entry.js。
    fn plugin_vault(label: &str, manifest: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = temp_root(label);
        let app_data = temp_root(&format!("{label}-appdata"));
        std::fs::write(root.join("a.md"), "原始内容").unwrap();
        std::fs::write(
            root.join("iris.yaml"),
            "plugins:\n  enabled: [com.example.plugin]\n",
        )
        .unwrap();
        let dir = root.join("plugins").join("com.example.plugin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("entry.js"), "// noop\n").unwrap();
        std::fs::write(dir.join("manifest.json"), manifest).unwrap();
        (root, app_data)
    }

    const GOOD_MANIFEST: &str = r#"{"id":"com.example.plugin","apiVersion":1,"entry":"entry.js","permissions":["fs-read","fs-write"]}"#;

    #[test]
    fn admit_computes_manifest_grant_intersection() {
        let (root, app_data) = plugin_vault("admit", GOOD_MANIFEST);
        let store = crate::plugin::grants::GrantStore::new(&app_data);
        store
            .grant(&root, "com.example.plugin", Capability::FsRead)
            .unwrap();
        let access = crate::plugin::admit(&root, "com.example.plugin", Some(&app_data)).unwrap();
        assert!(access.has(Capability::FsRead));
        assert!(!access.has(Capability::FsWrite), "未授予的能力不得出现");
        assert_eq!(access.plugin_id(), "com.example.plugin");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    #[test]
    fn plugin_gateway_reads_grants_on_every_call() {
        let (root, app_data) = plugin_vault("gateway", GOOD_MANIFEST);
        let store = crate::plugin::grants::GrantStore::new(&app_data);
        store
            .grant(&root, "com.example.plugin", Capability::FsRead)
            .unwrap();
        store
            .grant(&root, "com.example.plugin", Capability::FsWrite)
            .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let doc = crate::vault::read_doc(root.to_str().unwrap(), "a.md").unwrap();
        let params = serde_json::json!({ "path": "a.md", "expectedHash": doc.hash });
        let ctx = serde_json::json!({ "hasDoc": true });

        // 撤权后**下一次**调用即拒：每次现场准入，没有缓存的授权。
        store
            .revoke(&root, "com.example.plugin", Capability::FsWrite)
            .unwrap();
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "doc.delete",
            params.clone(),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::CapabilityNotGranted,
                ref capabilities,
                ..
            } if capabilities == &vec![Capability::FsWrite]
        ));
        assert!(root.join("a.md").exists(), "撤权后不得删除文件");

        // 重新授予后同一路径放行（授权与调用之间没有陈旧状态）。
        store
            .grant(&root, "com.example.plugin", Capability::FsWrite)
            .unwrap();
        execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "doc.delete",
            params,
            &ctx,
        )
        .unwrap();
        assert!(!root.join("a.md").exists());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    #[test]
    fn disabled_not_admitted_and_missing_grants_are_distinct() {
        let (root, app_data) = plugin_vault("reasons", GOOD_MANIFEST);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({});

        // 未初始化授权存储：宿主侧 UNAVAILABLE，不是插件拒绝。
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            None,
            "search.fullText",
            serde_json::json!({ "query": "x" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::Unavailable));

        // manifest 坏 → not_admitted（与「没启用」区分）。
        std::fs::write(
            root.join("plugins")
                .join("com.example.plugin")
                .join("manifest.json"),
            r#"{"id":"com.example.plugin","apiVersion":2,"entry":"entry.js"}"#,
        )
        .unwrap();
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "search.fullText",
            serde_json::json!({ "query": "x" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::NotAdmitted,
                ..
            }
        ));

        // 禁用 → plugin_disabled。
        std::fs::write(root.join("iris.yaml"), "plugins:\n  enabled: []\n").unwrap();
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "search.fullText",
            serde_json::json!({ "query": "x" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::PluginDisabled,
                ..
            }
        ));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// 进程级 app data 目录只初始化一次；各测试用不同 vault（授权按 vault 身份隔离）。
    fn ensure_app_data_dir() -> &'static std::path::Path {
        static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        DIR.get_or_init(|| {
            let p = temp_root("appdata");
            crate::plugin::grants::init_app_data_dir(p.clone()).expect("app data 目录只初始化一次");
            p
        })
        .as_path()
    }

    #[test]
    fn plugin_management_commands_round_trip() {
        let (root, _unused) = plugin_vault("mgmt", GOOD_MANIFEST);
        let _ = ensure_app_data_dir();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({});

        // 列表：已准入、已启用、尚无授权 → effective 为空。
        let list = execute(&mut session, "app.pluginList", serde_json::json!({}), &ctx).unwrap();
        let entries = list.as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["pluginId"], "com.example.plugin");
        assert_eq!(entries[0]["admitted"], true);
        assert_eq!(entries[0]["enabled"], true);
        assert_eq!(entries[0]["effective"], serde_json::json!([]));

        // 授权 → effective 出现该能力；撤销 → 下一次列表即失效。
        execute(
            &mut session,
            "app.pluginGrant",
            serde_json::json!({ "pluginId": "com.example.plugin", "capability": "fs-read" }),
            &ctx,
        )
        .unwrap();
        let list = execute(&mut session, "app.pluginList", serde_json::json!({}), &ctx).unwrap();
        assert_eq!(list[0]["effective"], serde_json::json!(["fs-read"]));
        execute(
            &mut session,
            "app.pluginRevoke",
            serde_json::json!({ "pluginId": "com.example.plugin", "capability": "fs-read" }),
            &ctx,
        )
        .unwrap();
        let list = execute(&mut session, "app.pluginList", serde_json::json!({}), &ctx).unwrap();
        assert_eq!(list[0]["effective"], serde_json::json!([]));

        // 停用：写回 iris.yaml，其余内容按原字节保留。
        std::fs::write(
            root.join("iris.yaml"),
            "dialect: 1\nplugins:\n  enabled: [com.example.plugin] # 备注\nunknown: keep\n",
        )
        .unwrap();
        execute(
            &mut session,
            "app.pluginSetEnabled",
            serde_json::json!({ "pluginId": "com.example.plugin", "enabled": false }),
            &ctx,
        )
        .unwrap();
        let yaml = std::fs::read_to_string(root.join("iris.yaml")).unwrap();
        assert!(yaml.contains("# 备注"), "注释必须保留：{yaml}");
        assert!(yaml.contains("unknown: keep"), "未知键必须保留：{yaml}");
        assert!(yaml.contains("enabled: []"), "{yaml}");
        let list = execute(&mut session, "app.pluginList", serde_json::json!({}), &ctx).unwrap();
        assert_eq!(list[0]["enabled"], false);

        // 未知能力 / 未知插件 / 非法 ID 一律拒绝。
        let err = execute(
            &mut session,
            "app.pluginGrant",
            serde_json::json!({ "pluginId": "com.example.plugin", "capability": "fs_read" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidParams));
        let err = execute(
            &mut session,
            "app.pluginGrant",
            serde_json::json!({ "pluginId": "com.nope.nope", "capability": "fs-read" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::NotFound));
        let err = execute(
            &mut session,
            "app.pluginSetEnabled",
            serde_json::json!({ "pluginId": "not-an-id", "enabled": true }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidParams));

        let _ = std::fs::remove_dir_all(&root);
    }

    /// M6-8D：创建类写命令对插件开放（FsWrite）且写入者记 `Actor::Plugin`。
    #[test]
    fn plugin_can_create_doc_with_fs_write_and_is_denied_without_it() {
        let (root, app_data) = plugin_vault("d8-write", GOOD_MANIFEST);
        let store = crate::plugin::grants::GrantStore::new(&app_data);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({});

        // 只有 FsRead：写命令被拒（能力不足），且不产生副作用。
        store
            .grant(&root, "com.example.plugin", Capability::FsRead)
            .unwrap();
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "doc.create",
            serde_json::json!({ "folder": "", "name": "来自插件.md", "content": "hi" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            CoreError::PluginAccessDenied {
                reason: PluginDenyReason::CapabilityNotGranted,
                ref capabilities,
                ..
            } if capabilities == &vec![Capability::FsWrite]
        ));
        assert!(!root.join("来自插件.md").exists(), "越权命令不得产生副作用");

        // 加 FsWrite：创建成功（无 UI 上下文也可用）。
        store
            .grant(&root, "com.example.plugin", Capability::FsWrite)
            .unwrap();
        let value = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "doc.create",
            serde_json::json!({ "folder": "", "name": "来自插件.md", "content": "hi" }),
            &ctx,
        )
        .unwrap();
        assert_eq!(value["rel_path"], "来自插件.md");
        assert!(root.join("来自插件.md").is_file());
        assert_eq!(
            std::fs::read_to_string(root.join("来自插件.md")).unwrap(),
            "hi"
        );

        // 视图的创建 / 加行同样按 fs-write 开放（视图必须位于已存在的文件夹）。
        std::fs::create_dir_all(root.join("views")).unwrap();
        let v = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "view.create",
            serde_json::json!({ "folder": "views", "name": "插件视图" }),
            &ctx,
        )
        .unwrap();
        assert!(v["rel_path"].as_str().unwrap().ends_with(".md"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// M6-8D：UI 上下文命令（when 需要 HasDoc）仍宿主专属。
    #[test]
    fn plugin_cannot_call_ui_context_commands() {
        let (root, app_data) = plugin_vault("d8-ui", GOOD_MANIFEST);
        let store = crate::plugin::grants::GrantStore::new(&app_data);
        store
            .grant(&root, "com.example.plugin", Capability::FsRead)
            .unwrap();
        store
            .grant(&root, "com.example.plugin", Capability::FsWrite)
            .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        for (id, params) in [
            (
                "doc.rename",
                serde_json::json!({ "path": "a.md", "newName": "b" }),
            ),
            (
                "doc.move",
                serde_json::json!({ "path": "a.md", "newFolder": "" }),
            ),
            ("editor.toggleSource", serde_json::json!({})),
            (
                "link.insert",
                serde_json::json!({ "sourceDoc": "a.md", "targetDoc": "a.md" }),
            ),
            ("table.deleteRow", serde_json::json!({})),
        ] {
            let err = execute_for_plugin_id(
                &mut session,
                "com.example.plugin",
                Some(&app_data),
                id,
                params,
                &serde_json::json!({ "hasDoc": true }),
            )
            .unwrap_err();
            assert!(
                matches!(
                    err,
                    CoreError::PluginAccessDenied {
                        reason: PluginDenyReason::CommandNotExposed,
                        ..
                    }
                ),
                "{id} 应保持宿主专属（CommandNotExposed）：{err:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// M6-8D：长任务对插件开放，但不能走锁内同步入口（须走 IPC 的锁外分派）。
    #[test]
    fn plugin_long_running_call_is_refused_by_the_in_lock_entry() {
        let (root, app_data) = plugin_vault("d8-long", GOOD_MANIFEST);
        let store = crate::plugin::grants::GrantStore::new(&app_data);
        for cap in [Capability::FsRead, Capability::FsWrite] {
            store.grant(&root, "com.example.plugin", cap).unwrap();
        }
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "export.docx",
            serde_json::json!({ "doc": "a.md", "dest": "/tmp/never.docx" }),
            &serde_json::json!({}),
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::Internal(_)), "{err:?}");
        assert!(err.to_string().contains("锁外分派"), "{err}");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// M6-8 复核：被跨插件冲突「拒绝加载」的插件，网关现场准入同样拒绝（同一条准入路径）。
    #[test]
    fn plugin_refused_by_cross_plugin_conflict_cannot_use_the_gateway() {
        let (root, app_data) = plugin_vault(
            "review-conflict",
            r#"{"id":"com.example.plugin","apiVersion":1,"entry":"entry.js","permissions":["fs-write"],"commands":[{"id":"com.example.plugin.sub.shared"}]}"#,
        );
        let other = root.join("plugins").join("com.example.plugin.sub");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("entry.js"), "// noop\n").unwrap();
        std::fs::write(
            other.join("manifest.json"),
            r#"{"id":"com.example.plugin.sub","apiVersion":1,"entry":"entry.js","permissions":["fs-write"],"commands":[{"id":"com.example.plugin.sub.shared"}]}"#,
        )
        .unwrap();
        let _ = std::fs::write(
            root.join("iris.yaml"),
            "plugins:\n  enabled: [com.example.plugin, com.example.plugin.sub]\n",
        );
        let store = crate::plugin::grants::GrantStore::new(&app_data);
        store
            .grant(&root, "com.example.plugin.sub", Capability::FsWrite)
            .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin.sub",
            Some(&app_data),
            "doc.create",
            serde_json::json!({ "folder": "", "name": "by-refused.md", "content": "" }),
            &serde_json::json!({}),
        )
        .unwrap_err();
        assert!(
            matches!(
                err,
                CoreError::PluginAccessDenied {
                    reason: PluginDenyReason::NotAdmitted,
                    ..
                }
            ),
            "{err:?}"
        );
        assert!(
            !root.join("by-refused.md").exists(),
            "被拒插件不得产生副作用"
        );
        // 快照与列表口径一致：只有先到者算已准入。
        let snap = crate::plugin::admission_snapshot(&root, Some(&app_data));
        assert_eq!(snap.admitted_plugin_ids, vec!["com.example.plugin"]);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// 非法插件 ID（含路径段）在任何读盘之前被拒。
    #[test]
    fn malformed_plugin_id_is_refused_before_any_io() {
        let (root, app_data) = plugin_vault("review-bad-id", GOOD_MANIFEST);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        for bad in ["../../etc", "com/example/plugin", "a..b"] {
            let err = execute_for_plugin_id(
                &mut session,
                bad,
                Some(&app_data),
                "doc.create",
                serde_json::json!({ "folder": "", "name": "x.md" }),
                &serde_json::json!({}),
            )
            .unwrap_err();
            assert!(
                matches!(
                    err,
                    CoreError::PluginAccessDenied {
                        reason: PluginDenyReason::NotAdmitted,
                        ..
                    }
                ),
                "{bad}: {err:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// 指向 vault 外的符号链接插件目录：网关准入与 `discover` 同口径（不认）。
    #[cfg(unix)]
    #[test]
    fn symlinked_plugin_dir_is_not_admitted_at_the_gateway() {
        let (root, app_data) = plugin_vault("review-symlink", GOOD_MANIFEST);
        let real = root.join("plugins").join("com.example.plugin");
        let outside = app_data.join("outside-plugin");
        std::fs::rename(&real, &outside).unwrap();
        std::os::unix::fs::symlink(&outside, &real).unwrap();
        let store = crate::plugin::grants::GrantStore::new(&app_data);
        store
            .grant(&root, "com.example.plugin", Capability::FsWrite)
            .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "doc.create",
            serde_json::json!({ "folder": "", "name": "x.md" }),
            &serde_json::json!({}),
        )
        .unwrap_err();
        assert!(
            matches!(
                err,
                CoreError::PluginAccessDenied {
                    reason: PluginDenyReason::NotAdmitted,
                    ..
                }
            ),
            "{err:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// `plugins/` 是插件数据目录：文档命令（宿主与插件）不得在其中建、改、删 `.md`，
    /// 否则写后立即索引会把插件数据带进搜索与反链（`plugins.md` §4）。
    #[test]
    fn document_commands_cannot_touch_the_plugins_dir() {
        let (root, app_data) = plugin_vault("review-plugins-write", GOOD_MANIFEST);
        let store = crate::plugin::grants::GrantStore::new(&app_data);
        store
            .grant(&root, "com.example.plugin", Capability::FsWrite)
            .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({});
        for folder in [
            "plugins/com.example.plugin",
            "Plugins/com.example.plugin",
            "plugins",
        ] {
            for plugin in [Some("com.example.plugin"), None] {
                let err = match plugin {
                    Some(id) => execute_for_plugin_id(
                        &mut session,
                        id,
                        Some(&app_data),
                        "doc.create",
                        serde_json::json!({ "folder": folder, "name": "leak.md", "content": "" }),
                        &ctx,
                    )
                    .unwrap_err(),
                    None => execute(
                        &mut session,
                        "doc.create",
                        serde_json::json!({ "folder": folder, "name": "leak.md", "content": "" }),
                        &ctx,
                    )
                    .unwrap_err(),
                };
                assert!(
                    matches!(err, CoreError::InvalidPath),
                    "{folder} / {plugin:?}: {err:?}"
                );
            }
        }
        // 视图同样不得建进插件目录；删除也不得指向插件目录里的 .md。
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "view.create",
            serde_json::json!({ "folder": "plugins/com.example.plugin", "name": "视图" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidPath), "{err:?}");
        let secret = root
            .join("plugins")
            .join("com.example.plugin")
            .join("secret.md");
        std::fs::write(&secret, "插件私有数据").unwrap();
        let hash = blake3::hash("插件私有数据".as_bytes()).to_hex().to_string();
        let err = execute_for_plugin_id(
            &mut session,
            "com.example.plugin",
            Some(&app_data),
            "doc.delete",
            serde_json::json!({ "path": "plugins/com.example.plugin/secret.md", "expectedHash": hash }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidPath), "{err:?}");
        assert!(secret.is_file(), "插件目录里的文件不得被文档命令删除");
        assert!(!root.join("plugins").join("leak.md").exists());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// 只读 vault（dialect 高于支持版）下 `app.pluginSetEnabled` 是 vault 写命令：`READ_ONLY`。
    #[test]
    fn plugin_set_enabled_respects_the_read_only_gate() {
        let (root, app_data) = plugin_vault("review-readonly", GOOD_MANIFEST);
        std::fs::write(
            root.join("iris.yaml"),
            "dialect: 2\nplugins:\n  enabled: [com.example.plugin]\n",
        )
        .unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let err = execute(
            &mut session,
            "app.pluginSetEnabled",
            serde_json::json!({ "pluginId": "com.example.plugin", "enabled": false }),
            &serde_json::json!({}),
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::ReadOnly(_)), "{err:?}");
        assert!(
            std::fs::read_to_string(root.join("iris.yaml"))
                .unwrap()
                .contains("com.example.plugin"),
            "只读态下 iris.yaml 不得被改写"
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    /// 管理面的前提校验：只能启停真实存在的插件；授权只给已准入且声明了该能力的插件；
    /// 撤销不设前提（撤权永远应当成功）。
    #[test]
    fn plugin_management_commands_reject_ghost_and_undeclared_targets() {
        let (root, app_data) = plugin_vault("review-mgmt", GOOD_MANIFEST);
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let ctx = serde_json::json!({});
        let err = execute(
            &mut session,
            "app.pluginSetEnabled",
            serde_json::json!({ "pluginId": "com.nope.nope", "enabled": true }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::NotFound), "{err:?}");
        assert!(
            !std::fs::read_to_string(root.join("iris.yaml"))
                .unwrap()
                .contains("com.nope.nope"),
            "不存在的插件不得进入 plugins.enabled"
        );

        // 未声明的能力不能授权；已声明的可以；撤销总能执行。授权写在进程级 app data
        // （管理命令用的是宿主初始化的目录），所以用 `app.pluginList` 的 granted 列核对。
        let granted = |session: &mut Session| {
            execute(session, "app.pluginList", serde_json::json!({}), &ctx).unwrap()[0]["granted"]
                .clone()
        };
        let err = execute(
            &mut session,
            "app.pluginGrant",
            serde_json::json!({ "pluginId": "com.example.plugin", "capability": "network" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidParams), "{err:?}");
        assert_eq!(granted(&mut session), serde_json::json!([]));
        execute(
            &mut session,
            "app.pluginGrant",
            serde_json::json!({ "pluginId": "com.example.plugin", "capability": "fs-read" }),
            &ctx,
        )
        .unwrap();
        assert_eq!(granted(&mut session), serde_json::json!(["fs-read"]));

        // manifest 坏掉的插件：不能授权，但撤销不受影响。
        std::fs::write(
            root.join("plugins")
                .join("com.example.plugin")
                .join("manifest.json"),
            "{ not json",
        )
        .unwrap();
        let err = execute(
            &mut session,
            "app.pluginGrant",
            serde_json::json!({ "pluginId": "com.example.plugin", "capability": "fs-read" }),
            &ctx,
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidParams), "{err:?}");
        execute(
            &mut session,
            "app.pluginRevoke",
            serde_json::json!({ "pluginId": "com.example.plugin", "capability": "fs-read" }),
            &ctx,
        )
        .unwrap();
        assert_eq!(granted(&mut session), serde_json::json!([]));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&app_data);
    }

    // ── doc.saveAsset（v0.15.0 阶段 3，commands.md）────────────────────────────

    const ASSET_BYTES: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x01";

    fn asset_b64() -> String {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(ASSET_BYTES)
    }

    #[test]
    fn save_asset_command_is_registered_as_internal_v0_15() {
        let desc = registry()
            .iter()
            .find(|d| d.id == "doc.saveAsset")
            .expect("doc.saveAsset 必须登记");
        assert_eq!(desc.visibility, CommandVisibility::Internal);
        assert_eq!(desc.milestone, "v0.15.0");
        assert_eq!(desc.when, Some(WhenPredicate::HasDoc));
        let names: Vec<&str> = desc.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["doc", "ext", "data"]);
        assert!(desc.params.iter().all(|p| p.required));
        assert!(!desc.cancelable && !desc.long_running);

        // 内部命令对插件不可达（插件入口先按可见性拒绝）。
        let writer = plugin([Capability::FsWrite]);
        let root = temp_root("save-asset-internal");
        std::fs::write(root.join("a.md"), "x").unwrap();
        let mut session = Session::new();
        session.open_vault(root.to_str().unwrap()).unwrap();
        let err = execute_for_plugin(
            &mut session,
            &writer,
            "doc.saveAsset",
            serde_json::json!({ "doc": "a.md", "ext": "png", "data": asset_b64() }),
            &serde_json::json!({ "hasDoc": true }),
        )
        .unwrap_err();
        assert!(
            matches!(err, CoreError::PluginAccessDenied { .. }),
            "{err:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_asset_command_writes_bytes_and_returns_vault_relative_path() {
        let root = temp_root("save-asset-ok");
        std::fs::write(root.join("a.md"), "x").unwrap();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("sub/b.md"), "y").unwrap();
        let mut session = Session::new();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let ctx = serde_json::json!({ "hasDoc": true });

        // vault 根文档 → assets/
        let value = execute(
            &mut session,
            "doc.saveAsset",
            serde_json::json!({ "doc": "a.md", "ext": "png", "data": asset_b64() }),
            &ctx,
        )
        .unwrap();
        let path = value["path"].as_str().unwrap();
        assert!(path.starts_with("assets/"), "{path}");
        assert!(path.ends_with(".png"), "{path}");
        assert_eq!(std::fs::read(root.join(path)).unwrap(), ASSET_BYTES);

        // 嵌套文档 → 同级 assets/
        let value = execute(
            &mut session,
            "doc.saveAsset",
            serde_json::json!({ "doc": "sub/b.md", "ext": "jpeg", "data": asset_b64() }),
            &ctx,
        )
        .unwrap();
        let path = value["path"].as_str().unwrap();
        assert!(path.starts_with("sub/assets/"), "{path}");
        assert!(path.ends_with(".jpeg"), "{path}");
        assert_eq!(std::fs::read(root.join(path)).unwrap(), ASSET_BYTES);

        // 扩展名白名单的其余成员都可用
        for ext in ["jpg", "gif", "webp"] {
            let value = execute(
                &mut session,
                "doc.saveAsset",
                serde_json::json!({ "doc": "a.md", "ext": ext, "data": asset_b64() }),
                &ctx,
            )
            .unwrap();
            assert!(
                value["path"]
                    .as_str()
                    .unwrap()
                    .ends_with(&format!(".{ext}"))
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_asset_command_validates_params_and_paths() {
        let root = temp_root("save-asset-errors");
        std::fs::write(root.join("a.md"), "x").unwrap();
        let mut session = Session::new();
        execute(
            &mut session,
            "app.openVault",
            serde_json::json!({ "path": root.to_str().unwrap() }),
            &Value::Null,
        )
        .unwrap();
        let ctx = serde_json::json!({ "hasDoc": true });
        let cases: Vec<(Value, &str)> = vec![
            (
                serde_json::json!({ "doc": "a.md", "ext": "exe", "data": asset_b64() }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "a.md", "ext": "PNG", "data": asset_b64() }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "a.md", "ext": "png", "data": "not base64!!" }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "a.md", "ext": "png", "data": "data:image/png;base64,AAAA" }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "a.md", "ext": "png", "data": "" }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "a.md", "ext": "png", "data": 123 }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "a.md", "ext": "png" }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "a.md", "data": asset_b64() }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "ext": "png", "data": asset_b64() }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "a.txt", "ext": "png", "data": asset_b64() }),
                "INVALID_PARAMS",
            ),
            (
                serde_json::json!({ "doc": "nope.md", "ext": "png", "data": asset_b64() }),
                "DOC_NOT_FOUND",
            ),
            (
                serde_json::json!({ "doc": "../escape.md", "ext": "png", "data": asset_b64() }),
                "INVALID_PATH",
            ),
            (
                serde_json::json!({ "doc": "sub/../a.md", "ext": "png", "data": asset_b64() }),
                "INVALID_PATH",
            ),
        ];
        for (params, code) in cases {
            let err = execute(&mut session, "doc.saveAsset", params.clone(), &ctx).unwrap_err();
            assert_eq!(err.code(), code, "{params}");
        }
        // 无活动文档上下文 → UNAVAILABLE（HasDoc 谓词不满足）
        let err = execute(
            &mut session,
            "doc.saveAsset",
            serde_json::json!({ "doc": "a.md", "ext": "png", "data": asset_b64() }),
            &Value::Null,
        )
        .unwrap_err();
        assert_eq!(err.code(), "UNAVAILABLE");
        // 失败不得留下任何附件目录或文件
        let assets = root.join("assets");
        let count = std::fs::read_dir(&assets)
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        assert_eq!(count, 0, "参数/路径失败不得留下附件");
        let _ = std::fs::remove_dir_all(&root);
    }
}
