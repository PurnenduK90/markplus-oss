//! # markplus
//!
//! **MarkPlus Community Facade Library**
//!
//! One dependency for the MarkPlus open-source ecosystem: [`Pipeline`] parses
//! Markdown (or loads AST JSON), runs the default plugins and renders with the
//! curated themes to AST JSON, canonical Markdown, HTML, Typst or PDF. The
//! underlying crates are re-exported for everything else.
//!
//! ```toml
//! [dependencies]
//! markplus = { version = "2", default-features = false, features = ["pdf"] }
//! ```
//!
//! ```no_run
//! use markplus::{Format, Pipeline, PipelineOptions};
//!
//! let pipeline = Pipeline::with_options(
//!     PipelineOptions::new()
//!         .with_html_theme("docs")
//!         .with_pdf_theme("report")
//!         .with_variable("accent", "#1565c0"),
//! )?;
//!
//! let doc = pipeline.parse_file("notes.md")?;
//! for d in &doc.diagnostics {
//!     eprintln!("{}: {}", d.code, d.message);
//! }
//! let html = pipeline.render_html(&doc)?;
//! let pdf = pipeline.render(&doc, Format::Pdf)?;
//!
//! // Or in one step, the format chosen by the output extension:
//! pipeline.compile_file("notes.md", "notes.pdf")?;
//! # Ok::<(), markplus::Error>(())
//! ```
//!
//! ## Modules
//!
//! | Module | Crate | Description |
//! |--------|-------|-------------|
//! | [`core`] | `markplus_core` | Markdown → AST (JSON), canonical Markdown |
//! | [`expand`] | this crate | The step in between: the [`ExpandPlugin`] interface, which changes the AST before it is rendered |
//! | [`render`] | `markplus_render` | AST → HTML / Typst / PDF, render plugin and theme API |
//! | [`plugins`] | this crate | Built-in plugins (callout, tabs, columns, align, video, code, toc, inline styles, tooltip, mermaid, wavedrom, include) |
//! | [`themes`] | `markplus_render::themes` | HTML themes `paper`, `docs`; PDF themes `simple`, `report`; fallback fonts |
//!
//! ## Features
//!
//! - `pdf` (default): in-process PDF compilation with the embedded fallback
//!   fonts, so the PDF themes need no host fonts.
//! - `cli` (default): the `mpc` binary.

pub use markplus_core as core;
pub use markplus_render as render;
pub use markplus_render::themes;

pub mod expand;
mod pipeline;
mod plugin;
pub mod plugins;

pub use expand::{ExpandContext, ExpandError, ExpandOptions, ExpandPlugin, ExpandRegistry};
pub use pipeline::{
    DEFAULT_HTML_THEME, DEFAULT_PDF_THEME, Document, Error, Format, Pipeline, PipelineOptions,
    Result,
};
pub use plugin::Plugin;
