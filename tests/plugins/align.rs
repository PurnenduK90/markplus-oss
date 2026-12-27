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
fn align_wraps_blocks() {
    let out = html(":::align {to=right}\n**x**\n:::\n");
    assert_eq!(
        out.body,
        "<div class=\"mp-align mp-align-right\">\n<p><strong>x</strong></p>\n</div>\n"
    );
    assert!(out.assets.css[0].contains(".mp-align-right{text-align:right}"));
    // Center is the default, also for a value that is not a side.
    for md in [":::align\nx\n:::\n", ":::align {to=\"x;y\"}\nx\n:::\n"] {
        assert!(html(md).body.contains("mp-align-center"), "{md}");
        assert_eq!(typst(md).body, "#align(center)[\nx\n\n]\n\n");
    }
}
