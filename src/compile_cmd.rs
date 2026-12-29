use std::path::PathBuf;

use clap::Args;
use markplus::Format;

use crate::{CmdResult, RenderFlags};

/// `mpc compile`: parse Markdown and write the format of the output
/// extension: `.json` (AST), `.md` (canonical Markdown), `.html`, `.typ`
/// or `.pdf`.
///
/// ```bash
/// mpc compile notes.md notes.json --pretty
/// mpc compile notes.md notes.html --theme docs
/// mpc compile notes.md notes.pdf --pdf-theme report --var show_toc=true
/// ```
#[derive(Args)]
pub struct CompileArgs {
    /// Input Markdown file (AST JSON is also accepted)
    pub input: PathBuf,

    /// Output file (.json, .md, .html, .typ or .pdf)
    pub output: PathBuf,

    /// Pretty-print JSON output (compact otherwise)
    #[arg(short, long)]
    pub pretty: bool,

    #[command(flatten)]
    pub flags: RenderFlags,
}

pub fn run(args: &CompileArgs) -> CmdResult {
    let format = crate::output_format(&args.output, &Format::ALL, "")?;
    let pipeline = args.flags.pipeline()?;
    let doc = pipeline.load(&args.input)?;
    crate::report_document("compile", &args.input, &doc);
    let bytes = match format {
        Format::Json if !args.pretty => {
            let mut json = doc.to_json()?;
            json.push('\n');
            json.into_bytes()
        }
        _ => {
            let (bytes, warnings) = pipeline.render_with_warnings(&doc, format)?;
            crate::report_diagnostics("compile", &args.input, None, &warnings);
            bytes
        }
    };
    crate::write_output(&args.output, &bytes)
}
