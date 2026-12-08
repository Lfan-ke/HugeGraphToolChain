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
    BatchOutcome, Blake3HashTransform, BoxFuture, CheckpointData, CheckpointStore,
    ConditionalMapTransform, CsvDecoder, DateNormalizeTransform, DecodeStatus, FieldTransform,
    FileCheckpointStore, FileFormat, GraphMutation, JsonDecoder, LoadMapping, LoaderBuilder,
    LoaderConfig, RecordDecoder, RecordRow, RowBuf, SinkBackend, SourceSpec, TextDecoder,
    VertexMapping, lookup_source_plugin,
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

#[tokio::test]
async fn loader_builtin_transforms_plugin_lookup_and_keyed_checkpoint() {
    let mut row = RecordRow {
        unit_id: "u1".to_owned(),
        line_number: 1,
        byte_offset: 0,
        raw: String::new(),
        fields: std::collections::BTreeMap::from([
            ("created".to_owned(), "2026/12/08 09:30:00".to_owned()),
            ("role".to_owned(), "admin".to_owned()),
            ("name".to_owned(), "alice".to_owned()),
        ]),
    };

    DateNormalizeTransform {
        field: "created".to_owned(),
    }
    .apply(&mut row)
    .unwrap();
    assert_eq!(row.fields["created"], "2026-12-08T09:30:00Z");

    let mut bad_row = row.clone();
    bad_row
        .fields
        .insert("created".to_owned(), "2026-13-40".to_owned());
    assert!(
        DateNormalizeTransform {
            field: "created".to_owned(),
        }
        .apply(&mut bad_row)
        .is_err()
    );

    ConditionalMapTransform {
        condition_field: "role".to_owned(),
        equals: "admin".to_owned(),
        target_field: "tier".to_owned(),
        value: "privileged".to_owned(),
    }
    .apply(&mut row)
    .unwrap();
    assert_eq!(row.fields["tier"], "privileged");

    Blake3HashTransform {
        source_fields: vec!["name".to_owned(), "role".to_owned()],
        target_field: "digest".to_owned(),
        separator: ":".to_owned(),
    }
    .apply(&mut row)
    .unwrap();
    assert_eq!(
        row.fields["digest"],
        hugegraph_common::blake3_hex(b"alice:admin")
    );

    assert!(lookup_source_plugin("nonexistent").is_none());
    #[cfg(feature = "parquet")]
    {
        let dec = hugegraph_loader::ParquetDecoder;
        let mut rbuf = RowBuf::default();
        assert!(dec.decode_frame(b"not-parquet", &mut rbuf).is_err());
    }

    let dir = tempfile::tempdir().unwrap();
    let ckpt_path = dir.path().join("ckpt.json");
    let store = FileCheckpointStore::new(&ckpt_path);
    assert!(store.load_key("job1").await.unwrap().is_none());
    let mut data = CheckpointData::default();
    data.units.insert("u1".to_owned(), Default::default());
    store.save_atomic("job1", &data).await.unwrap();
    assert_eq!(
        store.load_key("job1").await.unwrap().unwrap().units.len(),
        1
    );
}
