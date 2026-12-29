use std::path::PathBuf;

use clap::Args;
use markplus::core::ParseMode;
use markplus::{Pipeline, PipelineOptions};

use crate::{CmdResult, Failure};

/// `mpc core`: parse a Markdown file (running the default expand plugins) and
/// print its AST as JSON.
///
/// ```bash
/// mpc core document.md --pretty
/// mpc core document.md --strict --validate -o document.json
/// ```
#[derive(Args)]
pub struct CoreArgs {
    /// Input Markdown file
    pub file: PathBuf,

    /// Accept legacy syntax (wikilinks, GFM alerts, indented code, raw HTML)
    /// silently (default)
    #[arg(long, conflicts_with = "strict")]
    pub compat: bool,

    /// Parse in canonical mode and fail if there is any warning (e.g. legacy
    /// syntax: run `mpc convert` first)
    #[arg(long)]
    pub strict: bool,

    /// Pretty-print the JSON
    #[arg(short, long)]
    pub pretty: bool,

    /// Check the JSON against the MarkPlus AST schema before writing it
    #[arg(long)]
    pub validate: bool,

    /// Write the JSON to this file instead of stdout
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,

    /// Project root: includes may come from anywhere under it (default: the
    /// input file's directory)
    #[arg(long, value_name = "DIR")]
    pub root: Option<PathBuf>,
}

pub fn run(args: &CoreArgs) -> CmdResult {
    let mode = if args.strict {
        ParseMode::Canonical
    } else {
        ParseMode::Compat
    };
    let mut options = PipelineOptions::new().with_parse_mode(mode);
    if let Some(dir) = &args.root {
        options = options.with_root_dir(dir);
    }
    let pipeline = Pipeline::with_options(options)?;
    let doc = pipeline.parse_file(&args.file)?;
    crate::report_document("core", &args.file, &doc);
    if args.strict && !doc.diagnostics.is_empty() {
        return Err(Failure::Message(format!(
            "{} warning(s) in strict mode",
            doc.diagnostics.len()
        )));
    }

    let mut json = if args.pretty {
        doc.to_json_pretty()?
    } else {
        doc.to_json()?
    };
    if args.validate {
        markplus::core::validate_asset_json_str(&json).map_err(markplus::Error::InvalidAst)?;
    }
    json.push('\n');
    let dest = args.output.clone().unwrap_or_else(|| "-".into());
    crate::write_output(&dest, json.as_bytes())
}
