use crate::common::*;

#[test]
fn callout_directive_html_and_typst() {
    let md = ":::callout {kind=warning title=\"Limits <5V>\" #lim .x}\nStay **below** 5 V.\n:::\n";
    let (asset, diags) = compile(md);
    assert!(diags.is_empty(), "{diags:?}");
    let data = &asset.ast[0]["data"];
    assert_eq!(data["kind"], "warning");
    assert_eq!(data["title"], "Limits <5V>");
    assert_eq!(data["collapsible"], false);

    let out = render(&asset, markplus_render::Target::Html);
    assert!(out.body.starts_with(
        "<aside id=\"lim\" class=\"mp-callout mp-callout-warning x\" role=\"note\" data-kind=\"warning\">\n<p class=\"mp-callout-title\">Limits &lt;5V&gt;</p>\n<div class=\"mp-callout-body\">\n<p>Stay <strong>below</strong> 5 V.</p>\n"
    ), "{}", out.body);
    assert!(out.body.ends_with("</div>\n</aside>\n"));
    assert_eq!(out.assets.css.len(), 1);
    assert!(out.assets.css[0].contains(".mp-callout-warning"));

    let out = render(&asset, markplus_render::Target::Typst);
    assert!(
        out.body
            .starts_with("#mp-callout(kind: \"warning\", title: \"Limits <5V>\")[\n"),
        "{}",
        out.body
    );
    assert!(out.body.contains("#strong[below]"));
    assert!(out.assets.preamble[0].contains("#let mp-callout("));
}

#[test]
fn shorthand_alerts_and_collapsible() {
    let md = ":::tip {open=false}\nHidden\n:::\n\n> [!CAUTION]\n> Hot\n\n:::important {open}\nShown\n:::\n";
    let out = html(md);
    assert!(out.body.contains(
        "<details class=\"mp-callout mp-callout-tip\" data-kind=\"tip\">\n<summary class=\"mp-callout-title\">Tip</summary>"
    ), "{}", out.body);
    assert!(
        out.body
            .contains("class=\"mp-callout mp-callout-caution\" role=\"note\"")
    );
    assert!(
        out.body
            .contains("<p class=\"mp-callout-title\">Caution</p>")
    );
    assert!(out.body.contains("data-kind=\"important\" open>"));

    let out = typst(md);
    assert!(
        out.body
            .contains("#mp-callout(kind: \"tip\", title: \"Tip\")[\nHidden")
    );
    assert!(
        out.body
            .contains("#mp-callout(kind: \"caution\", title: \"Caution\")[")
    );
}

#[test]
fn unknown_kind_warns_and_falls_back() {
    let (asset, diags) = compile(":::callout {kind=shout}\nx\n:::\n");
    assert_eq!(codes(&diags), ["callout.unknown_kind"]);
    assert!(diags[0].range.is_some());
    assert_eq!(asset.ast[0]["data"]["kind"], "note");
    let (_, diags) = compile(":::callout {kind=3}\nx\n:::\n");
    assert_eq!(codes(&diags), ["callout.unknown_kind"]);
}

#[test]
fn render_without_core_plugin_and_alert_conversion_off() {
    use markplus::plugins::CalloutCorePlugin;
    use markplus_core::{CompileOptions, CorePluginRegistry};
    // No core plugin: the render half reads attrs directly.
    let (asset, _) = compile_with(
        ":::callout {kind=tip open}\nx\n:::\n",
        &CorePluginRegistry::new(),
        &CompileOptions::default(),
    );
    let out = render(&asset, markplus_render::Target::Html);
    assert!(
        out.body
            .starts_with("<details class=\"mp-callout mp-callout-tip\" data-kind=\"tip\" open>")
    );

    let reg = CorePluginRegistry::new().with(CalloutCorePlugin::new().convert_alerts(false));
    let (asset, _) = compile_with("> [!NOTE]\n> x\n", &reg, &CompileOptions::default());
    assert_eq!(asset.ast[0]["t"], "blockquote");
}
