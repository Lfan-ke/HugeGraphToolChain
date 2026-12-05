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

use futures::TryStreamExt;
use hugegraph_common::{Error, ErrorKind, Result};
use tokio_postgres::NoTls;
use tokio_postgres::types::Type;

use crate::source::{BoxFuture, CursorPosition, InputSource, InputUnit, RecordRow, RowStream};

#[derive(Debug, Clone)]
pub struct PostgresSource {
    pub id: String,
    pub dsn: String,
    pub query: String,
}

impl PostgresSource {
    pub fn new(id: impl Into<String>, dsn: impl Into<String>, query: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            dsn: dsn.into(),
            query: query.into(),
        }
    }
}

impl InputSource for PostgresSource {
    fn discover(&self) -> BoxFuture<'_, Result<Vec<InputUnit>>> {
        Box::pin(async move {
            if self.dsn.trim().is_empty() || self.query.trim().is_empty() {
                return Err(Error::new(
                    ErrorKind::Validation,
                    "postgres dsn and query must be non-empty",
                ));
            }
            Ok(vec![InputUnit {
                id: format!("pg:{}", self.id),
                path: self.query.clone(),
                size_bytes: 0,
                fingerprint_blake3: hugegraph_common::blake3_hex(self.query.as_bytes()),
            }])
        })
    }

    fn open_rows<'a>(
        &'a self,
        unit: &'a InputUnit,
        resume_from: Option<CursorPosition>,
    ) -> BoxFuture<'a, Result<RowStream>> {
        Box::pin(async move {
            let (client, connection) =
                tokio_postgres::connect(&self.dsn, NoTls)
                    .await
                    .map_err(|e| {
                        Error::new(
                            ErrorKind::Transport,
                            format!("postgres connect failed: {e}"),
                        )
                        .with_source(e)
                    })?;
            tokio::spawn(async move {
                let _ = connection.await;
            });

            let params: [&(dyn tokio_postgres::types::ToSql + Sync); 0] = [];
            let row_stream = client.query_raw(&self.query, params).await.map_err(|e| {
                Error::new(ErrorKind::Server, format!("postgres query failed: {e}")).with_source(e)
            })?;

            let unit_id = unit.id.clone();
            let skip = resume_from.map_or(0, |c| c.line_number);
            let mut idx = 0u64;
            let mapped = row_stream
                .map_err(|e| {
                    Error::new(ErrorKind::Transport, format!("postgres stream failed: {e}"))
                        .with_source(e)
                })
                .try_filter_map(move |row| {
                    idx += 1;
                    let cur_idx = idx;
                    let uid = unit_id.clone();
                    async move {
                        if cur_idx <= skip {
                            return Ok(None);
                        }
                        let mut fields = BTreeMap::new();
                        for (i, col) in row.columns().iter().enumerate() {
                            if let Some(val) = pg_cell(&row, i, col.type_()) {
                                fields.insert(col.name().to_owned(), val);
                            }
                        }
                        Ok(Some(RecordRow {
                            unit_id: uid,
                            line_number: cur_idx,
                            byte_offset: cur_idx,
                            raw: String::new(),
                            fields,
                        }))
                    }
                });

            Ok(Box::pin(mapped) as RowStream)
        })
    }
}

fn pg_cell(row: &tokio_postgres::Row, idx: usize, ty: &Type) -> Option<String> {
    match *ty {
        Type::BOOL => row
            .try_get::<_, Option<bool>>(idx)
            .ok()
            .flatten()
            .map(|v| v.to_string()),
        Type::INT2 => row
            .try_get::<_, Option<i16>>(idx)
            .ok()
            .flatten()
            .map(|v| v.to_string()),
        Type::INT4 => row
            .try_get::<_, Option<i32>>(idx)
            .ok()
            .flatten()
            .map(|v| v.to_string()),
        Type::INT8 => row
            .try_get::<_, Option<i64>>(idx)
            .ok()
            .flatten()
            .map(|v| v.to_string()),
        Type::FLOAT4 => row
            .try_get::<_, Option<f32>>(idx)
            .ok()
            .flatten()
            .map(|v| v.to_string()),
        Type::FLOAT8 => row
            .try_get::<_, Option<f64>>(idx)
            .ok()
            .flatten()
            .map(|v| v.to_string()),
        _ => row.try_get::<_, Option<String>>(idx).ok().flatten(),
    }
}
