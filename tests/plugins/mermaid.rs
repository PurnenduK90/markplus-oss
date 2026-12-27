use crate::common::*;
use markplus::plugins::MermaidCorePlugin;
use markplus_core::{CompileOptions, CorePluginRegistry};
use markplus_render::Target;

const DIAGRAM: &str = ":::mermaid\ngraph LR\n  A[\"a <b>\"] --> B\n:::\n";

#[test]
fn markup_mode_without_svg() {
    // In WASM: no core plugin, the client renders `<pre class="mermaid">`.
    let (asset, _) = compile_with(
        DIAGRAM,
        &CorePluginRegistry::new(),
        &CompileOptions::default(),
    );
    let out = render(&asset, Target::Html);
    assert_eq!(
        out.body,
        "<pre class=\"mermaid\">graph LR\n  A[&quot;a &lt;b&gt;&quot;] --&gt; B</pre>\n"
    );
    let out = render(&asset, Target::Typst);
    assert_eq!(
        out.body,
        "#mp-mermaid-src(\"graph LR\\n  A[\\\"a <b>\\\"] --> B\")\n\n"
    );
    assert!(out.assets.preamble[0].contains("#let mp-mermaid-src(src)"));
}

#[test]
fn custom_renderer_hook_and_failures() {
    let reg = CorePluginRegistry::new().with(MermaidCorePlugin::with_renderer(|src| {
        if src.contains("fail") {
            Err("bad diagram".into())
        } else {
            Ok("<svg xmlns=\"http://www.w3.org/2000/svg\"><text>ok</text></svg>".into())
        }
    }));
    let md = format!(
        "{DIAGRAM}\n:::mermaid\nfail\n:::\n\n:::mermaid\n:::\n\n::::callout\n:::mermaid\nnested\n:::\n::::\n"
    );
    let (asset, diags) = compile_with(&md, &reg, &CompileOptions::default());
    assert_eq!(
        codes(&diags),
        ["mermaid.render_failed", "mermaid.empty_diagram"]
    );
    assert!(diags[0].message.contains("bad diagram"));
    assert!(
        asset.ast[0]["data"]["svg"]
            .as_str()
            .unwrap()
            .starts_with("<svg")
    );
    assert!(asset.ast[1].get("data").is_none());
    assert!(asset.ast[3]["children"][0]["data"]["svg"].is_string());

    let out = render(&asset, Target::Html);
    assert!(out.body.starts_with("<figure class=\"mp-mermaid\">\n<svg xmlns=\"http://www.w3.org/2000/svg\"><text>ok</text></svg>\n</figure>\n<pre class=\"mermaid\">fail</pre>\n"), "{}", out.body);
    let out = render(&asset, Target::Typst);
    assert!(out.body.starts_with(
        "#figure(image(bytes(\"<svg xmlns=\\\"http://www.w3.org/2000/svg\\\"><text>ok</text></svg>\"), format: \"svg\"))\n\n"
    ), "{}", out.body);

    // Existing SVG is kept unless overwrite is set.
    let mut asset2 = markplus_core::parse_document(DIAGRAM).unwrap();
    asset2.ast[0]["data"] = serde_json::json!({ "svg": "<svg>old</svg>" });
    let keep = CorePluginRegistry::new().with(MermaidCorePlugin::with_renderer(|_| {
        Ok("<svg>new</svg>".into())
    }));
    let mut a = asset2.clone();
    markplus_core::apply_core_plugins(&mut a, &keep, &CompileOptions::default()).unwrap();
    assert_eq!(a.ast[0]["data"]["svg"], "<svg>old</svg>");
    let over = CorePluginRegistry::new()
        .with(MermaidCorePlugin::with_renderer(|_| Ok("<svg>new</svg>".into())).overwrite(true));
    markplus_core::apply_core_plugins(&mut asset2, &over, &CompileOptions::default()).unwrap();
    assert_eq!(asset2.ast[0]["data"]["svg"], "<svg>new</svg>");
}

#[test]
fn unsafe_svg_is_not_inlined() {
    let reg = CorePluginRegistry::new().with(MermaidCorePlugin::with_renderer(|_| {
        Ok("<svg onload=\"alert(1)\"></svg>".into())
    }));
    let (asset, _) = compile_with(DIAGRAM, &reg, &CompileOptions::default());
    let out = render(&asset, Target::Html);
    assert!(out.body.starts_with("<pre class=\"mermaid\">"));
    assert!(!out.body.contains("onload"));
}

#[test]
fn builtin_svg_renderer() {
    let (asset, diags) = compile(":::mermaid\ngraph TD\n  Start --> Stop\n:::\n");
    assert!(diags.is_empty(), "{diags:?}");
    let svg = asset.ast[0]["data"]["svg"].as_str().unwrap();
    assert!(svg.contains("<svg"), "{svg}");
    assert!(svg.contains("Start") && svg.contains("Stop"));
    assert!(markplus::plugins::mermaid::is_safe_svg(svg));
    let out = render(&asset, Target::Html);
    assert!(
        out.body.starts_with("<figure class=\"mp-mermaid\">\n<"),
        "{}",
        &out.body[..80.min(out.body.len())]
    );
    let out = render(&asset, Target::Typst);
    assert!(out.body.starts_with("#figure(image(bytes(\""));

    // Garbage input must not panic (an error or a best-effort SVG are both fine).
    let _ = markplus::plugins::mermaid::render_svg("this is not mermaid ((");
    let _ = MermaidCorePlugin::default();
}

#[test]
fn code_fence_form_still_renders() {
    let registry = CorePluginRegistry::new();
    let body = |md: &str| {
        let (asset, _) = compile_with(md, &registry, &CompileOptions::default());
        render(&asset, Target::Html).body
    };
    assert_eq!(body("```mermaid\nx\n```\n"), body(":::mermaid\nx\n:::\n"));
}
