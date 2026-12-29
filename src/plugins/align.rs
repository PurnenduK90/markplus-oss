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

//! `align`: centred, left- or right-aligned blocks.
//!
//! ```markdown
//! :::align {to=center}
//! ![Logo](logo.png){width=200}
//!
//! **Centred text**
//! :::
//! ```
//!
//! `to`: `left`, `center` (default) or `right`. It is what `mpc convert`
//! writes for `<p align="center">`, `<div align="…">` and `<center>`.
//!
//! **HTML** is a `div` (`.mp-align .mp-align-center`). **Typst** is
//! `#align(center)[…]`.

use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use markplus_render::{Assets, Target};
use serde_json::Value;

use crate::Plugin;
use crate::plugins::util::{attr_str, html_id_class};

/// The built-in `align` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("align").render(AlignPlugin)
}

/// Renders `align` directives.
#[derive(Debug, Clone, Copy, Default)]
pub struct AlignPlugin;

const ALIGN_CSS: &str = "\
.mp-align-left{text-align:left}.mp-align-center{text-align:center}.mp-align-right{text-align:right}
.mp-align-center>table{margin-left:auto;margin-right:auto}.mp-align-right>table{margin-left:auto;margin-right:0}
.mp-align pre{text-align:left}";

fn side(node: &Value) -> &'static str {
    match attr_str(node, "to").map(|s| s.trim().to_ascii_lowercase()) {
        Some(s) if s == "left" => "left",
        Some(s) if s == "right" => "right",
        _ => "center",
    }
}

impl RenderPlugin for AlignPlugin {
    fn name(&self) -> &str {
        "align"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let side = side(node);
        match cx.target() {
            Target::Html => {
                let class = format!("mp-align-{side}");
                cx.push_str(&format!(
                    "<div{}>\n",
                    html_id_class(node, &["mp-align", &class])
                ));
                cx.render_blocks(node_children(node));
                cx.push_str("</div>\n");
            }
            Target::Typst => {
                cx.push_str(&format!("#align({side})[\n"));
                cx.render_blocks(node_children(node));
                cx.push_str("]\n\n");
            }
        }
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        if target == Target::Html {
            a.push_css(ALIGN_CSS);
        }
        a
    }
}
