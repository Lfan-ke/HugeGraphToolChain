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

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const FORBIDDEN_AGENT_PATHS: &[&str] = &[
    "AGENTS.md",
    "CLAUDE.md",
    "GEMINI.md",
    "DESIGN.md",
    ".claude",
    ".agents",
    ".workbuddy",
    ".goal-task",
    ".idea",
    ".serena",
    "Cargo.lock",
];

pub fn run() -> Result<(), String> {
    let root = workspace_root()?;
    verify_root_toml(&root)?;
    verify_crate_dag(&root)?;
    verify_zero_unsafe(&root)?;
    verify_safety_comments(&root)?;
    verify_formal_verification_deps(&root)?;
    verify_git_hygiene(&root)?;
    println!("verify-deps: all checks passed");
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

fn verify_root_toml(root: &Path) -> Result<(), String> {
    let path = root.join("Cargo.toml");
    let raw =
        fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let parsed: toml::Value =
        toml::from_str(&raw).map_err(|e| format!("invalid {}: {e}", path.display()))?;

    let deps = parsed
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(toml::Value::as_table)
        .ok_or_else(|| "Cargo.toml missing [workspace.dependencies]".to_owned())?;

    for (name, val) in deps {
        let tbl = val.as_table().ok_or_else(|| {
            format!("Cargo.toml [workspace.dependencies].{name} must be an inline table")
        })?;
        let ver = tbl
            .get("version")
            .and_then(toml::Value::as_str)
            .ok_or_else(|| {
                format!("Cargo.toml [workspace.dependencies].{name} missing string version")
            })?;
        if !is_two_part_version(ver) {
            return Err(format!(
                "Cargo.toml [workspace.dependencies].{name} version '{ver}' must be x.y (two parts)"
            ));
        }
    }
    Ok(())
}

fn is_two_part_version(v: &str) -> bool {
    let mut parts = v.split('.');
    let Some(major) = parts.next() else {
        return false;
    };
    let Some(minor) = parts.next() else {
        return false;
    };
    parts.next().is_none()
        && !major.is_empty()
        && !minor.is_empty()
        && major.bytes().all(|b| b.is_ascii_digit())
        && minor.bytes().all(|b| b.is_ascii_digit())
}

fn verify_crate_dag(root: &Path) -> Result<(), String> {
    let rules: BTreeMap<&str, (&[&str], &[&str])> = BTreeMap::from([
        ("hugegraph-common", (&[][..], &["tokio"][..])),
        (
            "hugegraph-model",
            (&["hugegraph-common"][..], &["tokio"][..]),
        ),
        (
            "hugegraph-transport",
            (&["hugegraph-common"][..], &["hugegraph-model"][..]),
        ),
        ("gremlin", (&[][..], &[][..])),
        ("difft", (&[][..], &[][..])),
        ("hugegraph-macros", (&[][..], &[][..])),
        (
            "hugegraph-client",
            (
                &[
                    "hugegraph-common",
                    "hugegraph-model",
                    "hugegraph-transport",
                    "gremlin",
                ][..],
                &["hugegraph-loader", "hugegraph-backup", "hugegraph-tools"][..],
            ),
        ),
        (
            "hugegraph-backup",
            (
                &["hugegraph-common", "hugegraph-model"][..],
                &["hugegraph-client", "hugegraph-transport", "reqwest"][..],
            ),
        ),
        (
            "hugegraph-loader",
            (
                &["hugegraph-common", "hugegraph-model", "hugegraph-client"][..],
                &["hugegraph-backup", "hugegraph-tools"][..],
            ),
        ),
        (
            "hugegraph-tools",
            (
                &[
                    "hugegraph-common",
                    "hugegraph-model",
                    "hugegraph-client",
                    "hugegraph-backup",
                ][..],
                &["hugegraph-loader"][..],
            ),
        ),
        (
            "hugegraph",
            (
                &[
                    "hugegraph-common",
                    "hugegraph-model",
                    "hugegraph-macros",
                    "gremlin",
                    "hugegraph-client",
                    "hugegraph-backup",
                    "hugegraph-loader",
                    "hugegraph-tools",
                ][..],
                &[][..],
            ),
        ),
        (
            "hugegraph-ffi",
            (
                &[
                    "hugegraph-common",
                    "hugegraph-model",
                    "hugegraph-transport",
                    "hugegraph-client",
                    "hugegraph-loader",
                ][..],
                &["hugegraph-backup", "hugegraph-tools", "hugegraph"][..],
            ),
        ),
    ]);

    let crates_dir = root.join("crates");
    if !crates_dir.exists() {
        return Ok(());
    }

    for entry in fs::read_dir(&crates_dir)
        .map_err(|e| format!("failed to list {}: {e}", crates_dir.display()))?
    {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let cargo_path = entry.path().join("Cargo.toml");
        if !cargo_path.exists() {
            continue;
        }
        let raw = fs::read_to_string(&cargo_path)
            .map_err(|e| format!("failed to read {}: {e}", cargo_path.display()))?;
        let parsed: toml::Value =
            toml::from_str(&raw).map_err(|e| format!("invalid {}: {e}", cargo_path.display()))?;
        let pkg_name = parsed
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str)
            .ok_or_else(|| format!("{} missing package.name", cargo_path.display()))?;

        let Some(&(allowed_hg, forbidden)) = rules.get(pkg_name) else {
            continue;
        };

        let mut direct_deps = BTreeSet::new();
        for section in ["dependencies", "build-dependencies"] {
            if let Some(tbl) = parsed.get(section).and_then(toml::Value::as_table) {
                for dep_name in tbl.keys() {
                    direct_deps.insert(dep_name.as_str());
                }
            }
        }

        for dep in &direct_deps {
            if forbidden.contains(dep) {
                return Err(format!(
                    "{pkg_name} must not depend on '{dep}' (in {})",
                    cargo_path.display()
                ));
            }
            if dep.starts_with("hugegraph-") && !allowed_hg.contains(dep) {
                return Err(format!(
                    "{pkg_name} has disallowed hugegraph dependency '{dep}' (in {})",
                    cargo_path.display()
                ));
            }
        }
    }
    Ok(())
}

fn verify_zero_unsafe(root: &Path) -> Result<(), String> {
    let crates_dir = root.join("crates");
    if !crates_dir.exists() {
        return Ok(());
    }
    scan_dir_for_unsafe(&crates_dir, &crates_dir)
}

fn verify_safety_comments(root: &Path) -> Result<(), String> {
    for rel in ["crates/verify/src", "crates/verify/tests"] {
        let dir = root.join(rel);
        if !dir.exists() {
            continue;
        }
        for entry in
            fs::read_dir(&dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))?
        {
            let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            let raw = fs::read_to_string(&path)
                .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            let lines: Vec<&str> = raw.lines().collect();
            for (idx, line) in lines.iter().enumerate() {
                let trimmed = line.trim();
                if trimmed.starts_with("//") || trimmed.starts_with("#[unsafe") {
                    continue;
                }
                let has_unsafe_block = trimmed.starts_with("unsafe {")
                    || trimmed.contains(" unsafe {")
                    || trimmed.starts_with("unsafe{");
                if has_unsafe_block {
                    let prev = idx
                        .checked_sub(1)
                        .and_then(|i| lines.get(i))
                        .map(|l| l.trim())
                        .unwrap_or("");
                    let prev2 = idx
                        .checked_sub(2)
                        .and_then(|i| lines.get(i))
                        .map(|l| l.trim())
                        .unwrap_or("");
                    if !prev.starts_with("// SAFETY:") && !prev2.starts_with("// SAFETY:") {
                        return Err(format!(
                            "unsafe block missing preceding `// SAFETY:` comment at {}:{}",
                            path.display(),
                            idx + 1
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn verify_formal_verification_deps(root: &Path) -> Result<(), String> {
    let verify_toml = root.join("crates/verify/Cargo.toml");
    let raw = fs::read_to_string(&verify_toml)
        .map_err(|e| format!("failed to read {}: {e}", verify_toml.display()))?;
    let parsed: toml::Value =
        toml::from_str(&raw).map_err(|e| format!("invalid {}: {e}", verify_toml.display()))?;
    let dev_deps = parsed
        .get("dev-dependencies")
        .and_then(toml::Value::as_table)
        .ok_or_else(|| "crates/verify/Cargo.toml missing [dev-dependencies]".to_owned())?;
    for required in ["bolero", "loom"] {
        if !dev_deps.contains_key(required) {
            return Err(format!(
                "crates/verify/Cargo.toml [dev-dependencies] missing formal verification crate `{required}`"
            ));
        }
    }

    let proofs_rs = root.join("crates/verify/src/proofs.rs");
    let proofs_raw = fs::read_to_string(&proofs_rs)
        .map_err(|e| format!("failed to read {}: {e}", proofs_rs.display()))?;
    if !proofs_raw.contains("#[kani::proof]") {
        return Err("crates/verify/src/proofs.rs missing #[kani::proof] harnesses".to_owned());
    }

    let formal_test = root.join("crates/verify/tests/formal_verification.rs");
    let formal_raw = fs::read_to_string(&formal_test)
        .map_err(|e| format!("failed to read {}: {e}", formal_test.display()))?;
    if !formal_raw.contains("bolero::check!") || !formal_raw.contains("loom::model") {
        return Err(
            "crates/verify/tests/formal_verification.rs must run both bolero::check! and loom::model"
                .to_owned(),
        );
    }

    let verus_rs = root.join("crates/verify/verus/invariants.rs");
    let verus_raw = fs::read_to_string(&verus_rs)
        .map_err(|e| format!("failed to read {}: {e}", verus_rs.display()))?;
    if !verus_raw.contains("verus!") {
        return Err("crates/verify/verus/invariants.rs missing verus! proof module".to_owned());
    }
    Ok(())
}

fn scan_dir_for_unsafe(crates_root: &Path, dir: &Path) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            if path.strip_prefix(crates_root).ok().and_then(|p| p.to_str()) == Some("verify") {
                continue;
            }
            scan_dir_for_unsafe(crates_root, &path)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            let raw = fs::read_to_string(&path)
                .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            for (idx, line) in raw.lines().enumerate() {
                let trimmed = line.trim();
                if trimmed.starts_with("//") || trimmed.contains("unsafe_code") {
                    continue;
                }
                if trimmed.starts_with("unsafe ")
                    || trimmed.starts_with("unsafe{")
                    || trimmed.contains(" unsafe ")
                    || trimmed.contains(" unsafe{")
                {
                    return Err(format!(
                        "unsafe usage found outside crates/verify at {}:{}",
                        path.display(),
                        idx + 1
                    ));
                }
            }
        }
    }
    Ok(())
}

fn verify_git_hygiene(root: &Path) -> Result<(), String> {
    if !root.join(".git").exists() {
        for forbidden in FORBIDDEN_AGENT_PATHS {
            if *forbidden == "Cargo.lock" {
                continue;
            }
            if root.join(forbidden).exists() {
                return Err(format!(
                    "forbidden agent/IDE path present in release tree: {forbidden}"
                ));
            }
        }
        return Ok(());
    }
    let out = Command::new("git")
        .args(["ls-files"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("failed to execute git ls-files: {e}"))?;
    if !out.status.success() {
        return Err("git ls-files returned non-zero status".to_owned());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    for tracked in stdout.lines() {
        for forbidden in FORBIDDEN_AGENT_PATHS {
            if tracked == *forbidden || tracked.starts_with(&format!("{forbidden}/")) {
                return Err(format!(
                    "forbidden agent/IDE path tracked in git: {tracked}"
                ));
            }
        }
    }
    Ok(())
}
