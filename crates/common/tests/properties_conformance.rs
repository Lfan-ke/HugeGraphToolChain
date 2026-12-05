// Licensed to the Apache Software Foundation (ASF) under one
// or more contributor license agreements.  See the NOTICE file
// distributed with this work for additional information
// regarding copyright ownership.  The ASF licenses this file
// to you under the Apache License, Version 2.0 (the
// "License"); you may not use this file except in compliance
// with the License.  You may obtain a copy of the License at
//
//   http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::path::{Path, PathBuf};

use hugegraph_common::parse_properties_file;

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/properties")
}

fn dump(dir: &Path) -> String {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("corpus")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "properties"))
        .collect();
    files.sort();

    let mut out = String::new();
    for file in files {
        let name = file
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        out.push_str(&format!("== {name}\n"));
        let properties = parse_properties_file(&file).expect("parse");
        for (key, value) in properties {
            out.push_str(&escape(&key));
            out.push('\t');
            out.push_str(&escape(&value));
            out.push('\n');
        }
    }
    out
}

fn escape(value: &str) -> String {
    let mut out = String::new();
    for unit in value.encode_utf16() {
        match unit {
            0x5c => out.push_str("\\\\"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0d => out.push_str("\\r"),
            unit if !(0x20..=0x7e).contains(&unit) => {
                out.push_str(&format!("\\u{unit:04x}"));
            }
            unit => out.push(char::from_u32(unit as u32).unwrap_or('?')),
        }
    }
    out
}

#[test]
fn matches_the_jvm_on_the_corpus() {
    let expected = std::fs::read_to_string(corpus().join("expected.txt")).expect("golden");
    let actual = dump(&corpus());
    assert_eq!(
        actual, expected,
        "properties parser disagrees with java.util.Properties"
    );
}
