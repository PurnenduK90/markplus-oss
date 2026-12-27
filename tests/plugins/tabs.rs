use crate::common::*;

const TABS: &str = "::::tabs {#install}\n:::tab {title=Rust}\nUse `cargo`.\n:::\nIntro text\n\n:::tab {title=\"Py <thon>\" selected #py}\n## Pip\n:::\n:::tab\nThird\n:::\n::::\n";

#[test]
fn tabs_html_is_accessible_and_degrades() {
    let out = html(TABS);
    let b = &out.body;
    assert!(
        b.starts_with(
            "<div id=\"install\" class=\"mp-tabs\" data-mp-tabs>\n<div role=\"tablist\" hidden>\n"
        ),
        "{b}"
    );
    assert!(b.contains("<button type=\"button\" role=\"tab\" id=\"install-tab-1\" aria-controls=\"install-panel-1\" aria-selected=\"false\" tabindex=\"-1\">Rust</button>"));
    assert!(b.contains("<button type=\"button\" role=\"tab\" id=\"install-tab-2\" aria-controls=\"py\" aria-selected=\"true\" tabindex=\"0\">Py &lt;thon&gt;</button>"));
    assert!(b.contains(
        "aria-controls=\"install-panel-3\" aria-selected=\"false\" tabindex=\"-1\">Tab 3</button>"
    ));
    // Panels are visible without JS and titled.
    assert!(b.contains("<section id=\"install-panel-1\" class=\"mp-tab-panel\" role=\"tabpanel\" aria-labelledby=\"install-tab-1\" tabindex=\"0\">\n<p class=\"mp-tab-title\">Rust</p>\n<p>Use <code>cargo</code>.</p>\n</section>"));
    assert!(b.contains("<section id=\"py\" class=\"mp-tab-panel\""));
    assert!(!b.contains("<section id=\"py\" class=\"mp-tab-panel\" role=\"tabpanel\" aria-labelledby=\"install-tab-2\" tabindex=\"0\" hidden"));
    // Non-tab children stay in place, between panels.
    let intro = b.find("<p>Intro text</p>").unwrap();
    assert!(b.find("install-panel-1\" class").unwrap() < intro);
    assert!(intro < b.find("<section id=\"py\"").unwrap());
    // Headings inside panels keep document ids.
    assert!(b.contains("<h2 id=\"pip\">Pip</h2>"));
    // JS: keyboard support, roving tabindex, reveal of the tablist.
    let js = &out.assets.js[0];
    for needle in [
        "ArrowRight",
        "ArrowLeft",
        "Home",
        "End",
        "aria-selected",
        "tabIndex",
        "list.hidden=false",
        "mp-tabs-js",
    ] {
        assert!(js.contains(needle), "{needle}");
    }
    assert!(out.assets.css[0].contains(".mp-tabs-js .mp-tab-title{display:none}"));
}

#[test]
fn tabs_typst_sections() {
    let out = typst(TABS);
    let b = &out.body;
    assert!(
        b.starts_with("#mp-tabs[\n#mp-tab(\"Rust\")[\nUse `cargo`."),
        "{b}"
    );
    assert!(b.contains("#mp-tab(\"Py <thon>\")[\n== Pip"));
    assert!(b.contains("#mp-tab(\"Tab 3\")[\nThird"));
    assert!(out.assets.preamble[0].contains("#let mp-tab(title, body)"));
}

#[test]
fn tabs_without_id_use_range_and_lone_tab() {
    let out = html("::::tabs\n:::tab {title=A}\na\n:::\n::::\n");
    assert!(out.body.contains("id=\"mp-tabs-0-tab-1\""), "{}", out.body);
    let out = html(":::tab {title=Solo .k}\nx\n:::\n");
    assert_eq!(
        out.body,
        "<section class=\"mp-tab-panel k\">\n<p class=\"mp-tab-title\">Solo</p>\n<p>x</p>\n</section>\n"
    );
    let out = typst(":::tab {title=Solo}\nx\n:::\n");
    assert_eq!(out.body, "#mp-tab(\"Solo\")[\nx\n\n]\n\n");
}
