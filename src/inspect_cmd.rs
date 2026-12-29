use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::Subcommand;
use markplus::render::Target;
use markplus::{Pipeline, PipelineOptions};

use crate::CmdResult;

/// `mpc themes …`
#[derive(Subcommand)]
pub enum ThemesCommand {
    /// List every theme: name, targets, parent and description
    List {
        /// Also load the themes in this directory
        #[arg(long, value_name = "DIR")]
        themes_dir: Option<PathBuf>,
    },
}

/// `mpc plugins …`
#[derive(Subcommand)]
pub enum PluginsCommand {
    /// List the plugins with their parts, and the blocks, code languages and
    /// inline elements they render
    List,
}

fn targets(has: impl Fn(Target) -> bool) -> String {
    let names: Vec<&str> = Target::ALL
        .into_iter()
        .filter(|t| has(*t))
        .map(Target::as_str)
        .collect();
    if names.is_empty() {
        "-".to_string()
    } else {
        names.join(",")
    }
}

pub fn run_themes(cmd: &ThemesCommand) -> CmdResult {
    let ThemesCommand::List { themes_dir } = cmd;
    let mut options = PipelineOptions::new();
    if let Some(dir) = themes_dir {
        options = options.with_themes_dir(dir);
    }
    let pipeline = Pipeline::with_options(options)?;
    let registry = pipeline.engine().themes();

    let mut rows = vec![[
        "NAME".to_string(),
        "TARGETS".to_string(),
        "EXTENDS".to_string(),
        "DESCRIPTION".to_string(),
    ]];
    for name in pipeline.theme_names() {
        let Some(bundle) = registry.get(&name) else {
            continue;
        };
        // A target counts if the theme resolves for it (own set or inherited).
        let targets = targets(|t| registry.resolve(&name, t).is_ok());
        rows.push([
            name,
            targets,
            bundle
                .manifest
                .extends
                .clone()
                .unwrap_or_else(|| "-".into()),
            bundle.manifest.description.clone(),
        ]);
    }
    print_table(&rows);
    Ok(())
}

pub fn run_plugins(cmd: &PluginsCommand) -> CmdResult {
    let PluginsCommand::List = cmd;
    let pipeline = Pipeline::new()?;

    println!("Plugins (expand parts run after parsing, in this order):");
    let rows: Vec<[String; 2]> = pipeline
        .plugins()
        .iter()
        .map(|plugin| {
            let mut parts = Vec::new();
            if !plugin.expand_parts().is_empty() {
                parts.push("expand");
            }
            if !plugin.render_parts().is_empty() {
                parts.push("render");
            }
            [plugin.name().to_string(), parts.join(" + ")]
        })
        .collect();
    print_table(&rows);

    // (kind, targets) -> names. A fenced plugin with an empty name handles
    // code blocks without a language.
    let mut render: BTreeMap<(&str, String), Vec<String>> = BTreeMap::new();
    for plugin in pipeline.engine().plugins().iter() {
        let name = match plugin.name() {
            "" => "(no language)".to_string(),
            n => n.to_string(),
        };
        render
            .entry((plugin.kind().as_str(), targets(|t| plugin.supports(t))))
            .or_default()
            .push(name);
    }
    println!();
    println!("Rendered by them:");
    for ((kind, targets), mut names) in render {
        names.sort();
        println!("  {kind} [{targets}] ({}):", names.len());
        for line in wrap(&names.join(", "), 76) {
            println!("    {line}");
        }
    }
    Ok(())
}

/// Split `text` at spaces into lines of at most `width` characters (a
/// longer word gets its own line).
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Print rows as left-aligned columns (the last column is not padded).
fn print_table<const N: usize>(rows: &[[String; N]]) {
    let mut widths = [0usize; N];
    for row in rows {
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(cell.chars().count());
        }
    }
    for row in rows {
        let mut line = String::new();
        for (i, cell) in row.iter().enumerate() {
            if i + 1 == N {
                line.push_str(cell);
            } else {
                line.push_str(&format!("{cell:<width$}  ", width = widths[i]));
            }
        }
        println!("  {}", line.trim_end());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wrap_breaks_at_spaces() {
        assert_eq!(super::wrap("a, b, c", 3), ["a,", "b,", "c"]);
        assert_eq!(super::wrap("abcdef g", 3), ["abcdef", "g"]);
        assert!(super::wrap("", 10).is_empty());
    }
}
