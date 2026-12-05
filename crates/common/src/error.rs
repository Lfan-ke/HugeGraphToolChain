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
use std::ops::Deref;

use thiserror::Error;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Validation,
    Config,
    Io,
    Codec,
    Transport,
    Auth,
    NotFound,
    Conflict,
    RateLimited,
    Timeout,
    Server,
    Unsupported,
    Cancelled,
}

#[derive(Debug)]
pub struct ErrorInner {
    pub kind: ErrorKind,
    pub message: String,
    pub file: Option<String>,
    pub field: Option<String>,
    pub value: Option<String>,
    pub server_code: Option<i32>,
    pub status: Option<u16>,
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

#[derive(Debug, Error)]
#[error("{inner}")]
pub struct Error {
    inner: Box<ErrorInner>,
}

impl Deref for Error {
    type Target = ErrorInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl Error {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            inner: Box::new(ErrorInner {
                kind,
                message: message.into(),
                file: None,
                field: None,
                value: None,
                server_code: None,
                status: None,
                source: None,
            }),
        }
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.inner.file = Some(file.into());
        self
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.inner.field = Some(field.into());
        self
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.inner.value = Some(value.into());
        self
    }

    pub fn with_server_code(mut self, code: i32) -> Self {
        self.inner.server_code = Some(code);
        self
    }

    pub fn with_status(mut self, status: u16) -> Self {
        self.inner.status = Some(status);
        self
    }

    pub fn with_source(mut self, source: impl std::error::Error + Send + Sync + 'static) -> Self {
        self.inner.source = Some(Box::new(source));
        self
    }

    pub fn is_retryable(&self) -> bool {
        if matches!(
            self.inner.kind,
            ErrorKind::Transport | ErrorKind::RateLimited | ErrorKind::Timeout
        ) {
            return true;
        }
        matches!(self.inner.status, Some(408 | 429 | 500 | 502 | 503 | 504))
    }
}

impl fmt::Display for ErrorInner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:?}] {}", self.kind, self.message)?;
        if let Some(file) = &self.file {
            write!(f, " (file={file})")?;
        }
        if let Some(field) = &self.field {
            write!(f, " (field={field})")?;
        }
        if let Some(value) = &self.value {
            write!(f, " (value={value})")?;
        }
        if let Some(status) = self.status {
            write!(f, " (status={status})")?;
        }
        if let Some(code) = self.server_code {
            write!(f, " (server_code={code})")?;
        }
        Ok(())
    }
}
