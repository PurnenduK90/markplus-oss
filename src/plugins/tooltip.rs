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

//! `tooltip`: a term with an explanation.
//!
//! ```markdown
//! The :[LO]{tooltip text="local oscillator"} drives the mixer.
//! ```
//!
//! **HTML**: `<span class="mp-tooltip" tabindex="0" title="…"
//! data-tooltip="…">term</span>`; a CSS bubble shows `data-tooltip` on hover
//! and keyboard focus, and `title` keeps the native tooltip / accessible
//! description. **Typst** (print has no hover): the term followed by a
//! `#footnote[…]` holding the text. Without `text` only the term is rendered.

use markplus_render::filters::{escape_html, escape_typst};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use markplus_render::{Assets, Target};
use serde_json::Value;

use crate::Plugin;
use crate::plugins::util::{attr_text, html_id_class};

/// The built-in `tooltip` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("tooltip").render(TooltipPlugin)
}

/// Renders `tooltip` widgets.
#[derive(Debug, Clone, Copy, Default)]
pub struct TooltipPlugin;

const TOOLTIP_CSS: &str = "\
.mp-tooltip{position:relative;border-bottom:1px dotted currentColor;cursor:help}
.mp-tooltip[data-tooltip]:hover::after,.mp-tooltip[data-tooltip]:focus::after{content:attr(data-tooltip);position:absolute;left:0;bottom:calc(100% + 4px);z-index:10;width:max-content;max-width:20em;padding:.3em .55em;border-radius:4px;background:#24292f;color:#fff;font-size:.8em;line-height:1.35;white-space:normal}";

fn tooltip_text(node: &Value) -> Option<String> {
    attr_text(node, "text")
        .or_else(|| attr_text(node, "tip"))
        .or_else(|| attr_text(node, "title"))
}

impl RenderPlugin for TooltipPlugin {
    fn name(&self) -> &str {
        "tooltip"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Widget
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let inner = cx.render_inlines_to_string(node_children(node));
        let tip = tooltip_text(node);
        let out = match (cx.target(), tip) {
            (Target::Html, Some(t)) => {
                let t = escape_html(&t);
                format!(
                    "<span{} tabindex=\"0\" title=\"{t}\" data-tooltip=\"{t}\">{inner}</span>",
                    html_id_class(node, &["mp-tooltip"])
                )
            }
            (Target::Html, None) => {
                format!(
                    "<span{}>{inner}</span>",
                    html_id_class(node, &["mp-tooltip"])
                )
            }
            (Target::Typst, Some(t)) => format!("{inner}#footnote[{}]", escape_typst(&t)),
            (Target::Typst, None) => inner,
        };
        cx.push_str(&out);
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        if target == Target::Html {
            a.push_css(TOOLTIP_CSS);
        }
        a
    }
}
