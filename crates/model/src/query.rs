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

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GremlinJobRequest {
    pub gremlin: String,
    #[serde(default)]
    pub bindings: BTreeMap<String, JsonValue>,
    #[serde(default = "default_gremlin_lang")]
    pub language: String,
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
}

fn default_gremlin_lang() -> String {
    "gremlin-groovy".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CypherRequest {
    pub query: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GremlinResponse {
    #[serde(default, rename = "requestId")]
    pub request_id: Option<String>,
    pub status: Option<JsonValue>,
    pub result: Option<JsonValue>,
}
