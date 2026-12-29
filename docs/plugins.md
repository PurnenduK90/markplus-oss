# Built-in plugins

MarkPlus comes with these plugins, in `mpc` and in `markplus::Pipeline`. There is nothing to install or turn on. They are the module `markplus::plugins`.

Each plugin has one or both of these parts:

- an **expand part** (`ExpandPlugin`), which runs after parsing and enriches or rewrites the AST: `include` splicing, `toc` data, Mermaid and WaveDrom SVG, callout normalization;
- a **render part** (`RenderPlugin`), with one HTML set and one Typst set (PDF is compiled Typst). HTML CSS/JS and Typst `#let` helpers are returned as `Assets`, and only for plugins the document actually uses.

| Plugin | Syntax | Expand part | Render part |
|---|---|---|---|
| callout | `:::callout {kind=tip}` / `:::tip` / `> [!TIP]` | `CalloutExpandPlugin` | `CalloutPlugin` |
| tabs | `:::tabs` + `:::tab {title=…}` | — | `TabsPlugin`, `TabPlugin` |
| columns | `:::columns` + `:::col` or `---` | — | `ColumnsPlugin`, `ColPlugin` |
| align | `:::align {to=center}` | — | `AlignPlugin` |
| video | `:::video {src=…}` | — | `VideoPlugin` |
| code | ```` ```rust {title=… linenos highlight="2-3"} ```` | — | `CodePlugin` (per language) |
| toc | `:::toc {depth=3}` | `TocExpandPlugin` | `TocPlugin` |
| inline styles | `:[x]{mark}` `kbd` `badge` `color` `spoiler` `style` `sup` `sub` `del` `u` `br` | — | `InlineStylePlugin` |
| tooltip | `:[term]{tooltip text="…"}` | — | `TooltipPlugin` |
| mermaid | `:::mermaid` | `MermaidExpandPlugin` | `MermaidPlugin` |
| wavedrom | `:::wavedrom` | `WavedromExpandPlugin` | `WavedromPlugin` |
| include | `:::include {src=file}` | `IncludePlugin` | — |

**Make your own:** [creating a plugin](creating-a-plugin.md) (expand and render parts, assets, safety, testing). A runnable example binary with custom plugins: [custom_plugin.rs](../examples/custom_plugin.rs).

## Use them from Rust

`Pipeline` registers every plugin. Each has a function that returns it as one `markplus::Plugin`, such as `plugins::toc::plugin()`.

To use only some of them, turn the defaults off and add the ones you want:

```rust
use markplus::{Pipeline, PipelineOptions, plugins};

let pipeline = Pipeline::with_options(
    PipelineOptions::new()
        .with_plugins(false)
        .with_plugin(plugins::callout::plugin())
        .with_plugin(plugins::toc::plugin()),
)?;
```

For full control, run the three steps yourself:

```rust
use std::sync::Arc;
use markplus::expand::{ExpandOptions, ExpandRegistry};
use markplus::plugins::*;
use markplus::render::{RenderEngine, SiteAsset};

let mut asset = markplus::core::parse_document(&source)?;

let plugins = ExpandRegistry::new()
    .with(IncludePlugin::new().with_root("site").strict(true))
    .with(MermaidExpandPlugin::with_renderer(|src| my_renderer(src)))
    .with(TocExpandPlugin::new().levels(2, 4));
let opts = ExpandOptions::new().with_source_path("site/index.md").with_root_dir("site");
let warnings = plugins.expand(&mut asset, &opts)?;

let engine = RenderEngine::builder()
    .with_plugin(Arc::new(CalloutPlugin))
    .with_plugin(Arc::new(TabsPlugin))
    .with_plugins(code_plugins_for(["rust", "python", "mylang"]))
    .with_plugins(inline_style_plugins())
    .build()?;
let asset = SiteAsset::from_json_value(serde_json::to_value(&asset)?)?;
let html = engine.render_html_with_theme(&asset, "default")?;
```

Order matters for expand plugins: `include` must come before the plugins that read the content it splices in. `toc` should come last.

| Function | Purpose |
|---|---|
| `default_plugins() -> Vec<Plugin>` | every built-in plugin |
| `register_default_expand_plugins(&mut ExpandRegistry) -> &mut ExpandRegistry` | adds `include`, `callout`, `mermaid`, `wavedrom`, `toc`, in that order |
| `default_expand_plugins() -> ExpandRegistry` | a new registry with the above |
| `default_render_plugins() -> Vec<Arc<dyn RenderPlugin>>` | every render plugin |
| `register_default_render_plugins(RenderEngineBuilder) -> RenderEngineBuilder` | `builder.with_plugins(default_render_plugins())` |

## In WebAssembly

The library builds for `wasm32-unknown-unknown`:

```toml
markplus = { version = "2.1", default-features = false }
```

All plugins are there except `include`, which reads files. The built-in Mermaid and WaveDrom renderers are native only, so diagrams are written as escaped source, for a script on the page to draw.

## Plugins

### callout

```markdown
:::callout {kind=warning title="Limits"}
Stay below 5 V.
:::

:::tip {open=false}
Collapsed until clicked.
:::

> [!NOTE]
> GFM alerts render the same way.
```

- `kind`: `note` (default), `tip`, `important`, `warning` or `caution`. An unknown kind becomes `note`, with the warning `callout.unknown_kind`.
- `title`: defaults to the capitalized kind.
- `open`: if this attribute is present the callout is collapsible (`<details>`); `open=false` starts it collapsed.
- The expand part rewrites the shorthands `:::note`, `:::tip`, … and the GFM alerts into `callout` directives (`CalloutExpandPlugin::convert_alerts(false)` keeps alerts as blockquotes), then stores `data: {kind, title, collapsible, open}`.
- HTML: `<aside class="mp-callout mp-callout-<kind>" role="note">`, or a `<details>`. Typst: `#mp-callout(kind:, title:)[…]`, always expanded.

### tabs / tab

```markdown
:::tabs
:::tab {title=Rust}
`cargo add markplus`
:::
:::tab {title=Python selected}
`pip install markplus`
:::
:::/tabs
```

- HTML follows the WAI-ARIA tabs pattern:
  - a `role="tablist"` of `<button role="tab" aria-selected aria-controls>`;
  - `<section role="tabpanel" aria-labelledby tabindex="0">` panels;
  - the inline script handles clicks, `←`/`→`/`Home`/`End` and roving `tabindex`.
- **Without JavaScript** the tab list stays `hidden` and every panel is shown with its own title, as consecutive sections.
- `selected` picks the tab shown first. Children that are not `tab` directives render in place.
- Typst renders each tab as a titled section (`#mp-tab`). A lone `:::tab` renders as one section.

### columns / col

```markdown
:::columns {gap=2em}
:::col {width=30%}
Left
:::
:::col
Right
:::
:::/columns

:::columns
First

---

Second
:::
```

- With `col` children, each `col` is one column. Without them, `---` separates the columns.
- `gap` is a CSS length. `width` is a length, a percentage or `Nfr`. Invalid values are dropped.
- HTML: a wrapping flexbox (`.mp-columns` / `.mp-col`). Typst: `#columns(n, gutter:)[… #colbreak() …]`, or `#grid(columns: (…))` when widths are set.

### align

```markdown
:::align {to=center}
![Logo](logo.png){width=200}
:::
```

- `to`: `left`, `center` (default) or `right`.
- HTML: `<div class="mp-align mp-align-center">`. Typst: `#align(center)[…]`.

### video

```markdown
:::video {src="https://www.youtube.com/watch?v=aqz-KE-bpKQ" title="Big Buck Bunny"}
An optional caption.
:::
```

- `src`: a YouTube or Vimeo URL (page or embed), or a video file (`.mp4`, `.m4v`, `.webm`, `.ogv`, `.mov`). Any other URL becomes a link.
- `title` names the video for screen readers and in PDF; `width` is a CSS length, a percentage or a number of pixels.
- HTML: `<figure class="mp-video">` with `<video controls>`, or an `<iframe>` whose URL is built from the video's id, so a document cannot embed any other page. YouTube uses `youtube-nocookie.com`.
- YouTube refuses to play (error 153) on a page opened from disk as `file://…`; view the page through a web server.
- Typst: a framed link, with the caption.

### code

````markdown
```rust {title="main.rs" linenos=10 highlight="2-3,5"}
...
```
````

- `title` adds a caption.
- `linenos` (a flag, or the `.linenos` class) shows line numbers; `linenos=N` or `start=N` sets the first number.
- `highlight` lists lines to emphasize, numbered from 1 within the block: `"2-3,5"`, `[2, 5]` or `4`.
- HTML:
  - `<figure class="mp-code"><pre class="language-x line-numbers" data-line data-start><code class="language-x">`;
  - these are the class and attribute hooks that Prism (with the line-numbers and line-highlight plugins) and highlight.js read;
  - each line is a `<span class="mp-line" data-n>`, so numbers and highlights also work with CSS alone.
- No highlighting grammars are bundled.
- Typst: `#mp-code(…)[#raw(block: true, lang: …)]`, with a `raw.line` show rule for numbers and highlights.
- Render plugins are matched by fence name, so `code_plugins()` registers one plugin per name in `DEFAULT_CODE_LANGUAGES`: `""` for indented code, `text`, and about 80 common languages and aliases. Add others with `code_plugins_for([...])` or `CodePlugin::new(lang)`. Other fences use the built-in renderer.

### toc

```markdown
:::toc {title="On this page" depth=2}
:::
```

- `TocExpandPlugin` writes `plugin_data["toc"] = [{level, text, slug}, …]`. It uses `markplus_render::context::build_toc`, so its slugs match the HTML heading `id`s exactly, including explicit `{#id}` values and `-1`/`-2` deduplication.
- `levels(min, max)` filters the entries.
- It also fills `data.toc` on each `:::toc` directive, keeping entries down to its `depth` (default 3).
- HTML: `<nav class="mp-toc">` with nested `<ol>` lists. Typst: `#outline(title:, depth:)`.

### Inline styles

| Widget | Example | HTML | Typst |
|---|---|---|---|
| `mark` | `:[key point]{mark}` | `<mark>` | `#highlight` |
| `kbd` | `:[Ctrl+C]{kbd}` | `<kbd class="mp-kbd">` | `#mp-kbd` |
| `badge` | `:[beta]{badge kind=warning}`, `:[x]{badge color="#0a0"}` | `<span class="mp-badge mp-badge-warning">` | `#mp-badge` |
| `color` | `:[err]{color value=red bg="#ff0"}` | `<span class="mp-color" style="color: red; …">` | `#text(fill:)`, `#highlight(fill:)` |
| `spoiler` | `:[the butler]{spoiler}` | `<span class="mp-spoiler" tabindex="0">`, blurred until hover or focus | `#mp-spoiler`, a blacked-out box |
| `style` | `:[x]{style css="font-weight: bold; color: #c00"}` or `:[x]{style color=red}` | `<span class="mp-style" style="…">` | mapped to `#text`, `#highlight`, `#underline`, `#strike`, `#upper`, `#smallcaps`, … |
| `sup` / `sub` / `del` | `:[2]{sup}` | `<sup>` / `<sub>` / `<del>` | `#super` / `#sub` / `#strike` |
| `u` | `:[text]{u}` | `<u>` | `#underline` |
| `br` | `one:[]{br}two` | `<br>` | `#linebreak()` |

Use `br` for a line break in a table cell or heading; elsewhere end the line with `\`.

`color value=…` is what `mpc convert` writes for `<span style="color:…">`.

### tooltip

```markdown
The :[LO]{tooltip text="local oscillator"} drives the mixer.
```

- HTML: `<span class="mp-tooltip" tabindex="0" title="…" data-tooltip="…">`, with a CSS bubble shown on hover and on keyboard focus.
- Typst: the term followed by a `#footnote[…]`.

### mermaid

````markdown
:::mermaid
graph LR
  A --> B
:::
````

- `MermaidExpandPlugin` stores the SVG in `data.svg`:
  - `MermaidExpandPlugin::new()` (native) uses `mermaid-rs-renderer`; a panic inside the renderer is caught;
  - `MermaidExpandPlugin::with_renderer(|src| …)` works with any renderer, on wasm too;
  - a failure, or an `%%{init: …}%%` line with more than 64 brackets, warns `mermaid.render_failed`.
- HTML: `<figure class="mp-mermaid">` with the inline SVG.
  - Without SVG (WebAssembly, or after a failure): `<pre class="mermaid">` holding the escaped source, for Mermaid JS on the page (MarkPlus does not load Mermaid JS).
- Typst: `#figure(image(bytes("…"), format: "svg"))`; without SVG, the source in a framed `raw` block.

### wavedrom

````markdown
:::wavedrom
{ signal: [
  { name: "clk", wave: "p...." },
  { name: "bus", wave: "x.=.x", data: ["data"] }
]}
:::
````

- The source is [WaveJSON](https://wavedrom.com/tutorial.html); JSON5 is accepted. Only `signal` diagrams are supported, not `reg` or `assign`, and `config.skin` is ignored.
- `WavedromExpandPlugin` (native) stores the SVG in `data.svg`. A failure, or a diagram over the size limits (10,000 cycles, `hscale` 100, brackets 32 levels deep), warns `wavedrom.render_failed`.
- HTML: `<figure class="mp-wavedrom">` with the inline SVG. Without SVG (WebAssembly, or after a failure): the escaped source in `<pre class="wavedrom">`.
- Typst: an SVG `image` figure; without SVG, the source in a framed `raw` block.

### include

```markdown
:::include {src="chapters/intro.md"}
:::

:::include {src="data/gain.csv" delimiter=";" rows="1-20"}
:::

:::include {src="src/main.rs" lines="10-30" title="main.rs" linenos}
:::
```

| File | Result |
|---|---|
| `.md`, `.markdown` | parsed with `markplus_core` and spliced in place. Nested includes expand, headings are aligned and frontmatter is dropped. |
| `.csv`, `.tsv` | a `table`. Options: `header` (default `true`), `delimiter` (`;`, `tab`, any single character), `rows="a-b"`, `cols="a-b"`. |
| `.json` | an array of objects becomes a `table`, an object a `definition_list`, anything else a `json` fence. |
| `.yaml`, `.yml` | a mapping becomes a `definition_list`; anything else a `yaml` fence, with the warning `include.yaml_fallback`. |
| `.mmd`, `.mermaid` | a `mermaid` fence |
| anything else | a code fence. The language comes from the extension (`extension_to_language`; unknown extensions become `text`); `lang=` overrides it and `lines="a-b"` selects lines. |

- `as=md|csv|tsv|json|yaml|mermaid|code` forces the file kind.
- Other attributes (`title`, `linenos`, `highlight`, …) and the directive's `id` and classes carry over to generated fences, so `code` renders them.
- **YAML**: core does not expose a YAML API. Included YAML goes through core's frontmatter parser (the subset in [parsing-spec.md](https://github.com/PurnenduK90/markplus-core/blob/main/docs/parsing-spec.md) §2), and the mapping it returns goes through `parse_json_data_to_ast`. Nested values become JSON text inside the definition list.
- **Paths** are relative to the including document: `ExpandOptions::source_path`, or the included file for nested includes.
- **Images** in included Markdown are written relative to their own file. Their relative `src` is rewritten relative to the top-level document's directory (`chapters/one.md` with `![](fig.png)` becomes `chapters/fig.png`), so HTML and PDF output find them. URLs, absolute paths, `#…`, `data:` and wikilink images are left as they are.
- **Headings** of an included Markdown file are shifted so that its top level sits one below the last heading before the directive in the including document, capped to `1..=6`. If no heading precedes the directive, nothing shifts. `shift=N` sets the shift and `align=false` disables it (globally: `IncludePlugin::align_headings(false)`).
- **Errors** produce a warning `include.<code>` and remove the directive. With `IncludePlugin::strict(true)` they fail the compile instead.
  - Codes: `missing_src`, `missing_file`, `outside_root`, `circular`, `max_depth`, `too_many`, `too_large`, `read_error`, `parse_error`, `yaml_fallback`.
  - Parser warnings inside included Markdown are reported as `include.<code>`, with `file:line:column` in the message.
  - A circular include names the whole chain: `a.md -> b.md -> a.md`.
- **Limits** for each document. In Rust, `IncludePlugin` and `ExpandOptions` can change them:

  | Limit | Default | Beyond it |
  |---|---|---|
  | Levels of nested includes | 16 | that include is left out (`max_depth`) |
  | Size of one file | 8 MiB | that include is left out (`too_large`) |
  | Included files, counted each time | 10,000 | all further includes are left out (`too_many`) |
  | Size of all included files, counted each time | 64 MiB | all further includes are left out (`too_large`) |

## Security notes

- **Escaping.**
  - All author text (titles, labels, tooltip text, code, Mermaid source) is escaped for its target: `markplus_render::filters::escape_html`, `escape_typst` and `escape_typst_string`.
  - Typst output never interpolates author text as code.
- **No raw CSS.** `style`, `color`, `badge color` and the `columns` `gap`/`width` values go through an allowlist (`markplus::plugins::css`):
  - Only typed values are accepted: colors (`#hex`, `rgb()`/`hsl()` with numbers, named colors), lengths, and fixed keyword sets.
  - Allowed properties: `color`, `background-color`, `font-*`, `text-decoration`, `text-transform`, `letter-spacing`, `opacity`, `border-radius` and `padding`.
  - `url()`, `expression()`, escapes, comments, quotes and `;` inside values are rejected. Everything else is dropped.
- **IDs and classes** from attributes are HTML-escaped. Generated ids (tabs) are derived from the author id or the node's source offset.
- **Mermaid and WaveDrom SVG** is inlined only if it passes a conservative check: it must start with `<svg`/`<?xml` and contain no `<script`, `<foreignObject`, `<iframe`/`<object`/`<embed`, no `on*=` attributes and no `javascript:`/`vbscript:`/`data:text/html`. Otherwise the escaped source is emitted instead. `data.svg` from an untrusted AST is treated as untrusted.
- **include sandbox.**
  - Every path is resolved with `canonicalize` (which follows `..` and symlinks) and must stay inside the root: `IncludePlugin::with_root`, else `ExpandOptions::root_dir`, else the top-level document's directory.
  - The depth, the number and the size of included files are [limited](#include), so a few small files that include each other many times cannot fill the memory.
  - Diagnostics name paths relative to the root, not absolute paths.
- **Assets** are static strings compiled into MarkPlus: small CSS, one tabs script, and Typst `#let` helpers prefixed `mp-`.

## Examples

```text
cargo run --example showcase -- out/
typst compile out/showcase.typ
```
