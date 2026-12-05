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
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ExitCode {
    Ok = 0,
    Usage = 2,
    Auth = 3,
    Network = 4,
    Server = 5,
    PartialFailure = 6,
    Interrupted = 130,
}

impl ExitCode {
    pub fn code(self) -> i32 {
        self as i32
    }
}

pub fn map_error_to_exit_code(err: &Error) -> ExitCode {
    match err.kind {
        ErrorKind::Validation | ErrorKind::Config | ErrorKind::Codec => ExitCode::Usage,
        ErrorKind::Auth => ExitCode::Auth,
        ErrorKind::Cancelled => ExitCode::Interrupted,
        ErrorKind::Transport | ErrorKind::Timeout => ExitCode::Network,
        ErrorKind::Server
        | ErrorKind::NotFound
        | ErrorKind::Conflict
        | ErrorKind::RateLimited
        | ErrorKind::Unsupported
        | ErrorKind::Io => ExitCode::Server,
        _ => ExitCode::Server,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    #[default]
    Table,
    Json,
    Ndjson,
}

pub fn format_output<T: Serialize>(value: &T, format: OutputFormat) -> Result<String> {
    match format {
        OutputFormat::Json => serde_json::to_string_pretty(value)
            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e)),
        OutputFormat::Ndjson => {
            let val = serde_json::to_value(value)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))?;
            if let Some(arr) = val.as_array() {
                let mut out = String::new();
                for item in arr {
                    let line = serde_json::to_string(item)
                        .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))?;
                    out.push_str(&line);
                    out.push('\n');
                }
                Ok(out)
            } else {
                serde_json::to_string(&val)
                    .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))
            }
        }
        OutputFormat::Table => serde_json::to_string_pretty(value)
            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e)),
    }
}
