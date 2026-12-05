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
use std::future::Future;
use std::pin::Pin;

use futures::Stream;
use hugegraph_common::{CompressionCodec, Error, ErrorKind, Result, fingerprint_file};
use regex::Regex;
use tokio::io::{AsyncSeekExt, SeekFrom};

use crate::framer::LineFramer;
use crate::mapping::{FileFormat, SourceSpec};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type RowStream = Pin<Box<dyn Stream<Item = Result<RecordRow>> + Send>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputUnit {
    pub id: String,
    pub path: String,
    pub size_bytes: u64,
    pub fingerprint_blake3: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorPosition {
    pub byte_offset: u64,
    pub line_number: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordRow {
    pub unit_id: String,
    pub line_number: u64,
    pub byte_offset: u64,
    pub raw: String,
    pub fields: BTreeMap<String, String>,
}

pub struct PluginDescriptor<T: ?Sized + 'static> {
    pub name: &'static str,
    pub factory: fn(SourceSpec) -> Result<Box<T>>,
}

impl<T: ?Sized + 'static> std::fmt::Debug for PluginDescriptor<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginDescriptor")
            .field("name", &self.name)
            .finish()
    }
}

#[linkme::distributed_slice]
pub static INPUT_SOURCE_PLUGINS: [PluginDescriptor<dyn InputSource>] = [..];

pub trait InputSource: Send + Sync + std::fmt::Debug {
    fn discover(&self) -> BoxFuture<'_, Result<Vec<InputUnit>>>;
    fn open_rows<'a>(
        &'a self,
        unit: &'a InputUnit,
        resume_from: Option<CursorPosition>,
    ) -> BoxFuture<'a, Result<RowStream>>;
}

#[derive(Debug, Clone)]
pub struct LocalFileSource {
    pub spec: SourceSpec,
    pub max_record_bytes: usize,
}

impl LocalFileSource {
    pub fn new(spec: SourceSpec, max_record_bytes: usize) -> Self {
        Self {
            spec,
            max_record_bytes,
        }
    }
}

impl InputSource for LocalFileSource {
    fn discover(&self) -> BoxFuture<'_, Result<Vec<InputUnit>>> {
        Box::pin(async move {
            let path = std::path::PathBuf::from(&self.spec.path);
            let meta = tokio::fs::metadata(&path).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("failed to stat input file: {e}"))
                    .with_file(&self.spec.path)
                    .with_source(e)
            })?;
            let path_clone = path.clone();
            let fp = tokio::task::spawn_blocking(move || fingerprint_file(&path_clone))
                .await
                .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))??;
            Ok(vec![InputUnit {
                id: format!("{}:{}", self.spec.id, self.spec.path),
                path: self.spec.path.clone(),
                size_bytes: meta.len(),
                fingerprint_blake3: fp,
            }])
        })
    }

    fn open_rows<'a>(
        &'a self,
        unit: &'a InputUnit,
        resume_from: Option<CursorPosition>,
    ) -> BoxFuture<'a, Result<RowStream>> {
        Box::pin(async move {
            let is_gz = unit.path.ends_with(".gz");
            let spec = self.spec.clone();
            let max_record_bytes = self.max_record_bytes;
            let unit_id = unit.id.clone();

            let skip_re = spec
                .skipped_regex
                .as_deref()
                .map(Regex::new)
                .transpose()
                .map_err(|e| {
                    Error::new(ErrorKind::Validation, format!("invalid skipped_regex: {e}"))
                })?;

            let rows = if is_gz {
                let compressed = tokio::fs::read(&unit.path).await.map_err(|e| {
                    Error::new(ErrorKind::Io, format!("failed to read gzip file: {e}"))
                        .with_file(&unit.path)
                        .with_source(e)
                })?;
                let raw = CompressionCodec::Gzip.decompress(&compressed)?;
                let mut framer = LineFramer::new(std::io::Cursor::new(raw), max_record_bytes)?;
                collect_rows_from_framer(
                    &mut framer,
                    &spec,
                    &unit_id,
                    skip_re.as_ref(),
                    resume_from,
                )
                .await?
            } else {
                let mut file = tokio::fs::File::open(&unit.path).await.map_err(|e| {
                    Error::new(ErrorKind::Io, format!("failed to open input file: {e}"))
                        .with_file(&unit.path)
                        .with_source(e)
                })?;
                if let Some(pos) = resume_from
                    && pos.byte_offset > 0
                {
                    file.seek(SeekFrom::Start(pos.byte_offset))
                        .await
                        .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
                }
                let mut framer = LineFramer::new(file, max_record_bytes)?;
                collect_rows_from_framer(&mut framer, &spec, &unit_id, skip_re.as_ref(), None)
                    .await?
            };

            let stream: RowStream = Box::pin(futures::stream::iter(rows));
            Ok(stream)
        })
    }
}

async fn collect_rows_from_framer<R: tokio::io::AsyncRead + Unpin>(
    framer: &mut LineFramer<R>,
    spec: &SourceSpec,
    unit_id: &str,
    skip_re: Option<&Regex>,
    resume_from: Option<CursorPosition>,
) -> Result<Vec<Result<RecordRow>>> {
    let mut header = spec.header.clone();
    let mut rows = Vec::new();
    let skip_line = resume_from.map_or(0, |p| p.line_number);

    while let Some(line) = framer.next_line().await? {
        if line.line_number <= skip_line {
            continue;
        }
        let trimmed = line.text.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(re) = skip_re
            && re.is_match(trimmed)
        {
            continue;
        }

        let fields = match spec.format {
            FileFormat::Csv => {
                let mut rdr = csv::ReaderBuilder::new()
                    .has_headers(false)
                    .from_reader(line.text.as_bytes());
                let rec =
                    rdr.records().next().transpose().map_err(|e| {
                        Error::new(ErrorKind::Codec, format!("CSV parse error: {e}"))
                    })?;
                let Some(rec) = rec else {
                    continue;
                };
                if header.is_empty() {
                    header = rec.iter().map(str::to_owned).collect();
                    continue;
                }
                let mut map = BTreeMap::new();
                for (col, val) in header.iter().zip(rec.iter()) {
                    map.insert(col.clone(), val.to_owned());
                }
                map
            }
            FileFormat::Json | FileFormat::Ndjson => {
                let val: serde_json::Value = serde_json::from_str(trimmed)
                    .map_err(|e| Error::new(ErrorKind::Codec, format!("JSON parse error: {e}")))?;
                let Some(obj) = val.as_object() else {
                    continue;
                };
                let mut map = BTreeMap::new();
                for (k, v) in obj {
                    let s = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    map.insert(k.clone(), s);
                }
                map
            }
        };

        rows.push(Ok(RecordRow {
            unit_id: unit_id.to_owned(),
            line_number: line.line_number,
            byte_offset: line.byte_offset,
            raw: line.text,
            fields,
        }));
    }
    Ok(rows)
}
