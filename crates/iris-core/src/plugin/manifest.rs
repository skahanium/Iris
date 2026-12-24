//! 插件 manifest：解析、静态校验与原子准入（契约见 `docs/plugins.md` §1）。
//!
//! 本模块只做**静态准入**：不加载代码、不执行插件、不注册任何贡献。
//! 原子性按插件计——一个插件的任一错误整插件拒绝，不留半加载状态。

use std::collections::{BTreeSet, HashSet};
use std::path::{Component, Path};

use serde::Deserialize;

use crate::event::KERNEL_EVENT_NAMES;
use crate::model::Capability;
use crate::plugin::{HOST_SLOTS, PLUGIN_DIR};

/// manifest 文件名（相对 `plugins/<id>/`）。
pub const MANIFEST_FILE: &str = "manifest.json";

/// 当前唯一支持的 `apiVersion`。
pub const API_VERSION: u32 = 1;

/// manifest 的解析 / 校验错误：出现即**整插件拒绝**。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    /// 读不到 manifest（目录存在但没有清单文件）。
    Missing,
    /// 读盘失败。
    Io(String),
    /// JSON 解析失败。
    Json(String),
    /// 出现未登记字段（顶层或声明项内）。
    UnknownField(String),
    /// `id` 不是合法插件 ID，或与目录名不一致。
    InvalidId(String),
    /// `apiVersion` 不是 1。
    ApiVersion(u64),
    /// `entry` 非法（逃逸、绝对路径、符号链接、缺失、扩展名不符）。
    InvalidEntry(String),
    /// `permissions` / `requires` 出现未知能力值。
    UnknownPermission(String),
    /// 声明项 ID 未落在 `<pluginId>.` 之下。
    UnprefixedId { kind: &'static str, id: String },
    /// 声明项内容非法（空 info / 未知 match / 空 requires / 未知插槽 / 未知事件）。
    InvalidDeclaration { kind: &'static str, detail: String },
    /// 与宿主内建项冲突（命令 ID、渲染器匹配集合）。
    HostConflict { kind: &'static str, id: String },
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(f, "缺少 {MANIFEST_FILE}"),
            Self::Io(e) => write!(f, "读取失败：{e}"),
            Self::Json(e) => write!(f, "JSON 非法：{e}"),
            Self::UnknownField(name) => write!(f, "未登记字段 `{name}`"),
            Self::InvalidId(id) => write!(f, "插件 ID 非法或与目录名不一致：`{id}`"),
            Self::ApiVersion(v) => write!(f, "apiVersion 必须为 {API_VERSION}，实际为 {v}"),
            Self::InvalidEntry(e) => write!(f, "entry 非法：{e}"),
            Self::UnknownPermission(p) => write!(f, "未知能力值 `{p}`"),
            Self::UnprefixedId { kind, id } => write!(f, "{kind} ID 未落在插件命名空间下：`{id}`"),
            Self::InvalidDeclaration { kind, detail } => write!(f, "{kind} 声明非法：{detail}"),
            Self::HostConflict { kind, id } => write!(f, "与宿主内建{kind}冲突：`{id}`"),
        }
    }
}

/// 渲染器匹配方式（与外壳围栏注册表同口径）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererMatch {
    Exact,
    Prefix,
}

/// 校验后的渲染器声明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererDecl {
    pub id: String,
    pub info: String,
    pub match_: RendererMatch,
    pub case_sensitive: bool,
    pub requires: BTreeSet<Capability>,
}

/// 校验后的插槽贡献声明（M6-8G：`label` / `icon` 是声明式描述，布局仍由宿主决定）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotDecl {
    pub contribution_id: String,
    pub slot: String,
    pub label: String,
    /// 宿主图标 token（白名单见 [`SLOT_ICONS`]）；`None` = 无图标。
    pub icon: Option<String>,
}

/// 宿主可用的插槽图标 token 白名单（`plugins.md` §6）。
pub const SLOT_ICONS: &[&str] = &["gear", "info", "warning", "check", "clock", "link"];

/// 校验后的 manifest（只含契约登记的字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub api_version: u32,
    pub entry: String,
    pub permissions: BTreeSet<Capability>,
    /// `network` 能力的域名上限（M6-8F，plugins.md §1）：精确主机名，已去重；
    /// 为空表示即使授权了 `network` 也没有任何可访问域名（fail-closed）。
    pub network_allow: Vec<String>,
    pub commands: Vec<String>,
    pub renderers: Vec<RendererDecl>,
    pub slots: Vec<SlotDecl>,
    pub events: Vec<String>,
}

/// 一个被拒绝的插件及其原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub plugin_id: String,
    pub reason: String,
}

/// 一次静态准入的结果：admitted 与 refused 互不重叠。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Admission {
    pub admitted: Vec<PluginManifest>,
    pub refused: Vec<Refusal>,
}

/// 宿主内建围栏渲染器（spec §2.7.2：`iris` 全等、`mermaid` 前缀）。
struct BuiltinRenderer {
    info: &'static str,
    prefix: bool,
    case_sensitive: bool,
}

const BUILTIN_RENDERERS: &[BuiltinRenderer] = &[
    BuiltinRenderer {
        info: "iris",
        prefix: false,
        case_sensitive: true,
    },
    BuiltinRenderer {
        info: "mermaid",
        prefix: true,
        case_sensitive: false,
    },
];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    id: String,
    #[serde(rename = "apiVersion")]
    api_version: u64,
    entry: String,
    #[serde(default)]
    permissions: Vec<String>,
    /// M6-8F：精确域名上限（缺省空数组）。
    #[serde(default, rename = "networkAllow")]
    network_allow: Vec<String>,
    #[serde(default)]
    commands: Vec<RawCommand>,
    #[serde(default)]
    renderers: Vec<RawRenderer>,
    #[serde(default)]
    slots: Vec<RawSlot>,
    #[serde(default)]
    events: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCommand {
    id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRenderer {
    id: String,
    info: String,
    #[serde(rename = "match")]
    match_: String,
    #[serde(rename = "caseSensitive")]
    case_sensitive: bool,
    requires: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSlot {
    #[serde(rename = "contributionId")]
    contribution_id: String,
    slot: String,
    /// 1–40 字符、无控制字符（M6-8G）。
    label: String,
    /// 宿主图标 token；缺席 / `null` = 无图标。
    #[serde(default)]
    icon: Option<String>,
}

/// 解析并校验单个插件（不含跨插件冲突检查）。
///
/// `plugin_dir` 必须是 `plugins/<id>/`；manifest 的 `id` 必须与目录名一致。
pub fn load_manifest(plugin_dir: &Path, dir_name: &str) -> Result<PluginManifest, ManifestError> {
    let path = plugin_dir.join(MANIFEST_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(ManifestError::Missing),
        Err(e) => return Err(ManifestError::Io(e.to_string())),
    };
    let raw: RawManifest =
        serde_json::from_str(&text).map_err(|e| classify_json_error(&e.to_string()))?;

    if !crate::commands::is_valid_command_id(&raw.id) || raw.id != dir_name {
        return Err(ManifestError::InvalidId(raw.id));
    }
    if raw.api_version != u64::from(API_VERSION) {
        return Err(ManifestError::ApiVersion(raw.api_version));
    }
    validate_entry(plugin_dir, &raw.entry)?;

    let mut permissions = BTreeSet::new();
    for p in &raw.permissions {
        permissions.insert(parse_capability(p)?);
    }

    let network_allow = validate_network_allow(&raw.network_allow, &permissions)?;

    let prefix = format!("{}.", raw.id);
    let mut commands = Vec::new();
    let mut seen_commands = HashSet::new();
    for c in &raw.commands {
        if !c.id.starts_with(&prefix) || !crate::commands::is_valid_command_id(&c.id) {
            return Err(ManifestError::UnprefixedId {
                kind: "命令",
                id: c.id.clone(),
            });
        }
        if crate::commands::registry().iter().any(|d| d.id == c.id) {
            return Err(ManifestError::HostConflict {
                kind: "命令",
                id: c.id.clone(),
            });
        }
        if !seen_commands.insert(c.id.clone()) {
            return Err(ManifestError::InvalidDeclaration {
                kind: "命令",
                detail: format!("重复声明 `{}`", c.id),
            });
        }
        commands.push(c.id.clone());
    }

    let mut renderers = Vec::new();
    let mut seen_renderers = HashSet::new();
    for r in &raw.renderers {
        if !r.id.starts_with(&prefix) || !crate::commands::is_valid_command_id(&r.id) {
            return Err(ManifestError::UnprefixedId {
                kind: "渲染器",
                id: r.id.clone(),
            });
        }
        let info = r.info.trim();
        if info.is_empty() {
            return Err(ManifestError::InvalidDeclaration {
                kind: "渲染器",
                detail: "info 为空".into(),
            });
        }
        let match_ = match r.match_.as_str() {
            "exact" => RendererMatch::Exact,
            "prefix" => RendererMatch::Prefix,
            other => {
                return Err(ManifestError::InvalidDeclaration {
                    kind: "渲染器",
                    detail: format!("未知 match `{other}`"),
                });
            }
        };
        if r.requires.is_empty() {
            return Err(ManifestError::InvalidDeclaration {
                kind: "渲染器",
                detail: "requires 不能为空（零能力贡献一律拒绝）".into(),
            });
        }
        let mut requires = BTreeSet::new();
        for p in &r.requires {
            requires.insert(parse_capability(p)?);
        }
        // M6-8G：`requires` 必须 ⊆ `permissions`，且必须含 `editor:decorate`
        // （`editor:decorate` 只授予围栏渲染器；零能力 / 越界声明一律拒绝）。
        if let Some(bad) = requires.iter().find(|c| !permissions.contains(c)) {
            return Err(ManifestError::InvalidDeclaration {
                kind: "渲染器",
                detail: format!(
                    "requires 含 `{}` 但 permissions 未声明",
                    capability_wire(*bad)
                ),
            });
        }
        if !requires.contains(&Capability::EditorDecorate) {
            return Err(ManifestError::InvalidDeclaration {
                kind: "渲染器",
                detail: "requires 必须含 `editor:decorate`（该能力只限围栏渲染器）".into(),
            });
        }
        if !seen_renderers.insert(r.id.clone()) {
            return Err(ManifestError::InvalidDeclaration {
                kind: "渲染器",
                detail: format!("重复声明 `{}`", r.id),
            });
        }
        for builtin in BUILTIN_RENDERERS {
            if renders_overlap(
                info,
                match_ == RendererMatch::Prefix,
                r.case_sensitive,
                builtin.info,
                builtin.prefix,
                builtin.case_sensitive,
            ) {
                return Err(ManifestError::HostConflict {
                    kind: "渲染器",
                    id: info.to_string(),
                });
            }
        }
        renderers.push(RendererDecl {
            id: r.id.clone(),
            info: info.to_string(),
            match_,
            case_sensitive: r.case_sensitive,
            requires,
        });
    }

    let mut slots = Vec::new();
    let mut seen_slots = HashSet::new();
    for s in &raw.slots {
        if !s.contribution_id.starts_with(&prefix)
            || !crate::commands::is_valid_command_id(&s.contribution_id)
        {
            return Err(ManifestError::UnprefixedId {
                kind: "插槽贡献",
                id: s.contribution_id.clone(),
            });
        }
        if !HOST_SLOTS.contains(&s.slot.as_str()) {
            return Err(ManifestError::InvalidDeclaration {
                kind: "插槽",
                detail: format!("未知插槽 `{}`（插槽只由宿主命名）", s.slot),
            });
        }
        if !seen_slots.insert(s.contribution_id.clone()) {
            return Err(ManifestError::InvalidDeclaration {
                kind: "插槽",
                detail: format!("重复声明 `{}`", s.contribution_id),
            });
        }
        // M6-8G：`label` 1–40 字符、无控制字符；`icon` 必须取自宿主 token 白名单。
        if s.label.is_empty()
            || s.label.chars().count() > 40
            || s.label.chars().any(|c| c.is_control())
        {
            return Err(ManifestError::InvalidDeclaration {
                kind: "插槽",
                detail: "label 必须是 1–40 个字符、不含控制字符".into(),
            });
        }
        if let Some(icon) = &s.icon
            && !SLOT_ICONS.contains(&icon.as_str())
        {
            return Err(ManifestError::InvalidDeclaration {
                kind: "插槽",
                detail: format!("icon `{icon}` 不在宿主 token 白名单"),
            });
        }
        slots.push(SlotDecl {
            contribution_id: s.contribution_id.clone(),
            slot: s.slot.clone(),
            label: s.label.clone(),
            icon: s.icon.clone(),
        });
    }
    // M6-8G：声明任何插槽即要求 `permissions` 含 `ui:slot`（同 `networkAllow` ⊆ `network`）。
    if !slots.is_empty() && !permissions.contains(&Capability::UiSlot) {
        return Err(ManifestError::InvalidDeclaration {
            kind: "插槽",
            detail: "声明了插槽贡献但 permissions 未含 `ui:slot`".into(),
        });
    }

    let mut events = Vec::new();
    for e in &raw.events {
        if !KERNEL_EVENT_NAMES.contains(&e.as_str()) {
            return Err(ManifestError::InvalidDeclaration {
                kind: "事件",
                detail: format!("未知事件 `{e}`（只能订阅内核已有事件）"),
            });
        }
        if events.contains(e) {
            return Err(ManifestError::InvalidDeclaration {
                kind: "事件",
                detail: format!("重复订阅 `{e}`"),
            });
        }
        events.push(e.clone());
    }

    Ok(PluginManifest {
        id: raw.id,
        api_version: API_VERSION,
        entry: raw.entry,
        permissions,
        network_allow,
        commands,
        renderers,
        slots,
        events,
    })
}

/// 校验 `networkAllow`（M6-8F，plugins.md §1）：每项是**精确主机名**，非空时 `permissions`
/// 必须含 `network`；重复项去重。非法即整插件拒绝（原子准入）。
fn validate_network_allow(
    raw: &[String],
    permissions: &BTreeSet<Capability>,
) -> Result<Vec<String>, ManifestError> {
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    for host in raw {
        validate_network_host(host).map_err(|detail| ManifestError::InvalidDeclaration {
            kind: "networkAllow",
            detail,
        })?;
        if !out.iter().any(|h| h == host) {
            out.push(host.clone());
        }
    }
    if !out.is_empty() && !permissions.contains(&Capability::Network) {
        return Err(ManifestError::InvalidDeclaration {
            kind: "networkAllow",
            detail: "声明了域名白名单但 permissions 未含 `network`".to_string(),
        });
    }
    Ok(out)
}

/// 单条白名单主机名校验：小写 ASCII、标签 1–63 字符 `[a-z0-9-]`（不以 `-` 开头 / 结尾）、
/// 总长 ≤253、允许 `xn--` punycode 标签；不得是 IP 字面量（末段全数字即拒）、不得含端口 /
/// 路径 / scheme / userinfo / 通配符（字符集已排除）。
fn validate_network_host(host: &str) -> Result<(), String> {
    if host.is_empty() {
        return Err("空主机名".to_string());
    }
    if host.len() > 253 {
        return Err(format!("主机名超过 253 字节：`{host}`"));
    }
    if !host
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
    {
        return Err(format!(
            "主机名只能是小写 ASCII 字母、数字、`-` 与 `.`（不得含端口 / 路径 / scheme / 通配符 / 大写）：`{host}`"
        ));
    }
    let labels: Vec<&str> = host.split('.').collect();
    for label in &labels {
        if label.is_empty() || label.len() > 63 {
            return Err(format!("标签为空或超过 63 字节：`{host}`"));
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(format!("标签不得以 `-` 开头或结尾：`{host}`"));
        }
    }
    // 末段全数字 = IPv4 字面量或数字 TLD（RFC 1123 不允许），一律拒绝。
    if labels
        .last()
        .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(format!(
            "末段不得全为数字（IP 字面量 / 数字 TLD）：`{host}`"
        ));
    }
    Ok(())
}

/// 列出 `plugins/` 下的候选插件目录名（升序；不存在的目录返回空）。
pub fn discover(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root.join(PLUGIN_DIR)) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    ids.sort();
    ids
}

/// 对 vault 内全部候选插件做静态准入：单插件原子 + 跨插件冲突（按 ID 升序，先到先得）。
pub fn admit_all(root: &Path) -> Admission {
    let mut admission = Admission::default();
    let mut taken_commands: HashSet<String> = HashSet::new();
    let mut taken_renderers: Vec<RendererDecl> = Vec::new();
    let mut taken_slots: HashSet<String> = HashSet::new();

    for id in discover(root) {
        let dir = root.join(PLUGIN_DIR).join(&id);
        let manifest = match load_manifest(&dir, &id) {
            Ok(m) => m,
            Err(e) => {
                admission.refused.push(Refusal {
                    plugin_id: id,
                    reason: e.to_string(),
                });
                continue;
            }
        };
        if let Some(conflict) =
            cross_plugin_conflict(&manifest, &taken_commands, &taken_renderers, &taken_slots)
        {
            admission.refused.push(Refusal {
                plugin_id: id,
                reason: conflict,
            });
            continue;
        }
        for c in &manifest.commands {
            taken_commands.insert(c.clone());
        }
        for r in &manifest.renderers {
            taken_renderers.push(r.clone());
        }
        for s in &manifest.slots {
            taken_slots.insert(s.contribution_id.clone());
        }
        admission.admitted.push(manifest);
    }
    admission
}

fn cross_plugin_conflict(
    manifest: &PluginManifest,
    taken_commands: &HashSet<String>,
    taken_renderers: &[RendererDecl],
    taken_slots: &HashSet<String>,
) -> Option<String> {
    for c in &manifest.commands {
        if taken_commands.contains(c) {
            return Some(format!("命令 ID 与已准入插件冲突：`{c}`"));
        }
    }
    for r in &manifest.renderers {
        if taken_renderers.iter().any(|t| t.id == r.id) {
            return Some(format!("渲染器 ID 与已准入插件冲突：`{}`", r.id));
        }
        for t in taken_renderers {
            if renders_overlap(
                &r.info,
                r.match_ == RendererMatch::Prefix,
                r.case_sensitive,
                &t.info,
                t.match_ == RendererMatch::Prefix,
                t.case_sensitive,
            ) {
                return Some(format!(
                    "渲染器匹配集合与已准入插件相交：`{}` / `{}`",
                    r.info, t.info
                ));
            }
        }
    }
    for s in &manifest.slots {
        if taken_slots.contains(&s.contribution_id) {
            return Some(format!(
                "插槽贡献 ID 与已准入插件冲突：`{}`",
                s.contribution_id
            ));
        }
    }
    None
}

fn classify_json_error(msg: &str) -> ManifestError {
    if msg.contains("unknown field") {
        ManifestError::UnknownField(msg.to_string())
    } else {
        ManifestError::Json(msg.to_string())
    }
}

fn validate_entry(plugin_dir: &Path, entry: &str) -> Result<(), ManifestError> {
    if entry.is_empty() {
        return Err(ManifestError::InvalidEntry("为空".into()));
    }
    let path = Path::new(entry);
    if path.is_absolute() || entry.contains('\\') {
        return Err(ManifestError::InvalidEntry(format!(
            "必须是相对路径：`{entry}`"
        )));
    }
    for comp in path.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(ManifestError::InvalidEntry(format!(
                "不得逃逸插件目录：`{entry}`"
            )));
        }
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ext != "js" && ext != "mjs" {
        return Err(ManifestError::InvalidEntry(format!(
            "扩展名必须是 .js / .mjs：`{entry}`"
        )));
    }
    let target = plugin_dir.join(path);
    let meta = std::fs::symlink_metadata(&target)
        .map_err(|e| ManifestError::InvalidEntry(format!("不存在或不可读：{e}")))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(ManifestError::InvalidEntry(format!(
            "必须是普通文件且不是符号链接：`{entry}`"
        )));
    }
    let canon_dir = plugin_dir
        .canonicalize()
        .map_err(|e| ManifestError::InvalidEntry(format!("插件目录不可读：{e}")))?;
    let canon = target
        .canonicalize()
        .map_err(|e| ManifestError::InvalidEntry(format!("entry 不可解析：{e}")))?;
    if !canon.starts_with(&canon_dir) {
        return Err(ManifestError::InvalidEntry(format!(
            "解析后逃逸插件目录：`{entry}`"
        )));
    }
    Ok(())
}

/// 能力 wire 名 → `Capability`（`Capability` 只有序列化，没有反序列化）。
pub fn parse_capability(wire: &str) -> Result<Capability, ManifestError> {
    match wire {
        "fs-read" => Ok(Capability::FsRead),
        "fs-write" => Ok(Capability::FsWrite),
        "network" => Ok(Capability::Network),
        "ui:slot" => Ok(Capability::UiSlot),
        "editor:decorate" => Ok(Capability::EditorDecorate),
        "secure-storage" => Ok(Capability::SecureStorage),
        other => Err(ManifestError::UnknownPermission(other.to_string())),
    }
}

/// `Capability` → wire 名（与 `#[serde(rename)]` 逐字一致）。
pub fn capability_wire(capability: Capability) -> &'static str {
    match capability {
        Capability::FsRead => "fs-read",
        Capability::FsWrite => "fs-write",
        Capability::Network => "network",
        Capability::UiSlot => "ui:slot",
        Capability::EditorDecorate => "editor:decorate",
        Capability::SecureStorage => "secure-storage",
    }
}

fn renders_overlap(
    a_info: &str,
    a_prefix: bool,
    a_case_sensitive: bool,
    b_info: &str,
    b_prefix: bool,
    b_case_sensitive: bool,
) -> bool {
    let matches = |info: &str, prefix: bool, cs: bool, target: &str| {
        let (i, t) = if cs {
            (info.to_string(), target.to_string())
        } else {
            (info.to_lowercase(), target.to_lowercase())
        };
        if prefix { t.starts_with(&i) } else { i == t }
    };
    matches(a_info, a_prefix, a_case_sensitive, b_info)
        || matches(b_info, b_prefix, b_case_sensitive, a_info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn vault_with_plugin(id: &str, manifest: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "iris-manifest-{}-{}",
            id,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let dir = root.join(PLUGIN_DIR).join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("entry.js"), "// noop\n").unwrap();
        fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
        root
    }

    fn minimal(id: &str) -> String {
        format!(r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["fs-read"]}}"#)
    }

    #[test]
    fn minimal_manifest_is_admitted() {
        let root = vault_with_plugin("com.example.alpha", &minimal("com.example.alpha"));
        let admission = admit_all(&root);
        assert_eq!(admission.admitted.len(), 1, "{:?}", admission.refused);
        assert!(admission.refused.is_empty());
        let m = &admission.admitted[0];
        assert_eq!(m.id, "com.example.alpha");
        assert!(m.permissions.contains(&Capability::FsRead));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn unknown_field_rejects_whole_plugin() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","author":"x"}"#,
        );
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty());
        assert_eq!(admission.refused.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn api_version_must_be_one() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":2,"entry":"entry.js"}"#,
        );
        assert_eq!(admit_all(&root).admitted.len(), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn id_must_match_directory_and_command_id_rules() {
        let root = vault_with_plugin("com.my-plugin.x", &minimal("com.my-plugin.x"));
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty());
        assert!(admission.refused[0].reason.contains("ID"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn unknown_permission_is_rejected() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","permissions":["fs_read"]}"#,
        );
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn entry_must_stay_inside_plugin_dir() {
        let root = vault_with_plugin("com.example.alpha", &minimal("com.example.alpha"));
        let dir = root.join(PLUGIN_DIR).join("com.example.alpha");
        fs::write(
            dir.join(MANIFEST_FILE),
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"../../escape.js"}"#,
        )
        .unwrap();
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn declaration_ids_must_be_namespaced() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","commands":[{"id":"export"}]}"#,
        );
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty());
        assert!(admission.refused[0].reason.contains("命名空间"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn renderer_overlapping_builtin_is_rejected() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","permissions":["editor:decorate"],"renderers":[{"id":"com.example.alpha.chart","info":"mermaid","match":"exact","caseSensitive":false,"requires":["editor:decorate"]}]}"#,
        );
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty());
        assert!(admission.refused[0].reason.contains("冲突"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn empty_requires_is_rejected() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","permissions":["editor:decorate"],"renderers":[{"id":"com.example.alpha.chart","info":"chart","match":"exact","caseSensitive":true,"requires":[]}]}"#,
        );
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn unknown_slot_and_event_are_rejected() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","slots":[{"contributionId":"com.example.alpha.x","slot":"sidebar"}],"events":["nope.event"]}"#,
        );
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_manifest_is_refused_not_ignored() {
        let root = std::env::temp_dir().join(format!(
            "iris-manifest-missing-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join(PLUGIN_DIR).join("com.example.alpha")).unwrap();
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty());
        assert_eq!(admission.refused.len(), 1);
        assert!(admission.refused[0].reason.contains("manifest.json"));
        let _ = fs::remove_dir_all(&root);
    }

    /// 跨插件命令 ID 冲突：两个插件都能各自通过前缀校验（嵌套 ID），后到者被拒。
    /// （旧用例里 beta 声明的是 `com.example.alpha.shared`——先因「不带自身前缀」被拒，
    /// 根本没走到冲突分支。）
    #[test]
    fn cross_plugin_id_conflict_refuses_the_later_one() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","commands":[{"id":"com.example.alpha.beta.shared"}]}"#,
        );
        let beta = root.join(PLUGIN_DIR).join("com.example.alpha.beta");
        fs::create_dir_all(&beta).unwrap();
        fs::write(beta.join("entry.js"), "// noop\n").unwrap();
        fs::write(
            beta.join(MANIFEST_FILE),
            r#"{"id":"com.example.alpha.beta","apiVersion":1,"entry":"entry.js","commands":[{"id":"com.example.alpha.beta.shared"}]}"#,
        )
        .unwrap();
        let admission = admit_all(&root);
        assert_eq!(admission.admitted.len(), 1);
        assert_eq!(admission.admitted[0].id, "com.example.alpha");
        assert_eq!(admission.refused.len(), 1);
        assert_eq!(admission.refused[0].plugin_id, "com.example.alpha.beta");
        assert!(
            admission.refused[0].reason.contains("冲突"),
            "{}",
            admission.refused[0].reason
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// 渲染器匹配集合跨插件相交 → 后到者被拒（`chart` 与前缀匹配 `chart` 相交）。
    #[test]
    fn cross_plugin_renderer_match_overlap_refuses_the_later_one() {
        let renderer = |id: &str, info: &str, prefix: &str| {
            format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["editor:decorate"],"renderers":[{{"id":"{id}.chart","info":"{info}","match":"{prefix}","caseSensitive":true,"requires":["editor:decorate"]}}]}}"#
            )
        };
        let root = vault_with_plugin(
            "com.example.alpha",
            &renderer("com.example.alpha", "chart", "prefix"),
        );
        let beta = root.join(PLUGIN_DIR).join("com.example.beta");
        fs::create_dir_all(&beta).unwrap();
        fs::write(beta.join("entry.js"), "// noop\n").unwrap();
        fs::write(
            beta.join(MANIFEST_FILE),
            renderer("com.example.beta", "chart-extra", "exact"),
        )
        .unwrap();
        let admission = admit_all(&root);
        assert_eq!(admission.admitted.len(), 1);
        assert_eq!(admission.refused.len(), 1, "{:?}", admission.refused);
        assert!(
            admission.refused[0].reason.contains("相交"),
            "{}",
            admission.refused[0].reason
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// 插槽贡献 ID 跨插件冲突 → 后到者被拒。
    #[test]
    fn cross_plugin_slot_conflict_refuses_the_later_one() {
        let slot = |id: &str, contribution: &str| {
            format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["ui:slot"],"slots":[{{"contributionId":"{contribution}","slot":"statusbar","label":"项"}}]}}"#
            )
        };
        let root = vault_with_plugin(
            "com.example.alpha",
            &slot("com.example.alpha", "com.example.alpha.beta.item"),
        );
        let beta = root.join(PLUGIN_DIR).join("com.example.alpha.beta");
        fs::create_dir_all(&beta).unwrap();
        fs::write(beta.join("entry.js"), "// noop\n").unwrap();
        fs::write(
            beta.join(MANIFEST_FILE),
            slot("com.example.alpha.beta", "com.example.alpha.beta.item"),
        )
        .unwrap();
        let admission = admit_all(&root);
        assert_eq!(admission.admitted.len(), 1);
        assert_eq!(admission.refused.len(), 1, "{:?}", admission.refused);
        assert!(
            admission.refused[0].reason.contains("插槽"),
            "{}",
            admission.refused[0].reason
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// 指向 vault 外的符号链接插件目录不是「vault 内的插件目录」：`discover` 不认。
    #[cfg(unix)]
    #[test]
    fn symlinked_plugin_dir_is_not_discovered() {
        let root = vault_with_plugin("com.example.alpha", &minimal("com.example.alpha"));
        let outside = std::env::temp_dir().join(format!(
            "iris-manifest-outside-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let real = root.join(PLUGIN_DIR).join("com.example.alpha");
        fs::rename(&real, &outside).unwrap();
        std::os::unix::fs::symlink(&outside, &real).unwrap();
        assert!(discover(&root).is_empty(), "符号链接目录不得被发现");
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&outside);
        let _ = fs::remove_dir_all(&root);
    }

    /// M6-8F：`networkAllow` 的形态矩阵与「能力 ∧ 白名单」双闸。
    #[test]
    fn network_allow_accepts_exact_hosts_and_rejects_everything_else() {
        let id = "com.example.alpha";
        // 合法：精确主机名（含 punycode 标签）、去重。
        let root = vault_with_plugin(
            id,
            &format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["network"],"networkAllow":["api.example.com","xn--fiqs8s.example.com","api.example.com"]}}"#
            ),
        );
        let admission = admit_all(&root);
        assert_eq!(admission.admitted.len(), 1, "{:?}", admission.refused);
        assert_eq!(
            admission.admitted[0].network_allow,
            vec![
                "api.example.com".to_string(),
                "xn--fiqs8s.example.com".to_string()
            ],
            "重复项去重且保持声明序"
        );
        let _ = fs::remove_dir_all(&root);

        // 非法形态：整插件拒绝。
        for bad in [
            "*.example.com",
            "API.Example.com",
            "https://api.example.com",
            "api.example.com/v1",
            "api.example.com:443",
            "user@api.example.com",
            "192.0.2.1",
            "1.2.3.4",
            "example.com.",
            ".example.com",
            "api..example.com",
            "-api.example.com",
            "api-.example.com",
            "api.example.123",
            "",
            "exa mple.com",
        ] {
            let root = vault_with_plugin(
                id,
                &format!(
                    r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["network"],"networkAllow":["{bad}"]}}"#
                ),
            );
            let admission = admit_all(&root);
            assert!(
                admission.admitted.is_empty(),
                "{bad} 应被拒绝：{:?}",
                admission.admitted
            );
            assert!(
                admission.refused[0].reason.contains("networkAllow"),
                "{bad}：{}",
                admission.refused[0].reason
            );
            let _ = fs::remove_dir_all(&root);
        }

        // 超长标签 / 超长主机名。
        for bad in [
            format!("{}.example.com", "a".repeat(64)),
            format!("{}.com", "a".repeat(250)),
        ] {
            let root = vault_with_plugin(
                id,
                &format!(
                    r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["network"],"networkAllow":["{bad}"]}}"#
                ),
            );
            assert!(admit_all(&root).admitted.is_empty(), "{bad}");
            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn network_allow_requires_the_network_permission_and_defaults_to_empty() {
        let id = "com.example.alpha";
        // 非空但未声明 `network` 权限 → 整插件拒绝。
        let root = vault_with_plugin(
            id,
            &format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["fs-read"],"networkAllow":["api.example.com"]}}"#
            ),
        );
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty());
        assert!(admission.refused[0].reason.contains("networkAllow"));
        let _ = fs::remove_dir_all(&root);

        // 声明了 `network` 但没有白名单 → 准入通过、白名单为空（网关侧 fail-closed）。
        let root = vault_with_plugin(
            id,
            &format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["network"]}}"#
            ),
        );
        let admission = admit_all(&root);
        assert_eq!(admission.admitted.len(), 1, "{:?}", admission.refused);
        assert!(admission.admitted[0].network_allow.is_empty());
        let _ = fs::remove_dir_all(&root);

        // 缺省字段与空数组等价。
        let root = vault_with_plugin(
            id,
            &format!(
                r#"{{"id":"{id}","apiVersion":1,"entry":"entry.js","permissions":["network"],"networkAllow":[]}}"#
            ),
        );
        assert_eq!(admit_all(&root).admitted.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn capability_wire_names_round_trip() {
        for cap in [
            Capability::FsRead,
            Capability::FsWrite,
            Capability::Network,
            Capability::UiSlot,
            Capability::EditorDecorate,
            Capability::SecureStorage,
        ] {
            assert_eq!(parse_capability(capability_wire(cap)).unwrap(), cap);
        }
        assert!(parse_capability("fs_read").is_err());
    }

    // ── M6-8G：渲染器 / 插槽声明的新校验规则 ──────────────────────────────

    fn slot_manifest(label: &str, icon: Option<&str>, permissions: &str) -> String {
        let icon = icon
            .map(|i| format!(r#","icon":"{i}""#))
            .unwrap_or_default();
        format!(
            r#"{{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","permissions":{permissions},"slots":[{{"contributionId":"com.example.alpha.item","slot":"statusbar","label":"{label}"{icon}}}]}}"#
        )
    }

    fn renderer_manifest(permissions: &str, requires: &str) -> String {
        format!(
            r#"{{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","permissions":{permissions},"renderers":[{{"id":"com.example.alpha.chart","info":"chart","match":"exact","caseSensitive":true,"requires":{requires}}}]}}"#
        )
    }

    #[test]
    fn slot_label_is_validated() {
        let root = vault_with_plugin(
            "com.example.alpha",
            &slot_manifest("", None, r#"["ui:slot"]"#),
        );
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);

        let root = vault_with_plugin(
            "com.example.alpha",
            &slot_manifest(&"x".repeat(41), None, r#"["ui:slot"]"#),
        );
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);

        // 刚好 40 个字符（多字节字符按字符数，不按字节）。
        let root = vault_with_plugin(
            "com.example.alpha",
            &slot_manifest(&"项".repeat(40), None, r#"["ui:slot"]"#),
        );
        assert_eq!(admit_all(&root).admitted.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn slot_label_rejects_control_characters() {
        let root = vault_with_plugin(
            "com.example.alpha",
            &slot_manifest("a\\u0007b", None, r#"["ui:slot"]"#),
        );
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn slot_icon_must_be_a_host_token() {
        let root = vault_with_plugin(
            "com.example.alpha",
            &slot_manifest("项", Some("gear"), r#"["ui:slot"]"#),
        );
        let admission = admit_all(&root);
        assert_eq!(admission.admitted.len(), 1, "{:?}", admission.refused);
        assert_eq!(admission.admitted[0].slots[0].label, "项");
        assert_eq!(admission.admitted[0].slots[0].icon.as_deref(), Some("gear"));
        let _ = fs::remove_dir_all(&root);

        let root = vault_with_plugin(
            "com.example.alpha",
            &slot_manifest("项", Some("rocket"), r#"["ui:slot"]"#),
        );
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn slot_declaration_requires_ui_slot_permission() {
        let root = vault_with_plugin("com.example.alpha", &slot_manifest("项", None, "[]"));
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty());
        assert!(admission.refused[0].reason.contains("ui:slot"));
        let _ = fs::remove_dir_all(&root);

        // 有权限则通过；缺省 icon = None。
        let root = vault_with_plugin(
            "com.example.alpha",
            &slot_manifest("项", None, r#"["ui:slot"]"#),
        );
        let admission = admit_all(&root);
        assert_eq!(admission.admitted.len(), 1, "{:?}", admission.refused);
        assert!(admission.admitted[0].slots[0].icon.is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn renderer_requires_must_be_a_subset_of_permissions() {
        // requires 含未声明的 fs-read → 越界整插件拒绝。
        let root = vault_with_plugin(
            "com.example.alpha",
            &renderer_manifest(r#"["editor:decorate"]"#, r#"["editor:decorate","fs-read"]"#),
        );
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty(), "{:?}", admission.admitted);
        assert!(admission.refused[0].reason.contains("fs-read"));
        let _ = fs::remove_dir_all(&root);

        // 子集成立（都声明）→ 通过。
        let root = vault_with_plugin(
            "com.example.alpha",
            &renderer_manifest(
                r#"["editor:decorate","fs-read"]"#,
                r#"["editor:decorate","fs-read"]"#,
            ),
        );
        assert_eq!(admit_all(&root).admitted.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn renderer_requires_must_include_editor_decorate() {
        let root = vault_with_plugin(
            "com.example.alpha",
            &renderer_manifest(r#"["fs-read"]"#, r#"["fs-read"]"#),
        );
        let admission = admit_all(&root);
        assert!(admission.admitted.is_empty());
        assert!(
            admission.refused[0].reason.contains("editor:decorate"),
            "{}",
            admission.refused[0].reason
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn slot_declaration_requires_label() {
        let root = vault_with_plugin(
            "com.example.alpha",
            r#"{"id":"com.example.alpha","apiVersion":1,"entry":"entry.js","permissions":["ui:slot"],"slots":[{"contributionId":"com.example.alpha.item","slot":"statusbar"}]}"#,
        );
        assert!(admit_all(&root).admitted.is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
