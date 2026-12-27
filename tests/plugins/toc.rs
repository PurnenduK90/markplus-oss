use crate::common::*;
use serde_json::json;

const DOC: &str = "# Intro\n\n:::toc {title=\"On this page\" depth=2}\n:::\n\n## Setup {#custom}\n\n### Deep\n\n## Setup\n\n:::callout\n## Setup\n:::\n";

#[test]
fn toc_plugin_data_matches_rendered_heading_ids() {
    let (asset, _) = compile(DOC);
    let toc = &asset.plugin_data.as_ref().unwrap()["toc"];
    assert_eq!(
        toc,
        &json!([
            { "level": 1, "text": "Intro", "slug": "intro" },
            { "level": 2, "text": "Setup", "slug": "custom" },
            { "level": 3, "text": "Deep", "slug": "deep" },
            { "level": 2, "text": "Setup", "slug": "setup" },
            { "level": 2, "text": "Setup", "slug": "setup-1" },
        ])
    );
    let out = render(&asset, markplus_render::Target::Html);
    for e in toc.as_array().unwrap() {
        let id = format!("id=\"{}\"", e["slug"].as_str().unwrap());
        assert!(out.body.contains(&id), "missing {id} in {}", out.body);
    }
    // The directive lists entries up to depth 2, nested by level.
    assert!(out.body.starts_with("<h1 id=\"intro\">Intro</h1>\n<nav class=\"mp-toc\" aria-label=\"On this page\">\n<p class=\"mp-toc-title\">On this page</p>\n<ol>\n<li><a href=\"#intro\">Intro</a>\n<ol>\n<li><a href=\"#custom\">Setup</a></li>\n<li><a href=\"#setup\">Setup</a></li>\n<li><a href=\"#setup-1\">Setup</a></li>\n</ol>\n</li>\n</ol>\n</nav>\n"), "{}", out.body);
    assert!(!out.body.contains("href=\"#deep\""));

    let out = render(&asset, markplus_render::Target::Typst);
    assert!(
        out.body
            .contains("#outline(title: [On this page], depth: 2)\n"),
        "{}",
        out.body
    );
}

#[test]
fn toc_levels_filter_and_untitled_directive() {
    use markplus::plugins::TocCorePlugin;
    use markplus_core::{CompileOptions, CorePluginRegistry};
    let reg = CorePluginRegistry::new().with(TocCorePlugin::new().levels(2, 2));
    let (asset, _) = compile_with(DOC, &reg, &CompileOptions::default());
    let toc = asset.plugin_data.as_ref().unwrap()["toc"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(toc.len(), 3);
    assert!(toc.iter().all(|e| e["level"] == 2));

    let out = html(":::toc\n:::\n");
    assert_eq!(
        out.body,
        "<nav class=\"mp-toc\" aria-label=\"Contents\">\n</nav>\n"
    );
    let out = typst(":::toc {depth=x}\n:::\n");
    assert_eq!(out.body, "#outline(title: none, depth: 3)\n\n");
}
