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

use std::sync::Mutex;
use std::time::Duration;

use hugegraph_common::Error;

use crate::traits::{HttpRequest, HttpResponse};

pub trait RequestObserver: Send + Sync + std::fmt::Debug {
    fn on_request(&self, _request: &HttpRequest) {}
    fn on_response(&self, _request: &HttpRequest, _response: &HttpResponse, _elapsed: Duration) {}
    fn on_error(&self, _request: &HttpRequest, _error: &Error, _elapsed: Duration) {}
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NoopObserver;

impl RequestObserver for NoopObserver {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedExchange {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub status: Option<u16>,
    pub request_body: Option<Vec<u8>>,
    pub response_body: Option<Vec<u8>>,
    pub elapsed_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Default)]
pub struct DifftRecorder {
    records: Mutex<Vec<RecordedExchange>>,
}

impl DifftRecorder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn records(&self) -> Vec<RecordedExchange> {
        self.records
            .lock()
            .map_or_else(|_| Vec::new(), |g| g.clone())
    }

    pub fn take(&self) -> Vec<RecordedExchange> {
        self.records
            .lock()
            .map_or_else(|_| Vec::new(), |mut g| std::mem::take(&mut *g))
    }
}

impl RequestObserver for DifftRecorder {
    fn on_response(&self, request: &HttpRequest, response: &HttpResponse, elapsed: Duration) {
        if let Ok(mut guard) = self.records.lock() {
            guard.push(RecordedExchange {
                method: request.method.to_string(),
                path: request.path.clone(),
                query: request.query.clone(),
                status: Some(response.status.as_u16()),
                request_body: request.body.as_ref().map(|b| b.to_vec()),
                response_body: Some(response.body.to_vec()),
                elapsed_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
                error: None,
            });
        }
    }

    fn on_error(&self, request: &HttpRequest, error: &Error, elapsed: Duration) {
        if let Ok(mut guard) = self.records.lock() {
            guard.push(RecordedExchange {
                method: request.method.to_string(),
                path: request.path.clone(),
                query: request.query.clone(),
                status: error.status,
                request_body: request.body.as_ref().map(|b| b.to_vec()),
                response_body: None,
                elapsed_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
                error: Some(error.to_string()),
            });
        }
    }
}
