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

use hugegraph_common::CompressionCodec;
use hugegraph_model::{AuthAccess, AuthBelong, AuthGroup, AuthProject, AuthTarget, AuthUser};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackupCompression {
    None,
    #[default]
    Gzip,
    #[cfg(feature = "zstd")]
    Zstd,
}

impl BackupCompression {
    pub fn codec(self) -> CompressionCodec {
        match self {
            Self::None => CompressionCodec::None,
            Self::Gzip => CompressionCodec::Gzip,
            #[cfg(feature = "zstd")]
            Self::Zstd => CompressionCodec::Zstd,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::None => "jsonl",
            Self::Gzip => "jsonl.gz",
            #[cfg(feature = "zstd")]
            Self::Zstd => "jsonl.zst",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShardKind {
    Vertices,
    Edges,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShardMeta {
    pub kind: ShardKind,
    pub path: String,
    pub count: usize,
    pub blake3: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupManifest {
    pub format_version: u32,
    pub snapshot_id: String,
    #[serde(default)]
    pub parent_snapshot_id: Option<String>,
    #[serde(default)]
    pub server_version: String,
    #[serde(default)]
    pub graphspace: String,
    #[serde(default)]
    pub graph: String,
    #[serde(default)]
    pub compression: BackupCompression,
    #[serde(default)]
    pub schema_files: Vec<String>,
    #[serde(default)]
    pub shards: Vec<ShardMeta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthRestoreConflictStrategy {
    #[default]
    Skip,
    Overwrite,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AuthBackupBundle {
    #[serde(default)]
    pub users: Vec<AuthUser>,
    #[serde(default)]
    pub groups: Vec<AuthGroup>,
    #[serde(default)]
    pub targets: Vec<AuthTarget>,
    #[serde(default)]
    pub accesses: Vec<AuthAccess>,
    #[serde(default)]
    pub belongs: Vec<AuthBelong>,
    #[serde(default)]
    pub projects: Vec<AuthProject>,
}
