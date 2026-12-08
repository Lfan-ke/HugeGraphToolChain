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

mod diff;
mod matrix;
mod wire;

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

pub use diff::{DiffEntry, DiffKind, diff_json, normalize_json_paths};
pub use matrix::{ParityRow, ParityStatus, render_parity_matrix};
pub use wire::{WireExpectation, WireRequest, assert_request_wire};

#[derive(Debug, Error)]
pub enum DifftError {
    #[error("failed to read fixture '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse JSON fixture '{path}': {source}")]
    Json {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("wire assertion failed: {0}")]
    WireMismatch(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fixture {
    pub name: String,
    #[serde(default)]
    pub ignored_paths: Vec<String>,
    pub expected: Value,
}

impl Fixture {
    pub fn from_json_str(raw: &str, name: impl Into<String>) -> Result<Self, DifftError> {
        let name = name.into();
        let mut fixture: Self = serde_json::from_str(raw).map_err(|source| DifftError::Json {
            path: name.clone(),
            source,
        })?;
        if fixture.name.is_empty() {
            fixture.name = name;
        }
        Ok(fixture)
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, DifftError> {
        let path_ref = path.as_ref();
        let path_str = path_ref.display().to_string();
        let raw = fs::read_to_string(path_ref).map_err(|source| DifftError::Io {
            path: path_str.clone(),
            source,
        })?;
        serde_json::from_str(&raw).map_err(|source| DifftError::Json {
            path: path_str,
            source,
        })
    }

    pub fn diff_actual(&self, actual: &Value) -> Vec<DiffEntry> {
        diff_json(&self.expected, actual, &self.ignored_paths)
    }
}

pub trait ContractNormalizer: Send + Sync {
    fn normalize(&self, payload: &mut Value);
}

#[derive(Debug, Clone, Default)]
pub struct DefaultNormalizer {
    pub paths: Vec<String>,
}

impl DefaultNormalizer {
    pub fn new(paths: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            paths: paths.into_iter().map(Into::into).collect(),
        }
    }

    pub fn standard() -> Self {
        Self::new(["$.task_id", "$.create", "$.update", "$.timestamp"])
    }
}

impl ContractNormalizer for DefaultNormalizer {
    fn normalize(&self, payload: &mut Value) {
        normalize_json_paths(payload, &self.paths);
    }
}

pub fn diff_with_normalizer(
    expected: &Value,
    actual: &Value,
    normalizer: &dyn ContractNormalizer,
) -> Vec<DiffEntry> {
    let mut lhs = expected.clone();
    let mut rhs = actual.clone();
    normalizer.normalize(&mut lhs);
    normalizer.normalize(&mut rhs);
    diff_json(&lhs, &rhs, &[])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    struct RedactStatusNormalizer;

    impl ContractNormalizer for RedactStatusNormalizer {
        fn normalize(&self, payload: &mut Value) {
            normalize_json_paths(payload, &["$.status.runtime_ms".to_owned()]);
        }
    }

    #[test]
    fn default_normalizer_masks_standard_dynamic_fields() {
        let expected = json!({
            "task_id": 101,
            "create": "2026-01-01T00:00:00Z",
            "update": "2026-01-01T00:00:01Z",
            "timestamp": 1111,
            "name": "person"
        });
        let actual = json!({
            "task_id": 999,
            "create": "2026-12-08T12:00:00Z",
            "update": "2026-12-08T12:00:01Z",
            "timestamp": 2222,
            "name": "person"
        });
        let diffs = diff_with_normalizer(&expected, &actual, &DefaultNormalizer::standard());
        assert!(diffs.is_empty(), "unexpected diffs: {diffs:?}");
    }

    #[test]
    fn custom_contract_normalizer_detects_non_normalized_diffs() {
        let expected = json!({ "status": { "runtime_ms": 12 }, "ok": true });
        let actual = json!({ "status": { "runtime_ms": 99 }, "ok": false });
        let diffs = diff_with_normalizer(&expected, &actual, &RedactStatusNormalizer);
        assert_eq!(diffs.len(), 1);
        assert_eq!(diffs[0].path, "$.ok");
    }
}
