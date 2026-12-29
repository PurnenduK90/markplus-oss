//! Render a document using every plugin to a themed HTML page and a Typst
//! source file.
//!
//! ```text
//! cargo run --example showcase -- <out-dir>
//! typst compile <out-dir>/showcase.typ
//! ```

use std::path::PathBuf;

use markplus::expand::ExpandOptions;
use markplus_core::parse_document_with_diagnostics;
use markplus_render::{RenderEngine, SiteAsset};

const DOC: &str = r#"---
title: Plugin showcase
---
# Plugin showcase

:::toc {title="Contents" depth=2}
:::

## Callouts

:::callout {kind=warning title="Limits"}
Stay **below** 5 V.
:::

:::tip {open=false}
Collapsed by default.
:::

> [!NOTE]
> A GFM alert.

## Tabs

:::tabs
:::tab {title=Rust}
`cargo build`
:::
:::tab {title=Python}
`pip install markplus`
:::
:::/tabs

## Columns

:::columns {gap=2em}
:::col {width=30%}
Left column.
:::
:::col
Right column with more text.
:::
:::/columns

:::columns
First

---

Second
:::

## Alignment and video

:::align {to=center}
Centred, :[underlined]{u} text.
:::

:::video {src="https://www.youtube.com/watch?v=aqz-KE-bpKQ" title="Big Buck Bunny"}
A caption.
:::

## Code

```rust {title="main.rs" linenos highlight="2"}
fn main() {
    println!("hi");
}
```

## Inline

Press :[Ctrl+C]{kbd}, see :[beta]{badge kind=warning}, :[key]{mark}, :[red]{color value=red},
:[secret]{spoiler}, :[styled]{style css="font-weight: bold; color: #c00"}, x:[2]{sup}, H:[2]{sub}O,
:[old]{del} and the :[LO]{tooltip text="local oscillator"}.

## Mermaid

:::mermaid
graph LR
  A --> B
:::

## WaveDrom

:::wavedrom
{ signal: [{ name: "clk", wave: "p..." }, { name: "bus", wave: "x=.x", data: ["data"] }] }
:::
"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out_dir)?;

    let registry = markplus::plugins::default_expand_plugins();
    let mut parsed = parse_document_with_diagnostics(DOC)?;
    let warnings = registry.expand(&mut parsed.asset, &ExpandOptions::default())?;
    parsed.diagnostics.extend(warnings);
    for d in &parsed.diagnostics {
        eprintln!("{}: {}", d.code, d.message);
    }
    let asset = SiteAsset::from_json_value(serde_json::to_value(&parsed.asset)?)?;

    let engine = markplus::plugins::register_default_render_plugins(RenderEngine::builder())
        .build_with_templates(Default::default())?;
    let html = engine.render_html_with_theme(&asset, "default")?;
    let typst = engine.render_typst_with_theme(&asset, "default")?;
    std::fs::write(out_dir.join("showcase.html"), html)?;
    std::fs::write(out_dir.join("showcase.typ"), typst)?;
    println!("wrote {}", out_dir.display());
    Ok(())
}
