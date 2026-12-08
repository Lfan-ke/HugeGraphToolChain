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

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float32Type, Float64Type, Int32Type, Int64Type};
use arrow_array::{Array, RecordBatch};
use arrow_schema::DataType;
use bytes::Bytes;
use hugegraph_common::{Error, ErrorKind, Result, fingerprint_file};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::decoder::{DecodeStatus, RecordDecoder, RowBuf};
use crate::source::{BoxFuture, CursorPosition, InputSource, InputUnit, RecordRow, RowStream};

#[derive(Debug, Clone, Default)]
pub struct ParquetDecoder;

impl ParquetDecoder {
    pub fn decode_bytes(&self, bytes: &[u8]) -> Result<Vec<RowBuf<'static>>> {
        let reader = ParquetRecordBatchReaderBuilder::try_new(Bytes::copy_from_slice(bytes))
            .map_err(|e| Error::new(ErrorKind::Codec, format!("invalid parquet bytes: {e}")))?
            .build()
            .map_err(|e| {
                Error::new(
                    ErrorKind::Codec,
                    format!("parquet reader build failed: {e}"),
                )
            })?;
        let mut out = Vec::new();
        for batch_res in reader {
            let batch = batch_res
                .map_err(|e| Error::new(ErrorKind::Codec, format!("parquet batch error: {e}")))?;
            let schema = batch.schema();
            for row_idx in 0..batch.num_rows() {
                let mut row = RowBuf::default();
                for (col_idx, field) in schema.fields().iter().enumerate() {
                    if let Some(val) = cell_to_string(&batch, col_idx, row_idx) {
                        row.push(Cow::Owned(field.name().clone()), Cow::Owned(val));
                    }
                }
                out.push(row);
            }
        }
        Ok(out)
    }
}

impl RecordDecoder for ParquetDecoder {
    fn decode_frame<'a>(&self, frame: &'a [u8], out: &mut RowBuf<'a>) -> Result<DecodeStatus> {
        out.clear();
        let rows = self.decode_bytes(frame)?;
        let Some(first) = rows.into_iter().next() else {
            return Ok(DecodeStatus::Skipped);
        };
        for (k, v) in first.into_fields() {
            out.push(Cow::Owned(k), Cow::Owned(v));
        }
        Ok(DecodeStatus::Decoded)
    }
}

#[derive(Debug, Clone)]
pub struct ParquetSource {
    pub id: String,
    pub path: PathBuf,
    pub batch_size: usize,
}

impl ParquetSource {
    pub fn new(id: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            id: id.into(),
            path: path.into(),
            batch_size: 1024,
        }
    }
}

impl InputSource for ParquetSource {
    fn discover(&self) -> BoxFuture<'_, Result<Vec<InputUnit>>> {
        Box::pin(async move {
            let path = self.path.clone();
            let meta = tokio::fs::metadata(&path).await.map_err(|e| {
                Error::new(ErrorKind::Io, format!("failed to stat parquet file: {e}"))
                    .with_file(path.display().to_string())
                    .with_source(e)
            })?;
            let path_clone = path.clone();
            let fp = tokio::task::spawn_blocking(move || fingerprint_file(&path_clone))
                .await
                .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))??;
            Ok(vec![InputUnit {
                id: format!("{}:{}", self.id, path.display()),
                path: path.display().to_string(),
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
            let path = PathBuf::from(&unit.path);
            let unit_id = unit.id.clone();
            let batch_size = self.batch_size.max(1);
            let skip_rows = resume_from.map_or(0, |c| c.line_number);

            let rows = tokio::task::spawn_blocking(move || {
                read_parquet_rows(&path, &unit_id, batch_size, skip_rows)
            })
            .await
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))??;

            Ok(Box::pin(futures::stream::iter(rows.into_iter().map(Ok))) as RowStream)
        })
    }
}

fn read_parquet_rows(
    path: &std::path::Path,
    unit_id: &str,
    batch_size: usize,
    skip_rows: u64,
) -> Result<Vec<RecordRow>> {
    let file = File::open(path).map_err(|e| {
        Error::new(ErrorKind::Io, format!("open parquet failed: {e}"))
            .with_file(path.display().to_string())
            .with_source(e)
    })?;
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .map_err(|e| Error::new(ErrorKind::Codec, format!("invalid parquet: {e}")))?
        .with_batch_size(batch_size)
        .build()
        .map_err(|e| {
            Error::new(
                ErrorKind::Codec,
                format!("parquet reader build failed: {e}"),
            )
        })?;

    let mut out = Vec::new();
    let mut line_no = 0u64;
    for batch_res in reader {
        let batch = batch_res
            .map_err(|e| Error::new(ErrorKind::Codec, format!("parquet batch error: {e}")))?;
        let schema = batch.schema();
        for row_idx in 0..batch.num_rows() {
            line_no += 1;
            if line_no <= skip_rows {
                continue;
            }
            let mut fields = BTreeMap::new();
            for (col_idx, field) in schema.fields().iter().enumerate() {
                if let Some(val) = cell_to_string(&batch, col_idx, row_idx) {
                    fields.insert(field.name().clone(), val);
                }
            }
            out.push(RecordRow {
                unit_id: unit_id.to_owned(),
                line_number: line_no,
                byte_offset: line_no,
                raw: String::new(),
                fields,
            });
        }
    }
    Ok(out)
}

fn cell_to_string(batch: &RecordBatch, col: usize, row: usize) -> Option<String> {
    let arr = batch.column(col);
    if arr.is_null(row) {
        return None;
    }
    match arr.data_type() {
        DataType::Utf8 => Some(arr.as_string::<i32>().value(row).to_owned()),
        DataType::LargeUtf8 => Some(arr.as_string::<i64>().value(row).to_owned()),
        DataType::Boolean => Some(arr.as_boolean().value(row).to_string()),
        DataType::Int32 => Some(arr.as_primitive::<Int32Type>().value(row).to_string()),
        DataType::Int64 => Some(arr.as_primitive::<Int64Type>().value(row).to_string()),
        DataType::Float32 => Some(arr.as_primitive::<Float32Type>().value(row).to_string()),
        DataType::Float64 => Some(arr.as_primitive::<Float64Type>().value(row).to_string()),
        _ => None,
    }
}
