//    Copyright [2026] [Purnendu Kumar]
//
//    Licensed under the Apache License, Version 2.0 (the "License");
//    you may not use this file except in compliance with the License.
//    You may obtain a copy of the License at
//
//        http://www.apache.org/licenses/LICENSE-2.0
//
//    Unless required by applicable law or agreed to in writing, software
//    distributed under the License is distributed on an "AS IS" BASIS,
//    WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//    See the License for the specific language governing permissions and
//    limitations under the License.

//! The expand step, between parsing and rendering: [`ExpandPlugin`]s change
//! the AST that `markplus_core` parsed, before `markplus_render` renders it.
//!
//! For example, `include` inserts other files, `mermaid` and `wavedrom` add
//! the drawn SVG, and `toc` adds the document's headings.
//! [`Pipeline`](crate::Pipeline) runs this step for you; add a plugin with
//! [`PipelineOptions::with_plugin`](crate::PipelineOptions::with_plugin).
//! To run it yourself:
//!
//! ```
//! use markplus::expand::ExpandOptions;
//!
//! let mut asset = markplus::core::parse_document("# Intro\n")?;
//! let warnings = markplus::plugins::default_expand_plugins()
//!     .expand(&mut asset, &ExpandOptions::new())?;
//! assert!(warnings.is_empty());
//! assert!(asset.plugin_data.unwrap().contains_key("toc"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`ExpandRegistry::expand`] guarantees:
//! - **All or nothing:** the asset only changes if every plugin succeeds.
//! - **A valid AST:** after each plugin the AST is checked with
//!   [`markplus_core::validate_ast`]. A violation fails the run and names the plugin.
//! - **Warnings with a source:** the codes of [`ExpandContext::warn`] are
//!   prefixed with the plugin name (`include.missing_file`).

use std::cell::RefCell;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use markplus_core::json::SiteAsset;
use markplus_core::structure::DATA_NODE_TYPES;
use markplus_core::{Diagnostic, ParseMode, validate_ast};
use serde_json::{Map, Value};

/// Default maximum nesting depth for plugins that resolve transitive references (e.g., `:::include`).
pub const DEFAULT_MAX_INCLUDE_DEPTH: usize = 16;

/// Options of one expand run ([`ExpandRegistry::expand`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandOptions {
    /// Path of the source document (`None` for in-memory/WASM inputs).
    pub source_path: Option<PathBuf>,
    /// Workspace or project root directory used by path-resolving plugins (`None` on `wasm32`).
    pub root_dir: Option<PathBuf>,
    /// Maximum recursion depth for plugins that expand nested documents (`default: 16`).
    pub max_include_depth: usize,
    /// Nesting depth of the current compilation: `0` for the top-level document, incremented by
    /// [`ExpandOptions::nested`] each time a plugin compiles an included document.
    pub include_depth: usize,
    /// Mode in which plugins parse further Markdown, such as an included file
    /// ([`ParseMode::Compat`] by default).
    pub parse_mode: ParseMode,
}

impl Default for ExpandOptions {
    fn default() -> Self {
        Self {
            source_path: None,
            root_dir: None,
            max_include_depth: DEFAULT_MAX_INCLUDE_DEPTH,
            include_depth: 0,
            parse_mode: ParseMode::Compat,
        }
    }
}

impl ExpandOptions {
    /// Construct default [`ExpandOptions`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the logical source document path.
    pub fn with_source_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.source_path = Some(path.into());
        self
    }

    /// Set the project/workspace root directory.
    pub fn with_root_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.root_dir = Some(dir.into());
        self
    }

    /// Override the maximum include recursion depth.
    pub fn with_max_include_depth(mut self, depth: usize) -> Self {
        self.max_include_depth = depth;
        self
    }

    /// Set the parse mode ([`ParseMode::Canonical`] warns about legacy syntax).
    pub fn with_parse_mode(mut self, mode: ParseMode) -> Self {
        self.parse_mode = mode;
        self
    }

    /// Options for compiling a document nested inside this one (e.g. an `:::include` target):
    /// same root, limits and parse mode, `include_depth + 1`, and no source path (set it with
    /// [`Self::with_source_path`]).
    ///
    /// Returns an unnamed [`ExpandError`] (attributed by the registry) once the nested depth
    /// would exceed [`Self::max_include_depth`].
    pub fn nested(&self) -> Result<Self, ExpandError> {
        let depth = self.include_depth + 1;
        if depth > self.max_include_depth {
            return Err(ExpandError::message(format!(
                "maximum include depth ({}) exceeded",
                self.max_include_depth
            )));
        }
        Ok(Self {
            source_path: None,
            root_dir: self.root_dir.clone(),
            max_include_depth: self.max_include_depth,
            include_depth: depth,
            parse_mode: self.parse_mode,
        })
    }
}

/// Error returned by a [`ExpandPlugin::transform`] execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandError {
    /// Registered name of the failing plugin.
    pub plugin: String,
    /// Human-readable description of the failure.
    pub message: String,
}

impl ExpandError {
    /// Create a [`ExpandError`] naming the failing plugin and failure reason.
    pub fn new(plugin: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            plugin: plugin.into(),
            message: message.into(),
        }
    }

    /// Create an unnamed [`ExpandError`] whose `plugin` name is filled by [`ExpandRegistry`].
    pub fn message(message: impl Into<String>) -> Self {
        Self {
            plugin: String::new(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ExpandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.plugin.is_empty() {
            write!(f, "plugin error: {}", self.message)
        } else {
            write!(f, "plugin `{}` failed: {}", self.plugin, self.message)
        }
    }
}

impl std::error::Error for ExpandError {}

/// Read-only execution context passed to every [`ExpandPlugin::transform`].
#[derive(Debug, Clone, Copy)]
pub struct ExpandContext<'a> {
    /// Source file path when compiling from disk (`None` on `wasm32` / raw strings).
    pub source_path: Option<&'a Path>,
    /// Root directory scope when compiling inside a workspace (`None` on `wasm32`).
    pub root_dir: Option<&'a Path>,
    /// The options given to [`ExpandRegistry::expand`].
    pub options: &'a ExpandOptions,
    /// Name of the plugin that is running.
    pub plugin: &'static str,
    diagnostics: &'a RefCell<Vec<Diagnostic>>,
}

impl ExpandContext<'_> {
    /// Report a non-fatal warning. `code` is prefixed with the current plugin name
    /// (`warn("missing_file", ..)` inside `include` records `include.missing_file`).
    pub fn warn(&self, code: &str, message: impl Into<String>, range: Option<[usize; 2]>) {
        self.report(Diagnostic::warning(code, message, range));
    }

    /// Report a diagnostic of any severity, prefixing its code with the current plugin name.
    pub fn report(&self, mut diagnostic: Diagnostic) {
        diagnostic.code = format!("{}.{}", self.plugin, diagnostic.code);
        self.diagnostics.borrow_mut().push(diagnostic);
    }
}

/// Platform thread-safety bound for [`ExpandPlugin`]: `Send + Sync` on native targets,
/// unconstrained on single-threaded `wasm32` so JavaScript-backed plugins can implement it.
#[cfg(not(target_arch = "wasm32"))]
pub trait PluginSendSync: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync> PluginSendSync for T {}

/// Platform thread-safety bound for [`ExpandPlugin`] (relaxed on `wasm32`).
#[cfg(target_arch = "wasm32")]
pub trait PluginSendSync {}
#[cfg(target_arch = "wasm32")]
impl<T> PluginSendSync for T {}

/// A plugin that changes the AST between parsing and rendering.
///
/// It may rewrite `asset.ast`, or add to `node["data"]` ([`ensure_node_data`]) and
/// `asset.plugin_data` ([`ensure_plugin_data`]). It cannot change the MarkPlus syntax.
pub trait ExpandPlugin: PluginSendSync {
    /// Unique identifier for this plugin (e.g. `"toc"`, `"mermaid"`, `"include"`).
    fn name(&self) -> &'static str;

    /// Inspect and/or transform the parsed [`SiteAsset`] in place.
    fn transform(&self, asset: &mut SiteAsset, ctx: &ExpandContext<'_>) -> Result<(), ExpandError>;
}

/// Ordered registry of [`ExpandPlugin`] instances, run in order by [`expand`](Self::expand).
#[derive(Default)]
pub struct ExpandRegistry {
    plugins: Vec<Arc<dyn ExpandPlugin>>,
}

impl fmt::Debug for ExpandRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&'static str> = self.names();
        f.debug_struct("ExpandRegistry")
            .field("plugins", &names)
            .finish()
    }
}

impl ExpandRegistry {
    /// Create an empty plugin registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a plugin, replacing any existing entry with the same [`ExpandPlugin::name`].
    pub fn register<P: ExpandPlugin + 'static>(&mut self, plugin: P) -> &mut Self {
        self.register_shared(Arc::new(plugin))
    }

    /// Register a shared plugin, replacing any existing entry with the same [`ExpandPlugin::name`].
    pub fn register_shared(&mut self, plugin: Arc<dyn ExpandPlugin>) -> &mut Self {
        let name = plugin.name();
        if let Some(slot) = self.plugins.iter_mut().find(|p| p.name() == name) {
            *slot = plugin;
        } else {
            self.plugins.push(plugin);
        }
        self
    }

    /// Fluent builder variant of [`Self::register`].
    pub fn with<P: ExpandPlugin + 'static>(mut self, plugin: P) -> Self {
        self.register(plugin);
        self
    }

    /// Remove a registered plugin by name. Returns `true` if one was removed.
    pub fn unregister(&mut self, name: &str) -> bool {
        let before = self.plugins.len();
        self.plugins.retain(|p| p.name() != name);
        self.plugins.len() != before
    }

    /// Return `true` if a plugin with the given name is registered.
    pub fn contains(&self, name: &str) -> bool {
        self.plugins.iter().any(|p| p.name() == name)
    }

    /// Number of registered plugins.
    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    /// Return `true` when no plugins are registered.
    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    /// Return registered plugin names in execution order.
    pub fn names(&self) -> Vec<&'static str> {
        self.plugins.iter().map(|p| p.name()).collect()
    }

    /// Run every plugin on `asset` in registration order, and return the diagnostics they
    /// reported (codes prefixed with the plugin name).
    ///
    /// Plugins run on a working copy. After each one the copy is checked with
    /// [`markplus_core::validate_ast`]. On the first [`ExpandError`] or invalid AST, `asset` is
    /// left untouched and the error (named after the failing plugin) is returned.
    pub fn expand(
        &self,
        asset: &mut SiteAsset,
        options: &ExpandOptions,
    ) -> Result<Vec<Diagnostic>, ExpandError> {
        if self.plugins.is_empty() {
            return Ok(Vec::new());
        }
        let diagnostics = RefCell::new(Vec::new());
        let mut work = asset.clone();
        for plugin in &self.plugins {
            let name = plugin.name();
            let ctx = ExpandContext {
                source_path: options.source_path.as_deref(),
                root_dir: options.root_dir.as_deref(),
                options,
                plugin: name,
                diagnostics: &diagnostics,
            };
            plugin.transform(&mut work, &ctx).map_err(|mut err| {
                if err.plugin.is_empty() {
                    err.plugin = name.to_owned();
                }
                err
            })?;
            validate_ast(&work).map_err(|reason| {
                ExpandError::new(name, format!("produced an invalid AST: {reason}"))
            })?;
        }
        *asset = work;
        Ok(diagnostics.into_inner())
    }
}

/// Ensure `asset.plugin_data` is initialized as an object map and return a mutable reference to it.
pub fn ensure_plugin_data(asset: &mut SiteAsset) -> &mut Map<String, Value> {
    asset.plugin_data.get_or_insert_with(Map::new)
}

/// Return the node's `"data"` object map, creating it if absent.
///
/// Returns `None` (and leaves the node unchanged) when `node` is not an object, its `t` is not
/// one of [`DATA_NODE_TYPES`] (the `v2.0` schema forbids `data` elsewhere), or an existing
/// `data` value is not an object (it is never overwritten).
pub fn ensure_node_data(node: &mut Value) -> Option<&mut Map<String, Value>> {
    let obj = node.as_object_mut()?;
    let t = obj.get("t").and_then(Value::as_str)?;
    if !DATA_NODE_TYPES.contains(&t) {
        return None;
    }
    obj.entry("data")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
}

#[cfg(test)]
mod tests {
    use super::*;
    use markplus_core::{DiagnosticSeverity, ParseOutput, parse_document};
    use serde_json::json;

    fn parse_and_expand(
        md: &str,
        registry: &ExpandRegistry,
        options: &ExpandOptions,
    ) -> Result<ParseOutput, ExpandError> {
        let mut out =
            markplus_core::parse_document_with_mode(md, options.parse_mode).expect("parses");
        out.diagnostics
            .extend(registry.expand(&mut out.asset, options)?);
        Ok(out)
    }

    fn expand_asset(
        md: &str,
        registry: &ExpandRegistry,
        options: &ExpandOptions,
    ) -> Result<SiteAsset, ExpandError> {
        parse_and_expand(md, registry, options).map(|out| out.asset)
    }

    fn find_block<'a>(nodes: &'a [Value], t: &str) -> &'a Value {
        nodes.iter().find(|n| n["t"] == t).expect("block")
    }

    fn find_child<'a>(node: &'a Value, t: &str) -> &'a Value {
        find_block(node["children"].as_array().expect("children"), t)
    }

    struct MockTocPlugin;

    impl ExpandPlugin for MockTocPlugin {
        fn name(&self) -> &'static str {
            "toc"
        }

        fn transform(
            &self,
            asset: &mut SiteAsset,
            ctx: &ExpandContext<'_>,
        ) -> Result<(), ExpandError> {
            let mut entries = Vec::new();
            for block in &asset.ast {
                if block["t"] == "heading" {
                    let level = block["level"].as_u64().unwrap_or(1);
                    let text: String = block["children"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|c| c.get("text").and_then(Value::as_str))
                                .collect::<String>()
                        })
                        .unwrap_or_default();
                    entries.push(json!({ "level": level, "text": text }));
                }
            }
            let pdata = ensure_plugin_data(asset);
            pdata.insert("toc".into(), Value::Array(entries));
            if let Some(src) = ctx.source_path {
                pdata.insert(
                    "source".into(),
                    Value::String(src.to_string_lossy().into_owned()),
                );
            }
            if let Some(root) = ctx.root_dir {
                pdata.insert(
                    "root".into(),
                    Value::String(root.to_string_lossy().into_owned()),
                );
            }
            pdata.insert("max_depth".into(), json!(ctx.options.max_include_depth));
            Ok(())
        }
    }

    struct MockEnrichNodesPlugin {
        tag: &'static str,
    }

    impl ExpandPlugin for MockEnrichNodesPlugin {
        fn name(&self) -> &'static str {
            "enrich"
        }

        fn transform(
            &self,
            asset: &mut SiteAsset,
            _ctx: &ExpandContext<'_>,
        ) -> Result<(), ExpandError> {
            fn walk(val: &mut Value, tag: &str) {
                if let Some(obj) = val.as_object_mut()
                    && let Some(t) = obj.get("t").and_then(Value::as_str)
                    && matches!(t, "fenced" | "directive" | "widget")
                    && let Some(data) = ensure_node_data(val)
                {
                    data.insert("tag".into(), json!(tag));
                }
                match val {
                    Value::Array(arr) => {
                        for item in arr {
                            walk(item, tag);
                        }
                    }
                    Value::Object(obj) => {
                        for (k, v) in obj {
                            if k != "data" && (v.is_array() || v.is_object()) {
                                walk(v, tag);
                            }
                        }
                    }
                    _ => {}
                }
            }

            let saw_toc = asset
                .plugin_data
                .as_ref()
                .and_then(|m| m.get("toc"))
                .is_some();
            ensure_plugin_data(asset).insert("saw_toc".into(), json!(saw_toc));
            for block in &mut asset.ast {
                walk(block, self.tag);
            }
            Ok(())
        }
    }

    struct FailingPlugin(&'static str, bool);

    impl ExpandPlugin for FailingPlugin {
        fn name(&self) -> &'static str {
            self.0
        }

        fn transform(
            &self,
            _asset: &mut SiteAsset,
            _ctx: &ExpandContext<'_>,
        ) -> Result<(), ExpandError> {
            if self.1 {
                Err(ExpandError::message("unnamed failure"))
            } else {
                Err(ExpandError::new(self.0, "explicit failure"))
            }
        }
    }

    #[test]
    fn plugins_enrich_the_asset_and_leave_the_parsed_nodes() {
        let md = "---\ntitle: Plugin Demo\n---\n# Overview\n\n:::callout kind=info\nInside :[Ctrl]{kbd}\n:::\n\n```mermaid\ngraph TD; A-->B\n```\n";
        let options = ExpandOptions::new()
            .with_source_path("docs/guide.md")
            .with_root_dir("docs")
            .with_max_include_depth(8);

        let registry = ExpandRegistry::new()
            .with(MockTocPlugin)
            .with(MockEnrichNodesPlugin { tag: "v2" });

        assert_eq!(registry.len(), 2);
        assert!(!registry.is_empty());
        assert!(registry.contains("toc"));
        assert_eq!(registry.names(), vec!["toc", "enrich"]);
        assert!(format!("{registry:?}").contains("toc"));

        // Parsing alone adds no plugin data
        let parsed = parse_document(md).unwrap();
        assert!(parsed.plugin_data.is_none());

        // An empty registry changes nothing
        assert_eq!(
            expand_asset(md, &ExpandRegistry::new(), &options).unwrap(),
            parsed
        );

        // The plugins fill plugin_data and node.data
        let out = parse_and_expand(md, &registry, &options).unwrap();
        assert!(out.diagnostics.is_empty());

        fn strip_data_slots(val: &mut Value) {
            match val {
                Value::Object(obj) => {
                    obj.remove("data");
                    for v in obj.values_mut() {
                        strip_data_slots(v);
                    }
                }
                Value::Array(arr) => {
                    for v in arr {
                        strip_data_slots(v);
                    }
                }
                _ => {}
            }
        }
        let mut stripped_ast = out.asset.ast.clone();
        for b in &mut stripped_ast {
            strip_data_slots(b);
        }
        assert_eq!(stripped_ast, parsed.ast);

        let pdata = out.asset.plugin_data.as_ref().unwrap();
        assert_eq!(pdata["toc"], json!([{ "level": 1, "text": "Overview" }]));
        assert_eq!(pdata["source"], "docs/guide.md");
        assert_eq!(pdata["root"], "docs");
        assert_eq!(pdata["max_depth"], 8);
        assert_eq!(pdata["saw_toc"], true);

        let dir = find_block(&out.asset.ast, "directive");
        assert_eq!(dir["data"]["tag"], "v2");
        let para = find_child(dir, "paragraph");
        let widget = find_child(para, "widget");
        assert_eq!(widget["data"]["tag"], "v2");
        let fenced = find_block(&out.asset.ast, "fenced");
        assert_eq!(fenced["data"]["tag"], "v2");

        // `expand_asset` parity check
        let direct = expand_asset(md, &registry, &options).unwrap();
        assert_eq!(direct, out.asset);
    }

    #[test]
    fn registry_replace_unregister_and_error_handling() {
        let mut reg = ExpandRegistry::new();
        assert!(reg.is_empty());

        reg.register(MockTocPlugin);
        reg.register(MockEnrichNodesPlugin { tag: "first" });
        // Re-registering same plugin name replaces in place without changing order
        reg.register(MockEnrichNodesPlugin { tag: "second" });
        assert_eq!(reg.names(), vec!["toc", "enrich"]);
        assert_eq!(reg.len(), 2);

        let asset = parse_document("# H\n\n```rs\nx\n```\n").unwrap();
        let mut replaced_asset = asset.clone();
        reg.expand(&mut replaced_asset, &ExpandOptions::default())
            .unwrap();
        assert_eq!(
            find_block(&replaced_asset.ast, "fenced")["data"]["tag"],
            "second"
        );

        assert!(reg.unregister("toc"));
        assert!(!reg.unregister("missing"));
        assert!(!reg.contains("toc"));
        assert_eq!(reg.names(), vec!["enrich"]);

        // Error with empty plugin name is attributed automatically by registry
        reg.register(FailingPlugin("broken", true));
        let err = expand_asset("# Hi\n", &reg, &ExpandOptions::default()).unwrap_err();
        assert_eq!(err, ExpandError::new("broken", "unnamed failure"));
        assert!(
            err.to_string()
                .contains("plugin `broken` failed: unnamed failure")
        );

        // Error with explicit plugin name is preserved verbatim by registry
        reg.register(FailingPlugin("broken", false));
        let explicit_applied_err =
            expand_asset("# Hi\n", &reg, &ExpandOptions::default()).unwrap_err();
        assert_eq!(
            explicit_applied_err,
            ExpandError::new("broken", "explicit failure")
        );

        // Unnamed Display formatting
        let unnamed = ExpandError::message("raw");
        assert_eq!(unnamed.to_string(), "plugin error: raw");

        // Ensure non-object node / non-object existing `data` slot behave safely
        let mut scalar = json!(123);
        assert!(ensure_node_data(&mut scalar).is_none());
        let mut bad_data = json!({ "t": "fenced", "data": "corrupt" });
        assert!(ensure_node_data(&mut bad_data).is_none());
        assert_eq!(
            bad_data["data"], "corrupt",
            "existing data must never be overwritten"
        );
    }

    /// Plugin driven by a closure, for compact one-off behaviours in tests.
    struct FnPlugin<F>(&'static str, F);

    impl<F> ExpandPlugin for FnPlugin<F>
    where
        F: Fn(&mut SiteAsset, &ExpandContext<'_>) -> Result<(), ExpandError> + Send + Sync,
    {
        fn name(&self) -> &'static str {
            self.0
        }

        fn transform(
            &self,
            asset: &mut SiteAsset,
            ctx: &ExpandContext<'_>,
        ) -> Result<(), ExpandError> {
            (self.1)(asset, ctx)
        }
    }

    const PLUGIN_DOC: &str =
        "# Title\n\n:::note\nhi :[k]{kbd}\n:::\n\n```mermaid\nA-->B\n```\n\n| a |\n| - |\n| b |\n";

    #[test]
    fn ensure_node_data_only_touches_schema_data_slots() {
        let mut asset = parse_document(PLUGIN_DOC).unwrap();

        // Heading: refused and left unchanged
        let before = asset.ast[0].clone();
        assert!(ensure_node_data(&mut asset.ast[0]).is_none());
        assert_eq!(asset.ast[0], before);

        // Node without `t`
        assert!(ensure_node_data(&mut json!({ "x": 1 })).is_none());

        // fenced / directive / widget: created on demand
        for t in ["fenced", "directive", "widget"] {
            let mut node = json!({ "t": t });
            ensure_node_data(&mut node)
                .unwrap()
                .insert("k".into(), json!(1));
            assert_eq!(node["data"], json!({ "k": 1 }), "{t}");
        }

        // Existing object data is extended, never replaced
        let mut node = json!({ "t": "fenced", "data": { "svg": "<svg/>" } });
        ensure_node_data(&mut node)
            .unwrap()
            .insert("k".into(), json!(2));
        assert_eq!(node["data"], json!({ "svg": "<svg/>", "k": 2 }));
    }

    #[test]
    fn failing_plugin_leaves_asset_and_diagnostics_untouched() {
        let original = parse_document(PLUGIN_DOC).unwrap();
        let registry = ExpandRegistry::new()
            .with(FnPlugin(
                "first",
                |a: &mut SiteAsset, ctx: &ExpandContext<'_>| {
                    ensure_plugin_data(a).insert("first".into(), json!(true));
                    ctx.warn("ran", "first ran", None);
                    Ok(())
                },
            ))
            .with(FnPlugin(
                "second",
                |a: &mut SiteAsset, ctx: &ExpandContext<'_>| {
                    a.ast.clear();
                    ctx.warn("ran", "second ran", None);
                    Err(ExpandError::message("boom"))
                },
            ));

        let mut asset = original.clone();
        let err = registry
            .expand(&mut asset, &ExpandOptions::new())
            .unwrap_err();
        assert_eq!(err, ExpandError::new("second", "boom"));
        assert_eq!(
            asset, original,
            "a failed run must not leak partial changes"
        );
    }

    #[test]
    fn invalid_plugin_output_is_rejected_and_attributed() {
        type Mutation = fn(&mut SiteAsset);
        let cases: [(&str, Mutation, &str); 6] = [
            (
                "unknown block type",
                |a| a.ast.push(json!({ "t": "not_a_node" })),
                "unknown node type `not_a_node`",
            ),
            (
                "data on heading",
                |a| a.ast[0]["data"] = json!({ "x": 1 }),
                "/ast/0: `data` is only allowed on fenced, directive, and widget nodes, not `heading`",
            ),
            (
                "non-object data",
                |a| {
                    let fenced = a.ast.iter_mut().find(|n| n["t"] == "fenced").unwrap();
                    fenced["data"] = json!("svg");
                },
                "`data` must be an object",
            ),
            (
                "nested unknown inline",
                |a| a.ast[0]["children"] = json!([{ "t": "bogus" }]),
                "/ast/0/children/0: unknown node type `bogus`",
            ),
            (
                "table cell",
                |a| {
                    let table = a.ast.iter_mut().find(|n| n["t"] == "table").unwrap();
                    table["rows"][0][0]["data"] = json!({});
                },
                "/rows/0/0: `data` is only allowed",
            ),
            (
                "missing t",
                |a| a.ast.push(json!({ "text": "x" })),
                "missing a string `t` field",
            ),
        ];

        for (label, mutate, expected) in cases {
            let registry = ExpandRegistry::new().with(FnPlugin(
                "bad",
                move |a: &mut SiteAsset, _: &ExpandContext<'_>| {
                    mutate(a);
                    Ok(())
                },
            ));
            let err = expand_asset(PLUGIN_DOC, &registry, &ExpandOptions::new()).expect_err(label);
            assert_eq!(err.plugin, "bad", "{label}");
            assert!(
                err.message.starts_with("produced an invalid AST: ")
                    && err.message.contains(expected),
                "{label}: {}",
                err.message
            );
        }
    }

    #[test]
    fn plugin_diagnostics_are_prefixed_and_merged_after_parser_diagnostics() {
        let registry = ExpandRegistry::new().with(FnPlugin(
            "include",
            |_: &mut SiteAsset, ctx: &ExpandContext<'_>| {
                assert_eq!(ctx.plugin, "include");
                ctx.warn("missing_file", "could not read part.md", Some([0, 4]));
                let mut err = Diagnostic::warning("cycle", "a.md -> a.md", None);
                err.severity = DiagnosticSeverity::Error;
                ctx.report(err);
                Ok(())
            },
        ));

        // `:::open` is unclosed, so the parser reports `directive.unclosed` first
        let out = parse_and_expand(":::open\nbody\n", &registry, &ExpandOptions::new()).unwrap();
        let codes: Vec<&str> = out.diagnostics.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(
            codes,
            vec![
                "directive.unclosed",
                "include.missing_file",
                "include.cycle"
            ]
        );
        assert_eq!(out.diagnostics[1].range, Some([0, 4]));
        assert_eq!(out.diagnostics[2].severity, DiagnosticSeverity::Error);

        // `expand` returns only the plugin diagnostics
        let mut asset = parse_document("# x\n").unwrap();
        let diags = registry.expand(&mut asset, &ExpandOptions::new()).unwrap();
        assert_eq!(diags.len(), 2);
    }

    #[test]
    fn expand_options_nested_tracks_include_depth() {
        let top = ExpandOptions::new()
            .with_source_path("docs/a.md")
            .with_root_dir("docs")
            .with_max_include_depth(2);
        assert_eq!(top.include_depth, 0);

        let child = top.nested().unwrap();
        assert_eq!(child.include_depth, 1);
        assert_eq!(child.root_dir, top.root_dir);
        assert_eq!(child.max_include_depth, 2);
        assert_eq!(child.source_path, None);

        let grandchild = child.nested().unwrap();
        assert_eq!(grandchild.include_depth, 2);
        let err = grandchild.nested().unwrap_err();
        assert_eq!(err.plugin, "");
        assert_eq!(err.message, "maximum include depth (2) exceeded");

        // A self-including plugin recursing through `nested()` stops at the limit and the
        // registry attributes the failure to it.
        struct SelfInclude;
        impl ExpandPlugin for SelfInclude {
            fn name(&self) -> &'static str {
                "self-include"
            }
            fn transform(
                &self,
                _asset: &mut SiteAsset,
                ctx: &ExpandContext<'_>,
            ) -> Result<(), ExpandError> {
                let child = ctx.options.nested()?;
                let registry = ExpandRegistry::new().with(SelfInclude);
                expand_asset("x\n", &registry, &child)
                    .map(|_| ())
                    .map_err(|e| ExpandError::message(e.to_string()))
            }
        }
        let registry = ExpandRegistry::new().with(SelfInclude);
        let options = ExpandOptions::new().with_max_include_depth(3);
        let err = expand_asset("x\n", &registry, &options).unwrap_err();
        assert_eq!(err.plugin, "self-include");
        assert!(
            err.message.contains("maximum include depth (3) exceeded"),
            "{err}"
        );
    }
}
