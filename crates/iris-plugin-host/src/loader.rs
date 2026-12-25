//! 受限 ES 模块解析：只允许**插件目录内**的相对导入（M6-8C）。
//!
//! 不做 Node 兼容：裸模块名（`node:fs`、`fs`、`left-pad`）、绝对路径与 URL 一律拒绝；
//! 解析后的真实路径必须仍在插件目录内（canonicalize 之后比较，符号链接逃逸也会被拒）。

use std::path::{Path, PathBuf};

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::{Ctx, Error, Module, Result};

pub(crate) struct PluginResolver {
    root: PathBuf,
}

impl PluginResolver {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

impl Resolver for PluginResolver {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> Result<String> {
        if !(name.starts_with("./") || name.starts_with("../")) {
            return Err(Error::new_resolving_message(
                base,
                name,
                "只允许插件目录内的相对导入（不做 Node 兼容：裸模块名 / node: / 绝对路径 / URL 一律拒绝）",
            ));
        }
        let base_dir = Path::new(base).parent().unwrap_or(Path::new(""));
        let candidate = base_dir.join(name);
        let canonical = candidate.canonicalize().map_err(|e| {
            Error::new_resolving_message(base, name, format!("模块不存在或不可读：{e}"))
        })?;
        if !canonical.starts_with(&self.root) {
            return Err(Error::new_resolving_message(
                base,
                name,
                "模块解析后逃逸出插件目录",
            ));
        }
        let ext = canonical
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        if !ext.eq_ignore_ascii_case("js") && !ext.eq_ignore_ascii_case("mjs") {
            return Err(Error::new_resolving_message(
                base,
                name,
                "只允许导入 .js / .mjs 模块",
            ));
        }
        Ok(canonical.to_string_lossy().into_owned())
    }
}

pub(crate) struct PluginLoader {
    root: PathBuf,
}

impl PluginLoader {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

impl Loader for PluginLoader {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> Result<Module<'js>> {
        let path = Path::new(name);
        // 加载时的第二道闸：即便解析器被绕过，也不读插件目录之外的文件。
        let canonical = path
            .canonicalize()
            .map_err(|e| Error::new_loading_message(name, format!("不可读：{e}")))?;
        if !canonical.starts_with(&self.root) {
            return Err(Error::new_loading_message(name, "加载路径逃逸出插件目录"));
        }
        let source = std::fs::read_to_string(&canonical)
            .map_err(|e| Error::new_loading_message(name, format!("读取失败：{e}")))?;
        Module::declare(ctx.clone(), name, source)
    }
}
