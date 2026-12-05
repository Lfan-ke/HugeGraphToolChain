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

use hugegraph::loader::{FileFormat, LoadMapping, LoaderConfig, SourceSpec, VertexMapping};

fn main() {
    let mut field_mapping = BTreeMap::new();
    field_mapping.insert("name".to_owned(), "name".to_owned());
    field_mapping.insert("age".to_owned(), "age".to_owned());

    let mapping = LoadMapping {
        sources: vec![SourceSpec {
            id: "persons".to_owned(),
            kind: "file".to_owned(),
            path: "persons.csv".to_owned(),
            format: FileFormat::Csv,
            header: vec!["name".to_owned(), "age".to_owned()],
            skipped_regex: None,
        }],
        vertices: vec![VertexMapping {
            source: "persons".to_owned(),
            label: "person".to_owned(),
            id_field: Some("name".to_owned()),
            field_mapping,
            ..VertexMapping::default()
        }],
        edges: Vec::new(),
    };

    let config = LoaderConfig::default();
    println!(
        "configured {} vertex mapping(s) with batch_size={}",
        mapping.vertices.len(),
        config.batch_size
    );
}
