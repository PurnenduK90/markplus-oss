# Getting started

MarkPlus is Markdown with a few well-defined extensions (callouts, tabs,
columns, inline widgets, attributes, includes) and one toolchain that turns a
document into a JSON syntax tree, a standalone HTML page, Typst source or a
PDF. This page takes you from nothing to a themed HTML page and a PDF in
about five minutes.

## 1. Install `mpc`

You need a Rust toolchain ([rustup.rs](https://rustup.rs)). Then:

```bash
cargo install markplus
mpc --version
```

The crate is called `markplus`; the command it installs is `mpc`. PDF output
is included and needs nothing else on your machine: Typst runs inside `mpc`
and fonts are embedded.

## 2. Write a document

Save this as `hello.md`:

````markdown
---
title: Hello, MarkPlus
author: Ada
theme:
  show_toc: true
---

# Why MarkPlus

Plain **Markdown** works as you expect. MarkPlus adds a few things on top.

:::tip
A callout. Also `:::note`, `:::warning`, `:::important`, `:::caution`.
:::

Press :[Ctrl+S]{kbd} to save, and mark the :[key point]{mark}.

## Code

```rust {title="main.rs" linenos highlight=2}
fn main() {
    println!("Hello, MarkPlus!");
}
```

## Install

:::tabs
:::tab {title=Cargo}
`cargo install markplus`
:::
:::tab {title=From source}
`cargo install --path .`
:::
:::/tabs
````

## 3. Render it

```bash
mpc render hello.md hello.html                # HTML, theme "paper"
mpc render hello.md hello.html --theme docs   # HTML with a sidebar
mpc render hello.md hello.pdf                 # PDF, theme "simple"
mpc render hello.md hello.pdf --pdf-theme report
```

Open `hello.html` in a browser: the page is self-contained (CSS and the
small tabs script are inline). The front matter's `title` and `author` fill
the page header, and `theme: show_toc: true` turns on the table of contents.

## 4. Look under the hood

Every document is parsed into a JSON syntax tree (the "AST") first. Renderers
and plugins only ever see that tree:

```bash
mpc core hello.md --pretty | head -30
```

You can save the tree and render it later, or produce it in one program and
render it in another:

```bash
mpc core hello.md -o hello.json
mpc render hello.json hello.pdf
```

## 5. Bring existing Markdown

Notes written for GitHub or Obsidian (`> [!NOTE]` alerts, `[[wikilinks]]`)
already render. HTML does not: MarkPlus shows it as text. `convert` rewrites
all three in MarkPlus syntax, and warns about HTML it cannot translate:

```bash
mpc convert notes.md --in-place
```

See [Migrating existing Markdown](migrating.md).

## Where next

| To… | Read |
|---|---|
| Learn every piece of syntax, with examples | [Writing MarkPlus](writing.md) |
| Convert GitHub / Obsidian notes | [Migrating existing Markdown](migrating.md) |
| See every command and flag | [`mpc` CLI reference](../cli.md) |
| Change colours, fonts, layout | [Themes](https://github.com/PurnenduK90/markplus-render/blob/main/docs/themes.md) |
| Use MarkPlus from Rust | [Library usage](../../README.md#library-usage) |
| Understand how the pieces fit | [Architecture](architecture.md) |
