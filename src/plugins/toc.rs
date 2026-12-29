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

//! `toc`: table of contents.
//!
//! [`TocExpandPlugin`] stores the document's headings in
//! `asset.plugin_data["toc"]` as `[{ "level", "text", "slug" }, …]`. Slugs
//! come from `markplus_render::context::build_toc`, the same function and
//! deduplication (`foo`, `foo-1`, …) the HTML renderer uses for heading
//! `id`s, so `#slug` links always resolve. Register it **after** plugins
//! that add headings (`include`).
//!
//! A `:::toc` directive places a table of contents in the body:
//!
//! ```markdown
//! :::toc {title="Contents" depth=3}
//! :::
//! ```
//!
//! [`TocExpandPlugin`] copies the entries (filtered to `depth`, default 3)
//! into the directive's `data.toc`; [`TocPlugin`] renders them as a nested
//! `<nav class="mp-toc">` list in HTML and as `#outline(depth: …)` in Typst.

use crate::expand::{
    ExpandContext, ExpandError, ExpandPlugin, ensure_node_data, ensure_plugin_data,
};
use markplus_core::json::SiteAsset;
use markplus_render::filters::{escape_html, escape_typst};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin};
use markplus_render::{Assets, Target};
use serde_json::{Value, json};

use crate::Plugin;
use crate::plugins::util::{attr, attr_text, html_id_class, node_name, node_type, walk_mut};

/// Default `depth` of a `:::toc` directive.
pub const DEFAULT_TOC_DEPTH: u64 = 3;

/// The built-in `toc` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("toc")
        .expand(TocExpandPlugin::new())
        .render(TocPlugin)
}

/// Collects headings into `plugin_data["toc"]` and fills `:::toc` directives.
#[derive(Debug, Clone)]
pub struct TocExpandPlugin {
    min_level: u64,
    max_level: u64,
}

impl Default for TocExpandPlugin {
    fn default() -> Self {
        Self {
            min_level: 1,
            max_level: 6,
        }
    }
}

impl TocExpandPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    /// Only keep headings with `min <= level <= max` in `plugin_data["toc"]`
    /// (default `1..=6`).
    pub fn levels(mut self, min: u64, max: u64) -> Self {
        self.min_level = min.clamp(1, 6);
        self.max_level = max.clamp(self.min_level, 6);
        self
    }
}

fn entry_level(e: &Value) -> u64 {
    e.get("level").and_then(Value::as_u64).unwrap_or(1)
}

impl ExpandPlugin for TocExpandPlugin {
    fn name(&self) -> &'static str {
        "toc"
    }

    fn transform(
        &self,
        asset: &mut SiteAsset,
        _ctx: &ExpandContext<'_>,
    ) -> Result<(), ExpandError> {
        let all = markplus_render::context::build_toc(&asset.ast);
        walk_mut(&mut asset.ast, &mut |node| {
            if node_type(node) == "directive" && node_name(node) == "toc" {
                let depth = toc_depth(node);
                let entries: Vec<Value> = all
                    .iter()
                    .filter(|e| entry_level(e) <= depth)
                    .cloned()
                    .collect();
                if let Some(data) = ensure_node_data(node) {
                    data.insert("toc".into(), Value::Array(entries));
                }
            }
        });
        let entries: Vec<Value> = all
            .into_iter()
            .filter(|e| (self.min_level..=self.max_level).contains(&entry_level(e)))
            .collect();
        ensure_plugin_data(asset).insert("toc".into(), Value::Array(entries));
        Ok(())
    }
}

fn toc_depth(node: &Value) -> u64 {
    attr(node, "depth")
        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok()))
        .unwrap_or(DEFAULT_TOC_DEPTH)
        .clamp(1, 6)
}

/// Renders `:::toc` directives from the `data.toc` that
/// [`TocExpandPlugin`] filled (HTML), or as `#outline` (Typst).
#[derive(Debug, Clone, Copy, Default)]
pub struct TocPlugin;

const TOC_CSS: &str = "\
.mp-toc{margin:1em 0;padding:.75em 1em;border:1px solid #d0d7de;border-radius:6px}
.mp-toc-title{font-weight:600;margin:0 0 .4em}
.mp-toc ol{list-style:none;margin:0;padding-left:1.1em}
.mp-toc>ol{padding-left:0}";

impl RenderPlugin for TocPlugin {
    fn name(&self) -> &str {
        "toc"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let title = attr_text(node, "title");
        match cx.target() {
            Target::Html => {
                let entries = node
                    .get("data")
                    .and_then(|d| d.get("toc"))
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let label = title.as_deref().unwrap_or("Contents");
                let mut out = format!(
                    "<nav{} aria-label=\"{}\">\n",
                    html_id_class(node, &["mp-toc"]),
                    escape_html(label)
                );
                if let Some(t) = &title {
                    out.push_str(&format!(
                        "<p class=\"mp-toc-title\">{}</p>\n",
                        escape_html(t)
                    ));
                }
                out.push_str(&nested_list(entries));
                out.push_str("</nav>\n");
                cx.push_str(&out);
            }
            Target::Typst => {
                let title_arg = match &title {
                    Some(t) => format!("[{}]", escape_typst(t)),
                    None => "none".to_string(),
                };
                cx.push_str(&format!(
                    "#outline(title: {title_arg}, depth: {})\n\n",
                    toc_depth(node)
                ));
            }
        }
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        if target == Target::Html {
            a.push_css(TOC_CSS);
        }
        a
    }
}

/// Render entries as nested `<ol>` lists following heading levels (a jump of
/// several levels opens one nested list).
fn nested_list(entries: &[Value]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let base = entries.iter().map(entry_level).min().unwrap_or(1);
    let mut out = String::from("<ol>\n");
    // Stack of open list levels; the first list is at `base`.
    let mut stack: Vec<u64> = vec![base];
    let mut item_open = false;
    for e in entries {
        let level = entry_level(e).max(base);
        let top = *stack.last().expect("non-empty");
        if level > top && item_open {
            out.push_str("\n<ol>\n");
            stack.push(level);
        } else {
            while stack.len() > 1 && level < *stack.last().expect("non-empty") {
                out.push_str("</li>\n</ol>\n");
                stack.pop();
            }
            if item_open {
                out.push_str("</li>\n");
            }
        }
        let text = e.get("text").and_then(Value::as_str).unwrap_or("");
        let slug = e.get("slug").and_then(Value::as_str).unwrap_or("");
        out.push_str(&format!(
            "<li><a href=\"#{}\">{}</a>",
            escape_html(slug),
            escape_html(text)
        ));
        item_open = true;
    }
    out.push_str("</li>\n");
    for _ in 1..stack.len() {
        out.push_str("</ol>\n</li>\n");
    }
    out.push_str("</ol>\n");
    out
}

/// A TOC entry (exposed for tests and callers building their own lists).
pub fn toc_entry(level: u64, text: &str, slug: &str) -> Value {
    json!({ "level": level, "text": text, "slug": slug })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_list_follows_levels() {
        let e = [
            toc_entry(1, "A", "a"),
            toc_entry(2, "B", "b"),
            toc_entry(4, "C <x>", "c"),
            toc_entry(2, "D", "d"),
            toc_entry(1, "E", "e"),
        ];
        let html = nested_list(&e);
        assert_eq!(
            html,
            "<ol>\n<li><a href=\"#a\">A</a>\n<ol>\n<li><a href=\"#b\">B</a>\n<ol>\n<li><a href=\"#c\">C &lt;x&gt;</a></li>\n</ol>\n</li>\n<li><a href=\"#d\">D</a></li>\n</ol>\n</li>\n<li><a href=\"#e\">E</a></li>\n</ol>\n"
        );
        assert_eq!(nested_list(&[]), "");
        // Deeper first entry, unclosed nesting at the end.
        let html = nested_list(&[toc_entry(2, "X", "x"), toc_entry(3, "Y", "y")]);
        assert!(html.ends_with("</li>\n</ol>\n</li>\n</ol>\n"));
    }

    #[test]
    fn depth_and_levels() {
        assert_eq!(toc_depth(&json!({ "attrs": { "depth": "9" } })), 6);
        assert_eq!(toc_depth(&json!({})), DEFAULT_TOC_DEPTH);
        let p = TocExpandPlugin::new().levels(3, 1);
        assert_eq!((p.min_level, p.max_level), (3, 3));
    }
}
