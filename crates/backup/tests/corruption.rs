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
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Arc;

use hugegraph_backup::{
    ArchiveFormatMode, ArchiveReader, ArchiveStore, ArchiveWriter, BackupCompression,
    LocalArchiveStore,
};
use hugegraph_common::{ErrorKind, RelPath};
use hugegraph_model::{SchemaSnapshot, Vertex, VertexId};

async fn write_plain_native(dir: &std::path::Path) {
    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(dir));
    let mut writer = ArchiveWriter::new(
        store,
        "snap-plain",
        "DEFAULT",
        "hugegraph",
        BackupCompression::None,
    );
    writer
        .write_vertex_shard(
            0,
            &[Vertex {
                id: VertexId::Int64(1),
                label: "person".to_owned(),
                properties: BTreeMap::new(),
            }],
        )
        .await
        .unwrap();
    writer.commit().await.unwrap();
}

#[tokio::test]
async fn future_format_version_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    write_plain_native(dir.path()).await;

    let manifest_path = dir.path().join("manifest.json");
    let text = std::fs::read_to_string(&manifest_path).unwrap();
    let patched = text.replace("\"format_version\": 1", "\"format_version\": 99");
    std::fs::write(&manifest_path, patched).unwrap();

    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(dir.path()));
    let err = ArchiveReader::open(store).await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Validation);
}

#[tokio::test]
async fn malformed_jsonl_line_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write_plain_native(dir.path()).await;

    let shard_rel = RelPath::parse("data/vertices/shard-0000.jsonl").unwrap();
    let shard_path = dir.path().join("data/vertices/shard-0000.jsonl");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&shard_path)
        .unwrap();
    file.write_all(b"{not json}\n").unwrap();

    // Update blake3 in manifest so codec error is reached after checksum check.
    let bytes = std::fs::read(&shard_path).unwrap();
    let digest = hugegraph_common::blake3_hex(&bytes);
    let manifest_path = dir.path().join("manifest.json");
    let text = std::fs::read_to_string(&manifest_path).unwrap();
    let mut val: serde_json::Value = serde_json::from_str(&text).unwrap();
    val["shards"][0]["blake3"] = serde_json::json!(digest);
    std::fs::write(&manifest_path, serde_json::to_vec_pretty(&val).unwrap()).unwrap();
    let _ = shard_rel;

    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(dir.path()));
    let reader = ArchiveReader::open(store).await.unwrap();
    assert!(reader.read_vertices().await.is_err());
}

#[tokio::test]
async fn java_archive_without_edges_yields_empty_edges() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("vertices0"),
        r#"{"vertices":[{"id":1,"label":"person","properties":{}}]}"#,
    )
    .unwrap();

    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(dir.path()));
    let reader = ArchiveReader::open(store).await.unwrap();
    assert_eq!(reader.mode(), ArchiveFormatMode::LegacyJava);
    assert_eq!(reader.read_vertices().await.unwrap().len(), 1);
    assert_eq!(reader.read_edges().await.unwrap().len(), 0);
}

#[tokio::test]
async fn truncated_java_gzip_shard_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let payload = serde_json::json!({
        "vertices": (0..200)
            .map(|id| serde_json::json!({"id": id, "label": "person", "properties": {}}))
            .collect::<Vec<_>>()
    })
    .to_string();

    let compressed = hugegraph_common::CompressionCodec::Gzip
        .compress(payload.as_bytes())
        .unwrap();
    std::fs::write(
        dir.path().join("vertices0"),
        &compressed[..compressed.len() / 2],
    )
    .unwrap();

    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(dir.path()));
    let reader = ArchiveReader::open(store).await.unwrap();
    assert!(reader.read_vertices().await.is_err());
}

#[tokio::test]
async fn legacy_java_writer_roundtrips_with_reader() {
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(dir.path()));
    let mut writer = ArchiveWriter::new(
        Arc::clone(&store),
        "snap-java",
        "DEFAULT",
        "hugegraph",
        BackupCompression::Gzip,
    )
    .with_format(ArchiveFormatMode::LegacyJava);

    writer
        .write_schema(&SchemaSnapshot::default())
        .await
        .unwrap();
    writer
        .write_vertex_shard(
            0,
            &[Vertex {
                id: VertexId::from("v1"),
                label: "person".to_owned(),
                properties: BTreeMap::new(),
            }],
        )
        .await
        .unwrap();
    writer.commit().await.unwrap();

    assert!(!dir.path().join("manifest.json").exists());
    assert!(dir.path().join("vertices0.zip").exists());

    let reader = ArchiveReader::open(store).await.unwrap();
    assert_eq!(reader.mode(), ArchiveFormatMode::LegacyJava);
    assert_eq!(reader.read_vertices().await.unwrap().len(), 1);
}
