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

#![cfg(feature = "cli")]

use std::process::Command;

fn url() -> Option<String> {
    let url = std::env::var("HUGEGRAPH_URL")
        .ok()
        .filter(|text| !text.is_empty());
    if url.is_none() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            eprintln!("HUGEGRAPH_URL not set, skipping cli_commands");
        });
    }
    url
}

fn run_cli(url: &str, args: &[&str]) -> String {
    let bin = env!("CARGO_BIN_EXE_hugegraph");
    let out = Command::new(bin)
        .args(["--url", url, "--format", "json"])
        .args(args)
        .output()
        .expect("spawn hugegraph");
    assert!(
        out.status.success(),
        "cli {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn cli_drives_live_server_end_to_end() {
    let Some(base_url) = url() else { return };
    let version = run_cli(&base_url, &["version"]);
    assert!(version.contains("versions"));

    let graphs = run_cli(&base_url, &["graph", "list"]);
    assert!(graphs.contains("hugegraph"));

    let doctor = run_cli(&base_url, &["doctor"]);
    assert!(doctor.contains("mode"));

    let gremlin = run_cli(&base_url, &["gremlin", "exec", "1 + 1"]);
    assert!(gremlin.contains('2'));
}
