use crate::common::*;

#[test]
fn tooltip_html_and_typst() {
    let md = "The :[LO]{tooltip text=\"local \\\"osc\\\" <b>\"} drives it.\n";
    let out = html(md);
    assert_eq!(
        out.body,
        "<p>The <span class=\"mp-tooltip\" tabindex=\"0\" title=\"local &quot;osc&quot; &lt;b&gt;\" data-tooltip=\"local &quot;osc&quot; &lt;b&gt;\">LO</span> drives it.</p>\n"
    );
    assert!(out.assets.css[0].contains("attr(data-tooltip)"));
    let out = typst(md);
    assert_eq!(
        out.body,
        "The LO#footnote[local \"osc\" \\<b\\>] drives it.\n\n"
    );
}

#[test]
fn tooltip_without_text() {
    let out = html(":[*t*]{tooltip}\n");
    assert_eq!(
        out.body,
        "<p><span class=\"mp-tooltip\"><em>t</em></span></p>\n"
    );
    let out = typst(":[t]{tooltip}\n");
    assert_eq!(out.body, "t\n\n");
}
