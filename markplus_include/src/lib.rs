//! # markplus_include
//!
//! Include/embed processor for the MarkPlus ecosystem.
//!
//! Walks the AST produced by `markplus_core`, finds `fenced` nodes with
//! `name == "include"`, and replaces them with the content of the referenced
//! file. Also processes frontmatter tab definitions.
//!
//! ## Supported include types
//!
//! | Extension | Handler | Result |
//! |-----------|---------|--------|
//! | `.md` | `markplus_core::parse_document` | Merged AST + frontmatter |
//! | `.csv` | `markplus_core::read_csv_as_table_ast` | Table node |
//! | `.json` | `markplus_core::read_json_data_as_ast` | Table / def_list / fenced |
//! | `.mmd` | `markplus_core::mermaid` | Fenced mermaid node |
//! | Code files | `markplus_core::read_code_as_fenced_ast` | Fenced code node |
//!
//! ## Tab processing
//!
//! When frontmatter contains a `tabs` array, the original content becomes the
//! first tab ("Article" by default) and each tab file becomes a subsequent tab.

pub mod error;
pub mod frontmatter;
pub mod handlers;
pub mod processor;
pub mod resolve;

pub use processor::process_includes;
