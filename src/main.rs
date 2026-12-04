//! `mpc`: the MarkPlus Community CLI, built on [`markplus::Pipeline`].
mod compile_cmd;
mod core_cmd;
mod render_cmd;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use markplus::{Document, Format, Pipeline, PipelineOptions};

/// MarkPlus Community CLI
#[derive(Parser)]
#[command(name = "mpc", version, about = "MarkPlus Community CLI", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse a Markdown file and print its AST as JSON
    Core(core_cmd::CoreArgs),
    /// Render Markdown or AST JSON to HTML, Typst source or PDF
    Render(render_cmd::RenderArgs),
    /// Parse and write in one step; the format comes from the output extension
    /// (.json AST, .md canonical Markdown, .html, .typ, .pdf)
    Compile(compile_cmd::CompileArgs),
}

/// Theme flags shared by `render` and `compile`.
#[derive(clap::Args)]
pub struct ThemeArgs {
    /// Theme for this output (HTML: paper, docs, default; Typst/PDF: simple,
    /// report, default)
    #[arg(long)]
    pub theme: Option<String>,

    /// Extra themes directory (<dir>/<name>/theme.toml)
    #[arg(long)]
    pub themes_dir: Option<String>,
}

impl ThemeArgs {
    /// A pipeline using `--theme` for `format` (HTML theme for `.html`,
    /// PDF theme for `.typ` / `.pdf`).
    pub fn pipeline(&self, format: Format) -> markplus::Result<Pipeline> {
        let mut options = PipelineOptions::new();
        if let Some(dir) = &self.themes_dir {
            options = options.with_themes_dir(dir);
        }
        if let Some(theme) = &self.theme {
            options = match format {
                Format::Html => options.with_html_theme(theme),
                Format::Typst | Format::Pdf => options.with_pdf_theme(theme),
                Format::Json | Format::Markdown => options,
            };
        }
        Pipeline::with_options(options)
    }
}

/// Print a document's non-fatal diagnostics to stderr.
pub fn report_diagnostics(cmd: &str, doc: &Document) {
    for d in &doc.diagnostics {
        eprintln!("mpc {cmd}: warning [{}]: {}", d.code, d.message);
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (name, result) = match &cli.command {
        Commands::Core(args) => ("core", core_cmd::run(args)),
        Commands::Render(args) => ("render", render_cmd::run(args)),
        Commands::Compile(args) => ("compile", compile_cmd::run(args)),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("mpc {name}: {e}");
            match e {
                markplus::Error::Render(markplus::render::RenderError::TypstCompile(_)) => {
                    ExitCode::from(2)
                }
                _ => ExitCode::FAILURE,
            }
        }
    }
}
