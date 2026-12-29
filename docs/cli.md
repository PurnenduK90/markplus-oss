# `mpc` CLI reference

`mpc` is the MarkPlus Community command-line tool. It parses Markdown into
the MarkPlus AST, rewrites legacy Markdown as canonical MarkPlus Markdown,
and renders documents to HTML, Typst source or PDF. It is a thin layer over
[`markplus::Pipeline`](../src/pipeline.rs): anything `mpc` does, the library
can do too (see the [README](../README.md#library-usage)).

```text
mpc <COMMAND> [OPTIONS] <ARGS>
```

| Command | Input | Output |
|---|---|---|
| [`core`](#mpc-core) | Markdown | AST JSON (stdout or file) |
| [`convert`](#mpc-convert) | Markdown | Canonical Markdown (stdout, file or in place) |
| [`render`](#mpc-render) | Markdown or AST JSON | `.html`, `.typ`, `.pdf`, `.md` |
| [`compile`](#mpc-compile) | Markdown or AST JSON | `.json`, `.md`, `.html`, `.typ`, `.pdf` |
| [`themes list`](#mpc-themes-list) | — | Table of themes |
| [`plugins list`](#mpc-plugins-list) | — | The plugins and what they render |

`mpc --help`, `mpc <command> --help` and `mpc --version` print help and the
version.

## Contents

- [Installation](#installation)
- [Commands](#commands)
- [Output formats](#output-formats)
- [Themes and theme variables](#themes-and-theme-variables)
- [Includes, images and the project root](#includes-images-and-the-project-root)
- [Diagnostics and exit codes](#diagnostics-and-exit-codes)
- [Recipes](#recipes)

---

## Installation

```bash
cargo install markplus
```

The crate is `markplus`; the installed binary is `mpc`. The default features
are `cli` (the binary) and `pdf` (PDF output, compiled in-process by Typst,
with embedded fallback fonts). Without PDF support:

```bash
cargo install markplus --no-default-features --features cli
```

A build without `pdf` still writes `.typ`; asking it for `.pdf` fails with
`unsupported format`.

From a checkout of this repository:

```bash
cargo run --release -- render notes.md notes.html
```

---

## Commands

### `mpc core`

Parse a Markdown file, run the expand plugins (`include`, `callout`, `mermaid`,
`wavedrom`, `toc`) and print the resulting AST as JSON.

```text
mpc core [OPTIONS] <FILE>
```

| Option | Meaning |
|---|---|
| `<FILE>` | Input Markdown file |
| `--compat` | Accept legacy syntax silently. This is the default; it conflicts with `--strict` |
| `--strict` | Parse in canonical mode: any warning fails the command and no JSON is written |
| `-p`, `--pretty` | Pretty-print the JSON (compact by default) |
| `--validate` | Check the JSON against the MarkPlus AST schema before writing it |
| `-o`, `--output FILE` | Write to `FILE` instead of stdout (`-` also means stdout) |
| `--root DIR` | Project root for `include` (default: the file's directory); see [below](#includes-images-and-the-project-root) |

```bash
mpc core notes.md                          # compact JSON to stdout
mpc core notes.md --pretty -o notes.json
mpc core notes.md --validate               # fail if the AST breaks the schema
mpc core notes.md --strict                 # fail on legacy syntax
```

Legacy ("Compat") syntax is wikilinks, GFM alerts (`> [!NOTE]`), indented
code blocks and raw HTML. In `--strict` mode each one prints a warning and the
command exits `1`:

```text
mpc core: warning [canonical.alert] at notes.md:3:1: GFM alert `> [!KIND]` is Compat syntax; see docs/parsing-spec.md §6 for the canonical form
mpc core: 1 warning(s) in strict mode
```

Run [`mpc convert`](#mpc-convert) to fix them. The AST format is described
in [`markplus-core/docs/ast-reference.md`](https://github.com/PurnenduK90/markplus-core/blob/main/docs/ast-reference.md).

### `mpc convert`

Rewrite Markdown, legacy syntax included, as canonical MarkPlus Markdown.
Plugins do **not** run, so `include` directives stay as written.

```text
mpc convert [OPTIONS] <FILE>
```

| Option | Meaning |
|---|---|
| `<FILE>` | Input Markdown file |
| `-o`, `--output FILE` | Write to `FILE` instead of stdout |
| `--in-place` | Overwrite the input file. Nothing is written if the file is already canonical |
| `--check` | Write nothing; exit `1` if the file is not canonical yet |
| `--wikilink-ext EXT` | Extension given to `[[wikilink]]` targets that have none. Default `.md`; `""` for none |

`--output`, `--in-place` and `--check` are mutually exclusive.

```bash
mpc convert notes.md                       # to stdout
mpc convert notes.md -o canonical.md
mpc convert notes.md --in-place
mpc convert notes.md --check               # for CI
mpc convert notes.md --wikilink-ext .html  # [[My Page]] -> [My Page](my-page.html)
```

What gets rewritten (full rules in
[`markplus-core/docs/parsing-spec.md`](https://github.com/PurnenduK90/markplus-core/blob/main/docs/parsing-spec.md) §6):

| Legacy | Canonical |
|---|---|
| `> [!NOTE]` … | `:::callout {kind=note}` … `:::` |
| `[[Page#Section\|Label]]` | `[Label](page.md#section)` |
| `[[My Page]]` | `[My Page](my-page.md)` |
| ```` ```mermaid ````, ```` ```wavedrom ```` | `:::mermaid`, `:::wavedrom` |
| Simple HTML (`<b>`, `<kbd>`, …) | The matching MarkPlus syntax |

HTML with no canonical form is kept and reported as a warning. Front matter
is kept; its keys may be reordered.

### `mpc render`

Render a document to the format named by the output file's extension.

```text
mpc render [OPTIONS] <INPUT> <OUTPUT>
```

| Option | Meaning |
|---|---|
| `<INPUT>` | Markdown, or AST JSON if the name ends in `.json` |
| `<OUTPUT>` | `.html`/`.htm`, `.typ`, `.pdf` or `.md`/`.markdown`. Writing to stdout (`-`) is not supported |
| `--theme NAME` | HTML theme. Default `paper` |
| `--pdf-theme NAME` | Typst/PDF theme. Default `simple` |
| `--themes-dir DIR` | Load extra themes from `DIR` |
| `--var KEY=VALUE` | Set a theme variable; repeatable |
| `--root DIR` | Project root for includes and PDF images |

The theme options are described under
[Themes and theme variables](#themes-and-theme-variables).

```bash
mpc render notes.md notes.html                        # theme paper
mpc render notes.md notes.html --theme docs           # sidebar layout
mpc render notes.md notes.pdf --pdf-theme report      # cover page, contents
mpc render notes.json notes.pdf                       # from saved AST JSON
mpc render notes.md notes.typ                         # Typst source to edit by hand
mpc render notes.md notes.html --var accent=#1565c0 --var show_toc=true
```

`render` does not write AST JSON (`.json`): use `core` or `compile` for that.

### `mpc compile`

Like `render`, but writes **every** format, `.json` included. Use it when the
output format is chosen by a script or a build rule.

```text
mpc compile [OPTIONS] <INPUT> <OUTPUT>
```

| Option | Meaning |
|---|---|
| `<INPUT>` | Markdown (AST JSON is also accepted) |
| `<OUTPUT>` | `.json`, `.md`, `.html`, `.typ` or `.pdf` |
| `-p`, `--pretty` | Pretty-print `.json` output (compact otherwise) |
| `--theme`, `--pdf-theme`, `--themes-dir`, `--var`, `--root` | As for [`render`](#mpc-render) |

```bash
mpc compile notes.md notes.json            # compact AST JSON
mpc compile notes.md notes.json --pretty
mpc compile notes.md notes.md              # canonical Markdown, after plugins
mpc compile notes.md notes.html --theme docs
mpc compile notes.md notes.pdf --pdf-theme report
```

`compile notes.md out.md` differs from `convert`: plugins run first, so
`include` directives are replaced by the included content.

### `mpc themes list`

List every theme with the targets it supports, the theme it extends and its
description.

```text
mpc themes list [--themes-dir DIR]
```

```text
$ mpc themes list
  NAME     TARGETS     EXTENDS  DESCRIPTION
  default  html,typst  -        Built-in MarkPlus article theme for HTML and Typst/PDF.
  docs     html        paper    Documentation layout: sticky sidebar TOC with section highlight and collapsible entries, sans-serif text.
  paper    html        -        Clean single-column article: serif body, generous measure, optional table of contents.
  report   typst       simple   Formal PDF report: cover page, contents, running headers/footers with page numbers, numbered headings.
  simple   typst       -        Clean single-column PDF: Libertinus Serif, title block, page numbers, optional contents.
```

With `--themes-dir`, your own themes appear too, so this is a quick way to
check that a new theme loads.

### `mpc plugins list`

List the plugins and their parts: *expand* changes the document after parsing,
*render* writes the plugin's blocks as HTML and Typst. Then list what they
render, grouped by node kind and the targets they support.

```text
$ mpc plugins list
Plugins (expand parts run after parsing, in this order):
  include       expand
  callout       expand + render
  tabs          render
  columns       render
  align         render
  video         render
  code          render
  inline-style  render
  tooltip       render
  mermaid       expand + render
  wavedrom      expand + render
  toc           expand + render

Rendered by them:
  directive [html,typst] (8):
    align, callout, col, columns, tab, tabs, toc, video
  fenced [html,typst] (78):
    (no language), asm, bash, c, c++, ...
  widget [html,typst] (12):
    badge, br, color, del, kbd, mark, spoiler, style, sub, sup, tooltip, u
```

`fenced` entries are the code-block languages that get highlighting.
`(no language)` handles a fence with no language. To write your own plugin,
see [creating-a-plugin.md](creating-a-plugin.md).

---

## Output formats

The output extension selects the format (case-insensitive):

| Extension | Format | Theme option | `render` | `compile` |
|---|---|---|---|---|
| `.json` | AST JSON | — | no | yes |
| `.md`, `.markdown` | Canonical MarkPlus Markdown | — | yes | yes |
| `.html`, `.htm` | Standalone HTML page | `--theme` | yes | yes |
| `.typ` | Typst source | `--pdf-theme` | yes | yes |
| `.pdf` | PDF (needs the `pdf` feature) | `--pdf-theme` | yes | yes |

Any other extension fails:

```text
mpc compile: unsupported format: 'notes.txt' (use .json, .md, .html, .typ or .pdf)
```

An input whose name ends in `.json` is read as AST JSON; anything else is
parsed as Markdown. Relative paths in AST JSON, such as PDF images, are
resolved from the JSON file's directory.

---

## Themes and theme variables

**Built-in themes**

| Theme | Target | Extends | Use |
|---|---|---|---|
| `paper` | HTML | — | Default HTML theme; single-column article |
| `docs` | HTML | `paper` | Documentation with a sticky sidebar table of contents |
| `simple` | Typst/PDF | — | Default PDF theme; single column, page numbers |
| `report` | Typst/PDF | `simple` | Formal report: cover page, contents, running headers |
| `default` | HTML + Typst | — | Minimal base theme |

`--theme` applies only to HTML output, and `--pdf-theme` only to `.typ` and
`.pdf`. You can pass both: the one that does not match the output is
ignored.

**Your own themes.** Pass `--themes-dir DIR`, where each theme lives in
`DIR/<name>/theme.toml`. A theme with the same name as a built-in one
replaces it. A theme can `extends` a built-in theme and override only some of
its templates. The [`markplus-themes`](https://github.com/PurnenduK90/markplus-themes)
repository has examples to copy and a sample document. See
[`markplus-themes/docs/creating-a-theme.md`](https://github.com/PurnenduK90/markplus-themes/blob/main/docs/creating-a-theme.md)
and the template variables in
[`markplus-render/docs/template-context.md`](https://github.com/PurnenduK90/markplus-render/blob/main/docs/template-context.md).

**Variables.** Themes read variables such as `accent` or `show_toc`. Set them
in two places; when both set a key, the command line wins:

1. A `theme:` table in the document's front matter:

   ```yaml
   ---
   title: Release notes
   theme:
     show_toc: true
     accent: "#1565c0"
   ---
   ```

2. `--var KEY=VALUE`, which can be repeated:

   ```bash
   mpc render notes.md notes.html --var show_toc=true --var accent=#1565c0
   ```

`VALUE` is typed as JSON when it is a number, `true`, `false` or `null`, and
is kept as a string otherwise. `#1565c0`, `x=y` and `[1]` all stay strings.
`KEY` must not be empty. A theme's variables and their defaults are in the `[variables]` table of
its `theme.toml`; strings and numbers also reach HTML themes' CSS as `--mp-<name>`.

---

## Includes, images and the project root

The `include` expand plugin and PDF image embedding read files from disk. To
keep a document from reading arbitrary files, they may only read under the
**project root**, which by default is the input file's directory.

If a document includes files from a sibling directory, raise the root with
`--root` (available on `core`, `render` and `compile`):

```text
project/
  book/main.md        <- includes ../shared/part.md
  shared/part.md
```

```bash
mpc compile book/main.md book.pdf --root .
```

Paths are canonicalised before the check, so neither `..` nor a symlink can
escape the root.

**Images in PDFs.** Local images are embedded, resolved relative to the input
file (Markdown or AST JSON). Images inside included files are rewritten
relative to the including file, so they still resolve. A missing image, or a
remote one (`http://…`), becomes a blank placeholder and prints a warning:

```text
mpc render: warning [pdf.image_missing]: missing image replaced with placeholder: missing.png
```

HTML output leaves image URLs as written; the browser loads them.

---

## Diagnostics and exit codes

Output goes to the output file or stdout; all messages go to **stderr**, each
prefixed with the command name.

- **Warnings** do not stop the command (except under `core --strict`):

  ```text
  mpc <command>: warning [<code>] at <file>:<line>:<column>: <message>
  mpc <command>: warning [<code>]: <message>
  ```

  The position is there when it is known; the column counts characters. For a
  problem inside an included Markdown file, the message starts with that file's
  position, relative to the project root:

  ```text
  mpc render: warning [include.missing_file]: chapters/intro.md:12:1: cannot include `gone.md`: …
  ```

  A few warnings about included content, such as a Mermaid diagram that cannot
  be drawn, have no position. Codes include `canonical.alert`,
  `canonical.wikilink` and `pdf.image_missing`.

- **Errors** stop the command and nothing is written:

  ```text
  mpc render: cannot write .json here (render writes .html, .typ, .pdf or .md; use `mpc core` or `mpc compile` for AST JSON)
  mpc convert: notes.md is not canonical (run `mpc convert --in-place`)
  mpc render: parse error: invalid frontmatter: line 3: unexpected indentation
  ```

| Exit code | Meaning |
|---|---|
| `0` | Success, possibly with warnings |
| `1` | Error: unreadable input, unwritable output, parse error, unknown theme, unsupported format, invalid AST JSON. Also `convert --check` on a non-canonical file and `core --strict` with any warning |
| `2` | Usage error (bad or missing arguments, reported by the argument parser), or Typst could not compile the PDF |

---

## Recipes

**Fail CI on non-canonical Markdown**

```bash
for f in $(git ls-files '*.md'); do mpc convert "$f" --check || exit 1; done
```

**Migrate a folder of Obsidian / GitHub notes**

```bash
for f in notes/*.md; do mpc convert "$f" --in-place; done
```

**Parse once, render many times**

```bash
mpc core book.md -o book.json
mpc render book.json book.html --theme docs
mpc render book.json book.pdf  --pdf-theme report
```

Rendering from `.json` skips parsing and the expand plugins.

**Inspect the AST with `jq`**

```bash
mpc core notes.md | jq '.ast[] | select(.t == "heading")'
```

**Try a theme you are writing**

```bash
mpc themes list --themes-dir ./my-themes
mpc render notes.md out.html --themes-dir ./my-themes --theme mine --var accent=#c62828
```

**Debug PDF layout:** write the Typst source and inspect it, or compile it
with the `typst` CLI:

```bash
mpc render notes.md notes.typ --pdf-theme report
```
