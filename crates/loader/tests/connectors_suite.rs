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

#[cfg(feature = "parquet")]
#[tokio::test]
async fn parquet_source_reads_rows_and_resumes_cursor() {
    use std::sync::Arc;

    use arrow_array::{Int64Array, RecordBatch, StringArray};
    use arrow_schema::{DataType, Field, Schema};
    use futures::StreamExt;
    use hugegraph_loader::sources::parquet::ParquetSource;
    use hugegraph_loader::{CursorPosition, InputSource};
    use parquet::arrow::ArrowWriter;

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("persons.parquet");
    let schema = Arc::new(Schema::new(vec![
        Field::new("name", DataType::Utf8, false),
        Field::new("age", DataType::Int64, false),
    ]));
    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(StringArray::from(vec!["marko", "vadas"])),
            Arc::new(Int64Array::from(vec![29, 27])),
        ],
    )
    .unwrap();
    let file = std::fs::File::create(&path).unwrap();
    let mut writer = ArrowWriter::try_new(file, schema, None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();

    let src = ParquetSource::new("pq", &path);
    let units = src.discover().await.unwrap();
    assert_eq!(units.len(), 1);

    let mut stream = src.open_rows(&units[0], None).await.unwrap();
    let mut rows = Vec::new();
    while let Some(item) = stream.next().await {
        rows.push(item.unwrap());
    }
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0].fields.get("name").map(String::as_str),
        Some("marko")
    );
    assert_eq!(rows[1].fields.get("age").map(String::as_str), Some("27"));

    let mut resumed = src
        .open_rows(
            &units[0],
            Some(CursorPosition {
                line_number: 1,
                byte_offset: 0,
            }),
        )
        .await
        .unwrap();
    let second = resumed.next().await.unwrap().unwrap();
    assert_eq!(second.fields.get("name").map(String::as_str), Some("vadas"));
    assert!(resumed.next().await.is_none());
}

#[cfg(feature = "object-store")]
#[tokio::test]
async fn object_store_source_reads_csv_and_ndjson() {
    use std::sync::Arc;

    use futures::StreamExt;
    use hugegraph_loader::sources::object_store::ObjectStoreSource;
    use hugegraph_loader::{FileFormat, InputSource};
    use object_store::ObjectStore;
    use object_store::PutPayload;
    use object_store::memory::InMemory;
    use object_store::path::Path as ObjectPath;

    let store: Arc<dyn ObjectStore> = Arc::new(InMemory::new());
    store
        .put(
            &ObjectPath::from("data/persons.csv"),
            PutPayload::from_static(b"name,age\nmarko,29\nvadas,27\n"),
        )
        .await
        .unwrap();

    let src = ObjectStoreSource::new("obj", store, "data/persons.csv", FileFormat::Csv);
    let units = src.discover().await.unwrap();
    assert_eq!(units.len(), 1);
    let mut stream = src.open_rows(&units[0], None).await.unwrap();
    let mut names = Vec::new();
    while let Some(item) = stream.next().await {
        names.push(item.unwrap().fields["name"].clone());
    }
    assert_eq!(names, vec!["marko", "vadas"]);
}

#[cfg(feature = "object-store")]
#[tokio::test]
async fn webhdfs_source_reads_chunked_csv_via_wiremock() {
    use futures::StreamExt;
    use hugegraph_loader::InputSource;
    use hugegraph_loader::sources::webhdfs::WebHdfsSource;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/webhdfs/v1/data/persons.csv"))
        .respond_with(ResponseTemplate::new(200).set_body_string("name,age\nmarko,29\njosh,32\n"))
        .mount(&server)
        .await;

    let src = WebHdfsSource::new("hdfs", server.uri(), "/data/persons.csv").with_chunk_size(4096);
    let units = src.discover().await.unwrap();
    let mut stream = src.open_rows(&units[0], None).await.unwrap();
    let mut rows = Vec::new();
    while let Some(item) = stream.next().await {
        rows.push(item.unwrap());
    }
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].fields["name"], "josh");
}

#[cfg(feature = "script")]
#[test]
fn rhai_transform_normalizes_row_and_rejects_bad_syntax() {
    use std::collections::BTreeMap;

    use hugegraph_loader::source::RecordRow;
    use hugegraph_loader::{FieldTransform, RhaiTransform};

    let tx = RhaiTransform::compile(r#"row.name.trim(); row"#).unwrap();
    let mut row = RecordRow {
        unit_id: "u".to_owned(),
        line_number: 1,
        byte_offset: 0,
        fields: BTreeMap::from([("name".to_owned(), "  marko  ".to_owned())]),
        raw: String::new(),
    };
    tx.apply(&mut row).unwrap();
    assert_eq!(row.fields["name"], "marko");

    let bad = RhaiTransform::compile("let x = ;");
    assert!(bad.is_err());
}

#[cfg(feature = "jdbc-postgres")]
#[tokio::test]
async fn postgres_source_runs_against_live_server_when_env_set() {
    let Ok(dsn) = std::env::var("HUGEGRAPH_TEST_POSTGRES_DSN") else {
        eprintln!("HUGEGRAPH_TEST_POSTGRES_DSN not set, skipping");
        return;
    };
    use futures::StreamExt;
    use hugegraph_loader::InputSource;
    use hugegraph_loader::sources::postgres::PostgresSource;

    let src = PostgresSource::new("pg", dsn, "SELECT 'marko' AS name, 29::bigint AS age");
    let units = src.discover().await.unwrap();
    let mut stream = src.open_rows(&units[0], None).await.unwrap();
    let row = stream.next().await.unwrap().unwrap();
    assert_eq!(row.fields.get("name").map(String::as_str), Some("marko"));
}

#[cfg(feature = "jdbc-mysql")]
#[tokio::test]
async fn mysql_source_runs_against_live_server_when_env_set() {
    let Ok(dsn) = std::env::var("HUGEGRAPH_TEST_MYSQL_DSN") else {
        eprintln!("HUGEGRAPH_TEST_MYSQL_DSN not set, skipping");
        return;
    };
    use futures::StreamExt;
    use hugegraph_loader::InputSource;
    use hugegraph_loader::sources::mysql::MysqlSource;

    let src = MysqlSource::new("my", dsn, "SELECT 'marko' AS name");
    let units = src.discover().await.unwrap();
    let mut stream = src.open_rows(&units[0], None).await.unwrap();
    let row = stream.next().await.unwrap().unwrap();
    assert_eq!(row.fields.get("name").map(String::as_str), Some("marko"));
}

#[cfg(feature = "kafka")]
#[tokio::test]
async fn kafka_source_runs_against_live_broker_when_env_set() {
    let Ok(broker) = std::env::var("HUGEGRAPH_TEST_KAFKA_BROKER") else {
        eprintln!("HUGEGRAPH_TEST_KAFKA_BROKER not set, skipping");
        return;
    };
    use hugegraph_loader::InputSource;
    use hugegraph_loader::sources::kafka::KafkaSource;

    let src = KafkaSource::new("kf", vec![broker], "hugegraph-test", 0);
    let units = src.discover().await.unwrap();
    assert_eq!(units.len(), 1);
}

#[tokio::test]
async fn transforms_checkpoints_and_retry_failures_roundtrip() {
    use std::collections::BTreeMap;

    use hugegraph_client::Client;
    use hugegraph_loader::source::RecordRow;
    use hugegraph_loader::{
        FailureRecord, FailureWriter, FieldTransform, LoaderBuilder, NullNormalizeTransform,
        RegexExtractTransform, TrimTransform, ValueMapTransform, read_failure_records,
    };
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    let mut row = RecordRow {
        unit_id: "u1".to_owned(),
        line_number: 1,
        byte_offset: 0,
        fields: BTreeMap::from([
            ("code".to_owned(), "  id=42  ".to_owned()),
            ("role".to_owned(), "dev".to_owned()),
            ("empty".to_owned(), "NULL".to_owned()),
        ]),
        raw: String::new(),
    };
    TrimTransform.apply(&mut row).unwrap();
    RegexExtractTransform {
        field: "code".to_owned(),
        pattern: regex::Regex::new(r"id=(\d+)").unwrap(),
    }
    .apply(&mut row)
    .unwrap();
    assert_eq!(row.fields["code"], "42");

    ValueMapTransform {
        mapping: BTreeMap::from([(
            "role".to_owned(),
            BTreeMap::from([("dev".to_owned(), "engineer".to_owned())]),
        )]),
    }
    .apply(&mut row)
    .unwrap();
    assert_eq!(row.fields["role"], "engineer");

    NullNormalizeTransform {
        null_tokens: vec!["NULL".to_owned()],
    }
    .apply(&mut row)
    .unwrap();
    assert!(!row.fields.contains_key("empty"));

    let tmp = tempfile::tempdir().unwrap();
    let fail_path = tmp.path().join("failures.jsonl");
    {
        let mut writer = FailureWriter::create(&fail_path).await.unwrap();
        writer
            .write_record(&FailureRecord {
                unit_id: "u1".to_owned(),
                line: 1,
                kind: "vertex".to_owned(),
                status: Some(500),
                error: "transient".to_owned(),
                raw: json!({"label": "person", "properties": {"name": "marko"}}).to_string(),
            })
            .await
            .unwrap();
        writer.flush().await.unwrap();
    }
    let records = read_failure_records(&fail_path).unwrap();
    assert_eq!(records.len(), 1);

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/vertices/batch"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!(["1:marko"])))
        .mount(&server)
        .await;
    let client = Client::builder(server.uri()).build().unwrap();
    let report = LoaderBuilder::retry_failures(&client, &fail_path, 10)
        .await
        .unwrap();
    assert_eq!(report.vertices_loaded, 1);
}

#[tokio::test]
async fn checkpoint_mapping_formats_and_edge_loading_roundtrip() {
    use hugegraph_client::Client;
    use hugegraph_loader::{
        CheckpointData, CheckpointStore, FileCheckpointStore, LoadMapping, LoaderBuilder,
    };
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    let tmp = tempfile::tempdir().unwrap();
    let ckpt_path = tmp.path().join("ckpt.json");
    let store = FileCheckpointStore::new(&ckpt_path);
    let empty = store.load().await.unwrap();
    assert!(empty.units.is_empty());

    let mut data = CheckpointData::default();
    data.units.insert(
        "u1".to_owned(),
        hugegraph_loader::checkpoint::UnitProgress {
            completed: true,
            committed_line: 2,
            committed_byte_offset: 16,
            ..Default::default()
        },
    );
    store.save(&data).await.unwrap();
    let loaded = store.load().await.unwrap();
    assert!(loaded.units["u1"].completed);

    let tsv = tmp.path().join("persons.tsv");
    std::fs::write(&tsv, "name\tage\nmarko\t29\nvadas\t27\n").unwrap();
    let edges_json = tmp.path().join("knows.jsonl");
    std::fs::write(
        &edges_json,
        "{\"src\":\"marko\",\"dst\":\"vadas\",\"weight\":0.5}\n",
    )
    .unwrap();

    let toml_path = tmp.path().join("mapping.toml");
    std::fs::write(
        &toml_path,
        format!(
            "[[sources]]\nid = \"p\"\nkind = \"file\"\npath = \"{}\"\nformat = \"csv\"\ndelimiter = \"\\t\"\n\n\
             [[sources]]\nid = \"k\"\nkind = \"file\"\npath = \"{}\"\nformat = \"ndjson\"\n\n\
             [[vertices]]\nsource = \"p\"\nlabel = \"person\"\nid_field = \"name\"\n\n\
             [[edges]]\nsource = \"k\"\nlabel = \"knows\"\nsource_field = \"src\"\nsource_label = \"person\"\ntarget_field = \"dst\"\ntarget_label = \"person\"\n",
            tsv.display().to_string().replace('\\', "/"),
            edges_json.display().to_string().replace('\\', "/"),
        ),
    )
    .unwrap();
    let mapping = LoadMapping::from_file(&toml_path).unwrap();
    assert_eq!(mapping.vertices.len(), 1);
    assert_eq!(mapping.edges.len(), 1);

    let v2_path = tmp.path().join("legacy.json");
    std::fs::write(
        &v2_path,
        json!({
            "version": "2.0",
            "structs": [{
                "id": "1",
                "input": { "type": "file", "path": tsv.display().to_string(), "format": "TEXT", "delimiter": "\t", "header": ["name", "age"] },
                "vertices": [{ "label": "person", "id": "name" }],
                "edges": []
            }]
        })
        .to_string(),
    )
    .unwrap();
    let legacy = LoadMapping::from_file(&v2_path).unwrap();
    assert_eq!(legacy.vertices.len(), 1);

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/vertices/batch"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!(["1:marko", "1:vadas"])))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/graphs/hugegraph/graph/edges/batch"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!(["e1"])))
        .mount(&server)
        .await;

    let client = Client::builder(server.uri()).build().unwrap();
    let seen_events = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen_clone = std::sync::Arc::clone(&seen_events);
    let cfg = hugegraph_loader::LoaderConfig {
        batch_size: 1,
        workers: 2,
        failure_path: Some(tmp.path().join("load_fail.jsonl")),
        ..Default::default()
    };
    let report = LoaderBuilder::new(client.clone(), mapping)
        .with_config(cfg)
        .on_progress(std::sync::Arc::new(move |_| {
            seen_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }))
        .with_checkpoint_store(std::sync::Arc::new(FileCheckpointStore::new(
            tmp.path().join("run_ckpt.json"),
        )))
        .run(tokio_util::sync::CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(report.vertices_loaded, 2);
    assert_eq!(report.edges_loaded, 1);
    assert!(seen_events.load(std::sync::atomic::Ordering::SeqCst) >= 1);

    let edge_fail = tmp.path().join("edge_fail.jsonl");
    {
        let mut fw = hugegraph_loader::FailureWriter::create(&edge_fail)
            .await
            .unwrap();
        fw.write_record(&hugegraph_loader::FailureRecord {
            unit_id: "u1".to_owned(),
            line: 1,
            kind: "edge".to_owned(),
            status: Some(500),
            error: "transient".to_owned(),
            raw: json!({
                "label": "knows",
                "outV": "1:marko",
                "inV": "1:vadas",
                "outVLabel": "person",
                "inVLabel": "person",
                "properties": {}
            })
            .to_string(),
        })
        .await
        .unwrap();
        fw.flush().await.unwrap();
    }
    let edge_rep = LoaderBuilder::retry_failures(&client, &edge_fail, 5)
        .await
        .unwrap();
    assert_eq!(edge_rep.edges_loaded, 1);

    assert!(LoadMapping::from_toml_str("not valid = = toml").is_err());
    assert!(LoadMapping::from_legacy_json_str("{bad").is_err());

    let legacy_with_edges = LoadMapping::from_legacy_json_str(
        &json!({
            "version": "2.0",
            "structs": [{
                "id": "1",
                "input": { "type": "file", "path": tsv.display().to_string(), "format": "CSV" },
                "vertices": [{ "label": "person", "id": "name", "field_mapping": {"name": "n"}, "ignored": ["tmp"], "selected": ["name"], "null_values": ["NULL"] }],
                "edges": [{ "label": "knows", "source": ["src"], "target": ["dst"], "source_label": "person", "target_label": "person" }]
            }]
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(legacy_with_edges.edges.len(), 1);
}

#[tokio::test]
async fn offline_postgres_mysql_kafka_sources_cover_discover_and_connect_error() {
    use hugegraph_loader::InputSource;
    let wait = std::time::Duration::from_millis(200);

    #[cfg(feature = "jdbc-postgres")]
    {
        use hugegraph_loader::sources::postgres::PostgresSource;
        let pg = PostgresSource::new("pg", "postgres://u:p@127.0.0.1:1/db", "SELECT 1");
        assert_eq!(pg.id, "pg");
        let units = pg.discover().await.unwrap();
        assert_eq!(units.len(), 1);
        if let Ok(res) = tokio::time::timeout(wait, pg.open_rows(&units[0], None)).await {
            assert!(res.is_err());
        }
    }

    #[cfg(feature = "jdbc-mysql")]
    {
        use hugegraph_loader::sources::mysql::MysqlSource;
        let my = MysqlSource::new("my", "mysql://u:p@127.0.0.1:1/db", "SELECT 1");
        assert_eq!(my.id, "my");
        let units = my.discover().await.unwrap();
        assert_eq!(units.len(), 1);
        if let Ok(res) = tokio::time::timeout(wait, my.open_rows(&units[0], None)).await {
            assert!(res.is_err());
        }
    }

    #[cfg(feature = "kafka")]
    {
        use hugegraph_loader::sources::kafka::KafkaSource;
        let kf = KafkaSource::new("kf", vec!["127.0.0.1:1".to_owned()], "test-topic", 0);
        assert_eq!(kf.id, "kf");
        let units = kf.discover().await.unwrap();
        assert_eq!(units.len(), 1);
        if let Ok(res) = tokio::time::timeout(wait, kf.open_rows(&units[0], None)).await {
            assert!(res.is_err());
        }
    }
}

#[tokio::test]
async fn line_framer_edge_cases_and_corrupted_checkpoint() {
    use hugegraph_loader::{CheckpointStore, FileCheckpointStore, LineFramer};

    assert!(LineFramer::with_chunk_size(&b""[..], 0, 4).is_err());

    let mut framer = LineFramer::with_chunk_size(&b"abc\r\ndef\rghi"[..], 16, 2).unwrap();
    assert_eq!(framer.next_line().await.unwrap().unwrap().text, "abc");
    assert_eq!(framer.next_line().await.unwrap().unwrap().text, "def");
    assert_eq!(framer.next_line().await.unwrap().unwrap().text, "ghi");
    assert!(framer.next_line().await.unwrap().is_none());

    let mut small = LineFramer::new(&b"12345\n"[..], 4).unwrap();
    assert!(small.next_line().await.is_err());

    let tmp = tempfile::tempdir().unwrap();
    let bad_ckpt = tmp.path().join("bad_ckpt.json");
    std::fs::write(&bad_ckpt, "{invalid json").unwrap();
    let store = FileCheckpointStore::new(&bad_ckpt);
    assert!(store.load().await.is_err());
}
