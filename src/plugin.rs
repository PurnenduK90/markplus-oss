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
//! [`Plugin`]: the parts of one plugin under one name.

use std::fmt;
use std::sync::Arc;

use markplus_render::RenderPlugin;

use crate::expand::ExpandPlugin;

/// A plugin: an expand part, a render part, or both, under one name.
///
/// | Parts | What it does | Example |
/// |---|---|---|
/// | [`expand`](Self::expand) | Replaces its block with blocks that render already knows | `include` |
/// | [`render`](Self::render) | Writes its own block as HTML and Typst | `tabs` |
/// | both | Expand prepares the data in the AST, render writes it | `toc`, `mermaid` |
///
/// ```
/// use markplus::{Pipeline, PipelineOptions, Plugin};
/// use markplus::plugins::{TocExpandPlugin, TocPlugin};
///
/// let toc = Plugin::new("toc")
///     .expand(TocExpandPlugin::new().levels(2, 4))
///     .render(TocPlugin);
/// // Named like a built-in plugin, so it replaces that one.
/// let pipeline = Pipeline::with_options(PipelineOptions::new().with_plugin(toc))?;
/// # assert_eq!(pipeline.plugins().iter().filter(|p| p.name() == "toc").count(), 1);
/// # Ok::<(), markplus::Error>(())
/// ```
///
/// Two plugins are equal when their names and the names of their parts are.
#[derive(Clone)]
pub struct Plugin {
    name: String,
    expand: Vec<Arc<dyn ExpandPlugin>>,
    render: Vec<Arc<dyn RenderPlugin>>,
}

impl Plugin {
    /// A plugin without parts yet.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            expand: Vec::new(),
            render: Vec::new(),
        }
    }

    /// Add a part that runs in the expand step.
    pub fn expand(mut self, part: impl ExpandPlugin + 'static) -> Self {
        self.expand.push(Arc::new(part));
        self
    }

    /// Add a part that renders one kind of node. Call it once per node name,
    /// such as `tabs` and `tab`.
    pub fn render(mut self, part: impl RenderPlugin + 'static) -> Self {
        self.render.push(Arc::new(part));
        self
    }

    /// Add several render parts, such as [`code_plugins`](crate::plugins::code_plugins).
    pub fn render_all(mut self, parts: impl IntoIterator<Item = Arc<dyn RenderPlugin>>) -> Self {
        self.render.extend(parts);
        self
    }

    /// The name that identifies the plugin in a [`Pipeline`](crate::Pipeline).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The expand parts, in the order they run.
    pub fn expand_parts(&self) -> &[Arc<dyn ExpandPlugin>] {
        &self.expand
    }

    /// The render parts.
    pub fn render_parts(&self) -> &[Arc<dyn RenderPlugin>] {
        &self.render
    }
}

impl fmt::Debug for Plugin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let expand: Vec<_> = self.expand.iter().map(|p| p.name()).collect();
        let render: Vec<_> = self
            .render
            .iter()
            .map(|p| format!("{} {}", p.kind(), p.name()))
            .collect();
        f.debug_struct("Plugin")
            .field("name", &self.name)
            .field("expand", &expand)
            .field("render", &render)
            .finish()
    }
}

impl PartialEq for Plugin {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self
                .expand
                .iter()
                .map(|p| p.name())
                .eq(other.expand.iter().map(|p| p.name()))
            && self
                .render
                .iter()
                .map(|p| (p.kind(), p.name()))
                .eq(other.render.iter().map(|p| (p.kind(), p.name())))
    }
}
