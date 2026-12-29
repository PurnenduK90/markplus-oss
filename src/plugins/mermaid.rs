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

//! `mermaid`: diagrams from `:::mermaid` blocks.
//!
//! ````markdown
//! :::mermaid
//! graph LR
//!   A --> B
//! :::
//! ````
//!
//! [`MermaidExpandPlugin`] renders each diagram to SVG and stores it in the
//! fence's `data.svg`. [`MermaidExpandPlugin::new`] (native)
//! uses the pure-Rust [`mermaid-rs-renderer`] crate;
//! [`MermaidExpandPlugin::with_renderer`] takes any `Fn(&str) -> Result<String,
//! String>` (also on wasm32, e.g. to call a JS renderer).
//! A failure warns `mermaid.render_failed` and leaves the fence without SVG.
//!
//! [`MermaidPlugin`] renders the fence:
//! - **HTML** with `data.svg`: `<figure class="mp-mermaid">` + the inline SVG.
//!   The SVG is checked first (it must start with `<svg` / `<?xml` and hold no
//!   `<script`, `<foreignObject`, event-handler attributes or `javascript:`);
//!   an SVG failing the check is not used.
//! - **HTML** without SVG (WASM): `<pre class="mermaid">source</pre>`
//!   (escaped), which Mermaid JS on the page renders client-side. The page must
//!   load Mermaid JS itself; no script is bundled.
//! - **Typst** with SVG: `#figure(image(bytes("…"), format: "svg"))`;
//!   without: the source in a framed `raw` block.
//!
//! [`mermaid-rs-renderer`]: https://crates.io/crates/mermaid-rs-renderer

use std::sync::Arc;

use crate::expand::PluginSendSync;
use crate::expand::{ExpandContext, ExpandError, ExpandPlugin, ensure_node_data};
use markplus_core::json::SiteAsset;
use markplus_render::filters::{escape_html, escape_typst_string};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin};
use markplus_render::{Assets, Target};
use serde_json::{Value, json};

use crate::Plugin;
use crate::plugins::util::{html_id_class, node_name, node_range, node_type, walk_mut};

/// A Mermaid source -> SVG renderer. Implemented for every
/// `Fn(&str) -> Result<String, String>` that meets the plugin thread-safety
/// bound ([`PluginSendSync`]: `Send + Sync` natively, nothing on `wasm32`, so
/// JS-backed closures work there).
pub trait MermaidRenderer: PluginSendSync {
    /// Render Mermaid `src` to an SVG document.
    fn render(&self, src: &str) -> Result<String, String>;
}

impl<F> MermaidRenderer for F
where
    F: Fn(&str) -> Result<String, String> + PluginSendSync,
{
    fn render(&self, src: &str) -> Result<String, String> {
        self(src)
    }
}

/// The built-in `mermaid` plugin.
pub fn plugin() -> Plugin {
    let plugin = Plugin::new("mermaid").render(MermaidPlugin);
    #[cfg(not(target_arch = "wasm32"))]
    let plugin = plugin.expand(MermaidExpandPlugin::new());
    plugin
}

/// Pre-renders `:::mermaid` blocks to `data.svg`.
#[derive(Clone)]
pub struct MermaidExpandPlugin {
    renderer: Arc<dyn MermaidRenderer>,
    overwrite: bool,
}

impl std::fmt::Debug for MermaidExpandPlugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MermaidExpandPlugin")
            .field("overwrite", &self.overwrite)
            .finish_non_exhaustive()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for MermaidExpandPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl MermaidExpandPlugin {
    /// Render with the built-in pure-Rust renderer (`mermaid-rs-renderer`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new() -> Self {
        Self::with_renderer(render_svg)
    }

    /// Render with `renderer` (source in, SVG out), e.g. a closure.
    pub fn with_renderer<F>(renderer: F) -> Self
    where
        F: Fn(&str) -> Result<String, String> + PluginSendSync + 'static,
    {
        Self {
            renderer: Arc::new(renderer),
            overwrite: false,
        }
    }

    /// Re-render fences that already carry `data.svg` (default: keep it).
    pub fn overwrite(mut self, yes: bool) -> Self {
        self.overwrite = yes;
        self
    }
}

/// Render Mermaid source to SVG with `mermaid-rs-renderer`, turning a panic
/// inside the renderer into an error.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_svg(src: &str) -> Result<String, String> {
    // The renderer reads a `%%{init: …}%%` line with a recursive JSON5 parser
    // that has no depth limit. Real settings have a handful of brackets.
    const MAX_INIT_BRACKETS: usize = 64;
    if src.lines().any(|line| {
        line.trim_start().starts_with("%%{") && line.matches(['[', '{']).count() > MAX_INIT_BRACKETS
    }) {
        return Err(format!(
            "more than {MAX_INIT_BRACKETS} brackets in an init directive"
        ));
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        mermaid_rs_renderer::render(src)
    }));
    match result {
        Ok(Ok(svg)) => Ok(svg),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("the Mermaid renderer panicked".to_string()),
    }
}

impl ExpandPlugin for MermaidExpandPlugin {
    fn name(&self) -> &'static str {
        "mermaid"
    }

    fn transform(&self, asset: &mut SiteAsset, ctx: &ExpandContext<'_>) -> Result<(), ExpandError> {
        walk_mut(&mut asset.ast, &mut |node| {
            if node_type(node) != "fenced" || node_name(node) != "mermaid" {
                return;
            }
            if !self.overwrite && node.get("data").and_then(|d| d.get("svg")).is_some() {
                return;
            }
            let src = node
                .get("raw")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if src.trim().is_empty() {
                ctx.warn(
                    "empty_diagram",
                    "empty mermaid diagram skipped",
                    node_range(node),
                );
                return;
            }
            match self.renderer.render(&src) {
                Ok(svg) => {
                    if let Some(data) = ensure_node_data(node) {
                        data.insert("svg".into(), json!(svg));
                    }
                }
                Err(e) => ctx.warn(
                    "render_failed",
                    format!("mermaid diagram not rendered: {e}"),
                    node_range(node),
                ),
            }
        });

        Ok(())
    }
}

/// Renders `:::mermaid` blocks (see the [module docs](self)).
#[derive(Debug, Clone, Copy, Default)]
pub struct MermaidPlugin;

const MERMAID_CSS: &str = "\
.mp-mermaid{margin:1em 0;text-align:center;overflow-x:auto}
.mp-mermaid svg{max-width:100%;height:auto}
pre.mermaid{background:none;text-align:center}";

const MERMAID_TYPST: &str = r#"#let mp-mermaid-src(src) = block(width: 100%, inset: 8pt, radius: 3pt, stroke: 0.5pt + luma(200), breakable: true)[
  #text(size: 0.8em, fill: luma(110))[Mermaid diagram]
  #raw(block: true, lang: "mermaid", src)
]"#;

/// `true` when `svg` looks like a plain SVG document with no script vectors.
pub fn is_safe_svg(svg: &str) -> bool {
    let lower = svg.trim_start().to_ascii_lowercase();
    if !(lower.starts_with("<svg") || lower.starts_with("<?xml")) {
        return false;
    }
    const BANNED: &[&str] = &[
        "<script",
        "<foreignobject",
        "<iframe",
        "<object",
        "<embed",
        // `<animate>` / `<set>` can rewrite `href` after this check.
        "<animate",
        "<set",
        "javascript:",
        "vbscript:",
        "data:text/html",
    ];
    if BANNED.iter().any(|b| lower.contains(b)) {
        return false;
    }
    if !hrefs_are_fragments(&lower) {
        return false;
    }
    // Event-handler attributes: whitespace, `on<letters>`, optional spaces, `=`.
    let b = lower.as_bytes();
    let mut i = 0;
    while i + 2 < b.len() {
        if (b[i].is_ascii_whitespace() || b[i] == b'/') && b[i + 1] == b'o' && b[i + 2] == b'n' {
            let mut j = i + 3;
            let letters = j;
            while j < b.len() && b[j].is_ascii_alphabetic() {
                j += 1;
            }
            if j > letters {
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < b.len() && b[j] == b'=' {
                    return false;
                }
            }
        }
        i += 1;
    }
    true
}

/// `true` when every `href` / `xlink:href` attribute in `lower` (already
/// lower-cased) points inside the SVG (`#id`). Any other target is refused,
/// so an entity-encoded `javascript:` URL cannot get past the word check.
fn hrefs_are_fragments(lower: &str) -> bool {
    let b = lower.as_bytes();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("href") {
        let at = from + pos;
        from = at + 4;
        let attr_name_start = at == 0 || matches!(b[at - 1], b':' | b' ' | b'\t' | b'\n' | b'\r');
        if !attr_name_start {
            continue;
        }
        let mut j = at + 4;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= b.len() || b[j] != b'=' {
            continue; // not an attribute (e.g. text content)
        }
        j += 1;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if j < b.len() && matches!(b[j], b'"' | b'\'') {
            j += 1;
        }
        if b.get(j) != Some(&b'#') {
            return false;
        }
    }
    true
}

fn safe_svg(node: &Value) -> Option<&str> {
    node.get("data")
        .and_then(|d| d.get("svg"))
        .and_then(Value::as_str)
        .filter(|s| is_safe_svg(s))
}

impl RenderPlugin for MermaidPlugin {
    fn name(&self) -> &str {
        "mermaid"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Fenced
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let raw = node.get("raw").and_then(Value::as_str).unwrap_or("");
        let svg = safe_svg(node);
        let out = match (cx.target(), svg) {
            (Target::Html, Some(svg)) => format!(
                "<figure{}>\n{}\n</figure>\n",
                html_id_class(node, &["mp-mermaid"]),
                svg.trim()
            ),
            (Target::Html, None) => format!(
                "<pre{}>{}</pre>\n",
                html_id_class(node, &["mermaid"]),
                escape_html(raw)
            ),
            (Target::Typst, Some(svg)) => format!(
                "#figure(image(bytes(\"{}\"), format: \"svg\"))\n\n",
                escape_typst_string(svg.trim())
            ),
            (Target::Typst, None) => {
                format!("#mp-mermaid-src(\"{}\")\n\n", escape_typst_string(raw))
            }
        };
        cx.push_str(&out);
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        match target {
            Target::Html => a.push_css(MERMAID_CSS),
            Target::Typst => a.push_preamble(MERMAID_TYPST),
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_safety_check() {
        assert!(is_safe_svg(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><text>one two</text></svg>"
        ));
        assert!(is_safe_svg("<?xml version=\"1.0\"?><svg/>"));
        assert!(!is_safe_svg("<div/>"));
        assert!(!is_safe_svg("<svg><script>alert(1)</script></svg>"));
        assert!(!is_safe_svg("<svg onload=\"x\"/>"));
        assert!(!is_safe_svg("<svg><g\nonclick = 'x'/></svg>"));
        assert!(!is_safe_svg("<svg><a href=\"javascript:x\"/></svg>"));
        assert!(!is_safe_svg("<svg><foreignObject/></svg>"));
        // Entity-encoded scheme, external targets, and runtime href rewrites.
        assert!(!is_safe_svg(
            "<svg><a xlink:href=\"&#106;avascript:alert(1)\"><text>x</text></a></svg>"
        ));
        assert!(!is_safe_svg("<svg><a href='https://evil.example'/></svg>"));
        assert!(!is_safe_svg(
            "<svg><use href = data:image/svg+xml,x /></svg>"
        ));
        assert!(!is_safe_svg(
            "<svg><a href=\"#a\"><set attributeName=\"href\" to=\"x\"/></a></svg>"
        ));
        assert!(!is_safe_svg("<svg><animate attributeName=\"href\"/></svg>"));
        // Internal references and the SVG namespace stay allowed.
        assert!(is_safe_svg(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"><use xlink:href=\"#arrow\"/><text>href = x</text></svg>"
        ));
    }

    /// The built-in renderer's output must pass the safety check, or every
    /// diagram would silently fall back to `<pre class="mermaid">`.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn built_in_renderer_output_is_safe() {
        for src in [
            "flowchart LR\n  A[Start] --> B{Ok?}\n  B -->|yes| C[Done]\n  B -->|no| A",
            "sequenceDiagram\n  Alice->>Bob: Hi\n  Bob-->>Alice: Hello",
            "classDiagram\n  Animal <|-- Duck",
            "stateDiagram-v2\n  [*] --> Still\n  Still --> [*]",
            "pie title Pets\n  \"Dogs\" : 3\n  \"Cats\" : 2",
        ] {
            match render_svg(src) {
                Ok(svg) => assert!(is_safe_svg(&svg), "{src}: {svg}"),
                Err(e) => eprintln!("renderer does not support `{src}`: {e}"),
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn deep_init_directive_is_refused_not_a_crash() {
        let init = |n: usize| {
            format!(
                "%%{{init: {{'a':{}1{}}}}}%%\ngraph LR\n  A --> B",
                "[".repeat(n),
                "]".repeat(n)
            )
        };
        assert!(render_svg(&init(50_000)).unwrap_err().contains("brackets"));
        // The deepest accepted directive fits in a small stack.
        let ok = init(62);
        std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(move || render_svg(&ok).unwrap())
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn debug_and_overwrite() {
        let p = MermaidExpandPlugin::with_renderer(|_| Ok("<svg/>".into())).overwrite(true);
        assert!(format!("{p:?}").contains("overwrite: true"));
    }
}
