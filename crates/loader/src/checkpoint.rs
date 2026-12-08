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
use std::path::{Path, PathBuf};

use hugegraph_common::{Error, ErrorKind, Result, write_atomic};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

use crate::source::BoxFuture;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UnitProgress {
    pub fingerprint_blake3: String,
    pub size_bytes: u64,
    pub committed_byte_offset: u64,
    pub committed_line: u64,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointData {
    pub schema_version: u32,
    pub graphspace: String,
    pub graph: String,
    pub units: BTreeMap<String, UnitProgress>,
}

impl Default for CheckpointData {
    fn default() -> Self {
        Self {
            schema_version: 1,
            graphspace: "DEFAULT".to_owned(),
            graph: "hugegraph".to_owned(),
            units: BTreeMap::new(),
        }
    }
}

pub trait CheckpointStore: Send + Sync + std::fmt::Debug {
    fn load(&self) -> BoxFuture<'_, Result<CheckpointData>>;
    fn save<'a>(&'a self, data: &'a CheckpointData) -> BoxFuture<'a, Result<()>>;

    fn load_key<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<Option<CheckpointData>>> {
        Box::pin(async move {
            let data = self.load().await?;
            if data.units.is_empty() {
                Ok(None)
            } else {
                Ok(Some(data))
            }
        })
    }

    fn save_atomic<'a>(
        &'a self,
        _key: &'a str,
        state: &'a CheckpointData,
    ) -> BoxFuture<'a, Result<()>> {
        self.save(state)
    }
}

#[derive(Debug, Clone)]
pub struct FileCheckpointStore {
    path: PathBuf,
}

impl FileCheckpointStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl CheckpointStore for FileCheckpointStore {
    fn load(&self) -> BoxFuture<'_, Result<CheckpointData>> {
        Box::pin(async move {
            if !tokio::fs::try_exists(&self.path).await.unwrap_or(false) {
                return Ok(CheckpointData::default());
            }
            let bytes = tokio::fs::read(&self.path).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("failed to read checkpoint: {e}"))
                    .with_file(self.path.display().to_string())
                    .with_source(e)
            })?;
            serde_json::from_slice(&bytes).map_err(|e| {
                Error::new(ErrorKind::Codec, format!("invalid checkpoint JSON: {e}"))
                    .with_file(self.path.display().to_string())
                    .with_source(e)
            })
        })
    }

    fn save<'a>(&'a self, data: &'a CheckpointData) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let bytes = serde_json::to_vec_pretty(data)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))?;
            let path = self.path.clone();
            tokio::task::spawn_blocking(move || write_atomic(&path, &bytes))
                .await
                .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureRecord {
    pub unit_id: String,
    pub line: u64,
    pub kind: String,
    pub status: Option<u16>,
    pub error: String,
    pub raw: String,
}

#[derive(Debug)]
pub struct FailureWriter {
    file: tokio::fs::File,
}

impl FailureWriter {
    pub async fn create(path: impl AsRef<Path>) -> Result<Self> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent()
            && !parent.as_os_str().is_empty()
        {
            tokio::fs::create_dir_all(parent).await.map_err(|e| {
                Error::new(ErrorKind::Io, e.to_string()).with_file(parent.display().to_string())
            })?;
        }
        let file = tokio::fs::File::create(path_ref).await.map_err(|e| {
            Error::new(ErrorKind::Io, e.to_string()).with_file(path_ref.display().to_string())
        })?;
        Ok(Self { file })
    }

    pub async fn write_record(&mut self, record: &FailureRecord) -> Result<()> {
        let mut line = serde_json::to_vec(record)
            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))?;
        line.push(b'\n');
        self.file
            .write_all(&line)
            .await
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()).with_source(e))?;
        Ok(())
    }

    pub async fn flush(&mut self) -> Result<()> {
        self.file
            .flush()
            .await
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()).with_source(e))
    }
}

pub fn read_failure_records(path: impl AsRef<Path>) -> Result<Vec<FailureRecord>> {
    let raw = std::fs::read_to_string(path.as_ref()).map_err(|e| {
        Error::new(ErrorKind::Io, e.to_string()).with_file(path.as_ref().display().to_string())
    })?;
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rec: FailureRecord = serde_json::from_str(trimmed).map_err(|e| {
            Error::new(ErrorKind::Codec, e.to_string())
                .with_file(path.as_ref().display().to_string())
        })?;
        out.push(rec);
    }
    Ok(out)
}
