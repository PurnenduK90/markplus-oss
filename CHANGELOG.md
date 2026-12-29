# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.1.0] - 2026-12-29

The steps are now separate: `markplus_core` parses, `markplus` expands, `markplus_render` renders. This breaks Rust code with its own core plugins or that uses the built-in ones by name. The documents that `mpc` writes are unchanged.

### Added
- **`markplus::expand`**, the interface for plugins that change the document between parsing and rendering. It was part of `markplus_core` before.
- **`Plugin`** holds the expand and render parts of one plugin under one name: `Plugin::new("toc").expand(…).render(…)`. `PipelineOptions::with_plugin` adds it, `Pipeline::plugins` lists the plugins in use, and `plugins::default_plugins` returns the built-in ones. Each built-in plugin has its own function, such as `plugins::toc::plugin()`.
- `include` stops after 10,000 files or 64 MiB in one document, with one warning. Before, a few small files that include each other many times could fill the memory. `IncludePlugin::max_includes` and `max_total_size` change the limits.
- `Document::source` and `Document::line_index`, to find the line and column of a warning.

### Changed
- "Core plugins" are now called expand plugins:

  | 2.0 | 2.1 |
  |---|---|
  | `markplus_core::CorePlugin` | `markplus::ExpandPlugin` |
  | `CorePluginContext`, `CorePluginRegistry` | `ExpandContext`, `ExpandRegistry` |
  | `CompileOptions`, `PluginError` | `ExpandOptions`, `ExpandError` |
  | `apply_core_plugins(&mut asset, &registry, &options)` | `registry.expand(&mut asset, &options)` |
  | `CorePluginRegistry::register_boxed(Box)` | `ExpandRegistry::register_shared(Arc)` |
  | `PipelineOptions::with_core_plugin(X)` | `with_plugin(Plugin::new("name").expand(X))` |
  | `PipelineOptions::with_render_plugin(Arc::new(X))` | `with_plugin(Plugin::new("name").render(X))` |
  | `CustomPlugins` | `Vec<Plugin>` |
  | `Pipeline::core_plugins` | `expand_plugins` |
  | `plugins::default_core_plugins`, `register_default_core_plugins` | `default_expand_plugins`, `register_default_expand_plugins` |
  | `CalloutCorePlugin`, `MermaidCorePlugin`, `TocCorePlugin`, `WavedromCorePlugin` | `CalloutExpandPlugin`, `MermaidExpandPlugin`, `TocExpandPlugin`, `WavedromExpandPlugin` |

- A plugin with the name of a built-in one now replaces all of its parts. To replace only one part, give the plugin another name.
- `mpc plugins list` shows one list of plugins, with their parts.
- Warnings of `mpc` say where the problem is, as `notes.md:12:1`, instead of a byte range. For a problem in an included Markdown file, the message names that file and the line in it.
- A failing plugin is the new error `Error::Expand`, no longer `Error::Parse`.
- Needs `markplus_core` 2.1.

## [2.0.0] - 2026-12-27

The first release with HTML and PDF output. The last version on crates.io, 0.1.0, could only print the AST.

### Added
- **`mpc` commands** ([reference](docs/cli.md)):
  - `mpc render` and `mpc compile` write HTML, Typst, PDF, AST JSON or canonical Markdown, chosen by the output file's extension. Options: `--theme`, `--pdf-theme`, `--themes-dir`, `--var KEY=VALUE` and `--root`.
  - `mpc convert` rewrites existing Markdown in MarkPlus syntax: alerts, wikilinks, diagram fences and the common HTML tags. `--check` only reports, `--in-place` changes the file.
  - `mpc core` has `--compat`, `--strict`, `--validate`, `--root` and `-o`.
  - `mpc themes list` and `mpc plugins list`.
  - Exit codes: `0`, `1` (error or failed check) and `2` (wrong usage or a Typst error).
- **Built-in plugins** ([guide](docs/plugins.md)), for HTML and PDF, always included: callout, tabs, columns, align, video, code, toc, inline styles, tooltip, mermaid, wavedrom and include. Video is a link in PDF.
- **Diagrams**: `:::mermaid` and `:::wavedrom` are drawn as SVG, without a browser or scripts.
- **Math** is typeset in HTML (as MathML, without scripts) and in PDF, from the same LaTeX, including matrices, `cases` and `aligned`.
- **Themes**: `paper` and `docs` for HTML, `simple` and `report` for PDF, and your own from a folder.
- **PDF** output needs no installed fonts. Images are read from the document's folder, or anywhere under `--root`; a missing image gives a warning.
- **Library**: `Pipeline` and `PipelineOptions` do what `mpc` does, with `Document`, `Format` and one `Error` type. `with_core_plugin` and `with_render_plugin` add your own plugins; one with a built-in plugin's name replaces it. See `examples/custom_plugin.rs`.
- The library builds for `wasm32-unknown-unknown` with `default-features = false`. There, `include` is left out and diagrams are shown as source.

### Changed
- The executable is `mpc`; in 0.1.0 it was `markplus-oss`.
- Depends on `markplus_core` 2.0, with AST schema v2.0, and on `markplus_render` 0.2.
- HTML written in a document is shown as text, not passed through. `mpc convert` rewrites the common tags.
- The licence is Apache-2.0; 0.1.0 was "MIT OR Apache-2.0".
- Edition 2024. Minimum supported Rust version declared: 1.89.

### Removed
- Only for users of the repository, as these were never on crates.io: the `markplus_include` crate and `markplus::include` (now the `include` plugin), and `--template` / `--templates-dir` with `.tera` templates (now themes).

## [0.1.1] - 2026-07-16

Not published on crates.io.

### Added
- Upgraded the underlying `markplus_core` dependency to v1.1.0 (now v1.2.0 compatibility layer), unlocking native `yaml` data parsing, new `:::` directives, and AST JSON schema `v1.2` support.
- Fully supports all new features across the `core`, `render`, and `compile` command toolchain.

### Changed
- **CLI Rename**: The main executable generated by the `markplus` crate has been renamed from `markplus-oss` to `mpc` for brevity.
