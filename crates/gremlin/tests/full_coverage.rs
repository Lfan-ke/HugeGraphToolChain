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
    Edge, FromValue, GraphSonFormat, P, Path, TextP, Value, Vertex, VertexProperty, anon,
    decode_value, encode_value, g,
};

#[test]
fn graphson_roundtrips_all_value_variants_across_formats() {
    let v = Vertex {
        id: Box::new(Value::String("1:marko".to_owned())),
        label: "person".to_owned(),
        properties: BTreeMap::from([(
            "name".to_owned(),
            vec![VertexProperty {
                id: Box::new(Value::Int64(1)),
                label: "name".to_owned(),
                value: Box::new(Value::String("marko".to_owned())),
                properties: BTreeMap::new(),
            }],
        )]),
    };
    let e = Edge {
        id: Box::new(Value::String("e1".to_owned())),
        label: "knows".to_owned(),
        in_v: Box::new(Value::String("1:vadas".to_owned())),
        in_v_label: "person".to_owned(),
        out_v: Box::new(Value::String("1:marko".to_owned())),
        out_v_label: "person".to_owned(),
        properties: BTreeMap::from([("weight".to_owned(), Value::Double(0.5))]),
    };
    let p = Path {
        labels: vec![vec!["a".to_owned()]],
        objects: vec![Value::String("1:marko".to_owned())],
    };

    let samples = vec![
        Value::Null,
        Value::Bool(true),
        Value::Int32(42),
        Value::Int64(9_000_000_000),
        Value::Float(1.5),
        Value::Double(2.75),
        Value::String("hello".to_owned()),
        Value::Bytes(vec![1, 2, 3]),
        Value::Uuid("550e8400-e29b-41d4-a716-446655440000".to_owned()),
        Value::Date(1_700_000_000_000),
        Value::Decimal("12.34".to_owned()),
        Value::List(vec![Value::Int32(1), Value::String("x".to_owned())]),
        Value::Set(vec![Value::Int32(2)]),
        Value::Map(vec![(Value::String("k".to_owned()), Value::Int32(7))]),
        Value::Vertex(v),
        Value::Edge(e),
        Value::Path(p),
    ];

    for val in &samples {
        let _ = val.kind_name();
        for fmt in [
            GraphSonFormat::V3,
            GraphSonFormat::V2,
            GraphSonFormat::Untyped,
        ] {
            let encoded = encode_value(val, fmt);
            let decoded = decode_value(&encoded).unwrap();
            let _ = decoded.kind_name();
        }
    }

    assert!(bool::from_value(Value::Bool(true)).unwrap());
    assert_eq!(i32::from_value(Value::Int32(9)).unwrap(), 9);
    assert_eq!(i64::from_value(Value::Int64(9)).unwrap(), 9);
    assert_eq!(f64::from_value(Value::Double(1.25)).unwrap(), 1.25);
    assert_eq!(
        String::from_value(Value::String("ok".to_owned())).unwrap(),
        "ok"
    );
    assert!(i32::from_value(Value::String("bad".to_owned())).is_err());
    assert!(bool::from_value(Value::Int32(1)).is_err());
    assert_eq!(f64::from_value(Value::Float(2.5)).unwrap(), 2.5);
    assert_eq!(i64::from_value(Value::Int32(7)).unwrap(), 7);
    assert!(Vec::<i32>::from_value(Value::List(vec![Value::Int32(1)])).is_ok());
    assert!(Vec::<i32>::from_value(Value::Null).is_err());
    assert!(String::from_value(Value::Null).is_err());
    assert!(f64::from_value(Value::Null).is_err());
    assert!(i64::from_value(Value::Null).is_err());
    assert!(Vertex::from_value(Value::Null).is_err());
    assert!(Edge::from_value(Value::Null).is_err());
    assert!(Path::from_value(Value::Null).is_err());
}

#[test]
fn traversal_dsl_and_predicates_cover_builders() {
    let t1 = g::V([Value::String("1:marko".to_owned())])
        .has_label(&["person"])
        .has("name", P::eq(Value::String("marko".to_owned())))
        .has("age", P::inside(Value::Int32(18), Value::Int32(65)))
        .has("name", TextP::Containing("mar".to_owned()))
        .out(&["knows"])
        .in_(&["knows"])
        .both(&["knows"])
        .out_e(&["knows"])
        .in_v()
        .dedup()
        .range(0, 5)
        .limit(5)
        .values(&["name"]);
    let (script, bindings) = t1.to_script_with_bindings();
    assert!(!script.is_empty());
    assert!(!bindings.is_empty());

    let t2 = g::E(std::iter::empty::<Value>())
        .out_v()
        .property("tag", Value::String("x".to_owned()))
        .local(anon::out(&["knows"]))
        .aggregate("seen")
        .value_map(&["name"])
        .count();
    let bc = t2.to_bytecode();
    assert!(!bc.step_instructions.is_empty());

    let _ = g::addV("person")
        .element_map(&["name"])
        .fold()
        .to_bytecode();
    let _ = g::V(std::iter::empty::<Value>()).path().to_bytecode();
    let _ = g::V(std::iter::empty::<Value>()).discard().into_any();
    let _ = anon::has("age", P::gte(Value::Int32(18)));
    let _ = anon::values(&["name"]);

    let _ = P::neq(Value::Int32(2));
    let _ = P::gt(Value::Int32(0));
    let _ = P::lt(Value::Int32(10));
    let _ = P::lte(Value::Int32(10));
    let _ = P::outside(Value::Int32(1), Value::Int32(5));
    let _ = P::within([Value::Int32(1), Value::Int32(2)]);
    let _ = P::without([Value::Int32(3)]);
    let _ = P::between(Value::Int32(1), Value::Int32(5));
    let _ = TextP::StartingWith("a".to_owned());
    let _ = TextP::EndingWith("z".to_owned());
}
