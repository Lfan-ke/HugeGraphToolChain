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

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

use crate::id::{EdgeId, VertexId};
use crate::value::UpdateStrategy;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vertex {
    pub id: VertexId,
    pub label: String,
    #[serde(default)]
    pub properties: BTreeMap<String, JsonValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewVertex {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<VertexId>,
    pub label: String,
    #[serde(default)]
    pub properties: BTreeMap<String, JsonValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub id: EdgeId,
    pub label: String,
    #[serde(rename = "outV")]
    pub out_v: VertexId,
    #[serde(rename = "inV")]
    pub in_v: VertexId,
    #[serde(rename = "outVLabel", default)]
    pub out_v_label: String,
    #[serde(rename = "inVLabel", default)]
    pub in_v_label: String,
    #[serde(default)]
    pub properties: BTreeMap<String, JsonValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewEdge {
    pub label: String,
    #[serde(rename = "outV")]
    pub out_v: VertexId,
    #[serde(rename = "inV")]
    pub in_v: VertexId,
    #[serde(rename = "outVLabel")]
    pub out_v_label: String,
    #[serde(rename = "inVLabel")]
    pub in_v_label: String,
    #[serde(default)]
    pub properties: BTreeMap<String, JsonValue>,
}

pub type UpdateStrategyMap = BTreeMap<String, UpdateStrategy>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchVertexRequest {
    pub vertices: Vec<NewVertex>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub update_strategies: UpdateStrategyMap,
    #[serde(default)]
    pub create_if_not_exist: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchEdgeRequest {
    pub edges: Vec<NewEdge>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub update_strategies: UpdateStrategyMap,
    #[serde(default = "default_true")]
    pub check_vertex: bool,
    #[serde(default)]
    pub create_if_not_exist: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub seen_keys: BTreeSet<String>,
}
