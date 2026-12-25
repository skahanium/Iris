//! 声明式渲染树（M6-8G，`docs/plugins.md` §6「声明式树的形状」）。
//!
//! 插件围栏渲染器的返回值是一棵**有界声明式树**：节点只有 `text` 与 `element` 两种；
//! tag / 属性各有一份白名单，数值上限即契约（本模块常量）。宿主在 IPC 返回前校验一次，
//! 外壳渲染前再按同一套规则校验一次（前端 `src/editor/pluginTree.ts`）——两侧都拒绝
//! 未通过校验的树，任何一侧都不把原始树注入 DOM。
//!
//! 校验以 `serde_json::Value` 为输入，路径（`$.children[2]` 形式）指向首个问题节点。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// 声明式树的最大深度（根 = 1）。
pub const MAX_DEPTH: usize = 8;
/// 整棵树的最大节点数（text + element）。
pub const MAX_NODES: usize = 512;
/// 单个 `text` 节点的最大 UTF-8 字节数。
pub const MAX_TEXT_BYTES: usize = 8 * 1024;
/// 整树 JSON 序列化后的最大字节数。
pub const MAX_TREE_JSON_BYTES: usize = 256 * 1024;
/// 单节点最大属性个数。
pub const MAX_ATTRS: usize = 4;
/// 单个属性值的最大字节数。
pub const MAX_ATTR_VALUE_BYTES: usize = 256;
/// 单节点最大子节点个数。
pub const MAX_CHILDREN: usize = 64;
/// `colspan` / `rowspan` 的取值上限。
pub const MAX_SPAN: u32 = 16;

/// 允许的 tag 白名单（17 个，`plugins.md` §6）。
pub const ALLOWED_TAGS: &[&str] = &[
    "p", "span", "strong", "em", "code", "pre", "a", "ul", "ol", "li", "table", "thead", "tbody",
    "tr", "th", "td", "br",
];

/// 允许的属性白名单（按 tag）。
pub fn attr_allowed(tag: &str, name: &str) -> bool {
    matches!(
        (tag, name),
        ("a", "href")
            | ("a", "title")
            | ("th", "colspan")
            | ("th", "rowspan")
            | ("td", "colspan")
            | ("td", "rowspan")
            | ("code", "lang")
    )
}

/// 树校验的失败种类（映射到 `RENDER_TREE_INVALID` / `RENDER_TOO_LARGE`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeErrorKind {
    Invalid,
    TooLarge,
}

/// 树校验失败：`path` 指向首个问题节点（根为 `$`），`reason` 是短词。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeError {
    pub kind: TreeErrorKind,
    pub path: String,
    pub reason: &'static str,
}

impl std::fmt::Display for TreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "渲染树非法（{}）：{}", self.path, self.reason)
    }
}

fn err(kind: TreeErrorKind, path: &str, reason: &'static str) -> TreeError {
    TreeError {
        kind,
        path: path.to_string(),
        reason,
    }
}

/// 校验后的渲染树（与线上 JSON 同形；外壳类型 `RenderNode` 由 ts-rs 导出）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RenderNode {
    Text {
        value: String,
    },
    Element {
        tag: String,
        #[serde(default)]
        attrs: BTreeMap<String, String>,
        #[serde(default)]
        children: Vec<RenderNode>,
    },
}

/// 校验一棵声明式树；通过返回 `Ok(())`，否则返回首个问题节点的路径 + 原因。
///
/// 输入必须是 JSON 对象（`kind: "text"` 或 `kind: "element"`）；未知字段 / 未知 kind /
/// 未知 tag / 未知属性 / 类型不符 → `Invalid`；超上限 → `TooLarge`（不截断）。
pub fn validate_tree(value: &Value) -> Result<(), TreeError> {
    // 先看整树字节上限（超大的树不做逐节点遍历）。
    let json_len = serde_json::to_string(value)
        .map(|s| s.len())
        .unwrap_or(usize::MAX);
    if json_len > MAX_TREE_JSON_BYTES {
        return Err(err(TreeErrorKind::TooLarge, "$", "tree_too_large"));
    }
    let mut nodes = 0usize;
    let mut failure: Option<TreeError> = None;
    walk(value, "$", 1, &mut nodes, &mut failure);
    match failure {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn walk(
    value: &Value,
    path: &str,
    depth: usize,
    nodes: &mut usize,
    failure: &mut Option<TreeError>,
) {
    if failure.is_some() {
        return;
    }
    if depth > MAX_DEPTH {
        *failure = Some(err(TreeErrorKind::TooLarge, path, "too_deep"));
        return;
    }
    *nodes += 1;
    if *nodes > MAX_NODES {
        *failure = Some(err(TreeErrorKind::TooLarge, path, "too_many_nodes"));
        return;
    }
    let Some(obj) = value.as_object() else {
        *failure = Some(err(TreeErrorKind::Invalid, path, "node_not_object"));
        return;
    };
    let Some(kind) = obj.get("kind").and_then(Value::as_str) else {
        *failure = Some(err(TreeErrorKind::Invalid, path, "missing_kind"));
        return;
    };
    match kind {
        "text" => {
            if obj.len() != 2 || !obj.contains_key("value") {
                *failure = Some(err(TreeErrorKind::Invalid, path, "unexpected_field"));
                return;
            }
            let Some(v) = obj.get("value").and_then(Value::as_str) else {
                *failure = Some(err(TreeErrorKind::Invalid, path, "value_not_string"));
                return;
            };
            if v.len() > MAX_TEXT_BYTES {
                *failure = Some(err(TreeErrorKind::TooLarge, path, "text_too_large"));
            }
        }
        "element" => {
            for key in obj.keys() {
                if !matches!(key.as_str(), "kind" | "tag" | "attrs" | "children") {
                    *failure = Some(err(TreeErrorKind::Invalid, path, "unexpected_field"));
                    return;
                }
            }
            let Some(tag) = obj.get("tag").and_then(Value::as_str) else {
                *failure = Some(err(TreeErrorKind::Invalid, path, "tag_not_string"));
                return;
            };
            if !ALLOWED_TAGS.contains(&tag) {
                *failure = Some(err(TreeErrorKind::Invalid, path, "tag_not_allowed"));
                return;
            }
            if let Some(attrs) = obj.get("attrs") {
                let Some(map) = attrs.as_object() else {
                    *failure = Some(err(TreeErrorKind::Invalid, path, "attrs_not_object"));
                    return;
                };
                if map.len() > MAX_ATTRS {
                    *failure = Some(err(TreeErrorKind::TooLarge, path, "too_many_attrs"));
                    return;
                }
                for (name, val) in map {
                    if !attr_allowed(tag, name) {
                        *failure = Some(err(TreeErrorKind::Invalid, path, "attr_not_allowed"));
                        return;
                    }
                    let Some(s) = val.as_str() else {
                        *failure = Some(err(TreeErrorKind::Invalid, path, "attr_not_string"));
                        return;
                    };
                    if s.len() > MAX_ATTR_VALUE_BYTES {
                        *failure = Some(err(TreeErrorKind::TooLarge, path, "attr_too_large"));
                        return;
                    }
                    if let Err(reason) = check_attr_value(tag, name, s) {
                        *failure = Some(err(TreeErrorKind::Invalid, path, reason));
                        return;
                    }
                }
            }
            if let Some(children) = obj.get("children") {
                let Some(list) = children.as_array() else {
                    *failure = Some(err(TreeErrorKind::Invalid, path, "children_not_array"));
                    return;
                };
                if list.len() > MAX_CHILDREN {
                    *failure = Some(err(TreeErrorKind::TooLarge, path, "too_many_children"));
                    return;
                }
                for (i, child) in list.iter().enumerate() {
                    walk(
                        child,
                        &format!("{path}.children[{i}]"),
                        depth + 1,
                        nodes,
                        failure,
                    );
                    if failure.is_some() {
                        return;
                    }
                }
            }
        }
        _ => *failure = Some(err(TreeErrorKind::Invalid, path, "unknown_kind")),
    }
}

fn check_attr_value(tag: &str, name: &str, value: &str) -> Result<(), &'static str> {
    match (tag, name) {
        ("a", "href") => {
            let ok = ["https://", "http://", "mailto:"]
                .iter()
                .any(|p| value.starts_with(p));
            if !ok {
                return Err("href_scheme_not_allowed");
            }
            if value.chars().any(|c| c.is_control() || c.is_whitespace()) {
                return Err("href_has_control_or_space");
            }
            Ok(())
        }
        ("a", "title") => Ok(()),
        ("th" | "td", "colspan" | "rowspan") => {
            if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err("span_not_integer");
            }
            let n: u32 = value.parse().map_err(|_| "span_not_integer")?;
            if !(1..=MAX_SPAN).contains(&n) {
                return Err("span_out_of_range");
            }
            Ok(())
        }
        ("code", "lang") => {
            let ok = (1..=16).contains(&value.len())
                && value.bytes().all(|b| {
                    b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || matches!(b, b'+' | b'#' | b'.' | b'-')
                });
            if !ok {
                return Err("lang_invalid");
            }
            Ok(())
        }
        _ => Err("attr_not_allowed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn el(tag: &str, children: Vec<Value>) -> Value {
        json!({ "kind": "element", "tag": tag, "children": children })
    }

    #[test]
    fn accepts_a_small_valid_tree() {
        let tree = json!({
            "kind": "element", "tag": "p", "children": [
                { "kind": "text", "value": "hello " },
                { "kind": "element", "tag": "code", "attrs": {"lang": "rust"}, "children": [
                    { "kind": "text", "value": "fn main() {}" }
                ] },
                { "kind": "element", "tag": "a", "attrs": { "href": "https://example.com/x", "title": "t" } }
            ]
        });
        assert_eq!(validate_tree(&tree), Ok(()));
    }

    #[test]
    fn rejects_unknown_fields_and_kinds() {
        let cases = [
            json!({ "kind": "text", "value": "x", "extra": 1 }),
            json!({ "kind": "element", "tag": "p", "style": "color:red" }),
            json!({ "kind": "element", "tag": "script" }),
            json!({ "kind": "element", "tag": "img", "attrs": {"src": "https://x/y.png"} }),
            json!({ "kind": "element", "tag": "div" }),
            json!({ "kind": "raw", "value": "<b>x</b>" }),
            json!({ "kind": "text" }),
            json!({ "kind": "text", "value": 3 }),
            json!({ "kind": "element", "tag": "p", "children": "x" }),
            json!([1, 2]),
            json!("plain string"),
        ];
        for c in cases {
            let e = validate_tree(&c).unwrap_err();
            assert_eq!(e.kind, TreeErrorKind::Invalid, "{c}");
            assert!(e.path.starts_with('$'));
        }
    }

    #[test]
    fn rejects_dangerous_attributes() {
        let cases = [
            json!({"kind":"element","tag":"p","attrs":{"onclick":"x"}}),
            json!({"kind":"element","tag":"p","attrs":{"class":"x"}}),
            json!({"kind":"element","tag":"p","attrs":{"id":"x"}}),
            json!({"kind":"element","tag":"p","attrs":{"style":"x"}}),
            json!({"kind":"element","tag":"a","attrs":{"href":"javascript:alert(1)"}}),
            json!({"kind":"element","tag":"a","attrs":{"href":"data:text/html,x"}}),
            json!({"kind":"element","tag":"a","attrs":{"href":"/relative"}}),
            json!({"kind":"element","tag":"a","attrs":{"href":"https://example.com/a b"}}),
            json!({"kind":"element","tag":"td","attrs":{"colspan":"0"}}),
            json!({"kind":"element","tag":"td","attrs":{"colspan":"17"}}),
            json!({"kind":"element","tag":"td","attrs":{"colspan":"abc"}}),
            json!({"kind":"element","tag":"code","attrs":{"lang":"RUST"}}),
            json!({"kind":"element","tag":"code","attrs":{"lang":"x".repeat(17)}}),
            json!({"kind":"element","tag":"p","attrs":{"title":"x"}}),
        ];
        for c in cases {
            let e = validate_tree(&c).unwrap_err();
            assert_eq!(e.kind, TreeErrorKind::Invalid, "{c}");
        }
    }

    #[test]
    fn limits_are_enforced_not_truncated() {
        // 深度：9 层超限（根 = 1）。
        let mut tree = json!({ "kind": "text", "value": "x" });
        for _ in 0..8 {
            tree = el("p", vec![tree]);
        }
        assert_eq!(
            validate_tree(&tree).unwrap_err().kind,
            TreeErrorKind::TooLarge
        );
        // 节点数 513 超限。
        let leaves: Vec<Value> = (0..513)
            .map(|_| json!({"kind":"text","value":"x"}))
            .collect();
        assert_eq!(
            validate_tree(&el("p", leaves)).unwrap_err().reason,
            "too_many_children"
        );
        // 单文本 8 KiB + 1。
        let big = "x".repeat(MAX_TEXT_BYTES + 1);
        assert_eq!(
            validate_tree(&json!({"kind":"text","value": big}))
                .unwrap_err()
                .kind,
            TreeErrorKind::TooLarge
        );
        // 属性值超过 256 B → TooLarge（不截断）。
        assert_eq!(
            validate_tree(&json!({"kind":"element","tag":"a","attrs":{"title":"x".repeat(257)}}))
                .unwrap_err()
                .kind,
            TreeErrorKind::TooLarge
        );
        // 整树超过 256 KiB：大量 text 节点（节点数受 64 子节点限制，用一棵宽树撑大）。
        let leaves: Vec<Value> = (0..64)
            .map(|_| json!({"kind":"text","value":"x".repeat(MAX_TEXT_BYTES)}))
            .collect();
        let children: Vec<Value> = (0..8).map(|_| el("p", leaves.clone())).collect();
        let too_big = el("p", children);
        let e = validate_tree(&too_big).unwrap_err();
        assert_eq!(e.kind, TreeErrorKind::TooLarge, "{e}");
    }

    #[test]
    fn exactly_at_limits_is_accepted() {
        let text = "x".repeat(MAX_TEXT_BYTES);
        assert_eq!(validate_tree(&json!({"kind":"text","value": text})), Ok(()));
        let children: Vec<Value> = (0..MAX_CHILDREN)
            .map(|_| json!({"kind":"text","value":"x"}))
            .collect();
        assert_eq!(validate_tree(&el("p", children)), Ok(()));
        let mut deep = json!({"kind":"text","value":"x"});
        for _ in 0..7 {
            deep = el("p", vec![deep]);
        }
        assert_eq!(validate_tree(&deep), Ok(()));
        assert_eq!(
            validate_tree(&json!({"kind":"element","tag":"td","attrs":{"colspan":"1"}})),
            Ok(())
        );
        assert_eq!(
            validate_tree(&json!({"kind":"element","tag":"td","attrs":{"colspan":"16"}})),
            Ok(())
        );
    }

    #[test]
    fn path_points_at_the_first_bad_child() {
        let tree = el(
            "p",
            vec![
                json!({"kind":"text","value":"ok"}),
                el("span", vec![json!({"kind":"element","tag":"script"})]),
            ],
        );
        let e = validate_tree(&tree).unwrap_err();
        assert_eq!(e.path, "$.children[1].children[0]");
        assert_eq!(e.reason, "tag_not_allowed");
    }

    #[test]
    fn render_node_round_trips() {
        let node = RenderNode::Element {
            tag: "p".into(),
            attrs: BTreeMap::new(),
            children: vec![RenderNode::Text { value: "hi".into() }],
        };
        let v = serde_json::to_value(&node).unwrap();
        assert_eq!(validate_tree(&v), Ok(()));
        let back: RenderNode = serde_json::from_value(v).unwrap();
        assert_eq!(back, node);
    }
}
