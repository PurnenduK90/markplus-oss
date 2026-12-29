//! [`Pipeline`]: Markdown or AST JSON in; AST JSON, canonical Markdown, HTML,
//! Typst or PDF out, with the default plugins and themes registered.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::Plugin;
use crate::expand::{ExpandError, ExpandOptions, ExpandRegistry};
use markplus_core::json::SiteAsset;
use markplus_core::{
    CompileError, Diagnostic, LineIndex, NormalizeOptions, ParseMode, ParseOutput,
};
use markplus_render::{RenderEngine, RenderError, Target};
use serde_json::{Map, Value};

/// HTML theme used when [`PipelineOptions::html_theme`] is not changed.
pub const DEFAULT_HTML_THEME: &str = "paper";
/// Typst/PDF theme used when [`PipelineOptions::pdf_theme`] is not changed.
pub const DEFAULT_PDF_THEME: &str = "simple";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Everything a [`Pipeline`] step can fail with.
#[derive(Debug)]
pub enum Error {
    /// Reading or writing `path` failed.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// Markdown parsing failed.
    Parse(CompileError),
    /// An expand plugin failed.
    Expand(ExpandError),
    /// Theme loading, template rendering or PDF compilation failed.
    Render(RenderError),
    /// JSON (de)serialisation failed.
    Json(serde_json::Error),
    /// AST JSON did not match the MarkPlus schema (one message per problem).
    InvalidAst(Vec<String>),
    /// An output or input format this build cannot produce or read.
    UnsupportedFormat(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Parse(e) => write!(f, "parse error: {e}"),
            Self::Expand(e) => write!(f, "{e}"),
            Self::Render(e) => write!(f, "{e}"),
            Self::Json(e) => write!(f, "json error: {e}"),
            Self::InvalidAst(errors) => write!(f, "invalid AST JSON: {}", errors.join("; ")),
            Self::UnsupportedFormat(what) => write!(f, "unsupported format: {what}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse(e) => Some(e),
            Self::Expand(e) => Some(e),
            Self::Render(e) => Some(e),
            Self::Json(e) => Some(e),
            Self::InvalidAst(_) | Self::UnsupportedFormat(_) => None,
        }
    }
}

impl From<CompileError> for Error {
    fn from(e: CompileError) -> Self {
        Self::Parse(e)
    }
}

impl From<ExpandError> for Error {
    fn from(e: ExpandError) -> Self {
        Self::Expand(e)
    }
}

impl From<RenderError> for Error {
    fn from(e: RenderError) -> Self {
        Self::Render(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

/// `Result` with the facade [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The directory holding `path` (`.` for a bare file name), absolute when
/// it can be resolved.
fn source_dir(path: &Path) -> Option<PathBuf> {
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    Some(dir.canonicalize().unwrap_or(dir))
}

/// A renderer warning as a diagnostic (see
/// [`Pipeline::render_pdf_with_warnings`]).
#[cfg(feature = "pdf")]
fn pdf_diagnostic(message: String) -> Diagnostic {
    let code = if message.starts_with("missing image replaced with placeholder") {
        "pdf.image_missing"
    } else {
        "pdf.typst"
    };
    Diagnostic::warning(code, message, None)
}

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

// ---------------------------------------------------------------------------
// Formats
// ---------------------------------------------------------------------------

/// A pipeline input or output format, chosen by file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// MarkPlus AST JSON (`.json`).
    Json,
    /// Markdown in, canonical MarkPlus Markdown out (`.md`).
    Markdown,
    /// HTML page (`.html`, `.htm`).
    Html,
    /// Typst source (`.typ`).
    Typst,
    /// PDF compiled from the Typst page (`.pdf`).
    Pdf,
}

impl Format {
    /// Every format, in the order above.
    pub const ALL: [Format; 5] = [
        Format::Json,
        Format::Markdown,
        Format::Html,
        Format::Typst,
        Format::Pdf,
    ];

    /// The format for a file extension (case-insensitive, without the dot).
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "md" | "markdown" => Some(Self::Markdown),
            "html" | "htm" => Some(Self::Html),
            "typ" => Some(Self::Typst),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    /// The format of `path`, from its extension.
    pub fn from_path(path: &Path) -> Result<Self> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        Self::from_extension(ext).ok_or_else(|| {
            Error::UnsupportedFormat(format!(
                "'{}' (use .json, .md, .html, .typ or .pdf)",
                path.display()
            ))
        })
    }

    /// The usual file extension.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Markdown => "md",
            Self::Html => "html",
            Self::Typst => "typ",
            Self::Pdf => "pdf",
        }
    }
}

// ---------------------------------------------------------------------------
// Options
// ---------------------------------------------------------------------------

/// How a [`Pipeline`] parses and renders.
#[derive(Debug, Clone, PartialEq)]
pub struct PipelineOptions {
    /// Parser diagnostics mode (default [`ParseMode::Compat`]).
    pub parse_mode: ParseMode,
    /// Register the built-in [`plugins`](crate::plugins) (expand and render parts).
    /// Default `true`.
    pub plugins: bool,
    /// Theme for HTML output (default [`DEFAULT_HTML_THEME`]).
    pub html_theme: String,
    /// Theme for Typst and PDF output (default [`DEFAULT_PDF_THEME`]).
    pub pdf_theme: String,
    /// Extra themes directory (`<dir>/<name>/theme.toml`), loaded after the
    /// built-in themes, so a theme of the same name replaces them.
    pub themes_dir: Option<PathBuf>,
    /// Theme variable overrides (win over theme and document values).
    pub variables: Map<String, Value>,
    /// Sandbox root for `include` and PDF images (default: the document's
    /// directory). A document outside it uses its own directory instead.
    pub root_dir: Option<PathBuf>,
    /// Your own plugins (see [`with_plugin`](Self::with_plugin)).
    pub custom_plugins: Vec<Plugin>,
}

impl Default for PipelineOptions {
    fn default() -> Self {
        Self {
            parse_mode: ParseMode::Compat,
            plugins: true,
            html_theme: DEFAULT_HTML_THEME.to_string(),
            pdf_theme: DEFAULT_PDF_THEME.to_string(),
            themes_dir: None,
            variables: Map::new(),
            root_dir: None,
            custom_plugins: Vec::new(),
        }
    }
}

impl PipelineOptions {
    /// The defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set [`parse_mode`](Self::parse_mode).
    pub fn with_parse_mode(mut self, mode: ParseMode) -> Self {
        self.parse_mode = mode;
        self
    }

    /// Set [`plugins`](Self::plugins).
    pub fn with_plugins(mut self, enabled: bool) -> Self {
        self.plugins = enabled;
        self
    }

    /// Set [`html_theme`](Self::html_theme).
    pub fn with_html_theme(mut self, name: impl Into<String>) -> Self {
        self.html_theme = name.into();
        self
    }

    /// Set [`pdf_theme`](Self::pdf_theme).
    pub fn with_pdf_theme(mut self, name: impl Into<String>) -> Self {
        self.pdf_theme = name.into();
        self
    }

    /// Set [`themes_dir`](Self::themes_dir).
    pub fn with_themes_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.themes_dir = Some(dir.into());
        self
    }

    /// Add a theme variable override.
    pub fn with_variable(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.variables.insert(key.into(), value.into());
        self
    }

    /// Set [`root_dir`](Self::root_dir).
    pub fn with_root_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.root_dir = Some(dir.into());
        self
    }

    /// Add a plugin. Its expand parts run after the built-in ones.
    ///
    /// - With the name of a built-in plugin, it takes the place of all of
    ///   that plugin's parts. Without any parts, it turns that plugin off.
    /// - With another name, only a part that has the same name (and node
    ///   kind, for a render part) as a built-in part replaces that part.
    pub fn with_plugin(mut self, plugin: Plugin) -> Self {
        self.custom_plugins.push(plugin);
        self
    }
}

// ---------------------------------------------------------------------------
// Document
// ---------------------------------------------------------------------------

/// A parsed document: the AST plus the non-fatal diagnostics found on the way.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub asset: SiteAsset,
    pub diagnostics: Vec<Diagnostic>,
    /// Directory of the source file (set by [`Pipeline::parse_file`] and
    /// [`Pipeline::load`]). PDF output reads relative image paths from here.
    pub base_dir: Option<PathBuf>,
    /// The Markdown it was parsed from (`None` for AST JSON).
    pub source: Option<String>,
}

impl Document {
    /// Load AST JSON, checked against the MarkPlus schema.
    pub fn from_json(json: &str) -> Result<Self> {
        let value: Value = serde_json::from_str(json)?;
        markplus_core::validate_asset_json_value(&value).map_err(Error::InvalidAst)?;
        Ok(Self {
            asset: serde_json::from_value(value)?,
            diagnostics: Vec::new(),
            base_dir: None,
            source: None,
        })
    }

    /// Set [`base_dir`](Self::base_dir).
    pub fn with_base_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.base_dir = Some(dir.into());
        self
    }

    /// Finds the line and column of a [`Diagnostic::range`] or an AST
    /// `range` in [`source`](Self::source).
    ///
    /// ```
    /// let doc = markplus::Pipeline::new()?.parse("---\ntitle: T\n---\n:::note\n")?;
    /// let [start, _] = doc.diagnostics[0].range.unwrap();
    /// assert_eq!(doc.line_index().unwrap().position(start).line, 4);
    /// # Ok::<(), markplus::Error>(())
    /// ```
    pub fn line_index(&self) -> Option<LineIndex<'_>> {
        self.source.as_deref().map(LineIndex::new)
    }

    /// Compact AST JSON.
    pub fn to_json(&self) -> Result<String> {
        Ok(self.asset.to_json()?)
    }

    /// Pretty-printed AST JSON.
    pub fn to_json_pretty(&self) -> Result<String> {
        Ok(self.asset.to_json_pretty()?)
    }

    /// Canonical MarkPlus Markdown for the AST.
    pub fn to_canonical_markdown(&self) -> String {
        markplus_core::to_canonical_markdown(&self.asset)
    }

    fn render_asset(&self) -> Result<markplus_render::SiteAsset> {
        Ok(markplus_render::SiteAsset::from_json_value(
            serde_json::to_value(&self.asset)?,
        )?)
    }
}

// ---------------------------------------------------------------------------
// Pipeline
// ---------------------------------------------------------------------------

/// The batteries-included MarkPlus pipeline: `markplus_core` parsing with
/// the default expand plugins, then `markplus_render` with the default render
/// plugins and every built-in theme (`markplus_render::themes`).
///
/// ```
/// let pipeline = markplus::Pipeline::new()?;
/// let doc = pipeline.parse("---\ntitle: Hello\n---\n:::callout {kind=tip}\nHi.\n:::\n")?;
/// let html = pipeline.render_html(&doc)?;
/// assert!(html.contains("mp-callout-tip"));
/// let typ = pipeline.render_typst(&doc)?;
/// assert!(typ.contains("Hi."));
/// # Ok::<(), markplus::Error>(())
/// ```
pub struct Pipeline {
    options: PipelineOptions,
    plugins: Vec<Plugin>,
    expand_plugins: ExpandRegistry,
    engine: RenderEngine,
}

impl fmt::Debug for Pipeline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pipeline")
            .field("options", &self.options)
            .field("expand_plugins", &self.expand_plugins.names())
            .field("themes", &self.theme_names())
            .finish_non_exhaustive()
    }
}

impl Pipeline {
    /// A pipeline with [`PipelineOptions::default`].
    pub fn new() -> Result<Self> {
        Self::with_options(PipelineOptions::default())
    }

    /// A pipeline with `options`. Fails if a themes directory cannot be
    /// loaded, or if the HTML theme has no HTML set or the PDF theme no
    /// Typst set.
    pub fn with_options(options: PipelineOptions) -> Result<Self> {
        let mut plugins = if options.plugins {
            crate::plugins::default_plugins()
        } else {
            Vec::new()
        };
        for custom in &options.custom_plugins {
            match plugins.iter_mut().find(|p| p.name() == custom.name()) {
                Some(slot) => *slot = custom.clone(),
                None => plugins.push(custom.clone()),
            }
        }

        let mut expand_plugins = ExpandRegistry::new();
        let mut builder = markplus_render::themes::register_default_themes(RenderEngine::builder());
        for plugin in &plugins {
            for part in plugin.expand_parts() {
                expand_plugins.register_shared(Arc::clone(part));
            }
            builder = builder.with_plugins(plugin.render_parts().iter().cloned());
        }
        if let Some(dir) = &options.themes_dir {
            #[cfg(not(target_arch = "wasm32"))]
            {
                builder = builder.with_themes_dir(dir);
            }
            #[cfg(target_arch = "wasm32")]
            return Err(io_error(dir)(std::io::ErrorKind::Unsupported.into()));
        }
        for (key, value) in &options.variables {
            builder = builder.with_theme_variable(key.clone(), value.clone());
        }
        let engine = builder.build_with_templates(HashMap::new())?;

        engine.themes().resolve(&options.html_theme, Target::Html)?;
        engine.themes().resolve(&options.pdf_theme, Target::Typst)?;

        Ok(Self {
            options,
            plugins,
            expand_plugins,
            engine,
        })
    }

    /// The options this pipeline was built with.
    pub fn options(&self) -> &PipelineOptions {
        &self.options
    }

    /// The plugins in use: the built-in ones (if enabled), then your own.
    pub fn plugins(&self) -> &[Plugin] {
        &self.plugins
    }

    /// The expand plugins run after parsing.
    pub fn expand_plugins(&self) -> &ExpandRegistry {
        &self.expand_plugins
    }

    /// The render engine (themes, render plugins, fonts).
    pub fn engine(&self) -> &RenderEngine {
        &self.engine
    }

    /// Names of every registered theme, sorted.
    pub fn theme_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .engine
            .themes()
            .names()
            .into_iter()
            .map(str::to_string)
            .collect();
        names.sort();
        names
    }

    // -- input ---------------------------------------------------------------

    fn expand_options(&self, source: Option<&Path>) -> ExpandOptions {
        let mut options = ExpandOptions::new().with_parse_mode(self.options.parse_mode);
        if let Some(path) = source {
            options = options.with_source_path(path);
        }
        if let Some(root) = &self.options.root_dir {
            options = options.with_root_dir(root);
        }
        options
    }

    fn parse_with(&self, markdown: &str, options: &ExpandOptions) -> Result<Document> {
        let ParseOutput {
            mut asset,
            mut diagnostics,
        } = markplus_core::parse_document_with_mode(markdown, options.parse_mode)?;
        diagnostics.extend(self.expand_plugins.expand(&mut asset, options)?);
        Ok(Document {
            asset,
            diagnostics,
            base_dir: None,
            source: Some(markdown.to_string()),
        })
    }

    /// Parse Markdown and run the expand plugins. `include` paths resolve
    /// against [`root_dir`](PipelineOptions::root_dir) or the working
    /// directory; use [`parse_file`](Self::parse_file) for a file.
    pub fn parse(&self, markdown: &str) -> Result<Document> {
        self.parse_with(markdown, &self.expand_options(None))
    }

    /// Read and parse a Markdown file (`include` is relative to it).
    pub fn parse_file(&self, path: impl AsRef<Path>) -> Result<Document> {
        let path = path.as_ref();
        let markdown = std::fs::read_to_string(path).map_err(io_error(path))?;
        let doc = self.parse_with(&markdown, &self.expand_options(Some(path)))?;
        Ok(match source_dir(path) {
            Some(dir) => doc.with_base_dir(dir),
            None => doc,
        })
    }

    /// Load `path` as AST JSON if it ends in `.json`, else parse it as
    /// Markdown.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Document> {
        let path = path.as_ref();
        if Format::from_path(path).ok() == Some(Format::Json) {
            let json = std::fs::read_to_string(path).map_err(io_error(path))?;
            let doc = Document::from_json(&json)?;
            Ok(match source_dir(path) {
                Some(dir) => doc.with_base_dir(dir),
                None => doc,
            })
        } else {
            self.parse_file(path)
        }
    }

    /// Convert (possibly legacy) Markdown to canonical MarkPlus Markdown,
    /// with the parser's and normaliser's diagnostics. Plugins do not run,
    /// so `include` directives stay as written.
    pub fn convert(&self, markdown: &str) -> Result<(String, Vec<Diagnostic>)> {
        Ok(markplus_core::convert_document(markdown)?)
    }

    /// [`convert`](Self::convert) with [`NormalizeOptions`] (e.g. the
    /// extension given to `[[wikilink]]` pages).
    pub fn convert_with(
        &self,
        markdown: &str,
        options: &NormalizeOptions,
    ) -> Result<(String, Vec<Diagnostic>)> {
        Ok(markplus_core::convert_document_with(markdown, options)?)
    }

    // -- output --------------------------------------------------------------

    /// HTML page with the [`html_theme`](PipelineOptions::html_theme).
    pub fn render_html(&self, doc: &Document) -> Result<String> {
        self.render_html_with_theme(doc, &self.options.html_theme)
    }

    /// HTML page with theme `theme`.
    pub fn render_html_with_theme(&self, doc: &Document, theme: &str) -> Result<String> {
        Ok(self
            .engine
            .render_html_with_theme(&doc.render_asset()?, theme)?)
    }

    /// Typst source with the [`pdf_theme`](PipelineOptions::pdf_theme).
    pub fn render_typst(&self, doc: &Document) -> Result<String> {
        self.render_typst_with_theme(doc, &self.options.pdf_theme)
    }

    /// Typst source with theme `theme`.
    pub fn render_typst_with_theme(&self, doc: &Document, theme: &str) -> Result<String> {
        Ok(self
            .engine
            .render_typst_with_theme(&doc.render_asset()?, theme)?)
    }

    /// PDF bytes with the [`pdf_theme`](PipelineOptions::pdf_theme).
    /// Relative images are read from [`Document::base_dir`] (else
    /// [`root_dir`](PipelineOptions::root_dir)); see
    /// [`render_pdf_with_warnings`](Self::render_pdf_with_warnings) for
    /// missing ones.
    #[cfg(feature = "pdf")]
    pub fn render_pdf(&self, doc: &Document) -> Result<Vec<u8>> {
        self.render_pdf_with_theme(doc, &self.options.pdf_theme)
    }

    /// PDF bytes with theme `theme`.
    #[cfg(feature = "pdf")]
    pub fn render_pdf_with_theme(&self, doc: &Document, theme: &str) -> Result<Vec<u8>> {
        self.render_pdf_with_warnings(doc, theme)
            .map(|(pdf, _)| pdf)
    }

    /// PDF bytes with theme `theme`, plus warnings as diagnostics:
    /// `pdf.image_missing` for an image replaced by a placeholder (missing,
    /// remote, outside the image directory, or not an image), `pdf.typst`
    /// for other Typst warnings.
    #[cfg(feature = "pdf")]
    pub fn render_pdf_with_warnings(
        &self,
        doc: &Document,
        theme: &str,
    ) -> Result<(Vec<u8>, Vec<Diagnostic>)> {
        let (pdf, warnings) = self.engine.render_pdf_with_options(
            &doc.render_asset()?,
            theme,
            &self.pdf_options(doc),
        )?;
        Ok((pdf, warnings.into_iter().map(pdf_diagnostic).collect()))
    }

    /// Images resolve from the document's directory and may come from
    /// anywhere under `root_dir` (when the document is inside it).
    #[cfg(feature = "pdf")]
    fn pdf_options(&self, doc: &Document) -> markplus_render::PdfOptions {
        let options = markplus_render::PdfOptions::default();
        let root = self
            .options
            .root_dir
            .as_ref()
            .and_then(|r| r.canonicalize().ok());
        match (&doc.base_dir, root) {
            (Some(base), Some(root)) if base.starts_with(&root) => {
                options.with_image_root(root).with_image_base(base)
            }
            (Some(base), _) => options.with_image_root(base),
            (None, Some(root)) => options.with_image_root(root),
            (None, None) => options,
        }
    }

    /// `doc` as `format` with the configured themes. `Json` is pretty-printed;
    /// `Markdown` is canonical MarkPlus Markdown.
    pub fn render(&self, doc: &Document, format: Format) -> Result<Vec<u8>> {
        self.render_with_warnings(doc, format)
            .map(|(bytes, _)| bytes)
    }

    /// [`render`](Self::render), plus the renderer's warnings (PDF only, see
    /// [`render_pdf_with_warnings`](Self::render_pdf_with_warnings)).
    pub fn render_with_warnings(
        &self,
        doc: &Document,
        format: Format,
    ) -> Result<(Vec<u8>, Vec<Diagnostic>)> {
        Ok(match format {
            Format::Json => (doc.to_json_pretty()?.into_bytes(), Vec::new()),
            Format::Markdown => (doc.to_canonical_markdown().into_bytes(), Vec::new()),
            Format::Html => (self.render_html(doc)?.into_bytes(), Vec::new()),
            Format::Typst => (self.render_typst(doc)?.into_bytes(), Vec::new()),
            #[cfg(feature = "pdf")]
            Format::Pdf => self.render_pdf_with_warnings(doc, &self.options.pdf_theme)?,
            #[cfg(not(feature = "pdf"))]
            Format::Pdf => {
                return Err(Error::UnsupportedFormat(
                    "pdf (built without the `pdf` feature)".to_string(),
                ));
            }
        })
    }

    /// Load `input` ([`load`](Self::load)), render it in the format of
    /// `output`'s extension and write it. Returns the document, its
    /// diagnostics followed by the renderer's warnings, so callers can
    /// report them.
    pub fn compile_file(
        &self,
        input: impl AsRef<Path>,
        output: impl AsRef<Path>,
    ) -> Result<Document> {
        let output = output.as_ref();
        let format = Format::from_path(output)?;
        let mut doc = self.load(input)?;
        let (bytes, warnings) = self.render_with_warnings(&doc, format)?;
        std::fs::write(output, bytes).map_err(io_error(output))?;
        doc.diagnostics.extend(warnings);
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expand::{ExpandContext, ExpandPlugin};
    use markplus_render::RenderPlugin;

    const SAMPLE: &str = "---\ntitle: Pipeline Test\n---\n# Intro\n\nSome *text*.\n\n:::callout {kind=tip}\nUse `cargo`.\n:::\n\n## Details\n\nMore.\n";

    #[test]
    fn a_failing_plugin_is_an_expand_error() {
        struct Broken;
        impl ExpandPlugin for Broken {
            fn name(&self) -> &'static str {
                "broken"
            }
            fn transform(
                &self,
                _: &mut SiteAsset,
                _: &ExpandContext<'_>,
            ) -> std::result::Result<(), ExpandError> {
                Err(ExpandError::message("no"))
            }
        }
        let p = Pipeline::with_options(
            PipelineOptions::new().with_plugin(Plugin::new("broken").expand(Broken)),
        )
        .unwrap();
        let err = p.parse("x").unwrap_err();
        assert!(matches!(err, Error::Expand(_)), "{err:?}");
        assert_eq!(err.to_string(), "plugin `broken` failed: no");
        assert!(std::error::Error::source(&err).is_some());
    }

    #[test]
    fn custom_plugins_add_to_or_replace_the_defaults() {
        struct Stamp;
        impl ExpandPlugin for Stamp {
            fn name(&self) -> &'static str {
                "toc" // replaces the built-in `toc` expand plugin in place
            }
            fn transform(
                &self,
                asset: &mut SiteAsset,
                _: &ExpandContext<'_>,
            ) -> std::result::Result<(), ExpandError> {
                crate::expand::ensure_plugin_data(asset).insert("stamp".into(), true.into());
                Ok(())
            }
        }
        struct Callout;
        impl RenderPlugin for Callout {
            fn name(&self) -> &str {
                "callout"
            }
            fn kind(&self) -> markplus_render::NodeKind {
                markplus_render::NodeKind::Directive
            }
            fn render(&self, _: &Value, cx: &mut markplus_render::RenderCx<'_>) {
                cx.push_str("<p>MY CALLOUT</p>");
            }
        }

        let options = PipelineOptions::new()
            .with_plugin(Plugin::new("stamp").expand(Stamp))
            .with_plugin(Plugin::new("my-callout").render(Callout));
        assert_eq!(options.clone(), options);
        assert_ne!(options, PipelineOptions::new());
        assert!(format!("{options:?}").contains("directive callout"));

        let p = Pipeline::with_options(options).unwrap();
        // Only the parts are replaced: `callout` still expands `:::tip`.
        assert_eq!(p.plugins().last().unwrap().name(), "my-callout");
        let names = p.expand_plugins().names();
        assert!(names.contains(&"callout"), "{names:?}");
        assert_eq!(
            names.iter().filter(|n| **n == "toc").count(),
            1,
            "{names:?}"
        );
        let doc = p
            .parse(
                "# A

:::callout {kind=tip}
Hi
:::
",
            )
            .unwrap();
        let data = doc.asset.plugin_data.as_ref().unwrap();
        assert_eq!(data["stamp"], true);
        assert!(!data.contains_key("toc"), "built-in toc replaced");
        let html = p.render_html(&doc).unwrap();
        assert!(html.contains("MY CALLOUT") && !html.contains("mp-callout-tip"));

        // The name of a built-in plugin replaces all its parts, in place.
        let before = Pipeline::new().unwrap().expand_plugins().names();
        let p = Pipeline::with_options(
            PipelineOptions::new().with_plugin(Plugin::new("callout").render(Callout)),
        )
        .unwrap();
        let mut expected = before.clone();
        expected.retain(|n| *n != "callout");
        assert_eq!(p.expand_plugins().names(), expected);
        assert_eq!(p.plugins().len(), Pipeline::new().unwrap().plugins().len());

        // No parts: the built-in plugin is off, its block a plain box.
        let p = Pipeline::with_options(PipelineOptions::new().with_plugin(Plugin::new("callout")))
            .unwrap();
        let doc = p.parse(":::callout\nHi\n:::\n").unwrap();
        let html = p.render_html(&doc).unwrap();
        assert!(html.contains("Hi") && !html.contains("mp-callout-note"));
    }

    fn pipeline() -> Pipeline {
        Pipeline::new().unwrap()
    }

    #[test]
    fn markdown_to_json_runs_expand_plugins() {
        let doc = pipeline().parse(SAMPLE).unwrap();
        assert!(doc.diagnostics.is_empty(), "{:?}", doc.diagnostics);
        assert_eq!(doc.asset.meta.as_ref().unwrap()["title"], "Pipeline Test");
        let json = doc.to_json().unwrap();
        assert!(json.contains(r#""major":2"#), "{json}");
        // `toc` expand plugin data.
        let toc = &doc.asset.plugin_data.as_ref().unwrap()["toc"];
        assert!(toc.to_string().contains("Details"), "{toc}");

        let again = Document::from_json(&doc.to_json_pretty().unwrap()).unwrap();
        assert_eq!(again.asset, doc.asset);
    }

    #[test]
    fn html_renders_with_paper_by_default_and_docs_on_request() {
        let p = pipeline();
        let doc = p.parse(SAMPLE).unwrap();
        let paper = p.render_html(&doc).unwrap();
        assert!(paper.starts_with("<!DOCTYPE html>"), "{paper}");
        assert!(paper.contains("Pipeline Test"));
        assert!(paper.contains("mp-callout-tip"), "render plugins on");
        assert!(paper.contains("--mp-accent: #9c2f2f;"), "paper variables");

        let docs = p.render_html_with_theme(&doc, "docs").unwrap();
        assert_ne!(docs, paper);
        assert!(docs.contains("<script"), "docs ships its sidebar script");

        let options = PipelineOptions::new()
            .with_html_theme("docs")
            .with_variable("accent", "#123456");
        let p = Pipeline::with_options(options).unwrap();
        let html = p.render_html(&doc).unwrap();
        assert!(html.contains("--mp-accent: #123456;"), "{html}");
        assert!(html.contains("<script"));
    }

    #[test]
    fn typst_renders_with_simple_by_default_and_report_on_request() {
        let p = pipeline();
        let doc = p.parse(SAMPLE).unwrap();
        let simple = p.render_typst(&doc).unwrap();
        assert!(simple.contains("= Intro"), "{simple}");
        assert!(simple.contains("Use"));
        let report = p.render_typst_with_theme(&doc, "report").unwrap();
        assert_ne!(simple, report);
    }

    #[cfg(feature = "pdf")]
    #[test]
    fn pdf_images_come_from_the_document_directory() {
        const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><rect width=\"40\" height=\"20\" fill=\"#c0ffee\"/></svg>";
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        std::fs::create_dir_all(docs.join("img")).unwrap();
        std::fs::write(docs.join("img/pic.svg"), SVG).unwrap();
        let input = docs.join("a.md");
        std::fs::write(
            &input,
            "# Pics\n\n![pic](img/pic.svg)\n\n![gone](nope.png)\n",
        )
        .unwrap();

        let p = pipeline();
        let doc = p.parse_file(&input).unwrap();
        assert_eq!(
            doc.base_dir.as_deref(),
            Some(docs.canonicalize().unwrap().as_path())
        );
        let (pdf, warnings) = p.render_pdf_with_warnings(&doc, "simple").unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        let missing: Vec<_> = warnings
            .iter()
            .filter(|d| d.code == "pdf.image_missing")
            .collect();
        assert_eq!(missing.len(), 1, "{warnings:?}");
        assert!(missing[0].message.contains("nope.png"));

        // From a string there is no directory: both images are placeholders.
        let from_str = p.parse(&std::fs::read_to_string(&input).unwrap()).unwrap();
        assert_eq!(from_str.base_dir, None);
        let (_, warnings) = p.render_pdf_with_warnings(&from_str, "simple").unwrap();
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        // ...unless given one, or a root_dir.
        let (_, warnings) = p
            .render_pdf_with_warnings(&from_str.clone().with_base_dir(&docs), "simple")
            .unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        let rooted = Pipeline::with_options(PipelineOptions::new().with_root_dir(&docs)).unwrap();
        let (_, warnings) = rooted
            .render_pdf_with_warnings(&from_str, "simple")
            .unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");

        // With a root_dir above the document, `..` reaches the rest of the
        // root (an included shared file's image), but not beyond it.
        std::fs::create_dir_all(dir.path().join("shared")).unwrap();
        std::fs::write(dir.path().join("shared/s.svg"), SVG).unwrap();
        std::fs::write(dir.path().join("shared/part.md"), "![s](s.svg)\n").unwrap();
        let book = docs.join("book.md");
        std::fs::write(
            &book,
            ":::include {src=../shared/part.md}\n:::\n\n![pic](img/pic.svg)\n",
        )
        .unwrap();
        let wide =
            Pipeline::with_options(PipelineOptions::new().with_root_dir(dir.path())).unwrap();
        let doc = wide.parse_file(&book).unwrap();
        assert!(doc.diagnostics.is_empty(), "{:?}", doc.diagnostics);
        let (_, warnings) = wide.render_pdf_with_warnings(&doc, "simple").unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        // A root_dir that does not contain the document: its own directory.
        let elsewhere = tempfile::tempdir().unwrap();
        let narrow =
            Pipeline::with_options(PipelineOptions::new().with_root_dir(elsewhere.path())).unwrap();
        let doc = narrow.parse_file(&input).unwrap();
        let (_, warnings) = narrow.render_pdf_with_warnings(&doc, "simple").unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");

        // compile_file reports them on the returned document; AST JSON next
        // to the images works the same.
        let out = dir.path().join("a.pdf");
        let compiled = p.compile_file(&input, &out).unwrap();
        assert!(
            compiled
                .diagnostics
                .iter()
                .any(|d| d.code == "pdf.image_missing")
        );
        let json = docs.join("a.json");
        p.compile_file(&input, &json).unwrap();
        let loaded = p.load(&json).unwrap();
        assert_eq!(loaded.base_dir, doc.base_dir);
        let (_, warnings) = p.render_pdf_with_warnings(&loaded, "simple").unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(pdf_diagnostic("other".into()).code, "pdf.typst");
        assert_eq!(
            source_dir(Path::new("x.md")),
            Some(PathBuf::from(".").canonicalize().unwrap())
        );
    }

    #[cfg(feature = "pdf")]
    #[test]
    fn pdf_compiles_with_both_pdf_themes() {
        let p = pipeline();
        let doc = p.parse(SAMPLE).unwrap();
        for theme in ["simple", "report"] {
            let pdf = p.render_pdf_with_theme(&doc, theme).unwrap();
            assert!(pdf.starts_with(b"%PDF-"), "{theme}");
        }
        assert!(p.render(&doc, Format::Pdf).unwrap().starts_with(b"%PDF-"));
    }

    #[test]
    fn compile_file_writes_every_format_and_loads_ast_json() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("doc.md");
        std::fs::write(&input, SAMPLE).unwrap();
        let p = pipeline();

        for format in Format::ALL {
            if cfg!(not(feature = "pdf")) && format == Format::Pdf {
                continue;
            }
            let out = dir.path().join(format!("out.{}", format.extension()));
            p.compile_file(&input, &out).unwrap();
            let bytes = std::fs::read(&out).unwrap();
            match format {
                Format::Json => assert!(bytes.starts_with(b"{")),
                Format::Markdown => {
                    let md = String::from_utf8(bytes).unwrap();
                    assert!(
                        md.contains("# Intro") && md.contains("title: Pipeline Test"),
                        "{md}"
                    );
                }
                Format::Html => assert!(bytes.starts_with(b"<!DOCTYPE html>")),
                Format::Typst => assert!(String::from_utf8(bytes).unwrap().contains("= Intro")),
                Format::Pdf => assert!(bytes.starts_with(b"%PDF-")),
            }
        }

        // AST JSON in, HTML out: the same page as from Markdown.
        let from_json = dir.path().join("from_json.html");
        p.compile_file(dir.path().join("out.json"), &from_json)
            .unwrap();
        assert_eq!(
            std::fs::read(&from_json).unwrap(),
            std::fs::read(dir.path().join("out.html")).unwrap()
        );
    }

    #[test]
    fn parse_file_resolves_includes_next_to_the_document() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("part.md"),
            "## Included part\n\nFrom part.\n",
        )
        .unwrap();
        let input = dir.path().join("main.md");
        std::fs::write(&input, "# Main\n\n:::include {src=part.md}\n:::\n").unwrap();

        let doc = pipeline().parse_file(&input).unwrap();
        let json = doc.to_json().unwrap();
        assert!(json.contains("From part."), "{json}");

        let plain = Pipeline::with_options(PipelineOptions::new().with_plugins(false))
            .unwrap()
            .parse_file(&input)
            .unwrap();
        assert!(!plain.to_json().unwrap().contains("From part."));
        assert!(plain.asset.plugin_data.is_none_or(|d| d.is_empty()));

        let rooted = Pipeline::with_options(PipelineOptions::new().with_root_dir(dir.path()))
            .unwrap()
            .parse_file(&input)
            .unwrap();
        assert!(rooted.to_json().unwrap().contains("From part."));
    }

    #[test]
    fn convert_and_canonical_parse_mode_report_legacy_syntax() {
        let p = pipeline();
        let (md, diags) = p.convert("> [!NOTE]\n> Hi\n").unwrap();
        assert!(md.contains(":::callout"), "{md}");
        assert!(!md.contains("[!NOTE]"), "{md}");
        let html_links = NormalizeOptions::default().with_wikilink_ext("html");
        let (md, _) = p.convert_with("[[My Page]]\n", &html_links).unwrap();
        assert_eq!(md, "[My Page](my-page.html)\n");
        assert!(
            diags.iter().all(|d| d.code != "normalize.html_kept"),
            "{diags:?}"
        );

        let strict =
            Pipeline::with_options(PipelineOptions::new().with_parse_mode(ParseMode::Canonical))
                .unwrap();
        let doc = strict.parse("> [!NOTE]\n> Hi\n").unwrap();
        assert!(
            doc.diagnostics
                .iter()
                .any(|d| d.code.starts_with("canonical.")),
            "{:?}",
            doc.diagnostics
        );
    }

    #[test]
    fn custom_themes_dir_adds_and_overrides_themes() {
        let dir = tempfile::tempdir().unwrap();
        let theme = dir.path().join("mine");
        std::fs::create_dir_all(theme.join("html")).unwrap();
        std::fs::write(theme.join("theme.toml"), "name = \"mine\"\n").unwrap();
        std::fs::write(
            theme.join("html/page.html.jinja"),
            "<main data-theme=\"mine\">{{ body | safe }}</main>",
        )
        .unwrap();

        let p = Pipeline::with_options(
            PipelineOptions::new()
                .with_themes_dir(dir.path())
                .with_html_theme("mine"),
        )
        .unwrap();
        assert!(p.theme_names().contains(&"mine".to_string()));
        for name in ["default", "docs", "paper", "report", "simple"] {
            assert!(p.theme_names().contains(&name.to_string()), "{name}");
        }
        let html = p.render_html(&p.parse("Hello.").unwrap()).unwrap();
        assert!(
            html.starts_with("<main data-theme=\"mine\"><p>Hello.</p>"),
            "{html}"
        );
        assert_eq!(p.options().html_theme, "mine");
        assert!(!p.expand_plugins().is_empty());
        assert!(!p.engine().plugins().is_empty());
        assert!(format!("{p:?}").contains("mine"));
    }

    #[test]
    fn errors_are_reported_not_panicked() {
        // Theme with no set for its target.
        let e =
            Pipeline::with_options(PipelineOptions::new().with_html_theme("simple")).unwrap_err();
        assert!(matches!(e, Error::Render(_)), "{e}");
        let e = Pipeline::with_options(PipelineOptions::new().with_pdf_theme("nope")).unwrap_err();
        assert!(e.to_string().contains("nope"), "{e}");
        assert!(std::error::Error::source(&e).is_some());

        let p = pipeline();
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.md");
        let e = p.parse_file(&missing).unwrap_err();
        assert!(
            matches!(e, Error::Io { .. }) && e.to_string().contains("missing.md"),
            "{e}"
        );
        assert!(std::error::Error::source(&e).is_some());

        let e = p
            .compile_file(&missing, dir.path().join("out.docx"))
            .unwrap_err();
        assert!(
            matches!(e, Error::UnsupportedFormat(_)) && e.to_string().contains(".docx"),
            "{e}"
        );
        assert!(std::error::Error::source(&e).is_none());

        let e = Document::from_json("not json").unwrap_err();
        assert!(
            matches!(e, Error::Json(_)) && e.to_string().starts_with("json error"),
            "{e}"
        );
        assert!(std::error::Error::source(&e).is_some());
        let e = Document::from_json(r#"{"ast": 3}"#).unwrap_err();
        assert!(
            matches!(e, Error::InvalidAst(_)) && e.to_string().starts_with("invalid AST JSON"),
            "{e}"
        );

        let e = p.parse("---\ntitle: \"\n---\nx\n").unwrap_err();
        assert!(
            matches!(e, Error::Parse(_)) && e.to_string().starts_with("parse error"),
            "{e}"
        );
        assert!(std::error::Error::source(&e).is_some());

        let e = Error::from(serde_json::from_str::<Value>("{").unwrap_err());
        assert!(matches!(e, Error::Json(_)));
    }

    #[test]
    fn formats_follow_file_extensions() {
        for format in Format::ALL {
            assert_eq!(Format::from_extension(format.extension()), Some(format));
        }
        assert_eq!(Format::from_extension("HTM"), Some(Format::Html));
        assert_eq!(Format::from_extension("markdown"), Some(Format::Markdown));
        assert_eq!(Format::from_extension("docx"), None);
        assert_eq!(
            Format::from_path(Path::new("a/b.PDF")).unwrap(),
            Format::Pdf
        );
        assert!(Format::from_path(Path::new("noext")).is_err());
    }
}
