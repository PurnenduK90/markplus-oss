# Writing MarkPlus

A tour of everything you can write in a MarkPlus document, with an example
for each. MarkPlus is CommonMark plus GitHub Flavored Markdown (tables, task
lists, strikethrough, autolinks), with a small set of extensions that share
one syntax:

| Shape | Used for | Example |
|---|---|---|
| `{ … }` after an element | Attributes: id, classes, options | `## Setup {#setup .wide}` |
| `:::name` … `:::/name` | Block containers (directives) | `:::warning` … `:::` |
| `:[text]{name}` | Inline widgets | `:[Ctrl+C]{kbd}` |

The exact grammar and the AST each construct produces are in the
[parsing specification](https://github.com/PurnenduK90/markplus-core/blob/main/docs/parsing-spec.md). This
page is the author's view.

## Contents

- [Front matter](#front-matter)
- [Standard Markdown](#standard-markdown)
- [Attributes](#attributes)
- [Callouts](#callouts)
- [Tabs](#tabs)
- [Columns](#columns)
- [Alignment](#alignment)
- [Video](#video)
- [Code blocks](#code-blocks)
- [Diagrams (Mermaid)](#diagrams-mermaid)
- [Table of contents](#table-of-contents)
- [Inline widgets](#inline-widgets)
- [Including other files](#including-other-files)
- [Escaping](#escaping)
- [Legacy syntax](#legacy-syntax)

---

## Front matter

An optional YAML block at the very top of the file:

```markdown
---
title: Quarterly report
subtitle: Q3 2026
author: Ada Lovelace
date: 2026-10-01
description: Revenue, costs and the plan for Q4.
tags: [finance, quarterly]
theme:
  accent: "#0b7a75"
  show_toc: true
---
```

- `title`, `subtitle`, `author`, `date`, `description` and `tags` are read
  by the page templates (title block, `<title>`, PDF cover page).
- `theme:` sets theme variables for this document; see the
  [themes guide](https://github.com/PurnenduK90/markplus-render/blob/main/docs/themes.md#variables) for the list.
  `mpc … --var key=value` overrides them.
- Any other keys are kept in the AST (`meta`) for your own tools.

MarkPlus reads a safe subset of YAML: scalars, lists, nested mappings,
`[a, b]` flow lists, quoted strings, comments. Tabs for indentation and
`{a: 1}` flow maps are errors.

## Standard Markdown

Everything from CommonMark and GFM works:

```markdown
# Heading 1
## Heading 2

Paragraph with *emphasis*, **strong**, ~~strikethrough~~, `code`,
a [link](https://example.com "title") and an ![image](figure.png).

- Bullet
  - Nested
1. Numbered
- [ ] Task
- [x] Done task

> A quotation.

| Left | Center | Right |
|:-----|:------:|------:|
| a    |   b    |     c |

Term
: Its definition.

A footnote reference.[^1]

[^1]: The footnote text.

Autolinks: https://example.com, www.example.com, <ada@example.com>.

---
```

MarkPlus adds three inline forms:

| Syntax | Result |
|---|---|
| `H~2~O` | Subscript: H₂O |
| `2^10^` | Superscript: 2¹⁰ |
| `$E = mc^2$` | Inline math (LaTeX) |

Display math goes between `$$`:

```markdown
$$
\int_0^1 x^2 \, dx = \frac{1}{3}
$$
```

Math is typeset in both HTML and PDF. HTML pages use MathML, which browsers
draw themselves, so they need no script and no network. Both read LaTeX the
same way: fractions, roots, sums, integrals, accents, fonts, colours and
environments such as `pmatrix`, `cases`, `aligned` and `array`:

```markdown
$$
f(x) = \begin{cases} 1 & \text{if } x < 0 \\ 0 & \text{otherwise} \end{cases}
$$
```

A formula that cannot be translated is shown as its source. That includes
`\newcommand` and other macros, `\boxed`, `\tag`, `%` comments, and very long
or deeply nested formulas.

## Attributes

Headings, fenced code blocks, directives, widgets, links and images accept
an attribute block `{ … }` at their end:

```markdown
## Installation {#install .important}

[Download](https://example.com/dl){.button target=_blank}

![Diagram](arch.png){width=600 .center}
```

Inside the braces:

| Token | Meaning |
|---|---|
| `#name` | The element's id (headings: the anchor, `#install`) |
| `.name` | A CSS class; repeatable |
| `flag` | A boolean option set to `true` |
| `key=value` | An option. `42` and `1.5` are numbers, `true`/`false` booleans, everything else a string |
| `key="a b"` | A quoted string, for spaces, `}` or `,` |
| `key=[a, b]` | A list of strings |

Tokens are separated by spaces or commas. Whitespace before `{` is optional.
Values that would lose information as numbers stay strings (`zip=02134`,
`ver=1.10`).

## Callouts

A highlighted box for notes, tips and warnings:

```markdown
:::callout {kind=warning title="Limits"}
Stay below **5 V**.
:::

:::tip
The short form: `:::note`, `:::tip`, `:::important`, `:::warning`, `:::caution`.
:::

:::note {open=false title="Details"}
A collapsible callout, closed until clicked.
:::
```

- `kind`: `note` (default), `tip`, `important`, `warning`, `caution`.
- `title`: defaults to the kind, capitalised.
- `open` (any value) makes the callout collapsible; `open=false` starts it
  closed. PDFs always show it expanded.

The body is ordinary MarkPlus: lists, code, even other directives.

### Closing and nesting

`:::/name` closes the block called `name`. A plain `:::` closes the most
recently opened block, which is enough when nothing is nested. With blocks
inside blocks, close the outer one by name:

```markdown
:::callout {title="Outer"}
Some text.

:::align {to=center}
Centred text.
:::/align

More text.
:::/callout
```

Every block needs its own closing line, inner blocks first. If one is missing,
MarkPlus does not guess: it warns, and shows the unclosed opening line as text.

## Tabs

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

- Each `:::tab` needs a `title`. `selected` picks the tab shown first.
- Close each `:::tab` before the next one, then the group with `:::/tabs`.
- In HTML the tabs are keyboard accessible and work without JavaScript
  (all panels are then shown one after another). In PDF each tab is a titled
  section.

## Columns

```markdown
:::columns {gap=2em}
:::col {width=30%}
Narrow left column.
:::
:::col
Wide right column.
:::
:::/columns
```

Without `:::col` children, `---` separates the columns:

```markdown
:::columns
First column.

---

Second column.
:::
```

`gap` is a CSS length; `width` a length, a percentage or `Nfr`. In HTML the
columns wrap on narrow screens.

## Alignment

```markdown
:::align {to=center}
![Logo](logo.png){width=200}

**Centred text**
:::
```

`to` is `left`, `center` or `right`.

## Video

```markdown
:::video {src="https://www.youtube.com/watch?v=aqz-KE-bpKQ" title="Big Buck Bunny"}
An optional caption.
:::

:::video {src=media/demo.mp4 width=400}
:::
```

`src` is a YouTube or Vimeo address, or a video file (`.mp4`, `.webm`, …).
Other addresses become a link, and so does every video in a PDF. YouTube
videos do not play in a page opened straight from disk (error 153); view it
through a web server.

## Code blocks

Fenced code with a language, plus options in braces:

````markdown
```rust {title="main.rs" linenos=10 highlight="2-3,5"}
fn main() {
    let a = 1;
    let b = 2;
    // ...
    println!("{}", a + b);
}
```
````

| Option | Effect |
|---|---|
| `title="…"` | A caption above the block |
| `linenos` | Line numbers; `linenos=10` (or `start=10`) starts at 10 |
| `highlight="2-3,5"` | Emphasise lines, counted from 1 in the block. Also `highlight=4` or `highlight=[2, 5]` |

`mpc plugins list` shows the languages with a code renderer. HTML output
carries the `language-x` classes that Prism and highlight.js read, so you can
add syntax colouring with either one; PDFs are coloured by Typst.

## Diagrams (Mermaid)

Code fences are for code. Diagrams are directives, and their content is kept
exactly as written.

````markdown
:::mermaid
graph LR
  Write --> Parse --> Render
:::
````

`mpc` renders the diagram to SVG and embeds it, in HTML and in PDF. If it
cannot (a syntax error in the diagram), it prints a `mermaid.render_failed`
warning and shows the source instead.

## Timing diagrams (WaveDrom)

````markdown
:::wavedrom
{ signal: [
  { name: "clk", wave: "p....." },
  { name: "req", wave: "01..0." },
  { name: "bus", wave: "x.==.x", data: ["addr", "data"] }
]}
:::
````

Digital timing diagrams in [WaveJSON](https://wavedrom.com/tutorial.html),
drawn in HTML and in PDF. WaveDrom's register (`reg`) and logic (`assign`)
diagrams are not supported. If a diagram cannot be drawn, `mpc` prints a
`wavedrom.render_failed` warning and shows the source instead.

## Table of contents

```markdown
:::toc {title="On this page" depth=2}
:::
```

Places a table of contents built from the document's headings, down to
`depth` (default 3). Links use the same anchors as the headings, including
your own `{#id}`s.

Themes can also add a table of contents by themselves: `show_toc: true` in
the front matter for `paper`, `simple` and `report`; the `docs` theme always
has its sidebar.

## Inline widgets

`:[text]{name options}` styles a piece of text. The text inside `[…]` is
normal Markdown.

| Widget | Example | Renders as |
|---|---|---|
| `kbd` | `:[Ctrl+C]{kbd}` | A keyboard key |
| `mark` | `:[key point]{mark}` | Highlighted text |
| `badge` | `:[beta]{badge kind=warning}`, `:[v2]{badge color="#0a0"}` | A small label |
| `color` | `:[error]{color value=red}`, `:[x]{color value=white bg="#c00"}` | Coloured text and background |
| `spoiler` | `:[the butler]{spoiler}` | Hidden until hover or focus (blacked out in PDF) |
| `tooltip` | `:[LO]{tooltip text="local oscillator"}` | A hover tooltip (a footnote in PDF) |
| `style` | `:[x]{style color=red}`, `:[x]{style css="font-weight: bold"}` | Selected CSS properties |
| `sup`, `sub`, `del` | `:[2]{sup}` | Same as `^2^`, `~2~`, `~~2~~` |
| `u` | `:[text]{u}` | Underlined text |
| `br` | `one:[]{br}two` | A line break, for table cells and headings (elsewhere, end the line with `\`) |

Colours and CSS go through an allowlist: colours, lengths and a fixed set of
properties (`color`, `background-color`, `font-*`, `text-decoration`, …).
Anything else, such as `url(…)`, is dropped, so a document cannot inject
styles.

Widgets accept ids and classes like any other element:
`:[Ctrl+C]{kbd #copy .shortcut}`.

## Including other files

```markdown
:::include {src="chapters/intro.md"}
:::

:::include {src="data/results.csv" rows="1-20"}
:::

:::include {src="src/main.rs" lines="10-30" title="main.rs" linenos}
:::
```

| File | Becomes |
|---|---|
| `.md` | Its content, spliced in. Its headings shift to sit under the heading before the directive; its front matter is dropped |
| `.csv`, `.tsv` | A table. Options: `header=false`, `delimiter=";"`, `rows="a-b"`, `cols="a-b"` |
| `.json` | An array of objects → a table; an object → a definition list |
| `.yaml`, `.yml` | A mapping → a definition list |
| `.mmd`, `.mermaid` | A Mermaid diagram |
| Anything else | A code block, language from the extension. `lines="a-b"`, `lang=…` |

- Paths are relative to the file containing the directive.
- Includes can nest; a cycle is reported (`a.md -> b.md -> a.md`).
- `shift=N` sets the heading shift; `align=false` turns it off.
  `as=csv|json|code|…` forces a file type.
- For safety, files may only come from the project root (by default the
  main document's folder). Use `mpc … --root DIR` to widen it; see the
  [CLI reference](../cli.md#includes-images-and-the-project-root).

A failed include prints a warning (`include.missing_file`,
`include.outside_root`, …) and is left out of the output.

## Escaping

A backslash makes any punctuation literal: `\*not emphasis\*`,
`\:[not a widget]{kbd}`, `\$5`. A line with `:::` inside a code block is
always literal.

A directive that is never closed is not a directive: its opening line stays
as text and `mpc` warns `directive.unclosed`.

## Legacy syntax

MarkPlus also reads these, for compatibility with other tools, but each has
a canonical replacement:

| Legacy | Canonical |
|---|---|
| `> [!NOTE]` alert | `:::note` |
| `[[Page#Section\|Label]]` wikilink | `[Label](page.md#section)` |
| `<kbd>`, `<mark>`, `<b>`, `<sub>`, … | `:[…]{kbd}`, `:[…]{mark}`, `**…**`, `~…~`, … |
| `<details>`, `<p align="center">`, `<img>`, `<video>`, … | `:::callout {open=false}`, `:::align`, `![…](…)`, `:::video`, … |
| Indented code block | A fenced block |
| ```` ```mermaid ```` diagram | `:::mermaid` |
| Other raw HTML | Not supported: shown as text. See [Migrating](migrating.md) |

`mpc convert` rewrites them for you, and `mpc core --strict` rejects them.
See [Migrating existing Markdown](migrating.md).
