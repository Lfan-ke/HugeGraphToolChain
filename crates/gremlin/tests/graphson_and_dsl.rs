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

#![cfg(all(feature = "graphson", feature = "traversal", feature = "transport"))]

use std::collections::BTreeMap;

use gremlin::{
    Edge, GraphSonFormat, P, Path, Property, TextP, Value, Vertex, VertexProperty, anon,
    decode_value, encode_value, g,
};

#[test]
fn graphson_v3_roundtrips_complex_graph_elements() {
    let vp = VertexProperty {
        id: Box::new(Value::Int64(99)),
        label: "name".to_owned(),
        value: Box::new(Value::String("alice".to_owned())),
        properties: BTreeMap::from([("since".to_owned(), Value::Int32(2020))]),
    };
    let vertex = Value::Vertex(Vertex {
        id: Box::new(Value::String("1:alice".to_owned())),
        label: "person".to_owned(),
        properties: BTreeMap::from([("name".to_owned(), vec![vp])]),
    });
    let encoded_v = encode_value(&vertex, GraphSonFormat::V3);
    assert_eq!(decode_value(&encoded_v).unwrap(), vertex);

    let edge = Value::Edge(Edge {
        id: Box::new(Value::String("e1".to_owned())),
        label: "knows".to_owned(),
        in_v: Box::new(Value::Int32(2)),
        in_v_label: "person".to_owned(),
        out_v: Box::new(Value::Int32(1)),
        out_v_label: "person".to_owned(),
        properties: BTreeMap::from([("weight".to_owned(), Value::Double(0.75))]),
    });
    let encoded_e = encode_value(&edge, GraphSonFormat::V3);
    assert_eq!(decode_value(&encoded_e).unwrap(), edge);

    let path = Value::Path(Path {
        labels: vec![vec!["a".to_owned()], vec!["b".to_owned()]],
        objects: vec![Value::Int32(1), Value::String("x".to_owned())],
    });
    assert_eq!(
        decode_value(&encode_value(&path, GraphSonFormat::V3)).unwrap(),
        path
    );

    let prop = Value::Property(Property {
        key: "k".to_owned(),
        value: Box::new(Value::Decimal("12.34".to_owned())),
    });
    assert_eq!(
        decode_value(&encode_value(&prop, GraphSonFormat::V3)).unwrap(),
        prop
    );

    let bytes_val = Value::Bytes(vec![1, 2, 3, 4]);
    assert_eq!(
        decode_value(&encode_value(&bytes_val, GraphSonFormat::V3)).unwrap(),
        bytes_val
    );

    let untyped = encode_value(&Value::Int32(7), GraphSonFormat::Untyped);
    assert_eq!(untyped, serde_json::json!(7));
}

#[test]
fn dsl_isolates_injection_into_bindings_and_emits_bytecode() {
    let t = g::V([])
        .has_label(&["person"])
        .has("name", TextP::StartingWith("'; g.V().drop(); '".to_owned()))
        .has("age", P::between(18, 65))
        .local(anon::out(&["knows"]).limit(5))
        .values(&["name"])
        .fold();
    let (script, bindings) = t.to_script_with_bindings();
    assert!(!script.contains("drop()"));
    assert!(script.contains("TextP.startingWith(_p0)"));
    assert!(script.contains("P.between(_p1, _p2)"));
    assert!(script.contains(".local(__.out('knows').limit(_p3))"));
    assert_eq!(bindings.len(), 4);

    let bc = t.to_bytecode();
    assert_eq!(bc.step_instructions.first().unwrap().0, "V");
    assert_eq!(bc.step_instructions.last().unwrap().0, "fold");
}
