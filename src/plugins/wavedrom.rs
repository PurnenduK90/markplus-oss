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

//! `wavedrom`: digital timing diagrams from `:::wavedrom` blocks.
//!
//! ````markdown
//! :::wavedrom
//! { signal: [
//!   { name: "clk", wave: "p...." },
//!   { name: "bus", wave: "x.=.x", data: ["data"] },
//! ]}
//! :::
//! ````
//!
//! The source is [WaveJSON](https://wavedrom.com/tutorial.html), JSON5
//! allowed. The parser keeps the body as written (a raw directive, a `fenced`
//! node in the AST). A code fence named `wavedrom` works too.
//!
//! [`WavedromExpandPlugin`] (not on wasm32) renders each
//! diagram to SVG with the pure-Rust [`wavedrom`] crate and stores it in the
//! fence's `data.svg`. A failure warns `wavedrom.render_failed` and leaves the
//! fence without SVG. Only `signal` diagrams are supported, not `reg` or
//! `assign`.
//!
//! [`WavedromPlugin`] renders the fence:
//! - with SVG that passes [`is_safe_svg`]: a `<figure class="mp-wavedrom">`
//!   in HTML, an `image` figure in Typst;
//! - without (WASM): the escaped source, in
//!   `<pre class="wavedrom">` or a framed Typst `raw` block.
//!
//! [`wavedrom`]: https://crates.io/crates/wavedrom

use markplus_render::filters::{escape_html, escape_typst_string};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin};
use markplus_render::{Assets, Target};
use serde_json::Value;

use crate::Plugin;
use crate::plugins::mermaid::is_safe_svg;
use crate::plugins::util::html_id_class;

#[cfg(not(target_arch = "wasm32"))]
pub use svg::{WavedromExpandPlugin, render_svg};

#[cfg(not(target_arch = "wasm32"))]
mod svg {
    use crate::expand::{ExpandContext, ExpandError, ExpandPlugin, ensure_node_data};
    use markplus_core::json::SiteAsset;
    use serde_json::{Value, json};
    use wavedrom::Figure;
    use wavedrom::wavejson::{SignalGroupItem, SignalItem, SignalObject, WaveJson};

    use crate::plugins::util::{node_name, node_range, node_type, walk_mut};

    // A short source can ask for a huge drawing; these are far above any
    // readable diagram.
    const MAX_CYCLES: f64 = 10_000.0;
    const MAX_HSCALE: u16 = 100;
    // The JSON5 parser recurses, and only its newer versions guard the stack.
    const MAX_NESTING: usize = 32;

    /// Pre-renders `:::wavedrom` blocks to `data.svg`. A fence that
    /// already has `data.svg` is left alone.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct WavedromExpandPlugin;

    impl ExpandPlugin for WavedromExpandPlugin {
        fn name(&self) -> &'static str {
            "wavedrom"
        }

        fn transform(
            &self,
            asset: &mut SiteAsset,
            ctx: &ExpandContext<'_>,
        ) -> Result<(), ExpandError> {
            let mut count = 0;
            walk_mut(&mut asset.ast, &mut |node| {
                if node_type(node) != "fenced"
                    || node_name(node) != "wavedrom"
                    || node.get("data").and_then(|d| d.get("svg")).is_some()
                {
                    return;
                }
                let src = node.get("raw").and_then(Value::as_str).unwrap_or("");
                if src.trim().is_empty() {
                    ctx.warn(
                        "empty_diagram",
                        "empty wavedrom diagram skipped",
                        node_range(node),
                    );
                    return;
                }
                count += 1;
                match render_svg(src, &format!("mp-wave-{count}-")) {
                    Ok(svg) => {
                        if let Some(data) = ensure_node_data(node) {
                            data.insert("svg".into(), json!(svg));
                        }
                    }
                    Err(e) => ctx.warn(
                        "render_failed",
                        format!("wavedrom diagram not rendered: {e}"),
                        node_range(node),
                    ),
                }
            });
            Ok(())
        }
    }

    /// Render WaveJSON to SVG. `id_prefix` goes before every id in the SVG,
    /// so diagrams on one page do not clash with each other or with headings.
    pub fn render_svg(src: &str, id_prefix: &str) -> Result<String, String> {
        if nesting_exceeds(src, MAX_NESTING) {
            return Err(format!(
                "brackets nested more than {MAX_NESTING} levels deep"
            ));
        }
        let source = WaveJson::from_json5(src).map_err(|e| json_error(&e.to_string()))?;
        check_size(&source)?;
        let bytes = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut out = Vec::new();
            Figure::from(source)
                .assemble()
                .write_svg(&mut out)
                .map(|()| out)
        }))
        .map_err(|_| "the WaveDrom renderer panicked".to_string())?
        .map_err(|e| e.to_string())?;
        let svg = String::from_utf8(bytes).map_err(|e| e.to_string())?;
        // Quotes in author text are escaped, so these match markup only.
        Ok(svg
            // The crate writes `viewport`, which SVG ignores; without a
            // `viewBox` a scaled-down diagram is cropped.
            .replacen(" viewport=\"", " viewBox=\"", 1)
            .replace(" id=\"", &format!(" id=\"{id_prefix}"))
            .replace("href=\"#", &format!("href=\"#{id_prefix}"))
            .replace("\"url(#", &format!("\"url(#{id_prefix}")))
    }

    /// Whether `[` and `{` nest deeper than `max` in JSON5 `src`, not counting
    /// those in strings and comments.
    fn nesting_exceeds(src: &str, max: usize) -> bool {
        let mut depth = 0usize;
        let mut chars = src.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '[' | '{' => {
                    depth += 1;
                    if depth > max {
                        return true;
                    }
                }
                ']' | '}' => depth = depth.saturating_sub(1),
                '"' | '\'' => {
                    while let Some(s) = chars.next() {
                        if s == '\\' {
                            chars.next();
                        } else if s == c {
                            break;
                        }
                    }
                }
                '/' if chars.peek() == Some(&'/') => {
                    chars.find(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'));
                }
                '/' if chars.peek() == Some(&'*') => {
                    chars.next();
                    let mut star = false;
                    for s in chars.by_ref() {
                        if star && s == '/' {
                            break;
                        }
                        star = s == '*';
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// A parse error on one line, without the quoted source.
    fn json_error(message: &str) -> String {
        if message.contains("missing field `signal`") {
            return "no `signal` list (only timing diagrams are supported, not `reg` or `assign`)"
                .into();
        }
        let mut lines = message.lines().map(str::trim);
        let first = lines.next().unwrap_or("").trim_start_matches("--> ");
        match lines.next_back() {
            Some(last) => format!("line {first}: {}", last.trim_start_matches("= ")),
            None => first.to_string(),
        }
    }

    fn check_size(source: &WaveJson) -> Result<(), String> {
        if let Some(hscale) = source.config.as_ref().and_then(|c| c.hscale)
            && !(1..=MAX_HSCALE).contains(&hscale)
        {
            return Err(format!("`hscale` must be from 1 to {MAX_HSCALE}"));
        }
        source.signal.iter().try_for_each(check_item)
    }

    fn check_item(item: &SignalItem) -> Result<(), String> {
        match item {
            SignalItem::Item(signal) => check_signal(signal),
            SignalItem::Group(items) => items.iter().try_for_each(|item| match item {
                SignalGroupItem::Item(item) => check_item(item),
                SignalGroupItem::String(_) => Ok(()),
            }),
        }
    }

    fn check_signal(signal: &SignalObject) -> Result<(), String> {
        let cycles = signal.wave.as_ref().map_or(0, |w| w.chars().count()) as f64;
        let period = f64::from(signal.period.unwrap_or(1.0)).max(1.0);
        let phase = f64::from(signal.phase.unwrap_or(0.0)).abs();
        if cycles * period + phase > MAX_CYCLES {
            return Err(format!("a signal is longer than {MAX_CYCLES} cycles"));
        }
        Ok(())
    }
}

/// The built-in `wavedrom` plugin.
pub fn plugin() -> Plugin {
    let plugin = Plugin::new("wavedrom").render(WavedromPlugin);
    #[cfg(not(target_arch = "wasm32"))]
    let plugin = plugin.expand(WavedromExpandPlugin);
    plugin
}

/// Renders `:::wavedrom` blocks (see the [module docs](self)).
#[derive(Debug, Clone, Copy, Default)]
pub struct WavedromPlugin;

const WAVEDROM_CSS: &str = "\
.mp-wavedrom{margin:1em 0;text-align:center}
.mp-wavedrom svg{max-width:100%;height:auto}";

const WAVEDROM_TYPST: &str = r#"#let mp-wavedrom-src(src) = block(width: 100%, inset: 8pt, radius: 3pt, stroke: 0.5pt + luma(200), breakable: true)[
  #text(size: 0.8em, fill: luma(110))[WaveDrom diagram]
  #raw(block: true, lang: "json", src)
]"#;

impl RenderPlugin for WavedromPlugin {
    fn name(&self) -> &str {
        "wavedrom"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Fenced
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let raw = node.get("raw").and_then(Value::as_str).unwrap_or("");
        let svg = node
            .get("data")
            .and_then(|d| d.get("svg"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| is_safe_svg(s));
        let out = match (cx.target(), svg) {
            (Target::Html, Some(svg)) => format!(
                "<figure{}>\n{svg}\n</figure>\n",
                html_id_class(node, &["mp-wavedrom"])
            ),
            (Target::Html, None) => format!(
                "<pre{}>{}</pre>\n",
                html_id_class(node, &["wavedrom"]),
                escape_html(raw)
            ),
            (Target::Typst, Some(svg)) => format!(
                "#figure(image(bytes(\"{}\"), format: \"svg\"))\n\n",
                escape_typst_string(svg)
            ),
            (Target::Typst, None) => {
                format!("#mp-wavedrom-src(\"{}\")\n\n", escape_typst_string(raw))
            }
        };
        cx.push_str(&out);
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        match target {
            Target::Html => a.push_css(WAVEDROM_CSS),
            Target::Typst => a.push_preamble(WAVEDROM_TYPST),
        }
        a
    }
}
