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

use std::collections::BTreeMap;
use std::sync::Arc;

use hugegraph_backup::{
    ArchiveFormatMode, ArchiveReader, ArchiveStore, ArchiveWriter, BackupCompression,
    DumpFormatter, JsonFormatter, JsonlFormatter, KgDumpFormatter, LocalArchiveStore,
};
use hugegraph_common::{ErrorKind, RelPath};
use hugegraph_model::{Edge, EdgeId, PropertyKey, SchemaSnapshot, Vertex, VertexId};

#[tokio::test]
async fn native_gzip_archive_roundtrip_and_blake3_tamper_detection() {
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(dir.path()));

    let mut writer = ArchiveWriter::new(
        Arc::clone(&store),
        "snap-1",
        "DEFAULT",
        "hugegraph",
        BackupCompression::Gzip,
    );
    let schema = SchemaSnapshot {
        propertykeys: vec![PropertyKey {
            name: "name".to_owned(),
            data_type: Default::default(),
            cardinality: Default::default(),
            aggregate_type: Default::default(),
            write_type: Default::default(),
            user_data: BTreeMap::new(),
        }],
        ..SchemaSnapshot::default()
    };
    writer.write_schema(&schema).await.unwrap();

    let v = Vertex {
        id: VertexId::from("v1"),
        label: "person".to_owned(),
        properties: BTreeMap::new(),
    };
    let e = Edge {
        id: EdgeId::new("e1"),
        label: "knows".to_owned(),
        out_v: VertexId::from("v1"),
        in_v: VertexId::from("v2"),
        out_v_label: "person".to_owned(),
        in_v_label: "person".to_owned(),
        properties: BTreeMap::new(),
    };
    writer
        .write_vertex_shard(0, std::slice::from_ref(&v))
        .await
        .unwrap();
    writer
        .write_edge_shard(0, std::slice::from_ref(&e))
        .await
        .unwrap();
    writer.commit().await.unwrap();

    let reader = ArchiveReader::open(Arc::clone(&store)).await.unwrap();
    assert_eq!(reader.mode(), ArchiveFormatMode::NativeV1);
    assert_eq!(reader.read_schema().await.unwrap().propertykeys.len(), 1);
    assert_eq!(reader.read_vertices().await.unwrap(), vec![v]);
    assert_eq!(reader.read_edges().await.unwrap(), vec![e]);

    let tampered = RelPath::parse("data/vertices/shard-0000.jsonl.gz").unwrap();
    store.write_part(&tampered, b"corrupted").await.unwrap();
    let err = reader.read_vertices().await.unwrap_err();
    assert_eq!(err.kind, ErrorKind::Validation);
}

#[tokio::test]
async fn legacy_java_backup_directory_auto_detected_and_formatters_work() {
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(dir.path()));

    let legacy_v = RelPath::parse("vertex_0").unwrap();
    store
        .write_part(
            &legacy_v,
            br#"[{"id":"1","label":"person","properties":{}}]"#,
        )
        .await
        .unwrap();

    let reader = ArchiveReader::open(store).await.unwrap();
    assert_eq!(reader.mode(), ArchiveFormatMode::LegacyJava);
    let vertices = reader.read_vertices().await.unwrap();
    assert_eq!(vertices.len(), 1);

    assert!(!JsonFormatter.format_vertices(&vertices).unwrap().is_empty());
    assert!(
        !JsonlFormatter
            .format_vertices(&vertices)
            .unwrap()
            .is_empty()
    );
    assert!(
        !KgDumpFormatter
            .format_vertices(&vertices)
            .unwrap()
            .is_empty()
    );

    let sample_edge = Edge {
        id: EdgeId::new("e1"),
        label: "knows".to_owned(),
        out_v: VertexId::from("v1"),
        in_v: VertexId::from("v2"),
        out_v_label: "person".to_owned(),
        in_v_label: "person".to_owned(),
        properties: BTreeMap::new(),
    };
    for fmt in [
        &JsonFormatter as &dyn DumpFormatter,
        &JsonlFormatter as &dyn DumpFormatter,
        &KgDumpFormatter as &dyn DumpFormatter,
    ] {
        let mut v_buf = Vec::new();
        fmt.format_vertex(&vertices[0], &mut v_buf).unwrap();
        assert!(!v_buf.is_empty());

        let mut e_buf = Vec::new();
        fmt.format_edge(&sample_edge, &mut e_buf).unwrap();
        assert!(!e_buf.is_empty());
    }
}

#[tokio::test]
async fn auth_bundle_and_incremental_parent_snapshot_roundtrip() {
    use hugegraph_backup::{AuthBackupBundle, resolve_snapshot_chain};
    use hugegraph_model::{AuthGroup, AuthUser};

    let base_dir = tempfile::tempdir().unwrap();
    let inc_dir = tempfile::tempdir().unwrap();
    let base_store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(base_dir.path()));
    let inc_store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(inc_dir.path()));

    let w1 = ArchiveWriter::new(
        Arc::clone(&base_store),
        "snap-001",
        "DEFAULT",
        "hugegraph",
        BackupCompression::None,
    );
    w1.write_auth(&AuthBackupBundle {
        users: vec![AuthUser {
            id: None,
            user_name: "alice".to_owned(),
            user_email: None,
            user_phone: None,
            user_avatar: None,
        }],
        groups: vec![AuthGroup {
            id: None,
            group_name: "admins".to_owned(),
            group_description: None,
        }],
        ..AuthBackupBundle::default()
    })
    .await
    .unwrap();
    w1.commit().await.unwrap();

    let w2 = ArchiveWriter::new(
        Arc::clone(&inc_store),
        "snap-002",
        "DEFAULT",
        "hugegraph",
        BackupCompression::None,
    )
    .with_parent_snapshot("snap-001");
    w2.commit().await.unwrap();

    let chain = resolve_snapshot_chain(&[base_store, inc_store])
        .await
        .unwrap();
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0].read_auth().await.unwrap().users.len(), 1);
    assert_eq!(
        chain[1].manifest().unwrap().parent_snapshot_id.as_deref(),
        Some("snap-001")
    );
}
