//! End-to-end tests of the `mpc` binary (TASK-CLI-02).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const DOC: &str = "---\ntitle: CLI Test\n---\n# Intro\n\nHello *world*.\n\n:::callout {kind=tip}\nUse `mpc`.\n:::\n\n## Details\n\nMore text.\n";
const LEGACY: &str =
    "# Legacy\n\n> [!NOTE]\n> Remember this.\n\nSee [[Design Notes#Mixer|Mixer]].\n";

fn mpc(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mpc"))
        .args(args)
        .output()
        .expect("run mpc")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[track_caller]
fn ok(args: &[&str]) -> Output {
    let out = mpc(args);
    assert!(
        out.status.success(),
        "mpc {args:?} failed ({:?}):\n{}",
        out.status.code(),
        stderr(&out)
    );
    out
}

#[track_caller]
fn fails(args: &[&str], code: i32, message: &str) -> Output {
    let out = mpc(args);
    assert_eq!(
        out.status.code(),
        Some(code),
        "mpc {args:?}: {}",
        stderr(&out)
    );
    assert!(
        stderr(&out).contains(message),
        "mpc {args:?}: expected {message:?} in:\n{}",
        stderr(&out)
    );
    out
}

struct Dir(tempfile::TempDir);

impl Dir {
    fn new() -> Self {
        let dir = Dir(tempfile::tempdir().unwrap());
        dir.write("doc.md", DOC);
        dir.write("legacy.md", LEGACY);
        dir
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }
    fn arg(&self, name: &str) -> String {
        self.path(name).to_string_lossy().into_owned()
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.path(name)).unwrap()
    }
    fn bytes(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.path(name)).unwrap()
    }
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

// ---------------------------------------------------------------------------
// core
// ---------------------------------------------------------------------------

#[test]
fn core_prints_and_writes_validated_ast_json() {
    let d = Dir::new();
    let out = ok(&["core", &d.arg("doc.md")]);
    let compact = stdout(&out);
    assert_eq!(compact.lines().count(), 1, "{compact}");
    let v = json(&compact);
    assert_eq!(v["schema"]["major"], 2);
    assert_eq!(v["meta"]["title"], "CLI Test");
    assert!(v["plugin_data"]["toc"].is_array(), "toc expand plugin ran");

    let pretty = stdout(&ok(&["core", "--pretty", "--validate", &d.arg("doc.md")]));
    assert!(pretty.lines().count() > 10);
    assert_eq!(json(&pretty), v);

    let out = ok(&[
        "core",
        &d.arg("doc.md"),
        "--validate",
        "-o",
        &d.arg("ast.json"),
    ]);
    assert!(stdout(&out).is_empty());
    assert_eq!(json(&d.read("ast.json")), v);
}

#[test]
fn core_strict_fails_on_legacy_syntax_and_compat_accepts_it() {
    let d = Dir::new();
    let out = fails(
        &["core", "--strict", &d.arg("legacy.md")],
        1,
        "warning(s) in strict mode",
    );
    assert!(stdout(&out).is_empty(), "no JSON on failure");
    let err = stderr(&out);
    assert!(err.contains("canonical.alert"), "{err}");
    assert!(err.contains("canonical.wikilink"), "{err}");

    let out = ok(&["core", "--compat", &d.arg("legacy.md")]);
    assert!(stderr(&out).is_empty(), "{}", stderr(&out));
    ok(&["core", "--strict", &d.arg("doc.md")]);

    // Usage errors come from clap (exit 2).
    fails(
        &["core", "--strict", "--compat", &d.arg("doc.md")],
        2,
        "cannot be used with",
    );
    fails(&["core", &d.arg("missing.md")], 1, "missing.md");
}

// ---------------------------------------------------------------------------
// convert
// ---------------------------------------------------------------------------

#[test]
fn convert_writes_canonical_markdown_and_checks() {
    let d = Dir::new();
    let canonical = stdout(&ok(&["convert", &d.arg("legacy.md")]));
    assert!(canonical.contains(":::callout {kind=note}"), "{canonical}");
    assert!(
        canonical.contains("[Mixer](design-notes.md#mixer)"),
        "{canonical}"
    );

    let html = stdout(&ok(&[
        "convert",
        &d.arg("legacy.md"),
        "--wikilink-ext",
        "html",
    ]));
    assert!(html.contains("[Mixer](design-notes.html#mixer)"), "{html}");
    let bare = stdout(&ok(&["convert", &d.arg("legacy.md"), "--wikilink-ext", ""]));
    assert!(bare.contains("[Mixer](design-notes#mixer)"), "{bare}");

    ok(&["convert", &d.arg("legacy.md"), "-o", &d.arg("canon.md")]);
    assert_eq!(d.read("canon.md"), canonical);
    ok(&["convert", "--check", &d.arg("canon.md")]);

    fails(
        &["convert", "--check", &d.arg("legacy.md")],
        1,
        "is not canonical",
    );
    assert_eq!(d.read("legacy.md"), LEGACY, "--check writes nothing");

    ok(&["convert", "--in-place", &d.arg("legacy.md")]);
    assert_eq!(d.read("legacy.md"), canonical);
    ok(&["convert", "--check", &d.arg("legacy.md")]);
    ok(&["convert", "--in-place", &d.arg("legacy.md")]);
    assert_eq!(d.read("legacy.md"), canonical, "idempotent");

    fails(
        &["convert", "--check", "--in-place", &d.arg("doc.md")],
        2,
        "cannot be used with",
    );
}

// ---------------------------------------------------------------------------
// render
// ---------------------------------------------------------------------------

#[test]
fn render_html_with_themes_and_variables() {
    let d = Dir::new();
    ok(&["render", &d.arg("doc.md"), &d.arg("paper.html")]);
    let paper = d.read("paper.html");
    assert!(paper.starts_with("<!DOCTYPE html>"), "{paper}");
    assert!(
        paper.contains("--mp-accent: #9c2f2f;"),
        "paper is the default"
    );
    assert!(paper.contains("mp-callout-tip"), "render plugins run");

    ok(&[
        "render",
        &d.arg("doc.md"),
        &d.arg("docs.html"),
        "--theme",
        "docs",
        "--var",
        "accent=#123456",
        "--var",
        "show_toc=true",
    ]);
    let docs = d.read("docs.html");
    assert!(docs.contains("--mp-accent: #123456;"), "{docs}");
    assert!(docs.contains("<script"), "docs theme script");

    // AST JSON in gives the same page as Markdown in.
    ok(&["core", &d.arg("doc.md"), "-o", &d.arg("doc.json")]);
    ok(&["render", &d.arg("doc.json"), &d.arg("from_json.html")]);
    assert_eq!(d.read("from_json.html"), paper);

    ok(&["render", &d.arg("doc.md"), &d.arg("doc.typ")]);
    assert!(d.read("doc.typ").contains("= Intro"));
    ok(&["render", &d.arg("doc.json"), &d.arg("back.md")]);
    assert!(d.read("back.md").contains("title: CLI Test"));
}

#[test]
fn render_pdf_with_both_pdf_themes() {
    let d = Dir::new();
    for theme in ["simple", "report"] {
        let name = format!("{theme}.pdf");
        ok(&[
            "render",
            &d.arg("doc.md"),
            &d.arg(&name),
            "--pdf-theme",
            theme,
        ]);
        assert!(d.bytes(&name).starts_with(b"%PDF-"), "{theme}");
    }
    assert_ne!(d.bytes("simple.pdf"), d.bytes("report.pdf"));
}

#[test]
fn render_with_a_custom_themes_dir() {
    let d = Dir::new();
    d.write(
        "themes/mine/theme.toml",
        "name = \"mine\"\ndescription = \"Mine.\"\n",
    );
    d.write(
        "themes/mine/html/page.html.jinja",
        "<main data-x=\"{{ theme.x }}\">{{ body | safe }}</main>",
    );
    let dir = d.arg("themes");
    ok(&[
        "render",
        &d.arg("doc.md"),
        &d.arg("mine.html"),
        "--themes-dir",
        &dir,
        "--theme",
        "mine",
        "--var",
        "x=42",
    ]);
    assert!(
        d.read("mine.html").starts_with("<main data-x=\"42\"><h1"),
        "{}",
        d.read("mine.html")
    );

    let list = stdout(&ok(&["themes", "list", "--themes-dir", &dir]));
    assert!(
        list.lines()
            .any(|l| l.contains("mine") && l.contains("Mine.")),
        "{list}"
    );
}

#[test]
fn render_reports_bad_outputs_themes_and_vars() {
    let d = Dir::new();
    fails(
        &["render", &d.arg("doc.md"), &d.arg("x.json")],
        1,
        "cannot write .json here",
    );
    fails(
        &["render", &d.arg("doc.md"), &d.arg("x.docx")],
        1,
        "unsupported format",
    );
    fails(
        &[
            "render",
            &d.arg("doc.md"),
            &d.arg("x.html"),
            "--theme",
            "nope",
        ],
        1,
        "nope",
    );
    fails(
        &[
            "render",
            &d.arg("doc.md"),
            &d.arg("x.html"),
            "--theme",
            "simple",
        ],
        1,
        "has no html page template",
    );
    fails(
        &[
            "render",
            &d.arg("doc.md"),
            &d.arg("x.html"),
            "--var",
            "novalue",
        ],
        2,
        "KEY=VALUE",
    );
    d.write("bad.json", "{\"ast\": 3}");
    fails(
        &["render", &d.arg("bad.json"), &d.arg("x.html")],
        1,
        "invalid AST JSON",
    );
    assert!(!d.path("x.html").exists());
}

// ---------------------------------------------------------------------------
// compile
// ---------------------------------------------------------------------------

#[test]
fn compile_writes_every_format() {
    let d = Dir::new();
    let src = d.arg("doc.md");
    ok(&["compile", &src, &d.arg("c.json")]);
    assert_eq!(d.read("c.json").lines().count(), 1, "compact by default");
    ok(&["compile", "--pretty", &src, &d.arg("p.json")]);
    assert!(d.read("p.json").lines().count() > 10);
    assert_eq!(json(&d.read("c.json")), json(&d.read("p.json")));

    ok(&["compile", &src, &d.arg("c.md")]);
    assert!(d.read("c.md").contains("# Intro"));
    ok(&["compile", &src, &d.arg("c.html"), "--theme", "docs"]);
    assert!(d.read("c.html").contains("<script"));
    ok(&["compile", &src, &d.arg("c.typ"), "--pdf-theme", "report"]);
    assert!(d.read("c.typ").contains("= Intro"));
    ok(&["compile", &src, &d.arg("c.pdf")]);
    assert!(d.bytes("c.pdf").starts_with(b"%PDF-"));

    fails(&["compile", &src, &d.arg("c.txt")], 1, "unsupported format");
}

#[test]
fn pdf_embeds_images_next_to_the_input_and_warns_about_missing_ones() {
    let d = Dir::new();
    d.write(
        "doc/img/pic.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><rect width=\"40\" height=\"20\" fill=\"#c0ffee\"/></svg>",
    );
    d.write("doc/a.md", "# Pics\n\n![pic](img/pic.svg)\n");
    d.write(
        "doc/b.md",
        "# Pics\n\n![pic](img/pic.svg)\n\n![gone](gone.png)\n",
    );

    let out = ok(&["compile", &d.arg("doc/a.md"), &d.arg("a.pdf")]);
    assert!(
        !stderr(&out).contains("pdf.image_missing"),
        "{}",
        stderr(&out)
    );
    assert!(d.bytes("a.pdf").starts_with(b"%PDF-"));

    for cmd in ["compile", "render"] {
        let out = ok(&[cmd, &d.arg("doc/b.md"), &d.arg("b.pdf")]);
        let err = stderr(&out);
        assert!(
            err.contains("warning [pdf.image_missing]") && err.contains("gone.png"),
            "{err}"
        );
        assert!(!err.contains("pic.svg"), "{err}");
    }
}

#[test]
fn root_lets_includes_and_pdf_images_come_from_a_shared_folder() {
    let d = Dir::new();
    d.write(
        "shared/s.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><rect width=\"40\" height=\"20\" fill=\"#c0ffee\"/></svg>",
    );
    d.write("shared/part.md", "Shared text.\n\n![s](s.svg)\n");
    d.write(
        "book/main.md",
        "# Book\n\n:::include {src=../shared/part.md}\n:::\n",
    );

    // Default root: the input's directory, so the include is refused.
    let out = ok(&["compile", &d.arg("book/main.md"), &d.arg("a.md")]);
    assert!(
        stderr(&out).contains("include.outside_root"),
        "{}",
        stderr(&out)
    );

    let root = d.arg(".");
    let out = ok(&[
        "compile",
        &d.arg("book/main.md"),
        &d.arg("b.md"),
        "--root",
        &root,
    ]);
    assert!(stderr(&out).is_empty(), "{}", stderr(&out));
    assert!(
        d.read("b.md").contains("![s](../shared/s.svg)"),
        "{}",
        d.read("b.md")
    );
    let out = ok(&[
        "render",
        &d.arg("book/main.md"),
        &d.arg("b.pdf"),
        "--root",
        &root,
    ]);
    assert!(stderr(&out).is_empty(), "{}", stderr(&out));
    let out = ok(&["core", &d.arg("book/main.md"), "--root", &root]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("Shared text."));
}

#[test]
fn compile_resolves_includes_next_to_the_input() {
    let d = Dir::new();
    d.write("book/part.md", "## Part\n\nIncluded text.\n");
    d.write("book/main.md", "# Book\n\n:::include {src=part.md}\n:::\n");
    ok(&["compile", &d.arg("book/main.md"), &d.arg("book.html")]);
    assert!(d.read("book.html").contains("Included text."));
}

// ---------------------------------------------------------------------------
// themes / plugins / misc
// ---------------------------------------------------------------------------

#[test]
fn warnings_and_frontmatter_errors_say_where() {
    let d = Dir::new();
    d.write(
        "warn.md",
        "---\ntitle: T\n---\nText\n\n:::include {src=gone.md}\n:::\n\n<table class=a></table>\n\nüü :[x\n",
    );
    let file = d.arg("warn.md");
    for args in [
        vec!["core", file.as_str()],
        vec!["compile", &file, &d.arg("w.json")],
        vec!["render", &file, &d.arg("w.html")],
    ] {
        let err = stderr(&ok(&args));
        assert!(
            err.contains(&format!("warning [include.missing_file] at {file}:6:1: ")),
            "{err}"
        );
        // Columns count characters.
        assert!(err.contains(&format!(" at {file}:11:4: ")), "{err}");
    }
    let err = stderr(&ok(&["convert", &file]));
    assert!(
        err.contains(&format!("warning [normalize.html_kept] at {file}:9:1: ")),
        "{err}"
    );

    d.write("bad.md", "---\ntitle: T\n  sub: x\n---\nText\n");
    fails(
        &["core", &d.arg("bad.md")],
        1,
        "invalid frontmatter: line 3: unexpected indentation",
    );
}

#[test]
fn themes_and_plugins_are_listed() {
    let themes = stdout(&ok(&["themes", "list"]));
    let row = |name: &str| {
        themes
            .lines()
            .find(|l| l.split_whitespace().next() == Some(name))
            .unwrap_or_else(|| panic!("{name} missing:\n{themes}"))
            .to_string()
    };
    assert!(row("NAME").contains("TARGETS"));
    assert!(row("paper").contains(" html "), "{themes}");
    assert!(row("docs").contains(" paper "), "docs extends paper");
    assert!(row("simple").contains(" typst "));
    assert!(row("report").contains(" simple "));
    assert!(row("default").contains("html,typst"));

    let plugins = stdout(&ok(&["plugins", "list"]));
    for needle in [
        "include       expand\n",
        "tabs          render\n",
        "toc           expand + render\n",
        "directive [html,typst]",
        "callout, col, columns, tab, tabs, toc",
        "fenced [html,typst]",
        "(no language)",
        "mermaid",
        "wavedrom",
        "widget [html,typst] (12)",
        "tooltip",
    ] {
        assert!(plugins.contains(needle), "{needle:?} missing:\n{plugins}");
    }
}

#[test]
fn help_and_version() {
    let help = stdout(&ok(&["--help"]));
    for cmd in ["core", "convert", "render", "compile", "themes", "plugins"] {
        assert!(help.contains(cmd), "{cmd}: {help}");
    }
    assert!(stdout(&ok(&["--version"])).starts_with("mpc "));
    let render_help = stdout(&ok(&["render", "--help"]));
    for flag in ["--theme", "--pdf-theme", "--themes-dir", "--var"] {
        assert!(render_help.contains(flag), "{flag}");
    }
    assert!(Path::new(env!("CARGO_BIN_EXE_mpc")).exists());
}
