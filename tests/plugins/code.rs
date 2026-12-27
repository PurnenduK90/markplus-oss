use crate::common::*;

#[test]
fn code_block_with_title_linenos_highlight() {
    let md = "```rust {title=\"main.rs\" linenos=10 highlight=\"1,3-4\"}\nfn main() {\n    let x = \"<a>\";\n    x;\n}\n```\n";
    let out = html(md);
    assert_eq!(
        out.body,
        "<figure class=\"mp-code mp-code-linenos\" data-lang=\"rust\">\n\
         <figcaption class=\"mp-code-title\">main.rs</figcaption>\n\
         <pre class=\"language-rust line-numbers\" data-line=\"1,3-4\" data-start=\"10\"><code class=\"language-rust\">\
         <span class=\"mp-line mp-line-hl\" data-n=\"10\">fn main() {\n</span>\
         <span class=\"mp-line\" data-n=\"11\">    let x = \"&lt;a&gt;\";\n</span>\
         <span class=\"mp-line mp-line-hl\" data-n=\"12\">    x;\n</span>\
         <span class=\"mp-line mp-line-hl\" data-n=\"13\">}\n</span>\
         </code></pre>\n</figure>\n"
    );
    assert!(out.assets.css[0].contains(".mp-code-linenos .mp-line::before"));

    let out = typst(md);
    assert_eq!(
        out.body,
        "#mp-code(title: \"main.rs\", linenos: true, start: 10, highlight: (1, 3, 4))[#raw(block: true, lang: \"rust\", \"fn main() {\\n    let x = \\\"<a>\\\";\\n    x;\\n}\")]\n\n"
    );
    assert!(out.assets.preamble[0].contains("show raw.line"));
}

#[test]
fn plain_and_indented_code() {
    let out = html("```python\nprint(1)\n```\n\n    indented\n");
    assert!(out.body.starts_with("<figure class=\"mp-code\" data-lang=\"python\">\n<pre class=\"language-python\"><code class=\"language-python\"><span class=\"mp-line\" data-n=\"1\">print(1)\n</span></code></pre>"), "{}", out.body);
    assert!(out.body.contains("<figure class=\"mp-code\">\n<pre><code><span class=\"mp-line\" data-n=\"1\">indented\n</span>"));
    let out = typst("```js {.linenos highlight=2}\na\nb\n```\n");
    assert_eq!(
        out.body,
        "#mp-code(linenos: true, highlight: (2,))[#raw(block: true, lang: \"js\", \"a\\nb\")]\n\n"
    );
    let out = typst("```text\n```\n");
    assert_eq!(
        out.body,
        "#mp-code()[#raw(block: true, lang: \"text\", \"\")]\n\n"
    );
    let out = typst("    x\n");
    assert_eq!(out.body, "#mp-code()[#raw(block: true, \"x\")]\n\n");
}

#[test]
fn unregistered_language_uses_builtin_renderer() {
    let out = html("```klingon\nqapla\n```\n");
    assert_eq!(
        out.body,
        "<pre><code class=\"language-klingon\">qapla\n</code></pre>\n"
    );
    // Opt in for a custom language.
    let engine = markplus_render::RenderEngine::builder()
        .with_plugins(markplus::plugins::code_plugins_for(["klingon"]))
        .build_with_templates(Default::default())
        .unwrap();
    let (asset, _) = compile("```klingon\nqapla\n```\n");
    let out = engine
        .render_body(&asset, markplus_render::Target::Html)
        .unwrap();
    assert!(
        out.body
            .starts_with("<figure class=\"mp-code\" data-lang=\"klingon\">")
    );
}
