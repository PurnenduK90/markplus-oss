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

//! The built-in plugins.
//!
//! Each plugin has up to two halves:
//!
//! - a [`CorePlugin`](markplus_core::CorePlugin), which runs after parsing and
//!   enriches or rewrites the AST, e.g. `include` splicing, `toc` data,
//!   Mermaid SVG; registered on a [`CorePluginRegistry`];
//! - a [`RenderPlugin`] with one HTML and one Typst set, registered on a
//!   `markplus_render` engine.
//!
//! [`Pipeline`](crate::Pipeline) registers all of them. Use this module to
//! pick plugins yourself, or to build a pipeline from the two crates.
//!
//! | Plugin | Core half | Render half |
//! |---|---|---|
//! | [`callout`] | [`CalloutCorePlugin`] | [`CalloutPlugin`] (`:::callout`) |
//! | [`align`] | — | [`AlignPlugin`] (`:::align`) |
//! | [`video`] | — | [`VideoPlugin`] (`:::video`) |
//! | [`tabs`] | — | [`TabsPlugin`], [`TabPlugin`] |
//! | [`columns`] | — | [`ColumnsPlugin`], [`ColPlugin`] |
//! | [`code`] | — | [`CodePlugin`] (one per fence language) |
//! | [`toc`] | [`TocCorePlugin`] | [`TocPlugin`] (`:::toc`) |
//! | [`inline_style`] | — | [`InlineStylePlugin`] (11 widgets) |
//! | [`tooltip`] | — | [`TooltipPlugin`] |
//! | [`mermaid`] | [`MermaidCorePlugin`] | [`MermaidPlugin`] |
//! | [`wavedrom`] | `WavedromCorePlugin` (native) | [`WavedromPlugin`] |
//! | `include` | `IncludePlugin` (native) | — |
//!
//! There are no features to choose: every build has every plugin. On
//! `wasm32`, `include` (it reads files) and the built-in SVG renderers are
//! left out, so diagrams are emitted as source for a script on the page.
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use markplus::core::{CompileOptions, CorePluginRegistry, parse_document_with};
//! use markplus::plugins;
//! use markplus::render::{RenderEngine, SiteAsset, Target};
//!
//! let mut core = CorePluginRegistry::new();
//! plugins::register_default_core_plugins(&mut core);
//! let parsed = parse_document_with(
//!     ":::callout {kind=tip}\nUse `cargo`.\n:::\n",
//!     &core,
//!     &CompileOptions::default(),
//! )?;
//!
//! let engine = plugins::register_default_render_plugins(RenderEngine::builder())
//!     .build_with_templates(Default::default())?;
//! let asset = SiteAsset::from_json_value(serde_json::to_value(&parsed)?)?;
//! let html = engine.render_body(&asset, Target::Html)?;
//! assert!(html.body.contains("mp-callout-tip"));
//! # Ok(())
//! # }
//! ```

pub mod align;
pub mod callout;
pub mod code;
pub mod columns;
pub mod css;
#[cfg(not(target_arch = "wasm32"))]
pub mod include;
pub mod inline_style;
pub mod mermaid;
pub mod tabs;
pub mod toc;
pub mod tooltip;
mod util;
pub mod video;
pub mod wavedrom;

use std::sync::Arc;

use markplus_core::CorePluginRegistry;
use markplus_render::{RenderEngineBuilder, RenderPlugin};

pub use align::AlignPlugin;
pub use callout::{CalloutCorePlugin, CalloutPlugin};
pub use code::{CodePlugin, code_plugins, code_plugins_for};
pub use columns::{ColPlugin, ColumnsPlugin};
#[cfg(not(target_arch = "wasm32"))]
pub use include::IncludePlugin;
pub use inline_style::{InlineStyle, InlineStylePlugin, inline_style_plugins};
pub use mermaid::{MermaidCorePlugin, MermaidPlugin, MermaidRenderer};
pub use tabs::{TabPlugin, TabsPlugin};
pub use toc::{TocCorePlugin, TocPlugin};
pub use tooltip::TooltipPlugin;
pub use video::VideoPlugin;
#[cfg(not(target_arch = "wasm32"))]
pub use wavedrom::WavedromCorePlugin;
pub use wavedrom::WavedromPlugin;

/// Register the default core plugins on `registry`, in execution order:
///
/// 1. `include` (native; default settings: sandboxed to
///    `CompileOptions::root_dir` or the document's directory);
/// 2. `callout`;
/// 3. `mermaid` with the built-in SVG renderer (native);
/// 4. `wavedrom` (native);
/// 5. `toc` last, so it sees included headings.
///
/// A plugin already registered under the same name is replaced (the
/// registry keeps its position).
pub fn register_default_core_plugins(registry: &mut CorePluginRegistry) -> &mut CorePluginRegistry {
    #[cfg(not(target_arch = "wasm32"))]
    registry.register(IncludePlugin::new());
    registry.register(CalloutCorePlugin::new());
    #[cfg(not(target_arch = "wasm32"))]
    registry.register(MermaidCorePlugin::new());
    #[cfg(not(target_arch = "wasm32"))]
    registry.register(WavedromCorePlugin);
    registry.register(TocCorePlugin::new());
    registry
}

/// A new [`CorePluginRegistry`] holding [`register_default_core_plugins`].
pub fn default_core_plugins() -> CorePluginRegistry {
    let mut registry = CorePluginRegistry::new();
    register_default_core_plugins(&mut registry);
    registry
}

/// Every built-in render plugin: callout, tabs/tab, columns/col, align, video,
/// code (one per [`code::DEFAULT_CODE_LANGUAGES`] entry), toc, the eleven
/// inline-style widgets, tooltip, mermaid and wavedrom.
pub fn default_render_plugins() -> Vec<Arc<dyn RenderPlugin>> {
    let mut plugins: Vec<Arc<dyn RenderPlugin>> = vec![
        Arc::new(CalloutPlugin),
        Arc::new(TabsPlugin),
        Arc::new(TabPlugin),
        Arc::new(ColumnsPlugin),
        Arc::new(ColPlugin),
        Arc::new(AlignPlugin),
        Arc::new(VideoPlugin),
        Arc::new(TocPlugin),
        Arc::new(TooltipPlugin),
        Arc::new(MermaidPlugin),
        Arc::new(WavedromPlugin),
    ];
    plugins.extend(code_plugins());
    plugins.extend(inline_style_plugins());
    plugins
}

/// Register [`default_render_plugins`] on a render engine builder.
pub fn register_default_render_plugins(builder: RenderEngineBuilder) -> RenderEngineBuilder {
    builder.with_plugins(default_render_plugins())
}
