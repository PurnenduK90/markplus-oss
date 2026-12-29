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
//! Each file holds one plugin with all its parts, and a function `plugin()`
//! that returns them as one [`Plugin`]:
//!
//! - an expand part ([`ExpandPlugin`](crate::expand::ExpandPlugin)), which
//!   changes the AST after parsing;
//! - render parts ([`RenderPlugin`]), which write a block as HTML and Typst.
//!
//! [`Pipeline`](crate::Pipeline) registers all of [`default_plugins`]. Use
//! this module to pick plugins yourself, or to run the steps yourself.
//!
//! | Plugin | Expand part | Render parts |
//! |---|---|---|
//! | [`callout`] | [`CalloutExpandPlugin`] | [`CalloutPlugin`] (`:::callout`) |
//! | [`align`] | — | [`AlignPlugin`] (`:::align`) |
//! | [`video`] | — | [`VideoPlugin`] (`:::video`) |
//! | [`tabs`] | — | [`TabsPlugin`], [`TabPlugin`] |
//! | [`columns`] | — | [`ColumnsPlugin`], [`ColPlugin`] |
//! | [`code`] | — | [`CodePlugin`] (one per fence language) |
//! | [`toc`] | [`TocExpandPlugin`] | [`TocPlugin`] (`:::toc`) |
//! | [`inline_style`] | — | [`InlineStylePlugin`] (11 widgets) |
//! | [`tooltip`] | — | [`TooltipPlugin`] |
//! | [`mermaid`] | [`MermaidExpandPlugin`] | [`MermaidPlugin`] |
//! | [`wavedrom`] | `WavedromExpandPlugin` (native) | [`WavedromPlugin`] |
//! | `include` | `IncludePlugin` (native) | — |
//!
//! There are no features to choose: every build has every plugin. On
//! `wasm32`, `include` (it reads files) and the built-in SVG renderers are
//! left out, so diagrams are emitted as source for a script on the page.
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use markplus::expand::{ExpandOptions, ExpandRegistry};
//! use markplus::plugins;
//! use markplus::render::{RenderEngine, SiteAsset, Target};
//!
//! let mut asset = markplus::core::parse_document(":::callout {kind=tip}\nUse `cargo`.\n:::\n")?;
//! let mut expand = ExpandRegistry::new();
//! plugins::register_default_expand_plugins(&mut expand);
//! expand.expand(&mut asset, &ExpandOptions::default())?;
//!
//! let engine = plugins::register_default_render_plugins(RenderEngine::builder())
//!     .build_with_templates(Default::default())?;
//! let asset = SiteAsset::from_json_value(serde_json::to_value(&asset)?)?;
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

use crate::Plugin;
use crate::expand::ExpandRegistry;
use markplus_render::{RenderEngineBuilder, RenderPlugin};

pub use align::AlignPlugin;
pub use callout::{CalloutExpandPlugin, CalloutPlugin};
pub use code::{CodePlugin, code_plugins, code_plugins_for};
pub use columns::{ColPlugin, ColumnsPlugin};
#[cfg(not(target_arch = "wasm32"))]
pub use include::IncludePlugin;
pub use inline_style::{InlineStyle, InlineStylePlugin, inline_style_plugins};
pub use mermaid::{MermaidExpandPlugin, MermaidPlugin, MermaidRenderer};
pub use tabs::{TabPlugin, TabsPlugin};
pub use toc::{TocExpandPlugin, TocPlugin};
pub use tooltip::TooltipPlugin;
pub use video::VideoPlugin;
#[cfg(not(target_arch = "wasm32"))]
pub use wavedrom::WavedromExpandPlugin;
pub use wavedrom::WavedromPlugin;

/// Every built-in plugin, one [`Plugin`] each. This is the only list of them.
///
/// The expand parts run in this order: `include` first, so the others see
/// the files it adds, and `toc` last, so it sees every heading. On `wasm32`,
/// `include` is left out, and `mermaid` and `wavedrom` only have their
/// render part.
pub fn default_plugins() -> Vec<Plugin> {
    vec![
        #[cfg(not(target_arch = "wasm32"))]
        include::plugin(),
        callout::plugin(),
        tabs::plugin(),
        columns::plugin(),
        align::plugin(),
        video::plugin(),
        code::plugin(),
        inline_style::plugin(),
        tooltip::plugin(),
        mermaid::plugin(),
        wavedrom::plugin(),
        toc::plugin(),
    ]
}

/// Register the expand parts of [`default_plugins`] on `registry`, in that
/// order. One already registered under the same name is replaced, in place.
pub fn register_default_expand_plugins(registry: &mut ExpandRegistry) -> &mut ExpandRegistry {
    for plugin in default_plugins() {
        for part in plugin.expand_parts() {
            registry.register_shared(Arc::clone(part));
        }
    }
    registry
}

/// A new [`ExpandRegistry`] holding [`register_default_expand_plugins`].
pub fn default_expand_plugins() -> ExpandRegistry {
    let mut registry = ExpandRegistry::new();
    register_default_expand_plugins(&mut registry);
    registry
}

/// The render parts of [`default_plugins`].
pub fn default_render_plugins() -> Vec<Arc<dyn RenderPlugin>> {
    default_plugins()
        .iter()
        .flat_map(|plugin| plugin.render_parts().iter().cloned())
        .collect()
}

/// Register [`default_render_plugins`] on a render engine builder.
pub fn register_default_render_plugins(builder: RenderEngineBuilder) -> RenderEngineBuilder {
    builder.with_plugins(default_render_plugins())
}
