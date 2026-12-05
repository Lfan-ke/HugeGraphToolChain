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

use hugegraph_backup::BackupCompression;
use hugegraph_client::Client;
use hugegraph_common::{Error, ErrorKind};
use hugegraph_model::GraphMode;
use hugegraph_tools::{
    BackupOps, BackupRequest, DoctorOps, ExitCode, RestoreRequest, map_error_to_exit_code,
};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn backup_restore_and_doctor_unlock_loading() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": { "version": "1.8.0", "core": "1.8.0", "api": "0.73" }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/mode"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "mode": "LOADING" })))
        .mount(&server)
        .await;

    Mock::given(method("PUT"))
        .and(path("/graphs/hugegraph/mode"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "mode": "NONE" })))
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
        .and(path("/graphs/hugegraph/graph/vertices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "vertices": [{ "id": "v1", "label": "person", "properties": {} }],
            "page": null
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/graph/edges"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "edges": [],
            "page": null
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/vertices/batch"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!(["v1"])))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri()).build().unwrap();
    let doctor = DoctorOps { client: &client }.diagnose(true).await.unwrap();
    assert!(doctor.unlocked_loading);
    assert_eq!(doctor.mode, GraphMode::None);

    let dir = tempfile::tempdir().unwrap();
    let ops = BackupOps { client: &client };
    let bsum = ops
        .backup(&BackupRequest {
            directory: dir.path().to_path_buf(),
            snapshot_id: "snap-test".to_owned(),
            compression: BackupCompression::Gzip,
            shard_size: 100,
            include_schema: true,
            include_vertices: true,
            include_edges: true,
            layout: Default::default(),
            parent_snapshot_id: None,
            retention: None,
        })
        .await
        .unwrap();
    assert_eq!(bsum.vertices, 1);

    let rsum = ops
        .restore(&RestoreRequest {
            directory: dir.path().to_path_buf(),
            include_schema: true,
            include_vertices: true,
            include_edges: true,
            batch_size: 100,
            clean: false,
            retry: 0,
        })
        .await
        .unwrap();
    assert_eq!(rsum.vertices, 1);

    assert_eq!(
        map_error_to_exit_code(&Error::new(ErrorKind::Auth, "denied")),
        ExitCode::Auth
    );
    assert_eq!(
        map_error_to_exit_code(&Error::new(ErrorKind::Timeout, "timeout")),
        ExitCode::Network
    );
}

#[tokio::test]
async fn dump_formatters_auth_conflict_fail_and_output_formats() {
    use hugegraph_backup::{AuthRestoreConflictStrategy, JsonFormatter};
    use hugegraph_tools::{OutputFormat, format_output};

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/graph/vertices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "vertices": [{ "id": "v1", "label": "person", "properties": {} }],
            "page": null
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/graph/edges"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "edges": [],
            "page": null
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "users": [] })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/groups"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "groups": [{ "group_name": "admins" }]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/targets"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "targets": [] })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/accesses"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "accesses": [] })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/belongs"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "belongs": [] })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/projects"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "projects": [] })))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri()).build().unwrap();
    let ops = BackupOps { client: &client };

    let dump_dir = tempfile::tempdir().unwrap();
    let dsum = ops.dump(dump_dir.path(), &JsonFormatter).await.unwrap();
    assert_eq!(dsum.vertices, 1);
    assert!(dump_dir.path().join("vertices.dump").exists());

    let auth_dir = tempfile::tempdir().unwrap();
    let bundle = ops.auth_backup(auth_dir.path()).await.unwrap();
    assert_eq!(bundle.groups.len(), 1);
    let conflict = ops
        .auth_restore(auth_dir.path(), AuthRestoreConflictStrategy::Fail)
        .await
        .unwrap_err();
    assert_eq!(conflict.kind, ErrorKind::Conflict);

    let ndjson = format_output(
        &vec![json!({"a": 1}), json!({"a": 2})],
        OutputFormat::Ndjson,
    )
    .unwrap();
    assert_eq!(ndjson.lines().count(), 2);
}
