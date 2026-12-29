use std::fs;
use std::path::Path;

use crate::common::*;
use markplus::expand::{ExpandOptions, ExpandRegistry};
use markplus::plugins::{IncludePlugin, TocExpandPlugin};
use markplus_render::Target;
use serde_json::Value;

fn write(dir: &Path, rel: &str, content: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

/// Compile `<dir>/<main>` with the default expand plugins and `root` as root dir.
fn compile_file(
    dir: &Path,
    main: &str,
) -> (markplus_render::SiteAsset, Vec<markplus_core::Diagnostic>) {
    let src = fs::read_to_string(dir.join(main)).unwrap();
    let opts = ExpandOptions::new()
        .with_source_path(dir.join(main))
        .with_root_dir(dir);
    compile_with(&src, &markplus::plugins::default_expand_plugins(), &opts)
}

fn types(ast: &[Value]) -> Vec<String> {
    ast.iter()
        .map(|n| match n.get("name").and_then(Value::as_str) {
            Some(name) => format!("{}:{name}", n["t"].as_str().unwrap()),
            None => n["t"].as_str().unwrap().to_string(),
        })
        .collect()
}

#[test]
fn includes_every_file_kind() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    write(
        d,
        "main.md",
        "# Book\n\n:::include {src=\"ch/one.md\"}\n:::\n\n:::include {src=data.csv delimiter=\";\"}\n:::\n\n:::include {src=data.json}\n:::\n\n:::include {src=meta.yaml}\n:::\n\n:::include {src=list.yml}\n:::\n\n:::include {src=flow.mmd}\n:::\n\n:::include {src=code/lib.rs lines=\"2-3\" title=\"lib.rs\" linenos #snip}\n:::\n\n:::include {src=notes.txt}\n:::\n\n:::include {src=Makefile.unknownext as=code lang=make}\n:::\n",
    );
    write(
        d,
        "ch/one.md",
        "---\ntitle: ignored\n---\n# One\n\nText in one.\n\n## Detail\n\n:::include {src=\"../shared/two.md\"}\n:::\n",
    );
    write(d, "shared/two.md", "# Two\n\nShared.\n");
    write(d, "data.csv", "name;gain\nLNA;18\n");
    write(d, "data.json", "[{\"a\": 1}, {\"a\": 2}]");
    write(d, "meta.yaml", "name: mixer\nports: [rf, lo]\n");
    write(d, "list.yml", "- a\n- b\n");
    write(d, "flow.mmd", "graph LR\n  A --> B\n");
    write(
        d,
        "code/lib.rs",
        "// header\nfn a() {}\nfn b() {}\n// tail\n",
    );
    write(d, "notes.txt", "plain <text>\n");
    write(d, "Makefile.unknownext", "all:\n\techo hi\n");

    let (asset, diags) = compile_file(d, "main.md");
    assert_eq!(codes(&diags), ["include.yaml_fallback"], "{diags:?}");
    assert_eq!(
        types(&asset.ast),
        [
            "heading",
            "heading",
            "paragraph",
            "heading",
            "heading",
            "paragraph",
            "table",
            "table",
            "definition_list",
            "fenced:yaml",
            "fenced:mermaid",
            "fenced:rust",
            "fenced:text",
            "fenced:make"
        ]
    );
    // Heading alignment: one.md's `#` goes under `# Book` (h2), its `##` to h3;
    // two.md is included under `## Detail` of one.md (h3 there) -> h4, then
    // shifted with one.md (+1) -> h4 overall? two.md's h1 -> h3 in one.md -> h4 in main.
    let levels: Vec<u64> = asset
        .ast
        .iter()
        .filter(|n| n["t"] == "heading")
        .map(|n| n["level"].as_u64().unwrap())
        .collect();
    assert_eq!(levels, [1, 2, 3, 4]);
    // Included nodes carry no ranges from their own file.
    assert!(asset.ast[1].get("range").is_none());
    assert!(asset.ast[0].get("range").is_some());
    // Frontmatter of included Markdown is dropped.
    assert!(asset.meta.is_none());
    // CSV with `;` delimiter and a header row.
    assert_eq!(asset.ast[6]["headers"][1]["children"][0]["text"], "gain");
    assert_eq!(asset.ast[6]["rows"][0][0]["children"][0]["text"], "LNA");
    // YAML mapping -> definition list.
    assert_eq!(asset.ast[8]["items"][0]["children"][0]["text"], "name");
    // Code: selected lines, pass-through attrs, id.
    let code = &asset.ast[11];
    assert_eq!(code["raw"], "fn a() {}\nfn b() {}");
    assert_eq!(code["attrs"]["title"], "lib.rs");
    assert_eq!(code["attrs"]["linenos"], true);
    assert!(code["attrs"].get("src").is_none());
    assert_eq!(code["id"], "snip");

    let out = render(&asset, Target::Html);
    assert!(out.body.contains("<h2 id=\"one\">One</h2>"));
    assert!(out.body.contains("<figure id=\"snip\" class=\"mp-code mp-code-linenos\" data-lang=\"rust\">\n<figcaption class=\"mp-code-title\">lib.rs</figcaption>"));
    assert!(out.body.contains("plain &lt;text&gt;"));
    let out = render(&asset, Target::Typst);
    assert!(out.body.contains("== One"));
    assert!(out.body.contains("#table("), "{}", out.body);
}

#[test]
fn circular_include_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    write(d, "a.md", "# A\n\n:::include {src=b.md}\n:::\n");
    write(d, "b.md", "B text\n\n:::include {src=a.md}\n:::\n");
    let (asset, diags) = compile_file(d, "a.md");
    assert_eq!(codes(&diags), ["include.circular"]);
    assert!(
        diags[0].message.contains("a.md -> b.md -> a.md"),
        "{}",
        diags[0].message
    );
    assert_eq!(types(&asset.ast), ["heading", "paragraph"]);

    // Self include.
    write(d, "self.md", ":::include {src=self.md}\n:::\n");
    let (_, diags) = compile_file(d, "self.md");
    assert_eq!(codes(&diags), ["include.circular"]);

    // Strict mode fails the compile.
    let src = fs::read_to_string(d.join("a.md")).unwrap();
    let reg = ExpandRegistry::new().with(IncludePlugin::new().strict(true));
    let opts = ExpandOptions::new().with_source_path(d.join("a.md"));
    let mut parsed = markplus_core::parse_document(&src).unwrap();
    let err = reg.expand(&mut parsed, &opts).unwrap_err();
    assert!(
        err.to_string()
            .contains("plugin `include` failed: b.md:3:1: circular include"),
        "{err}"
    );
}

#[test]
fn sandbox_rejects_escapes_and_reports_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let outside = tmp.path().join("secret.md");
    fs::write(&outside, "secret").unwrap();
    let d = tmp.path().join("site");
    write(
        &d,
        "main.md",
        ":::include {src=\"../secret.md\"}\n:::\n\n:::include {src=missing.md}\n:::\n\n:::include\n:::\n\n:::include {src=big.md}\n:::\n\n:::include {src=sub}\n:::\n\n:::include {src=bad.json}\n:::\n\n:::include {src=bad.csv}\n:::\n\nkept\n",
    );
    write(&d, "big.md", &"x".repeat(64));
    write(&d, "sub/keep.md", "x");
    write(&d, "bad.json", "{oops");
    write(&d, "bad.csv", "a,b\n1,2,3\n");
    let src = fs::read_to_string(d.join("main.md")).unwrap();
    let reg = ExpandRegistry::new().with(IncludePlugin::new().max_file_size(10));
    let opts = ExpandOptions::new().with_source_path(d.join("main.md"));
    let (asset, diags) = compile_with(&src, &reg, &opts);
    let c = codes(&diags);
    assert_eq!(
        &c[..6],
        [
            "include.outside_root",
            "include.missing_file",
            "include.missing_src",
            "include.too_large",
            "include.read_error",
            "include.parse_error",
        ],
        "{diags:?}"
    );
    assert!(
        diags
            .iter()
            .all(|d| !d.message.contains(&*tmp.path().to_string_lossy()))
    );
    assert_eq!(types(&asset.ast).last().unwrap(), "paragraph");

    // An explicit root wider than the document's directory allows `..`.
    let reg = ExpandRegistry::new().with(IncludePlugin::new().with_root(tmp.path()));
    let (asset, diags) = compile_with(":::include {src=\"../secret.md\"}\n:::\n", &reg, &opts);
    assert!(diags.is_empty(), "{diags:?}");
    assert_eq!(asset.ast[0]["children"][0]["text"], "secret");

    // A root that does not exist is an error.
    let reg = ExpandRegistry::new().with(IncludePlugin::new().with_root(tmp.path().join("nope")));
    let mut parsed = markplus_core::parse_document("x").unwrap();
    assert!(reg.expand(&mut parsed, &opts).is_err());
}

#[test]
fn heading_options_depth_and_nested_diagnostics() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    write(d, "part.md", "### Part\n\n:::broken\n");
    write(
        d,
        "main.md",
        "## Top\n\n:::include {src=part.md}\n:::\n\n:::include {src=part.md shift=-1}\n:::\n\n:::include {src=part.md align=false}\n:::\n",
    );
    let (asset, diags) = compile_file(d, "main.md");
    let levels: Vec<u64> = asset
        .ast
        .iter()
        .filter(|n| n["t"] == "heading")
        .map(|n| n["level"].as_u64().unwrap())
        .collect();
    assert_eq!(levels, [2, 3, 2, 3]);
    assert!(
        codes(&diags)
            .iter()
            .all(|c| c == "include.directive.unclosed"),
        "{diags:?}"
    );
    assert!(diags[0].message.starts_with("part.md:3:1: "));
    assert!(diags[0].range.is_none());

    // No heading before the directive: no shift.
    write(d, "plain.md", ":::include {src=part.md}\n:::\n");
    let (asset, _) = compile_file(d, "plain.md");
    assert_eq!(asset.ast[0]["level"], 3);

    // Global alignment off.
    let src = fs::read_to_string(d.join("main.md")).unwrap();
    let reg = ExpandRegistry::new().with(IncludePlugin::new().align_headings(false));
    let opts = ExpandOptions::new().with_source_path(d.join("main.md"));
    let (asset, _) = compile_with(&src, &reg, &opts);
    assert_eq!(asset.ast[1]["level"], 3);

    // Depth limit.
    write(d, "d1.md", ":::include {src=d2.md}\n:::\n");
    write(d, "d2.md", "deep\n");
    let opts = ExpandOptions::new()
        .with_source_path(d.join("plain.md"))
        .with_max_include_depth(1);
    let (_, diags) = compile_with(":::include {src=d1.md}\n:::\n", &reg, &opts);
    assert_eq!(codes(&diags), ["include.max_depth"]);
}

#[test]
fn problems_in_included_files_name_the_file_and_line() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    write(d, "main.md", "# M\n\n:::include {src=sub/a.md}\n:::\n");
    write(
        d,
        "sub/a.md",
        "---\ntitle: A\n---\nText\n\n:::include {src=b.md}\n:::\n\n:::include {src=gone1.md}\n:::\n",
    );
    write(d, "sub/b.md", ":::include {src=gone2.md}\n:::\n");
    let (asset, diags) = compile_file(d, "main.md");
    let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(messages[0].starts_with("sub/b.md:1:1: cannot include `gone2.md`"));
    // Back in `a.md`, with its frontmatter counted.
    assert!(messages[1].starts_with("sub/a.md:9:1: cannot include `gone1.md`"));
    assert!(diags.iter().all(|d| d.range.is_none()));
    assert!(asset.ast[1].get("range").is_none());
}

#[test]
fn multiplying_includes_stop_at_the_total_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    // Every file includes the next one ten times: 10^12 copies without a limit.
    let ten = |next: usize| format!(":::include {{src=f{next}.md}}\n:::\n\n").repeat(10);
    for i in 1..12 {
        write(d, &format!("f{i}.md"), &format!("x\n\n{}", ten(i + 1)));
    }
    write(d, "f12.md", "last\n");
    let src = format!("{}After\n", ten(1));
    let opts = ExpandOptions::new().with_root_dir(d);
    let run = |plugin| compile_with(&src, &ExpandRegistry::new().with(plugin), &opts);

    let (asset, diags) = run(IncludePlugin::new().max_includes(100));
    assert_eq!(codes(&diags), ["include.too_many"], "one warning for all");
    assert!(diags[0].message.contains("includes 100 files"), "{diags:?}");
    // One block per included file, and the document's own last line.
    assert_eq!(asset.ast.len(), 101);

    let (asset, diags) = run(IncludePlugin::new().max_total_size(3000));
    assert_eq!(codes(&diags), ["include.too_large"]);
    assert!(asset.ast.len() > 5 && asset.ast.len() < 1000);

    // The defaults stop it too.
    let (_, diags) = run(IncludePlugin::new());
    assert_eq!(codes(&diags), ["include.too_many"]);
}

#[test]
fn includes_inside_containers_and_toc_sees_them() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    write(d, "inner.md", "# Inner\n");
    write(
        d,
        "main.md",
        "# Main\n\n::::tabs\n:::tab {title=T}\n:::include {src=inner.md}\n:::\n:::\n::::\n\n- item\n\n  :::include {src=inner.md}\n  :::\n",
    );
    let reg = markplus::plugins::default_expand_plugins();
    assert_eq!(reg.names().first(), Some(&"include"));
    assert_eq!(reg.names().last(), Some(&"toc"));
    let (asset, diags) = compile_file(d, "main.md");
    assert!(diags.is_empty(), "{diags:?}");
    let toc = asset.plugin_data.as_ref().unwrap()["toc"]
        .as_array()
        .unwrap()
        .clone();
    let slugs: Vec<&str> = toc.iter().map(|e| e["slug"].as_str().unwrap()).collect();
    assert_eq!(slugs, ["main", "inner", "inner-1"]);
    let html = render(&asset, Target::Html).body;
    assert!(html.contains("<h2 id=\"inner\">Inner</h2>"), "{html}");
    assert!(html.contains("<h2 id=\"inner-1\">Inner</h2>"));

    // No source path: relative to the root dir.
    let reg = ExpandRegistry::new()
        .with(IncludePlugin::new())
        .with(TocExpandPlugin::new());
    let opts = ExpandOptions::new().with_root_dir(d);
    let (asset, _) = compile_with(":::include {src=inner.md}\n:::\n", &reg, &opts);
    assert_eq!(asset.ast[0]["t"], "heading");
}

#[test]
fn image_paths_in_included_files_are_relative_to_the_main_document() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    write(
        d,
        "book/main.md",
        "![main](cover.png)\n\n:::include {src=chapters/one.md}\n:::\n",
    );
    write(
        d,
        "book/chapters/one.md",
        "![one](./fig.png) ![web](https://x.org/a.png) ![abs](/a.png)\n\n:::include {src=../../shared/part.md}\n:::\n",
    );
    write(d, "shared/part.md", "![part](img/p.png)\n");
    let (asset, diags) = compile_file(d, "book/main.md");
    assert!(diags.is_empty(), "{diags:?}");
    let mut srcs = Vec::new();
    collect_srcs(&asset.ast, &mut srcs);
    assert_eq!(
        srcs,
        [
            "cover.png",
            "chapters/fig.png",
            "https://x.org/a.png",
            "/a.png",
            "../shared/img/p.png"
        ]
    );
}

fn collect_srcs(nodes: &[Value], out: &mut Vec<String>) {
    for n in nodes {
        if n["t"] == "image" {
            out.push(n["src"].as_str().unwrap().to_string());
        }
        if let Some(kids) = n.get("children").and_then(Value::as_array) {
            collect_srcs(kids, out);
        }
    }
}
