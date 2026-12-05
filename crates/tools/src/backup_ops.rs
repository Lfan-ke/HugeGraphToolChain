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

use std::path::PathBuf;
use std::sync::Arc;

use futures::StreamExt;
use hugegraph_backup::{
    ArchiveFormatMode, ArchiveReader, ArchiveStore, ArchiveWriter, AuthBackupBundle,
    AuthRestoreConflictStrategy, BackupCompression, DumpFormatter, LocalArchiveStore,
};
use hugegraph_client::Client;
use hugegraph_client::graph::{EdgeQuery, VertexQuery};
use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_model::{NewEdge, NewVertex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct BackupRequest {
    pub directory: PathBuf,
    pub snapshot_id: String,
    pub compression: BackupCompression,
    pub shard_size: usize,
    pub include_schema: bool,
    pub include_vertices: bool,
    pub include_edges: bool,
    pub layout: ArchiveFormatMode,
    pub parent_snapshot_id: Option<String>,
    pub retention: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupSummary {
    pub snapshot_id: String,
    pub vertices: usize,
    pub edges: usize,
    pub shards: usize,
}

#[derive(Debug, Clone)]
pub struct RestoreRequest {
    pub directory: PathBuf,
    pub include_schema: bool,
    pub include_vertices: bool,
    pub include_edges: bool,
    pub batch_size: usize,
    pub clean: bool,
    pub retry: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreSummary {
    pub vertices: usize,
    pub edges: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct BackupOps<'a> {
    pub client: &'a Client,
}

impl<'a> BackupOps<'a> {
    pub async fn backup(&self, req: &BackupRequest) -> Result<BackupSummary> {
        let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(&req.directory));
        let graphspace = self
            .client
            .resolver()
            .graphspace
            .as_deref()
            .unwrap_or("DEFAULT");
        let graph = &self.client.resolver().graph;

        let mut writer =
            ArchiveWriter::new(store, &req.snapshot_id, graphspace, graph, req.compression)
                .with_format(req.layout);
        if let Some(parent) = &req.parent_snapshot_id {
            writer = writer.with_parent_snapshot(parent);
        }

        if req.include_schema {
            let schema = self.client.schema().snapshot().await?;
            writer.write_schema(&schema).await?;
        }

        let mut total_v = 0usize;
        let mut total_e = 0usize;
        let shard_size = req.shard_size.max(1);

        if req.include_vertices {
            let mut stream = self.client.graph().vertices_stream(VertexQuery::default());
            let mut shard_idx = 0usize;
            let mut buf = Vec::new();
            while let Some(v) = stream.next().await {
                buf.push(v?);
                if buf.len() >= shard_size {
                    total_v += buf.len();
                    writer.write_vertex_shard(shard_idx, &buf).await?;
                    buf.clear();
                    shard_idx += 1;
                }
            }
            if !buf.is_empty() {
                total_v += buf.len();
                writer.write_vertex_shard(shard_idx, &buf).await?;
            }
        }

        if req.include_edges {
            let mut stream = self.client.graph().edges_stream(EdgeQuery::default());
            let mut shard_idx = 0usize;
            let mut buf = Vec::new();
            while let Some(e) = stream.next().await {
                buf.push(e?);
                if buf.len() >= shard_size {
                    total_e += buf.len();
                    writer.write_edge_shard(shard_idx, &buf).await?;
                    buf.clear();
                    shard_idx += 1;
                }
            }
            if !buf.is_empty() {
                total_e += buf.len();
                writer.write_edge_shard(shard_idx, &buf).await?;
            }
        }

        let manifest = writer.commit().await?;
        if let Some(keep) = req.retention
            && keep > 0
            && let Some(parent_dir) = req.directory.parent()
            && let Ok(entries) = std::fs::read_dir(parent_dir)
        {
            let mut snaps: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.join("manifest.json").exists())
                .collect();
            snaps.sort();
            while snaps.len() > keep {
                let oldest = snaps.remove(0);
                if oldest != req.directory {
                    let _ = std::fs::remove_dir_all(oldest);
                }
            }
        }
        Ok(BackupSummary {
            snapshot_id: manifest.snapshot_id,
            vertices: total_v,
            edges: total_e,
            shards: manifest.shards.len(),
        })
    }

    pub async fn restore(&self, req: &RestoreRequest) -> Result<RestoreSummary> {
        if req.clean {
            let graph = &self.client.resolver().graph;
            self.client
                .graphs()
                .clear(graph, "I'm sure to delete all data")
                .await?;
        }
        let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(&req.directory));
        let reader = ArchiveReader::open(store).await?;

        if req.include_schema {
            let snap = reader.read_schema().await?;
            let spec = hugegraph_model::SchemaSpec {
                property_keys: snap.propertykeys,
                vertex_labels: snap.vertexlabels,
                edge_labels: snap.edgelabels,
                index_labels: snap.indexlabels,
            };
            self.client.schema().apply(&spec).await?;
        }

        let batch = req.batch_size.max(1);
        let mut restored_v = 0usize;
        let mut restored_e = 0usize;

        if req.include_vertices {
            let vertices = reader.read_vertices().await?;
            for chunk in vertices.chunks(batch) {
                let payload: Vec<NewVertex> = chunk
                    .iter()
                    .map(|v| NewVertex {
                        id: Some(v.id.clone()),
                        label: v.label.clone(),
                        properties: v.properties.clone(),
                    })
                    .collect();
                self.client.graph().create_vertices(&payload).await?;
                restored_v += payload.len();
            }
        }

        if req.include_edges {
            let edges = reader.read_edges().await?;
            for chunk in edges.chunks(batch) {
                let payload: Vec<NewEdge> = chunk
                    .iter()
                    .map(|e| NewEdge {
                        label: e.label.clone(),
                        out_v: e.out_v.clone(),
                        in_v: e.in_v.clone(),
                        out_v_label: e.out_v_label.clone(),
                        in_v_label: e.in_v_label.clone(),
                        properties: e.properties.clone(),
                    })
                    .collect();
                self.client.graph().create_edges(&payload).await?;
                restored_e += payload.len();
            }
        }

        Ok(RestoreSummary {
            vertices: restored_v,
            edges: restored_e,
        })
    }

    pub async fn migrate(&self, target: &Client, batch_size: usize) -> Result<RestoreSummary> {
        let snap = self.client.schema().snapshot().await?;
        let spec = hugegraph_model::SchemaSpec {
            property_keys: snap.propertykeys,
            vertex_labels: snap.vertexlabels,
            edge_labels: snap.edgelabels,
            index_labels: snap.indexlabels,
        };
        target.schema().apply(&spec).await?;

        let batch = batch_size.max(1);
        let mut v_buf = Vec::with_capacity(batch);
        let mut v_count = 0usize;
        let mut v_stream = self.client.graph().vertices_stream(VertexQuery::default());
        while let Some(v) = v_stream.next().await {
            let v = v?;
            v_buf.push(NewVertex {
                id: Some(v.id),
                label: v.label,
                properties: v.properties,
            });
            if v_buf.len() >= batch {
                target.graph().create_vertices(&v_buf).await?;
                v_count += v_buf.len();
                v_buf.clear();
            }
        }
        if !v_buf.is_empty() {
            target.graph().create_vertices(&v_buf).await?;
            v_count += v_buf.len();
        }

        let mut e_buf = Vec::with_capacity(batch);
        let mut e_count = 0usize;
        let mut e_stream = self.client.graph().edges_stream(EdgeQuery::default());
        while let Some(e) = e_stream.next().await {
            let e = e?;
            e_buf.push(NewEdge {
                label: e.label,
                out_v: e.out_v,
                in_v: e.in_v,
                out_v_label: e.out_v_label,
                in_v_label: e.in_v_label,
                properties: e.properties,
            });
            if e_buf.len() >= batch {
                target.graph().create_edges(&e_buf).await?;
                e_count += e_buf.len();
                e_buf.clear();
            }
        }
        if !e_buf.is_empty() {
            target.graph().create_edges(&e_buf).await?;
            e_count += e_buf.len();
        }

        Ok(RestoreSummary {
            vertices: v_count,
            edges: e_count,
        })
    }

    pub async fn dump(
        &self,
        directory: &std::path::Path,
        formatter: &dyn DumpFormatter,
    ) -> Result<RestoreSummary> {
        tokio::fs::create_dir_all(directory).await.map_err(|e| {
            Error::new(ErrorKind::Io, e.to_string()).with_file(directory.display().to_string())
        })?;
        let vertices: Vec<_> = self
            .client
            .graph()
            .vertices_stream(VertexQuery::default())
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect::<Result<Vec<_>>>()?;
        let edges: Vec<_> = self
            .client
            .graph()
            .edges_stream(EdgeQuery::default())
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect::<Result<Vec<_>>>()?;

        let v_bytes = formatter.format_vertices(&vertices)?;
        let e_bytes = formatter.format_edges(&edges)?;
        tokio::fs::write(directory.join("vertices.dump"), v_bytes)
            .await
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
        tokio::fs::write(directory.join("edges.dump"), e_bytes)
            .await
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;

        Ok(RestoreSummary {
            vertices: vertices.len(),
            edges: edges.len(),
        })
    }

    pub async fn auth_backup(&self, directory: &std::path::Path) -> Result<AuthBackupBundle> {
        let auth = self.client.auth();
        let bundle = AuthBackupBundle {
            users: auth.list_users().await?,
            groups: auth.list_groups().await?,
            targets: auth.list_targets().await?,
            accesses: auth.list_accesses().await?,
            belongs: auth.list_belongs().await?,
            projects: auth.list_projects().await?,
        };
        let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(directory));
        let writer = ArchiveWriter::new(
            store,
            "auth-backup",
            "DEFAULT",
            "auth",
            BackupCompression::None,
        );
        writer.write_auth(&bundle).await?;
        Ok(bundle)
    }

    pub async fn auth_restore(
        &self,
        directory: &std::path::Path,
        strategy: AuthRestoreConflictStrategy,
    ) -> Result<usize> {
        let store: Arc<dyn ArchiveStore> = Arc::new(LocalArchiveStore::new(directory));
        let reader = ArchiveReader::open(store).await?;
        let bundle = reader.read_auth().await?;
        let auth = self.client.auth();

        let existing_groups: Vec<String> = auth
            .list_groups()
            .await?
            .into_iter()
            .map(|g| g.group_name)
            .collect();

        let mut restored = 0usize;
        for g in &bundle.groups {
            if existing_groups.contains(&g.group_name) {
                match strategy {
                    AuthRestoreConflictStrategy::Skip => continue,
                    AuthRestoreConflictStrategy::Fail => {
                        return Err(Error::new(
                            ErrorKind::Conflict,
                            format!("group '{}' already exists", g.group_name),
                        ));
                    }
                    AuthRestoreConflictStrategy::Overwrite => {}
                }
            }
            auth.create_group(g).await?;
            restored += 1;
        }
        Ok(restored)
    }
}
