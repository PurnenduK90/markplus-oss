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

//! `columns` / `col`: side-by-side columns.
//!
//! ```markdown
//! :::columns {gap=2em}
//! :::col {width=30%}
//! Left
//! :::
//! :::col
//! Right
//! :::
//! :::/columns
//!
//! :::columns
//! First column
//!
//! ---
//!
//! Second column
//! :::
//! ```
//!
//! - With `col` children, each `col` is a column (any other child becomes a
//!   column of its own). Without `col` children, thematic breaks (`---`)
//!   separate the columns.
//! - `columns` attribute `gap`: a CSS length (default `1rem` / `1em`).
//! - `col` attribute `width`: a CSS length, a percentage or `Nfr`.
//!   Invalid values are ignored (never passed through).
//!
//! **HTML** is a wrapping flexbox (`.mp-columns` / `.mp-col`; columns stack
//! on narrow screens). **Typst** uses `#columns(n, gutter)[… #colbreak() …]`
//! when no column has a width, else `#grid(columns: (…))`.

use markplus_render::filters::escape_html;
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use markplus_render::{Assets, Target};
use serde_json::Value;

use crate::Plugin;
use crate::plugins::css::{is_length, typst_length};
use crate::plugins::util::{attr_text, html_id_class, node_name, node_type};

/// The built-in `columns` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("columns")
        .render(ColumnsPlugin)
        .render(ColPlugin)
}

/// Renders `columns` directives (and the `col` directives inside them).
#[derive(Debug, Clone, Copy, Default)]
pub struct ColumnsPlugin;

/// Renders a `col` directive found outside `columns` (as a plain block).
#[derive(Debug, Clone, Copy, Default)]
pub struct ColPlugin;

const COLUMNS_CSS: &str = "\
.mp-columns{display:flex;flex-wrap:wrap;gap:var(--mp-columns-gap,1rem);margin:1em 0}
.mp-col{flex:1 1 0;min-width:min(100%,12rem)}
.mp-col>:first-child{margin-top:0}.mp-col>:last-child{margin-bottom:0}";

/// One column: its blocks and optional width.
struct Column<'a> {
    node: Option<&'a Value>,
    blocks: Vec<&'a Value>,
    width: Option<String>,
}

fn is_col(node: &Value) -> bool {
    node_type(node) == "directive" && node_name(node) == "col"
}

/// A validated width: CSS length / percentage, or `Nfr`.
fn valid_width(v: &str) -> Option<String> {
    let v = v.trim().to_ascii_lowercase();
    if is_length(&v) || (v.ends_with("fr") && typst_length(&v).is_some()) {
        Some(v)
    } else {
        None
    }
}

fn split_columns(children: &[Value]) -> Vec<Column<'_>> {
    if children.iter().any(is_col) {
        return children
            .iter()
            .map(|c| {
                if is_col(c) {
                    Column {
                        node: Some(c),
                        blocks: node_children(c).iter().collect(),
                        width: attr_text(c, "width").and_then(|w| valid_width(&w)),
                    }
                } else {
                    Column {
                        node: None,
                        blocks: vec![c],
                        width: None,
                    }
                }
            })
            .collect();
    }
    let mut cols = vec![Column {
        node: None,
        blocks: Vec::new(),
        width: None,
    }];
    for c in children {
        if node_type(c) == "hr" {
            cols.push(Column {
                node: None,
                blocks: Vec::new(),
                width: None,
            });
        } else {
            cols.last_mut().expect("non-empty").blocks.push(c);
        }
    }
    cols
}

fn render_column_blocks(col: &Column<'_>, cx: &mut RenderCx<'_>) {
    for b in &col.blocks {
        cx.render_blocks(std::slice::from_ref(*b));
    }
}

impl RenderPlugin for ColumnsPlugin {
    fn name(&self) -> &str {
        "columns"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let cols = split_columns(node_children(node));
        let gap = attr_text(node, "gap").filter(|g| is_length(g));
        match cx.target() {
            Target::Html => {
                let style = gap
                    .as_ref()
                    .map(|g| format!(" style=\"--mp-columns-gap: {}\"", escape_html(g)))
                    .unwrap_or_default();
                cx.push_str(&format!(
                    "<div{}{style}>\n",
                    html_id_class(node, &["mp-columns"])
                ));
                for col in &cols {
                    let attrs = col.node.map_or_else(
                        || " class=\"mp-col\"".to_string(),
                        |n| html_id_class(n, &["mp-col"]),
                    );
                    let style = col
                        .width
                        .as_ref()
                        .map(|w| {
                            let basis = if w.ends_with("fr") {
                                format!("flex: {} 1 0", w.trim_end_matches("fr"))
                            } else {
                                format!("flex: 0 0 {w}")
                            };
                            format!(" style=\"{}\"", escape_html(&basis))
                        })
                        .unwrap_or_default();
                    cx.push_str(&format!("<div{attrs}{style}>\n"));
                    render_column_blocks(col, cx);
                    cx.push_str("</div>\n");
                }
                cx.push_str("</div>\n");
            }
            Target::Typst => {
                let gutter = gap
                    .as_deref()
                    .and_then(typst_length)
                    .filter(|g| !g.ends_with("fr"))
                    .unwrap_or_else(|| "1em".to_string());
                if cols.iter().any(|c| c.width.is_some()) {
                    let widths: Vec<String> = cols
                        .iter()
                        .map(|c| {
                            c.width
                                .as_deref()
                                .and_then(typst_length)
                                .unwrap_or_else(|| "1fr".to_string())
                        })
                        .collect();
                    cx.push_str(&format!(
                        "#grid(columns: ({},), column-gutter: {gutter},\n",
                        widths.join(", ")
                    ));
                    for col in &cols {
                        cx.push_str("[\n");
                        render_column_blocks(col, cx);
                        cx.push_str("],\n");
                    }
                    cx.push_str(")\n\n");
                } else {
                    cx.push_str(&format!(
                        "#columns({}, gutter: {gutter})[\n",
                        cols.len().max(1)
                    ));
                    for (i, col) in cols.iter().enumerate() {
                        if i > 0 {
                            cx.push_str("#colbreak()\n");
                        }
                        render_column_blocks(col, cx);
                    }
                    cx.push_str("]\n\n");
                }
            }
        }
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        if target == Target::Html {
            a.push_css(COLUMNS_CSS);
        }
        a
    }
}

impl RenderPlugin for ColPlugin {
    fn name(&self) -> &str {
        "col"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        match cx.target() {
            Target::Html => {
                cx.push_str(&format!("<div{}>\n", html_id_class(node, &["mp-col"])));
                cx.render_blocks(node_children(node));
                cx.push_str("</div>\n");
            }
            Target::Typst => cx.render_blocks(node_children(node)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_are_validated() {
        assert_eq!(valid_width("30%").as_deref(), Some("30%"));
        assert_eq!(valid_width("2FR").as_deref(), Some("2fr"));
        assert_eq!(valid_width("10rem").as_deref(), Some("10rem"));
        assert_eq!(valid_width("calc(1px)"), None);
        assert_eq!(valid_width("0fr"), None);
    }
}
