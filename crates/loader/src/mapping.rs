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
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileFormat {
    #[default]
    Csv,
    Json,
    Ndjson,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceSpec {
    pub id: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    pub path: String,
    #[serde(default)]
    pub format: FileFormat,
    #[serde(default)]
    pub header: Vec<String>,
    #[serde(default)]
    pub skipped_regex: Option<String>,
}

fn default_kind() -> String {
    "file".to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteMode {
    #[default]
    Insert,
    Upsert,
    DeleteBeforeInsert,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct VertexMapping {
    pub source: String,
    pub label: String,
    #[serde(default)]
    pub id_field: Option<String>,
    #[serde(default)]
    pub field_mapping: BTreeMap<String, String>,
    #[serde(default)]
    pub value_mapping: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub null_values: Vec<String>,
    #[serde(default)]
    pub ignored: Vec<String>,
    #[serde(default)]
    pub write_mode: WriteMode,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EdgeMapping {
    pub source: String,
    pub label: String,
    pub source_label: String,
    pub target_label: String,
    pub source_field: String,
    pub target_field: String,
    #[serde(default)]
    pub field_mapping: BTreeMap<String, String>,
    #[serde(default)]
    pub null_values: Vec<String>,
    #[serde(default)]
    pub ignored: Vec<String>,
    #[serde(default)]
    pub write_mode: WriteMode,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LoadMapping {
    #[serde(default)]
    pub sources: Vec<SourceSpec>,
    #[serde(default)]
    pub vertices: Vec<VertexMapping>,
    #[serde(default)]
    pub edges: Vec<EdgeMapping>,
}

#[derive(Debug, Deserialize)]
struct LegacyStructFile {
    #[serde(default)]
    structs: Vec<LegacyStructEntry>,
}

#[derive(Debug, Deserialize)]
struct LegacyStructEntry {
    id: String,
    #[serde(default)]
    skip: bool,
    input: LegacyInput,
    #[serde(default)]
    vertices: Vec<LegacyVertex>,
    #[serde(default)]
    edges: Vec<LegacyEdge>,
}

#[derive(Debug, Deserialize)]
struct LegacyInput {
    #[serde(rename = "type", default = "default_kind")]
    kind: String,
    path: String,
    #[serde(default)]
    format: String,
    #[serde(default)]
    header: Vec<String>,
    #[serde(default)]
    skipped_line: Option<LegacySkippedLine>,
}

#[derive(Debug, Deserialize)]
struct LegacySkippedLine {
    regex: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LegacyVertex {
    label: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    field_mapping: BTreeMap<String, String>,
    #[serde(default)]
    value_mapping: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    null_values: Vec<String>,
    #[serde(default)]
    ignored: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct LegacyEdge {
    label: String,
    #[serde(default)]
    source: Vec<String>,
    #[serde(default)]
    target: Vec<String>,
    #[serde(default)]
    source_label: String,
    #[serde(default)]
    target_label: String,
    #[serde(default)]
    field_mapping: BTreeMap<String, String>,
    #[serde(default)]
    null_values: Vec<String>,
    #[serde(default)]
    ignored: Vec<String>,
}

impl LoadMapping {
    pub fn from_toml_str(raw: &str) -> hugegraph_common::Result<Self> {
        toml::from_str(raw).map_err(|e| {
            hugegraph_common::Error::new(
                hugegraph_common::ErrorKind::Codec,
                format!("invalid load.toml: {e}"),
            )
            .with_source(e)
        })
    }

    pub fn from_legacy_json_str(raw: &str) -> hugegraph_common::Result<Self> {
        let legacy: LegacyStructFile = serde_json::from_str(raw).map_err(|e| {
            hugegraph_common::Error::new(
                hugegraph_common::ErrorKind::Codec,
                format!("invalid struct.json: {e}"),
            )
            .with_source(e)
        })?;
        let mut mapping = Self::default();
        for entry in legacy.structs {
            if entry.skip {
                continue;
            }
            let fmt = match entry.input.format.to_ascii_uppercase().as_str() {
                "JSON" => FileFormat::Json,
                "NDJSON" => FileFormat::Ndjson,
                _ => FileFormat::Csv,
            };
            mapping.sources.push(SourceSpec {
                id: entry.id.clone(),
                kind: entry.input.kind,
                path: entry.input.path,
                format: fmt,
                header: entry.input.header,
                skipped_regex: entry.input.skipped_line.and_then(|s| s.regex),
            });
            for v in entry.vertices {
                mapping.vertices.push(VertexMapping {
                    source: entry.id.clone(),
                    label: v.label,
                    id_field: v.id,
                    field_mapping: v.field_mapping,
                    value_mapping: v.value_mapping,
                    null_values: v.null_values,
                    ignored: v.ignored,
                    write_mode: WriteMode::Insert,
                });
            }
            for e in entry.edges {
                mapping.edges.push(EdgeMapping {
                    source: entry.id.clone(),
                    label: e.label,
                    source_label: e.source_label,
                    target_label: e.target_label,
                    source_field: e.source.first().cloned().unwrap_or_default(),
                    target_field: e.target.first().cloned().unwrap_or_default(),
                    field_mapping: e.field_mapping,
                    null_values: e.null_values,
                    ignored: e.ignored,
                    write_mode: WriteMode::Insert,
                });
            }
        }
        Ok(mapping)
    }

    pub fn from_file(path: impl AsRef<std::path::Path>) -> hugegraph_common::Result<Self> {
        let path_ref: PathBuf = path.as_ref().to_path_buf();
        let raw = std::fs::read_to_string(&path_ref).map_err(|e| {
            hugegraph_common::Error::new(
                hugegraph_common::ErrorKind::Io,
                format!("failed to read mapping file: {e}"),
            )
            .with_file(path_ref.display().to_string())
            .with_source(e)
        })?;
        if path_ref.extension().and_then(|s| s.to_str()) == Some("json") {
            Self::from_legacy_json_str(&raw)
        } else {
            Self::from_toml_str(&raw)
        }
    }
}
