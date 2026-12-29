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

//! `callout`: admonition boxes.
//!
//! ```markdown
//! :::callout {kind=warning title="Limits"}
//! Stay below 5 V.
//! :::
//!
//! :::tip {open=false}
//! Collapsed by default.
//! :::
//!
//! > [!NOTE]
//! > A GFM alert renders the same way.
//! ```
//!
//! - `kind`: `note` (default) | `tip` | `important` | `warning` | `caution`.
//! - `title`: heading text (default: the capitalized kind).
//! - `open`: when present the callout is collapsible (`<details>`), expanded
//!   when `open=true` (or a bare `open` flag), collapsed when `open=false`.
//!
//! [`CalloutExpandPlugin`] rewrites the shorthand directives (`:::note`,
//! `:::tip`, …) and GFM alert blockquotes into `callout` directives, checks
//! `kind` (an unknown kind warns `callout.unknown_kind` and becomes `note`)
//! and stores the resolved `{kind, title, collapsible, open}` in `data`.
//! [`CalloutPlugin`] renders `callout` directives, with or without that data.

use crate::expand::{ExpandContext, ExpandError, ExpandPlugin, ensure_node_data};
use markplus_core::json::SiteAsset;
use markplus_render::filters::{escape_html, escape_typst_string};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use markplus_render::{Assets, Target};
use serde_json::{Map, Value, json};

use crate::Plugin;
use crate::plugins::util::{
    attr, attr_bool, attr_str, capitalize, html_id_class, node_name, node_type, walk_mut,
};

/// The callout kinds, in GFM alert order.
pub const CALLOUT_KINDS: &[&str] = &["note", "tip", "important", "warning", "caution"];

/// Resolved callout settings.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CalloutInfo {
    kind: String,
    title: String,
    collapsible: bool,
    open: bool,
}

/// Resolve a `callout` directive: prefer `data` written by
/// [`CalloutExpandPlugin`], else read `attrs`.
fn callout_info(node: &Value) -> CalloutInfo {
    if let Some(d) = node.get("data").and_then(Value::as_object)
        && let Some(kind) = d.get("kind").and_then(Value::as_str)
        && CALLOUT_KINDS.contains(&kind)
    {
        return CalloutInfo {
            kind: kind.to_string(),
            title: d
                .get("title")
                .and_then(Value::as_str)
                .map_or_else(|| capitalize(kind), str::to_string),
            collapsible: d.get("collapsible").and_then(Value::as_bool) == Some(true),
            open: d.get("open").and_then(Value::as_bool) != Some(false),
        };
    }
    let kind = attr_str(node, "kind")
        .map(str::to_ascii_lowercase)
        .filter(|k| CALLOUT_KINDS.contains(&k.as_str()))
        .unwrap_or_else(|| "note".to_string());
    let title = attr_str(node, "title").map_or_else(|| capitalize(&kind), str::to_string);
    CalloutInfo {
        kind,
        title,
        collapsible: attr(node, "open").is_some(),
        open: attr_bool(node, "open").unwrap_or(true),
    }
}

// ---------------------------------------------------------------------------
// Expand part
// ---------------------------------------------------------------------------

/// The built-in `callout` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("callout")
        .expand(CalloutExpandPlugin::new())
        .render(CalloutPlugin)
}

/// Normalizes callouts (see the [module docs](self)).
#[derive(Debug, Clone)]
pub struct CalloutExpandPlugin {
    convert_alerts: bool,
}

impl Default for CalloutExpandPlugin {
    fn default() -> Self {
        Self {
            convert_alerts: true,
        }
    }
}

impl CalloutExpandPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether GFM alert blockquotes (`> [!NOTE]`) become `callout`
    /// directives (default `true`).
    pub fn convert_alerts(mut self, yes: bool) -> Self {
        self.convert_alerts = yes;
        self
    }
}

impl ExpandPlugin for CalloutExpandPlugin {
    fn name(&self) -> &'static str {
        "callout"
    }

    fn transform(&self, asset: &mut SiteAsset, ctx: &ExpandContext<'_>) -> Result<(), ExpandError> {
        walk_mut(&mut asset.ast, &mut |node| {
            match node_type(node) {
                "blockquote" if self.convert_alerts => alert_to_callout(node),
                "directive" => {
                    let name = node_name(node).to_ascii_lowercase();
                    if name != "callout" && CALLOUT_KINDS.contains(&name.as_str()) {
                        shorthand_to_callout(node, &name);
                    }
                }
                _ => {}
            }
            if node_type(node) == "directive" && node_name(node) == "callout" {
                resolve(node, ctx);
            }
        });
        Ok(())
    }
}

fn alert_to_callout(node: &mut Value) {
    let Some(kind) = node.get("kind").and_then(Value::as_str).map(str::to_string) else {
        return;
    };
    let obj = node.as_object_mut().expect("blockquote is an object");
    obj.remove("kind");
    obj.insert("t".into(), json!("directive"));
    obj.insert("name".into(), json!("callout"));
    let mut attrs = Map::new();
    attrs.insert("kind".into(), json!(kind));
    obj.insert("attrs".into(), Value::Object(attrs));
    obj.entry("children").or_insert_with(|| json!([]));
}

fn shorthand_to_callout(node: &mut Value, kind: &str) {
    let obj = node.as_object_mut().expect("directive is an object");
    obj.insert("name".into(), json!("callout"));
    let attrs = obj
        .entry("attrs")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(a) = attrs.as_object_mut() {
        a.entry("kind").or_insert_with(|| json!(kind));
    }
}

fn resolve(node: &mut Value, ctx: &ExpandContext<'_>) {
    if let Some(kind) = attr(node, "kind") {
        let ok = kind
            .as_str()
            .is_some_and(|k| CALLOUT_KINDS.contains(&k.to_ascii_lowercase().as_str()));
        if !ok {
            let range = node.get("range").and_then(|r| {
                let a = r.as_array()?;
                Some([a.first()?.as_u64()? as usize, a.get(1)?.as_u64()? as usize])
            });
            ctx.warn(
                "unknown_kind",
                format!(
                    "unknown callout kind {kind}; expected one of {}",
                    CALLOUT_KINDS.join(", ")
                ),
                range,
            );
        }
    }
    let info = callout_info(&strip_data(node));
    if let Some(data) = ensure_node_data(node) {
        data.insert("kind".into(), json!(info.kind));
        data.insert("title".into(), json!(info.title));
        data.insert("collapsible".into(), json!(info.collapsible));
        data.insert("open".into(), json!(info.open));
    }
}

/// The node without `data` and `children` (so [`callout_info`] reads `attrs`).
fn strip_data(node: &Value) -> Value {
    let mut copy = Map::new();
    if let Some(a) = node.get("attrs") {
        copy.insert("attrs".into(), a.clone());
    }
    Value::Object(copy)
}

// ---------------------------------------------------------------------------
// Render part
// ---------------------------------------------------------------------------

/// Renders `callout` directives (see the [module docs](self)).
#[derive(Debug, Clone, Copy, Default)]
pub struct CalloutPlugin;

const CALLOUT_CSS: &str = "\
.mp-callout{margin:1em 0;padding:.75em 1em;border-left:4px solid var(--mp-callout-color,#0969da);border-radius:4px;background:color-mix(in srgb,var(--mp-callout-color,#0969da) 8%,transparent)}
.mp-callout>.mp-callout-title{margin:0 0 .4em;font-weight:600;color:var(--mp-callout-color,#0969da)}
.mp-callout>summary.mp-callout-title{cursor:pointer}
details.mp-callout:not([open])>.mp-callout-title{margin:0}
.mp-callout-body>:first-child{margin-top:0}.mp-callout-body>:last-child{margin-bottom:0}
.mp-callout-note{--mp-callout-color:#0969da}.mp-callout-tip{--mp-callout-color:#1a7f37}
.mp-callout-important{--mp-callout-color:#8250df}.mp-callout-warning{--mp-callout-color:#9a6700}
.mp-callout-caution{--mp-callout-color:#cf222e}";

const CALLOUT_TYPST: &str = r##"#let mp-callout-colors = (note: rgb("#0969da"), tip: rgb("#1a7f37"), important: rgb("#8250df"), warning: rgb("#9a6700"), caution: rgb("#cf222e"))
#let mp-callout(kind: "note", title: none, body) = {
  let c = mp-callout-colors.at(kind, default: rgb("#0969da"))
  block(width: 100%, inset: (left: 10pt, rest: 8pt), radius: 3pt, stroke: (left: 3pt + c), fill: c.lighten(92%), breakable: true)[
    #if title != none [#text(weight: "bold", fill: c)[#title] \ ]
    #body
  ]
}"##;

impl RenderPlugin for CalloutPlugin {
    fn name(&self) -> &str {
        "callout"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let info = callout_info(node);
        let children = node_children(node);
        match cx.target() {
            Target::Html => {
                let kind_class = format!("mp-callout-{}", info.kind);
                let attrs = html_id_class(node, &["mp-callout", &kind_class]);
                let title = escape_html(&info.title);
                if info.collapsible {
                    let open = if info.open { " open" } else { "" };
                    cx.push_str(&format!(
                        "<details{attrs} data-kind=\"{}\"{open}>\n<summary class=\"mp-callout-title\">{title}</summary>\n<div class=\"mp-callout-body\">\n",
                        info.kind
                    ));
                    cx.render_blocks(children);
                    cx.push_str("</div>\n</details>\n");
                } else {
                    cx.push_str(&format!(
                        "<aside{attrs} role=\"note\" data-kind=\"{}\">\n<p class=\"mp-callout-title\">{title}</p>\n<div class=\"mp-callout-body\">\n",
                        info.kind
                    ));
                    cx.render_blocks(children);
                    cx.push_str("</div>\n</aside>\n");
                }
            }
            Target::Typst => {
                // Print has no collapsed state: collapsible callouts are expanded.
                cx.push_str(&format!(
                    "#mp-callout(kind: \"{}\", title: \"{}\")[\n",
                    info.kind,
                    escape_typst_string(&info.title)
                ));
                cx.render_blocks(children);
                cx.push_str("]\n\n");
            }
        }
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        match target {
            Target::Html => a.push_css(CALLOUT_CSS),
            Target::Typst => a.push_preamble(CALLOUT_TYPST),
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_from_attrs_and_data() {
        let n = json!({ "attrs": { "kind": "TIP", "open": false } });
        assert_eq!(
            callout_info(&n),
            CalloutInfo {
                kind: "tip".into(),
                title: "Tip".into(),
                collapsible: true,
                open: false
            }
        );
        let n = json!({ "attrs": { "kind": "bogus" } });
        assert_eq!(callout_info(&n).kind, "note");
        // Invalid data falls back to attrs.
        let n = json!({ "data": { "kind": "nope" }, "attrs": { "kind": "warning" } });
        assert_eq!(callout_info(&n).kind, "warning");
        let n = json!({ "data": { "kind": "caution" } });
        let i = callout_info(&n);
        assert_eq!(
            (i.title.as_str(), i.collapsible, i.open),
            ("Caution", false, true)
        );
    }

    #[test]
    fn alert_without_kind_is_untouched() {
        let mut n = json!({ "t": "blockquote", "children": [] });
        alert_to_callout(&mut n);
        assert_eq!(n["t"], "blockquote");
    }
}
