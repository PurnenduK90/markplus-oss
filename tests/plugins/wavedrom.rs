use crate::common::*;
use markplus_core::{CompileOptions, CorePluginRegistry};
use markplus_render::Target;

#[test]
fn source_without_svg() {
    let (asset, _) = compile_with(
        ":::wavedrom\n{signal:[{name:'<b>_a_'}]}\n:::\n",
        &CorePluginRegistry::new(),
        &CompileOptions::default(),
    );
    assert_eq!(
        render(&asset, Target::Html).body,
        "<pre class=\"wavedrom\">{signal:[{name:'&lt;b&gt;_a_'}]}</pre>\n"
    );
    let out = render(&asset, Target::Typst);
    assert_eq!(
        out.body,
        "#mp-wavedrom-src(\"{signal:[{name:'<b>_a_'}]}\")\n\n"
    );
    assert!(out.assets.preamble[0].contains("#let mp-wavedrom-src(src)"));
}

#[test]
fn unsafe_svg_is_not_inlined() {
    let (mut asset, _) = compile_with(
        ":::wavedrom\nx\n:::\n",
        &CorePluginRegistry::new(),
        &CompileOptions::default(),
    );
    asset.ast[0]["data"] = serde_json::json!({ "svg": "<svg onload=\"alert(1)\"/>" });
    let out = render(&asset, Target::Html);
    assert_eq!(out.body, "<pre class=\"wavedrom\">x</pre>\n");
}

mod svg {
    use super::*;
    use markplus::plugins::mermaid::is_safe_svg;
    use markplus::plugins::wavedrom::render_svg;

    const DIAGRAM: &str = ":::wavedrom\n{ signal: [\n  { name: \"clk\", wave: \"p..|.\" },\n  ['G', { name: 'bus', wave: 'x.=.x', data: ['head'], node: '..a.b' }],\n], edge: ['a~>b t1'], head: { text: 'T', tick: 0 } }\n:::\n";

    #[test]
    fn renders_html_and_typst() {
        let (asset, diags) = compile(DIAGRAM);
        assert!(diags.is_empty(), "{diags:?}");
        let html = render(&asset, Target::Html);
        assert!(
            html.body
                .starts_with("<figure class=\"mp-wavedrom\">\n<svg "),
            "{}",
            html.body
        );
        for text in ["clk", "bus", "head", "t1", " viewBox=\"0 0 "] {
            assert!(html.body.contains(text), "{text}: {}", html.body);
        }
        let typst = render(&asset, Target::Typst);
        assert!(typst.body.starts_with("#figure(image(bytes(\"<svg "));
    }

    #[test]
    fn ids_are_unique_per_diagram_and_resolve() {
        let body = html(&format!("# Gap\n\n{DIAGRAM}\n{DIAGRAM}")).body;
        let after = |marker: &str, end: char| -> Vec<String> {
            body.split(marker)
                .skip(1)
                .map(|s| s.split(end).next().unwrap().to_string())
                .collect()
        };
        let ids = after(" id=\"", '"');
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(ids.len(), unique.len(), "{ids:?}");
        let mut refs = after("href=\"#", '"');
        refs.extend(after("url(#", ')'));
        assert!(refs.len() > 4);
        for r in refs {
            assert!(ids.contains(&r), "{r} not in {ids:?}");
        }
    }

    #[test]
    fn author_text_cannot_add_markup() {
        let svg = render_svg(
            r#"{signal:[{name:'</text><script>"x" id="y"',wave:'='}],head:{text:'<a>'}}"#,
            "p-",
        )
        .unwrap();
        assert!(is_safe_svg(&svg), "{svg}");
        assert!(!svg.contains("<script") && !svg.contains("<a>"), "{svg}");
        assert!(svg.contains("&quot;x&quot; id=&quot;y&quot;"), "{svg}");
    }

    #[test]
    fn failures_warn_and_keep_the_source() {
        let cases = [
            ("{signal:[", "line 1:"),
            ("{reg:[{bits:8}]}", "only timing diagrams"),
            ("{signal:[],config:{hscale:60000}}", "hscale"),
            ("{signal:[],config:{hscale:0}}", "hscale"),
            ("{signal:[{wave:'p.',period:60000}]}", "longer than"),
            ("{signal:[['g',{wave:'p',phase:1e9}]]}", "longer than"),
        ];
        for (src, message) in cases {
            let (asset, diags) = compile(&format!(":::wavedrom\n{src}\n:::\n"));
            assert_eq!(codes(&diags), ["wavedrom.render_failed"], "{src}");
            assert!(diags[0].message.contains(message), "{}", diags[0].message);
            assert!(!diags[0].message.contains('\n'));
            let out = render(&asset, Target::Html);
            assert!(out.body.starts_with("<pre class=\"wavedrom\">"), "{src}");
        }
        let (_, diags) = compile(":::wavedrom\n:::\n");
        assert_eq!(codes(&diags), ["wavedrom.empty_diagram"]);
    }

    #[test]
    fn deep_nesting_is_refused_not_a_crash() {
        let nested = |n: usize, inner: &str| {
            format!("{{signal:[{}{inner}{}]}}", "['g',".repeat(n), "]".repeat(n))
        };
        // The deepest accepted diagram fits in a small stack.
        let ok = nested(29, "{name:'a',wave:'p'}");
        std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(move || render_svg(&ok, "").unwrap())
            .unwrap()
            .join()
            .unwrap();

        let deep = nested(50_000, "");
        assert!(render_svg(&deep, "").unwrap_err().contains("nested"));
        // Brackets in strings and comments neither count nor hide real ones.
        let brackets = "[".repeat(200);
        let text =
            format!("{{signal:[{{name:'\\'{brackets}',wave:'p'}}] /*{brackets}*/ //{brackets}\n}}");
        assert!(render_svg(&text, "").is_ok());
        let closers = "]".repeat(200);
        for hidden in [
            format!("'{closers}',"),
            format!("/*{closers}*/"),
            format!("//{closers}\n"),
        ] {
            let src = format!("{{signal:[{}", format!("['g',{hidden}").repeat(2_000));
            assert!(
                render_svg(&src, "").unwrap_err().contains("nested"),
                "{hidden:.10}"
            );
        }
    }

    #[test]
    fn every_wave_character_renders_safely() {
        for wave in ["pPnNlLhH", "01xzud.|", "=23456789", "QQ! é", "", "...", "|"] {
            let svg = render_svg(
                &format!("{{signal:[{{name:'é',wave:'{wave}',period:2,phase:0.5}}]}}"),
                "p-",
            )
            .unwrap();
            assert!(is_safe_svg(&svg), "{wave}: {svg}");
        }
    }
}

#[test]
fn code_fence_form_still_renders() {
    let registry = CorePluginRegistry::new();
    let body = |md: &str| {
        let (asset, _) = compile_with(md, &registry, &CompileOptions::default());
        render(&asset, Target::Html).body
    };
    assert_eq!(body("```wavedrom\nx\n```\n"), body(":::wavedrom\nx\n:::\n"));
}
