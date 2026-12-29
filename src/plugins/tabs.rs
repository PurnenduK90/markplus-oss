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

//! `tabs` / `tab`: tabbed panels.
//!
//! ```markdown
//! :::tabs
//! :::tab {title=Rust}
//! `cargo build`
//! :::
//! :::tab {title=Python selected}
//! `pip install`
//! :::
//! :::/tabs
//! ```
//!
//! - `tab` attributes: `title` (default `Tab N`), `selected` (initially
//!   active tab; default the first).
//! - Children of `tabs` that are not `tab` directives are rendered in place.
//!
//! **HTML** follows the WAI-ARIA tabs pattern: a `role="tablist"` of
//! `<button role="tab" aria-selected aria-controls>` and
//! `<section role="tabpanel" aria-labelledby>` panels. The inline script
//! (an [`Assets`] `js` entry) adds click and keyboard support (`←`/`→`,
//! `Home`/`End`, roving `tabindex`). Without JavaScript the tab list stays
//! `hidden` and every panel is visible with its own title, so the content
//! reads as consecutive sections.
//!
//! **Typst** renders each tab as a titled section (`#mp-tab`).
//!
//! A lone `:::tab` outside `tabs` renders as one titled section.

use markplus_render::filters::{escape_html, escape_typst_string};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use markplus_render::{Assets, Target};
use serde_json::Value;

use crate::Plugin;
use crate::plugins::util::{
    attr_bool, attr_text, html_class, html_id_class, node_id, node_name, node_type, node_uid,
};

/// The built-in `tabs` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("tabs").render(TabsPlugin).render(TabPlugin)
}

/// Renders `tabs` directives.
#[derive(Debug, Clone, Copy, Default)]
pub struct TabsPlugin;

/// Renders a `tab` directive found outside `tabs`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TabPlugin;

const TABS_CSS: &str = "\
.mp-tabs{margin:1em 0}
.mp-tabs [role=tablist]{display:flex;flex-wrap:wrap;gap:.25em;border-bottom:1px solid #d0d7de}
.mp-tabs [role=tab]{font:inherit;padding:.4em .9em;border:1px solid transparent;border-bottom:none;border-radius:4px 4px 0 0;background:none;cursor:pointer;margin-bottom:-1px}
.mp-tabs [role=tab][aria-selected=true]{border-color:#d0d7de;background:var(--mp-bg,#fff);font-weight:600}
.mp-tabs [role=tab]:focus-visible{outline:2px solid #0969da;outline-offset:-2px}
.mp-tab-panel{padding:.75em 0}
.mp-tab-title{font-weight:600;margin:.5em 0}
.mp-tabs-js .mp-tab-title{display:none}
.mp-tab-panel[hidden]{display:none}";

/// Click + keyboard behaviour for every `[data-mp-tabs]` container.
const TABS_JS: &str = r#"(function(){function init(root){if(root.getAttribute("data-mp-tabs-ready"))return;root.setAttribute("data-mp-tabs-ready","1");var list=null;for(var c=root.firstElementChild;c;c=c.nextElementSibling){if(c.getAttribute("role")==="tablist"){list=c;break}}if(!list)return;var tabs=[].slice.call(list.querySelectorAll('[role="tab"]'));if(!tabs.length)return;var panels=tabs.map(function(t){return document.getElementById(t.getAttribute("aria-controls"))});root.classList.add("mp-tabs-js");list.hidden=false;function select(i,focus){tabs.forEach(function(t,j){var on=i===j;t.setAttribute("aria-selected",on?"true":"false");t.tabIndex=on?0:-1;if(panels[j])panels[j].hidden=!on});if(focus)tabs[i].focus()}tabs.forEach(function(t,i){t.addEventListener("click",function(){select(i,false)});t.addEventListener("keydown",function(e){var n=tabs.length,k=e.key,j=k==="ArrowRight"?(i+1)%n:k==="ArrowLeft"?(i-1+n)%n:k==="Home"?0:k==="End"?n-1:-1;if(j>=0){e.preventDefault();select(j,true)}})});var start=0;tabs.forEach(function(t,i){if(t.getAttribute("aria-selected")==="true")start=i});select(start,false)}function all(){[].forEach.call(document.querySelectorAll("[data-mp-tabs]"),init)}if(document.readyState==="loading")document.addEventListener("DOMContentLoaded",all);else all()})();"#;

const TABS_TYPST: &str = r#"#let mp-tabs(body) = block(width: 100%, above: 1em, below: 1em, body)
#let mp-tab(title, body) = block(width: 100%, breakable: true, above: 0.8em)[
  #text(weight: "bold")[#title]
  #block(width: 100%, inset: (left: 8pt, y: 4pt), stroke: (left: 1pt + luma(200)), breakable: true, body)
]"#;

fn is_tab(node: &Value) -> bool {
    node_type(node) == "directive" && node_name(node) == "tab"
}

fn tab_title(node: &Value, index: usize) -> String {
    attr_text(node, "title")
        .or_else(|| attr_text(node, "label"))
        .unwrap_or_else(|| format!("Tab {}", index + 1))
}

impl RenderPlugin for TabsPlugin {
    fn name(&self) -> &str {
        "tabs"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let children = node_children(node);
        let tabs: Vec<&Value> = children.iter().filter(|c| is_tab(c)).collect();
        match cx.target() {
            Target::Html => render_html(node, children, &tabs, cx),
            Target::Typst => {
                cx.push_str("#mp-tabs[\n");
                let mut i = 0;
                for child in children {
                    if is_tab(child) {
                        render_typst_tab(child, i, cx);
                        i += 1;
                    } else {
                        cx.render_blocks(std::slice::from_ref(child));
                    }
                }
                cx.push_str("]\n\n");
            }
        }
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        match target {
            Target::Html => {
                a.push_css(TABS_CSS);
                a.push_js(TABS_JS);
            }
            Target::Typst => a.push_preamble(TABS_TYPST),
        }
        a
    }
}

fn render_html(node: &Value, children: &[Value], tabs: &[&Value], cx: &mut RenderCx<'_>) {
    let uid = node_uid(node, "mp-tabs");
    let selected = tabs
        .iter()
        .position(|t| attr_bool(t, "selected") == Some(true))
        .unwrap_or(0);
    // A panel keeps its author id; otherwise it gets `<uid>-panel-<n>`.
    let panel_ids: Vec<String> = tabs
        .iter()
        .enumerate()
        .map(|(i, t)| node_id(t).map_or_else(|| format!("{uid}-panel-{}", i + 1), str::to_string))
        .collect();
    let attrs = html_id_class(node, &["mp-tabs"]);
    cx.push_str(&format!("<div{attrs} data-mp-tabs>\n"));
    cx.push_str("<div role=\"tablist\" hidden>\n");
    for (i, tab) in tabs.iter().enumerate() {
        let on = i == selected;
        cx.push_str(&format!(
            "<button type=\"button\" role=\"tab\" id=\"{uid}-tab-{n}\" aria-controls=\"{panel}\" aria-selected=\"{on}\" tabindex=\"{ti}\">{title}</button>\n",
            n = i + 1,
            panel = escape_html(&panel_ids[i]),
            ti = if on { 0 } else { -1 },
            title = escape_html(&tab_title(tab, i)),
        ));
    }
    cx.push_str("</div>\n");
    let mut i = 0;
    for child in children {
        if !is_tab(child) {
            cx.render_blocks(std::slice::from_ref(child));
            continue;
        }
        cx.push_str(&format!(
            "<section id=\"{panel}\"{class} role=\"tabpanel\" aria-labelledby=\"{uid}-tab-{n}\" tabindex=\"0\">\n<p class=\"mp-tab-title\">{title}</p>\n",
            panel = escape_html(&panel_ids[i]),
            class = html_class(child, &["mp-tab-panel"]),
            n = i + 1,
            title = escape_html(&tab_title(child, i)),
        ));
        cx.render_blocks(node_children(child));
        cx.push_str("</section>\n");
        i += 1;
    }
    cx.push_str("</div>\n");
}

fn render_typst_tab(tab: &Value, index: usize, cx: &mut RenderCx<'_>) {
    cx.push_str(&format!(
        "#mp-tab(\"{}\")[\n",
        escape_typst_string(&tab_title(tab, index))
    ));
    cx.render_blocks(node_children(tab));
    cx.push_str("]\n");
}

impl RenderPlugin for TabPlugin {
    fn name(&self) -> &str {
        "tab"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        match cx.target() {
            Target::Html => {
                let attrs = html_id_class(node, &["mp-tab-panel"]);
                cx.push_str(&format!(
                    "<section{attrs}>\n<p class=\"mp-tab-title\">{}</p>\n",
                    escape_html(&tab_title(node, 0))
                ));
                cx.render_blocks(node_children(node));
                cx.push_str("</section>\n");
            }
            Target::Typst => {
                render_typst_tab(node, 0, cx);
                cx.push_str("\n");
            }
        }
    }

    fn assets(&self, target: Target) -> Assets {
        TabsPlugin.assets(target)
    }
}
