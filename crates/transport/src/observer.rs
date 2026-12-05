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
