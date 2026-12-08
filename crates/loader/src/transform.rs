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

use regex::Regex;

use crate::source::RecordRow;

pub trait FieldTransform: Send + Sync {
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()>;
}

impl<F> FieldTransform for F
where
    F: Fn(&mut RecordRow) -> hugegraph_common::Result<()> + Send + Sync,
{
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()> {
        (self)(row)
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrimTransform;

impl FieldTransform for TrimTransform {
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()> {
        for v in row.fields.values_mut() {
            let trimmed = v.trim().to_owned();
            *v = trimmed;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct RegexExtractTransform {
    pub field: String,
    pub pattern: Regex,
}

impl FieldTransform for RegexExtractTransform {
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()> {
        if let Some(val) = row.fields.get_mut(&self.field)
            && let Some(caps) = self.pattern.captures(val)
            && let Some(m) = caps.get(1).or_else(|| caps.get(0))
        {
            *val = m.as_str().to_owned();
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ValueMapTransform {
    pub mapping: BTreeMap<String, BTreeMap<String, String>>,
}

impl FieldTransform for ValueMapTransform {
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()> {
        for (field, replacements) in &self.mapping {
            if let Some(cur) = row.fields.get_mut(field)
                && let Some(next) = replacements.get(cur.as_str())
            {
                *cur = next.clone();
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct NullNormalizeTransform {
    pub null_tokens: Vec<String>,
}

impl FieldTransform for NullNormalizeTransform {
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()> {
        row.fields
            .retain(|_, v| !self.null_tokens.iter().any(|tok| tok == v));
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct DateNormalizeTransform {
    pub field: String,
}

impl FieldTransform for DateNormalizeTransform {
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()> {
        if let Some(val) = row.fields.get_mut(&self.field) {
            *val = normalize_iso_date(val)?;
        }
        Ok(())
    }
}

fn normalize_iso_date(raw: &str) -> hugegraph_common::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(hugegraph_common::Error::new(
            hugegraph_common::ErrorKind::Validation,
            "empty date string",
        ));
    }
    let normalized = trimmed.replace('/', "-");
    let (date_part, time_part) = if let Some((d, t)) = normalized.split_once('T') {
        (d, Some(t.trim_end_matches('Z')))
    } else if let Some((d, t)) = normalized.split_once(' ') {
        (d, Some(t.trim_end_matches('Z')))
    } else {
        (normalized.as_str(), None)
    };
    let mut d_parts = date_part.split('-');
    let (Some(y_s), Some(m_s), Some(day_s), None) = (
        d_parts.next(),
        d_parts.next(),
        d_parts.next(),
        d_parts.next(),
    ) else {
        return Err(hugegraph_common::Error::new(
            hugegraph_common::ErrorKind::Validation,
            format!("invalid date format: '{raw}'"),
        ));
    };
    let year: u32 = y_s.parse().map_err(|_| {
        hugegraph_common::Error::new(hugegraph_common::ErrorKind::Validation, "invalid year")
    })?;
    let month: u32 = m_s.parse().map_err(|_| {
        hugegraph_common::Error::new(hugegraph_common::ErrorKind::Validation, "invalid month")
    })?;
    let day: u32 = day_s.parse().map_err(|_| {
        hugegraph_common::Error::new(hugegraph_common::ErrorKind::Validation, "invalid day")
    })?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(hugegraph_common::Error::new(
            hugegraph_common::ErrorKind::Validation,
            format!("date out of range: '{raw}'"),
        ));
    }
    let (hour, min, sec) = if let Some(tp) = time_part {
        let mut t_parts = tp.split(':');
        let (Some(h_s), Some(mi_s), Some(s_s), None) = (
            t_parts.next(),
            t_parts.next(),
            t_parts.next(),
            t_parts.next(),
        ) else {
            return Err(hugegraph_common::Error::new(
                hugegraph_common::ErrorKind::Validation,
                format!("invalid time format: '{raw}'"),
            ));
        };
        let s_clean = s_s.split('.').next().unwrap_or(s_s);
        let h: u32 = h_s.parse().map_err(|_| {
            hugegraph_common::Error::new(hugegraph_common::ErrorKind::Validation, "invalid hour")
        })?;
        let mi: u32 = mi_s.parse().map_err(|_| {
            hugegraph_common::Error::new(hugegraph_common::ErrorKind::Validation, "invalid minute")
        })?;
        let s: u32 = s_clean.parse().map_err(|_| {
            hugegraph_common::Error::new(hugegraph_common::ErrorKind::Validation, "invalid second")
        })?;
        if h > 23 || mi > 59 || s > 59 {
            return Err(hugegraph_common::Error::new(
                hugegraph_common::ErrorKind::Validation,
                format!("time out of range: '{raw}'"),
            ));
        }
        (h, mi, s)
    } else {
        (0, 0, 0)
    };
    Ok(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z"
    ))
}

#[derive(Debug, Clone)]
pub struct ConditionalMapTransform {
    pub condition_field: String,
    pub equals: String,
    pub target_field: String,
    pub value: String,
}

impl FieldTransform for ConditionalMapTransform {
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()> {
        if row
            .fields
            .get(&self.condition_field)
            .is_some_and(|v| v == &self.equals)
        {
            row.fields
                .insert(self.target_field.clone(), self.value.clone());
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Blake3HashTransform {
    pub source_fields: Vec<String>,
    pub target_field: String,
    pub separator: String,
}

impl FieldTransform for Blake3HashTransform {
    fn apply(&self, row: &mut RecordRow) -> hugegraph_common::Result<()> {
        let mut buf = String::new();
        for (idx, field) in self.source_fields.iter().enumerate() {
            if idx > 0 {
                buf.push_str(&self.separator);
            }
            if let Some(val) = row.fields.get(field) {
                buf.push_str(val);
            }
        }
        row.fields.insert(
            self.target_field.clone(),
            hugegraph_common::blake3_hex(buf.as_bytes()),
        );
        Ok(())
    }
}
