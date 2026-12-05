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

use hugegraph_common::{Error, ErrorKind, Result};
use tokio::io::{AsyncRead, AsyncReadExt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalLine {
    pub line_number: u64,
    pub byte_offset: u64,
    pub text: String,
}

#[derive(Debug)]
pub struct LineFramer<R> {
    reader: R,
    buf: Vec<u8>,
    pos: usize,
    filled: usize,
    max_record_bytes: usize,
    line_number: u64,
    byte_offset: u64,
    eof: bool,
    pending_cr_check: bool,
}

impl<R: AsyncRead + Unpin> LineFramer<R> {
    pub fn new(reader: R, max_record_bytes: usize) -> Result<Self> {
        Self::with_chunk_size(reader, max_record_bytes, 64 * 1024)
    }

    pub fn with_chunk_size(reader: R, max_record_bytes: usize, chunk_size: usize) -> Result<Self> {
        if max_record_bytes == 0 {
            return Err(Error::new(
                ErrorKind::Validation,
                "max_record_bytes must be a positive integer",
            )
            .with_field("max_record_bytes")
            .with_value("0"));
        }
        Ok(Self {
            reader,
            buf: vec![0u8; chunk_size.max(1)],
            pos: 0,
            filled: 0,
            max_record_bytes,
            line_number: 0,
            byte_offset: 0,
            eof: false,
            pending_cr_check: false,
        })
    }

    async fn refill(&mut self) -> Result<bool> {
        if self.eof {
            return Ok(false);
        }
        let n = self.reader.read(&mut self.buf).await.map_err(|e| {
            Error::new(ErrorKind::Io, format!("line framer read failed: {e}")).with_source(e)
        })?;
        self.pos = 0;
        self.filled = n;
        if n == 0 {
            self.eof = true;
            return Ok(false);
        }
        Ok(true)
    }

    pub async fn next_line(&mut self) -> Result<Option<PhysicalLine>> {
        if self.pending_cr_check {
            self.pending_cr_check = false;
            if (self.pos < self.filled || self.refill().await?) && self.buf[self.pos] == b'\n' {
                self.pos += 1;
                self.byte_offset += 1;
            }
        }

        let start_offset = self.byte_offset;
        let mut raw = Vec::new();
        let mut saw_any = false;

        loop {
            if self.pos >= self.filled && !self.refill().await? {
                if !saw_any {
                    return Ok(None);
                }
                break;
            }

            let slice = &self.buf[self.pos..self.filled];
            if let Some(rel_idx) = slice.iter().position(|&b| b == b'\n' || b == b'\r') {
                let term = slice[rel_idx];
                let chunk = &slice[..rel_idx];
                if raw.len() + chunk.len() > self.max_record_bytes {
                    return Err(Error::new(
                        ErrorKind::Validation,
                        format!(
                            "record exceeds max_record_bytes ({})",
                            self.max_record_bytes
                        ),
                    )
                    .with_field("max_record_bytes")
                    .with_value((raw.len() + chunk.len()).to_string()));
                }
                raw.extend_from_slice(chunk);
                self.pos += rel_idx + 1;
                self.byte_offset += u64::try_from(rel_idx + 1).unwrap_or(u64::MAX);

                if term == b'\r' {
                    if self.pos < self.filled {
                        if self.buf[self.pos] == b'\n' {
                            self.pos += 1;
                            self.byte_offset += 1;
                        }
                    } else {
                        self.pending_cr_check = true;
                    }
                }
                break;
            }

            saw_any = true;
            if raw.len() + slice.len() > self.max_record_bytes {
                return Err(Error::new(
                    ErrorKind::Validation,
                    format!(
                        "record exceeds max_record_bytes ({})",
                        self.max_record_bytes
                    ),
                )
                .with_field("max_record_bytes")
                .with_value((raw.len() + slice.len()).to_string()));
            }
            raw.extend_from_slice(slice);
            self.byte_offset += u64::try_from(slice.len()).unwrap_or(u64::MAX);
            self.pos = self.filled;
        }

        self.line_number += 1;
        let text = String::from_utf8(raw).map_err(|e| {
            Error::new(
                ErrorKind::Codec,
                format!("invalid UTF-8 at line {}: {e}", self.line_number),
            )
            .with_field("line_number")
            .with_value(self.line_number.to_string())
        })?;
        Ok(Some(PhysicalLine {
            line_number: self.line_number,
            byte_offset: start_offset,
            text,
        }))
    }
}
