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

//! Allowlist-based CSS sanitizer for author-supplied inline styles.
//!
//! Author CSS is never passed through. A declaration is kept only when its
//! property is in [`ALLOWED_PROPERTIES`] and its value parses as that
//! property's value type (a color, a length, a keyword from a fixed list, …).
//! Anything else (`url(…)`, `expression(…)`, escapes, comments, `;` or quotes
//! inside values, unknown properties) is dropped.
//!
//! The same parsed values are mapped to Typst (`text(fill: …)`, `highlight`,
//! `strike`, …) so a style renders in both targets.

/// Properties accepted by [`sanitize_declarations`].
pub const ALLOWED_PROPERTIES: &[&str] = &[
    "color",
    "background-color",
    "font-weight",
    "font-style",
    "font-size",
    "font-variant",
    "text-decoration",
    "text-transform",
    "letter-spacing",
    "opacity",
    "border-radius",
    "padding",
];

/// A validated CSS declaration (`property: value`), value normalized to
/// lower case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub property: &'static str,
    pub value: String,
}

/// Parse `css` (`prop: value; prop: value`) and keep the declarations that
/// pass the allowlist, in source order (a later duplicate replaces an
/// earlier one).
pub fn sanitize_declarations(css: &str) -> Vec<Declaration> {
    let mut out: Vec<Declaration> = Vec::new();
    for decl in css.split(';') {
        let Some((prop, value)) = decl.split_once(':') else {
            continue;
        };
        if let Some(d) = declaration(prop, value) {
            out.retain(|x| x.property != d.property);
            out.push(d);
        }
    }
    out
}

/// Validate one `property: value` pair.
pub fn declaration(property: &str, value: &str) -> Option<Declaration> {
    let prop = property.trim().to_ascii_lowercase();
    let property = *ALLOWED_PROPERTIES.iter().find(|p| **p == prop)?;
    let value = value.trim().to_ascii_lowercase();
    if value.is_empty() || value.len() > 64 || !value.chars().all(safe_value_char) {
        return None;
    }
    let ok = match property {
        "color" | "background-color" => is_color(&value),
        "font-weight" => {
            matches!(value.as_str(), "normal" | "bold" | "bolder" | "lighter")
                || value
                    .parse::<u16>()
                    .is_ok_and(|n| (100..=900).contains(&n) && n % 100 == 0)
        }
        "font-style" => matches!(value.as_str(), "normal" | "italic" | "oblique"),
        "font-size" => {
            is_length(&value)
                || matches!(
                    value.as_str(),
                    "xx-small"
                        | "x-small"
                        | "small"
                        | "medium"
                        | "large"
                        | "x-large"
                        | "xx-large"
                        | "smaller"
                        | "larger"
                )
        }
        "font-variant" => matches!(value.as_str(), "normal" | "small-caps"),
        "text-decoration" => value.split_whitespace().all(|w| {
            matches!(
                w,
                "none"
                    | "underline"
                    | "overline"
                    | "line-through"
                    | "solid"
                    | "dotted"
                    | "dashed"
                    | "wavy"
                    | "double"
            ) || is_color(w)
        }),
        "text-transform" => matches!(
            value.as_str(),
            "none" | "uppercase" | "lowercase" | "capitalize"
        ),
        "letter-spacing" => value == "normal" || is_length(&value),
        "opacity" => value.parse::<f64>().is_ok_and(|n| (0.0..=1.0).contains(&n)),
        "border-radius" | "padding" => {
            let parts: Vec<&str> = value.split_whitespace().collect();
            (1..=4).contains(&parts.len()) && parts.iter().all(|p| is_length(p))
        }
        _ => false,
    };
    ok.then_some(Declaration { property, value })
}

/// Serialize declarations for a `style` attribute (`a: b; c: d`).
pub fn to_style_attr(decls: &[Declaration]) -> String {
    decls
        .iter()
        .map(|d| format!("{}: {}", d.property, d.value))
        .collect::<Vec<_>>()
        .join("; ")
}

fn safe_value_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '#' | '.' | ',' | '%' | '(' | ')' | '-')
}

/// A CSS color: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()/rgba()/hsl()/hsla()`
/// with numeric arguments, or a named color (letters only, e.g. `red`,
/// `rebeccapurple`, `currentcolor`, `transparent`).
pub fn is_color(v: &str) -> bool {
    let v = v.trim().to_ascii_lowercase();
    if let Some(hex) = v.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    if let Some(args) = color_function_args(&v) {
        return (3..=4).contains(&args.len()) && args.iter().all(|a| is_number_or_percent(a));
    }
    !v.is_empty() && v.len() <= 24 && v.chars().all(|c| c.is_ascii_lowercase())
}

fn color_function_args(v: &str) -> Option<Vec<&str>> {
    let open = v.find('(')?;
    let name = &v[..open];
    if !matches!(name, "rgb" | "rgba" | "hsl" | "hsla") {
        return None;
    }
    let inner = v[open + 1..].strip_suffix(')')?;
    Some(
        inner
            .split([',', ' '])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect(),
    )
}

fn is_number_or_percent(s: &str) -> bool {
    let n = s.strip_suffix('%').unwrap_or(s);
    let n = n.strip_suffix("deg").unwrap_or(n);
    !n.is_empty() && n.parse::<f64>().is_ok_and(|x| x.is_finite() && x >= 0.0)
}

const LENGTH_UNITS: &[&str] = &[
    "px", "em", "rem", "%", "pt", "ex", "ch", "vw", "vh", "mm", "cm", "in",
];

/// A non-negative CSS length (`0`, `1.5em`, `12px`, `40%`, …).
pub fn is_length(v: &str) -> bool {
    split_length(v).is_some()
}

/// Split a length into number and unit (`"1.5em"` -> `(1.5, "em")`; `"0"` -> `(0, "")`).
pub fn split_length(v: &str) -> Option<(f64, &str)> {
    let v = v.trim();
    let idx = v
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(v.len());
    let (num, unit) = v.split_at(idx);
    let n: f64 = num.parse().ok()?;
    if !n.is_finite() || n > 10_000.0 {
        return None;
    }
    if unit.is_empty() {
        return (n == 0.0).then_some((n, unit));
    }
    LENGTH_UNITS.contains(&unit).then_some((n, unit))
}

/// A Typst length/relative/fraction for a validated CSS length (`fr` allowed):
/// `px` -> `pt` (×0.75), `rem` -> `em`, `%`, `em`, `pt`, `mm`, `cm`, `in`, `fr`
/// kept; other units return `None`.
pub fn typst_length(v: &str) -> Option<String> {
    let v = v.trim().to_ascii_lowercase();
    if let Some(n) = v.strip_suffix("fr") {
        let x: f64 = n.parse().ok()?;
        return (x.is_finite() && x > 0.0 && x <= 100.0).then(|| format!("{}fr", fmt_num(x)));
    }
    let (n, unit) = split_length(&v)?;
    let s = match unit {
        "" => "0pt".to_string(),
        "px" => format!("{}pt", fmt_num(n * 0.75)),
        "rem" => format!("{}em", fmt_num(n)),
        "%" | "em" | "pt" | "mm" | "cm" | "in" => format!("{}{unit}", fmt_num(n)),
        _ => return None,
    };
    Some(s)
}

fn fmt_num(n: f64) -> String {
    let s = format!("{n:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() { "0".into() } else { s.into() }
}

/// Typst named colors (the ones CSS shares).
const TYPST_NAMED_COLORS: &[&str] = &[
    "black", "gray", "silver", "white", "navy", "blue", "aqua", "teal", "purple", "fuchsia",
    "maroon", "red", "orange", "yellow", "olive", "green", "lime",
];

/// A Typst color expression for a validated CSS color: hex -> `rgb("#…")`,
/// `rgb(r, g, b)` -> `rgb(r, g, b)`, shared named colors kept. `None` for
/// colors Typst cannot express (other named colors, `hsl()`).
pub fn typst_color(v: &str) -> Option<String> {
    let v = v.trim().to_ascii_lowercase();
    if !is_color(&v) {
        return None;
    }
    if v.starts_with('#') {
        return Some(format!("rgb(\"{v}\")"));
    }
    if let Some(args) = color_function_args(&v) {
        if !v.starts_with("rgb") {
            return None;
        }
        let parts: Vec<String> = args
            .iter()
            .take(3)
            .map(|a| {
                if a.ends_with('%') {
                    (*a).to_string()
                } else {
                    let n: f64 = a.parse().unwrap_or(0.0);
                    fmt_num(n.min(255.0))
                }
            })
            .collect();
        return Some(format!("rgb({})", parts.join(", ")));
    }
    TYPST_NAMED_COLORS.contains(&v.as_str()).then_some(v)
}

/// Wrap Typst `content` (already Typst markup) in calls applying the
/// declarations Typst can express: `color`, `background-color`,
/// `font-weight`, `font-style`, `font-size`, `text-decoration`
/// (underline / overline / line-through), `text-transform`
/// (uppercase / lowercase) and `font-variant: small-caps`.
pub fn typst_wrap(decls: &[Declaration], content: &str) -> String {
    let mut text_args: Vec<String> = Vec::new();
    let mut out = format!("[{content}]");
    for d in decls {
        let v = d.value.as_str();
        match d.property {
            "color" => {
                if let Some(c) = typst_color(v) {
                    text_args.push(format!("fill: {c}"));
                }
            }
            "font-weight" => {
                let w = match v {
                    "bold" | "bolder" => Some("\"bold\"".to_string()),
                    "lighter" => Some("\"light\"".to_string()),
                    "normal" => Some("\"regular\"".to_string()),
                    n => n.parse::<u16>().ok().map(|n| n.to_string()),
                };
                if let Some(w) = w {
                    text_args.push(format!("weight: {w}"));
                }
            }
            "font-style" => {
                let s = if v == "normal" { "normal" } else { "italic" };
                text_args.push(format!("style: \"{s}\""));
            }
            "font-size" => {
                if let Some(l) = typst_length(v).filter(|l| !l.ends_with('%')) {
                    text_args.push(format!("size: {l}"));
                }
            }
            _ => {}
        }
    }
    if !text_args.is_empty() {
        out = format!("#text({})[{content}]", text_args.join(", "));
    }
    for d in decls {
        let v = d.value.as_str();
        out = match d.property {
            "background-color" => match typst_color(v) {
                Some(c) => format!("#highlight(fill: {c}){}", as_content_arg(&out)),
                None => out,
            },
            "text-decoration" => {
                let mut o = out;
                for word in v.split_whitespace() {
                    let f = match word {
                        "underline" => "underline",
                        "overline" => "overline",
                        "line-through" => "strike",
                        _ => continue,
                    };
                    o = format!("#{f}{}", as_content_arg(&o));
                }
                o
            }
            "text-transform" => match v {
                "uppercase" => format!("#upper{}", as_content_arg(&out)),
                "lowercase" => format!("#lower{}", as_content_arg(&out)),
                _ => out,
            },
            "font-variant" if v == "small-caps" => format!("#smallcaps{}", as_content_arg(&out)),
            _ => out,
        };
    }
    if out.starts_with('[') {
        // No Typst mapping applied: plain content.
        return content.to_string();
    }
    out
}

/// `[…]` content argument for a Typst call wrapping `inner` (a `#call[…]` or `[…]`).
fn as_content_arg(inner: &str) -> String {
    if inner.starts_with('[') {
        inner.to_string()
    } else {
        format!("[{inner}]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_allowlisted_typed_declarations() {
        let d = sanitize_declarations(
            "color: Red; background-color: #ff0; font-weight: 700; position: fixed; \
             background: url(javascript:alert(1)); color: expression(alert(1)); \
             font-size: 1.2em; opacity: 0.5; padding: 1px 2px; border-radius: 4px; junk",
        );
        assert_eq!(
            to_style_attr(&d),
            "color: red; background-color: #ff0; font-weight: 700; font-size: 1.2em; \
             opacity: 0.5; padding: 1px 2px; border-radius: 4px"
        );
    }

    #[test]
    fn rejects_unsafe_values() {
        for (p, v) in [
            ("color", "red\\3b"),
            ("color", "red /* x */"),
            ("color", "\"red\""),
            ("color", "rgb(1,2)"),
            ("color", "rgb(a,b,c)"),
            ("color", "#12"),
            ("color", "url(x)"),
            ("font-size", "10qq"),
            ("font-size", "-1px"),
            ("font-weight", "950"),
            ("opacity", "2"),
            ("padding", "1px 1px 1px 1px 1px"),
            ("text-decoration", "blink!"),
            ("letter-spacing", "lots"),
            ("font-style", "fancy"),
            ("text-transform", "rot13"),
            ("font-variant", "all-caps"),
            ("width", "10px"),
            ("color", ""),
        ] {
            assert!(declaration(p, v).is_none(), "{p}: {v}");
        }
        assert!(declaration("text-decoration", "underline wavy red").is_some());
        assert!(declaration("font-size", "large").is_some());
        assert!(declaration("letter-spacing", "normal").is_some());
        assert!(declaration("color", "hsl(120, 50%, 50%)").is_some());
        assert!(declaration("font-variant", "small-caps").is_some());
        assert!(declaration("text-transform", "uppercase").is_some());
        assert!(declaration("font-style", "italic").is_some());
    }

    #[test]
    fn lengths_and_colors_map_to_typst() {
        assert_eq!(typst_length("12px").as_deref(), Some("9pt"));
        assert_eq!(typst_length("1.5rem").as_deref(), Some("1.5em"));
        assert_eq!(typst_length("30%").as_deref(), Some("30%"));
        assert_eq!(typst_length("2fr").as_deref(), Some("2fr"));
        assert_eq!(typst_length("0").as_deref(), Some("0pt"));
        assert_eq!(typst_length("3vw"), None);
        assert_eq!(typst_length("xfr"), None);
        assert_eq!(typst_length("5"), None);
        assert_eq!(split_length("99999px"), None);
        assert_eq!(typst_color("#ABC").as_deref(), Some("rgb(\"#abc\")"));
        assert_eq!(
            typst_color("rgb(300, 0, 10%)").as_deref(),
            Some("rgb(255, 0, 10%)")
        );
        assert_eq!(typst_color("red").as_deref(), Some("red"));
        assert_eq!(typst_color("rebeccapurple"), None);
        assert_eq!(typst_color("hsl(1,2%,3%)"), None);
        assert_eq!(typst_color("#zz"), None);
    }

    #[test]
    fn typst_wrap_applies_supported_declarations() {
        let d = sanitize_declarations(
            "color: #f00; font-weight: bold; font-style: italic; font-size: 14px; \
             background-color: yellow; text-decoration: underline line-through; \
             text-transform: uppercase; font-variant: small-caps; opacity: 0.4",
        );
        assert_eq!(
            typst_wrap(&d, "x"),
            "#smallcaps[#upper[#strike[#underline[#highlight(fill: yellow)[#text(fill: rgb(\"#f00\"), weight: \"bold\", style: \"italic\", size: 10.5pt)[x]]]]]]"
        );
        let d = sanitize_declarations(
            "text-decoration: overline; font-weight: 300; text-transform: lowercase",
        );
        assert_eq!(
            typst_wrap(&d, "x"),
            "#lower[#overline[#text(weight: 300)[x]]]"
        );
        let d = sanitize_declarations("font-weight: lighter; font-style: normal");
        assert_eq!(
            typst_wrap(&d, "x"),
            "#text(weight: \"light\", style: \"normal\")[x]"
        );
        let d = sanitize_declarations("font-weight: normal; background-color: hsl(1,2%,3%)");
        assert_eq!(typst_wrap(&d, "x"), "#text(weight: \"regular\")[x]");
        // Nothing Typst can express: plain content.
        let d = sanitize_declarations("opacity: 0.5; text-transform: none");
        assert_eq!(typst_wrap(&d, "x"), "x");
        let d = sanitize_declarations("background-color: tomato");
        assert_eq!(typst_wrap(&d, "x"), "x");
        let d = sanitize_declarations("background-color: red");
        assert_eq!(typst_wrap(&d, "x"), "#highlight(fill: red)[x]");
    }
}
