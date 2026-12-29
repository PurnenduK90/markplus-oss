use markplus::expand::{ExpandOptions, ExpandRegistry};
use markplus_core::{Diagnostic, parse_document_with_mode};
use markplus_render::{RenderEngine, RenderedBody, SiteAsset, Target};

/// Compile `md` with `registry` and `options`; return the render-side asset
/// and the diagnostics.
pub fn compile_with(
    md: &str,
    registry: &ExpandRegistry,
    options: &ExpandOptions,
) -> (SiteAsset, Vec<Diagnostic>) {
    let mut out = parse_document_with_mode(md, options.parse_mode).expect("document parses");
    let warnings = registry
        .expand(&mut out.asset, options)
        .expect("plugins succeed");
    out.diagnostics.extend(warnings);
    markplus_core::validate_ast(&out.asset).expect("valid plugin output");
    let value = serde_json::to_value(&out.asset).expect("serializable asset");
    (
        SiteAsset::from_json_value(value).expect("render accepts the asset"),
        out.diagnostics,
    )
}

/// Compile `md` with the default expand plugins.
pub fn compile(md: &str) -> (SiteAsset, Vec<Diagnostic>) {
    compile_with(
        md,
        &markplus::plugins::default_expand_plugins(),
        &ExpandOptions::default(),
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

/// Compile with the default expand plugins and render for `target`.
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
