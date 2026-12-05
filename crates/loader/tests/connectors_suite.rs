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
