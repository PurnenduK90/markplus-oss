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

//! `inline_style`: inline formatting widgets.
//!
//! | Widget | Example | HTML | Typst |
//! |---|---|---|---|
//! | `mark` | `:[key point]{mark}` | `<mark>` | `#highlight[…]` |
//! | `kbd` | `:[Ctrl+C]{kbd}` | `<kbd>` | `#mp-kbd[…]` |
//! | `badge` | `:[beta]{badge kind=warning}` | `<span class="mp-badge mp-badge-warning">` | `#mp-badge(kind: …)[…]` |
//! | `color` | `:[error]{color value=red}` | `<span style="color: red">` | `#text(fill: red)[…]` |
//! | `spoiler` | `:[the butler]{spoiler}` | `<span class="mp-spoiler" tabindex="0">` (revealed on hover/focus) | `#mp-spoiler[…]` |
//! | `style` | `:[x]{style css="font-weight: bold; color: #c00"}` | `<span style="…">` (sanitized) | mapped to `#text`, `#highlight`, … |
//! | `sup` / `sub` / `del` | `:[2]{sup}` | `<sup>` / `<sub>` / `<del>` | `#super` / `#sub` / `#strike` |
//! | `u` | `:[underlined]{u}` | `<u>` | `#underline[…]` |
//! | `br` | `:[]{br}` | `<br>` | `#linebreak()` |
//!
//! - `badge`: `kind` (`info`, `success`, `warning`, `danger`, … any token;
//!   default `default`) and optional `color` (a CSS color).
//! - `color`: `value` (what `mpc convert` writes for `<span style="color:…">`)
//!   or `color`, plus optional `bg`. Invalid colors are dropped.
//! - `style`: `css="prop: value; …"` and/or allowed properties written as
//!   attributes (`:[x]{style color=red font-weight=bold}`). Every
//!   declaration goes through [`crate::plugins::css`]'s allowlist; nothing is passed
//!   through raw.

use std::sync::Arc;

use markplus_render::filters::{escape_html, escape_typst_string};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use markplus_render::{Assets, Target};
use serde_json::Value;

use crate::Plugin;
use crate::plugins::css::{self, Declaration};
use crate::plugins::util::{attr_str, class_token, html_id_class};

/// The inline-style widget kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InlineStyle {
    Mark,
    Kbd,
    Badge,
    Color,
    Spoiler,
    Style,
    Sup,
    Sub,
    Del,
    Underline,
    /// A line break, for one-line text (headings, table cells).
    Break,
}

impl InlineStyle {
    /// Every kind.
    pub const ALL: [InlineStyle; 11] = [
        InlineStyle::Mark,
        InlineStyle::Kbd,
        InlineStyle::Badge,
        InlineStyle::Color,
        InlineStyle::Spoiler,
        InlineStyle::Style,
        InlineStyle::Sup,
        InlineStyle::Sub,
        InlineStyle::Del,
        InlineStyle::Underline,
        InlineStyle::Break,
    ];

    /// The widget name (`"mark"`, `"kbd"`, …).
    pub fn name(self) -> &'static str {
        match self {
            InlineStyle::Mark => "mark",
            InlineStyle::Kbd => "kbd",
            InlineStyle::Badge => "badge",
            InlineStyle::Color => "color",
            InlineStyle::Spoiler => "spoiler",
            InlineStyle::Style => "style",
            InlineStyle::Sup => "sup",
            InlineStyle::Sub => "sub",
            InlineStyle::Del => "del",
            InlineStyle::Underline => "u",
            InlineStyle::Break => "br",
        }
    }
}

/// The built-in `inline-style` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("inline-style").render_all(inline_style_plugins())
}

/// Renders one inline-style widget kind.
#[derive(Debug, Clone, Copy)]
pub struct InlineStylePlugin {
    style: InlineStyle,
}

impl InlineStylePlugin {
    pub fn new(style: InlineStyle) -> Self {
        Self { style }
    }
}

/// One [`InlineStylePlugin`] per [`InlineStyle`].
pub fn inline_style_plugins() -> Vec<Arc<dyn RenderPlugin>> {
    InlineStyle::ALL
        .into_iter()
        .map(|s| Arc::new(InlineStylePlugin::new(s)) as Arc<dyn RenderPlugin>)
        .collect()
}

const INLINE_CSS: &str = "\
kbd.mp-kbd{font:0.85em ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;padding:.1em .4em;border:1px solid #d0d7de;border-bottom-width:2px;border-radius:4px;background:#f6f8fa}
.mp-badge{display:inline-block;font-size:.75em;font-weight:600;line-height:1;padding:.25em .55em;border-radius:999px;color:#fff;background:var(--mp-badge-color,#57606a);vertical-align:middle}
.mp-badge-info,.mp-badge-note{--mp-badge-color:#0969da}.mp-badge-success,.mp-badge-tip{--mp-badge-color:#1a7f37}
.mp-badge-warning{--mp-badge-color:#9a6700}.mp-badge-danger,.mp-badge-error,.mp-badge-caution{--mp-badge-color:#cf222e}
.mp-badge-important{--mp-badge-color:#8250df}
.mp-spoiler{filter:blur(.3em);cursor:pointer;transition:filter .15s}
.mp-spoiler:hover,.mp-spoiler:focus{filter:none}";

const INLINE_TYPST: &str = r##"#let mp-kbd(body) = box(stroke: 0.5pt + luma(150), inset: (x: 3pt, y: 0pt), outset: (y: 2pt), radius: 2pt, fill: luma(245), text(size: 0.85em, body))
#let mp-badge-colors = (info: rgb("#0969da"), note: rgb("#0969da"), success: rgb("#1a7f37"), tip: rgb("#1a7f37"), warning: rgb("#9a6700"), danger: rgb("#cf222e"), error: rgb("#cf222e"), caution: rgb("#cf222e"), important: rgb("#8250df"))
#let mp-badge(kind: "default", color: none, body) = {
  let c = if color != none { color } else { mp-badge-colors.at(kind, default: rgb("#57606a")) }
  box(fill: c, inset: (x: 4pt, y: 0pt), outset: (y: 2pt), radius: 6pt, text(fill: white, size: 0.75em, weight: "bold", body))
}
#let mp-spoiler(body) = box(fill: luma(40), outset: (y: 2pt), text(fill: luma(40), body))"##;

fn color_attr(node: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .filter_map(|k| attr_str(node, k))
        .map(|v| v.trim().to_ascii_lowercase())
        .find(|v| css::is_color(v))
}

/// Declarations for a `style` widget: the `css` attribute, then allowed
/// properties written as attributes.
fn style_declarations(node: &Value) -> Vec<Declaration> {
    let mut decls = attr_str(node, "css")
        .map(css::sanitize_declarations)
        .unwrap_or_default();
    if let Some(attrs) = node.get("attrs").and_then(Value::as_object) {
        for (k, v) in attrs {
            let value = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => continue,
            };
            if let Some(d) = css::declaration(k, &value) {
                decls.retain(|x| x.property != d.property);
                decls.push(d);
            }
        }
    }
    decls
}

impl RenderPlugin for InlineStylePlugin {
    fn name(&self) -> &str {
        self.style.name()
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Widget
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let inner = cx.render_inlines_to_string(node_children(node));
        let out = match cx.target() {
            Target::Html => self.html(node, &inner),
            Target::Typst => self.typst(node, &inner),
        };
        cx.push_str(&out);
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        let needs = matches!(
            self.style,
            InlineStyle::Kbd | InlineStyle::Badge | InlineStyle::Spoiler
        );
        if needs {
            match target {
                Target::Html => a.push_css(INLINE_CSS),
                Target::Typst => a.push_preamble(INLINE_TYPST),
            }
        }
        a
    }
}

impl InlineStylePlugin {
    fn html(&self, node: &Value, inner: &str) -> String {
        match self.style {
            InlineStyle::Mark => format!("<mark{}>{inner}</mark>", html_id_class(node, &[])),
            InlineStyle::Kbd => format!("<kbd{}>{inner}</kbd>", html_id_class(node, &["mp-kbd"])),
            InlineStyle::Sup => format!("<sup{}>{inner}</sup>", html_id_class(node, &[])),
            InlineStyle::Sub => format!("<sub{}>{inner}</sub>", html_id_class(node, &[])),
            InlineStyle::Del => format!("<del{}>{inner}</del>", html_id_class(node, &[])),
            InlineStyle::Underline => format!("<u{}>{inner}</u>", html_id_class(node, &[])),
            InlineStyle::Break => format!("{inner}<br>"),
            InlineStyle::Badge => {
                let kind = attr_str(node, "kind")
                    .or_else(|| attr_str(node, "type"))
                    .map(class_token)
                    .unwrap_or_else(|| "default".into());
                let kind_class = format!("mp-badge-{kind}");
                let style = color_attr(node, &["color"])
                    .map(|c| format!(" style=\"--mp-badge-color: {}\"", escape_html(&c)))
                    .unwrap_or_default();
                format!(
                    "<span{}{style}>{inner}</span>",
                    html_id_class(node, &["mp-badge", &kind_class])
                )
            }
            InlineStyle::Color => {
                let mut decls = Vec::new();
                if let Some(c) = color_attr(node, &["value", "color", "c"]) {
                    decls.push(format!("color: {c}"));
                }
                if let Some(c) = color_attr(node, &["bg", "background"]) {
                    decls.push(format!("background-color: {c}"));
                }
                span_with_style(node, "mp-color", &decls.join("; "), inner)
            }
            InlineStyle::Spoiler => format!(
                "<span{} tabindex=\"0\" title=\"Spoiler\">{inner}</span>",
                html_id_class(node, &["mp-spoiler"])
            ),
            InlineStyle::Style => {
                let style = css::to_style_attr(&style_declarations(node));
                span_with_style(node, "mp-style", &style, inner)
            }
        }
    }

    fn typst(&self, node: &Value, inner: &str) -> String {
        match self.style {
            InlineStyle::Mark => format!("#highlight[{inner}]"),
            InlineStyle::Kbd => format!("#mp-kbd[{inner}]"),
            InlineStyle::Sup => format!("#super[{inner}]"),
            InlineStyle::Sub => format!("#sub[{inner}]"),
            InlineStyle::Del => format!("#strike[{inner}]"),
            InlineStyle::Underline => format!("#underline[{inner}]"),
            InlineStyle::Break => format!("{inner}#linebreak()"),
            InlineStyle::Spoiler => format!("#mp-spoiler[{inner}]"),
            InlineStyle::Badge => {
                let kind = attr_str(node, "kind")
                    .or_else(|| attr_str(node, "type"))
                    .map(class_token)
                    .unwrap_or_else(|| "default".into());
                let color = color_attr(node, &["color"])
                    .and_then(|c| css::typst_color(&c))
                    .map(|c| format!(", color: {c}"))
                    .unwrap_or_default();
                format!(
                    "#mp-badge(kind: \"{}\"{color})[{inner}]",
                    escape_typst_string(&kind)
                )
            }
            InlineStyle::Color => {
                let mut decls = Vec::new();
                if let Some(c) = color_attr(node, &["value", "color", "c"]) {
                    decls.extend(css::declaration("color", &c));
                }
                if let Some(c) = color_attr(node, &["bg", "background"]) {
                    decls.extend(css::declaration("background-color", &c));
                }
                css::typst_wrap(&decls, inner)
            }
            InlineStyle::Style => css::typst_wrap(&style_declarations(node), inner),
        }
    }
}

fn span_with_style(node: &Value, class: &str, style: &str, inner: &str) -> String {
    let style = if style.is_empty() {
        String::new()
    } else {
        format!(" style=\"{}\"", escape_html(style))
    };
    format!(
        "<span{}{style}>{inner}</span>",
        html_id_class(node, &[class])
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn style_attrs_are_sanitized() {
        let n = json!({ "attrs": {
            "css": "color: red; position: absolute",
            "font-weight": "bold", "onclick": "x", "background": "url(x)", "padding": 4, "flag": true
        }});
        let d = style_declarations(&n);
        assert_eq!(css::to_style_attr(&d), "color: red; font-weight: bold");
        assert_eq!(
            color_attr(&json!({ "attrs": { "c": "nope!" } }), &["c"]),
            None
        );
        let names: Vec<&str> = InlineStyle::ALL.iter().map(|s| s.name()).collect();
        assert_eq!(names.len(), 11);
    }
}
