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
use std::process::Command;

const FORBIDDEN_STALE_NAMES: &[&str] = &[
    "hg-client",
    "hg-loader",
    "hg-tools",
    "hg-common",
    "hg-backup",
    "hg-cli",
];

pub fn run() -> Result<(), String> {
    let root = workspace_root()?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());

    let doc_status = Command::new(&cargo)
        .args(["doc", "--workspace", "--no-deps", "--all-features"])
        .env("RUSTDOCFLAGS", "-D warnings")
        .current_dir(&root)
        .status()
        .map_err(|e| format!("failed to run cargo doc: {e}"))?;
    if !doc_status.success() {
        return Err("cargo doc failed with warnings or errors".to_owned());
    }

    let test_status = Command::new(&cargo)
        .args(["test", "--workspace", "--doc"])
        .current_dir(&root)
        .status()
        .map_err(|e| format!("failed to run cargo test --doc: {e}"))?;
    if !test_status.success() {
        return Err("cargo test --doc failed".to_owned());
    }

    let content_dir = root.join("docs/content");
    if content_dir.exists() {
        let mut md_files = Vec::new();
        collect_markdown(&content_dir, &mut md_files)?;
        check_forbidden_names(&md_files)?;
        compile_check_markdown_rust_snippets(&root, &cargo, &md_files)?;
    }

    println!("doc-check: all rustdoc, doctest, and markdown checks passed");
    Ok(())
}

fn collect_markdown(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_markdown(&path, out)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("md") {
            out.push(path);
        }
    }
    Ok(())
}

fn check_forbidden_names(files: &[PathBuf]) -> Result<(), String> {
    for path in files {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        for &stale in FORBIDDEN_STALE_NAMES {
            if text.contains(stale) {
                return Err(format!(
                    "stale identifier `{stale}` found in {}",
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

fn compile_check_markdown_rust_snippets(
    root: &Path,
    cargo: &str,
    files: &[PathBuf],
) -> Result<(), String> {
    let mut snippets = Vec::new();
    for path in files {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        let mut in_rust = false;
        let mut ignore = false;
        let mut buf = String::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if !in_rust {
                if let Some(rest) = trimmed.strip_prefix("```rust") {
                    let tags = rest.trim();
                    ignore = tags.contains("ignore");
                    in_rust = true;
                    buf.clear();
                }
            } else if trimmed.starts_with("```") {
                if !ignore && !buf.trim().is_empty() {
                    snippets.push((path.clone(), buf.clone()));
                }
                in_rust = false;
            } else {
                buf.push_str(line);
                buf.push('\n');
            }
        }
    }

    if snippets.is_empty() {
        return Ok(());
    }

    let tmp_dir = std::env::temp_dir().join("hugegraph-doc-snippet-check");
    let _ = fs::remove_dir_all(&tmp_dir);
    let bin_dir = tmp_dir.join("src/bin");
    fs::create_dir_all(&bin_dir).map_err(|e| e.to_string())?;

    let hugegraph_path = root
        .join("crates/hugegraph")
        .display()
        .to_string()
        .replace('\\', "/");
    let manifest = format!(
        "[package]\nname = \"doc-snippet-check\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n\
         [workspace]\n\n\
         [dependencies]\nhugegraph = {{ path = \"{hugegraph_path}\", features = [\"full\"] }}\n\
         tokio = {{ version = \"1\", features = [\"full\"] }}\n\
         serde_json = \"1\"\n"
    );
    fs::write(tmp_dir.join("Cargo.toml"), manifest).map_err(|e| e.to_string())?;

    for (idx, (_path, code)) in snippets.iter().enumerate() {
        let wrapped = if code.contains("fn main(") {
            code.clone()
        } else if code.contains(".await") {
            format!(
                "#[tokio::main]\nasync fn main() -> Result<(), Box<dyn std::error::Error>> {{\n{code}\nOk(())\n}}\n"
            )
        } else {
            format!("fn main() -> Result<(), Box<dyn std::error::Error>> {{\n{code}\nOk(())\n}}\n")
        };
        fs::write(bin_dir.join(format!("snippet_{idx}.rs")), wrapped).map_err(|e| e.to_string())?;
    }

    let target_dir = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target"));

    let status = Command::new(cargo)
        .args(["check", "--bins"])
        .env("CARGO_TARGET_DIR", target_dir)
        .current_dir(&tmp_dir)
        .status()
        .map_err(|e| format!("failed to compile-check markdown rust snippets: {e}"))?;
    let _ = fs::remove_dir_all(&tmp_dir);
    if !status.success() {
        return Err(
            "one or more fenced ```rust blocks in docs/content failed to compile".to_owned(),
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
