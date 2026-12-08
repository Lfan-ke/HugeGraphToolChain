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

pub mod auth;
pub mod envelope;
pub mod http;
pub mod observer;
pub mod routes;
pub mod runtime;
pub mod traits;

pub use auth::{AuthProvider, BasicAuth, BoxFuture, NoAuth, TokenAuth, TokenLoginAuth};
pub use envelope::{decode_json_checked, map_rest_error};
pub use http::{HttpTransport, HttpTransportConfig, OutboundPolicy};
pub use observer::{DifftRecorder, NoopObserver, RecordedExchange, RequestObserver};
pub use routes::{EndpointKind, RouteProfile, RouteResolver, ServerCapabilities};
pub use runtime::AsyncRuntime;
#[cfg(feature = "runtime-tokio")]
pub use runtime::TokioRuntime;
pub use traits::{DynTransport, HttpRequest, HttpResponse, Transport};
