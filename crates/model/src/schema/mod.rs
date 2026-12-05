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

pub mod groovy;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

use crate::value::{AggregateType, Cardinality, DataType, Frequency, IndexType, WriteType};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "id_strategy", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IdStrategySpec {
    #[default]
    Automatic,
    PrimaryKey {
        primary_keys: Vec<String>,
    },
    CustomizeString,
    CustomizeNumber,
    CustomizeUuid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyKey {
    pub name: String,
    #[serde(default)]
    pub data_type: DataType,
    #[serde(default)]
    pub cardinality: Cardinality,
    #[serde(default)]
    pub aggregate_type: AggregateType,
    #[serde(default)]
    pub write_type: WriteType,
    #[serde(default)]
    pub user_data: BTreeMap<String, JsonValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VertexLabel {
    pub name: String,
    #[serde(flatten)]
    pub id_strategy: IdStrategySpec,
    #[serde(default)]
    pub properties: Vec<String>,
    #[serde(default)]
    pub nullable_keys: Vec<String>,
    #[serde(default)]
    pub ttl: i64,
    #[serde(default)]
    pub ttl_start_time: Option<String>,
    #[serde(default = "default_true")]
    pub enable_label_index: bool,
    #[serde(default)]
    pub user_data: BTreeMap<String, JsonValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeLabel {
    pub name: String,
    pub source_label: String,
    pub target_label: String,
    #[serde(default)]
    pub frequency: Frequency,
    #[serde(default)]
    pub properties: Vec<String>,
    #[serde(default)]
    pub sort_keys: Vec<String>,
    #[serde(default)]
    pub nullable_keys: Vec<String>,
    #[serde(default)]
    pub ttl: i64,
    #[serde(default)]
    pub ttl_start_time: Option<String>,
    #[serde(default = "default_true")]
    pub enable_label_index: bool,
    #[serde(default)]
    pub user_data: BTreeMap<String, JsonValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndexLabel {
    pub name: String,
    pub base_type: IndexBaseType,
    pub base_value: String,
    pub index_type: IndexType,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub user_data: BTreeMap<String, JsonValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IndexBaseType {
    VertexLabel,
    EdgeLabel,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SchemaSnapshot {
    #[serde(default)]
    pub propertykeys: Vec<PropertyKey>,
    #[serde(default)]
    pub vertexlabels: Vec<VertexLabel>,
    #[serde(default)]
    pub edgelabels: Vec<EdgeLabel>,
    #[serde(default)]
    pub indexlabels: Vec<IndexLabel>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SchemaSpec {
    pub property_keys: Vec<PropertyKey>,
    pub vertex_labels: Vec<VertexLabel>,
    pub edge_labels: Vec<EdgeLabel>,
    pub index_labels: Vec<IndexLabel>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SchemaDiff {
    pub create_property_keys: Vec<PropertyKey>,
    pub create_vertex_labels: Vec<VertexLabel>,
    pub create_edge_labels: Vec<EdgeLabel>,
    pub create_index_labels: Vec<IndexLabel>,
    pub append_vertex_properties: Vec<(String, Vec<String>)>,
    pub append_edge_properties: Vec<(String, Vec<String>)>,
}

impl SchemaSpec {
    pub fn diff_against(&self, current: &SchemaSnapshot) -> SchemaDiff {
        let existing_pks: BTreeSet<&str> = current
            .propertykeys
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        let existing_vls: BTreeMap<&str, &VertexLabel> = current
            .vertexlabels
            .iter()
            .map(|v| (v.name.as_str(), v))
            .collect();
        let existing_els: BTreeMap<&str, &EdgeLabel> = current
            .edgelabels
            .iter()
            .map(|e| (e.name.as_str(), e))
            .collect();
        let existing_ils: BTreeSet<&str> = current
            .indexlabels
            .iter()
            .map(|i| i.name.as_str())
            .collect();

        let mut diff = SchemaDiff::default();
        for pk in &self.property_keys {
            if !existing_pks.contains(pk.name.as_str()) {
                diff.create_property_keys.push(pk.clone());
            }
        }
        for vl in &self.vertex_labels {
            match existing_vls.get(vl.name.as_str()) {
                None => diff.create_vertex_labels.push(vl.clone()),
                Some(existing) => {
                    let missing: Vec<String> = vl
                        .properties
                        .iter()
                        .filter(|p| !existing.properties.contains(p))
                        .cloned()
                        .collect();
                    if !missing.is_empty() {
                        diff.append_vertex_properties
                            .push((vl.name.clone(), missing));
                    }
                }
            }
        }
        for el in &self.edge_labels {
            match existing_els.get(el.name.as_str()) {
                None => diff.create_edge_labels.push(el.clone()),
                Some(existing) => {
                    let missing: Vec<String> = el
                        .properties
                        .iter()
                        .filter(|p| !existing.properties.contains(p))
                        .cloned()
                        .collect();
                    if !missing.is_empty() {
                        diff.append_edge_properties.push((el.name.clone(), missing));
                    }
                }
            }
        }
        for il in &self.index_labels {
            if !existing_ils.contains(il.name.as_str()) {
                diff.create_index_labels.push(il.clone());
            }
        }
        diff
    }
}
