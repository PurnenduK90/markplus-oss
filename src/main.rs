//! `mpc`: the MarkPlus Community CLI, built on [`markplus::Pipeline`].
//!
//! Exit codes: `0` success, `1` error (including `convert --check` finding
//! changes and `core --strict` finding warnings), `2` Typst could not
//! compile the PDF.
mod compile_cmd;
mod convert_cmd;
mod core_cmd;
mod inspect_cmd;
mod render_cmd;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use markplus::core::LineIndex;
use markplus::{Document, Error, Format, Pipeline, PipelineOptions};
use serde_json::Value;

/// MarkPlus Community CLI
#[derive(Parser)]
#[command(name = "mpc", version, about = "MarkPlus Community CLI", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse a Markdown file and print (or write) its AST as JSON
    Core(core_cmd::CoreArgs),
    /// Rewrite (possibly legacy) Markdown as canonical MarkPlus Markdown
    Convert(convert_cmd::ConvertArgs),
    /// Render Markdown or AST JSON to HTML, Typst, PDF or canonical Markdown
    Render(render_cmd::RenderArgs),
    /// Parse and write in one step; the format comes from the output extension
    /// (.json AST, .md canonical Markdown, .html, .typ, .pdf)
    Compile(compile_cmd::CompileArgs),
    /// Inspect the available themes
    #[command(subcommand)]
    Themes(inspect_cmd::ThemesCommand),
    /// Inspect the available plugins
    #[command(subcommand)]
    Plugins(inspect_cmd::PluginsCommand),
}

/// A command failure: a pipeline error, or a message (exit code 1).
pub enum Failure {
    Pipeline(Error),
    Message(String),
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Self::Pipeline(e)
    }
}

pub type CmdResult = Result<(), Failure>;

/// Theme and rendering flags shared by `render` and `compile`.
#[derive(clap::Args, Debug, Default)]
pub struct RenderFlags {
    /// HTML theme (built in: paper, docs, default)
    #[arg(long, value_name = "NAME", default_value = markplus::DEFAULT_HTML_THEME)]
    pub theme: String,

    /// Typst/PDF theme (built in: simple, report, default)
    #[arg(long, value_name = "NAME", default_value = markplus::DEFAULT_PDF_THEME)]
    pub pdf_theme: String,

    /// Extra themes directory (<dir>/<name>/theme.toml); its themes can
    /// replace built-in ones of the same name
    #[arg(long, value_name = "DIR")]
    pub themes_dir: Option<PathBuf>,

    /// Theme variable override, repeatable. VALUE is read as JSON when it is
    /// a number, boolean or null (`--var show_toc=true`), else as a string
    #[arg(long = "var", value_name = "KEY=VALUE", value_parser = parse_var)]
    pub vars: Vec<(String, Value)>,

    /// Project root: includes and PDF images may come from anywhere under it
    /// (default: the input file's directory)
    #[arg(long, value_name = "DIR")]
    pub root: Option<PathBuf>,
}

impl RenderFlags {
    /// The pipeline for these flags.
    pub fn pipeline(&self) -> markplus::Result<Pipeline> {
        let mut options = PipelineOptions::new()
            .with_html_theme(&self.theme)
            .with_pdf_theme(&self.pdf_theme);
        if let Some(dir) = &self.themes_dir {
            options = options.with_themes_dir(dir);
        }
        for (key, value) in &self.vars {
            options = options.with_variable(key, value.clone());
        }
        if let Some(dir) = &self.root {
            options = options.with_root_dir(dir);
        }
        Pipeline::with_options(options)
    }
}

/// `key=value` → `(key, value)`; see [`RenderFlags::vars`].
pub fn parse_var(s: &str) -> Result<(String, Value), String> {
    let (key, raw) = s
        .split_once('=')
        .ok_or_else(|| format!("expected KEY=VALUE, got '{s}'"))?;
    let key = key.trim();
    if key.is_empty() {
        return Err(format!("empty key in '{s}'"));
    }
    let value = match serde_json::from_str::<Value>(raw) {
        Ok(v @ (Value::Bool(_) | Value::Number(_) | Value::Null)) => v,
        _ => Value::String(raw.to_string()),
    };
    Ok((key.to_string(), value))
}

/// The output format of `path`, refused unless it is one of `allowed`.
pub fn output_format(path: &Path, allowed: &[Format], hint: &str) -> Result<Format, Failure> {
    let format = Format::from_path(path)?;
    if allowed.contains(&format) {
        Ok(format)
    } else {
        Err(Failure::Message(format!(
            "cannot write .{} here ({hint})",
            format.extension()
        )))
    }
}

/// Write `bytes` to `path`, or to stdout for `-`.
pub fn write_output(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    if path == Path::new("-") {
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        return out
            .write_all(bytes)
            .and_then(|()| out.flush())
            .map_err(|source| {
                Failure::Pipeline(Error::Io {
                    path: path.into(),
                    source,
                })
            });
    }
    std::fs::write(path, bytes).map_err(|source| {
        Failure::Pipeline(Error::Io {
            path: path.into(),
            source,
        })
    })
}

/// Read a text file as a pipeline [`Error::Io`] on failure.
pub fn read_text(path: &Path) -> Result<String, Failure> {
    std::fs::read_to_string(path).map_err(|source| {
        Failure::Pipeline(Error::Io {
            path: path.into(),
            source,
        })
    })
}

/// Print non-fatal diagnostics to stderr, with their `file:line:column` in
/// `source`, the text of `file`.
pub fn report_diagnostics(
    cmd: &str,
    file: &Path,
    source: Option<&str>,
    diagnostics: &[markplus::core::Diagnostic],
) {
    if diagnostics.is_empty() {
        return;
    }
    let lines = source.map(LineIndex::new);
    for d in diagnostics {
        let place = match (&lines, d.range) {
            (Some(lines), Some([start, _])) => {
                format!(" at {}:{}", file.display(), lines.position(start))
            }
            _ => String::new(),
        };
        eprintln!("mpc {cmd}: warning [{}]{place}: {}", d.code, d.message);
    }
}

/// Print the diagnostics of the document read from `file` to stderr.
pub fn report_document(cmd: &str, file: &Path, doc: &Document) {
    report_diagnostics(cmd, file, doc.source.as_deref(), &doc.diagnostics);
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (name, result) = match &cli.command {
        Commands::Core(args) => ("core", core_cmd::run(args)),
        Commands::Convert(args) => ("convert", convert_cmd::run(args)),
        Commands::Render(args) => ("render", render_cmd::run(args)),
        Commands::Compile(args) => ("compile", compile_cmd::run(args)),
        Commands::Themes(cmd) => ("themes", inspect_cmd::run_themes(cmd)),
        Commands::Plugins(cmd) => ("plugins", inspect_cmd::run_plugins(cmd)),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Message(msg)) => {
            eprintln!("mpc {name}: {msg}");
            ExitCode::FAILURE
        }
        Err(Failure::Pipeline(e)) => {
            eprintln!("mpc {name}: {e}");
            match e {
                Error::Render(markplus::render::RenderError::TypstCompile(_)) => ExitCode::from(2),
                _ => ExitCode::FAILURE,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vars_parse_scalars_as_json_and_the_rest_as_strings() {
        assert_eq!(
            parse_var("a=1").unwrap(),
            ("a".into(), serde_json::json!(1))
        );
        assert_eq!(parse_var("a=true").unwrap().1, serde_json::json!(true));
        assert_eq!(parse_var("a=null").unwrap().1, Value::Null);
        assert_eq!(parse_var("a=#fff").unwrap().1, serde_json::json!("#fff"));
        assert_eq!(parse_var("a=x=y").unwrap().1, serde_json::json!("x=y"));
        assert_eq!(parse_var("a=[1]").unwrap().1, serde_json::json!("[1]"));
        assert_eq!(
            parse_var(" k =").unwrap(),
            ("k".into(), serde_json::json!(""))
        );
        assert!(parse_var("novalue").is_err());
        assert!(parse_var("=1").is_err());
    }
}
