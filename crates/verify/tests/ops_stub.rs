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
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use hugegraph_ffi::{dispatch, dispatch_bytes};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn dispatch_bytes_rejects_bad_json_and_unknown_ops() {
    let bad = dispatch_bytes(b"{not json").await;
    let parsed: serde_json::Value = serde_json::from_str(&bad).unwrap();
    assert_eq!(parsed["ok"], false);

    let unknown = dispatch(json!({ "op": "nope" })).await;
    assert_eq!(unknown["ok"], false);
}

#[tokio::test]
async fn dispatch_proxies_raw_request_and_version_via_wiremock() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": { "version": "1.7.0", "core": "1.7.0", "gremlin": "3.5.1", "api": "0.71" }
        })))
        .mount(&server)
        .await;

    let raw_ans = dispatch(json!({
        "op": "request",
        "method": "GET",
        "url": server.uri(),
        "path": "/versions"
    }))
    .await;
    assert_eq!(raw_ans["ok"], true);
    assert_eq!(raw_ans["data"]["versions"]["core"], "1.7.0");

    let ver_ans = dispatch(json!({
        "op": "version",
        "url": server.uri()
    }))
    .await;
    assert_eq!(ver_ans["ok"], true);
    assert_eq!(ver_ans["data"]["versions"]["api"], "0.71");
}
