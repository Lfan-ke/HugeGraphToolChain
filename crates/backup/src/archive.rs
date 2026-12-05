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

use std::sync::Arc;

use hugegraph_common::{Error, ErrorKind, RelPath, Result, blake3_hex};
use hugegraph_model::{Edge, SchemaSnapshot, Vertex};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::manifest::{AuthBackupBundle, BackupCompression, BackupManifest, ShardKind, ShardMeta};
use crate::store::ArchiveStore;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ArchiveFormatMode {
    #[default]
    NativeV1,
    LegacyJava,
}

#[derive(Debug)]
pub struct ArchiveWriter {
    store: Arc<dyn ArchiveStore>,
    manifest: BackupManifest,
    format: ArchiveFormatMode,
}

impl ArchiveWriter {
    pub fn new(
        store: Arc<dyn ArchiveStore>,
        snapshot_id: impl Into<String>,
        graphspace: impl Into<String>,
        graph: impl Into<String>,
        compression: BackupCompression,
    ) -> Self {
        Self {
            store,
            manifest: BackupManifest {
                format_version: 1,
                snapshot_id: snapshot_id.into(),
                parent_snapshot_id: None,
                server_version: "1.8.0".to_owned(),
                graphspace: graphspace.into(),
                graph: graph.into(),
                compression,
                schema_files: Vec::new(),
                shards: Vec::new(),
            },
            format: ArchiveFormatMode::NativeV1,
        }
    }

    pub fn with_format(mut self, format: ArchiveFormatMode) -> Self {
        self.format = format;
        self
    }

    pub fn with_parent_snapshot(mut self, parent_id: impl Into<String>) -> Self {
        self.manifest.parent_snapshot_id = Some(parent_id.into());
        self
    }

    pub async fn write_schema(&mut self, schema: &SchemaSnapshot) -> Result<()> {
        let entries: [(&str, Vec<u8>); 4] = match self.format {
            ArchiveFormatMode::NativeV1 => [
                (
                    "schema/property_keys.json",
                    to_json_bytes(&schema.propertykeys)?,
                ),
                (
                    "schema/vertex_labels.json",
                    to_json_bytes(&schema.vertexlabels)?,
                ),
                (
                    "schema/edge_labels.json",
                    to_json_bytes(&schema.edgelabels)?,
                ),
                (
                    "schema/index_labels.json",
                    to_json_bytes(&schema.indexlabels)?,
                ),
            ],
            ArchiveFormatMode::LegacyJava => [
                (
                    "property_keys",
                    to_json_bytes(&json!({ "propertykeys": &schema.propertykeys }))?,
                ),
                (
                    "vertex_labels",
                    to_json_bytes(&json!({ "vertexlabels": &schema.vertexlabels }))?,
                ),
                (
                    "edge_labels",
                    to_json_bytes(&json!({ "edgelabels": &schema.edgelabels }))?,
                ),
                (
                    "index_labels",
                    to_json_bytes(&json!({ "indexlabels": &schema.indexlabels }))?,
                ),
            ],
        };
        for (path, bytes) in entries {
            let rel = RelPath::parse(path)?;
            self.store.write_part(&rel, &bytes).await?;
            if !self.manifest.schema_files.iter().any(|p| p == path) {
                self.manifest.schema_files.push(path.to_owned());
            }
        }
        Ok(())
    }

    pub async fn write_vertex_shard(
        &mut self,
        shard_index: usize,
        vertices: &[Vertex],
    ) -> Result<()> {
        match self.format {
            ArchiveFormatMode::NativeV1 => {
                let path = format!(
                    "data/vertices/shard-{shard_index:04}.{}",
                    self.manifest.compression.extension()
                );
                self.write_ndjson_shard(ShardKind::Vertices, &path, vertices)
                    .await
            }
            ArchiveFormatMode::LegacyJava => {
                let entry_name = format!("vertices{shard_index}");
                let path = format!("{entry_name}.zip");
                self.write_legacy_shard(
                    ShardKind::Vertices,
                    &entry_name,
                    &path,
                    "vertices",
                    vertices,
                )
                .await
            }
        }
    }

    pub async fn write_edge_shard(&mut self, shard_index: usize, edges: &[Edge]) -> Result<()> {
        match self.format {
            ArchiveFormatMode::NativeV1 => {
                let path = format!(
                    "data/edges/shard-{shard_index:04}.{}",
                    self.manifest.compression.extension()
                );
                self.write_ndjson_shard(ShardKind::Edges, &path, edges)
                    .await
            }
            ArchiveFormatMode::LegacyJava => {
                let entry_name = format!("edges{shard_index}");
                let path = format!("{entry_name}.zip");
                self.write_legacy_shard(ShardKind::Edges, &entry_name, &path, "edges", edges)
                    .await
            }
        }
    }

    async fn write_legacy_shard<T: Serialize>(
        &mut self,
        kind: ShardKind,
        entry_name: &str,
        path: &str,
        envelope_key: &str,
        items: &[T],
    ) -> Result<()> {
        let mut raw = serde_json::to_vec(&json!({ envelope_key: items }))
            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))?;
        raw.push(b'\n');
        let encoded = crate::zip_shard::write_entry(entry_name, &raw)?;
        let digest = blake3_hex(&encoded);
        let rel = RelPath::parse(path)?;
        self.store.write_part(&rel, &encoded).await?;
        self.manifest.shards.push(ShardMeta {
            kind,
            path: path.to_owned(),
            count: items.len(),
            blake3: digest,
        });
        Ok(())
    }

    async fn write_ndjson_shard<T: Serialize>(
        &mut self,
        kind: ShardKind,
        path: &str,
        items: &[T],
    ) -> Result<()> {
        let mut raw = Vec::new();
        for item in items {
            let line = serde_json::to_vec(item)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))?;
            raw.extend_from_slice(&line);
            raw.push(b'\n');
        }
        let encoded = self.manifest.compression.codec().compress(&raw)?;
        let digest = blake3_hex(&encoded);
        let rel = RelPath::parse(path)?;
        self.store.write_part(&rel, &encoded).await?;
        self.manifest.shards.push(ShardMeta {
            kind,
            path: path.to_owned(),
            count: items.len(),
            blake3: digest,
        });
        Ok(())
    }

    pub async fn write_auth(&self, bundle: &AuthBackupBundle) -> Result<()> {
        let parts: [(&str, Vec<u8>); 6] = [
            ("auth/users.json", to_json_bytes(&bundle.users)?),
            ("auth/groups.json", to_json_bytes(&bundle.groups)?),
            ("auth/targets.json", to_json_bytes(&bundle.targets)?),
            ("auth/accesses.json", to_json_bytes(&bundle.accesses)?),
            ("auth/belongs.json", to_json_bytes(&bundle.belongs)?),
            ("auth/projects.json", to_json_bytes(&bundle.projects)?),
        ];
        for (path, bytes) in parts {
            let rel = RelPath::parse(path)?;
            self.store.write_part(&rel, &bytes).await?;
        }
        Ok(())
    }

    pub async fn commit(self) -> Result<BackupManifest> {
        if self.format == ArchiveFormatMode::NativeV1 {
            let bytes = to_json_bytes(&self.manifest)?;
            let rel = RelPath::parse("manifest.json")?;
            self.store.write_part(&rel, &bytes).await?;
        }
        Ok(self.manifest)
    }
}

#[derive(Debug)]
pub struct ArchiveReader {
    store: Arc<dyn ArchiveStore>,
    mode: ArchiveFormatMode,
    manifest: Option<BackupManifest>,
}

impl ArchiveReader {
    pub async fn open(store: Arc<dyn ArchiveStore>) -> Result<Self> {
        let manifest_rel = RelPath::parse("manifest.json")?;
        if store.exists(&manifest_rel).await? {
            let bytes = store.read_part(&manifest_rel).await?;
            let manifest: BackupManifest = serde_json::from_slice(&bytes).map_err(|e| {
                Error::new(ErrorKind::Codec, format!("invalid manifest: {e}")).with_source(e)
            })?;
            if manifest.format_version != 1 {
                return Err(Error::new(
                    ErrorKind::Validation,
                    format!(
                        "unsupported backup format_version: {}",
                        manifest.format_version
                    ),
                ));
            }
            return Ok(Self {
                store,
                mode: ArchiveFormatMode::NativeV1,
                manifest: Some(manifest),
            });
        }
        Ok(Self {
            store,
            mode: ArchiveFormatMode::LegacyJava,
            manifest: None,
        })
    }

    pub fn mode(&self) -> ArchiveFormatMode {
        self.mode
    }

    pub fn manifest(&self) -> Option<&BackupManifest> {
        self.manifest.as_ref()
    }

    pub async fn read_schema(&self) -> Result<SchemaSnapshot> {
        match self.mode {
            ArchiveFormatMode::NativeV1 => {
                let propertykeys = self
                    .read_json_or_default("schema/property_keys.json")
                    .await?;
                let vertexlabels = self
                    .read_json_or_default("schema/vertex_labels.json")
                    .await?;
                let edgelabels = self.read_json_or_default("schema/edge_labels.json").await?;
                let indexlabels = self
                    .read_json_or_default("schema/index_labels.json")
                    .await?;
                Ok(SchemaSnapshot {
                    propertykeys,
                    vertexlabels,
                    edgelabels,
                    indexlabels,
                })
            }
            ArchiveFormatMode::LegacyJava => {
                let propertykeys = self
                    .read_legacy_schema_field("property_keys", "propertykeys")
                    .await?;
                let vertexlabels = self
                    .read_legacy_schema_field("vertex_labels", "vertexlabels")
                    .await?;
                let edgelabels = self
                    .read_legacy_schema_field("edge_labels", "edgelabels")
                    .await?;
                let indexlabels = self
                    .read_legacy_schema_field("index_labels", "indexlabels")
                    .await?;
                Ok(SchemaSnapshot {
                    propertykeys,
                    vertexlabels,
                    edgelabels,
                    indexlabels,
                })
            }
        }
    }

    pub async fn read_vertices(&self) -> Result<Vec<Vertex>> {
        match self.mode {
            ArchiveFormatMode::NativeV1 => self.read_native_shards(ShardKind::Vertices).await,
            ArchiveFormatMode::LegacyJava => {
                self.read_legacy_records(&["vertex_", "vertices"], "vertices")
                    .await
            }
        }
    }

    pub async fn read_edges(&self) -> Result<Vec<Edge>> {
        match self.mode {
            ArchiveFormatMode::NativeV1 => self.read_native_shards(ShardKind::Edges).await,
            ArchiveFormatMode::LegacyJava => {
                self.read_legacy_records(&["edge_", "edges"], "edges").await
            }
        }
    }

    pub async fn read_auth(&self) -> Result<AuthBackupBundle> {
        Ok(AuthBackupBundle {
            users: self.read_json_or_default("auth/users.json").await?,
            groups: self.read_json_or_default("auth/groups.json").await?,
            targets: self.read_json_or_default("auth/targets.json").await?,
            accesses: self.read_json_or_default("auth/accesses.json").await?,
            belongs: self.read_json_or_default("auth/belongs.json").await?,
            projects: self.read_json_or_default("auth/projects.json").await?,
        })
    }

    async fn read_native_shards<T: DeserializeOwned>(&self, kind: ShardKind) -> Result<Vec<T>> {
        let manifest = self
            .manifest
            .as_ref()
            .ok_or_else(|| Error::new(ErrorKind::Codec, "missing manifest"))?;
        let mut out = Vec::new();
        for shard in manifest.shards.iter().filter(|s| s.kind == kind) {
            let rel = RelPath::parse(&shard.path)?;
            let encoded = self.store.read_part(&rel).await?;
            let actual = blake3_hex(&encoded);
            if actual != shard.blake3 {
                return Err(Error::new(
                    ErrorKind::Validation,
                    format!(
                        "blake3 mismatch for shard '{}': expected {}, got {actual}",
                        shard.path, shard.blake3
                    ),
                )
                .with_file(&shard.path));
            }
            let raw = manifest.compression.codec().decompress(&encoded)?;
            for line in raw.split(|&b| b == b'\n') {
                if line.is_empty() {
                    continue;
                }
                let item: T = serde_json::from_slice(line).map_err(|e| {
                    Error::new(ErrorKind::Codec, e.to_string()).with_file(&shard.path)
                })?;
                out.push(item);
            }
        }
        Ok(out)
    }

    async fn read_legacy_schema_field<T: DeserializeOwned>(
        &self,
        path: &str,
        envelope_key: &str,
    ) -> Result<Vec<T>> {
        let rel = RelPath::parse(path)?;
        if !self.store.exists(&rel).await? {
            return Ok(Vec::new());
        }
        let raw = self.store.read_part(&rel).await?;
        let val: serde_json::Value = serde_json::from_slice(&raw)
            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_file(path))?;
        if val.is_array() {
            return serde_json::from_value(val)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_file(path));
        }
        if let Some(arr) = val.get(envelope_key) {
            return serde_json::from_value(arr.clone())
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_file(path));
        }
        Ok(Vec::new())
    }

    async fn read_legacy_records<T: DeserializeOwned>(
        &self,
        file_prefixes: &[&str],
        envelope_key: &str,
    ) -> Result<Vec<T>> {
        let parts = self.store.list_parts(None).await?;
        let mut out = Vec::new();
        for rel in parts {
            let name = rel.as_str().rsplit('/').next().unwrap_or("");
            if [
                "property_keys",
                "vertex_labels",
                "edge_labels",
                "index_labels",
            ]
            .contains(&name)
                || name.contains("_shards")
                || !file_prefixes.iter().any(|pfx| name.starts_with(pfx))
            {
                continue;
            }
            let raw_bytes = self.store.read_part(&rel).await?;
            let payloads: Vec<Vec<u8>> = if raw_bytes.starts_with(&[0x50, 0x4b, 0x03, 0x04]) {
                crate::zip_shard::read_entries(&raw_bytes)?
                    .into_iter()
                    .map(|(_, data)| data)
                    .collect()
            } else if raw_bytes.starts_with(&[0x1f, 0x8b]) {
                vec![
                    hugegraph_common::CompressionCodec::Gzip
                        .decompress(&raw_bytes)
                        .map_err(|e| {
                            Error::new(ErrorKind::Codec, e.message.clone()).with_file(rel.as_str())
                        })?,
                ]
            } else {
                vec![raw_bytes]
            };
            for bytes in payloads {
                let trimmed = String::from_utf8_lossy(&bytes);
                let s = trimmed.trim();
                if s.is_empty() {
                    continue;
                }
                if s.starts_with('[') {
                    let items: Vec<T> = serde_json::from_str(s).map_err(|e| {
                        Error::new(ErrorKind::Codec, e.to_string()).with_file(rel.as_str())
                    })?;
                    out.extend(items);
                } else {
                    for line in s.lines() {
                        let line = line.trim();
                        if line.is_empty() {
                            continue;
                        }
                        let val: serde_json::Value = serde_json::from_str(line).map_err(|e| {
                            Error::new(ErrorKind::Codec, e.to_string()).with_file(rel.as_str())
                        })?;
                        if let Some(arr) = val.get(envelope_key) {
                            let items: Vec<T> =
                                serde_json::from_value(arr.clone()).map_err(|e| {
                                    Error::new(ErrorKind::Codec, e.to_string())
                                        .with_file(rel.as_str())
                                })?;
                            out.extend(items);
                        } else {
                            let item: T = serde_json::from_value(val).map_err(|e| {
                                Error::new(ErrorKind::Codec, e.to_string()).with_file(rel.as_str())
                            })?;
                            out.push(item);
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    async fn read_json_or_default<T: DeserializeOwned + Default>(&self, path: &str) -> Result<T> {
        let rel = RelPath::parse(path)?;
        if !self.store.exists(&rel).await? {
            return Ok(T::default());
        }
        let bytes = self.store.read_part(&rel).await?;
        serde_json::from_slice(&bytes)
            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_file(path))
    }
}

pub async fn resolve_snapshot_chain(
    stores: &[Arc<dyn ArchiveStore>],
) -> Result<Vec<ArchiveReader>> {
    let mut readers = Vec::with_capacity(stores.len());
    for store in stores {
        readers.push(ArchiveReader::open(Arc::clone(store)).await?);
    }
    Ok(readers)
}

fn to_json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    serde_json::to_vec_pretty(value)
        .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))
}
