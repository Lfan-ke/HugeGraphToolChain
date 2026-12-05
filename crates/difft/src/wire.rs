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

use http::Method;
use serde_json::Value;

use crate::DifftError;
use crate::diff::diff_json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireRequest {
    pub method: Method,
    pub path_and_query: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct WireExpectation {
    pub method: Option<Method>,
    pub path_and_query: Option<String>,
    pub required_headers: BTreeMap<String, String>,
    pub exact_body: Option<Vec<u8>>,
    pub json_body: Option<Value>,
    pub ignored_json_paths: Vec<String>,
}

pub fn assert_request_wire(
    actual: &WireRequest,
    expected: &WireExpectation,
) -> Result<(), DifftError> {
    if let Some(method) = &expected.method
        && actual.method != *method
    {
        return Err(DifftError::WireMismatch(format!(
            "method mismatch: expected {method}, got {}",
            actual.method
        )));
    }
    if let Some(path) = &expected.path_and_query
        && actual.path_and_query != *path
    {
        return Err(DifftError::WireMismatch(format!(
            "path_and_query mismatch: expected '{path}', got '{}'",
            actual.path_and_query
        )));
    }
    for (k, v) in &expected.required_headers {
        let lower = k.to_ascii_lowercase();
        let found = actual
            .headers
            .iter()
            .find(|(ak, _)| ak.to_ascii_lowercase() == lower)
            .map(|(_, av)| av.as_str());
        if found != Some(v.as_str()) {
            return Err(DifftError::WireMismatch(format!(
                "header '{k}' mismatch: expected '{v}', got {found:?}"
            )));
        }
    }
    if let Some(exact) = &expected.exact_body
        && actual.body != *exact
    {
        return Err(DifftError::WireMismatch(format!(
            "raw body mismatch: expected {} bytes, got {} bytes",
            exact.len(),
            actual.body.len()
        )));
    }
    if let Some(expected_json) = &expected.json_body {
        let actual_json: Value = serde_json::from_slice(&actual.body)
            .map_err(|e| DifftError::WireMismatch(format!("actual body is not valid JSON: {e}")))?;
        let diffs = diff_json(expected_json, &actual_json, &expected.ignored_json_paths);
        if !diffs.is_empty() {
            return Err(DifftError::WireMismatch(format!(
                "JSON body mismatch: {diffs:?}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn wire_assertion_checks_method_path_headers_and_json_body() {
        let req = WireRequest {
            method: Method::POST,
            path_and_query: "/graphs/hugegraph/gremlin".to_owned(),
            headers: BTreeMap::from([("Content-Type".to_owned(), "application/json".to_owned())]),
            body: br#"{"gremlin":"g.V().count()","bindings":{}}"#.to_vec(),
        };
        let exp = WireExpectation {
            method: Some(Method::POST),
            path_and_query: Some("/graphs/hugegraph/gremlin".to_owned()),
            required_headers: BTreeMap::from([(
                "content-type".to_owned(),
                "application/json".to_owned(),
            )]),
            json_body: Some(json!({"gremlin": "g.V().count()", "bindings": {}})),
            ..WireExpectation::default()
        };
        assert!(assert_request_wire(&req, &exp).is_ok());
    }
}
