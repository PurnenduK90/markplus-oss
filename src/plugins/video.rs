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

//! `video`: a video file, or a YouTube or Vimeo video.
//!
//! ```markdown
//! :::video {src=https://www.youtube.com/watch?v=aqz-KE-bpKQ title="Big Buck Bunny"}
//! An optional caption.
//! :::
//!
//! :::video {src=media/demo.mp4 width=400}
//! :::
//! ```
//!
//! | Attribute | Meaning |
//! |---|---|
//! | `src` | A YouTube or Vimeo page or embed URL, or a video file (`.mp4`, `.m4v`, `.webm`, `.ogv`, `.mov`) |
//! | `title` | Name of the video, for screen readers and PDF |
//! | `width` | A CSS length or percentage, or a number of pixels |
//!
//! **HTML**: a file plays in `<video controls>`. For YouTube and Vimeo the
//! embed URL is built here from the video's id, so a document cannot embed any
//! other page. YouTube uses its no-cookie host. Any other URL becomes a link.
//! **Typst** (PDF) shows a framed link.

use markplus_render::filters::{
    escape_html, escape_typst, escape_typst_string, sanitize_and_escape_href,
};
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use markplus_render::{Assets, Target};
use serde_json::Value;

use crate::Plugin;
use crate::plugins::css::is_length;
use crate::plugins::util::{attr_str, attr_text, html_id_class};

/// The built-in `video` plugin.
pub fn plugin() -> Plugin {
    Plugin::new("video").render(VideoPlugin)
}

/// Renders `video` directives.
#[derive(Debug, Clone, Copy, Default)]
pub struct VideoPlugin;

const VIDEO_CSS: &str = "\
.mp-video{margin:1em 0;max-width:100%}
.mp-video video{display:block;width:100%;height:auto}
.mp-video iframe{display:block;width:100%;aspect-ratio:16/9;border:0}
.mp-video figcaption{font-size:.9em;opacity:.8;margin-top:.4em}.mp-video figcaption>p{margin:0}
.mp-align-center>.mp-video{margin-left:auto;margin-right:auto}.mp-align-right>.mp-video{margin-left:auto}";

const FILE_TYPES: [&str; 5] = [".mp4", ".m4v", ".webm", ".ogv", ".mov"];

/// The embed URL for a YouTube or Vimeo video, built from its id.
fn embed_url(src: &str) -> Option<String> {
    let rest = src
        .strip_prefix("https://")
        .or_else(|| src.strip_prefix("http://"))
        .or_else(|| src.strip_prefix("//"))?;
    let rest = rest.split('#').next()?;
    let (location, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut parts = location.split('/');
    let host = parts.next()?.to_ascii_lowercase();
    let path: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
    let param = |key: &str| {
        query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    };
    match host.strip_prefix("www.").unwrap_or(&host) {
        "youtube.com" | "m.youtube.com" | "youtube-nocookie.com" | "youtu.be" => {
            let id = match path.as_slice() {
                ["watch"] => param("v")?,
                ["embed" | "shorts" | "live", id] => id,
                [id] if host == "youtu.be" => id,
                _ => return None,
            };
            let valid = id.len() == 11
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if !valid {
                return None;
            }
            let start = param("start")
                .or_else(|| param("t"))
                .and_then(|t| t.trim_end_matches('s').parse::<u32>().ok())
                .map(|t| format!("?start={t}"))
                .unwrap_or_default();
            Some(format!(
                "https://www.youtube-nocookie.com/embed/{id}{start}"
            ))
        }
        "vimeo.com" | "player.vimeo.com" => {
            // An unlisted video has a second, hexadecimal key.
            let (id, key) = match path.as_slice() {
                ["video", id] | [id] => (id, param("h")),
                [id, key] => (id, Some(*key)),
                _ => return None,
            };
            if id.is_empty() || id.len() > 15 || !id.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let key = match key {
                Some(k) if !k.is_empty() && k.bytes().all(|b| b.is_ascii_hexdigit()) => {
                    format!("?h={k}")
                }
                Some(_) => return None,
                None => String::new(),
            };
            Some(format!("https://player.vimeo.com/video/{id}{key}"))
        }
        _ => None,
    }
}

fn is_video_file(src: &str) -> bool {
    let path = src.split(['?', '#']).next().unwrap_or("");
    let path = path.to_ascii_lowercase();
    FILE_TYPES.iter().any(|ext| path.ends_with(ext))
}

fn width(node: &Value) -> Option<String> {
    let w = attr_text(node, "width")?.trim().to_ascii_lowercase();
    if w.parse::<u32>().is_ok() {
        return Some(format!("{w}px"));
    }
    is_length(&w).then_some(w)
}

impl RenderPlugin for VideoPlugin {
    fn name(&self) -> &str {
        "video"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let src = attr_str(node, "src").unwrap_or("").trim();
        let title = attr_str(node, "title").map(str::trim);
        let label = title.unwrap_or(src);
        let caption = cx.render_blocks_to_string(node_children(node));
        let caption = caption.trim_end();
        match cx.target() {
            Target::Html => {
                let href = sanitize_and_escape_href(src, false);
                let player = if href.is_empty() {
                    "<p>Video: no usable <code>src</code></p>".to_string()
                } else if let Some(url) = embed_url(src) {
                    format!(
                        "<iframe src=\"{}\" title=\"{}\" loading=\"lazy\" \
                         referrerpolicy=\"strict-origin-when-cross-origin\" \
                         allow=\"encrypted-media; fullscreen; picture-in-picture\" allowfullscreen></iframe>",
                        escape_html(&url),
                        escape_html(title.unwrap_or("Video")),
                    )
                } else if is_video_file(src) {
                    let title = title
                        .map(|t| format!(" title=\"{}\"", escape_html(t)))
                        .unwrap_or_default();
                    format!(
                        "<video src=\"{href}\"{title} controls preload=\"metadata\">\
                         <a href=\"{href}\">{}</a></video>",
                        escape_html(label)
                    )
                } else {
                    format!("<p><a href=\"{href}\">{}</a></p>", escape_html(label))
                };
                let style = width(node)
                    .map(|w| format!(" style=\"width: {}\"", escape_html(&w)))
                    .unwrap_or_default();
                cx.push_str(&format!(
                    "<figure{}{style}>\n{player}\n",
                    html_id_class(node, &["mp-video"])
                ));
                if !caption.is_empty() {
                    cx.push_str(&format!("<figcaption>{caption}</figcaption>\n"));
                }
                cx.push_str("</figure>\n");
            }
            Target::Typst => {
                let text = if src.is_empty() {
                    "no usable src".to_string()
                } else if src.starts_with("https://") || src.starts_with("http://") {
                    format!(
                        "#link(\"{}\")[{}]",
                        escape_typst_string(src),
                        escape_typst(label)
                    )
                } else {
                    escape_typst(label)
                };
                cx.push_str(&format!(
                    "#block(stroke: 0.5pt + luma(160), inset: 8pt, radius: 3pt)[*Video:* {text}"
                ));
                if !caption.is_empty() {
                    cx.push_str(&format!("\n\n{caption}\n"));
                }
                cx.push_str("]\n\n");
            }
        }
    }

    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        if target == Target::Html {
            a.push_css(VIDEO_CSS);
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embed_urls_come_from_valid_ids_only() {
        let yt = "https://www.youtube-nocookie.com/embed/aqz-KE-bpKQ";
        for src in [
            "https://www.youtube.com/watch?v=aqz-KE-bpKQ&list=x",
            "https://youtu.be/aqz-KE-bpKQ",
            "//www.youtube.com/embed/aqz-KE-bpKQ?rel=0",
            "https://m.youtube.com/shorts/aqz-KE-bpKQ",
        ] {
            assert_eq!(embed_url(src).as_deref(), Some(yt), "{src}");
        }
        assert_eq!(
            embed_url("https://youtu.be/aqz-KE-bpKQ?t=30s"),
            Some(format!("{yt}?start=30"))
        );
        assert_eq!(
            embed_url("https://vimeo.com/76979871").as_deref(),
            Some("https://player.vimeo.com/video/76979871")
        );
        assert_eq!(
            embed_url("https://player.vimeo.com/video/76979871?h=8272103f6e").as_deref(),
            Some("https://player.vimeo.com/video/76979871?h=8272103f6e")
        );
        for src in [
            "https://youtube.com.example.com/embed/aqz-KE-bpKQ",
            "https://example.com/youtube.com/embed/aqz-KE-bpKQ",
            "https://user@youtube.com/embed/aqz-KE-bpKQ",
            "https://www.youtube.com/embed/aqz-KE-bp\"Q",
            "https://www.youtube.com/embed/short",
            "https://www.youtube.com/redirect?q=x",
            "https://vimeo.com/abc",
            "https://vimeo.com/1?h=\"x",
            "javascript:alert(1)",
        ] {
            assert_eq!(embed_url(src), None, "{src}");
        }
    }
}
