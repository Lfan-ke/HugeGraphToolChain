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
// Unless required by applicable law or agreed to in writing,
// software distributed under the License is distributed on an
// "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
// KIND, either express or implied.  See the License for the
// specific language governing permissions and limitations
// under the License.

#[cfg(feature = "cli")]
#[test]
fn cli_binary_help_version_and_usage_errors() {
    use std::process::Command;

    let bin = env!("CARGO_BIN_EXE_hugegraph");

    let help = Command::new(bin).arg("--help").output().unwrap();
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("Apache HugeGraph Rust CLI"));
    assert!(stdout.contains("backup"));
    assert!(stdout.contains("load"));

    let version = Command::new(bin).arg("--version").output().unwrap();
    assert!(version.status.success());

    let bad = Command::new(bin).arg("nonexistent-cmd").output().unwrap();
    assert!(!bad.status.success());
    assert_eq!(bad.status.code(), Some(2));
}
