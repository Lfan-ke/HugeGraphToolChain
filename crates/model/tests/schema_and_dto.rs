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

use hugegraph_model::schema::{
    EdgeLabel, IdStrategySpec, IndexBaseType, IndexLabel, PropertyKey, SchemaSnapshot, SchemaSpec,
    VertexLabel, groovy::parse_groovy_schema,
};
use hugegraph_model::traverser::{KoutRequest, ShortestPathRequest};
use hugegraph_model::{
    Cardinality, DataType, Direction, Frequency, IndexType, SplicingId, VertexId,
};

#[test]
fn splicing_id_and_decimal_datatype_serialize() {
    let sp = SplicingId {
        label: "person".to_owned(),
        primary_values: vec!["alice!1".to_owned(), "2026".to_owned()],
    };
    assert_eq!(sp.encode(), "6:person!alice\\!1!2026");

    let pk = PropertyKey {
        name: "amount".to_owned(),
        data_type: DataType::Decimal,
        cardinality: Cardinality::Single,
        aggregate_type: Default::default(),
        write_type: Default::default(),
        user_data: BTreeMap::new(),
    };
    let json = serde_json::to_value(&pk).unwrap();
    assert_eq!(json["data_type"], "DECIMAL");
    assert_eq!(json["cardinality"], "SINGLE");
}

#[test]
fn schema_diff_computes_create_and_append_deltas_idempotently() {
    let spec = SchemaSpec {
        property_keys: vec![
            PropertyKey {
                name: "name".to_owned(),
                data_type: DataType::Text,
                cardinality: Cardinality::Single,
                aggregate_type: Default::default(),
                write_type: Default::default(),
                user_data: BTreeMap::new(),
            },
            PropertyKey {
                name: "age".to_owned(),
                data_type: DataType::Int,
                cardinality: Cardinality::Single,
                aggregate_type: Default::default(),
                write_type: Default::default(),
                user_data: BTreeMap::new(),
            },
        ],
        vertex_labels: vec![VertexLabel {
            name: "person".to_owned(),
            id_strategy: IdStrategySpec::PrimaryKey {
                primary_keys: vec!["name".to_owned()],
            },
            properties: vec!["name".to_owned(), "age".to_owned()],
            nullable_keys: vec!["age".to_owned()],
            ttl: 0,
            ttl_start_time: None,
            enable_label_index: true,
            user_data: BTreeMap::new(),
        }],
        edge_labels: vec![EdgeLabel {
            name: "knows".to_owned(),
            source_label: "person".to_owned(),
            target_label: "person".to_owned(),
            frequency: Frequency::Multiple,
            properties: vec!["age".to_owned()],
            sort_keys: vec![],
            nullable_keys: vec![],
            ttl: 0,
            ttl_start_time: None,
            enable_label_index: true,
            user_data: BTreeMap::new(),
        }],
        index_labels: vec![IndexLabel {
            name: "personByAge".to_owned(),
            base_type: IndexBaseType::VertexLabel,
            base_value: "person".to_owned(),
            index_type: IndexType::Range,
            fields: vec!["age".to_owned()],
            user_data: BTreeMap::new(),
        }],
    };

    let existing = SchemaSnapshot {
        propertykeys: vec![spec.property_keys[0].clone()],
        vertexlabels: vec![VertexLabel {
            properties: vec!["name".to_owned()],
            ..spec.vertex_labels[0].clone()
        }],
        edgelabels: vec![],
        indexlabels: vec![],
    };

    let diff = spec.diff_against(&existing);
    assert_eq!(diff.create_property_keys.len(), 1);
    assert_eq!(diff.create_property_keys[0].name, "age");
    assert_eq!(diff.create_vertex_labels.len(), 0);
    assert_eq!(
        diff.append_vertex_properties,
        vec![("person".to_owned(), vec!["age".to_owned()])]
    );
    assert_eq!(diff.create_edge_labels.len(), 1);
    assert_eq!(diff.create_index_labels.len(), 1);
}

#[test]
fn groovy_multiline_and_traverser_dtos_roundtrip() {
    let groovy = r#"
        /* block comment */
        schema.propertyKey("price")
            .asDecimal()
            .valueSingle()
            .ifNotExist()
            .create();
        schema.vertexLabel("item").useCustomizeUuidId().properties("price").create();
    "#;
    let parsed = parse_groovy_schema(groovy).unwrap();
    assert_eq!(parsed.property_keys[0].data_type, DataType::Decimal);
    assert_eq!(
        parsed.vertex_labels[0].id_strategy,
        IdStrategySpec::CustomizeUuid
    );

    let sp = ShortestPathRequest {
        source: VertexId::from("v1"),
        target: VertexId::from("v2"),
        direction: Direction::Out,
        label: Some("knows".to_owned()),
        max_depth: 4,
        max_degree: Some(1000),
        skip_degree: None,
        capacity: Some(10000),
    };
    let kout = KoutRequest {
        source: VertexId::from(42),
        direction: Direction::Both,
        label: None,
        max_depth: 2,
        nearest: true,
        count_only: true,
        max_degree: None,
        capacity: None,
        limit: Some(50),
    };
    assert_eq!(
        serde_json::from_value::<ShortestPathRequest>(serde_json::to_value(&sp).unwrap()).unwrap(),
        sp
    );
    assert_eq!(
        serde_json::from_value::<KoutRequest>(serde_json::to_value(&kout).unwrap()).unwrap(),
        kout
    );

    let v_str = VertexId::from("v1".to_owned());
    let v_int = VertexId::from(42i64);
    assert_eq!(v_str.to_string(), "v1");
    assert_eq!(v_int.to_string(), "42");
    assert_ne!(v_str, v_int);
    let _ = hugegraph_model::EdgeId::new("e1").to_string();
    let job: hugegraph_model::GremlinJobRequest =
        serde_json::from_value(serde_json::json!({"gremlin": "g.V().count()"})).unwrap();
    let _ = serde_json::to_value(job).unwrap();
}
