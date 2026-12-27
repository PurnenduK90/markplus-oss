# Migrating existing Markdown

Markdown written for GitHub, Obsidian or most other tools already renders
with MarkPlus: CommonMark and GFM are the base. A few constructs from those
tools are "legacy" (Compat) syntax in MarkPlus. They still parse, but each
has a canonical MarkPlus form that every renderer, including PDF, supports.

`mpc convert` rewrites a file into canonical form. This page shows what it
changes and how to migrate a whole folder.

## What changes

| You wrote | MarkPlus writes |
|---|---|
| `> [!NOTE]`<br>`> Body` | `:::callout {kind=note}`<br>`Body`<br>`:::` |
| `[[Design Notes]]` | `[Design Notes](design-notes.md)` |
| `[[Design Notes#Mixer\|the mixer]]` | `[the mixer](design-notes.md#mixer)` |
| `![[diagram.png]]` | `![diagram.png](diagram.png)` |
| `<kbd>Ctrl+C</kbd>` | `:[Ctrl+C]{kbd}` |
| `<mark>important</mark>` | `:[important]{mark}` |
| `<span style="color:red">err</span>` | `:[err]{color value=red}` |
| `<b>`, `<i>`, `<s>`, `<sub>`, `<sup>` | `**…**`, `*…*`, `~~…~~`, `~…~`, `^…^` |
| `<u>text</u>` | `:[text]{u}` |
| `<a href="page.html">text</a>` | `[text](page.html)` |
| `<img src="a.png" alt="A" width="200">` | `![A](a.png){width=200}` |
| `line one<br>line two` | `line one\`<br>`line two`; in a table cell or heading `line one:[]{br}line two` |
| `<p align="center">…</p>`, `<div align="right">`, `<center>` | `:::align {to=center}`<br>`…`<br>`:::` |
| `<details><summary>More</summary>…</details>` | `:::callout {kind=note open=false title=More}`<br>`…`<br>`:::` |
| `<video src="demo.mp4">`, YouTube and Vimeo `<iframe>` | `:::video {src=demo.mp4}`<br>`:::` |
| `<hr>` | `---` |
| Indented code block | ```` ```text ```` fenced block |
| ```` ```mermaid ````, ```` ```wavedrom ```` | `:::mermaid`, `:::wavedrom` |

Everything else is rewritten in one consistent style: `-` bullets, `*`
emphasis, ATX `#` headings, sorted front-matter keys. Running `convert`
twice gives the same file.

HTML with no MarkPlus equivalent (`<table>`, `<script>`, other `<iframe>`s, a
tag with a `class` or other attributes) is **kept** and reported. If one tag
inside a `<div>` or `<details>` has no equivalent, the whole element is kept:

```text
mpc convert: warning [normalize.html_kept] at 120..158: …
```

MarkPlus does not support HTML in documents. Kept HTML shows up as plain text
in HTML output and is left out of PDFs, so replace it by hand: a `<table>` with
a Markdown table, for example, or a `<div class="…">` with a directive. For
anything else, write a [plugin](https://github.com/PurnenduK90/markplus-plugins/blob/main/docs/creating-a-plugin.md).

## Try it on one file

```bash
mpc convert notes.md                 # print the converted text
mpc convert notes.md -o notes.new.md # or write it elsewhere and diff
```

When it looks right:

```bash
mpc convert notes.md --in-place
```

`--in-place` leaves a file untouched if nothing changes, so file dates and
version-control diffs only show real edits.

## Wikilinks

`[[Page Name]]` becomes a link to `page-name.md`: the page name is lowercased
and spaces become `-`; a `#Section` becomes the heading anchor `#section`.
A page name that already has an extension keeps its name
(`[[spec.pdf]]` → `spec.pdf`).

If your pages will be published as HTML, link to `.html` instead:

```bash
mpc convert notes.md --wikilink-ext .html    # [[My Page]] -> my-page.html
mpc convert notes.md --wikilink-ext ""       # [[My Page]] -> my-page
```

Check that your files are actually named that way (`My Page.md` will not
match `my-page.md`); rename them, or fix the links afterwards.

## A whole folder

With Git, so every change can be reviewed and undone:

```bash
git switch -c markplus-migration
find notes -name '*.md' -exec mpc convert {} --in-place \;
git diff --stat
```

PowerShell:

```powershell
Get-ChildItem notes -Recurse -Filter *.md | ForEach-Object { mpc convert $_.FullName --in-place }
```

## Keep it canonical

Fail a CI job when a file needs converting:

```bash
find docs -name '*.md' -print0 | xargs -0 -n1 mpc convert --check
```

`--check` writes nothing and exits `1` if the file would change.
`mpc core --strict` is stricter: it rejects any legacy syntax, and also
fails on warnings such as an unclosed directive.

## Includes

`convert` does not run plugins, so `:::include` directives stay as they are.
To flatten a document and its includes into one canonical file, use
`compile` instead:

```bash
mpc compile book.md book.flat.md
```

## See also

- [Writing MarkPlus](writing.md): the canonical syntax.
- [Parsing specification §6](https://github.com/PurnenduK90/markplus-core/blob/main/docs/parsing-spec.md#6-compat--canonical-normalization-mpc-convert):
  the exact conversion rules and round-trip guarantee.
- [`mpc convert` reference](../cli.md#mpc-convert).
