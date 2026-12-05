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

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{Error, ErrorKind, Result};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RelPath(String);

impl RelPath {
    pub fn parse(raw: &str) -> Result<Self> {
        let normalized = raw.replace('\\', "/");
        if normalized.is_empty()
            || normalized.starts_with('/')
            || normalized.contains('\0')
            || normalized.as_bytes().get(1) == Some(&b':')
        {
            return Err(Error::new(
                ErrorKind::Validation,
                "path must be a non-empty relative path",
            )
            .with_field("rel_path")
            .with_value(raw));
        }
        let mut parts = Vec::new();
        for seg in normalized.split('/') {
            if seg.is_empty() || seg == "." {
                continue;
            }
            if seg == ".." {
                return Err(Error::new(
                    ErrorKind::Validation,
                    "relative path must not contain '..'",
                )
                .with_field("rel_path")
                .with_value(raw));
            }
            parts.push(seg);
        }
        if parts.is_empty() {
            return Err(
                Error::new(ErrorKind::Validation, "relative path resolves to empty")
                    .with_field("rel_path")
                    .with_value(raw),
            );
        }
        Ok(Self(parts.join("/")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        assert!(RelPath::parse("../etc/passwd").is_err());
        assert!(RelPath::parse("/etc/passwd").is_err());
        assert!(RelPath::parse("C:\\temp\\a").is_err());
        assert_eq!(
            RelPath::parse("data\\nodes.csv").unwrap().as_str(),
            "data/nodes.csv"
        );
    }
}
