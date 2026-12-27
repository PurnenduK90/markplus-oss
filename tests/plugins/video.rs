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

use crate::common::*;

#[test]
fn file_plays_in_a_video_element() {
    let md = ":::video {src=a.mp4 title=Demo width=400}\nA *caption*\n:::\n";
    assert_eq!(
        html(md).body,
        "<figure class=\"mp-video\" style=\"width: 400px\">\n\
         <video src=\"a.mp4\" title=\"Demo\" controls preload=\"metadata\"><a href=\"a.mp4\">Demo</a></video>\n\
         <figcaption><p>A <em>caption</em></p></figcaption>\n</figure>\n"
    );
    let t = typst(md).body;
    assert!(t.contains("[*Video:* Demo"), "{t}");
}

#[test]
fn youtube_uses_the_no_cookie_player() {
    let md = ":::video {src=\"https://youtu.be/aqz-KE-bpKQ\"}\n:::\n";
    let out = html(md).body;
    assert!(
        out.contains("<iframe src=\"https://www.youtube-nocookie.com/embed/aqz-KE-bpKQ\""),
        "{out}"
    );
    assert!(!out.contains("figcaption"));
    assert!(
        typst(md)
            .body
            .contains("#link(\"https://youtu.be/aqz-KE-bpKQ\")")
    );
}

#[test]
fn other_sources_never_embed() {
    let out = html(":::video {src=\"https://example.com/watch\" title=\"<b>\"}\n:::\n").body;
    assert!(!out.contains("<iframe") && !out.contains("<video"), "{out}");
    assert!(out.contains("<a href=\"https://example.com/watch\">&lt;b&gt;</a>"));
    for md in [
        ":::video {src=\"javascript:x.mp4\"}\n:::\n",
        ":::video\n:::\n",
    ] {
        let out = html(md).body;
        assert!(
            out.contains("no usable") && !out.contains("javascript"),
            "{out}"
        );
    }
}
