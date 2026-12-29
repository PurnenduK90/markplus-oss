# MarkPlus OSS (Community Edition)

Welcome to the open-source community edition of the MarkPlus ecosystem!

This crate serves two primary purposes:
1. **Command Line Interface**: It provides the `mpc` terminal command, letting you access the MarkPlus open-source tools directly from your shell.
2. **Facade Library**: It has the pipeline and the built-in plugins, and re-exports the underlying crates, so developers only need to manage a single dependency in their `Cargo.toml`.

## Included Components

| Crate | Role |
|---|---|
| [`markplus_core`](https://crates.io/crates/markplus_core) | Markdown → AST (JSON) compiler, canonical Markdown. No plugins |
| [`markplus_render`](https://github.com/PurnenduK90/markplus-render) | AST → HTML / Typst source / PDF renderer, with HTML themes `paper`, `docs`, PDF themes `simple`, `report`, and embedded fonts |

The [built-in plugins](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/plugins.md) are part of this crate:
callout, tabs, columns, align, video, code, toc, inline styles, tooltip, mermaid, wavedrom, include.

## Installation

```bash
cargo install markplus
```

> The crate name is `markplus`, but the installed executable is `mpc` for brevity.

## Documentation

| Guide | |
|---|---|
| [Getting started](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/guide/getting-started.md) | Install, write a document, render HTML and PDF |
| [Writing MarkPlus](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/guide/writing.md) | Every piece of syntax, with examples |
| [Migrating existing Markdown](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/guide/migrating.md) | GitHub / Obsidian notes to canonical MarkPlus |
| [Built-in plugins](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/plugins.md) | Every plugin and its options, use from Rust, security notes |
| [Creating a plugin](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/creating-a-plugin.md) | Your own directives, widgets and fences |
| [`mpc` CLI reference](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/cli.md) | Every command and flag |
| [Architecture](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/guide/architecture.md) | How the crates fit together |

## CLI Usage

| Command | Does |
|---|---|
| `mpc core <file.md>` | Markdown → AST JSON |
| `mpc convert <file.md>` | Legacy Markdown → canonical MarkPlus Markdown |
| `mpc render <in.md\|in.json> <out>` | Render to `.html`, `.typ`, `.pdf` or `.md` |
| `mpc compile <in.md> <out>` | Parse and write `.json`, `.md`, `.html`, `.typ` or `.pdf` |
| `mpc themes list` | Themes with their targets and parents |
| `mpc plugins list` | The plugins and what they render |

```bash
mpc render notes.md notes.html --theme docs        # HTML with a sidebar
mpc compile notes.md notes.pdf --pdf-theme report  # PDF report
mpc convert notes.md --check                       # CI: is it canonical?
```

Full reference (every flag, output formats, theme variables, the `--root`
include sandbox, diagnostics, exit codes and recipes):
**[docs/cli.md](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/cli.md)**.

## Library Usage

```toml
[dependencies]
# With the `mpc` CLI and PDF output (default)
markplus = "2.1"

# Library only, with PDF output
markplus = { version = "2.1", default-features = false, features = ["pdf"] }
```

`markplus::Pipeline` parses with the default expand plugins and renders with
the default render plugins and every bundled theme:

```rust
use markplus::{Format, Pipeline, PipelineOptions};

let pipeline = Pipeline::with_options(
    PipelineOptions::new()
        .with_html_theme("docs")       // default "paper"
        .with_pdf_theme("report")      // default "simple"
        .with_variable("accent", "#1565c0"),
)?;

let doc = pipeline.parse_file("notes.md")?;      // or .parse(&str), .load("ast.json")
for d in &doc.diagnostics {
    eprintln!("{}: {}", d.code, d.message);
}
let html = pipeline.render_html(&doc)?;
let typst = pipeline.render_typst(&doc)?;
let pdf = pipeline.render(&doc, Format::Pdf)?;
let canonical = doc.to_canonical_markdown();

// One step, format from the output extension:
pipeline.compile_file("notes.md", "notes.pdf")?;
```

Other `PipelineOptions`: `with_parse_mode(ParseMode::Canonical)` (warn on
legacy syntax), `with_plugins(false)`, `with_themes_dir(dir)` (extra or
replacement themes), `with_root_dir(dir)` (`include` sandbox).

Your own plugins: `with_plugin(Plugin::new("name").expand(…).render(…))` adds
one after the defaults, with either part or both; one with the same name as a
default replaces it. See
[examples/custom_plugin.rs](https://github.com/PurnenduK90/markplus-oss/blob/main/examples/custom_plugin.rs) (run with
`cargo run --example custom_plugin -- in.md out.html`) and the plugin guide,
[creating-a-plugin.md](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/creating-a-plugin.md).

For anything the pipeline does not cover, use `markplus::plugins`, and the
underlying crates re-exported as `markplus::{core, render, themes}`.
