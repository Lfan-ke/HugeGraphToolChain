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

use difft::{
    DiffKind, Fixture, ParityRow, ParityStatus, WireExpectation, WireRequest, assert_request_wire,
    diff_json, render_parity_matrix,
};
use http::Method;
use serde_json::json;

#[test]
fn fixture_and_structural_diff_detect_all_mismatch_kinds() {
    let fixture = Fixture::from_json_str(
        r#"{
            "name": "schema-check",
            "ignored_paths": ["$.requestId"],
            "expected": {
                "requestId": "a",
                "missing": 1,
                "typed": "hello",
                "arr": [1, 2]
            }
        }"#,
        "fallback",
    )
    .unwrap();

    let actual = json!({
        "requestId": "b",
        "typed": 42,
        "arr": [1],
        "extra": true
    });
    let diffs = fixture.diff_actual(&actual);
    let kinds: Vec<DiffKind> = diffs.into_iter().map(|d| d.kind).collect();
    assert!(kinds.contains(&DiffKind::MissingKey));
    assert!(kinds.contains(&DiffKind::ExtraKey));
    assert!(kinds.contains(&DiffKind::TypeMismatch));
    assert!(kinds.contains(&DiffKind::LengthMismatch));
    assert!(diff_json(&json!({"a": 1}), &json!({"a": 1}), &[]).is_empty());
}

#[test]
fn wire_assertion_rejects_mismatched_method_and_escapes_matrix_cells() {
    let req = WireRequest {
        method: Method::GET,
        path_and_query: "/versions".to_owned(),
        headers: BTreeMap::new(),
        body: Vec::new(),
    };
    let err = assert_request_wire(
        &req,
        &WireExpectation {
            method: Some(Method::POST),
            ..WireExpectation::default()
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("method mismatch"));

    let md = render_parity_matrix(&[ParityRow {
        capability: "a|b".to_owned(),
        upstream_ref: "Ref".to_owned(),
        rust_target: "Target".to_owned(),
        status: ParityStatus::Pass,
        notes: "line1\nline2".to_owned(),
    }]);
    assert!(md.contains("a\\|b"));
    assert!(md.contains("line1 line2"));
}
