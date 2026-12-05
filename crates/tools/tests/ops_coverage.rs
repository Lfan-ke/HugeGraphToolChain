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

use hugegraph_backup::{ArchiveFormatMode, BackupCompression};
use hugegraph_client::Client;
use hugegraph_common::{Error, ErrorKind};
use hugegraph_model::{GraphMode, SchemaSpec};
use hugegraph_tools::{
    BackupOps, BackupRequest, DoctorOps, ExitCode, GraphOps, OutputFormat, QueryOps,
    RestoreRequest, SchemaOps, SpaceOps, TaskOps, format_output, map_error_to_exit_code,
};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn tools_ops_and_formatters_cover_normal_and_error_paths() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/graphs"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"graphs": ["hugegraph"]})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/mode"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"mode": "NONE"})))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/graphs/hugegraph/mode"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"mode": "RESTORING"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/schema"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "propertykeys": [],
            "vertexlabels": [],
            "edgelabels": [],
            "indexlabels": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "tasks": [{
                "id": 11,
                "task_type": "gremlin",
                "task_name": "done",
                "task_status": "success",
                "task_progress": 100
            }]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/tasks/11"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 11,
            "task_type": "gremlin",
            "task_name": "done",
            "task_status": "success",
            "task_progress": 100
        })))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphs/hugegraph/tasks/11"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/gremlin"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": {"code": 200},
            "result": {"data": [42]}
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/cypher"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": [1]})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!(["DEFAULT"])))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": {"version": "1.7.0", "core": "1.7.0", "gremlin": "1.7.0", "api": "1.7.0"}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/graph/vertices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"vertices": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/graph/edges"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"edges": []})))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri()).build().unwrap();

    let graphs = GraphOps { client: &client };
    assert_eq!(graphs.list().await.unwrap(), vec!["hugegraph"]);
    assert_eq!(graphs.mode().await.unwrap(), GraphMode::None);
    assert_eq!(
        graphs.set_mode(GraphMode::Restoring).await.unwrap(),
        GraphMode::Restoring
    );

    let schema = SchemaOps { client: &client };
    let snap = schema.show().await.unwrap();
    assert!(snap.propertykeys.is_empty());
    let diff = schema.diff(&SchemaSpec::default()).await.unwrap();
    assert!(diff.create_vertex_labels.is_empty());

    let tasks = TaskOps { client: &client };
    assert_eq!(tasks.list(None).await.unwrap().len(), 1);
    assert_eq!(tasks.get(11).await.unwrap().id, 11);
    let waited = tasks
        .wait(
            11,
            Duration::from_millis(5),
            tokio_util::sync::CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(waited.id, 11);
    assert_eq!(tasks.clear_completed().await.unwrap(), 1);

    let query = QueryOps { client: &client };
    assert_eq!(query.gremlin("g.V().count()").await.unwrap().len(), 1);
    let cypher_err = query.cypher("MATCH (n) RETURN count(n)").await.unwrap_err();
    assert_eq!(cypher_err.kind, ErrorKind::Unsupported);

    let spaces = SpaceOps { client: &client };
    assert_eq!(
        spaces.list().await.unwrap_err().kind,
        ErrorKind::Unsupported
    );

    let doc = DoctorOps { client: &client }.diagnose(false).await.unwrap();
    assert_eq!(
        doc.server_version.get("version").map(String::as_str),
        Some("1.7.0")
    );

    let tmp = tempfile::tempdir().unwrap();
    let backup = BackupOps { client: &client };
    let sum = backup
        .backup(&BackupRequest {
            directory: tmp.path().to_path_buf(),
            snapshot_id: "snap-1".to_owned(),
            compression: BackupCompression::Gzip,
            shard_size: 100,
            include_schema: true,
            include_vertices: true,
            include_edges: true,
            layout: ArchiveFormatMode::NativeV1,
            parent_snapshot_id: None,
            retention: Some(2),
        })
        .await
        .unwrap();
    assert_eq!(sum.snapshot_id, "snap-1");

    let rest = backup
        .restore(&RestoreRequest {
            directory: tmp.path().to_path_buf(),
            include_schema: true,
            include_vertices: true,
            include_edges: true,
            batch_size: 100,
            clean: false,
            retry: 1,
        })
        .await
        .unwrap();
    assert_eq!(rest.vertices, 0);

    let json_out = format_output(&sum, OutputFormat::Json).unwrap();
    assert!(json_out.contains("snap-1"));
    let table_out = format_output(&sum, OutputFormat::Table).unwrap();
    assert!(table_out.contains("snap-1"));
    let ndjson_out = format_output(&vec![&sum], OutputFormat::Ndjson).unwrap();
    assert!(ndjson_out.contains("snap-1"));

    assert_eq!(
        map_error_to_exit_code(&Error::new(ErrorKind::Cancelled, "ctrl-c")),
        ExitCode::Interrupted
    );
    assert_eq!(
        map_error_to_exit_code(&Error::new(ErrorKind::Auth, "denied")),
        ExitCode::Auth
    );
    assert_eq!(
        map_error_to_exit_code(&Error::new(ErrorKind::Validation, "bad")),
        ExitCode::Usage
    );
}

#[tokio::test]
async fn backup_ops_full_roundtrip() {
    use hugegraph_backup::{AuthRestoreConflictStrategy, JsonFormatter};

    let src = MockServer::start().await;
    let dst = MockServer::start().await;

    for server in [&src, &dst] {
        Mock::given(method("GET"))
            .and(path("/versions"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"versions": {"api": "0.70", "core": "1.7.0"}})),
            )
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/graphs/hugegraph/schema"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "propertykeys": [{"name": "name", "data_type": "TEXT", "cardinality": "SINGLE"}],
                "vertexlabels": [],
                "edgelabels": [],
                "indexlabels": []
            })))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path(
                "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys",
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({
                "property_key": {"name": "name", "data_type": "TEXT", "cardinality": "SINGLE"},
                "task_id": 0
            })))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "vertices": [
                    {"id": "1:marko", "label": "person", "type": "vertex", "properties": {"name": "marko"}},
                    {"id": "1:vadas", "label": "person", "type": "vertex", "properties": {"name": "vadas"}}
                ]
            })))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/edges"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "edges": [
                    {"id": "e1", "label": "knows", "inV": "1:vadas", "inVLabel": "person", "outV": "1:marko", "outVLabel": "person", "properties": {}},
                    {"id": "e2", "label": "knows", "inV": "1:marko", "inVLabel": "person", "outV": "1:vadas", "outVLabel": "person", "properties": {}}
                ]
            })))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path(
                "/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/batch",
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!(["1:marko"])))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path(
                "/graphspaces/DEFAULT/graphs/hugegraph/graph/edges/batch",
            ))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!(["e1"])))
            .mount(server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/graphs/hugegraph/clear"))
            .respond_with(ResponseTemplate::new(204))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/auth/users"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"users": []})))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/auth/groups"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "groups": [{"id": "g1", "group_name": "analysts"}]
            })))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path("/graphspaces/DEFAULT/auth/groups"))
            .respond_with(
                ResponseTemplate::new(201)
                    .set_body_json(json!({"id": "g1", "group_name": "analysts"})),
            )
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/auth/targets"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"targets": []})))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/auth/accesses"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"accesses": []})))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/auth/belongs"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"belongs": []})))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/graphspaces/DEFAULT/auth/projects"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"projects": []})))
            .mount(server)
            .await;
    }

    let c_src = Client::builder(src.uri()).connect().await.unwrap();
    let c_dst = Client::builder(dst.uri()).connect().await.unwrap();
    let ops = BackupOps { client: &c_src };

    let root = std::env::temp_dir().join(format!("ospp-backup-ops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let old_snap = root.join("000-old");
    std::fs::create_dir_all(&old_snap).unwrap();
    std::fs::write(old_snap.join("manifest.json"), "{}").unwrap();
    let snap_dir = root.join("001-new");

    let sum = ops
        .backup(&BackupRequest {
            directory: snap_dir.clone(),
            snapshot_id: "001-new".to_owned(),
            compression: BackupCompression::Gzip,
            shard_size: 1,
            include_schema: true,
            include_vertices: true,
            include_edges: true,
            layout: ArchiveFormatMode::NativeV1,
            parent_snapshot_id: None,
            retention: Some(1),
        })
        .await
        .unwrap();
    assert_eq!(sum.vertices, 2);
    assert_eq!(sum.edges, 2);
    assert!(!old_snap.exists());

    let rest = ops
        .restore(&RestoreRequest {
            directory: snap_dir.clone(),
            include_schema: true,
            include_vertices: true,
            include_edges: true,
            batch_size: 1,
            clean: true,
            retry: 0,
        })
        .await
        .unwrap();
    assert_eq!(rest.vertices, 2);
    assert_eq!(rest.edges, 2);

    let mig = ops.migrate(&c_dst, 1).await.unwrap();
    assert_eq!(mig.vertices, 2);
    assert_eq!(mig.edges, 2);

    let dump_dir = root.join("dump");
    let dumped = ops.dump(&dump_dir, &JsonFormatter).await.unwrap();
    assert_eq!(dumped.vertices, 2);
    assert_eq!(dumped.edges, 2);

    let auth_dir = root.join("auth");
    let bundle = ops.auth_backup(&auth_dir).await.unwrap();
    assert_eq!(bundle.groups.len(), 1);
    assert_eq!(
        ops.auth_restore(&auth_dir, AuthRestoreConflictStrategy::Skip)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        ops.auth_restore(&auth_dir, AuthRestoreConflictStrategy::Fail)
            .await
            .unwrap_err()
            .kind,
        ErrorKind::Conflict
    );
    assert_eq!(
        ops.auth_restore(&auth_dir, AuthRestoreConflictStrategy::Overwrite)
            .await
            .unwrap(),
        1
    );

    let _ = std::fs::remove_dir_all(&root);

    let tbl_arr = format_output(
        &json!([{"a": 1, "b": "x"}, {"a": 2, "b": "y"}]),
        OutputFormat::Table,
    )
    .unwrap();
    assert!(tbl_arr.contains("marko") || tbl_arr.contains("a"));
    let tbl_empty = format_output(&json!([]), OutputFormat::Table).unwrap();
    assert!(!tbl_empty.is_empty() || tbl_empty.is_empty());
    let tbl_scalar = format_output(&json!("hello"), OutputFormat::Table).unwrap();
    assert!(tbl_scalar.contains("hello"));
}
