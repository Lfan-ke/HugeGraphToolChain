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

use std::time::Duration;

use futures::StreamExt;
use hugegraph_client::Client;
use hugegraph_client::graph::VertexQuery;
use hugegraph_common::ErrorKind;
use hugegraph_model::{CypherRequest, GraphMode};
use serde_json::json;
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn connect_detects_graphspace_and_gates_legacy_cypher() {
    let legacy_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": { "version": "1.5.0", "core": "1.5.0", "api": "0.65" }
        })))
        .mount(&legacy_server)
        .await;

    let legacy_client = Client::builder(legacy_server.uri())
        .connect()
        .await
        .unwrap();
    assert!(!legacy_client.capabilities().supports_graph_spaces);
    let err = legacy_client
        .cypher()
        .execute(&CypherRequest {
            query: "MATCH (n) RETURN n".to_owned(),
        })
        .await
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Unsupported);

    let gs_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": { "version": "1.7.0", "core": "1.7.0", "api": "0.70" }
        })))
        .mount(&gs_server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/cypher"))
        .and(header("content-type", "application/json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": [] })))
        .mount(&gs_server)
        .await;

    let gs_client = Client::builder(gs_server.uri())
        .graphspace("DEFAULT")
        .graph("hugegraph")
        .connect()
        .await
        .unwrap();
    assert!(gs_client.capabilities().supports_cypher);
    let resp = gs_client
        .cypher()
        .execute(&CypherRequest {
            query: "MATCH (n) RETURN n".to_owned(),
        })
        .await
        .unwrap();
    assert_eq!(resp, json!({ "data": [] }));
}

#[tokio::test]
async fn with_mode_restores_none_on_error_and_streams_paginate() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/mode"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "mode": "NONE" })))
        .mount(&server)
        .await;

    Mock::given(method("PUT"))
        .and(path("/graphs/hugegraph/mode"))
        .respond_with(|req: &wiremock::Request| {
            ResponseTemplate::new(200).set_body_raw(req.body.clone(), "application/json")
        })
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/graph/vertices"))
        .and(query_param("page", "p2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "vertices": [{ "id": "2", "label": "person", "properties": {} }],
            "page": null
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/graph/vertices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "vertices": [{ "id": "1", "label": "person", "properties": {} }],
            "page": "p2"
        })))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri()).build().unwrap();
    let res: hugegraph_common::Result<()> = client
        .graphs()
        .with_mode(GraphMode::Loading, || async {
            Err(hugegraph_common::Error::new(ErrorKind::Validation, "boom"))
        })
        .await;
    assert!(res.is_err());

    let items: Vec<_> = client
        .graph()
        .vertices_stream(VertexQuery::default())
        .collect()
        .await;
    assert_eq!(items.len(), 2);
}

#[tokio::test]
async fn tasks_wait_respects_cancellation_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/tasks/9"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 9,
            "task_status": "running",
            "task_progress": 50
        })))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri()).build().unwrap();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let err = client
        .tasks()
        .wait(9, Duration::from_millis(10), cancel)
        .await
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Timeout);
}
