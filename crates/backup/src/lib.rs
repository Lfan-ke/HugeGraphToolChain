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

pub mod archive;
pub mod formatter;
pub mod manifest;
#[cfg(feature = "object-store")]
pub mod object_store_backend;
pub mod store;
mod zip_shard;

pub use archive::{ArchiveFormatMode, ArchiveReader, ArchiveWriter, resolve_snapshot_chain};
pub use formatter::{DumpFormatter, JsonFormatter, JsonlFormatter, KgDumpFormatter};
pub use manifest::{
    AuthBackupBundle, AuthRestoreConflictStrategy, BackupCompression, BackupManifest, ShardKind,
    ShardMeta,
};
#[cfg(feature = "object-store")]
pub use object_store_backend::ObjectStoreArchive;
pub use store::{ArchiveStore, BoxFuture, LocalArchiveStore};
