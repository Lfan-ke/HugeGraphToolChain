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

#[cfg(feature = "zstd")]
#[tokio::test]
async fn zstd_archive_roundtrips_vertices_and_manifest() {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use hugegraph_backup::{
        ArchiveFormatMode, ArchiveReader, ArchiveStore, ArchiveWriter, BackupCompression,
        LocalArchiveStore,
    };
    use hugegraph_model::{Vertex, VertexId};

    let tmp = tempfile::tempdir().unwrap();
    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(tmp.path().to_path_buf()));
    let mut writer = ArchiveWriter::new(
        store.clone(),
        "snap-zstd",
        "DEFAULT",
        "hugegraph",
        BackupCompression::Zstd,
    )
    .with_format(ArchiveFormatMode::NativeV1);

    writer
        .write_vertex_shard(
            0,
            &[Vertex {
                id: VertexId::String("1:marko".to_owned()),
                label: "person".to_owned(),
                properties: BTreeMap::from([("name".to_owned(), serde_json::json!("marko"))]),
            }],
        )
        .await
        .unwrap();

    let manifest = writer.commit().await.unwrap();
    assert_eq!(manifest.compression, BackupCompression::Zstd);

    let reader = ArchiveReader::open(store).await.unwrap();
    assert_eq!(
        reader.manifest().unwrap().compression,
        BackupCompression::Zstd
    );
    let restored = reader.read_vertices().await.unwrap();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].id, VertexId::String("1:marko".to_owned()));
}

#[cfg(feature = "object-store")]
#[tokio::test]
async fn object_store_archive_writes_lists_reads_and_streams() {
    use std::sync::Arc;

    use hugegraph_backup::{ArchiveStore, ObjectStoreArchive};
    use hugegraph_common::RelPath;
    use object_store::memory::InMemory;

    let mem: Arc<dyn object_store::ObjectStore> = Arc::new(InMemory::new());
    let archive = ObjectStoreArchive::new(mem, "backups/snap-1");

    let rel = RelPath::parse("manifest.json").unwrap();
    archive.write_part(&rel, b"{\"ok\":true}").await.unwrap();
    assert!(archive.exists(&rel).await.unwrap());

    let listed = archive.list_parts(None).await.unwrap();
    assert_eq!(listed.len(), 1);

    let data = archive.read_part(&rel).await.unwrap();
    assert_eq!(data, b"{\"ok\":true}");

    let mut reader = archive.open_reader(&rel).await.unwrap();
    let mut streamed = Vec::new();
    tokio::io::AsyncReadExt::read_to_end(&mut reader, &mut streamed)
        .await
        .unwrap();
    assert_eq!(streamed, b"{\"ok\":true}");
}

#[test]
fn dump_formatters_write_json_jsonl_and_kg_records() {
    use std::collections::BTreeMap;

    use hugegraph_backup::{DumpFormatter, JsonFormatter, JsonlFormatter, KgDumpFormatter};
    use hugegraph_model::{Edge, EdgeId, Vertex, VertexId};

    let vertices = vec![Vertex {
        id: VertexId::String("1:marko".to_owned()),
        label: "person".to_owned(),
        properties: BTreeMap::from([("name".to_owned(), serde_json::json!("marko"))]),
    }];
    let edges = vec![Edge {
        id: EdgeId::new("e1"),
        label: "knows".to_owned(),
        in_v: VertexId::String("1:vadas".to_owned()),
        in_v_label: "person".to_owned(),
        out_v: VertexId::String("1:marko".to_owned()),
        out_v_label: "person".to_owned(),
        properties: BTreeMap::new(),
    }];

    for fmt in [
        &JsonFormatter as &dyn DumpFormatter,
        &JsonlFormatter,
        &KgDumpFormatter,
    ] {
        let v_bytes = fmt.format_vertices(&vertices).unwrap();
        let e_bytes = fmt.format_edges(&edges).unwrap();
        assert!(!v_bytes.is_empty());
        assert!(!e_bytes.is_empty());
    }
}

#[tokio::test]
async fn legacy_java_writer_and_incremental_chain_roundtrip() {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use hugegraph_backup::{
        ArchiveFormatMode, ArchiveReader, ArchiveStore, ArchiveWriter, BackupCompression,
        LocalArchiveStore, resolve_snapshot_chain,
    };
    use hugegraph_model::{Edge, EdgeId, PropertyKey, SchemaSnapshot, Vertex, VertexId};

    let tmp = tempfile::tempdir().unwrap();
    let s1: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(tmp.path().join("s1")));
    let s2: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(tmp.path().join("s2")));

    let mut w1 = ArchiveWriter::new(
        Arc::clone(&s1),
        "s1",
        "DEFAULT",
        "hugegraph",
        BackupCompression::Gzip,
    )
    .with_format(ArchiveFormatMode::LegacyJava);
    let pk: PropertyKey = serde_json::from_value(serde_json::json!({
        "name": "name",
        "data_type": "TEXT",
        "cardinality": "SINGLE"
    }))
    .unwrap();
    w1.write_schema(&SchemaSnapshot {
        propertykeys: vec![pk],
        vertexlabels: vec![],
        edgelabels: vec![],
        indexlabels: vec![],
    })
    .await
    .unwrap();
    let v = Vertex {
        id: VertexId::String("1:marko".to_owned()),
        label: "person".to_owned(),
        properties: BTreeMap::from([("name".to_owned(), serde_json::json!("marko"))]),
    };
    let e = Edge {
        id: EdgeId::new("e1"),
        label: "knows".to_owned(),
        in_v: VertexId::String("1:vadas".to_owned()),
        in_v_label: "person".to_owned(),
        out_v: VertexId::String("1:marko".to_owned()),
        out_v_label: "person".to_owned(),
        properties: BTreeMap::new(),
    };
    w1.write_vertex_shard(0, std::slice::from_ref(&v))
        .await
        .unwrap();
    w1.write_edge_shard(0, std::slice::from_ref(&e))
        .await
        .unwrap();
    w1.commit().await.unwrap();

    let r1 = ArchiveReader::open(Arc::clone(&s1)).await.unwrap();
    assert_eq!(r1.read_schema().await.unwrap().propertykeys.len(), 1);
    assert_eq!(r1.read_vertices().await.unwrap().len(), 1);
    assert_eq!(r1.read_edges().await.unwrap().len(), 1);

    let mut w2 = ArchiveWriter::new(
        Arc::clone(&s2),
        "s2",
        "DEFAULT",
        "hugegraph",
        BackupCompression::None,
    )
    .with_parent_snapshot("s1");
    w2.write_vertex_shard(0, &[v]).await.unwrap();
    w2.commit().await.unwrap();

    let chain = resolve_snapshot_chain(&[Arc::clone(&s1), s2])
        .await
        .unwrap();
    assert_eq!(chain.len(), 2);

    let all_parts = s1.list_parts(None).await.unwrap();
    assert!(!all_parts.is_empty());
    let first = &all_parts[0];
    assert!(s1.exists(first).await.unwrap());
    let mut rd = s1.open_reader(first).await.unwrap();
    let mut raw = Vec::new();
    tokio::io::AsyncReadExt::read_to_end(&mut rd, &mut raw)
        .await
        .unwrap();
    assert!(!raw.is_empty());

    let missing = hugegraph_common::RelPath::parse("does_not_exist.bin").unwrap();
    assert!(!s1.exists(&missing).await.unwrap());
    assert!(s1.read_part(&missing).await.is_err());
    assert!(s1.open_reader(&missing).await.is_err());
}
