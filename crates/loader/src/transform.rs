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
