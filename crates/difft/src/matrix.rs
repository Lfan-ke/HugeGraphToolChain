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

use std::fmt::Write;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParityStatus {
    Pass,
    Fail,
    Skipped,
    Unsupported,
}

impl ParityStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Skipped => "SKIPPED",
            Self::Unsupported => "UNSUPPORTED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParityRow {
    pub capability: String,
    pub upstream_ref: String,
    pub rust_target: String,
    pub status: ParityStatus,
    pub notes: String,
}

pub fn render_parity_matrix(rows: &[ParityRow]) -> String {
    let mut out = String::from(
        "| Capability | Upstream | Rust Target | Status | Notes |\n\
         | :---: | :---: | :---: | :---: | :---: |\n",
    );
    for row in rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            escape_cell(&row.capability),
            escape_cell(&row.upstream_ref),
            escape_cell(&row.rust_target),
            row.status.as_str(),
            escape_cell(&row.notes),
        );
    }
    out
}

fn escape_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_centered_markdown_table() {
        let md = render_parity_matrix(&[ParityRow {
            capability: "schema.property_key".to_owned(),
            upstream_ref: "PropertyKeyAPI".to_owned(),
            rust_target: "SchemaClient::create_property_key".to_owned(),
            status: ParityStatus::Pass,
            notes: "exact wire parity".to_owned(),
        }]);
        assert!(md.contains("| :---: | :---: | :---: | :---: | :---: |"));
        assert!(md.contains("| schema.property_key | PropertyKeyAPI |"));
    }
}
