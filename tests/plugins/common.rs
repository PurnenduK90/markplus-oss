use markplus_core::{
    CompileOptions, CorePluginRegistry, Diagnostic, parse_document_with_plugins_and_diagnostics,
};
use markplus_render::{RenderEngine, RenderedBody, SiteAsset, Target};

/// Compile `md` with `registry` and `options`; return the render-side asset
/// and the diagnostics.
pub fn compile_with(
    md: &str,
    registry: &CorePluginRegistry,
    options: &CompileOptions,
) -> (SiteAsset, Vec<Diagnostic>) {
    let out = parse_document_with_plugins_and_diagnostics(md, registry, options)
        .expect("document compiles");
    markplus_core::validate_plugin_output(&out.asset).expect("valid plugin output");
    let value = serde_json::to_value(&out.asset).expect("serializable asset");
    (
        SiteAsset::from_json_value(value).expect("render accepts the asset"),
        out.diagnostics,
    )
}

/// Compile `md` with the default core plugins.
pub fn compile(md: &str) -> (SiteAsset, Vec<Diagnostic>) {
    compile_with(
        md,
        &markplus::plugins::default_core_plugins(),
        &CompileOptions::default(),
    )
}

pub fn engine() -> RenderEngine {
    markplus::plugins::register_default_render_plugins(RenderEngine::builder())
        .build_with_templates(Default::default())
        .expect("engine builds")
}

pub fn render(asset: &SiteAsset, target: Target) -> RenderedBody {
    engine().render_body(asset, target).expect("renders")
}

/// Compile with the default core plugins and render for `target`.
pub fn render_md(md: &str, target: Target) -> RenderedBody {
    render(&compile(md).0, target)
}

pub fn html(md: &str) -> RenderedBody {
    render_md(md, Target::Html)
}

pub fn typst(md: &str) -> RenderedBody {
    render_md(md, Target::Typst)
}

/// Diagnostic codes.
pub fn codes(diags: &[Diagnostic]) -> Vec<String> {
    diags.iter().map(|d| d.code.clone()).collect()
}
