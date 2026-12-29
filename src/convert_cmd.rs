use std::path::PathBuf;

use clap::Args;
use markplus::Pipeline;
use markplus::core::NormalizeOptions;

use crate::{CmdResult, Failure};

/// `mpc convert`: rewrite (possibly legacy) Markdown as canonical MarkPlus
/// Markdown (`docs/parsing-spec.md` §6). Plugins do not run, so `include`
/// directives stay as written.
///
/// ```bash
/// mpc convert notes.md                 # to stdout
/// mpc convert notes.md -o canonical.md
/// mpc convert notes.md --in-place
/// mpc convert notes.md --check         # exit 1 if not canonical yet
/// mpc convert notes.md --wikilink-ext .html
/// ```
#[derive(Args)]
pub struct ConvertArgs {
    /// Input Markdown file
    pub file: PathBuf,

    /// Write to this file instead of stdout
    #[arg(short, long, value_name = "FILE", conflicts_with_all = ["in_place", "check"])]
    pub output: Option<PathBuf>,

    /// Overwrite the input file (only if it changes)
    #[arg(long, conflicts_with = "check")]
    pub in_place: bool,

    /// Write nothing; exit 1 if the file is not canonical yet
    #[arg(long)]
    pub check: bool,

    /// Extension for `[[wikilink]]` pages without one (`""` for none)
    #[arg(
        long,
        value_name = "EXT",
        default_value = ".md",
        allow_hyphen_values = true
    )]
    pub wikilink_ext: String,
}

pub fn run(args: &ConvertArgs) -> CmdResult {
    let source = crate::read_text(&args.file)?;
    let options = NormalizeOptions::default().with_wikilink_ext(&args.wikilink_ext);
    let pipeline = Pipeline::with_options(markplus::PipelineOptions::new().with_plugins(false))?;
    let (canonical, diagnostics) = pipeline.convert_with(&source, &options)?;
    crate::report_diagnostics("convert", &args.file, Some(&source), &diagnostics);

    let unchanged = canonical == source;
    if args.check {
        return if unchanged {
            Ok(())
        } else {
            Err(Failure::Message(format!(
                "{} is not canonical (run `mpc convert --in-place`)",
                args.file.display()
            )))
        };
    }
    if args.in_place {
        if unchanged {
            return Ok(());
        }
        return crate::write_output(&args.file, canonical.as_bytes());
    }
    let dest = args.output.clone().unwrap_or_else(|| "-".into());
    crate::write_output(&dest, canonical.as_bytes())
}
