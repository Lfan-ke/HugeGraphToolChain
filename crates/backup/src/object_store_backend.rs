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
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::sync::Arc;

use bytes::Bytes;
use futures::TryStreamExt;
use hugegraph_common::{Error, ErrorKind, RelPath, Result};
use object_store::path::Path as ObjectPath;
use object_store::{ObjectStore, PutPayload};
use tokio::io::AsyncRead;

use crate::store::{ArchiveStore, BoxFuture};

#[derive(Debug, Clone)]
pub struct ObjectStoreArchive {
    store: Arc<dyn ObjectStore>,
    prefix: String,
}

impl ObjectStoreArchive {
    pub fn new(store: Arc<dyn ObjectStore>, prefix: impl Into<String>) -> Self {
        let trimmed = prefix.into().trim_matches('/').to_owned();
        Self {
            store,
            prefix: trimmed,
        }
    }

    fn resolve(&self, rel: &RelPath) -> ObjectPath {
        if self.prefix.is_empty() {
            ObjectPath::from(rel.as_str())
        } else {
            ObjectPath::from(format!("{}/{}", self.prefix, rel.as_str()))
        }
    }
}

impl ArchiveStore for ObjectStoreArchive {
    fn write_part<'a>(
        &'a self,
        rel_path: &'a RelPath,
        bytes: &'a [u8],
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let path = self.resolve(rel_path);
            let payload = PutPayload::from_bytes(Bytes::copy_from_slice(bytes));
            self.store.put(&path, payload).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("object store put failed: {e}"))
                    .with_file(rel_path.as_str())
                    .with_source(e)
            })?;
            Ok(())
        })
    }

    fn read_part<'a>(&'a self, rel_path: &'a RelPath) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            let path = self.resolve(rel_path);
            let res = self.store.get(&path).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("object store get failed: {e}"))
                    .with_file(rel_path.as_str())
                    .with_source(e)
            })?;
            let bytes = res.bytes().await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("object store bytes failed: {e}"))
                    .with_file(rel_path.as_str())
                    .with_source(e)
            })?;
            Ok(bytes.to_vec())
        })
    }

    fn open_reader<'a>(
        &'a self,
        rel_path: &'a RelPath,
    ) -> BoxFuture<'a, Result<Box<dyn AsyncRead + Send + Unpin>>> {
        Box::pin(async move {
            let bytes = self.read_part(rel_path).await?;
            let reader: Box<dyn AsyncRead + Send + Unpin> = Box::new(std::io::Cursor::new(bytes));
            Ok(reader)
        })
    }

    fn list_parts<'a>(
        &'a self,
        prefix: Option<&'a RelPath>,
    ) -> BoxFuture<'a, Result<Vec<RelPath>>> {
        Box::pin(async move {
            let obj_prefix = match (self.prefix.is_empty(), prefix) {
                (true, None) => None,
                (false, None) => Some(ObjectPath::from(self.prefix.as_str())),
                (true, Some(p)) => Some(ObjectPath::from(p.as_str())),
                (false, Some(p)) => {
                    Some(ObjectPath::from(format!("{}/{}", self.prefix, p.as_str())))
                }
            };
            let metas: Vec<_> = self
                .store
                .list(obj_prefix.as_ref())
                .try_collect()
                .await
                .map_err(|e| {
                    Error::new(ErrorKind::Io, format!("object store list failed: {e}"))
                        .with_source(e)
                })?;
            let mut out = Vec::new();
            for meta in metas {
                let raw = meta.location.to_string();
                let rel_str = if self.prefix.is_empty() {
                    raw.as_str()
                } else {
                    raw.strip_prefix(&format!("{}/", self.prefix))
                        .unwrap_or(raw.as_str())
                };
                if let Ok(rp) = RelPath::parse(rel_str) {
                    out.push(rp);
                }
            }
            out.sort();
            Ok(out)
        })
    }

    fn exists<'a>(&'a self, rel_path: &'a RelPath) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            let path = self.resolve(rel_path);
            Ok(self.store.head(&path).await.is_ok())
        })
    }
}
