# MarkPlus OSS (Community Edition)

Welcome to the open-source community edition of the MarkPlus ecosystem!

This crate serves two primary purposes:
1. **Command Line Interface**: It provides the `mpc` terminal command, letting you access the MarkPlus open-source tools directly from your shell.
2. **Facade Library**: It acts as a central hub, re-exporting the underlying MarkPlus crates so developers only need to manage a single dependency in their `Cargo.toml`.

## Included Components

| Crate | Role |
|---|---|
| [`markplus_core`](https://crates.io/crates/markplus_core) | Markdown → AST (JSON) compiler, canonical Markdown |
| [`markplus_render`](https://github.com/PurnenduK90/markplus-render) | AST → HTML / Typst source / PDF renderer, theme and plugin API |
| `markplus_plugins` | Daily plugins: callout, tabs, columns, code, toc, inline styles, tooltip, mermaid, include |
| `markplus_themes` | HTML themes `paper`, `docs`; PDF themes `simple`, `report`; embedded fallback fonts |

## Installation

```bash
cargo install markplus
```

> The crate name is `markplus`, but the installed executable is `mpc` for brevity.

## CLI Usage

### `core` — Parse to AST JSON

Parses a Markdown file and emits the full MarkPlus AST as JSON to stdout.

```bash
# Compact JSON
mpc core document.md

# Pretty-printed JSON
mpc core --pretty document.md
```

### `render` — Render Markdown or AST JSON

Renders a Markdown file, or AST JSON (`.json`), to the format of the output
extension: `.html` (theme `paper` by default), `.typ` or `.pdf` (theme
`simple` by default).

```bash
mpc render document.md out.html                 # paper
mpc render document.md out.html --theme docs    # sidebar layout
mpc render document.json out.pdf --theme report # from AST JSON
mpc render document.md out.html --themes-dir ./my-themes --theme mine
```

### `compile` — One-stop parse + render

| Extension | Output |
|---|---|
| `.json` | MarkPlus AST JSON (`--pretty` to indent) |
| `.md` | Canonical MarkPlus Markdown |
| `.html` | HTML page |
| `.typ` | Typst source |
| `.pdf` | PDF |

```bash
mpc compile document.md out.json
mpc compile --pretty document.md out.json
mpc compile document.md out.md
mpc compile document.md out.html --theme docs
mpc compile document.md out.pdf --theme report
```

Parser and plugin warnings are printed to stderr. Exit code 1 means an
error; 2 means Typst could not compile the PDF.

> More commands (`convert`, `themes list`, `plugins list`, `--var`,
> `--strict`) are planned in TASK-CLI-02.

## Library Usage

```toml
[dependencies]
# With the `mpc` CLI and PDF output (default)
markplus = "2"

# Library only, with PDF output
markplus = { version = "2", default-features = false, features = ["pdf"] }
```

`markplus::Pipeline` parses with the default core plugins and renders with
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

The underlying crates are re-exported as `markplus::{core, render, plugins,
themes}` for anything the pipeline does not cover.
