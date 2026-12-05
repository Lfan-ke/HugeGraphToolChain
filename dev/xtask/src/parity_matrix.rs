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

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use difft::{ParityRow, ParityStatus, render_parity_matrix};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct ContractFixture {
    id: String,
    profile: String,
    #[serde(default)]
    upstream_ref: String,
    #[serde(default)]
    rust_target: String,
}

pub fn run() -> Result<(), String> {
    let root = workspace_root()?;
    let contracts_dir = root.join("tests").join("contracts");
    let mut rows: BTreeMap<(String, String), ParityRow> = BTreeMap::new();

    if contracts_dir.exists() {
        collect_fixtures(&contracts_dir, &mut rows)?;
    }

    let ordered: Vec<ParityRow> = rows.into_values().collect();
    let body = render_parity_matrix(&ordered);
    let doc = format!(
        "# HugeGraph Protocol Parity Matrix\n\n\
         Generated from `tests/contracts/` by `cargo run --manifest-path dev/xtask/Cargo.toml -- parity-matrix`.\n\n\
         {body}"
    );

    let out_dir = root.join("docs").join("compatibility");
    fs::create_dir_all(&out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;
    let out_file = out_dir.join("parity-matrix.md");
    fs::write(&out_file, doc)
        .map_err(|e| format!("failed to write {}: {e}", out_file.display()))?;
    println!(
        "parity-matrix: wrote {} rows to {}",
        ordered.len(),
        out_file.display()
    );
    Ok(())
}

fn collect_fixtures(
    dir: &Path,
    rows: &mut BTreeMap<(String, String), ParityRow>,
) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_fixtures(&path, rows)?;
            continue;
        }
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        let fixture: ContractFixture = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid contract JSON {}: {e}", path.display()))?;
        let version_dir = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_owned();
        let capability = format!("{} ({})", fixture.id, version_dir);
        let upstream_ref = if fixture.upstream_ref.is_empty() {
            format!("{} [{}]", fixture.id, fixture.profile)
        } else {
            fixture.upstream_ref
        };
        let rust_target = if fixture.rust_target.is_empty() {
            "hugegraph-client".to_owned()
        } else {
            fixture.rust_target
        };
        rows.insert(
            (capability.clone(), version_dir.clone()),
            ParityRow {
                capability,
                upstream_ref,
                rust_target,
                status: ParityStatus::Pass,
                notes: format!("profile={}", fixture.profile),
            },
        );
    }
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
