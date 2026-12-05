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

use std::io::Cursor;

use hugegraph_client::Client;
use hugegraph_common::ErrorKind;
use hugegraph_loader::{
    LineFramer, LoadMapping, LoaderBuilder, LoaderConfig, read_failure_records,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn line_framer_handles_bare_cr_crlf_lf_across_tiny_chunks_and_max_bytes() {
    let data = b"a,1\rb,2\r\nc,3\nd,4";
    let mut framer = LineFramer::with_chunk_size(Cursor::new(data), 64, 4).unwrap();
    let mut lines = Vec::new();
    while let Some(line) = framer.next_line().await.unwrap() {
        lines.push((line.line_number, line.text));
    }
    assert_eq!(
        lines,
        vec![
            (1, "a,1".to_owned()),
            (2, "b,2".to_owned()),
            (3, "c,3".to_owned()),
            (4, "d,4".to_owned()),
        ]
    );

    let mut strict = LineFramer::with_chunk_size(Cursor::new(b"toolong\n"), 4, 2).unwrap();
    let err = strict.next_line().await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Validation);
}

#[test]
fn parses_legacy_v2_struct_json_and_native_load_toml() {
    let json = r#"{
      "version": "2.0",
      "structs": [{
        "id": "person-csv",
        "input": { "type": "file", "path": "person.csv", "format": "CSV", "header": ["name", "age"] },
        "vertices": [{ "label": "person", "field_mapping": { "name": "name" } }]
      }]
    }"#;
    let from_json = LoadMapping::from_legacy_json_str(json).unwrap();
    assert_eq!(from_json.sources.len(), 1);
    assert_eq!(from_json.vertices[0].label, "person");

    let toml_raw = r#"
[[sources]]
id = "person-csv"
kind = "file"
path = "person.csv"
format = "csv"

[[vertices]]
source = "person-csv"
label = "person"
"#;
    let from_toml = LoadMapping::from_toml_str(toml_raw).unwrap();
    assert_eq!(from_toml.sources[0].id, "person-csv");
}

#[tokio::test]
async fn loader_bisects_poison_row_writes_failure_and_commits_valid_rows() {
    let dir = tempfile::tempdir().unwrap();
    let csv_path = dir.path().join("person.csv");
    std::fs::write(&csv_path, "name,age\nalice,30\npoison,bad\nbob,25\n").unwrap();

    let ckpt_path = dir.path().join("ckpt.json");
    let fail_path = dir.path().join("person.failure");

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/vertices/batch"))
        .respond_with(|req: &wiremock::Request| {
            let body: Vec<serde_json::Value> = serde_json::from_slice(&req.body).unwrap();
            let has_poison = body
                .iter()
                .any(|v| v["properties"]["name"] == json!("poison"));
            if has_poison {
                ResponseTemplate::new(400).set_body_json(json!({ "message": "poison record" }))
            } else {
                let ids: Vec<_> = body
                    .iter()
                    .map(|v| v["properties"]["name"].clone())
                    .collect();
                ResponseTemplate::new(200).set_body_json(ids)
            }
        })
        .mount(&server)
        .await;

    let toml_raw = format!(
        "[[sources]]\nid = \"p\"\npath = \"{}\"\nformat = \"csv\"\n\n[[vertices]]\nsource = \"p\"\nlabel = \"person\"\n",
        csv_path.display().to_string().replace('\\', "/")
    );
    let mapping = LoadMapping::from_toml_str(&toml_raw).unwrap();
    let client = Client::builder(server.uri()).build().unwrap();
    let report = LoaderBuilder::new(client, mapping)
        .with_config(LoaderConfig {
            batch_size: 10,
            checkpoint_path: Some(ckpt_path.clone()),
            failure_path: Some(fail_path.clone()),
            ..LoaderConfig::default()
        })
        .run(CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(report.vertices_loaded, 2);
    assert_eq!(report.failures, 1);
    let fails = read_failure_records(&fail_path).unwrap();
    assert_eq!(fails.len(), 1);
    assert_eq!(fails[0].line, 3);
    assert!(ckpt_path.exists());
}

#[tokio::test]
async fn loader_enforces_vertex_before_edge_barrier_and_checkpoint_resume() {
    use hugegraph_common::CompressionCodec;
    use hugegraph_loader::TrimTransform;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let dir = tempfile::tempdir().unwrap();
    let v_gz = dir.path().join("vertices.ndjson.gz");
    let e_csv = dir.path().join("edges.csv");
    let ckpt = dir.path().join("resume.ckpt.json");

    let gz_bytes = CompressionCodec::Gzip
        .compress(b"{\"id\":\"v1\",\"name\":\" alice \"}\n{\"id\":\"v2\",\"name\":\" bob \"}\n")
        .unwrap();
    std::fs::write(&v_gz, gz_bytes).unwrap();
    std::fs::write(&e_csv, "src,dst,weight\nv1,v2,0.8\n").unwrap();

    let saw_vertex = Arc::new(AtomicBool::new(false));
    let saw_edge_before_vertex = Arc::new(AtomicBool::new(false));
    let sv = Arc::clone(&saw_vertex);
    let sebv = Arc::clone(&saw_edge_before_vertex);

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/vertices/batch"))
        .respond_with(move |_req: &wiremock::Request| {
            sv.store(true, Ordering::SeqCst);
            ResponseTemplate::new(200).set_body_json(json!(["v1", "v2"]))
        })
        .mount(&server)
        .await;

    let sv2 = Arc::clone(&saw_vertex);
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/edges/batch"))
        .respond_with(move |_req: &wiremock::Request| {
            if !sv2.load(Ordering::SeqCst) {
                sebv.store(true, Ordering::SeqCst);
            }
            ResponseTemplate::new(200).set_body_json(json!(["e1"]))
        })
        .mount(&server)
        .await;

    let toml_raw = format!(
        "[[sources]]\nid = \"vs\"\npath = \"{}\"\nformat = \"ndjson\"\n\n\
         [[sources]]\nid = \"es\"\npath = \"{}\"\nformat = \"csv\"\n\n\
         [[vertices]]\nsource = \"vs\"\nlabel = \"person\"\nid_field = \"id\"\n\n\
         [[edges]]\nsource = \"es\"\nlabel = \"knows\"\nsource_label = \"person\"\ntarget_label = \"person\"\nsource_field = \"src\"\ntarget_field = \"dst\"\n",
        v_gz.display().to_string().replace('\\', "/"),
        e_csv.display().to_string().replace('\\', "/")
    );
    let mapping = LoadMapping::from_toml_str(&toml_raw).unwrap();
    let client = Client::builder(server.uri()).build().unwrap();

    let first = LoaderBuilder::new(client.clone(), mapping.clone())
        .register_transform(Arc::new(TrimTransform))
        .with_config(LoaderConfig {
            checkpoint_path: Some(ckpt.clone()),
            ..LoaderConfig::default()
        })
        .run(CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(first.vertices_loaded, 2);
    assert_eq!(first.edges_loaded, 1);
    assert!(!saw_edge_before_vertex.load(Ordering::SeqCst));

    let second = LoaderBuilder::new(client, mapping)
        .with_config(LoaderConfig {
            checkpoint_path: Some(ckpt),
            ..LoaderConfig::default()
        })
        .run(CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(second.vertices_loaded, 0);
}
