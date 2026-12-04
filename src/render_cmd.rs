use clap::Args;

/// Arguments for the `render` subcommand.
///
/// Renders a Markdown file (or AST JSON) to `output`; the format comes from
/// its extension: `.html` (theme `paper` by default), `.typ` / `.pdf` (theme
/// `simple` by default).
///
/// ```bash
/// mpc render document.md out.html --theme docs
/// mpc render document.json out.pdf --theme report
/// mpc render document.md out.html --themes-dir ./my-themes --theme mine
/// ```
#[derive(Args)]
pub struct RenderArgs {
    /// Input Markdown file or AST JSON (`.json`)
    pub file: String,

    /// Output file (.html, .typ or .pdf)
    pub output: String,

    #[command(flatten)]
    pub theme: crate::ThemeArgs,
}

pub fn run(args: &RenderArgs) -> markplus::Result<()> {
    let format = markplus::Format::from_path(args.output.as_ref())?;
    if !matches!(
        format,
        markplus::Format::Html | markplus::Format::Typst | markplus::Format::Pdf
    ) {
        return Err(markplus::Error::UnsupportedFormat(format!(
            "'{}' (render writes .html, .typ or .pdf; use `mpc compile` for .json/.md)",
            args.output
        )));
    }
    let doc = args
        .theme
        .pipeline(format)?
        .compile_file(&args.file, &args.output)?;
    crate::report_diagnostics("render", &doc);
    Ok(())
}
