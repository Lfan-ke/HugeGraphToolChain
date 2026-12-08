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
use std::future::Future;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::{ResultSet, Value};

#[derive(Debug, Error)]
pub enum GremlinError {
    #[error("gremlin server error ({code}): {message}")]
    Server { code: i32, message: String },
    #[error("gremlin transport error: {0}")]
    Transport(String),
    #[error("gremlin codec error: {0}")]
    Codec(String),
    #[error("invalid traversal: {0}")]
    InvalidTraversal(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GremlinRequest {
    pub gremlin: String,
    #[serde(default)]
    pub bindings: BTreeMap<String, Value>,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
}

fn default_language() -> String {
    "gremlin-groovy".to_owned()
}

impl GremlinRequest {
    pub fn new(gremlin: impl Into<String>) -> Self {
        Self {
            gremlin: gremlin.into(),
            bindings: BTreeMap::new(),
            language: default_language(),
            aliases: BTreeMap::new(),
        }
    }

    pub fn with_bindings(mut self, bindings: BTreeMap<String, Value>) -> Self {
        self.bindings = bindings;
        self
    }
}

pub trait GremlinTransport: Send + Sync {
    fn execute(
        &self,
        request: GremlinRequest,
    ) -> impl Future<Output = Result<ResultSet, GremlinError>> + Send + use<'_, Self>;
}

impl<'a, T: GremlinTransport + ?Sized> GremlinTransport for &'a T {
    fn execute(
        &self,
        request: GremlinRequest,
    ) -> impl Future<Output = Result<ResultSet, GremlinError>> + Send + use<'_, 'a, T> {
        (**self).execute(request)
    }
}

impl<T: GremlinTransport + ?Sized> GremlinTransport for Box<T> {
    fn execute(
        &self,
        request: GremlinRequest,
    ) -> impl Future<Output = Result<ResultSet, GremlinError>> + Send + use<'_, T> {
        (**self).execute(request)
    }
}

impl<T: GremlinTransport + ?Sized> GremlinTransport for Arc<T> {
    fn execute(
        &self,
        request: GremlinRequest,
    ) -> impl Future<Output = Result<ResultSet, GremlinError>> + Send + use<'_, T> {
        (**self).execute(request)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::graphson::{GraphSonFormat, decode_value, encode_value};
    use crate::traversal::{P, g};

    #[test]
    fn traversal_bindings_escape_injection_and_enforce_3_8_steps() {
        let t = g::V([])
            .has_label(&["person"])
            .has("age", P::gte(18))
            .aggregate("seen")
            .out(&["knows"])
            .limit(10)
            .discard();
        let (script, bindings) = t.to_script_with_bindings();
        assert_eq!(
            script,
            "g.V().hasLabel('person').has('age', P.gte(_p0)).aggregate('seen').out('knows').limit(_p1).discard()"
        );
        assert_eq!(bindings.get("_p0"), Some(&Value::Int32(18)));
        assert_eq!(bindings.get("_p1"), Some(&Value::Int64(10)));
    }

    proptest! {
        #[test]
        fn graphson_v3_roundtrip_scalars(n in any::<i32>(), s in ".*") {
            let v_int = Value::Int32(n);
            let encoded = encode_value(&v_int, GraphSonFormat::V3);
            prop_assert_eq!(decode_value(&encoded).unwrap(), v_int);

            let v_str = Value::String(s);
            let encoded_str = encode_value(&v_str, GraphSonFormat::V3);
            prop_assert_eq!(decode_value(&encoded_str).unwrap(), v_str);
        }
    }
}
