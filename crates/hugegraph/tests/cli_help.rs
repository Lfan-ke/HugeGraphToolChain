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

fn walk_help(bin: &str, path: &[&str], visited: &mut usize) {
    let mut cmd = Command::new(bin);
    cmd.args(path).arg("--help");
    let out = cmd.output().expect("spawn hugegraph --help");
    assert!(
        out.status.success(),
        "help failed for {path:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    *visited += 1;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut in_commands = false;
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed == "Commands:" {
            in_commands = true;
            continue;
        }
        if in_commands {
            if trimmed.is_empty() {
                break;
            }
            if let Some(sub) = trimmed.split_whitespace().next()
                && sub != "help"
                && !sub.starts_with('-')
            {
                let mut next = path.to_vec();
                next.push(sub);
                walk_help(bin, &next, visited);
            }
        }
    }
}

#[test]
fn every_subcommand_help_succeeds_and_parses_global_flags() {
    let bin = env!("CARGO_BIN_EXE_hugegraph");
    let mut visited = 0usize;
    walk_help(bin, &[], &mut visited);
    assert!(
        visited >= 15,
        "expected recursive walk to visit >= 15 commands, visited {visited}"
    );

    let after_sub = Command::new(bin)
        .args(["version", "--format", "json", "--help"])
        .output()
        .unwrap();
    assert!(after_sub.status.success());

    let missing_arg = Command::new(bin).args(["import"]).output().unwrap();
    assert_eq!(missing_arg.status.code(), Some(2));
}
