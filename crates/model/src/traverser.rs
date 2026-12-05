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

use crate::id::VertexId;
use crate::value::Direction;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepFilter {
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub properties: BTreeMap<String, JsonValue>,
    #[serde(default)]
    pub degree: Option<i64>,
    #[serde(default)]
    pub skip_degree: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShortestPathRequest {
    pub source: VertexId,
    pub target: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub max_depth: u32,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub skip_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AllShortestPathsRequest {
    pub source: VertexId,
    pub target: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub max_depth: u32,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub skip_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeightedShortestPathRequest {
    pub source: VertexId,
    pub target: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub weight: String,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub skip_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub with_vertex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SingleSourceShortestPathRequest {
    pub source: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub weight: String,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub skip_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub with_vertex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiNodeShortestPathRequest {
    pub vertices: Vec<VertexId>,
    pub step: StepFilter,
    pub max_depth: u32,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub with_vertex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathsRequest {
    pub source: VertexId,
    pub target: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub max_depth: u32,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomizedPathsRequest {
    pub sources: JsonValue,
    pub steps: Vec<StepFilter>,
    #[serde(default)]
    pub sort_by: Option<String>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub with_vertex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrosspointsRequest {
    pub source: VertexId,
    pub target: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub max_depth: u32,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomizedCrosspointsRequest {
    pub sources: JsonValue,
    pub path_patterns: Vec<JsonValue>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub with_path: bool,
    #[serde(default)]
    pub with_vertex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KoutRequest {
    pub source: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub max_depth: u32,
    #[serde(default)]
    pub nearest: bool,
    #[serde(default)]
    pub count_only: bool,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KneighborRequest {
    pub source: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub max_depth: u32,
    #[serde(default)]
    pub count_only: bool,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RaysRequest {
    pub source: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub max_depth: u32,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RingsRequest {
    pub source: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    pub max_depth: u32,
    #[serde(default)]
    pub source_in_ring: bool,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SameNeighborsRequest {
    pub vertex: VertexId,
    pub other: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JaccardSimilarityRequest {
    pub vertex: VertexId,
    pub other: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub max_degree: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JaccardSimilarRequest {
    pub vertex: VertexId,
    pub step: StepFilter,
    #[serde(default)]
    pub top: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdamicAdarRequest {
    pub vertex: VertexId,
    pub other: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub max_degree: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResourceAllocationRequest {
    pub vertex: VertexId,
    pub other: VertexId,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub max_degree: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonalRankRequest {
    pub source: VertexId,
    pub label: String,
    pub alpha: f64,
    #[serde(default)]
    pub max_depth: Option<u32>,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub sorted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeighborRankRequest {
    pub source: VertexId,
    pub steps: Vec<StepFilter>,
    pub alpha: f64,
    #[serde(default)]
    pub capacity: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountRequest {
    pub source: VertexId,
    pub steps: Vec<StepFilter>,
    #[serde(default)]
    pub contains_traversed: bool,
    #[serde(default)]
    pub dedup_size: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplatePathsRequest {
    pub sources: JsonValue,
    pub targets: JsonValue,
    pub steps: Vec<StepFilter>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub with_vertex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FusiformSimilarityRequest {
    pub sources: JsonValue,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub direction: Direction,
    pub min_neighbors: u32,
    pub alpha: f64,
    pub min_similars: u32,
    #[serde(default)]
    pub top: Option<i64>,
    #[serde(default)]
    pub group_property: Option<String>,
    #[serde(default)]
    pub max_degree: Option<i64>,
    #[serde(default)]
    pub capacity: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub with_intermediary: bool,
    #[serde(default)]
    pub with_vertex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerticesScanRequest {
    pub ids: Vec<VertexId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgesScanRequest {
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraverserPath {
    pub objects: Vec<VertexId>,
    #[serde(default)]
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathsResponse {
    #[serde(default)]
    pub paths: Vec<TraverserPath>,
    #[serde(default)]
    pub vertices: Vec<JsonValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RanksResponse {
    #[serde(flatten)]
    pub scores: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shard {
    pub start: String,
    pub end: String,
    #[serde(default)]
    pub length: u64,
}
