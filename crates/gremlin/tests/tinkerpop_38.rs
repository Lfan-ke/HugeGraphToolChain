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
    DT, GraphSonError, GraphSonLimits, GremlinError, P, Pick, Value, anon, decode_value,
    decode_value_with_limits, g,
};
use serde_json::{Value as JsonValue, json};

#[test]
fn tinkerpop_38_steps_generate_parameterized_scripts() {
    let t = g::V([])
        .has_label(&["person"])
        .none(P::lt(0))
        .values(&["name"])
        .split(",")
        .as_string();
    let (script, bindings) = t.to_script_with_bindings();
    assert_eq!(
        script,
        "g.V().hasLabel('person').none(P.lt(_p0)).values('name').split(_p1).asString()"
    );
    assert_eq!(bindings.get("_p0"), Some(&Value::Int32(0)));
    assert_eq!(bindings.get("_p1"), Some(&Value::String(",".to_owned())));

    let dt = g::datetime("2026-12-08T00:00:00Z")
        .date_add(DT::Day, 7)
        .date_diff(anon::datetime("2026-12-01T00:00:00Z"));
    let (dt_script, dt_bindings) = dt.to_script_with_bindings();
    assert_eq!(
        dt_script,
        "g.datetime(_p0).dateAdd(DT.day, _p1).dateDiff(__.datetime(_p2))"
    );
    assert_eq!(dt_bindings.get("_p1"), Some(&Value::Int64(7)));

    let branched = g::V([])
        .choose(anon::values(&["role"]))
        .option_value("admin", anon::out(&["manages"]))
        .option(Pick::None, anon::values(&["name"]))
        .option(Pick::Unproductive, anon::values(&["id"]));
    let (br_script, _) = branched.to_script_with_bindings();
    assert!(br_script.contains("option(Pick.none, __.values('name'))"));
    assert!(br_script.contains("option(Pick.unproductive, __.values('id'))"));
}

#[test]
fn merge_v_and_merge_e_validate_direction_and_conflicts() {
    let match_v = BTreeMap::from([("name".to_owned(), Value::String("alice".to_owned()))]);
    let ok_v = g::mergeV(match_v.clone())
        .on_create(BTreeMap::from([("age".to_owned(), Value::Int32(30))]))
        .on_match(BTreeMap::from([("age".to_owned(), Value::Int32(31))]))
        .build()
        .unwrap();
    let (v_script, v_bindings) = ok_v.to_script_with_bindings();
    assert_eq!(
        v_script,
        "g.mergeV(['name': _p0]).option(Merge.onCreate, ['age': _p1]).option(Merge.onMatch, ['age': _p2])"
    );
    assert_eq!(v_bindings.len(), 3);

    let conflict_v = g::mergeV(match_v.clone())
        .on_create(BTreeMap::from([(
            "name".to_owned(),
            Value::String("bob".to_owned()),
        )]))
        .build()
        .unwrap_err();
    assert!(matches!(conflict_v, GremlinError::InvalidTraversal(_)));

    let match_e = BTreeMap::from([("label".to_owned(), Value::String("knows".to_owned()))]);
    let missing_dir = g::mergeE(match_e.clone())
        .from_v("1:alice")
        .build()
        .unwrap_err();
    assert!(matches!(missing_dir, GremlinError::InvalidTraversal(_)));

    let ok_e = g::mergeE(match_e)
        .from_v("1:alice")
        .to_v("1:bob")
        .on_create(BTreeMap::from([("weight".to_owned(), Value::Double(1.0))]))
        .build()
        .unwrap();
    let (e_script, _) = ok_e.to_script_with_bindings();
    assert!(e_script.contains("(Direction.OUT): _p0, (Direction.IN): _p1"));
}

#[test]
fn graphson_decode_enforces_depth_string_and_number_limits() {
    let limits = GraphSonLimits {
        max_number_len: 4,
        max_string_len: 5,
        max_depth: 2,
    };

    let err_num = decode_value_with_limits(&json!(12345), limits).unwrap_err();
    assert!(matches!(
        err_num,
        GraphSonError::LimitExceeded {
            kind: "number length",
            ..
        }
    ));

    let err_str = decode_value_with_limits(&json!("toolong"), limits).unwrap_err();
    assert!(matches!(
        err_str,
        GraphSonError::LimitExceeded {
            kind: "string length",
            ..
        }
    ));

    let deep = JsonValue::Array(vec![JsonValue::Array(vec![JsonValue::Array(vec![
        JsonValue::Null,
    ])])]);
    let err_depth = decode_value_with_limits(&deep, limits).unwrap_err();
    assert!(matches!(
        err_depth,
        GraphSonError::LimitExceeded { kind: "depth", .. }
    ));

    assert_eq!(
        decode_value_with_limits(&json!(42), limits).unwrap(),
        Value::Int32(42)
    );
}

#[test]
fn tinkerpop_38_by_validation_and_single_element_collection_semantics() {
    let valid = g::V([]).values(&["name"]).by("age").unwrap();
    let (s, _) = valid.to_script_with_bindings();
    assert_eq!(s, "g.V().values('name').by('age')");

    let by_sub = g::V([])
        .values(&["name"])
        .by_traversal(anon::values(&["age"]));
    let (sub_s, _) = by_sub.to_script_with_bindings();
    assert_eq!(sub_s, "g.V().values('name').by(__.values('age'))");

    assert!(matches!(
        g::V([]).values(&["name"]).by("").unwrap_err(),
        GremlinError::InvalidTraversal(_)
    ));
    assert!(matches!(
        g::V([]).values(&["name"]).by("   ").unwrap_err(),
        GremlinError::InvalidTraversal(_)
    ));

    let single_list = decode_value(&json!({
        "@type": "g:List",
        "@value": ["only-one"]
    }))
    .unwrap();
    assert_eq!(
        single_list,
        Value::List(vec![Value::String("only-one".to_owned())])
    );

    let single_set = decode_value(&json!({
        "@type": "g:Set",
        "@value": [42]
    }))
    .unwrap();
    assert_eq!(single_set, Value::Set(vec![Value::Int32(42)]));
}
