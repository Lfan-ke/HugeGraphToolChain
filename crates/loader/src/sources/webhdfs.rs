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

use hugegraph_common::{Error, ErrorKind, Result, blake3_hex};

use crate::framer::LineFramer;
use crate::source::{BoxFuture, CursorPosition, InputSource, InputUnit, RecordRow, RowStream};

#[derive(Debug, Clone)]
pub struct WebHdfsSource {
    pub id: String,
    pub endpoint: String,
    pub path: String,
    pub chunk_size: usize,
    pub header: Vec<String>,
    pub max_record_bytes: usize,
}

impl WebHdfsSource {
    pub fn new(
        id: impl Into<String>,
        endpoint: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            endpoint: endpoint.into().trim_end_matches('/').to_owned(),
            path: format!("/{}", path.into().trim_start_matches('/')),
            chunk_size: 64 * 1024,
            header: Vec::new(),
            max_record_bytes: 4 * 1024 * 1024,
        }
    }

    pub fn with_chunk_size(mut self, chunk_size: usize) -> Self {
        self.chunk_size = chunk_size.max(1);
        self
    }

    pub fn with_header(mut self, header: Vec<String>) -> Self {
        self.header = header;
        self
    }

    fn open_url(&self, offset: usize, length: usize) -> String {
        format!(
            "{}/webhdfs/v1{}?op=OPEN&offset={}&length={}",
            self.endpoint, self.path, offset, length
        )
    }
}

impl InputSource for WebHdfsSource {
    fn discover(&self) -> BoxFuture<'_, Result<Vec<InputUnit>>> {
        Box::pin(async move {
            Ok(vec![InputUnit {
                id: format!("webhdfs:{}:{}", self.id, self.path),
                path: self.path.clone(),
                size_bytes: 0,
                fingerprint_blake3: blake3_hex(self.path.as_bytes()),
            }])
        })
    }

    fn open_rows<'a>(
        &'a self,
        unit: &'a InputUnit,
        resume_from: Option<CursorPosition>,
    ) -> BoxFuture<'a, Result<RowStream>> {
        Box::pin(async move {
            let client = reqwest::Client::new();
            let mut offset = resume_from.map_or(0usize, |c| c.byte_offset as usize);
            let mut buf = Vec::new();

            loop {
                let url = self.open_url(offset, self.chunk_size);
                let resp = client.get(&url).send().await.map_err(|e| {
                    Error::new(ErrorKind::Transport, format!("webhdfs request failed: {e}"))
                        .with_source(e)
                })?;
                if resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
                    break;
                }
                if !resp.status().is_success() {
                    return Err(Error::new(
                        ErrorKind::Server,
                        format!("webhdfs HTTP {}", resp.status()),
                    ));
                }
                let chunk = resp.bytes().await.map_err(|e| {
                    Error::new(ErrorKind::Transport, format!("webhdfs body failed: {e}"))
                        .with_source(e)
                })?;
                if chunk.is_empty() {
                    break;
                }
                offset += chunk.len();
                buf.extend_from_slice(&chunk);
                if chunk.len() < self.chunk_size {
                    break;
                }
            }

            let mut framer = LineFramer::new(&buf[..], self.max_record_bytes)?;
            let mut lines = Vec::new();
            while let Some(line) = framer.next_line().await? {
                lines.push(line);
            }

            let mut header = self.header.clone();
            let mut rows = Vec::new();
            for line in lines {
                let trimmed = line.text.trim();
                if trimmed.is_empty() {
                    continue;
                }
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
                let mut fields = BTreeMap::new();
                for (idx, col) in header.iter().enumerate() {
                    if let Some(v) = rec.get(idx) {
                        fields.insert(col.clone(), v.to_owned());
                    }
                }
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
