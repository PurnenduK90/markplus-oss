# Creating a plugin

A plugin adds a new kind of content to MarkPlus: a collapsible block, a chart,
a keyboard shortcut, data pulled from a file. You don't change the Markdown
syntax. Every plugin hangs off one of these extension points the parser
already understands:

| Syntax | AST node | `NodeKind` | Example |
|---|---|---|---|
| `:::name {attrs}` … `:::` | `directive` (holds blocks) | `Directive` | `:::details {summary="Why?"}` |
| `:[content]{name attrs}` | `widget` (holds inline content) | `Widget` | `:[Ctrl]{kbd}` |
| `:::name {raw}` … `:::` | `fenced` (holds the text as written in `raw`) | `Fenced` | `:::plantuml {raw}` |

Use the `raw` form when the content is another language rather than Markdown,
such as a diagram. `:::mermaid` and `:::wavedrom` are always raw and need no
`{raw}`. Code fences (```` ```rust ````) are for code; they give the same
`fenced` node, so a `Fenced` plugin named after a language can restyle it.

A plugin has one or both of these parts:

- **Expand part** (`markplus::ExpandPlugin`). It runs once after parsing, on
  the whole document: to read files, compute data, check the document and
  report warnings, or rewrite nodes.
- **Render part** (`markplus_render::RenderPlugin`). It turns the node into
  HTML and into Typst, which MarkPlus compiles to PDF.

Which ones you need depends on what your block becomes:

| Your block… | Parts | Example |
|---|---|---|
| can be replaced with blocks that MarkPlus already knows, such as a table | expand | `include` |
| needs its own HTML and Typst | render | `tabs` |
| needs its own HTML and Typst, and data prepared before | both | `toc`, `mermaid` |

Prefer the first kind where it is enough: it works in HTML, in PDF and in
every theme, without rendering code.

Without any plugin, a directive renders as a generic `<div>` and a widget as
a `<span>`, so documents never break when a plugin is missing.

The complete, tested example of this guide is
[examples/custom_plugin.rs](../examples/custom_plugin.rs):

```bash
cargo run --example custom_plugin -- notes.md notes.html
cargo test --example custom_plugin
```

## 1. Look at the AST

Write the syntax you want and look at what the parser makes of it:

```markdown
:::details {summary="Why?" open}
Because :[HTML]{abbr title="HyperText Markup Language"} is everywhere.
:::
```

```bash
mpc core notes.md --pretty
```

```json
{
  "t": "directive",
  "name": "details",
  "attrs": { "summary": "Why?", "open": true },
  "children": [
    { "t": "paragraph", "children": [
      { "t": "text", "text": "Because " },
      { "t": "widget", "name": "abbr",
        "attrs": { "title": "HyperText Markup Language" },
        "children": [{ "t": "text", "text": "HTML" }] },
      { "t": "text", "text": " is everywhere." }
    ] }
  ]
}
```

Attribute values are typed: `open` is `true`, `n=3` is a number, `tags=[a,b]`
a list, and everything else a string. Nodes may also carry `id` and
`classes`. The full attribute syntax is in
[parsing-spec.md §3](https://github.com/PurnenduK90/markplus-core/blob/main/docs/parsing-spec.md).

## 2. The render part

```rust
use markplus_render::filters::{escape_html, escape_typst_string};
use markplus_render::plugin::node_children;
use markplus_render::{Assets, NodeKind, RenderCx, RenderPlugin, Target};
use serde_json::Value;

pub struct DetailsPlugin;

impl RenderPlugin for DetailsPlugin {
    fn name(&self) -> &str { "details" }              // matches `:::details`
    fn kind(&self) -> NodeKind { NodeKind::Directive }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let summary = node["attrs"]["summary"].as_str().unwrap_or("Details");
        match cx.target() {
            Target::Html => {
                cx.push_str("<details class=\"mp-details\">");
                cx.push_str(&format!("<summary>{}</summary>\n", escape_html(summary)));
                cx.render_blocks(node_children(node));    // the directive's content
                cx.push_str("</details>\n");
            }
            Target::Typst => {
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
        let mut a = Assets::default();
        match target {
            Target::Html => a.push_css(".mp-details { border: 1px solid #ccc; padding: .5rem 1rem; }"),
            Target::Typst => a.push_preamble(
                "#let mp-details(summary, body) = block(stroke: 0.5pt, inset: 8pt)[*#summary* \\ #body]",
            ),
        }
        a
    }
}
```

### What each method does

| Method | Purpose |
|---|---|
| `name()` | The node name it handles: the directive or widget name, or the fence's language |
| `kind()` | `Directive`, `Widget` or `Fenced` |
| `supports(target)` | Optional, default all. Return `false` for a target to let the built-in renderer handle it (e.g. HTML-only plugins). |
| `render(node, cx)` | Write the output for `cx.target()` |
| `assets(target)` | Optional. CSS / JS for HTML, Typst definitions (`preamble`) for Typst. Added to the page once, and only if the document uses the plugin. |

`RenderCx` is where the output goes:

| `cx.…` | Does |
|---|---|
| `target()` | `Target::Html` or `Target::Typst` |
| `push_str(s)`, `out()`, `write!(cx, …)` | Append output |
| `render_blocks(nodes)` / `render_inlines(nodes)` | Render child nodes through the engine, so nested plugins, footnotes and heading ids keep working |
| `render_blocks_to_string` / `render_inlines_to_string` | The same, returned as a string, e.g. to wrap it |
| `assets_mut()` | Add assets that depend on the node (static ones go in `assets()`) |

Use `render_blocks` for a directive's `children` and `render_inlines` for a
widget's. A fenced block has no children: its text is `node["raw"]`.

### Escaping: the one rule that matters

Everything in the node came from the document author. Your output is
inserted into the page **as is**, so escape every piece of author text for
its target:

| Where it goes | Use (`markplus_render::filters`) |
|---|---|
| HTML text or attribute | `escape_html` |
| HTML `href` / `src` | Check `is_safe_url_scheme(url, false)` first (it rejects `javascript:` and similar), then `escape_href` |
| Typst markup `[…]` | `escape_typst` |
| Typst string `"…"` | `escape_typst_string` |

Output from `cx.render_*` is already rendered and must not be escaped again.
Never build CSS, JavaScript or Typst code from author text. If the author
picks a colour or size, check it against an allowlist first (see
`markplus::plugins::css` for how the built-in plugins do it).

### A widget

The same shape, with `NodeKind::Widget` and inline children:

```rust
pub struct AbbrPlugin;

impl RenderPlugin for AbbrPlugin {
    fn name(&self) -> &str { "abbr" }                 // `:[HTML]{abbr title="…"}`
    fn kind(&self) -> NodeKind { NodeKind::Widget }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let title = node["attrs"]["title"].as_str().unwrap_or("");
        let text = cx.render_inlines_to_string(node_children(node));
        match cx.target() {
            Target::Html => cx.push_str(&format!(
                "<abbr title=\"{}\">{text}</abbr>", escape_html(title))),
            // PDF has no hover: write the expansion after the term.
            Target::Typst => cx.push_str(&format!("{text} ({})", escape_typst(title))),
        }
    }
}
```

### Design for both outputs

- **PDF is static.** No hover, no clicks, no scripts. Decide what the PDF
  shows instead: the expansion after an abbreviation, every tab one after
  another, a link written out.
- **Prefix your CSS classes and Typst names** (`mp-details`, `#let
  mp-details`) to avoid clashing with themes and other plugins.
- **Use theme variables in CSS** (`var(--mp-accent, #0969da)`) so your
  plugin follows the theme's colours.

## 3. The expand part

Add one when the plugin needs the whole document or the outside world before
rendering:

- read files or run a tool: `include` splices files, `mermaid` turns
  diagrams into SVG;
- compute data once: `toc` collects headings into `plugin_data.toc`;
- check the document and warn: a missing attribute, an unknown option;
- rewrite nodes: `callout` turns `:::tip` into `:::callout {kind=tip}`.

```rust
use markplus::core::json::SiteAsset;
use markplus::expand::{ExpandContext, ExpandError, ExpandPlugin, ensure_plugin_data};
use serde_json::json;

pub struct WordCountPlugin;

impl ExpandPlugin for WordCountPlugin {
    fn name(&self) -> &'static str { "word-count" }

    fn transform(&self, asset: &mut SiteAsset, ctx: &ExpandContext<'_>) -> Result<(), ExpandError> {
        // ... walk asset.ast ...
        ctx.warn("details_without_summary", "`details` has no `summary`", None);
        ensure_plugin_data(asset).insert("word_count".into(), json!(words));
        Ok(())
    }
}
```

- **Where results go:**
  - document-wide data in `asset.plugin_data` (`ensure_plugin_data`);
  - per-node data in the node's `data` object (`ensure_node_data`), on
    `directive`, `widget` and `fenced` nodes only.

  The render part reads them back (`node["data"]`), and theme templates get
  `plugin_data`.
- **Warnings:** `ctx.warn(code, message, range)` gets the plugin name as a
  prefix (`word-count.details_without_summary`). Pass the node's `range`, and
  `mpc` prints the line. Nodes from an included file have no `range`. Warnings never stop the document.
- **Errors:** return `Err(ExpandError::message(…))` only for a hard failure.
  Plugins run atomically: if one returns an error or leaves an invalid AST,
  the document is left as it was before that run and parsing fails.
- **Order:** expand plugins run in registration order. The defaults run
  `include`, `callout`, `mermaid`, `wavedrom`, `toc`; yours run after them.
- **Pure where possible:** `ctx.source_path` and `ctx.root_dir` give the
  document's path and the project root. Read files only inside the root, as
  `include` does.

## 4. Use the plugin

**With `markplus::Pipeline`**, the usual way to ship your own `mpc`-like
program:

```rust
use markplus::{Pipeline, PipelineOptions, Plugin};

let details = Plugin::new("details")      // both parts, under one name
    .expand(WordCountPlugin)
    .render(DetailsPlugin);

let pipeline = Pipeline::with_options(
    PipelineOptions::new()
        .with_plugin(details)
        .with_plugin(Plugin::new("abbr").render(AbbrPlugin)),
)?;
pipeline.compile_file("notes.md", "notes.pdf")?;
```

Call `.render(…)` once for each node name, as `tabs` does for `tabs` and
`tab`. All the default plugins and themes stay available:

- **Replace a built-in plugin:** give yours the same name, such as
  `Plugin::new("callout")`. It replaces all parts of the built-in one.
- **Replace only one part:** give your plugin another name, and the part the
  same name as the built-in part.
- **Turn a built-in plugin off:** add `Plugin::new("video")` without parts.

**Step by step, without `Pipeline`:**

```rust
use std::sync::Arc;
use markplus::expand::ExpandOptions;
use markplus::render::RenderEngine;

let mut asset = markplus::core::parse_document(&markdown)?;
let mut plugins = markplus::plugins::default_expand_plugins();
plugins.register(WordCountPlugin);
let warnings = plugins.expand(&mut asset, &ExpandOptions::new())?;

let engine = markplus::plugins::register_default_render_plugins(
        markplus::themes::register_default_themes(RenderEngine::builder()))
    .with_plugin(Arc::new(DetailsPlugin))
    .build_with_templates(Default::default())?;
```

**In the browser (WASM),** render plugins can be written in JavaScript:

```js
renderer.register_js_plugin("directive", "details",
  (node, children) => `<details><summary>${escapeHtml(node.attrs?.summary ?? "Details")}</summary>${children}</details>`,
  /* optional Typst function */);
```

`children` is already rendered. Escaping is your job here too.

**`mpc` cannot load plugins.** Plugins are compiled Rust code, so the stock
`mpc` only has the built-in ones. Build your own binary with `Pipeline` as
above; [custom_plugin.rs](../examples/custom_plugin.rs) is a
complete one in under 300 lines.

## 5. Test it

Render a small document both ways and check the output, the assets and the
warnings. From the example:

```rust
#[test]
fn plugins_render_html_and_typst() {
    let p = pipeline().unwrap();
    let doc = p.parse(":::details {summary=\"<b>Q</b>\"}\nA :[CSS]{abbr title=\"Cascading Style Sheets\"} file.\n:::\n").unwrap();

    let html = p.render_html(&doc).unwrap();
    assert!(html.contains("<summary>&lt;b&gt;Q&lt;/b&gt;</summary>"));  // escaped
    assert!(html.contains(".mp-details {"));                             // CSS added

    let typ = p.render_typst(&doc).unwrap();
    assert!(typ.contains("#let mp-details"));
    assert!(p.render(&doc, Format::Pdf).unwrap().starts_with(b"%PDF-")); // compiles
}
```

Worth covering:

- **Hostile input:** `<script>`, quotes, `"]` and `#` in every attribute and
  in the content. The HTML must show them as text, and the PDF must still
  compile.
- **Edge cases:** a missing attribute, empty content, the plugin nested
  inside itself or inside a list or blockquote.
- **PDF:** compiling to PDF catches broken Typst, which rendering to Typst
  source alone doesn't.

## 6. Package it as a crate

Publish your plugin from your own repository. It needs `markplus` for
`Plugin` and `ExpandPlugin`, and `markplus_render` for the render part:

```toml
[dependencies]
markplus = { version = "2.1", default-features = false }         # no command line, Typst or fonts
markplus_render = { version = "0.2", default-features = false }
serde_json = "1"
```

With `default-features = false`, the plugin compiles for
`wasm32-unknown-unknown` too, so the same plugin works in a web editor.
Export a function `plugin() -> Plugin`, as every built-in plugin does, so users
add it with `.with_plugin(your_crate::plugin())`. The built-in plugins in [`src/plugins/`](../src/plugins) are complete
references: `callout.rs` (directive, both parts), `inline_style.rs`
(widgets), `code.rs` (fenced), `toc.rs` (expand data used by the render part).
