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

use std::collections::BTreeMap;
use std::sync::Arc;

use hugegraph_common::{Error, ErrorKind, Result, blake3_hex};
use object_store::ObjectStore;
use object_store::path::Path as ObjectPath;

use crate::framer::LineFramer;
use crate::mapping::FileFormat;
use crate::source::{BoxFuture, CursorPosition, InputSource, InputUnit, RecordRow, RowStream};

#[derive(Debug, Clone)]
pub struct ObjectStoreSource {
    pub id: String,
    pub store: Arc<dyn ObjectStore>,
    pub path: String,
    pub format: FileFormat,
    pub header: Vec<String>,
    pub max_record_bytes: usize,
}

impl ObjectStoreSource {
    pub fn new(
        id: impl Into<String>,
        store: Arc<dyn ObjectStore>,
        path: impl Into<String>,
        format: FileFormat,
    ) -> Self {
        Self {
            id: id.into(),
            store,
            path: path.into(),
            format,
            header: Vec::new(),
            max_record_bytes: 4 * 1024 * 1024,
        }
    }

    pub fn with_header(mut self, header: Vec<String>) -> Self {
        self.header = header;
        self
    }
}

impl InputSource for ObjectStoreSource {
    fn discover(&self) -> BoxFuture<'_, Result<Vec<InputUnit>>> {
        Box::pin(async move {
            let obj_path = ObjectPath::from(self.path.as_str());
            let meta = self.store.head(&obj_path).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("object store head failed: {e}"))
                    .with_file(&self.path)
                    .with_source(e)
            })?;
            Ok(vec![InputUnit {
                id: format!("obj:{}:{}", self.id, self.path),
                path: self.path.clone(),
                size_bytes: meta.size as u64,
                fingerprint_blake3: blake3_hex(format!("{}:{}", self.path, meta.size).as_bytes()),
            }])
        })
    }

    fn open_rows<'a>(
        &'a self,
        unit: &'a InputUnit,
        resume_from: Option<CursorPosition>,
    ) -> BoxFuture<'a, Result<RowStream>> {
        Box::pin(async move {
            let obj_path = ObjectPath::from(unit.path.as_str());
            let res = self.store.get(&obj_path).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("object store get failed: {e}"))
                    .with_file(&unit.path)
                    .with_source(e)
            })?;
            let bytes = res.bytes().await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("object store read failed: {e}"))
                    .with_file(&unit.path)
                    .with_source(e)
            })?;

            let mut framer = LineFramer::new(&bytes[..], self.max_record_bytes)?;
            let mut lines = Vec::new();
            while let Some(line) = framer.next_line().await? {
                lines.push(line);
            }

            let skip = resume_from.map_or(0, |c| c.line_number);
            let mut header = self.header.clone();
            let mut rows = Vec::new();
            for line in lines {
                if line.line_number <= skip {
                    continue;
                }
                let trimmed = line.text.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let fields = match self.format {
                    FileFormat::Csv => {
                        let mut rdr = csv::ReaderBuilder::new()
                            .has_headers(false)
                            .from_reader(trimmed.as_bytes());
                        let Some(rec) = rdr.records().next() else {
                            continue;
                        };
                        let rec = rec.map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
                        if header.is_empty() {
                            header = rec.iter().map(ToOwned::to_owned).collect();
                            continue;
                        }
                        let mut map = BTreeMap::new();
                        for (idx, col) in header.iter().enumerate() {
                            if let Some(v) = rec.get(idx) {
                                map.insert(col.clone(), v.to_owned());
                            }
                        }
                        map
                    }
                    FileFormat::Json | FileFormat::Ndjson => {
                        let obj: serde_json::Value = serde_json::from_str(trimmed)
                            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
                        let Some(m) = obj.as_object() else {
                            return Err(Error::new(
                                ErrorKind::Codec,
                                "object store JSON row must be an object",
                            ));
                        };
                        m.iter()
                            .map(|(k, v)| {
                                (
                                    k.clone(),
                                    v.as_str().map_or_else(|| v.to_string(), ToOwned::to_owned),
                                )
                            })
                            .collect()
                    }
                };
                rows.push(RecordRow {
                    unit_id: unit.id.clone(),
                    line_number: line.line_number,
                    byte_offset: line.byte_offset,
                    raw: line.text,
                    fields,
                });
            }

            Ok(Box::pin(futures::stream::iter(rows.into_iter().map(Ok))) as RowStream)
        })
    }
}
