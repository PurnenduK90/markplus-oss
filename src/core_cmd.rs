use clap::Args;
use markplus::Pipeline;

/// Arguments for the `core` subcommand.
///
/// Parses a Markdown file (running the default core plugins) and prints the
/// MarkPlus AST as JSON to stdout.
///
/// ```bash
/// mpc core document.md
/// mpc core --pretty document.md
/// ```
#[derive(Args)]
pub struct CoreArgs {
    /// Input Markdown file
    pub file: String,

    /// Pretty-print the JSON
    #[arg(short, long)]
    pub pretty: bool,
}

pub fn run(args: &CoreArgs) -> markplus::Result<()> {
    let doc = Pipeline::new()?.parse_file(&args.file)?;
    crate::report_diagnostics("core", &doc);
    let json = if args.pretty {
        doc.to_json_pretty()?
    } else {
        doc.to_json()?
    };
    println!("{json}");
    Ok(())
}
