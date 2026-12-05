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
use mysql_async::prelude::Queryable;

use crate::source::{BoxFuture, CursorPosition, InputSource, InputUnit, RecordRow, RowStream};

#[derive(Debug, Clone)]
pub struct MysqlSource {
    pub id: String,
    pub dsn: String,
    pub query: String,
}

impl MysqlSource {
    pub fn new(id: impl Into<String>, dsn: impl Into<String>, query: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            dsn: dsn.into(),
            query: query.into(),
        }
    }
}

impl InputSource for MysqlSource {
    fn discover(&self) -> BoxFuture<'_, Result<Vec<InputUnit>>> {
        Box::pin(async move {
            if self.dsn.trim().is_empty() || self.query.trim().is_empty() {
                return Err(Error::new(
                    ErrorKind::Validation,
                    "mysql dsn and query must be non-empty",
                ));
            }
            Ok(vec![InputUnit {
                id: format!("mysql:{}", self.id),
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
            let pool = mysql_async::Pool::new(self.dsn.as_str());
            let mut conn = pool.get_conn().await.map_err(|e| {
                Error::new(ErrorKind::Transport, format!("mysql connect failed: {e}"))
                    .with_source(e)
            })?;
            let rows: Vec<mysql_async::Row> = conn.query(&self.query).await.map_err(|e| {
                Error::new(ErrorKind::Server, format!("mysql query failed: {e}")).with_source(e)
            })?;
            let skip = resume_from.map_or(0, |c| c.line_number);
            let mut records = Vec::with_capacity(rows.len());
            for (idx, row) in rows.into_iter().enumerate() {
                let line_no = (idx + 1) as u64;
                if line_no <= skip {
                    continue;
                }
                let mut fields = BTreeMap::new();
                for (col_idx, col) in row.columns_ref().iter().enumerate() {
                    if let Some(val) = row.get::<Option<String>, _>(col_idx).flatten() {
                        fields.insert(col.name_str().into_owned(), val);
                    }
                }
                records.push(RecordRow {
                    unit_id: unit.id.clone(),
                    line_number: line_no,
                    byte_offset: line_no,
                    raw: String::new(),
                    fields,
                });
            }
            drop(conn);
            let _ = pool.disconnect().await;
            Ok(Box::pin(futures::stream::iter(records.into_iter().map(Ok))) as RowStream)
        })
    }
}
