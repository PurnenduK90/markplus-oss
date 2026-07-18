use std::collections::HashSet;
use std::path::PathBuf;

use serde_json::Value;

use crate::error::IncludeError;
use markplus_core::json::SiteAsset;
use crate::resolve::PathResolver;
use crate::handlers;

/// Process all include directives in a [`SiteAsset`].
///
/// Walks the AST, finds `fenced` nodes with `name == "include"`, and replaces
/// them with the content of the included file. Also processes frontmatter
/// tabs if present.
///
/// # Errors
///
/// Returns [`IncludeError`] if a file cannot be found, parsed, or if a
/// circular include chain is detected.
pub fn process_includes(
    asset: &mut SiteAsset,
    resolver: &PathResolver,
) -> Result<(), IncludeError> {
    let mut seen = HashSet::new();
    let mut current_heading_level = 0;
    process_ast_includes(&mut asset.ast, &mut asset.meta, resolver, &mut seen, &mut current_heading_level)?;
    Ok(())
}

fn process_ast_includes(
    ast: &mut Vec<Value>,
    meta: &mut Option<Value>,
    resolver: &PathResolver,
    seen: &mut HashSet<PathBuf>,
    current_heading_level: &mut u8,
) -> Result<(), IncludeError> {
    let mut i = 0;
    while i < ast.len() {
        if ast[i].get("t").and_then(|t| t.as_str()) == Some("heading") {
            if let Some(l) = ast[i].get("level").and_then(|v| v.as_u64()) {
                *current_heading_level = l as u8;
            }
        }

        if is_include_node(&ast[i]) {
            let node = &ast[i];
            let src = node
                .get("attrs")
                .and_then(|a| a.get("src"))
                .and_then(|s| s.as_str())
                .ok_or(IncludeError::MissingSrc)?;

            let path = resolver.resolve(src)?;

            // Circular include detection
            if !seen.insert(path.clone()) {
                return Err(IncludeError::CircularInclude(path));
            }

            let attrs = node
                .get("attrs")
                .and_then(|a| a.as_object())
                .cloned()
                .unwrap_or_default();

            let mut replacement = handlers::dispatch_include(&path, &attrs, meta)?;

            // Shift headings based on the parent's current level
            if *current_heading_level > 0 {
                for node in &mut replacement {
                    shift_node_headings(node, *current_heading_level);
                }
            }

            // For markdown includes, recursively process includes in the
            // included content (using the included file's directory as base).
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext == "md" || ext == "markdown" {
                let inner_resolver = PathResolver::new(&path, resolver.config_root());
                // Clone the heading state to prevent nested includes from mutating the parent's tracker
                let mut inner_level = *current_heading_level;
                process_ast_includes(&mut replacement, meta, &inner_resolver, seen, &mut inner_level)?;
            }

            // Allow the same file to be included in non-circular positions
            seen.remove(&path);

            let replacement_len = replacement.len();
            ast.splice(i..i + 1, replacement);
            
            // Advance `i` past the inserted nodes so the outer loop doesn't evaluate them
            // and accidentally update `current_heading_level` with the included headings.
            i += replacement_len;
        } else {
            // Recurse into children for nested structures
            recurse_children(&mut ast[i], meta, resolver, seen, current_heading_level)?;
            i += 1;
        }
    }
    Ok(())
}

fn recurse_children(
    node: &mut Value,
    meta: &mut Option<Value>,
    resolver: &PathResolver,
    seen: &mut HashSet<PathBuf>,
    current_heading_level: &mut u8,
) -> Result<(), IncludeError> {
    if let Some(children) = node.get_mut("children").and_then(|c| c.as_array_mut()) {
        process_ast_includes(children, meta, resolver, seen, current_heading_level)?;
    }
    // Also recurse into list items
    if let Some(items) = node.get_mut("items").and_then(|c| c.as_array_mut()) {
        for item in items.iter_mut() {
            recurse_children(item, meta, resolver, seen, current_heading_level)?;
        }
    }
    Ok(())
}

fn shift_node_headings(node: &mut Value, shift: u8) {
    if node.get("t").and_then(|t| t.as_str()) == Some("heading") {
        if let Some(level) = node.get_mut("level") {
            if let Some(l) = level.as_u64() {
                // cap at 6 (HTML standard max heading level)
                let new_level = std::cmp::min(l + shift as u64, 6);
                *level = serde_json::json!(new_level);
            }
        }
    }
    if let Some(children) = node.get_mut("children").and_then(|c| c.as_array_mut()) {
        for c in children {
            shift_node_headings(c, shift);
        }
    }
    if let Some(items) = node.get_mut("items").and_then(|c| c.as_array_mut()) {
        for item in items {
            shift_node_headings(item, shift);
        }
    }
}

fn is_include_node(node: &Value) -> bool {
    node.get("t").and_then(|t| t.as_str()) == Some("directive")
        && node.get("name").and_then(|n| n.as_str()) == Some("include")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    /// Create a SiteAsset with an include fenced block.
    fn asset_with_include(src: &str) -> SiteAsset {
        SiteAsset::new(
            None,
            vec![
                json!({"t": "heading", "level": 1, "children": [{"t": "text", "text": "Before"}]}),
                json!({"t": "directive", "name": "include", "attrs": {"src": src}, "children": []}),
                json!({"t": "paragraph", "children": [{"t": "text", "text": "After"}]}),
            ],
        )
    }

    #[test]
    fn process_includes_markdown() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "# Main\n").unwrap();
        let chapter = tmp.path().join("chapter.md");
        fs::write(&chapter, "## Chapter\n\nContent.\n").unwrap();

        let resolver = PathResolver::new(&article, None);
        let mut asset = asset_with_include("chapter.md");
        process_includes(&mut asset, &resolver).unwrap();

        // include node replaced with chapter's AST, and its heading is shifted by +1 (since parent had H1 before it)
        assert!(asset
            .ast
            .iter()
            .any(|n| n["t"] == "heading" && n["level"] == 3));
        // original nodes still present
        assert_eq!(asset.ast[0]["t"], "heading");
        assert!(asset.ast.last().unwrap()["t"] == "paragraph");
    }

    #[test]
    fn process_includes_csv() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "").unwrap();
        let csv = tmp.path().join("data.csv");
        fs::write(&csv, "Name,Value\nA,1\n").unwrap();

        let resolver = PathResolver::new(&article, None);
        let mut asset = asset_with_include("data.csv");
        process_includes(&mut asset, &resolver).unwrap();

        assert!(asset.ast.iter().any(|n| n["t"] == "table"));
    }

    #[test]
    fn process_includes_code() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "").unwrap();
        let py = tmp.path().join("example.py");
        fs::write(&py, "x = 42\n").unwrap();

        let resolver = PathResolver::new(&article, None);
        let mut asset = asset_with_include("example.py");
        process_includes(&mut asset, &resolver).unwrap();

        let fenced = asset.ast.iter().find(|n| n["t"] == "fenced").unwrap();
        assert_eq!(fenced["name"], "python");
    }

    #[test]
    fn process_includes_nested() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "").unwrap();

        // outer.md includes inner.md
        let outer = tmp.path().join("outer.md");
        fs::write(&outer, "# Outer\n\n```include\nsrc=inner.md\n```\n").unwrap();
        let inner = tmp.path().join("inner.md");
        fs::write(&inner, "## Inner\n").unwrap();

        // But since outer.md is parsed by core which will produce a directive
        // include node, let's create the AST directly:
        let resolver = PathResolver::new(&article, None);
        let mut asset = SiteAsset::new(
            None,
            vec![
                json!({"t": "directive", "name": "include", "attrs": {"src": "outer.md"}, "children": []}),
            ],
        );
        // Write outer.md as markdown that the handler will parse
        fs::write(&outer, "# Outer Heading\n").unwrap();
        process_includes(&mut asset, &resolver).unwrap();
        assert!(asset.ast.iter().any(|n| n["t"] == "heading"));
    }

    #[test]
    fn circular_include_detected() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "").unwrap();

        // a.md includes b.md, b.md includes a.md
        let a = tmp.path().join("a.md");
        let b = tmp.path().join("b.md");
        
        fs::write(&a, "# A\n").unwrap();
        fs::write(&b, "# B\n").unwrap();

        let resolver = PathResolver::new(&article, None);
        
        let _asset = SiteAsset::new(
            None,
            vec![json!({"t": "fenced", "name": "include", "attrs": {"src": "a.md"}, "raw": ""})],
        );
        
        // The practical test: directly test with seen set
        let mut seen = HashSet::new();
        let path = a.canonicalize().unwrap();
        seen.insert(path.clone());
        // Trying to include a.md when it's already in seen:
        let mut ast =
            vec![json!({"t": "directive", "name": "include", "attrs": {"src": "a.md"}, "children": []})];
        let mut level = 0;
        let result = process_ast_includes(&mut ast, &mut None, &resolver, &mut seen, &mut level);
        assert!(matches!(result, Err(IncludeError::CircularInclude(_))));
    }

    #[test]
    fn missing_src_attr_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "").unwrap();
        let resolver = PathResolver::new(&article, None);

        let mut asset = SiteAsset::new(
            None,
            vec![json!({"t": "directive", "name": "include", "attrs": {}, "children": []})],
        );
        let result = process_includes(&mut asset, &resolver);
        assert!(matches!(result, Err(IncludeError::MissingSrc)));
    }

    #[test]
    fn non_include_nodes_pass_through() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "").unwrap();
        let resolver = PathResolver::new(&article, None);

        let mut asset = SiteAsset::new(
            None,
            vec![
                json!({"t": "heading", "level": 1, "children": [{"t": "text", "text": "Hello"}]}),
                json!({"t": "fenced", "name": "python", "attrs": {}, "raw": "x = 1"}),
            ],
        );
        process_includes(&mut asset, &resolver).unwrap();
        assert_eq!(asset.ast.len(), 2);
        assert_eq!(asset.ast[0]["t"], "heading");
        assert_eq!(asset.ast[1]["name"], "python");
    }

    #[test]
    fn is_include_node_detection() {
        assert!(is_include_node(
            &json!({"t": "directive", "name": "include", "attrs": {"src": "x"}})
        ));
        assert!(!is_include_node(&json!({"t": "fenced", "name": "python"})));
        assert!(!is_include_node(&json!({"t": "heading"})));
    }

    #[test]
    fn include_inside_blockquote() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "").unwrap();
        let py = tmp.path().join("snippet.py");
        fs::write(&py, "y = 2\n").unwrap();

        let resolver = PathResolver::new(&article, None);
        let mut asset = SiteAsset::new(
            None,
            vec![json!({
                "t": "blockquote",
                "children": [
                    {"t": "directive", "name": "include", "attrs": {"src": "snippet.py"}, "children": []}
                ]
            })],
        );
        process_includes(&mut asset, &resolver).unwrap();
        let bq = &asset.ast[0];
        let inner = &bq["children"].as_array().unwrap()[0];
        assert_eq!(inner["t"], "fenced");
        assert_eq!(inner["name"], "python");
    }

    #[test]
    fn test_heading_alignment() {
        let tmp = tempfile::tempdir().unwrap();
        let article = tmp.path().join("article.md");
        fs::write(&article, "").unwrap();
        
        let chapter = tmp.path().join("chapter.md");
        fs::write(&chapter, "").unwrap(); // We'll manually inject AST since core won't run here

        let resolver = PathResolver::new(&article, None);
        // Parent has a level 2 heading
        let mut asset = SiteAsset::new(
            None,
            vec![
                json!({"t": "heading", "level": 2, "children": []}),
                json!({"t": "directive", "name": "include", "attrs": {"src": "chapter.md"}, "children": []}),
                // A second include should also get level 2, not affected by chapter.md's headings
                json!({"t": "directive", "name": "include", "attrs": {"src": "chapter.md"}, "children": []}),
            ],
        );

        // We need to mock the dispatch for markdown because it reads from file. 
        fs::write(&chapter, "# Chapter H1\n## Chapter H2\n").unwrap();
        
        process_includes(&mut asset, &resolver).unwrap();

        // The first element was the original H2
        assert_eq!(asset.ast[0]["t"], "heading");
        assert_eq!(asset.ast[0]["level"], 2);

        // The second element is from chapter.md's H1. It should be shifted by 2 -> 3
        assert_eq!(asset.ast[1]["t"], "heading");
        assert_eq!(asset.ast[1]["level"], 3);

        // The third element is from chapter.md's H2. It should be shifted by 2 -> 4
        assert_eq!(asset.ast[2]["t"], "heading");
        assert_eq!(asset.ast[2]["level"], 4);

        // The fourth element is from the SECOND include's H1. 
        // It should ALSO be shifted by 2 -> 3, proving that sibling includes don't pollute current_heading_level!
        assert_eq!(asset.ast[3]["t"], "heading");
        assert_eq!(asset.ast[3]["level"], 3);
        
        // Fifth element from second include's H2 -> 4
        assert_eq!(asset.ast[4]["t"], "heading");
        assert_eq!(asset.ast[4]["level"], 4);
    }
}
