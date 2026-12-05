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

#[cfg(feature = "macros")]
#[test]
fn derive_graph_vertex_and_edge_generate_dtos() {
    use hugegraph::{GraphEdge, GraphVertex};

    #[derive(GraphVertex)]
    #[hugegraph = "person"]
    struct Person {
        id: String,
        name: String,
        age: i32,
    }

    #[derive(GraphEdge)]
    #[hugegraph = "knows"]
    struct Knows {
        out_v: String,
        in_v: String,
        weight: f64,
    }

    let alice = Person {
        id: "p1".to_owned(),
        name: "Alice".to_owned(),
        age: 30,
    };
    let nv = alice.into_new_vertex();
    assert_eq!(nv.label, "person");
    assert_eq!(nv.id, Some(hugegraph::model::VertexId::from("p1")));
    assert_eq!(nv.properties["name"], serde_json::json!("Alice"));
    assert_eq!(nv.properties["age"], serde_json::json!(30));

    let edge = Knows {
        out_v: "p1".to_owned(),
        in_v: "p2".to_owned(),
        weight: 0.9,
    };
    let ne = edge.into_new_edge("person", "person");
    assert_eq!(ne.label, "knows");
    assert_eq!(ne.properties["weight"], serde_json::json!(0.9));
}

#[cfg(feature = "blocking")]
#[test]
fn blocking_client_fetches_version_over_wiremock() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let uri = rt.block_on(async {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path("/versions"))
            .respond_with(
                wiremock::ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "versions": { "version": "1.8.0", "core": "1.8.0", "api": "0.73" }
                })),
            )
            .mount(&server)
            .await;
        std::mem::ManuallyDrop::new(server).uri()
    });
    drop(rt);

    let async_client = hugegraph::client::Client::builder(uri).build().unwrap();
    let blocking = hugegraph::blocking::BlockingClient::new(async_client).unwrap();
    let v = blocking.version().unwrap();
    assert_eq!(v.versions["version"], "1.8.0");
}
