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

use std::collections::BTreeMap;

use hugegraph_client::{Client, PropertyAction};
use hugegraph_common::ErrorKind;
use hugegraph_model::{GraphMode, VertexId};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn stub_maps_rest_error_and_gremlin_exception() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/1",
        ))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "exception": "class org.apache.hugegraph.exception.NotFoundException",
            "message": "Vertex '1' does not exist"
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/gremlin"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({
            "exception": "groovy.lang.MissingMethodException",
            "message": "No signature of method: noSuchStep()"
        })))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri())
        .graphspace("DEFAULT")
        .build()
        .unwrap();
    let missing = client
        .graph()
        .get_vertex(&VertexId::Int64(1))
        .await
        .unwrap();
    assert!(missing.is_none());

    let err = client
        .gremlin()
        .execute_raw("g.V().noSuchStep()", BTreeMap::new())
        .await
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Server);
}

#[tokio::test]
async fn stub_exercises_property_update_and_kout_get() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/%22v1%22",
        ))
        .and(query_param("action", "append"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "v1",
            "label": "person",
            "properties": { "age": 30 }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/kout",
        ))
        .and(query_param("source", "\"v1\""))
        .and(query_param("direction", "BOTH"))
        .and(query_param("max_depth", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "vertices": ["v2", "v3"]
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/mode"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mode": "NONE"
        })))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri())
        .graphspace("DEFAULT")
        .build()
        .unwrap();
    let updated = client
        .graph()
        .update_vertex_properties(
            &VertexId::from("v1"),
            "person",
            BTreeMap::from([("age".to_owned(), json!(30))]),
            PropertyAction::Append,
        )
        .await
        .unwrap();
    assert_eq!(updated.properties.get("age"), Some(&json!(30)));

    let kout = client
        .traverser()
        .kout_get(&VertexId::from("v1"), "BOTH", "knows", 1, true)
        .await
        .unwrap();
    assert_eq!(kout["vertices"].as_array().unwrap().len(), 2);

    assert_eq!(client.graphs().mode().await.unwrap(), GraphMode::None);
}
