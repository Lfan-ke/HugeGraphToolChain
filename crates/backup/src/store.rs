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

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use hugegraph_common::{Error, ErrorKind, RelPath, Result, write_atomic};
use tokio::io::AsyncRead;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait ArchiveStore: Send + Sync + std::fmt::Debug {
    fn write_part<'a>(
        &'a self,
        rel_path: &'a RelPath,
        bytes: &'a [u8],
    ) -> BoxFuture<'a, Result<()>>;

    fn read_part<'a>(&'a self, rel_path: &'a RelPath) -> BoxFuture<'a, Result<Vec<u8>>>;

    fn open_reader<'a>(
        &'a self,
        rel_path: &'a RelPath,
    ) -> BoxFuture<'a, Result<Box<dyn AsyncRead + Send + Unpin>>>;

    fn list_parts<'a>(&'a self, prefix: Option<&'a RelPath>)
    -> BoxFuture<'a, Result<Vec<RelPath>>>;

    fn exists<'a>(&'a self, rel_path: &'a RelPath) -> BoxFuture<'a, Result<bool>>;
}

#[derive(Debug, Clone)]
pub struct LocalArchiveStore {
    root: PathBuf,
}

impl LocalArchiveStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    fn resolve(&self, rel: &RelPath) -> PathBuf {
        let mut out = self.root.clone();
        for part in rel.as_str().split('/') {
            out.push(part);
        }
        out
    }
}

impl ArchiveStore for LocalArchiveStore {
    fn write_part<'a>(
        &'a self,
        rel_path: &'a RelPath,
        bytes: &'a [u8],
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let full = self.resolve(rel_path);
            let data = bytes.to_vec();
            tokio::task::spawn_blocking(move || write_atomic(&full, &data))
                .await
                .map_err(|e| Error::new(ErrorKind::Io, format!("join error: {e}")))?
        })
    }

    fn read_part<'a>(&'a self, rel_path: &'a RelPath) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            let full = self.resolve(rel_path);
            tokio::fs::read(&full).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("failed to read archive part: {e}"))
                    .with_file(full.display().to_string())
                    .with_source(e)
            })
        })
    }

    fn open_reader<'a>(
        &'a self,
        rel_path: &'a RelPath,
    ) -> BoxFuture<'a, Result<Box<dyn AsyncRead + Send + Unpin>>> {
        Box::pin(async move {
            let full = self.resolve(rel_path);
            let file = tokio::fs::File::open(&full).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("failed to open archive part: {e}"))
                    .with_file(full.display().to_string())
                    .with_source(e)
            })?;
            let boxed: Box<dyn AsyncRead + Send + Unpin> = Box::new(file);
            Ok(boxed)
        })
    }

    fn list_parts<'a>(
        &'a self,
        prefix: Option<&'a RelPath>,
    ) -> BoxFuture<'a, Result<Vec<RelPath>>> {
        Box::pin(async move {
            let root = self.root.clone();
            let prefix_str = prefix.map(|p| p.as_str().to_owned());
            tokio::task::spawn_blocking(move || {
                let mut out = Vec::new();
                if root.exists() {
                    collect_rel_paths(&root, &root, prefix_str.as_deref(), &mut out)?;
                }
                out.sort();
                Ok(out)
            })
            .await
            .map_err(|e| Error::new(ErrorKind::Io, format!("join error: {e}")))?
        })
    }

    fn exists<'a>(&'a self, rel_path: &'a RelPath) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            let full = self.resolve(rel_path);
            Ok(tokio::fs::try_exists(&full).await.unwrap_or(false))
        })
    }
}

fn collect_rel_paths(
    root: &std::path::Path,
    cur: &std::path::Path,
    prefix: Option<&str>,
    out: &mut Vec<RelPath>,
) -> Result<()> {
    for entry in std::fs::read_dir(cur).map_err(|e| {
        Error::new(ErrorKind::Io, format!("failed to read dir: {e}"))
            .with_file(cur.display().to_string())
            .with_source(e)
    })? {
        let entry = entry.map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
        let p = entry.path();
        if p.is_dir() {
            collect_rel_paths(root, &p, prefix, out)?;
        } else if let Ok(rel) = p.strip_prefix(root) {
            let s = rel.to_string_lossy().replace('\\', "/");
            let matches_prefix = match prefix {
                None => true,
                Some(pfx) => s == pfx || s.starts_with(&format!("{pfx}/")),
            };
            if matches_prefix && let Ok(rp) = RelPath::parse(&s) {
                out.push(rp);
            }
        }
    }
    Ok(())
}
