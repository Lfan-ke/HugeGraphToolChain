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
use std::path::PathBuf;

use difft::{WireExpectation, WireRequest, assert_request_wire};
use hugegraph_client::Client;
use hugegraph_model::schema::IndexBaseType;
use hugegraph_model::traverser::KoutRequest;
use hugegraph_model::{
    CypherRequest, DataType, EdgeLabel, GraphSpaceCreateRequest, IdStrategySpec, IndexLabel,
    IndexType, LoginRequest, NewEdge, NewVertex, PropertyKey, VertexId, VertexLabel,
};
use hugegraph_transport::RouteProfile;
use serde::Deserialize;
use serde_json::Value;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Debug, Deserialize)]
struct ContractSpec {
    request: ContractReq,
    response: ContractResp,
}

#[derive(Debug, Deserialize)]
struct ContractReq {
    method: String,
    path: String,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    body: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct ContractResp {
    status: u16,
    body: Value,
}

fn load_contract(rel: &str) -> ContractSpec {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let raw = std::fs::read_to_string(root.join("tests/contracts").join(rel)).unwrap();
    serde_json::from_str(&raw).unwrap()
}

async fn mount_contract(server: &MockServer, contract: ContractSpec) {
    let expected_method: http::Method = contract.request.method.parse().unwrap();
    let expected_path = contract.request.path.clone();
    let expected_headers = contract.request.headers.clone();
    let expected_body = contract.request.body.clone();
    let resp_status = contract.response.status;
    let resp_body = contract.response.body.clone();

    Mock::given(method(expected_method.as_str()))
        .and(path(expected_path.as_str()))
        .respond_with(move |req: &wiremock::Request| {
            let wire = WireRequest {
                method: req.method.as_str().parse().unwrap(),
                path_and_query: req.url.path().to_owned(),
                headers: req
                    .headers
                    .iter()
                    .filter_map(|(k, v)| {
                        v.to_str()
                            .ok()
                            .map(|s| (k.as_str().to_owned(), s.to_owned()))
                    })
                    .collect(),
                body: req.body.clone(),
            };
            assert_request_wire(
                &wire,
                &WireExpectation {
                    method: Some(expected_method.clone()),
                    path_and_query: Some(expected_path.clone()),
                    required_headers: expected_headers.clone(),
                    json_body: expected_body.clone(),
                    ..WireExpectation::default()
                },
            )
            .unwrap();
            ResponseTemplate::new(resp_status).set_body_json(resp_body.clone())
        })
        .mount(server)
        .await;
}

#[tokio::test]
async fn replays_v15_v17_v18_wire_contracts() {
    let server = MockServer::start().await;
    mount_contract(&server, load_contract("v1.5/versions.json")).await;
    mount_contract(&server, load_contract("v1.5/schema_property_key.json")).await;
    mount_contract(&server, load_contract("v1.5/schema_vertex_label.json")).await;
    mount_contract(&server, load_contract("v1.5/schema_edge_label.json")).await;
    mount_contract(&server, load_contract("v1.5/schema_index_label.json")).await;
    mount_contract(&server, load_contract("v1.5/vertices_batch.json")).await;
    mount_contract(&server, load_contract("v1.5/edges_batch.json")).await;
    mount_contract(&server, load_contract("v1.5/gremlin.json")).await;
    mount_contract(&server, load_contract("v1.7/cypher.json")).await;
    mount_contract(&server, load_contract("v1.7/graphspaces.json")).await;
    mount_contract(&server, load_contract("v1.7/traverser_kout.json")).await;
    mount_contract(&server, load_contract("v1.7/tasks_list.json")).await;
    mount_contract(&server, load_contract("v1.8/schema_decimal.json")).await;
    mount_contract(&server, load_contract("v1.8/auth_login.json")).await;
    mount_contract(&server, load_contract("v1.8/variables_set.json")).await;

    let legacy = Client::builder(server.uri())
        .profile(RouteProfile::Legacy)
        .build()
        .unwrap();
    legacy.version().await.unwrap();
    legacy
        .schema()
        .create_property_key(&PropertyKey {
            name: "age".to_owned(),
            data_type: DataType::Int,
            cardinality: Default::default(),
            aggregate_type: Default::default(),
            write_type: Default::default(),
            user_data: BTreeMap::new(),
        })
        .await
        .unwrap();
    legacy
        .schema()
        .create_vertex_label(&VertexLabel {
            name: "person".to_owned(),
            id_strategy: IdStrategySpec::PrimaryKey {
                primary_keys: vec!["name".to_owned()],
            },
            properties: vec!["name".to_owned(), "age".to_owned()],
            nullable_keys: vec!["age".to_owned()],
            ttl: 0,
            ttl_start_time: None,
            enable_label_index: true,
            user_data: BTreeMap::new(),
        })
        .await
        .unwrap();
    legacy
        .schema()
        .create_edge_label(&EdgeLabel {
            name: "knows".to_owned(),
            source_label: "person".to_owned(),
            target_label: "person".to_owned(),
            frequency: Default::default(),
            properties: vec!["date".to_owned()],
            sort_keys: Vec::new(),
            nullable_keys: Vec::new(),
            ttl: 0,
            ttl_start_time: None,
            enable_label_index: true,
            user_data: BTreeMap::new(),
        })
        .await
        .unwrap();
    legacy
        .schema()
        .create_index_label(&IndexLabel {
            name: "personByAge".to_owned(),
            base_type: IndexBaseType::VertexLabel,
            base_value: "person".to_owned(),
            index_type: IndexType::Range,
            fields: vec!["age".to_owned()],
            user_data: BTreeMap::new(),
        })
        .await
        .unwrap();
    legacy
        .graph()
        .create_vertices(&[NewVertex {
            id: None,
            label: "person".to_owned(),
            properties: BTreeMap::from([
                ("name".to_owned(), serde_json::json!("marko")),
                ("age".to_owned(), serde_json::json!(29)),
            ]),
        }])
        .await
        .unwrap();
    legacy
        .graph()
        .create_edges(&[NewEdge {
            label: "knows".to_owned(),
            out_v: VertexId::String("1:marko".to_owned()),
            in_v: VertexId::String("1:vadas".to_owned()),
            out_v_label: "person".to_owned(),
            in_v_label: "person".to_owned(),
            properties: BTreeMap::from([("date".to_owned(), serde_json::json!("2020-01-01"))]),
        }])
        .await
        .unwrap();
    legacy
        .gremlin()
        .execute_raw("g.V().count()", BTreeMap::new())
        .await
        .unwrap();

    let gs = Client::builder(server.uri())
        .profile(RouteProfile::GraphSpace)
        .graphspace("DEFAULT")
        .build()
        .unwrap();
    gs.traverser()
        .kout(&KoutRequest {
            source: VertexId::String("1:marko".to_owned()),
            direction: Default::default(),
            label: None,
            max_depth: 1,
            nearest: true,
            count_only: false,
            max_degree: None,
            capacity: None,
            limit: None,
        })
        .await
        .unwrap();
    gs.tasks().list(None).await.unwrap();
    gs.cypher()
        .execute(&CypherRequest {
            query: "MATCH (n) RETURN n LIMIT 1".to_owned(),
        })
        .await
        .unwrap();
    gs.spaces()
        .create(&GraphSpaceCreateRequest {
            name: "demo".to_owned(),
            nickname: None,
            description: None,
            cpu_limit: None,
            memory_limit: None,
            storage_limit: None,
        })
        .await
        .unwrap();

    let modern = Client::builder(server.uri())
        .profile(RouteProfile::Modern)
        .graphspace("DEFAULT")
        .build()
        .unwrap();
    modern
        .schema()
        .create_property_key(&PropertyKey {
            name: "amount".to_owned(),
            data_type: DataType::Decimal,
            cardinality: Default::default(),
            aggregate_type: Default::default(),
            write_type: Default::default(),
            user_data: BTreeMap::new(),
        })
        .await
        .unwrap();
    modern
        .auth()
        .login(&LoginRequest {
            user_name: "admin".to_owned(),
            user_password: "secret".to_owned(),
        })
        .await
        .unwrap();
    modern
        .variables()
        .set("env", &serde_json::json!("prod"))
        .await
        .unwrap();
}
