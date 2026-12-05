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
