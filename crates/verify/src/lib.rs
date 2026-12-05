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
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

pub mod capi;
pub mod jni_api;
pub mod ops;
pub mod proofs;

use std::sync::OnceLock;

use tokio::runtime::Runtime;

pub use ops::{dispatch, dispatch_bytes};

pub(crate) fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("cannot build bridge runtime")
    })
}

pub(crate) fn call(request: &[u8]) -> Vec<u8> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        runtime().block_on(async { ops::dispatch_bytes(request).await })
    }));
    let text = match result {
        Ok(text) => text,
        Err(_) => r#"{"ok":false,"error":"bridge panicked"}"#.to_owned(),
    };
    text.into_bytes()
}
