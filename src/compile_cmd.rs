use clap::Args;
use markplus::Format;

/// Arguments for the `compile` subcommand.
///
/// Parses a Markdown file and writes `output` in the format of its
/// extension: `.json` (AST), `.md` (canonical Markdown), `.html`, `.typ`
/// or `.pdf`.
///
/// ```bash
/// mpc compile document.md out.json
/// mpc compile --pretty document.md out.json
/// mpc compile document.md out.html --theme docs
/// mpc compile document.md out.pdf --theme report
/// ```
#[derive(Args)]
pub struct CompileArgs {
    /// Input Markdown file
    pub file: String,

    /// Output file (.json, .md, .html, .typ or .pdf)
    pub output: String,

    /// Pretty-print JSON output (AST target only; other JSON output is compact)
    #[arg(short, long)]
    pub pretty: bool,

    #[command(flatten)]
    pub theme: crate::ThemeArgs,
}

pub fn run(args: &CompileArgs) -> markplus::Result<()> {
    let format = Format::from_path(args.output.as_ref())?;
    let pipeline = args.theme.pipeline(format)?;
    let doc = pipeline.parse_file(&args.file)?;
    crate::report_diagnostics("compile", &doc);
    let bytes = match format {
        Format::Json if !args.pretty => doc.to_json()?.into_bytes(),
        _ => pipeline.render(&doc, format)?,
    };
    std::fs::write(&args.output, bytes).map_err(|source| markplus::Error::Io {
        path: args.output.clone().into(),
        source,
    })
}
