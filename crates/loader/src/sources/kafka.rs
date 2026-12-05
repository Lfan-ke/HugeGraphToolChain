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

use hugegraph_common::{Error, ErrorKind, Result};
use rskafka::client::ClientBuilder;
use rskafka::client::partition::UnknownTopicHandling;

use crate::source::{BoxFuture, CursorPosition, InputSource, InputUnit, RecordRow, RowStream};

#[derive(Debug, Clone)]
pub struct KafkaSource {
    pub id: String,
    pub brokers: Vec<String>,
    pub topic: String,
    pub partition: i32,
    pub max_records: usize,
}

impl KafkaSource {
    pub fn new(
        id: impl Into<String>,
        brokers: Vec<String>,
        topic: impl Into<String>,
        partition: i32,
    ) -> Self {
        Self {
            id: id.into(),
            brokers,
            topic: topic.into(),
            partition,
            max_records: 10_000,
        }
    }
}

impl InputSource for KafkaSource {
    fn discover(&self) -> BoxFuture<'_, Result<Vec<InputUnit>>> {
        Box::pin(async move {
            if self.brokers.is_empty() || self.topic.trim().is_empty() {
                return Err(Error::new(
                    ErrorKind::Validation,
                    "kafka brokers and topic must be non-empty",
                ));
            }
            Ok(vec![InputUnit {
                id: format!("kafka:{}:{}:{}", self.id, self.topic, self.partition),
                path: format!("{}:{}", self.topic, self.partition),
                size_bytes: 0,
                fingerprint_blake3: hugegraph_common::blake3_hex(self.topic.as_bytes()),
            }])
        })
    }

    fn open_rows<'a>(
        &'a self,
        unit: &'a InputUnit,
        resume_from: Option<CursorPosition>,
    ) -> BoxFuture<'a, Result<RowStream>> {
        Box::pin(async move {
            let client = ClientBuilder::new(self.brokers.clone())
                .build()
                .await
                .map_err(|e| {
                    Error::new(ErrorKind::Transport, format!("kafka connect failed: {e}"))
                        .with_source(e)
                })?;
            let partition_client = client
                .partition_client(&self.topic, self.partition, UnknownTopicHandling::Error)
                .await
                .map_err(|e| {
                    Error::new(ErrorKind::Server, format!("kafka partition error: {e}"))
                        .with_source(e)
                })?;

            let start_offset = resume_from.map_or(0, |c| c.byte_offset as i64);
            let (records, _high_watermark) = partition_client
                .fetch_records(start_offset, 1..1_048_576, 2_000)
                .await
                .map_err(|e| {
                    Error::new(ErrorKind::Transport, format!("kafka fetch failed: {e}"))
                        .with_source(e)
                })?;

            let mut rows = Vec::new();
            for rec in records.into_iter().take(self.max_records) {
                let Some(val_bytes) = rec.record.value else {
                    continue;
                };
                let raw = String::from_utf8_lossy(&val_bytes).into_owned();
                let obj: serde_json::Value = serde_json::from_str(raw.trim()).map_err(|e| {
                    Error::new(ErrorKind::Codec, format!("invalid kafka JSON record: {e}"))
                })?;
                let Some(map) = obj.as_object() else {
                    return Err(Error::new(
                        ErrorKind::Codec,
                        "kafka record payload must be a JSON object",
                    ));
                };
                let mut fields = BTreeMap::new();
                for (k, v) in map {
                    let s = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    fields.insert(k.clone(), s);
                }
                rows.push(RecordRow {
                    unit_id: unit.id.clone(),
                    line_number: (rec.offset + 1) as u64,
                    byte_offset: (rec.offset + 1) as u64,
                    raw,
                    fields,
                });
            }
            Ok(Box::pin(futures::stream::iter(rows.into_iter().map(Ok))) as RowStream)
        })
    }
}
