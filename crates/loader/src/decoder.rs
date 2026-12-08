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

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::RwLock;

use hugegraph_common::{Error, ErrorKind, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeStatus {
    Decoded,
    Skipped,
    HeaderConsumed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowBuf<'a> {
    fields: Vec<(Cow<'a, str>, Cow<'a, str>)>,
}

impl<'a> RowBuf<'a> {
    pub fn clear(&mut self) {
        self.fields.clear();
    }

    pub fn push(&mut self, key: impl Into<Cow<'a, str>>, value: impl Into<Cow<'a, str>>) {
        self.fields.push((key.into(), value.into()));
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .rev()
            .find(|(k, _)| k.as_ref() == key)
            .map(|(_, v)| v.as_ref())
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Cow<'a, str>> {
        self.fields
            .iter_mut()
            .rev()
            .find(|(k, _)| k.as_ref() == key)
            .map(|(_, v)| v)
    }

    pub fn set(&mut self, key: impl Into<Cow<'a, str>>, value: impl Into<Cow<'a, str>>) {
        let key_cow = key.into();
        if let Some((_, existing)) = self
            .fields
            .iter_mut()
            .rev()
            .find(|(k, _)| k.as_ref() == key_cow.as_ref())
        {
            *existing = value.into();
        } else {
            self.fields.push((key_cow, value.into()));
        }
    }

    pub fn remove(&mut self, key: &str) -> bool {
        let prev_len = self.fields.len();
        self.fields.retain(|(k, _)| k.as_ref() != key);
        self.fields.len() != prev_len
    }

    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.fields.iter().map(|(k, v)| (k.as_ref(), v.as_ref()))
    }

    pub fn into_fields(self) -> BTreeMap<String, String> {
        self.fields
            .into_iter()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect()
    }
}

pub trait RecordDecoder: Send + Sync + std::fmt::Debug {
    fn decode_frame<'a>(&self, frame: &'a [u8], out: &mut RowBuf<'a>) -> Result<DecodeStatus>;
}

#[derive(Debug)]
pub struct CsvDecoder {
    delimiter: u8,
    header: RwLock<Vec<String>>,
}

impl CsvDecoder {
    pub fn new(header: Vec<String>) -> Self {
        Self {
            delimiter: b',',
            header: RwLock::new(header),
        }
    }

    pub fn with_delimiter(mut self, delimiter: u8) -> Self {
        self.delimiter = delimiter;
        self
    }
}

impl RecordDecoder for CsvDecoder {
    fn decode_frame<'a>(&self, frame: &'a [u8], out: &mut RowBuf<'a>) -> Result<DecodeStatus> {
        out.clear();
        let mut rdr = csv::ReaderBuilder::new()
            .has_headers(false)
            .delimiter(self.delimiter)
            .from_reader(frame);
        let rec = rdr
            .records()
            .next()
            .transpose()
            .map_err(|e| Error::new(ErrorKind::Codec, format!("CSV parse error: {e}")))?;
        let Some(rec) = rec else {
            return Ok(DecodeStatus::Skipped);
        };
        {
            let mut hdr = self
                .header
                .write()
                .map_err(|e| Error::new(ErrorKind::Io, format!("CSV header lock poisoned: {e}")))?;
            if hdr.is_empty() {
                *hdr = rec.iter().map(str::to_owned).collect();
                return Ok(DecodeStatus::HeaderConsumed);
            }
        }
        let hdr = self
            .header
            .read()
            .map_err(|e| Error::new(ErrorKind::Io, format!("CSV header lock poisoned: {e}")))?;
        for (col, val) in hdr.iter().zip(rec.iter()) {
            out.push(Cow::Owned(col.clone()), Cow::Owned(val.to_owned()));
        }
        Ok(DecodeStatus::Decoded)
    }
}

#[derive(Debug, Clone, Default)]
pub struct JsonDecoder;

impl RecordDecoder for JsonDecoder {
    fn decode_frame<'a>(&self, frame: &'a [u8], out: &mut RowBuf<'a>) -> Result<DecodeStatus> {
        out.clear();
        let raw = std::str::from_utf8(frame)
            .map_err(|e| Error::new(ErrorKind::Codec, format!("UTF-8 error in JSON line: {e}")))?
            .trim();
        if raw.is_empty() {
            return Ok(DecodeStatus::Skipped);
        }
        let val: serde_json::Value = serde_json::from_str(raw)
            .map_err(|e| Error::new(ErrorKind::Codec, format!("JSON parse error: {e}")))?;
        let Some(obj) = val.as_object() else {
            return Ok(DecodeStatus::Skipped);
        };
        for (k, v) in obj {
            let s = match v {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            out.push(Cow::Owned(k.clone()), Cow::Owned(s));
        }
        Ok(DecodeStatus::Decoded)
    }
}

#[derive(Debug, Clone)]
pub struct TextDecoder {
    pub delimiter: String,
    pub columns: Vec<String>,
}

impl TextDecoder {
    pub fn new(delimiter: impl Into<String>, columns: Vec<String>) -> Self {
        Self {
            delimiter: delimiter.into(),
            columns,
        }
    }
}

impl RecordDecoder for TextDecoder {
    fn decode_frame<'a>(&self, frame: &'a [u8], out: &mut RowBuf<'a>) -> Result<DecodeStatus> {
        out.clear();
        let line = std::str::from_utf8(frame)
            .map_err(|e| Error::new(ErrorKind::Codec, format!("UTF-8 error in text frame: {e}")))?
            .trim_end_matches(&['\r', '\n'][..]);
        if line.is_empty() {
            return Ok(DecodeStatus::Skipped);
        }
        for (idx, part) in line.split(&self.delimiter).enumerate() {
            let col = self
                .columns
                .get(idx)
                .map(|s| Cow::Owned(s.clone()))
                .unwrap_or_else(|| Cow::Owned(format!("col_{idx}")));
            out.push(col, Cow::Borrowed(part));
        }
        Ok(DecodeStatus::Decoded)
    }
}
