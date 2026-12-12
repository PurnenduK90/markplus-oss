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

| Command | Does |
|---|---|
| `mpc core <file.md>` | Markdown → AST JSON |
| `mpc convert <file.md>` | Legacy Markdown → canonical MarkPlus Markdown |
| `mpc render <in.md\|in.json> <out>` | Render to `.html`, `.typ`, `.pdf` or `.md` |
| `mpc compile <in.md> <out>` | Parse and write `.json`, `.md`, `.html`, `.typ` or `.pdf` |
| `mpc themes list` | Themes with their targets and parents |
| `mpc plugins list` | Core plugins (in run order) and render plugins |

PDFs embed local images, read relative to the input file (Markdown or AST
JSON). A missing or remote image becomes a blank placeholder and prints
`warning [pdf.image_missing]`. Images in included files are rewritten
relative to the input file.

Includes and images may only come from the **project root**: by default the
input file's directory. For a layout like `book/main.md` including
`../shared/part.md`, pass `--root` (on `core`, `render` and `compile`):

```bash
mpc compile book/main.md book.pdf --root .
```

Paths are canonicalised, so `..` and symlinks cannot leave the root.

Warnings go to stderr. Exit codes: `0` success; `1` error (also a failed
`convert --check` or `core --strict`); `2` a usage error or a PDF that Typst
could not compile.

### `core` — Markdown to AST JSON

```bash
mpc core notes.md                        # compact JSON to stdout
mpc core notes.md --pretty -o notes.json
mpc core notes.md --validate             # check against the AST schema first
mpc core notes.md --strict               # fail on legacy syntax (see `convert`)
```

`--compat` (default) accepts legacy syntax silently. `--strict` parses in
canonical mode: any warning (wikilinks, GFM alerts, indented code, raw HTML)
fails the command and no JSON is written. Core plugins run, so `include`
directives are resolved relative to the file (within `--root DIR`, default
the file's directory).

### `convert` — Canonical Markdown

```bash
mpc convert notes.md                     # to stdout
mpc convert notes.md -o canonical.md
mpc convert notes.md --in-place          # rewrites only if something changes
mpc convert notes.md --check             # exit 1 if not canonical yet (CI)
mpc convert notes.md --wikilink-ext .html   # [[My Page]] -> my-page.html
```

`> [!NOTE]` becomes `:::callout {kind=note}`, `[[Page#Section|Label]]`
becomes `[Label](page.md#section)`, simple HTML becomes MarkPlus syntax; see
`markplus-core/docs/parsing-spec.md` §6. HTML with no canonical form is kept
and reported.

### `render` — Markdown or AST JSON to a page

```bash
mpc render notes.md notes.html                       # theme paper
mpc render notes.md notes.html --theme docs          # sidebar layout
mpc render notes.json notes.pdf --pdf-theme report   # from AST JSON
mpc render notes.md notes.typ                        # Typst source, theme simple
mpc render notes.md notes.html --var accent=#1565c0 --var show_toc=true
mpc render notes.md notes.html --themes-dir ./my-themes --theme mine
```

| Flag | Meaning |
|---|---|
| `--theme NAME` | HTML theme: `paper` (default), `docs`, `default`, or one from `--themes-dir` |
| `--pdf-theme NAME` | Typst/PDF theme: `simple` (default), `report`, `default`, … |
| `--themes-dir DIR` | Extra themes (`DIR/<name>/theme.toml`); same name replaces a built-in |
| `--var KEY=VALUE` | Theme variable, repeatable; numbers, `true`/`false` and `null` are typed |
| `--root DIR` | Project root for includes and PDF images (default: the input file's directory) |

Document front matter can also set variables in a `theme:` table; `--var`
wins over it.

### `compile` — One step to any format

```bash
mpc compile notes.md notes.json            # compact AST JSON
mpc compile notes.md notes.json --pretty
mpc compile notes.md notes.md              # canonical Markdown (after plugins)
mpc compile notes.md notes.html --theme docs
mpc compile notes.md notes.pdf --pdf-theme report
```

`compile` takes the same theme flags as `render`.

### `themes list` / `plugins list`

```bash
mpc themes list
mpc themes list --themes-dir ./my-themes
mpc plugins list
```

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
