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

#![cfg(feature = "cli")]

use clap::Parser;
use hugegraph::cli::{Cli, run};
use hugegraph::tools::ExitCode;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn exec(server: &MockServer, args: &[&str]) -> ExitCode {
    let uri = server.uri();
    let mut full = vec!["hugegraph", "--url", &uri, "--format", "json"];
    full.extend_from_slice(args);
    let cli = Cli::try_parse_from(full).unwrap();
    run(cli).await
}

#[tokio::test]
async fn cli_exercises_all_subcommands_via_wiremock() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": {"version": "1.5.0", "core": "1.5.0", "gremlin": "1.5.0", "api": "0.50"}
        })))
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
    Mock::given(method("POST"))
        .and(path("/graphs/g2"))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(json!({"name": "g2", "backend": "rocksdb"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphs/g2/clear"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphs/g2"))
        .respond_with(ResponseTemplate::new(204))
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
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/schema/vertexlabels"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "name": "person", "id_strategy": "PRIMARY_KEY", "primary_keys": ["name"]
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/schema/edgelabels"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "name": "knows", "source_label": "person", "target_label": "person"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/schema/indexlabels"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 1})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/jobs/gremlin"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 1})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"users": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/groups"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"groups": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/targets"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"targets": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/accesses"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"accesses": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/belongs"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"belongs": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/auth/projects"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"projects": []})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/schema/propertykeys"))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(json!({"property_key": {"name": "name"}})),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/gremlin"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": {"code": 200},
            "result": {"data": [1]}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "tasks": [{"id": 1, "task_type": "gremlin", "task_name": "t", "task_status": "success", "task_progress": 100}]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/tasks/1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 1, "task_type": "gremlin", "task_name": "t", "task_status": "success", "task_progress": 100
        })))
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/graphs/hugegraph/tasks/1"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphs/hugegraph/tasks/1"))
        .respond_with(ResponseTemplate::new(204))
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
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/vertices/batch"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!(["1:marko"])))
        .mount(&server)
        .await;

    assert_eq!(exec(&server, &["version"]).await, ExitCode::Ok);
    assert_eq!(exec(&server, &["doctor"]).await, ExitCode::Ok);
    assert_eq!(exec(&server, &["graph", "list"]).await, ExitCode::Ok);
    assert_eq!(
        exec(&server, &["graph", "get", "hugegraph"]).await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(&server, &["graph", "create", "g2"]).await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(&server, &["graph", "clone", "g2", "hugegraph"]).await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(
            &server,
            &["graph", "clear", "g2", "I'm sure to delete all data"]
        )
        .await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(
            &server,
            &["graph", "drop", "g2", "I'm sure to delete the graph"]
        )
        .await,
        ExitCode::Ok
    );
    assert_eq!(exec(&server, &["graph", "mode-get"]).await, ExitCode::Ok);
    assert_eq!(
        exec(&server, &["graph", "mode-set", "restoring"]).await,
        ExitCode::Ok
    );

    assert_eq!(exec(&server, &["schema", "show"]).await, ExitCode::Ok);
    let tmp_dir = std::env::temp_dir().join(format!("ospp-cli-wiremock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let schema_out = tmp_dir.join("schema.json");
    assert_eq!(
        exec(&server, &["schema", "export", schema_out.to_str().unwrap()]).await,
        ExitCode::Ok
    );
    let groovy = tmp_dir.join("schema.groovy");
    std::fs::write(
        &groovy,
        "schema.propertyKey('name').asText().ifNotExist().create()\n",
    )
    .unwrap();
    assert_eq!(
        exec(&server, &["schema", "diff", groovy.to_str().unwrap()]).await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(
            &server,
            &["schema", "apply-groovy", groovy.to_str().unwrap()]
        )
        .await,
        ExitCode::Ok
    );

    assert_eq!(
        exec(&server, &["gremlin", "exec", "g.V().count()"]).await,
        ExitCode::Ok
    );
    assert_eq!(exec(&server, &["task", "list"]).await, ExitCode::Ok);
    assert_eq!(exec(&server, &["task", "get", "1"]).await, ExitCode::Ok);
    assert_eq!(exec(&server, &["task", "cancel", "1"]).await, ExitCode::Ok);
    assert_eq!(exec(&server, &["task", "delete", "1"]).await, ExitCode::Ok);
    assert_eq!(exec(&server, &["task", "clear"]).await, ExitCode::Ok);

    let bdir = tmp_dir.join("bk");
    assert_eq!(
        exec(&server, &["backup", "--directory", bdir.to_str().unwrap()]).await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(&server, &["restore", "--directory", bdir.to_str().unwrap()]).await,
        ExitCode::Ok
    );

    let csv_path = tmp_dir.join("persons.csv");
    std::fs::write(&csv_path, "name,age\nmarko,29\n").unwrap();
    assert_eq!(
        exec(
            &server,
            &[
                "import",
                csv_path.to_str().unwrap(),
                "--label",
                "person",
                "--id-field",
                "name"
            ]
        )
        .await,
        ExitCode::Ok
    );

    let dump_dir = tmp_dir.join("dump");
    assert_eq!(
        exec(
            &server,
            &["dump", "--directory", dump_dir.to_str().unwrap()]
        )
        .await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(
            &server,
            &[
                "schema",
                "property-key",
                "--name",
                "age",
                "--data-type",
                "INT"
            ]
        )
        .await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(
            &server,
            &[
                "schema",
                "vertex-label",
                "--name",
                "person",
                "--id-strategy",
                "PRIMARY_KEY",
                "--properties",
                "name,age",
                "--primary-keys",
                "name"
            ]
        )
        .await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(
            &server,
            &[
                "schema",
                "edge-label",
                "--name",
                "knows",
                "--source",
                "person",
                "--target",
                "person"
            ]
        )
        .await,
        ExitCode::Ok
    );
    assert_eq!(
        exec(&server, &["gremlin", "schedule", "g.V().count()"]).await,
        ExitCode::Ok
    );
    assert_eq!(exec(&server, &["task", "wait", "1"]).await, ExitCode::Ok);

    let load_toml = tmp_dir.join("load.toml");
    std::fs::write(
        &load_toml,
        format!(
            "[[sources]]\nid = \"s\"\nkind = \"file\"\npath = \"{}\"\nformat = \"csv\"\n\n[[vertices]]\nsource = \"s\"\nlabel = \"person\"\nid_field = \"name\"\n",
            csv_path.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    assert_eq!(
        exec(&server, &["load", "--file", load_toml.to_str().unwrap()]).await,
        ExitCode::Ok
    );

    let uri = server.uri();
    for fmt in ["table", "ndjson"] {
        let cli =
            Cli::try_parse_from(["hugegraph", "--url", &uri, "--format", fmt, "version"]).unwrap();
        assert_eq!(run(cli).await, ExitCode::Ok);
    }
    for alias in [
        vec!["graph-list"],
        vec!["graph-get", "hugegraph"],
        vec!["graph-create", "g2"],
        vec!["graph-clear", "g2", "I'm sure to delete all data"],
        vec!["graph-drop", "g2", "I'm sure to drop the graph"],
        vec!["graph-mode-get"],
        vec!["graph-mode-set", "restoring"],
        vec!["task-list"],
        vec!["task-get", "1"],
        vec!["task-cancel", "1"],
        vec!["task-delete", "1"],
        vec!["gremlin-execute", "g.V().count()"],
        vec!["gremlin-schedule", "g.V().count()"],
    ] {
        let mut full = vec!["hugegraph", "--url", &uri, "--format", "json"];
        full.extend(alias);
        let cli = Cli::try_parse_from(full).unwrap();
        assert_eq!(run(cli).await, ExitCode::Ok);
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn cli_exercises_graphspace_cypher_and_spaces_via_wiremock() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": {"version": "1.7.0", "core": "1.7.0", "gremlin": "1.7.0", "api": "0.70"}
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/cypher"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": [1]})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/jobs/cypher"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"task_id": 2})))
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

    let uri = server.uri();
    for args in [
        vec!["cypher", "exec", "MATCH (n) RETURN count(n)"],
        vec!["cypher", "schedule", "MATCH (n) RETURN count(n)"],
        vec!["space", "list"],
        vec!["space", "get", "DEFAULT"],
        vec!["space", "create", "s1"],
        vec!["space", "delete", "s1"],
    ] {
        let mut full = vec![
            "hugegraph",
            "--url",
            &uri,
            "--graphspace",
            "DEFAULT",
            "--format",
            "json",
        ];
        full.extend(args);
        let cli = Cli::try_parse_from(full).unwrap();
        assert_eq!(run(cli).await, ExitCode::Ok);
    }

    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/vertices"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": "1:alice", "label": "person", "type": "vertex", "properties": {"name": "alice"}
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": "1:alice", "label": "person", "type": "vertex", "properties": {"name": "alice"}
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/edges/batch",
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!(["e1"])))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys",
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "property_key": {"name": "name", "data_type": "TEXT", "cardinality": "SINGLE"},
            "task_id": 0
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/schema"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "propertykeys": [], "vertexlabels": [], "edgelabels": [], "indexlabels": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"vertices": []})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/graph/edges"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"edges": []})))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/graphs/hugegraph/clear"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    let tmp_dir = std::env::temp_dir().join(format!("ospp-cli-more-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let bdir = tmp_dir.join("bk");
    let edges_csv = tmp_dir.join("edges.csv");
    std::fs::write(&edges_csv, "src,dst\nmarko,vadas\n").unwrap();

    for args in [
        vec![
            "backup",
            "--directory",
            bdir.to_str().unwrap(),
            "--compression",
            "zstd",
            "--retention",
            "1",
        ],
        vec!["restore", "--directory", bdir.to_str().unwrap(), "--clean"],
        vec![
            "migrate",
            "--target-url",
            &uri,
            "--target-graph",
            "hugegraph",
        ],
        vec![
            "import",
            edges_csv.to_str().unwrap(),
            "--edges",
            "--label",
            "knows",
            "--source-field",
            "src",
            "--source-label",
            "person",
            "--target-field",
            "dst",
            "--target-label",
            "person",
        ],
    ] {
        let mut full = vec![
            "hugegraph",
            "--url",
            &uri,
            "--graphspace",
            "DEFAULT",
            "--format",
            "json",
        ];
        full.extend(args);
        let cli = Cli::try_parse_from(full).unwrap();
        assert_eq!(run(cli).await, ExitCode::Ok);
    }

    let uri_clone = uri.clone();
    tokio::task::spawn_blocking(move || {
        let client = hugegraph_client::Client::builder(uri_clone)
            .build()
            .unwrap();
        let bc = hugegraph::blocking::BlockingClient::new(client).unwrap();
        assert_eq!(
            bc.version()
                .unwrap()
                .versions
                .get("core")
                .map(String::as_str),
            Some("1.7.0")
        );
        let _ = bc.client();
        let v = bc
            .create_vertex(&hugegraph_model::NewVertex {
                id: None,
                label: "person".to_owned(),
                properties: std::collections::BTreeMap::from([("name".to_owned(), json!("alice"))]),
            })
            .unwrap();
        assert_eq!(v.label, "person");
    })
    .await
    .unwrap();

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn cli_schema_apply_diff_server_groovy_and_json_progress() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": {"version": "1.7.0", "core": "1.7.0", "gremlin": "3.8.0", "api": "0.70"}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/schema"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "propertykeys": [], "vertexlabels": [], "edgelabels": [], "indexlabels": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys",
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "property_key": {"name": "name", "data_type": "TEXT", "cardinality": "SINGLE"},
            "task_id": 0
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/gremlin"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "result": {"data": ["ok"], "meta": {}}
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/batch",
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!(["1:alice"])))
        .mount(&server)
        .await;

    let tmp_dir = std::env::temp_dir().join(format!("ospp-cli-schema-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let schema_toml = tmp_dir.join("schema.toml");
    std::fs::write(
        &schema_toml,
        "[[property_keys]]\nname = \"name\"\ndata_type = \"TEXT\"\ncardinality = \"SINGLE\"\n",
    )
    .unwrap();
    let schema_groovy = tmp_dir.join("schema.groovy");
    std::fs::write(
        &schema_groovy,
        "schema.propertyKey('name').asText().ifNotExist().create()",
    )
    .unwrap();

    let people_csv = tmp_dir.join("people.csv");
    std::fs::write(&people_csv, "name\nalice\n").unwrap();
    let load_toml = tmp_dir.join("load.toml");
    std::fs::write(
        &load_toml,
        format!(
            "[[sources]]\nid = \"people\"\nformat = \"csv\"\npath = \"{}\"\nheader = [\"name\"]\n\n[[vertices]]\nlabel = \"person\"\nsource = \"people\"\nid_field = \"name\"\n",
            people_csv.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();

    let uri = server.uri();
    for args in [
        vec!["schema", "diff", schema_toml.to_str().unwrap()],
        vec!["schema", "apply", schema_toml.to_str().unwrap()],
        vec![
            "schema",
            "apply-groovy",
            schema_groovy.to_str().unwrap(),
            "--server-groovy",
        ],
        vec![
            "load",
            "--file",
            load_toml.to_str().unwrap(),
            "--json-progress",
        ],
    ] {
        let mut full = vec![
            "hugegraph",
            "--url",
            &uri,
            "--graphspace",
            "DEFAULT",
            "--format",
            "json",
        ];
        full.extend(args);
        let cli = Cli::try_parse_from(full).unwrap();
        assert_eq!(run(cli).await, ExitCode::Ok);
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn cli_load_partial_failure_returns_exit_code_6_and_writes_failures() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": { "version": "1.7.0", "core": "1.7.0", "api": "0.70" }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "propertykeys": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/batch",
        ))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "code": 400,
            "message": "bad vertex"
        })))
        .mount(&server)
        .await;

    let tmp_dir = std::env::temp_dir().join(format!("ospp-cli-partial-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let csv_path = tmp_dir.join("bad.csv");
    std::fs::write(&csv_path, "id,name\n1,bad_row\n").unwrap();
    let load_toml = tmp_dir.join("load.toml");
    let failure_path = tmp_dir.join("failures.jsonl");
    std::fs::write(
        &load_toml,
        format!(
            "[[sources]]\nid = 's1'\nkind = 'file'\npath = '{}'\nformat = 'csv'\n\n[[vertices]]\nsource = 's1'\nlabel = 'person'\nid_field = 'id'\n",
            csv_path.to_string_lossy().replace('\\', "\\\\")
        ),
    )
    .unwrap();

    let uri = server.uri();
    let cli = Cli::try_parse_from([
        "hugegraph",
        "--url",
        &uri,
        "--graphspace",
        "DEFAULT",
        "--format",
        "json",
        "load",
        "--file",
        load_toml.to_str().unwrap(),
        "--failure-file",
        failure_path.to_str().unwrap(),
    ])
    .unwrap();
    assert_eq!(run(cli).await, ExitCode::PartialFailure);
    assert!(
        std::fs::read_to_string(&failure_path)
            .unwrap()
            .contains("bad_row")
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
