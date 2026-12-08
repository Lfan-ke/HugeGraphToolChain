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

use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use hugegraph_client::Client;
use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_loader::{
    BatchOutcome, BoxFuture, CsvDecoder, DecodeStatus, FileFormat, GraphMutation, JsonDecoder,
    LoadMapping, LoaderBuilder, LoaderConfig, RecordDecoder, RecordRow, RowBuf, SinkBackend,
    SourceSpec, TextDecoder, VertexMapping,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Debug, Default)]
struct RecordingSink {
    written_ids: Mutex<Vec<String>>,
}

impl SinkBackend for RecordingSink {
    fn write_batch<'a>(
        &'a self,
        batch: &'a [GraphMutation],
    ) -> BoxFuture<'a, Result<BatchOutcome>> {
        Box::pin(async move {
            let mut ids = Vec::new();
            for item in batch {
                if let GraphMutation::Vertex(v) = item {
                    let is_poison = v
                        .properties
                        .get("name")
                        .and_then(|val| val.as_str())
                        .is_some_and(|s| s == "POISON");
                    if is_poison {
                        return Err(Error::new(ErrorKind::Validation, "poison vertex rejected")
                            .with_status(400));
                    }
                    if let Some(id) = &v.id {
                        ids.push(format!("{id:?}"));
                    }
                }
            }
            self.written_ids
                .lock()
                .expect("recording lock")
                .extend(ids.clone());
            Ok(BatchOutcome {
                vertices_written: batch.len(),
                edges_written: 0,
            })
        })
    }
}

#[test]
fn decoders_and_zero_copy_row_buf_behave_as_specified() {
    let csv = CsvDecoder::new(Vec::new());
    let mut row = RowBuf::default();
    assert_eq!(
        csv.decode_frame(b"id,name\n", &mut row).unwrap(),
        DecodeStatus::HeaderConsumed
    );
    assert_eq!(
        csv.decode_frame(b"1,alice\n", &mut row).unwrap(),
        DecodeStatus::Decoded
    );
    assert_eq!(row.get("id"), Some("1"));
    assert_eq!(row.get("name"), Some("alice"));

    let json_dec = JsonDecoder;
    assert_eq!(
        json_dec
            .decode_frame(br#"{"id":"2","age":30}"#, &mut row)
            .unwrap(),
        DecodeStatus::Decoded
    );
    assert_eq!(row.get("age"), Some("30"));
    assert_eq!(
        json_dec.decode_frame(b"   ", &mut row).unwrap(),
        DecodeStatus::Skipped
    );

    let text_dec = TextDecoder::new("|", vec!["id".to_owned(), "city".to_owned()]);
    assert_eq!(
        text_dec.decode_frame(b"3|tokyo\n", &mut row).unwrap(),
        DecodeStatus::Decoded
    );
    assert!(matches!(row.get_mut("city"), Some(Cow::Borrowed("tokyo"))));
    row.set("city", "osaka");
    assert_eq!(row.get("city"), Some("osaka"));
    assert!(row.remove("id"));
    assert_eq!(row.len(), 1);
    assert!(!row.is_empty());
}

#[tokio::test]
async fn loader_builder_supports_closure_transform_and_custom_sink_with_bisection() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/graphs/hugegraph/schema/propertykeys"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "propertykeys": []
        })))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri())
        .graph("hugegraph")
        .build()
        .unwrap();

    let dir = tempfile::tempdir().unwrap();
    let input_path = dir.path().join("persons.csv");
    std::fs::write(&input_path, "id,name\n1,alice\n2,POISON\n3,bob\n").unwrap();
    let failure_path = dir.path().join("failures.jsonl");

    let mapping = LoadMapping {
        sources: vec![SourceSpec {
            id: "s1".to_owned(),
            kind: "file".to_owned(),
            path: input_path.display().to_string(),
            format: FileFormat::Csv,
            header: Vec::new(),
            skipped_regex: None,
        }],
        vertices: vec![VertexMapping {
            label: "person".to_owned(),
            source: "s1".to_owned(),
            id_field: Some("id".to_owned()),
            ..VertexMapping::default()
        }],
        edges: Vec::new(),
    };

    let sink = Arc::new(RecordingSink::default());
    let cfg = LoaderConfig {
        batch_size: 10,
        failure_path: Some(failure_path.clone()),
        ..LoaderConfig::default()
    };

    let report = LoaderBuilder::new(client, mapping)
        .with_config(cfg)
        .register_transform(Arc::new(|row: &mut RecordRow| {
            if let Some(name) = row.fields.get_mut("name") {
                *name = name.trim().to_owned();
            }
            Ok(())
        }))
        .with_sink(Arc::clone(&sink) as Arc<dyn SinkBackend>)
        .run(CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(report.vertices_loaded, 2);
    assert_eq!(report.failures, 1);
    let recorded = sink.written_ids.lock().unwrap();
    assert_eq!(recorded.len(), 2);
    let fail_text = std::fs::read_to_string(&failure_path).unwrap();
    assert!(fail_text.contains("POISON"));
}
