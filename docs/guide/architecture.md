# Architecture

How the MarkPlus Community crates fit together, and what happens between
`mpc render notes.md notes.pdf` and the PDF. Read this before extending
MarkPlus with a plugin or a theme, or before embedding it in your own
program.

## The crates

```mermaid
flowchart TD
  facade["markplus<br/>facade: Pipeline + mpc CLI"]
  core["markplus_core<br/>Markdown → AST<br/>native + WASM"]
  plugins["markplus_plugins<br/>core + render plugin halves"]
  themes["markplus_themes<br/>paper, docs, simple, report"]
  render["markplus_render<br/>AST → HTML / Typst → PDF"]
  facade --> core
  facade --> plugins
  facade --> themes
  facade --> render
  plugins --> core
  plugins --> render
  themes --> render
```

Arrows point from a crate to the crates it depends on.

| Crate | Depends on | Responsibility |
|---|---|---|
| [`markplus_core`](https://github.com/PurnenduK90/markplus-core/blob/main/README.md) | — | Parse Markdown into the AST (JSON); run core plugins; convert legacy syntax; write canonical Markdown. No rendering. Runs natively and as WebAssembly |
| [`markplus_render`](https://github.com/PurnenduK90/markplus-render/blob/main/README.md) | — (reads core's AST JSON) | Turn an AST into HTML or Typst source, through themes (MiniJinja templates) and render plugins; compile Typst to PDF (`pdf` feature) |
| [`markplus_plugins`](https://github.com/PurnenduK90/markplus-plugins/blob/main/README.md) | core, render | The everyday extensions: callout, tabs, columns, code, toc, inline styles, tooltip, mermaid, wavedrom, include |
| [`markplus_themes`](https://github.com/PurnenduK90/markplus-themes/blob/main/README.md) | render | The bundled themes and embedded PDF fonts |
| [`markplus`](../../README.md) | all four | `Pipeline`, which wires them together with sensible defaults, and the `mpc` CLI |
| [`markplus-spec-tests`](https://github.com/PurnenduK90/markplus-spec-tests/blob/main/README.md) | — | Shared conformance examples and AST fixtures (development only) |

Two design rules shape this split:

- **The AST is the contract.** Core and render share no Rust types; render
  consumes the same versioned JSON (`schema: {major: 2, minor: 0}`) that
  `mpc core` prints. You can parse in one process (or in a browser, with the
  WASM build) and render in another, or write your own renderer.
- **Core never renders, render never parses.** Anything that needs both,
  like a callout, is a plugin with two halves.

## The pipeline

```mermaid
flowchart TD
  md["notes.md"] -->|"1. parse (markplus_core)"| ast["SiteAsset (AST JSON)<br/>+ diagnostics"]
  ast -->|"2. core plugins: include, callout, mermaid, wavedrom, toc"| enriched["Enriched AST<br/>directive data, plugin_data.toc"]
  enriched -->|"3. render body: built-in renderers + render plugins"| body["Body + plugin assets<br/>CSS, JS, Typst helpers"]
  body -->|"4. HTML page template (MiniJinja)"| html["HTML page"]
  body -->|"4. Typst page template (MiniJinja)"| typ["Typst source"]
  typ -->|"5. typst compile (pdf feature)"| pdf["PDF"]
```

1. **Parse.** `markplus_core` reads the front matter (a safe YAML subset),
   then parses blocks and inlines into the AST. It is iterative (no
   recursion, so deep nesting cannot overflow the stack, even in WASM),
   linear in time and memory, and records the byte range of every node.
   Problems are *diagnostics* (warnings with a code and range), not errors;
   only invalid front matter (or a failing core plugin) stops a parse.
   [Developer guide](https://github.com/PurnenduK90/markplus-core/blob/main/docs/developer-guide.md).
2. **Core plugins** transform the AST: `include` splices in other files,
   `callout` turns `:::tip` and `> [!TIP]` into `callout` directives,
   `mermaid` and `wavedrom` render diagrams to SVG, `toc` collects the headings. A plugin
   that fails or produces an invalid tree is rolled back.
3. **Render the body.** For each node, the engine uses a render plugin if
   one is registered for it (by directive name, fence language or widget
   name), else its built-in renderer. Plugins also return *assets* (CSS, a
   script, Typst `#let` helpers), which are included only if the document
   uses that plugin.
4. **Page template.** The theme's MiniJinja template receives the body, the
   front matter, the table of contents, the theme variables and the assets,
   and produces the page. Themes can extend another theme and override only
   some templates. [Template context](https://github.com/PurnenduK90/markplus-render/blob/main/docs/template-context.md).
5. **PDF.** Typst source is compiled in process with embedded fonts and the
   document's local images. No external tools, no network.

`mpc convert` takes a different path: parse (Compat mode) → normalise legacy
nodes → write canonical Markdown. Plugins do not run.

## Where to extend

| You want to… | Write a… | Guide |
|---|---|---|
| Change colours, fonts, spacing | Front matter `theme:` or `--var` | [Themes](https://github.com/PurnenduK90/markplus-themes/blob/main/README.md#variables) |
| Change page layout or markup | Theme (`theme.toml` + templates) | [Creating a theme](https://github.com/PurnenduK90/markplus-themes/blob/main/docs/creating-a-theme.md) |
| Add a directive, widget or code language | Render plugin (and maybe a core plugin) | [Creating a plugin](https://github.com/PurnenduK90/markplus-plugins/blob/main/docs/creating-a-plugin.md) |
| Rewrite the AST before rendering | Core plugin | [Creating a plugin](https://github.com/PurnenduK90/markplus-plugins/blob/main/docs/creating-a-plugin.md) |
| Use MarkPlus from Rust | `markplus::Pipeline` | [Library usage](../../README.md#library-usage) |
| Use MarkPlus in a browser | `markplus_core` (WASM) + render (WASM) | [Core usage §7](https://github.com/PurnenduK90/markplus-core/blob/main/docs/usage.md), [Render usage §6](https://github.com/PurnenduK90/markplus-render/blob/main/docs/usage.md) |
| Build your own renderer | Read the AST JSON | [AST reference](https://github.com/PurnenduK90/markplus-core/blob/main/docs/ast-reference.md) |

## Safety

MarkPlus is built to render documents you did not write:

- HTML in a document is shown as text, never run.
- All author text is escaped for its target (HTML or Typst); Typst output
  never runs author text as code, and LaTeX math is translated through a
  bounded translator.
- Style values (`color`, `style`, `columns` widths) pass a CSS allowlist.
- Mermaid and WaveDrom SVG is inlined only if it contains no scripts or event handlers.
- `include` and PDF images are confined to the project root, with size and
  depth limits.
- Parsing is linear and depth-capped, so hostile input cannot exhaust the
  stack or take quadratic time.

Details: [plugins security notes](https://github.com/PurnenduK90/markplus-plugins/blob/main/README.md#security-notes).
