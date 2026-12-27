use crate::common::*;

#[test]
fn col_directives_with_widths() {
    let md = "::::columns {gap=2em}\n:::col {width=30% #left}\nLeft\n:::\n:::col {width=\"calc(1px); x\"}\nMid\n:::\n:::col {width=2fr}\nRight\n:::\n::::\n";
    let out = html(md);
    assert_eq!(
        out.body,
        "<div class=\"mp-columns\" style=\"--mp-columns-gap: 2em\">\n\
         <div id=\"left\" class=\"mp-col\" style=\"flex: 0 0 30%\">\n<p>Left</p>\n</div>\n\
         <div class=\"mp-col\">\n<p>Mid</p>\n</div>\n\
         <div class=\"mp-col\" style=\"flex: 2 1 0\">\n<p>Right</p>\n</div>\n</div>\n"
    );
    assert!(out.assets.css[0].contains(".mp-columns{display:flex"));
    let out = typst(md);
    assert!(
        out.body.starts_with(
            "#grid(columns: (30%, 1fr, 2fr,), column-gutter: 2em,\n[\nLeft\n\n],\n[\nMid"
        ),
        "{}",
        out.body
    );
    assert!(out.body.ends_with("],\n)\n\n"));
}

#[test]
fn hr_separated_columns() {
    let md = ":::columns {gap=\"url(x)\"}\nOne\n\n---\n\nTwo\n:::\n";
    let out = html(md);
    assert_eq!(
        out.body,
        "<div class=\"mp-columns\">\n<div class=\"mp-col\">\n<p>One</p>\n</div>\n<div class=\"mp-col\">\n<p>Two</p>\n</div>\n</div>\n"
    );
    let out = typst(md);
    assert_eq!(
        out.body,
        "#columns(2, gutter: 1em)[\nOne\n\n#colbreak()\nTwo\n\n]\n\n"
    );
    assert!(out.assets.preamble.is_empty());
}

#[test]
fn mixed_children_and_lone_col() {
    let md = "::::columns\nLoose paragraph\n\n:::col\nA\n:::\n::::\n";
    let out = html(md);
    assert_eq!(out.body.matches("class=\"mp-col\"").count(), 2);
    let out = html(":::col\nx\n:::\n");
    assert_eq!(out.body, "<div class=\"mp-col\">\n<p>x</p>\n</div>\n");
    let out = typst(":::col\nx\n:::\n");
    assert_eq!(out.body, "x\n\n");
}
