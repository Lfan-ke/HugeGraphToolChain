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

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use crate::error::{Error, ErrorKind, Result};

pub fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

pub fn fingerprint_file(path: impl AsRef<Path>) -> Result<String> {
    let path_ref = path.as_ref();
    let path_str = path_ref.display().to_string();
    let mut file = File::open(path_ref).map_err(|e| {
        Error::new(ErrorKind::Io, format!("failed to open file: {e}"))
            .with_file(path_str.clone())
            .with_source(e)
    })?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| {
            Error::new(ErrorKind::Io, format!("failed to read file: {e}"))
                .with_file(path_str.clone())
                .with_source(e)
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

pub fn write_atomic(path: impl AsRef<Path>, bytes: &[u8]) -> Result<()> {
    let target = path.as_ref();
    let target_str = target.display().to_string();
    let parent = target.parent().ok_or_else(|| {
        Error::new(ErrorKind::Io, "target path has no parent directory")
            .with_file(target_str.clone())
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        Error::new(ErrorKind::Io, format!("failed to create directory: {e}"))
            .with_file(parent.display().to_string())
            .with_source(e)
    })?;

    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("artifact");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));
    let mut file = File::create(&tmp_path).map_err(|e| {
        Error::new(ErrorKind::Io, format!("failed to create temp file: {e}"))
            .with_file(tmp_path.display().to_string())
            .with_source(e)
    })?;
    file.write_all(bytes).map_err(|e| {
        Error::new(ErrorKind::Io, format!("failed to write temp file: {e}"))
            .with_file(tmp_path.display().to_string())
            .with_source(e)
    })?;
    file.sync_all().map_err(|e| {
        Error::new(ErrorKind::Io, format!("failed to sync temp file: {e}"))
            .with_file(tmp_path.display().to_string())
            .with_source(e)
    })?;
    drop(file);

    fs::rename(&tmp_path, target).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        Error::new(ErrorKind::Io, format!("failed to rename temp file: {e}"))
            .with_file(target_str)
            .with_source(e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_atomic_and_fingerprint_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("state.json");
        write_atomic(&file, b"hello hugegraph").unwrap();
        let fp = fingerprint_file(&file).unwrap();
        assert_eq!(fp, blake3_hex(b"hello hugegraph"));
    }
}
