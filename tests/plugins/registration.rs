use markplus_core::CorePluginRegistry;
use markplus_render::{NodeKind, RenderEngine, Target};

use crate::common::*;

#[test]
fn default_registrations() {
    let mut reg = CorePluginRegistry::new();
    markplus::plugins::register_default_core_plugins(&mut reg);
    let names = reg.names();
    assert!(names.contains(&"callout"));
    assert!(names.contains(&"toc"));
    assert!(names.contains(&"include"));
    assert!(names.contains(&"mermaid"));
    assert!(names.contains(&"wavedrom"));

    let engine = engine();
    let plugins = engine.plugins();
    for (kind, name) in [
        (NodeKind::Directive, "callout"),
        (NodeKind::Directive, "tabs"),
        (NodeKind::Directive, "tab"),
        (NodeKind::Directive, "columns"),
        (NodeKind::Directive, "col"),
        (NodeKind::Directive, "align"),
        (NodeKind::Directive, "video"),
        (NodeKind::Directive, "toc"),
        (NodeKind::Fenced, "rust"),
        (NodeKind::Fenced, ""),
        (NodeKind::Fenced, "mermaid"),
        (NodeKind::Fenced, "wavedrom"),
        (NodeKind::Widget, "tooltip"),
        (NodeKind::Widget, "mark"),
        (NodeKind::Widget, "kbd"),
        (NodeKind::Widget, "badge"),
        (NodeKind::Widget, "color"),
        (NodeKind::Widget, "spoiler"),
        (NodeKind::Widget, "style"),
        (NodeKind::Widget, "sup"),
        (NodeKind::Widget, "sub"),
        (NodeKind::Widget, "del"),
        (NodeKind::Widget, "u"),
        (NodeKind::Widget, "br"),
    ] {
        assert!(plugins.contains(kind, name), "{kind}:{name}");
    }
    assert!(!plugins.contains(NodeKind::Fenced, "mermaid-not"));
}

#[test]
fn individual_plugins_and_asset_dedup() {
    use std::sync::Arc;
    let engine = RenderEngine::builder()
        .with_plugin(Arc::new(markplus::plugins::CalloutPlugin))
        .with_plugin(Arc::new(markplus::plugins::InlineStylePlugin::new(
            markplus::plugins::InlineStyle::Kbd,
        )))
        .build_with_templates(Default::default())
        .unwrap();
    let (asset, _) =
        compile(":::note\n:[a]{kbd} :[b]{kbd} :[c]{badge}\n:::\n\n:::warning\nx\n:::\n");
    let out = engine.render_body(&asset, Target::Html).unwrap();
    // Only kbd is registered: badge falls back to the built-in widget span.
    assert!(
        out.body
            .contains("<span class=\"mp-widget mp-widget-badge\">c</span>")
    );
    // Callout CSS once, inline CSS once.
    assert_eq!(out.assets.css.len(), 2);
}

#[test]
fn full_page_with_default_theme() {
    let (asset, _) = compile("# T\n\n:::callout\nhi\n:::\n");
    let engine = engine();
    let page = engine.render_html_with_theme(&asset, "default").unwrap();
    assert!(page.contains(".mp-callout"), "plugin CSS reaches the page");
    let page = engine.render_typst_with_theme(&asset, "default").unwrap();
    assert!(
        page.contains("#let mp-callout("),
        "plugin preamble reaches the page"
    );
}
