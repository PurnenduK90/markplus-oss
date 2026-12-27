use crate::common::*;

#[test]
fn simple_widgets_html_and_typst() {
    let md =
        ":[hi *there*]{mark} :[Ctrl+C]{kbd} :[2]{sup} :[i]{sub} :[old]{del} :[x]{spoiler #s}\n";
    let out = html(md);
    assert_eq!(
        out.body,
        "<p><mark>hi <em>there</em></mark> <kbd class=\"mp-kbd\">Ctrl+C</kbd> <sup>2</sup> <sub>i</sub> <del>old</del> <span id=\"s\" class=\"mp-spoiler\" tabindex=\"0\" title=\"Spoiler\">x</span></p>\n"
    );
    assert_eq!(out.assets.css.len(), 1);
    let out = typst(md);
    assert_eq!(
        out.body,
        "#highlight[hi #emph[there]] #mp-kbd[Ctrl+C] #super[2] #sub[i] #strike[old] #mp-spoiler[x]\n\n"
    );
    assert!(out.assets.preamble[0].contains("#let mp-kbd(body)"));
}

#[test]
fn badge_and_color() {
    let md = ":[beta]{badge kind=warning} :[new]{badge color=\"#0a0\"} :[err]{color value=red bg=\"#ff0\"} :[bad]{color value=\"red;position:fixed\"}\n";
    let out = html(md);
    assert_eq!(
        out.body,
        "<p><span class=\"mp-badge mp-badge-warning\">beta</span> \
         <span class=\"mp-badge mp-badge-default\" style=\"--mp-badge-color: #0a0\">new</span> \
         <span class=\"mp-color\" style=\"color: red; background-color: #ff0\">err</span> \
         <span class=\"mp-color\">bad</span></p>\n"
    );
    let out = typst(md);
    assert_eq!(
        out.body,
        "#mp-badge(kind: \"warning\")[beta] #mp-badge(kind: \"default\", color: rgb(\"#0a0\"))[new] #highlight(fill: rgb(\"#ff0\"))[#text(fill: red)[err]] bad\n\n"
    );
}

#[test]
fn style_widget_is_sanitized() {
    let md = ":[x]{style css=\"color: #c00; background: url(javascript:alert(1)); font-weight: bold\" font-style=italic onclick=alert}\n";
    let out = html(md);
    assert_eq!(
        out.body,
        "<p><span class=\"mp-style\" style=\"color: #c00; font-weight: bold; font-style: italic\">x</span></p>\n"
    );
    assert!(out.assets.css.is_empty());
    let out = typst(md);
    assert_eq!(
        out.body,
        "#text(fill: rgb(\"#c00\"), weight: \"bold\", style: \"italic\")[x]\n\n"
    );
    let out = html(":[y]{style css=\"behavior: url(x.htc)\"}\n");
    assert_eq!(out.body, "<p><span class=\"mp-style\">y</span></p>\n");
}

#[test]
fn underline_and_line_break() {
    let md = "| a:[]{br}b |\n|-|\n| :[u]{u} |\n";
    let out = html(md).body;
    assert!(out.contains("a<br>b") && out.contains("<u>u</u>"), "{out}");
    let out = typst(md).body;
    assert!(
        out.contains("a#linebreak()b") && out.contains("#underline[u]"),
        "{out}"
    );
}
