//    Copyright [2026] [Purnendu Kumar]
//
//    Licensed under the Apache License, Version 2.0 (the "License");
//    you may not use this file except in compliance with the License.
//    You may obtain a copy of the License at
//
//        http://www.apache.org/licenses/LICENSE-2.0
//
//    Unless required by applicable law or agreed to in writing, software
//    distributed under the License is distributed on an "AS IS" BASIS,
//    WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//    See the License for the specific language governing permissions and
//    limitations under the License.

//! `code`: framed code blocks with a title, line numbers and highlighted lines.
//!
//! ````markdown
//! ```rust {title="main.rs" linenos highlight="2-3,5"}
//! fn main() {
//!     let x = 1;
//!     println!("{x}");
//! }
//! ```
//! ````
//!
//! - `title`: caption above the code.
//! - `linenos` (flag, or the `.linenos` class): show line numbers;
//!   `linenos=10` or `start=10` sets the first number.
//! - `highlight`: lines to emphasize, 1-based within the block: `"2-3,5"`,
//!   `[2, 5]` or `4`.
//!
//! No syntax-highlighting grammars are bundled. **HTML** carries the hooks
//! client-side highlighters look for: `<code class="language-x">`, and on
//! `<pre>` the `line-numbers` class plus `data-line` / `data-start` (Prism's
//! line-numbers / line-highlight plugins; highlight.js reads `language-x`).
//! Each line is also wrapped in `<span class="mp-line">`, so line numbers
//! and highlights work with CSS alone. **Typst** uses `#raw(block: true,
//! lang: …)` (Typst highlights many languages itself) in a frame, with a
//! `raw.line` show rule for numbers and highlights.
//!
//! A fenced render plugin is matched by its info-string name, so one
//! [`CodePlugin`] is registered per language: [`code_plugins`] covers
//! [`DEFAULT_CODE_LANGUAGES`]; add others with [`CodePlugin::new`].

use std::collections::BTreeSet;
use std::sync::Arc;

use markplus_render::filters::{escape_html, escape_typst_string};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin};
use markplus_render::{Assets, Target};
use serde_json::Value;

use crate::Plugin;
use crate::plugins::util::{attr, attr_bool, attr_text, class_token, has_class, html_id_class};

/// Fence names [`code_plugins`] registers: `""` (indented code), plain text
/// and the languages `markplus_core` maps file extensions to, plus a few
/// common aliases.
pub const DEFAULT_CODE_LANGUAGES: &[&str] = &[
    "",
    "text",
    "plaintext",
    "txt",
    "rust",
    "rs",
    "python",
    "py",
    "javascript",
    "js",
    "typescript",
    "ts",
    "jsx",
    "tsx",
    "c",
    "cpp",
    "c++",
    "csharp",
    "cs",
    "java",
    "go",
    "ruby",
    "rb",
    "php",
    "swift",
    "kotlin",
    "scala",
    "bash",
    "sh",
    "shell",
    "zsh",
    "console",
    "powershell",
    "ps1",
    "sql",
    "r",
    "lua",
    "yaml",
    "yml",
    "toml",
    "json",
    "xml",
    "html",
    "css",
    "scss",
    "sass",
    "dockerfile",
    "makefile",
    "zig",
    "nim",
    "dart",
    "v",
    "hcl",
    "protobuf",
    "graphql",
    "diff",
    "ini",
    "markdown",
    "md",
    "latex",
    "tex",
    "haskell",
    "elixir",
    "erlang",
    "ocaml",
    "fsharp",
    "clojure",
    "perl",
    "julia",
    "matlab",
    "verilog",
    "vhdl",
    "asm",
    "nix",
    "csv",
    "typst",
];

/// The built-in `code` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("code").render_all(code_plugins())
}

/// Renders fenced code blocks named `lang` (see the [module docs](self)).
#[derive(Debug, Clone)]
pub struct CodePlugin {
    lang: String,
}

impl CodePlugin {
    /// A code plugin for fences named `lang` (`""` for indented code).
    pub fn new(lang: impl Into<String>) -> Self {
        Self { lang: lang.into() }
    }
}

/// One [`CodePlugin`] per name in [`DEFAULT_CODE_LANGUAGES`].
pub fn code_plugins() -> Vec<Arc<dyn RenderPlugin>> {
    code_plugins_for(DEFAULT_CODE_LANGUAGES.iter().copied())
}

/// One [`CodePlugin`] per given fence name (duplicates skipped).
pub fn code_plugins_for<I, S>(langs: I) -> Vec<Arc<dyn RenderPlugin>>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut seen = BTreeSet::new();
    langs
        .into_iter()
        .map(Into::into)
        .filter(|l: &String| seen.insert(l.clone()))
        .map(|l| Arc::new(CodePlugin::new(l)) as Arc<dyn RenderPlugin>)
        .collect()
}

const CODE_CSS: &str = "\
.mp-code{margin:1em 0}
.mp-code-title{font-size:.85em;font-weight:600;padding:.35em .8em;border:1px solid #d0d7de;border-bottom:none;border-radius:6px 6px 0 0;background:#f6f8fa}
.mp-code-title+pre{margin-top:0;border-top-left-radius:0;border-top-right-radius:0}
.mp-code pre{overflow-x:auto}
.mp-code .mp-line{display:block}
.mp-code .mp-line-hl{background:rgba(255,212,59,.25)}
.mp-code-linenos .mp-line::before{content:attr(data-n);display:inline-block;width:2.5em;margin-right:1em;text-align:right;color:#8c959f;user-select:none}";

const CODE_TYPST: &str = r##"#let mp-code(title: none, linenos: false, start: 1, highlight: (), body) = {
  show raw.line: it => {
    let n = it.number + start - 1
    let line = if linenos { box(width: 2.2em, align(right, text(fill: luma(150), str(n)))) + h(0.8em) + it.body } else { it.body }
    if highlight.contains(it.number) { box(width: 100%, fill: rgb("#fff3bf"), outset: (y: 1.5pt), line) } else { line }
  }
  block(width: 100%, fill: luma(248), stroke: 0.5pt + luma(210), radius: 3pt, inset: 8pt, breakable: true)[
    #if title != none [#text(weight: "bold", size: 0.9em)[#title] \ ]
    #body
  ]
}"##;

/// Code-block settings read from a `fenced` node.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CodeOptions {
    title: Option<String>,
    linenos: bool,
    start: u64,
    highlight: BTreeSet<u64>,
}

fn code_options(node: &Value, line_count: u64) -> CodeOptions {
    let linenos_attr = attr(node, "linenos");
    let start_from_linenos = linenos_attr.and_then(Value::as_u64);
    let linenos = has_class(node, "linenos")
        || start_from_linenos.is_some()
        || attr_bool(node, "linenos") == Some(true);
    let start = attr(node, "start")
        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok()))
        .or(start_from_linenos)
        .unwrap_or(1)
        .min(1_000_000_000);
    CodeOptions {
        title: attr_text(node, "title"),
        linenos,
        start,
        highlight: attr(node, "highlight")
            .map(|v| parse_line_set(v, line_count))
            .unwrap_or_default(),
    }
}

/// Parse `"1-3,5"`, `["1", "3-4"]` or `4` into 1-based line numbers within
/// `1..=max`. Invalid parts are ignored.
fn parse_line_set(v: &Value, max: u64) -> BTreeSet<u64> {
    let mut parts: Vec<String> = Vec::new();
    match v {
        Value::String(s) => parts.push(s.clone()),
        Value::Number(n) => parts.push(n.to_string()),
        Value::Array(a) => {
            for item in a {
                match item {
                    Value::String(s) => parts.push(s.clone()),
                    Value::Number(n) => parts.push(n.to_string()),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    let mut set = BTreeSet::new();
    for part in parts.iter().flat_map(|p| p.split([',', ' '])) {
        let part = part.trim();
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim().parse::<u64>(), b.trim().parse::<u64>()),
            None => (part.parse::<u64>(), part.parse::<u64>()),
        };
        if let (Ok(a), Ok(b)) = (a, b) {
            for n in a.max(1)..=b.min(max) {
                set.insert(n);
            }
        }
    }
    set
}

/// Compress line numbers into a Prism `data-line` value (`1-3,5`).
fn line_ranges(set: &BTreeSet<u64>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut iter = set.iter().copied().peekable();
    while let Some(start) = iter.next() {
        let mut end = start;
        while iter.peek() == Some(&(end + 1)) {
            end += 1;
            iter.next();
        }
        out.push(if start == end {
            start.to_string()
        } else {
            format!("{start}-{end}")
        });
    }
    out.join(",")
}

impl RenderPlugin for CodePlugin {
    fn name(&self) -> &str {
        &self.lang
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Fenced
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let raw = node.get("raw").and_then(Value::as_str).unwrap_or("");
        let lang = node.get("name").and_then(Value::as_str).unwrap_or("");
        let lines: Vec<&str> = if raw.is_empty() {
            Vec::new()
        } else {
            raw.lines().collect()
        };
        let opts = code_options(node, lines.len() as u64);
        match cx.target() {
            Target::Html => render_html(node, lang, &lines, &opts, cx),
            Target::Typst => render_typst(lang, raw, &opts, cx),
        }
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        match target {
            Target::Html => a.push_css(CODE_CSS),
            Target::Typst => a.push_preamble(CODE_TYPST),
        }
        a
    }
}

fn render_html(
    node: &Value,
    lang: &str,
    lines: &[&str],
    opts: &CodeOptions,
    cx: &mut RenderCx<'_>,
) {
    let lang_class = (!lang.is_empty()).then(|| format!("language-{}", class_token(lang)));
    let mut fig_classes = vec!["mp-code"];
    if opts.linenos {
        fig_classes.push("mp-code-linenos");
    }
    let mut out = format!("<figure{}", html_id_class(node, &fig_classes));
    if !lang.is_empty() {
        out.push_str(&format!(" data-lang=\"{}\"", escape_html(lang)));
    }
    out.push_str(">\n");
    if let Some(title) = &opts.title {
        out.push_str(&format!(
            "<figcaption class=\"mp-code-title\">{}</figcaption>\n",
            escape_html(title)
        ));
    }
    let mut pre_classes: Vec<&str> = Vec::new();
    if let Some(c) = &lang_class {
        pre_classes.push(c);
    }
    if opts.linenos {
        pre_classes.push("line-numbers");
    }
    out.push_str("<pre");
    if !pre_classes.is_empty() {
        out.push_str(&format!(" class=\"{}\"", pre_classes.join(" ")));
    }
    if !opts.highlight.is_empty() {
        out.push_str(&format!(" data-line=\"{}\"", line_ranges(&opts.highlight)));
    }
    if opts.linenos && opts.start != 1 {
        out.push_str(&format!(" data-start=\"{}\"", opts.start));
    }
    out.push_str("><code");
    if let Some(c) = &lang_class {
        out.push_str(&format!(" class=\"{c}\""));
    }
    out.push('>');
    for (i, line) in lines.iter().enumerate() {
        let n = i as u64 + 1;
        let hl = if opts.highlight.contains(&n) {
            " mp-line-hl"
        } else {
            ""
        };
        out.push_str(&format!(
            "<span class=\"mp-line{hl}\" data-n=\"{}\">{}\n</span>",
            n + opts.start - 1,
            html_text(line)
        ));
    }
    out.push_str("</code></pre>\n</figure>\n");
    cx.push_str(&out);
}

/// Escape code text for an HTML element body.
fn html_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

fn render_typst(lang: &str, raw: &str, opts: &CodeOptions, cx: &mut RenderCx<'_>) {
    let mut args: Vec<String> = Vec::new();
    if let Some(title) = &opts.title {
        args.push(format!("title: \"{}\"", escape_typst_string(title)));
    }
    if opts.linenos {
        args.push("linenos: true".into());
        if opts.start != 1 {
            args.push(format!("start: {}", opts.start));
        }
    }
    if !opts.highlight.is_empty() {
        let nums: Vec<String> = opts.highlight.iter().map(u64::to_string).collect();
        let trailing = if nums.len() == 1 { "," } else { "" };
        args.push(format!("highlight: ({}{trailing})", nums.join(", ")));
    }
    let lang_arg = if lang.is_empty() {
        String::new()
    } else {
        format!("lang: \"{}\", ", escape_typst_string(lang))
    };
    cx.push_str(&format!(
        "#mp-code({})[#raw(block: true, {lang_arg}\"{}\")]\n\n",
        args.join(", "),
        escape_typst_string(raw)
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn line_sets_parse_and_compress() {
        let s = parse_line_set(&json!("1-3, 5,9-7,x,0-1"), 6);
        assert_eq!(s.iter().copied().collect::<Vec<_>>(), [1, 2, 3, 5]);
        assert_eq!(line_ranges(&s), "1-3,5");
        let s = parse_line_set(&json!(["2", 4, true]), 10);
        assert_eq!(line_ranges(&s), "2,4");
        assert_eq!(line_ranges(&parse_line_set(&json!(3), 10)), "3");
        assert!(parse_line_set(&json!({}), 10).is_empty());
    }

    #[test]
    fn options_from_attrs_and_classes() {
        let n = json!({ "classes": ["linenos"], "attrs": { "start": "7", "title": "t" } });
        let o = code_options(&n, 3);
        assert!(o.linenos);
        assert_eq!(o.start, 7);
        assert_eq!(o.title.as_deref(), Some("t"));
        let o = code_options(&json!({ "attrs": { "linenos": 10 } }), 3);
        assert!(o.linenos);
        assert_eq!(o.start, 10);
        let o = code_options(&json!({ "attrs": { "linenos": false } }), 3);
        assert!(!o.linenos);
        assert_eq!(code_plugins_for(["a", "a", "b"]).len(), 2);
        assert_eq!(html_text("<a&b>"), "&lt;a&amp;b&gt;");
    }
}
