//! A custom plugin set wired into [`markplus::Pipeline`]: the program a
//! plugin author ships instead of `mpc` (which can only load the built-in
//! plugins). Walkthrough: `docs/creating-a-plugin.md`.
//!
//! ```text
//! cargo run --example custom_plugin -- notes.md notes.html
//! cargo run --example custom_plugin -- notes.md notes.pdf
//! ```
//!
//! It adds:
//! - `:::details {summary="…"}` … `:::`: a collapsible block (render plugin);
//! - `:[HTML]{abbr title="…"}`: an abbreviation (render plugin);
//! - `word-count`: counts words into `plugin_data.word_count` and warns about
//!   `details` blocks without a summary (expand plugin).

use markplus::core::json::SiteAsset;
use markplus::expand::{ExpandContext, ExpandError, ExpandPlugin, ensure_plugin_data};
use markplus::render::filters::{escape_html, escape_typst, escape_typst_string};
use markplus::render::plugin::node_children;
use markplus::render::{Assets, NodeKind, RenderCx, RenderPlugin, Target};
use markplus::{Format, Pipeline, PipelineOptions, Plugin};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// Render plugin: `:::details {summary="…"}`
// ---------------------------------------------------------------------------

/// `attrs[key]` as a string, if present.
fn attr<'a>(node: &'a Value, key: &str) -> Option<&'a str> {
    node.get("attrs")?.get(key)?.as_str()
}

pub struct DetailsPlugin;

impl RenderPlugin for DetailsPlugin {
    fn name(&self) -> &str {
        "details"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    // `supports` defaults to every target; this plugin renders both.

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let summary = attr(node, "summary").unwrap_or("Details");
        let open = node
            .get("attrs")
            .and_then(|a| a.get("open"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match cx.target() {
            Target::Html => {
                cx.push_str(if open {
                    "<details class=\"mp-details\" open>"
                } else {
                    "<details class=\"mp-details\">"
                });
                // Author text is untrusted: always escape it.
                cx.push_str(&format!("<summary>{}</summary>\n", escape_html(summary)));
                // Children go back through the engine, so nested plugins,
                // footnotes and heading ids keep working.
                cx.render_blocks(node_children(node));
                cx.push_str("</details>\n");
            }
            Target::Typst => {
                // Calls the helper defined in `assets(Target::Typst)`.
                let body = cx.render_blocks_to_string(node_children(node));
                cx.push_str(&format!(
                    "#mp-details(\"{}\")[\n{}]\n",
                    escape_typst_string(summary),
                    body
                ));
            }
        }
    }

    fn assets(&self, target: Target) -> Assets {
        let mut assets = Assets::default();
        match target {
            Target::Html => assets.push_css(
                ".mp-details { border: 1px solid #ccc; border-radius: 4px; padding: .5rem 1rem; }\n\
                 .mp-details > summary { cursor: pointer; font-weight: 600; }",
            ),
            // A PDF can't collapse: show the summary as a heading-like line.
            Target::Typst => assets.push_preamble(
                "#let mp-details(summary, body) = block(stroke: 0.5pt + luma(180), \
                 radius: 3pt, inset: 8pt, width: 100%)[*#summary* \\ #body]",
            ),
        }
        assets
    }
}

// ---------------------------------------------------------------------------
// Render plugin: `:[HTML]{abbr title="…"}`
// ---------------------------------------------------------------------------

pub struct AbbrPlugin;

impl RenderPlugin for AbbrPlugin {
    fn name(&self) -> &str {
        "abbr"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Widget
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let title = attr(node, "title").unwrap_or("");
        let text = cx.render_inlines_to_string(node_children(node));
        match cx.target() {
            Target::Html => cx.push_str(&format!(
                "<abbr title=\"{}\">{}</abbr>",
                escape_html(title),
                text
            )),
            // PDF has no hover: write the expansion after the term.
            Target::Typst if !title.is_empty() => {
                cx.push_str(&format!("{text} ({})", escape_typst(title)))
            }
            Target::Typst => cx.push_str(&text),
        }
    }
}

// ---------------------------------------------------------------------------
// Expand plugin: word count + a check
// ---------------------------------------------------------------------------

pub struct WordCountPlugin;

/// Counts words in `text` nodes, at any depth.
fn count_words(nodes: &[Value]) -> usize {
    nodes
        .iter()
        .map(|n| {
            let own = match n.get("t").and_then(Value::as_str) {
                Some("text") => n["text"].as_str().unwrap_or("").split_whitespace().count(),
                _ => 0,
            };
            let kids = ["children", "items"]
                .iter()
                .filter_map(|k| n.get(*k).and_then(Value::as_array))
                .map(|v| count_words(v))
                .sum::<usize>();
            own + kids
        })
        .sum()
}

/// Calls `f` for every `details` directive, at any depth.
fn each_details(nodes: &[Value], f: &mut impl FnMut(&Value)) {
    for n in nodes {
        if n["t"] == "directive" && n["name"] == "details" {
            f(n);
        }
        for key in ["children", "items"] {
            if let Some(kids) = n.get(key).and_then(Value::as_array) {
                each_details(kids, f);
            }
        }
    }
}

impl ExpandPlugin for WordCountPlugin {
    fn name(&self) -> &'static str {
        "word-count"
    }

    fn transform(&self, asset: &mut SiteAsset, ctx: &ExpandContext<'_>) -> Result<(), ExpandError> {
        each_details(&asset.ast, &mut |n| {
            if attr(n, "summary").is_none() {
                let range = n["range"].as_array().and_then(|r| {
                    Some([r.first()?.as_u64()? as usize, r.get(1)?.as_u64()? as usize])
                });
                // Reported as `word-count.details_without_summary`.
                ctx.warn(
                    "details_without_summary",
                    "`details` has no `summary`",
                    range,
                );
            }
        });
        let words = count_words(&asset.ast);
        // Expand plugins may rewrite the AST, but the result must stay valid:
        // `data` objects only on directive / widget / fenced nodes. If not,
        // the whole plugin run is undone and parsing fails.
        ensure_plugin_data(asset).insert("word_count".into(), json!(words));
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// The program
// ---------------------------------------------------------------------------

/// Both parts of `details`: the renderer, and the word count that also checks
/// for missing summaries.
pub fn details_plugin() -> Plugin {
    Plugin::new("details")
        .expand(WordCountPlugin)
        .render(DetailsPlugin)
}

/// The default pipeline plus the plugins above.
pub fn pipeline() -> markplus::Result<Pipeline> {
    Pipeline::with_options(
        PipelineOptions::new()
            .with_plugin(details_plugin())
            .with_plugin(Plugin::new("abbr").render(AbbrPlugin)),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pipeline = pipeline()?;
    let doc = match args.first() {
        Some(input) => pipeline.parse_file(input)?,
        None => pipeline.parse(
            ":::details {summary=\"Why?\"}\nBecause :[HTML]{abbr title=\"HyperText Markup Language\"} is everywhere.\n:::\n",
        )?,
    };
    for d in &doc.diagnostics {
        eprintln!("warning [{}]: {}", d.code, d.message);
    }
    let words = doc
        .asset
        .plugin_data
        .as_ref()
        .and_then(|p| p.get("word_count"))
        .cloned()
        .unwrap_or_default();
    eprintln!("{words} words");

    match args.get(1) {
        Some(output) => {
            let format = Format::from_path(output.as_ref())?;
            std::fs::write(output, pipeline.render(&doc, format)?)?;
        }
        None => println!("{}", pipeline.render_html(&doc)?),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugins_render_html_and_typst_and_count_words() {
        let p = pipeline().unwrap();
        let doc = p
            .parse(":::details {summary=\"<b>Q</b>\"}\nA :[CSS]{abbr title=\"Cascading Style Sheets\"} file.\n:::\n\n:::details\nNo summary.\n:::\n")
            .unwrap();
        assert_eq!(doc.asset.plugin_data.as_ref().unwrap()["word_count"], 5);
        assert!(
            doc.diagnostics
                .iter()
                .any(|d| d.code == "word-count.details_without_summary")
        );

        let html = p.render_html(&doc).unwrap();
        assert!(
            html.contains("<summary>&lt;b&gt;Q&lt;/b&gt;</summary>"),
            "{html}"
        );
        assert!(html.contains("<abbr title=\"Cascading Style Sheets\">CSS</abbr>"));
        assert!(html.contains(".mp-details {"), "CSS asset added once used");

        let typ = p.render_typst(&doc).unwrap();
        assert!(typ.contains("#let mp-details"));
        assert!(typ.contains("CSS (Cascading Style Sheets)"));
        let pdf = p.render(&doc, Format::Pdf).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }
}
