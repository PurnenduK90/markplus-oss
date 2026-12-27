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

//! Small helpers shared by the plugins: attribute access, escaped `id` /
//! `class` output, stable per-node ids and AST walking.

use std::fmt::Write;

use markplus_render::blocks::attrs::sanitize_class_token;
use markplus_render::filters::escape_html;
use serde_json::Value;

/// `node.attrs[key]`, if present.
pub(crate) fn attr<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    node.get("attrs").and_then(|a| a.get(key))
}

/// `node.attrs[key]` as a non-empty string (numbers are not converted).
pub(crate) fn attr_str<'a>(node: &'a Value, key: &str) -> Option<&'a str> {
    attr(node, key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
}

/// `node.attrs[key]` as text: strings as-is, numbers and booleans formatted.
pub(crate) fn attr_text(node: &Value, key: &str) -> Option<String> {
    match attr(node, key)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// `node.attrs[key]` as a boolean: `true`/`false`, a bare flag, or the
/// strings `"true"`/`"false"`/`"yes"`/`"no"`/`"1"`/`"0"`.
pub(crate) fn attr_bool(node: &Value, key: &str) -> Option<bool> {
    match attr(node, key)? {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => Some(n.as_f64() != Some(0.0)),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" | "1" | "on" => Some(true),
            "false" | "no" | "0" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// `true` when `node.classes` contains `class`.
pub(crate) fn has_class(node: &Value, class: &str) -> bool {
    node.get("classes")
        .and_then(Value::as_array)
        .is_some_and(|c| c.iter().any(|v| v.as_str() == Some(class)))
}

/// `node.name` (empty when absent).
pub(crate) fn node_name(node: &Value) -> &str {
    node.get("name").and_then(Value::as_str).unwrap_or("")
}

/// `node.t` (empty when absent).
pub(crate) fn node_type(node: &Value) -> &str {
    node.get("t").and_then(Value::as_str).unwrap_or("")
}

/// The author's `id`, if any.
pub(crate) fn node_id(node: &Value) -> Option<&str> {
    node.get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// ` id="…" class="…"` for an HTML opening tag: the node's own `id`, then
/// `base` classes followed by the node's `classes` (each escaped).
pub(crate) fn html_id_class(node: &Value, base: &[&str]) -> String {
    let mut out = String::new();
    if let Some(id) = node_id(node) {
        write!(out, " id=\"{}\"", escape_html(id)).unwrap();
    }
    out.push_str(&html_class(node, base));
    out
}

/// ` class="…"`: `base` classes followed by the node's `classes` (escaped);
/// empty when there are none.
pub(crate) fn html_class(node: &Value, base: &[&str]) -> String {
    let mut out = String::new();
    let mut classes: Vec<String> = base
        .iter()
        .filter(|c| !c.is_empty())
        .map(|c| (*c).to_string())
        .collect();
    if let Some(extra) = node.get("classes").and_then(Value::as_array) {
        for c in extra.iter().filter_map(Value::as_str) {
            if !c.is_empty() && !classes.iter().any(|x| x == c) {
                classes.push(c.to_string());
            }
        }
    }
    if !classes.is_empty() {
        write!(out, " class=\"{}\"", escape_html(&classes.join(" "))).unwrap();
    }
    out
}

/// A class-safe token (`[A-Za-z0-9_-]`), lower-cased.
pub(crate) fn class_token(s: &str) -> String {
    sanitize_class_token(&s.to_ascii_lowercase())
}

/// A deterministic id base for elements a plugin generates (tab buttons,
/// panels): the author's `id`, else `<prefix>-<range start>`, else
/// `<prefix>-<hash of the node>`.
///
/// `markplus_render` has no document-scoped id allocator for plugins, so two
/// identical generated nodes without `id` or `range` share an id.
pub(crate) fn node_uid(node: &Value, prefix: &str) -> String {
    if let Some(id) = node_id(node) {
        return class_token(id);
    }
    if let Some(start) = node
        .get("range")
        .and_then(Value::as_array)
        .and_then(|r| r.first())
        .and_then(Value::as_u64)
    {
        return format!("{prefix}-{start}");
    }
    format!(
        "{prefix}-{:x}",
        fnv1a(node.to_string().as_bytes()) & 0xffff_ffff
    )
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// The node's source byte range.
pub(crate) fn node_range(node: &Value) -> Option<[usize; 2]> {
    let a = node.get("range")?.as_array()?;
    Some([a.first()?.as_u64()? as usize, a.get(1)?.as_u64()? as usize])
}

/// Visit every node of a block array depth-first, in document order, through
/// `children`, `items`, `headers` and `rows` (pre-order: the node is visited
/// before its children).
pub(crate) fn walk_mut(nodes: &mut [Value], f: &mut impl FnMut(&mut Value)) {
    for node in nodes {
        f(node);
        walk_children_mut(node, f);
    }
}

fn walk_children_mut(node: &mut Value, f: &mut impl FnMut(&mut Value)) {
    let Some(obj) = node.as_object_mut() else {
        return;
    };
    for field in ["children", "items", "headers"] {
        if let Some(Value::Array(kids)) = obj.get_mut(field) {
            walk_mut(kids, f);
        }
    }
    if let Some(Value::Array(rows)) = obj.get_mut("rows") {
        for row in rows {
            if let Value::Array(cells) = row {
                walk_mut(cells, f);
            }
        }
    }
}

/// Capitalize the first character (`"note"` -> `"Note"`).
pub(crate) fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn attribute_helpers() {
        let n = json!({
            "t": "directive", "name": "x", "id": "a b", "classes": ["k", "k"],
            "attrs": { "s": "v", "n": 3, "f": true, "y": "yes", "z": "0", "e": " ", "o": {} }
        });
        assert_eq!(attr_str(&n, "s"), Some("v"));
        assert_eq!(attr_str(&n, "e"), None);
        assert_eq!(attr_text(&n, "n").as_deref(), Some("3"));
        assert_eq!(attr_text(&n, "f"), None);
        assert_eq!(attr_bool(&n, "f"), Some(true));
        assert_eq!(attr_bool(&n, "y"), Some(true));
        assert_eq!(attr_bool(&n, "z"), Some(false));
        assert_eq!(attr_bool(&n, "n"), Some(true));
        assert_eq!(attr_bool(&n, "s"), None);
        assert_eq!(attr_bool(&n, "o"), None);
        assert!(has_class(&n, "k"));
        assert!(!has_class(&n, "q"));
        assert_eq!(node_name(&n), "x");
        assert_eq!(node_type(&n), "directive");
        assert_eq!(
            html_id_class(&n, &["base", ""]),
            " id=\"a b\" class=\"base k\""
        );
        assert_eq!(html_id_class(&json!({}), &[]), "");
        assert_eq!(node_uid(&n, "p"), "a-b");
        assert_eq!(node_uid(&json!({ "range": [7, 9] }), "p"), "p-7");
        let h = node_uid(&json!({ "t": "x" }), "p");
        assert!(h.starts_with("p-") && h.len() > 2);
        assert_eq!(capitalize("note"), "Note");
        assert_eq!(capitalize(""), "");
    }

    #[test]
    fn walk_visits_all_containers() {
        let mut ast = vec![json!({
            "t": "table", "headers": [{ "t": "_cell", "children": [{ "t": "text", "text": "h" }] }],
            "rows": [[{ "t": "_cell", "children": [{ "t": "text", "text": "c" }] }]],
            "items": [{ "t": "list_item", "children": [] }]
        })];
        let mut seen = Vec::new();
        walk_mut(&mut ast, &mut |n| seen.push(node_type(n).to_string()));
        assert_eq!(
            seen,
            ["table", "list_item", "_cell", "text", "_cell", "text"]
        );
        walk_mut(&mut [json!(1)], &mut |_| {});
    }
}
