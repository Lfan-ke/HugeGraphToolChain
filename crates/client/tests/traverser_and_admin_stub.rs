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

use hugegraph_client::Client;
use hugegraph_model::traverser::{
    AllShortestPathsRequest, CountRequest, CrosspointsRequest, KneighborRequest, KoutRequest,
    PathsRequest, RingsRequest, SameNeighborsRequest, ShortestPathRequest,
};
use hugegraph_model::{AuthGroup, AuthUser, Direction, GraphMode, TaskStatus, VertexId};
use hugegraph_transport::RouteProfile;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn traverser_tasks_graphs_and_admin_endpoints_roundtrip() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/shortestpath",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"path": ["1:a", "1:b"]})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/allshortestpaths",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"paths": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/paths",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"paths": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/kout",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"vertices": ["1:b"]})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/kout",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"vertices": ["1:b"]})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/kneighbor",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"vertices": ["1:b"]})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/rings",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"paths": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/sameneighbors",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"same_neighbors": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/crosspoints",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"crosspoints": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/count",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"count": 42})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/vertices/shards",
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"shards": [{"start": "0", "end": "1", "length": 10}]})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/traversers/edges/shards",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"shards": []})))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/tasks/7"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 7,
            "task_type": "gremlin",
            "task_name": "job",
            "task_status": "success",
            "task_progress": 100
        })))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/tasks/7"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/tasks/7"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphs"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"graphs": ["hugegraph"]})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"name": "hugegraph", "backend": "rocksdb"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/mode"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"mode": "NONE"})))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/mode"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"mode": "RESTORING"})))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/variables"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"k": "v"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/auth/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"users": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/auth/users"))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(json!({"id": "u1", "user_name": "alice"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/auth/groups"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"groups": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/auth/groups"))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(json!({"id": "g1", "group_name": "devs"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphspaces/DEFAULT/auth/logout"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri())
        .profile(RouteProfile::GraphSpace)
        .graphspace("DEFAULT")
        .build()
        .unwrap();

    let t = client.traverser();
    let v_a = VertexId::String("1:a".to_owned());
    let v_b = VertexId::String("1:b".to_owned());
    t.shortest_path(&ShortestPathRequest {
        source: v_a.clone(),
        target: v_b.clone(),
        direction: Direction::Both,
        label: None,
        max_depth: 3,
        max_degree: None,
        skip_degree: None,
        capacity: None,
    })
    .await
    .unwrap();
    t.all_shortest_paths(&AllShortestPathsRequest {
        source: v_a.clone(),
        target: v_b.clone(),
        direction: Direction::Both,
        label: None,
        max_depth: 3,
        max_degree: None,
        skip_degree: None,
        capacity: None,
    })
    .await
    .unwrap();
    t.paths(&PathsRequest {
        source: v_a.clone(),
        target: v_b.clone(),
        direction: Direction::Both,
        label: None,
        max_depth: 3,
        max_degree: None,
        capacity: None,
        limit: None,
    })
    .await
    .unwrap();
    t.kout(&KoutRequest {
        source: v_a.clone(),
        direction: Direction::Out,
        label: None,
        max_depth: 2,
        nearest: true,
        count_only: false,
        max_degree: None,
        capacity: None,
        limit: None,
    })
    .await
    .unwrap();
    t.kout_get(&v_a, "OUT", "", 2, true).await.unwrap();
    t.kneighbor(&KneighborRequest {
        source: v_a.clone(),
        direction: Direction::Out,
        label: None,
        max_depth: 2,
        count_only: false,
        max_degree: None,
        limit: None,
    })
    .await
    .unwrap();
    t.rings(&RingsRequest {
        source: v_a.clone(),
        direction: Direction::Both,
        label: None,
        max_depth: 3,
        source_in_ring: false,
        max_degree: None,
        capacity: None,
        limit: None,
    })
    .await
    .unwrap();
    t.same_neighbors(&SameNeighborsRequest {
        vertex: v_a.clone(),
        other: v_b.clone(),
        direction: Direction::Both,
        label: None,
        max_degree: None,
        limit: None,
    })
    .await
    .unwrap();
    t.crosspoints(&CrosspointsRequest {
        source: v_a.clone(),
        target: v_b.clone(),
        direction: Direction::Both,
        label: None,
        max_depth: 3,
        max_degree: None,
        capacity: None,
        limit: None,
    })
    .await
    .unwrap();
    t.count(&CountRequest {
        source: v_a.clone(),
        steps: Vec::new(),
        contains_traversed: false,
        dedup_size: None,
    })
    .await
    .unwrap();
    assert_eq!(t.vertex_shards(1024).await.unwrap().len(), 1);
    assert!(t.edge_shards(1024).await.unwrap().is_empty());

    let tasks = client.tasks();
    let info = tasks.get(7).await.unwrap();
    assert_eq!(info.task_status, TaskStatus::Success);
    let waited = tasks
        .wait(
            7,
            Duration::from_millis(5),
            tokio_util::sync::CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(waited.id, 7);
    tasks.cancel(7).await.unwrap();
    tasks.delete(7).await.unwrap();

    let graphs = client.graphs();
    assert_eq!(graphs.list().await.unwrap(), vec!["hugegraph"]);
    assert_eq!(graphs.get("hugegraph").await.unwrap().name, "hugegraph");
    assert_eq!(graphs.mode().await.unwrap(), GraphMode::None);
    assert_eq!(
        graphs.set_mode(GraphMode::Restoring).await.unwrap(),
        GraphMode::Restoring
    );

    let vars = client.variables().all().await.unwrap();
    assert_eq!(vars.get("k"), Some(&json!("v")));

    let auth = client.auth();
    assert!(auth.list_users().await.unwrap().is_empty());
    auth.create_user(
        &AuthUser {
            id: None,
            user_name: "alice".to_owned(),
            user_phone: None,
            user_email: None,
            user_avatar: None,
        },
        "pw",
    )
    .await
    .unwrap();
    assert!(auth.list_groups().await.unwrap().is_empty());
    auth.create_group(&AuthGroup {
        id: None,
        group_name: "devs".to_owned(),
        group_description: None,
    })
    .await
    .unwrap();
    auth.logout().await.unwrap();
}

#[test]
fn ca_cert_path_rejects_missing_file_cleanly() {
    let err = Client::builder("https://127.0.0.1:8443")
        .ca_cert_path(std::path::Path::new("/nonexistent/ca.pem"))
        .unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[tokio::test]
async fn remaining_traverser_endpoints_roundtrip() {
    let server = MockServer::start().await;
    for (suffix, body) in [
        (
            "weightedshortestpath",
            json!({"path": ["1:a", "1:b"], "weight": 1.0}),
        ),
        ("singlesourceshortestpath", json!({"paths": {}})),
        ("multinodeshortestpath", json!({"paths": []})),
        ("customizedpaths", json!({"paths": []})),
        ("templatepaths", json!({"paths": []})),
        ("customizedcrosspoints", json!({"crosspoints": []})),
        ("rays", json!({"paths": []})),
        ("jaccardsimilarity", json!({"jaccard_similarity": 0.5})),
        ("jaccardsimilar", json!({"1:b": 0.5})),
        ("adamicadar", json!({"adamic_adar": 0.4})),
        ("resourceallocation", json!({"resource_allocation": 0.3})),
        ("personalrank", json!({"1:b": 0.8})),
        ("neighborrank", json!({"ranks": []})),
        ("fusiformsimilarity", json!({"similars": {}})),
        ("vertices", json!({"vertices": []})),
        ("edges", json!({"edges": []})),
    ] {
        Mock::given(method("POST"))
            .and(path(format!(
                "/graphspaces/DEFAULT/graphs/hugegraph/traversers/{suffix}"
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
    }

    let client = Client::builder(server.uri())
        .profile(RouteProfile::GraphSpace)
        .graphspace("DEFAULT")
        .build()
        .unwrap();
    let t = client.traverser();

    t.weighted_shortest_path(
        &serde_json::from_value(json!({
            "source": "1:a", "target": "1:b", "weight": "w"
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.single_source_shortest_path(
        &serde_json::from_value(json!({
            "source": "1:a", "weight": "w"
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.multi_node_shortest_path(
        &serde_json::from_value(json!({
            "vertices": ["1:a", "1:b"], "step": {}, "max_depth": 2
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.customized_paths(
        &serde_json::from_value(json!({
            "sources": {}, "steps": []
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.template_paths(
        &serde_json::from_value(json!({
            "sources": {}, "targets": {}, "steps": []
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.customized_crosspoints(
        &serde_json::from_value(json!({
            "sources": {}, "path_patterns": []
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.rays(
        &serde_json::from_value(json!({
            "source": "1:a", "max_depth": 2
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.jaccard_similarity(
        &serde_json::from_value(json!({
            "vertex": "1:a", "other": "1:b"
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.jaccard_similar(
        &serde_json::from_value(json!({
            "vertex": "1:a", "step": {}
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.adamic_adar(
        &serde_json::from_value(json!({
            "vertex": "1:a", "other": "1:b"
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.resource_allocation(
        &serde_json::from_value(json!({
            "vertex": "1:a", "other": "1:b"
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.personal_rank(
        &serde_json::from_value(json!({
            "source": "1:a", "label": "knows", "alpha": 0.85, "max_depth": 3
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.neighbor_rank(
        &serde_json::from_value(json!({
            "source": "1:a", "steps": [], "alpha": 0.85
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.fusiform_similarity(
        &serde_json::from_value(json!({
            "sources": {}, "min_neighbors": 1, "alpha": 0.5, "min_similars": 1
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.vertices_by_ids(
        &serde_json::from_value(json!({
            "ids": ["1:a"]
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    t.edges_by_ids(
        &serde_json::from_value(json!({
            "ids": ["e1"]
        }))
        .unwrap(),
    )
    .await
    .unwrap();
}
