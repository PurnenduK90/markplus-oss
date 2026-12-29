use std::path::PathBuf;

use clap::Args;
use markplus::Format;

use crate::{CmdResult, RenderFlags};

/// `mpc render`: render Markdown or AST JSON (`.json`) to the format of the
/// output extension: `.html` (`--theme`), `.typ` / `.pdf` (`--pdf-theme`),
/// or `.md` (canonical Markdown).
///
/// ```bash
/// mpc render notes.md notes.html --theme docs --var accent=#1565c0
/// mpc render notes.json notes.pdf --pdf-theme report
/// mpc render notes.md notes.html --themes-dir ./my-themes --theme mine
/// ```
#[derive(Args)]
pub struct RenderArgs {
    /// Input: Markdown, or AST JSON (`.json`)
    pub input: PathBuf,

    /// Output file (.html, .typ, .pdf or .md); `-` is not allowed
    pub output: PathBuf,

    #[command(flatten)]
    pub flags: RenderFlags,
}

pub fn run(args: &RenderArgs) -> CmdResult {
    let format = crate::output_format(
        &args.output,
        &[Format::Html, Format::Typst, Format::Pdf, Format::Markdown],
        "render writes .html, .typ, .pdf or .md; use `mpc core` or `mpc compile` for AST JSON",
    )?;
    let pipeline = args.flags.pipeline()?;
    let doc = pipeline.load(&args.input)?;
    crate::report_document("render", &args.input, &doc);
    let (bytes, warnings) = pipeline.render_with_warnings(&doc, format)?;
    crate::report_diagnostics("render", &args.input, None, &warnings);
    crate::write_output(&args.output, &bytes)
}
