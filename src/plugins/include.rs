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

//! `include` (not on wasm32): splice files into the document.
//!
//! ```markdown
//! :::include {src="chapters/intro.md"}
//! :::
//!
//! :::include {src="data/gain.csv" delimiter=";" rows="1-20"}
//! :::
//!
//! :::include {src="src/main.rs" lines="1-30" title="main.rs" linenos}
//! :::
//! ```
//!
//! | File | Result |
//! |---|---|
//! | `.md`, `.markdown` | parsed with `markplus_core` and spliced in place (nested includes expand, headings aligned) |
//! | `.csv`, `.tsv` | `table` (`header` (default `true`), `delimiter` (`,` / `;` / `tab` / any one char), `rows="a-b"`, `cols="a-b"`) |
//! | `.json` | array of objects → `table`, object → `definition_list`, else a `json` fence |
//! | `.yaml`, `.yml` | a mapping → `definition_list` (via `markplus_core`'s frontmatter YAML subset); anything else → a `yaml` fence |
//! | `.mmd`, `.mermaid` | a `mermaid` fence |
//! | other | a code fence, language from the extension (`markplus_core::extension_to_language`, unknown → `text`); `lang` overrides; `lines="a-b"` selects lines |
//!
//! `as=md|csv|tsv|json|yaml|mermaid|code` forces the kind. Other attributes
//! (`title`, `linenos`, `highlight`, …) and the directive's `id` / classes
//! are kept on generated fences.
//!
//! **Paths** are relative to the including document (`ExpandOptions::source_path`;
//! for nested includes, the included file). Every resolved path must stay
//! inside the **root**: [`IncludePlugin::with_root`], else
//! `ExpandOptions::root_dir`, else the top-level document's directory.
//! Symlinks and `..` are resolved before the check.
//!
//! **Images** in an included Markdown file are written relative to that
//! file. Their relative `src` is rewritten to be relative to the top-level
//! document's directory (`chapters/one.md` with `![](fig.png)` becomes
//! `chapters/fig.png`), so HTML and PDF output find them. URLs, absolute
//! paths, `#…`, `data:` and wikilink images are left alone.
//!
//! **Headings** of an included Markdown file are shifted so its top level
//! sits one below the last heading before the directive in the including
//! document (capped to `1..=6`); with no heading before it nothing shifts.
//! `shift=N` sets the shift explicitly, `align=false` disables it.
//!
//! **Errors** (missing `src` or file, path outside the root, circular
//! include, depth over `ExpandOptions::max_include_depth`, files over the
//! size limit, unparsable data) report a warning `include.<code>` and drop
//! the directive; with [`IncludePlugin::strict`] they fail the compile.
//! Codes: `missing_src`, `missing_file`, `outside_root`, `circular`,
//! `max_depth`, `too_large`, `read_error`, `parse_error`, `yaml_fallback`,
//! and `include.<core code>` for parser warnings inside included Markdown.
//!
//! Register `include` **before** plugins that read the spliced content
//! (`callout`, `mermaid`, `toc`).

use std::path::{Path, PathBuf};

use crate::expand::{ExpandContext, ExpandError, ExpandOptions, ExpandPlugin};
use markplus_core::json::SiteAsset;
use markplus_core::{
    CsvReadOptions, Diagnostic, LineIndex, extension_to_language, is_known_code_extension,
    parse_csv_to_table_ast_str, parse_document_with_mode, parse_json_data_to_ast,
    parse_mermaid_to_fenced_ast,
};
use serde_json::{Map, Value, json};

use crate::Plugin;
use crate::plugins::util::{attr, attr_bool, attr_text, node_name, node_range, node_type};

/// Default per-file size limit (8 MiB).
pub const DEFAULT_MAX_FILE_SIZE: u64 = 8 * 1024 * 1024;

/// Default limit on the files included in one document, counting a file each
/// time it is included. Nested includes can multiply: without a limit, a few
/// small files could fill the memory.
pub const DEFAULT_MAX_INCLUDES: usize = 10_000;

/// Default limit on the size of all included files together (64 MiB), also
/// counting a file each time.
pub const DEFAULT_MAX_TOTAL_SIZE: u64 = 64 * 1024 * 1024;

/// Attributes consumed by `include` itself (not copied to generated fences).
const OWN_ATTRS: &[&str] = &[
    "src",
    "file",
    "path",
    "as",
    "type",
    "lang",
    "lines",
    "shift",
    "align",
    "header",
    "delimiter",
    "rows",
    "cols",
];

/// The built-in `include` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("include").expand(IncludePlugin::new())
}

/// Expands `:::include` directives (see the [module docs](self)).
#[derive(Debug, Clone)]
pub struct IncludePlugin {
    root: Option<PathBuf>,
    strict: bool,
    align_headings: bool,
    max_file_size: u64,
    max_includes: usize,
    max_total_size: u64,
}

impl Default for IncludePlugin {
    fn default() -> Self {
        Self {
            root: None,
            strict: false,
            align_headings: true,
            max_file_size: DEFAULT_MAX_FILE_SIZE,
            max_includes: DEFAULT_MAX_INCLUDES,
            max_total_size: DEFAULT_MAX_TOTAL_SIZE,
        }
    }
}

impl IncludePlugin {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sandbox root: included paths must resolve inside `dir`.
    pub fn with_root(mut self, dir: impl Into<PathBuf>) -> Self {
        self.root = Some(dir.into());
        self
    }

    /// Fail the compile on include errors instead of warning (default `false`).
    pub fn strict(mut self, yes: bool) -> Self {
        self.strict = yes;
        self
    }

    /// Align included headings under the including heading (default `true`).
    pub fn align_headings(mut self, yes: bool) -> Self {
        self.align_headings = yes;
        self
    }

    /// Largest file that may be included, in bytes (default [`DEFAULT_MAX_FILE_SIZE`]).
    pub fn max_file_size(mut self, bytes: u64) -> Self {
        self.max_file_size = bytes;
        self
    }

    /// Most files included in one document (default [`DEFAULT_MAX_INCLUDES`]).
    pub fn max_includes(mut self, files: usize) -> Self {
        self.max_includes = files;
        self
    }

    /// Largest size of all included files together, in bytes (default
    /// [`DEFAULT_MAX_TOTAL_SIZE`]).
    pub fn max_total_size(mut self, bytes: u64) -> Self {
        self.max_total_size = bytes;
        self
    }
}

impl ExpandPlugin for IncludePlugin {
    fn name(&self) -> &'static str {
        "include"
    }

    fn transform(&self, asset: &mut SiteAsset, ctx: &ExpandContext<'_>) -> Result<(), ExpandError> {
        let doc_dir = ctx
            .source_path
            .and_then(Path::parent)
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .or_else(|| ctx.root_dir.map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let root = self
            .root
            .clone()
            .or_else(|| ctx.root_dir.map(Path::to_path_buf))
            .unwrap_or_else(|| doc_dir.clone());
        let root = std::fs::canonicalize(&root).map_err(|e| {
            ExpandError::message(format!(
                "include root {} is not usable: {e}",
                root.display()
            ))
        })?;
        let top_dir = std::fs::canonicalize(&doc_dir).unwrap_or_else(|_| doc_dir.clone());
        let mut run = Run {
            plugin: self,
            ctx,
            root,
            top_dir,
            chain: Vec::new(),
            file: None,
            included: 0,
            total_size: 0,
            stopped: false,
        };
        if let Some(src) = ctx.source_path
            && let Ok(canon) = std::fs::canonicalize(src)
        {
            run.chain.push(canon);
        }
        run.expand_doc(&mut asset.ast, &doc_dir, ctx.options)
    }
}

/// One include run: settings, the sandbox root and the chain of files being
/// expanded (for cycle detection).
struct Run<'a, 'c> {
    plugin: &'a IncludePlugin,
    ctx: &'a ExpandContext<'c>,
    root: PathBuf,
    /// Canonical directory of the top-level document: image paths in
    /// included files are rewritten relative to it.
    top_dir: PathBuf,
    chain: Vec<PathBuf>,
    /// Name and text of the included file whose nodes are being expanded
    /// (`None` in the main document).
    file: Option<(String, String)>,
    /// Files included so far, and their size together.
    included: usize,
    total_size: u64,
    /// A total limit was reached: the remaining includes are left out, with
    /// one warning for all of them.
    stopped: bool,
}

impl Run<'_, '_> {
    fn expand_doc(
        &mut self,
        nodes: &mut Vec<Value>,
        dir: &Path,
        opts: &ExpandOptions,
    ) -> Result<(), ExpandError> {
        let mut last_level = 0u64;
        self.expand_list(nodes, &mut last_level, dir, opts)
    }

    /// Expand includes in `nodes` (and nested containers) in document order,
    /// tracking the level of the last heading seen.
    fn expand_list(
        &mut self,
        nodes: &mut Vec<Value>,
        last_level: &mut u64,
        dir: &Path,
        opts: &ExpandOptions,
    ) -> Result<(), ExpandError> {
        let mut i = 0;
        while i < nodes.len() {
            match node_type(&nodes[i]) {
                "heading" => {
                    *last_level = nodes[i].get("level").and_then(Value::as_u64).unwrap_or(1);
                }
                "directive" if node_name(&nodes[i]) == "include" => {
                    let replacement = self.resolve(&nodes[i], *last_level, dir, opts)?;
                    let n = replacement.len();
                    nodes.splice(i..=i, replacement);
                    i += n;
                    continue;
                }
                _ => {
                    let node = &mut nodes[i];
                    if let Some(Value::Array(kids)) = node.get_mut("children") {
                        self.expand_list(kids, last_level, dir, opts)?;
                    }
                    if let Some(Value::Array(items)) = node.get_mut("items") {
                        for item in items {
                            if let Some(Value::Array(kids)) = item.get_mut("children") {
                                self.expand_list(kids, last_level, dir, opts)?;
                            }
                        }
                    }
                }
            }
            i += 1;
        }
        Ok(())
    }

    /// Report an include problem: a warning (directive dropped) or, in
    /// strict mode, an error.
    fn fail(&self, node: &Value, code: &str, message: String) -> Result<Vec<Value>, ExpandError> {
        let range = node_range(node);
        // A diagnostic's range is always in the main document.
        let (message, range) = match (&self.file, range) {
            (Some((name, text)), Some([start, _])) => {
                let place = LineIndex::new(text).position(start);
                (format!("{name}:{place}: {message}"), None)
            }
            _ => (message, range),
        };
        if self.plugin.strict {
            return Err(ExpandError::message(message));
        }
        self.ctx.warn(code, message, range);
        Ok(Vec::new())
    }

    /// A path for messages: relative to the root when inside it.
    fn display(&self, p: &Path) -> String {
        p.strip_prefix(&self.root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn resolve(
        &mut self,
        node: &Value,
        last_level: u64,
        dir: &Path,
        opts: &ExpandOptions,
    ) -> Result<Vec<Value>, ExpandError> {
        if self.stopped {
            return Ok(Vec::new());
        }
        let Some(src) = attr_text(node, "src")
            .or_else(|| attr_text(node, "file"))
            .or_else(|| attr_text(node, "path"))
        else {
            return self.fail(
                node,
                "missing_src",
                "include directive needs a `src` attribute".into(),
            );
        };
        let candidate = dir.join(&src);
        let canon = match std::fs::canonicalize(&candidate) {
            Ok(p) => p,
            Err(e) => {
                return self.fail(node, "missing_file", format!("cannot include `{src}`: {e}"));
            }
        };
        if !canon.starts_with(&self.root) {
            return self.fail(
                node,
                "outside_root",
                format!("cannot include `{src}`: the path is outside the include root"),
            );
        }
        if self.chain.contains(&canon) {
            let mut names: Vec<String> = self.chain.iter().map(|p| self.display(p)).collect();
            names.push(self.display(&canon));
            return self.fail(
                node,
                "circular",
                format!("circular include of `{src}`: {}", names.join(" -> ")),
            );
        }
        if self.included >= self.plugin.max_includes {
            self.stopped = true;
            return self.fail(
                node,
                "too_many",
                format!(
                    "cannot include `{src}` or anything after it: the document already includes {} files, the limit",
                    self.included
                ),
            );
        }
        match std::fs::metadata(&canon) {
            Ok(m) if !m.is_file() => {
                return self.fail(
                    node,
                    "read_error",
                    format!("cannot include `{src}`: not a file"),
                );
            }
            Ok(m) if m.len() > self.plugin.max_file_size => {
                return self.fail(
                    node,
                    "too_large",
                    format!(
                        "cannot include `{src}`: {} bytes exceeds the {} byte limit",
                        m.len(),
                        self.plugin.max_file_size
                    ),
                );
            }
            _ => {}
        }
        let content = match std::fs::read_to_string(&canon) {
            Ok(c) => c,
            Err(e) => return self.fail(node, "read_error", format!("cannot include `{src}`: {e}")),
        };
        let size = self.total_size + content.len() as u64;
        if size > self.plugin.max_total_size {
            self.stopped = true;
            return self.fail(
                node,
                "too_large",
                format!(
                    "cannot include `{src}` or anything after it: the included files would exceed {} bytes together, the limit",
                    self.plugin.max_total_size
                ),
            );
        }
        self.total_size = size;
        self.included += 1;
        let ext = canon
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let kind = attr_text(node, "as")
            .or_else(|| attr_text(node, "type"))
            .map(|k| k.to_ascii_lowercase())
            .unwrap_or_else(|| ext.clone());
        match kind.as_str() {
            "md" | "markdown" => {
                self.include_markdown(node, &src, &canon, &content, last_level, opts)
            }
            "csv" | "tsv" => {
                let csv_opts = csv_options(node, kind == "tsv");
                match parse_csv_to_table_ast_str(&content, &csv_opts) {
                    Ok(table) => Ok(vec![table]),
                    Err(e) => {
                        self.fail(node, "parse_error", format!("cannot read CSV `{src}`: {e}"))
                    }
                }
            }
            "json" => match parse_json_data_to_ast(&content) {
                Ok(blocks) => Ok(blocks),
                Err(e) => self.fail(
                    node,
                    "parse_error",
                    format!("cannot read JSON `{src}`: {e}"),
                ),
            },
            "yaml" | "yml" => Ok(self.include_yaml(node, &src, &content)),
            "mmd" | "mermaid" => {
                let mut fence = parse_mermaid_to_fenced_ast(&content, &passthrough_attrs(node));
                copy_id_classes(node, &mut fence);
                Ok(vec![fence])
            }
            _ => {
                let lang = attr_text(node, "lang").unwrap_or_else(|| {
                    if kind == "code" || kind == ext {
                        if is_known_code_extension(&ext) {
                            extension_to_language(&ext).to_string()
                        } else {
                            "text".to_string()
                        }
                    } else {
                        kind.clone()
                    }
                });
                let text = match attr_text(node, "lines").and_then(|l| parse_range(&l)) {
                    Some((a, b)) => content
                        .lines()
                        .skip(a - 1)
                        .take(b + 1 - a)
                        .collect::<Vec<_>>()
                        .join("\n"),
                    None => content,
                };
                Ok(vec![code_fence(node, &lang, &text)])
            }
        }
    }

    fn include_markdown(
        &mut self,
        node: &Value,
        src: &str,
        canon: &Path,
        content: &str,
        last_level: u64,
        opts: &ExpandOptions,
    ) -> Result<Vec<Value>, ExpandError> {
        let nested = match opts.nested() {
            Ok(o) => o.with_source_path(canon),
            Err(e) => {
                return self.fail(
                    node,
                    "max_depth",
                    format!("cannot include `{src}`: {}", e.message),
                );
            }
        };
        let out = match parse_document_with_mode(content, nested.parse_mode) {
            Ok(o) => o,
            Err(e) => return self.fail(node, "parse_error", format!("cannot parse `{src}`: {e}")),
        };
        let name = self.display(canon);
        let lines = LineIndex::new(content);
        for d in out.diagnostics {
            let place = match d.range {
                Some([start, _]) => format!("{name}:{}", lines.position(start)),
                None => name.clone(),
            };
            self.ctx.report(Diagnostic {
                message: format!("{place}: {}", d.message),
                range: None,
                ..d
            });
        }
        let mut blocks = out.asset.ast;
        let dir = canon.parent().unwrap_or(Path::new("."));
        // Before nested includes expand: their images get their own prefix.
        if let Some(prefix) = relative_dir(&self.top_dir, dir) {
            rebase_images(&mut blocks, &prefix);
        }
        self.chain.push(canon.to_path_buf());
        let outer = self.file.replace((name, content.to_string()));
        let result = self.expand_doc(&mut blocks, dir, &nested);
        self.file = outer;
        self.chain.pop();
        result?;
        // They are positions in the included file, not in the main document.
        strip_ranges(&mut blocks);

        let explicit = attr(node, "shift")
            .and_then(|v| v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()));
        let align = self.plugin.align_headings && attr_bool(node, "align") != Some(false);
        let shift = match explicit {
            Some(s) => s,
            None if align && last_level > 0 => match min_heading_level(&blocks) {
                Some(min) => last_level as i64 + 1 - min as i64,
                None => 0,
            },
            None => 0,
        };
        if shift != 0 {
            shift_headings(&mut blocks, shift);
        }
        Ok(blocks)
    }

    fn include_yaml(&self, node: &Value, src: &str, content: &str) -> Vec<Value> {
        match yaml_to_blocks(content) {
            Some(blocks) => blocks,
            None => {
                self.ctx.warn(
                    "yaml_fallback",
                    format!(
                        "`{src}` is not a YAML mapping in the supported subset; included as a code block"
                    ),
                    None,
                );
                vec![code_fence(node, "yaml", content)]
            }
        }
    }
}

/// Parse YAML through `markplus_core`'s frontmatter parser (the only YAML
/// reader core exposes): a mapping becomes JSON, then a `definition_list`.
/// `None` when the text is not a mapping in that subset, or contains a
/// `---` / `...` line that would end the frontmatter block early.
fn yaml_to_blocks(content: &str) -> Option<Vec<Value>> {
    if content
        .lines()
        .any(|l| matches!(l.trim_end(), "---" | "..."))
    {
        return None;
    }
    let doc = format!("---\n{}\n---\n", content.trim_end());
    let asset = markplus_core::parse_document(&doc).ok()?;
    let meta = asset.meta.filter(Value::is_object)?;
    parse_json_data_to_ast(&meta.to_string()).ok()
}

/// A `fenced` node with `lang`, the directive's pass-through attributes,
/// `id` and classes.
fn code_fence(node: &Value, lang: &str, text: &str) -> Value {
    let mut fence = Map::new();
    fence.insert("t".into(), json!("fenced"));
    fence.insert("name".into(), json!(lang));
    let attrs = passthrough_attrs(node);
    if !attrs.is_empty() {
        fence.insert("attrs".into(), Value::Object(attrs));
    }
    fence.insert("raw".into(), json!(text.trim_end()));
    let mut fence = Value::Object(fence);
    copy_id_classes(node, &mut fence);
    fence
}

fn passthrough_attrs(node: &Value) -> Map<String, Value> {
    node.get("attrs")
        .and_then(Value::as_object)
        .map(|a| {
            a.iter()
                .filter(|(k, _)| !OWN_ATTRS.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn copy_id_classes(from: &Value, to: &mut Value) {
    let Some(obj) = to.as_object_mut() else {
        return;
    };
    for key in ["id", "classes"] {
        if let Some(v) = from.get(key) {
            obj.insert(key.into(), v.clone());
        }
    }
}

fn csv_options(node: &Value, tsv: bool) -> CsvReadOptions {
    let mut o = CsvReadOptions {
        header: attr_bool(node, "header").unwrap_or(true),
        ..CsvReadOptions::default()
    };
    if tsv {
        o.delimiter = b'\t';
    }
    if let Some(d) = attr_text(node, "delimiter") {
        o.delimiter = match d.as_str() {
            "tab" | "\\t" | "\t" => b'\t',
            "space" => b' ',
            s if s.len() == 1 => s.as_bytes()[0],
            _ => o.delimiter,
        };
    }
    o.row_range = attr_text(node, "rows").and_then(|r| parse_range(&r));
    o.col_range = attr_text(node, "cols").and_then(|r| parse_range(&r));
    o
}

/// `"a-b"` or `"a"` (1-based, inclusive, `a <= b`).
fn parse_range(s: &str) -> Option<(usize, usize)> {
    let (a, b) = match s.split_once('-') {
        Some((a, b)) => (a.trim().parse().ok()?, b.trim().parse().ok()?),
        None => {
            let n = s.trim().parse().ok()?;
            (n, n)
        }
    };
    (a >= 1 && a <= b).then_some((a, b))
}

/// `to` relative to `from` as a `/`-separated prefix ending in `/`
/// (`chapters/`, `../shared/`); `None` when they are the same directory or
/// share no common root (e.g. different drives).
fn relative_dir(from: &Path, to: &Path) -> Option<String> {
    let from: Vec<_> = from.components().collect();
    let to: Vec<_> = to.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    if common == 0 || (common == from.len() && common == to.len()) {
        return None;
    }
    let mut out = String::new();
    for _ in common..from.len() {
        out.push_str("../");
    }
    for c in &to[common..] {
        out.push_str(&c.as_os_str().to_string_lossy());
        out.push('/');
    }
    Some(out)
}

/// A relative file path: not empty, not a URL (`scheme:`), not absolute,
/// not a fragment or protocol-relative.
fn is_relative_path(src: &str) -> bool {
    if src.is_empty() || src.starts_with(['/', '\\', '#', '?']) {
        return false;
    }
    let scheme_end = src.find([':', '/', '\\', '?', '#']);
    !matches!(scheme_end, Some(i) if src.as_bytes()[i] == b':')
}

/// Prefix the relative `src` of every non-wikilink image with `prefix`.
fn rebase_images(nodes: &mut [Value], prefix: &str) {
    crate::plugins::util::walk_mut(nodes, &mut |n| {
        if node_type(n) != "image" || attr_bool(n, "wikilink") == Some(true) {
            return;
        }
        if let Some(Value::String(src)) = n.get_mut("src")
            && is_relative_path(src)
        {
            let rest = src.strip_prefix("./").unwrap_or(src);
            *src = format!("{prefix}{rest}");
        }
    });
}

/// Remove `range` from nodes parsed from another file (their offsets refer
/// to that file, not the including document).
fn strip_ranges(nodes: &mut [Value]) {
    crate::plugins::util::walk_mut(nodes, &mut |n| {
        if let Some(obj) = n.as_object_mut() {
            obj.remove("range");
        }
    });
}

fn min_heading_level(nodes: &[Value]) -> Option<u64> {
    let mut min: Option<u64> = None;
    let mut copy = nodes.to_vec();
    crate::plugins::util::walk_mut(&mut copy, &mut |n| {
        if node_type(n) == "heading" {
            let l = n.get("level").and_then(Value::as_u64).unwrap_or(1);
            min = Some(min.map_or(l, |m| m.min(l)));
        }
    });
    min
}

fn shift_headings(nodes: &mut [Value], shift: i64) {
    crate::plugins::util::walk_mut(nodes, &mut |n| {
        if node_type(n) == "heading" {
            let l = n.get("level").and_then(Value::as_i64).unwrap_or(1);
            n["level"] = json!((l + shift).clamp(1, 6));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_and_csv_options() {
        assert_eq!(parse_range("2-5"), Some((2, 5)));
        assert_eq!(parse_range("3"), Some((3, 3)));
        assert_eq!(parse_range("5-2"), None);
        assert_eq!(parse_range("0"), None);
        assert_eq!(parse_range("x"), None);
        let n =
            json!({ "attrs": { "delimiter": "tab", "header": false, "rows": "1-2", "cols": "2" } });
        let o = csv_options(&n, false);
        assert_eq!(o.delimiter, b'\t');
        assert!(!o.header);
        assert_eq!(o.row_range, Some((1, 2)));
        assert_eq!(o.col_range, Some((2, 2)));
        for (d, b) in [(";", b';'), ("space", b' '), ("bad", b',')] {
            let n = json!({ "attrs": { "delimiter": d } });
            assert_eq!(csv_options(&n, false).delimiter, b);
        }
        assert_eq!(csv_options(&json!({}), true).delimiter, b'\t');
    }

    #[test]
    fn yaml_subset_and_fallbacks() {
        let b = yaml_to_blocks("name: x\ntags: [a, b]\n").unwrap();
        assert_eq!(b[0]["t"], "definition_list");
        assert!(yaml_to_blocks("- a\n- b\n").is_none());
        assert!(yaml_to_blocks("a: 1\n---\nb: 2\n").is_none());
        assert!(yaml_to_blocks("# only a comment\n").is_none());
    }

    #[test]
    fn image_paths_are_rebased() {
        let base = Path::new("/docs");
        assert_eq!(relative_dir(base, Path::new("/docs")), None);
        assert_eq!(
            relative_dir(base, Path::new("/docs/ch/a")).as_deref(),
            Some("ch/a/")
        );
        assert_eq!(
            relative_dir(base, Path::new("/shared")).as_deref(),
            Some("../shared/")
        );

        for s in ["fig.png", "./a/b.png", "my pic.png"] {
            assert!(is_relative_path(s), "{s}");
        }
        for s in [
            "",
            "/x.png",
            "\\\\srv\\x.png",
            "#top",
            "https://x/y.png",
            "data:image/png;base64,AA",
            "C:\\x.png",
            "//cdn/x.png",
        ] {
            assert!(!is_relative_path(s), "{s}");
        }

        let mut nodes = vec![json!({"t": "paragraph", "children": [
            {"t": "image", "src": "./fig.png", "alt": "a"},
            {"t": "image", "src": "https://x/y.png"},
            {"t": "image", "src": "Note.png", "attrs": {"wikilink": true}},
        ]})];
        rebase_images(&mut nodes, "ch/");
        let kids = nodes[0]["children"].as_array().unwrap();
        assert_eq!(kids[0]["src"], "ch/fig.png");
        assert_eq!(kids[1]["src"], "https://x/y.png");
        assert_eq!(kids[2]["src"], "Note.png");
    }

    #[test]
    fn heading_shift_clamps() {
        let mut b = vec![
            json!({ "t": "heading", "level": 1, "children": [] }),
            json!({ "t": "directive", "name": "x", "children": [{ "t": "heading", "level": 6, "children": [] }] }),
        ];
        assert_eq!(min_heading_level(&b), Some(1));
        shift_headings(&mut b, 2);
        assert_eq!(b[0]["level"], 3);
        assert_eq!(b[1]["children"][0]["level"], 6);
        shift_headings(&mut b, -9);
        assert_eq!(b[0]["level"], 1);
        assert_eq!(min_heading_level(&[]), None);
    }
}
