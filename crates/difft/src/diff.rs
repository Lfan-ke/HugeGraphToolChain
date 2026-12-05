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

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiffKind {
    MissingKey,
    ExtraKey,
    TypeMismatch,
    ValueMismatch,
    LengthMismatch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffEntry {
    pub path: String,
    pub kind: DiffKind,
    pub expected: Option<Value>,
    pub actual: Option<Value>,
}

pub fn normalize_json_paths(value: &mut Value, ignored_paths: &[String]) {
    let ignored: BTreeSet<&str> = ignored_paths.iter().map(String::as_str).collect();
    normalize_rec(value, "$", &ignored);
}

fn normalize_rec(value: &mut Value, path: &str, ignored: &BTreeSet<&str>) {
    if ignored.contains(path) {
        *value = Value::String("<ignored>".to_owned());
        return;
    }
    match value {
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                let child = format!("{path}.{k}");
                normalize_rec(v, &child, ignored);
            }
        }
        Value::Array(items) => {
            for (idx, item) in items.iter_mut().enumerate() {
                let child = format!("{path}[{idx}]");
                normalize_rec(item, &child, ignored);
            }
        }
        _ => {}
    }
}

pub fn diff_json(expected: &Value, actual: &Value, ignored_paths: &[String]) -> Vec<DiffEntry> {
    let mut lhs = expected.clone();
    let mut rhs = actual.clone();
    normalize_json_paths(&mut lhs, ignored_paths);
    normalize_json_paths(&mut rhs, ignored_paths);
    let mut out = Vec::new();
    diff_rec(&lhs, &rhs, "$", &mut out);
    out
}

fn diff_rec(expected: &Value, actual: &Value, path: &str, out: &mut Vec<DiffEntry>) {
    match (expected, actual) {
        (Value::Object(e_map), Value::Object(a_map)) => {
            for (k, ev) in e_map {
                let child = format!("{path}.{k}");
                match a_map.get(k) {
                    Some(av) => diff_rec(ev, av, &child, out),
                    None => out.push(DiffEntry {
                        path: child,
                        kind: DiffKind::MissingKey,
                        expected: Some(ev.clone()),
                        actual: None,
                    }),
                }
            }
            for (k, av) in a_map {
                if !e_map.contains_key(k) {
                    out.push(DiffEntry {
                        path: format!("{path}.{k}"),
                        kind: DiffKind::ExtraKey,
                        expected: None,
                        actual: Some(av.clone()),
                    });
                }
            }
        }
        (Value::Array(e_arr), Value::Array(a_arr)) => {
            if e_arr.len() != a_arr.len() {
                out.push(DiffEntry {
                    path: path.to_owned(),
                    kind: DiffKind::LengthMismatch,
                    expected: Some(Value::from(e_arr.len())),
                    actual: Some(Value::from(a_arr.len())),
                });
            }
            for (idx, (ev, av)) in e_arr.iter().zip(a_arr.iter()).enumerate() {
                diff_rec(ev, av, &format!("{path}[{idx}]"), out);
            }
        }
        (e, a) if e == a => {}
        (e, a) if discriminant_eq(e, a) => {
            out.push(DiffEntry {
                path: path.to_owned(),
                kind: DiffKind::ValueMismatch,
                expected: Some(e.clone()),
                actual: Some(a.clone()),
            });
        }
        (e, a) => {
            out.push(DiffEntry {
                path: path.to_owned(),
                kind: DiffKind::TypeMismatch,
                expected: Some(e.clone()),
                actual: Some(a.clone()),
            });
        }
    }
}

fn discriminant_eq(a: &Value, b: &Value) -> bool {
    matches!(
        (a, b),
        (Value::Null, Value::Null)
            | (Value::Bool(_), Value::Bool(_))
            | (Value::Number(_), Value::Number(_))
            | (Value::String(_), Value::String(_))
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn diff_ignores_configured_paths_and_reports_mismatch() {
        let expected = json!({
            "id": "uuid-1",
            "name": "person",
            "items": [1, 2]
        });
        let actual = json!({
            "id": "uuid-2",
            "name": "person",
            "items": [1, 3],
            "extra": true
        });
        let diffs = diff_json(&expected, &actual, &["$.id".to_owned()]);
        assert_eq!(diffs.len(), 2);
        assert_eq!(diffs[0].path, "$.items[1]");
        assert_eq!(diffs[0].kind, DiffKind::ValueMismatch);
        assert_eq!(diffs[1].path, "$.extra");
        assert_eq!(diffs[1].kind, DiffKind::ExtraKey);
    }
}
