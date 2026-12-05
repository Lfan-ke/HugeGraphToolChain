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

use std::fs;
use std::path::{Path, PathBuf};

pub fn run() -> Result<(), String> {
    let root = workspace_root()?;
    let required = [
        "LICENSE",
        "NOTICE",
        ".asf.yaml",
        "README.md",
        "Cargo.toml",
        "config/deny.toml",
        "config/rustfmt.toml",
        "config/clippy.toml",
        "config/licenserc.yaml",
        "dev/release/verify_rc.sh",
    ];
    for rel in required {
        let p = root.join(rel);
        if !p.exists() {
            return Err(format!("missing required ASF release file: {rel}"));
        }
    }

    let notice = fs::read_to_string(root.join("NOTICE"))
        .map_err(|e| format!("failed to read NOTICE: {e}"))?;
    if !notice.contains("Apache Software Foundation") {
        return Err("NOTICE must reference The Apache Software Foundation".to_owned());
    }

    crate::verify_deps::run()?;
    println!("release-check: all ASF release compliance checks passed");
    Ok(())
}

fn workspace_root() -> Result<PathBuf, String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot locate workspace root".to_owned())
}
