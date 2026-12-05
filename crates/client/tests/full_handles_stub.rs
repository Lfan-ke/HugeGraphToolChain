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

use hugegraph_client::Client;
use hugegraph_client::graph::{EdgeQuery, VertexQuery};
use hugegraph_model::{
    AuthAccess, AuthBelong, AuthPermission, AuthProject, AuthTarget, BatchEdgeRequest,
    BatchVertexRequest, CypherRequest, DataType, EdgeId, GraphSpaceCreateRequest,
    GremlinJobRequest, NewEdge, NewVertex, PropertyKey, SchemaSpec, VertexId,
};
use hugegraph_transport::RouteProfile;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn schema_graph_query_spaces_metrics_and_auth_handles_roundtrip() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/schema"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "propertykeys": [], "vertexlabels": [], "edgelabels": [], "indexlabels": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"propertykeys": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys/name",
        ))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"name": "name", "data_type": "TEXT"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys",
        ))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(json!({"property_key": {"name": "name"}})),
        )
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys/name",
        ))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 1})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/vertexlabels",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"vertexlabels": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/vertexlabels/person",
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"name": "person", "id_strategy": "AUTOMATIC"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/vertexlabels/person",
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"name": "person", "id_strategy": "AUTOMATIC"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/vertexlabels/person",
        ))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 2})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/edgelabels",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"edgelabels": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/edgelabels/knows",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "knows", "source_label": "person", "target_label": "person"
        })))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/edgelabels/knows",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "knows", "source_label": "person", "target_label": "person"
        })))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/edgelabels/knows",
        ))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 3})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/indexlabels",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"indexlabels": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/schema/indexlabels/byAge"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "byAge", "base_type": "VERTEX_LABEL", "base_value": "person", "index_type": "RANGE"
        })))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/indexlabels/byAge",
        ))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 4})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices"))
        .respond_with(
            ResponseTemplate::new(201)
                .set_body_json(json!({"id": "1:marko", "label": "person", "properties": {}})),
        )
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/batch",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!(["1:marko"])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/%221:marko%22",
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id": "1:marko", "label": "person", "properties": {}})),
        )
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/%221:marko%22",
        ))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"vertices": [], "page": null})),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/edges"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": "e1", "label": "knows", "inV": "1:v", "outV": "1:m", "inVLabel": "person", "outVLabel": "person", "properties": {}
        })))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/edges/batch",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!(["e1"])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/edges/e1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "e1", "label": "knows", "inV": "1:v", "outV": "1:m", "inVLabel": "person", "outVLabel": "person", "properties": {}
        })))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/edges/e1"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/edges"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"edges": [], "page": null})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/jobs/gremlin"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 99})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/jobs/cypher"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 100})))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphspaces"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"DEFAULT": {}})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"name": "DEFAULT"})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"name": "s1"})))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphspaces/s1"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/metrics"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"gauges": {}})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/auth/verify"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"user": "admin"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/auth/targets"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"targets": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/auth/targets"))
        .respond_with(ResponseTemplate::new(201).set_body_json(
            json!({"target_name": "t1", "target_graph": "g", "target_url": "http://x"}),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/auth/belongs"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"belongs": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/auth/belongs"))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(json!({"user": "u1", "group": "g1"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/auth/accesses"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"accesses": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/auth/accesses"))
        .respond_with(
            ResponseTemplate::new(201)
                .set_body_json(json!({"group": "g1", "target": "t1", "access_permission": "READ"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/auth/projects"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"projects": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/auth/projects"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"project_name": "p1"})))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri())
        .profile(RouteProfile::GraphSpace)
        .graphspace("DEFAULT")
        .build()
        .unwrap();

    let s = client.schema();
    s.list_property_keys().await.unwrap();
    s.get_property_key("name").await.unwrap();
    s.delete_property_key("name").await.unwrap();
    s.list_vertex_labels().await.unwrap();
    s.get_vertex_label("person").await.unwrap();
    s.append_vertex_label("person", &["age".to_owned()])
        .await
        .unwrap();
    s.delete_vertex_label("person").await.unwrap();
    s.list_edge_labels().await.unwrap();
    s.get_edge_label("knows").await.unwrap();
    s.append_edge_label("knows", &["weight".to_owned()])
        .await
        .unwrap();
    s.delete_edge_label("knows").await.unwrap();
    s.list_index_labels().await.unwrap();
    s.get_index_label("byAge").await.unwrap();
    s.delete_index_label("byAge").await.unwrap();
    s.apply(&SchemaSpec {
        property_keys: vec![PropertyKey {
            name: "name".to_owned(),
            data_type: DataType::Text,
            cardinality: Default::default(),
            aggregate_type: Default::default(),
            write_type: Default::default(),
            user_data: BTreeMap::new(),
        }],
        ..SchemaSpec::default()
    })
    .await
    .unwrap();
    s.apply_groovy("schema.propertyKey('name').asText().create()")
        .await
        .unwrap();

    let g = client.graph();
    let vid = VertexId::String("1:marko".to_owned());
    let eid = EdgeId::new("e1");
    g.create_vertex(&NewVertex {
        id: Some(vid.clone()),
        label: "person".to_owned(),
        properties: BTreeMap::new(),
    })
    .await
    .unwrap();
    g.update_vertices(&BatchVertexRequest {
        vertices: Vec::new(),
        update_strategies: BTreeMap::new(),
        create_if_not_exist: true,
    })
    .await
    .unwrap();
    g.get_vertex(&vid).await.unwrap();
    g.delete_vertex(&vid).await.unwrap();
    g.list_vertices(&VertexQuery::default()).await.unwrap();
    g.create_edge(&NewEdge {
        label: "knows".to_owned(),
        out_v: vid.clone(),
        in_v: vid.clone(),
        out_v_label: "person".to_owned(),
        in_v_label: "person".to_owned(),
        properties: BTreeMap::new(),
    })
    .await
    .unwrap();
    g.update_edges(&BatchEdgeRequest {
        edges: Vec::new(),
        update_strategies: BTreeMap::new(),
        check_vertex: false,
        create_if_not_exist: true,
    })
    .await
    .unwrap();
    g.get_edge(&eid).await.unwrap();
    g.delete_edge(&eid).await.unwrap();
    g.list_edges(&EdgeQuery::default()).await.unwrap();

    assert_eq!(
        client
            .gremlin()
            .submit_job(&GremlinJobRequest {
                gremlin: "g.V().count()".to_owned(),
                bindings: BTreeMap::new(),
                aliases: BTreeMap::new(),
                language: "gremlin-groovy".to_owned(),
            })
            .await
            .unwrap(),
        99
    );
    assert_eq!(
        client
            .cypher()
            .submit_job(&CypherRequest {
                query: "MATCH (n) RETURN count(n)".to_owned(),
            })
            .await
            .unwrap(),
        100
    );

    assert_eq!(client.spaces().list().await.unwrap(), vec!["DEFAULT"]);
    assert_eq!(
        client.spaces().get("DEFAULT").await.unwrap().name,
        "DEFAULT"
    );
    client
        .spaces()
        .create(&GraphSpaceCreateRequest {
            name: "s1".to_owned(),
            nickname: Some("s1".to_owned()),
            description: None,
            cpu_limit: None,
            memory_limit: None,
            storage_limit: None,
        })
        .await
        .unwrap();
    client.spaces().delete("s1").await.unwrap();
    client.metrics().json().await.unwrap();

    let auth = client.auth();
    auth.verify().await.unwrap();
    auth.list_targets().await.unwrap();
    auth.create_target(&AuthTarget {
        id: None,
        target_name: "t1".to_owned(),
        target_graph: "g".to_owned(),
        target_url: "http://x".to_owned(),
        target_resources: Vec::new(),
    })
    .await
    .unwrap();
    auth.list_belongs().await.unwrap();
    auth.create_belong(&AuthBelong {
        id: None,
        user: "u1".to_owned(),
        group: "g1".to_owned(),
        belong_description: None,
    })
    .await
    .unwrap();
    auth.list_accesses().await.unwrap();
    auth.create_access(&AuthAccess {
        id: None,
        group: "g1".to_owned(),
        target: "t1".to_owned(),
        access_permission: AuthPermission::Read,
        access_description: None,
    })
    .await
    .unwrap();
    auth.list_projects().await.unwrap();
    auth.create_project(&AuthProject {
        id: None,
        project_name: "p1".to_owned(),
        project_description: None,
        project_graphs: Vec::new(),
    })
    .await
    .unwrap();

    let _ = client.capabilities();
    let _ = Client::builder(server.uri())
        .ca_cert_pem(b"not-a-pem".to_vec())
        .build();

    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/variables"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"k": "v"})))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/variables/k"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"k": "v2"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/white-ip-list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ip_list": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/kvstore/k"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"value": "1"})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/gremlin"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "requestId": "r1",
            "status": {"code": 200},
            "result": {"data": [1]}
        })))
        .mount(&server)
        .await;

    let _ = client.variables().all().await.unwrap();
    let _ = client.variables().set("k", &json!("v2")).await.unwrap();
    let _ = client.white_ip().get().await.unwrap();
    let _ = client.kvstore().get("k").await.unwrap();
    let _ = client
        .gremlin()
        .execute(&gremlin::g::V(std::iter::empty::<gremlin::Value>()).count())
        .await
        .unwrap();
    let legacy_client = Client::builder(server.uri())
        .profile(RouteProfile::Legacy)
        .graph("hugegraph")
        .timeout(std::time::Duration::from_secs(5))
        .retry(hugegraph_common::RetryPolicy::default())
        .build()
        .unwrap();
    assert!(
        legacy_client
            .cypher()
            .execute(&hugegraph_model::CypherRequest {
                query: "MATCH (n) RETURN n".to_owned(),
            })
            .await
            .is_err()
    );
}
