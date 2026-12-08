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
use std::path::PathBuf;
use std::sync::Arc;

use futures::StreamExt;
use hugegraph_client::Client;
use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_model::{DataType, GraphMode, NewEdge, NewVertex, VertexId};
use serde_json::Value as JsonValue;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use crate::checkpoint::{
    CheckpointStore, FailureRecord, FailureWriter, FileCheckpointStore, UnitProgress,
};
use crate::mapping::{EdgeMapping, LoadMapping, VertexMapping};
use crate::sink::{GraphMutation, RestBatchSink, SinkBackend};
use crate::source::{
    CursorPosition, InputSource, LocalFileSource, RecordRow, lookup_source_plugin,
};
use crate::transform::FieldTransform;

#[derive(Debug, Clone)]
pub struct LoaderConfig {
    pub batch_size: usize,
    pub max_batch_bytes: usize,
    pub max_record_bytes: usize,
    pub channel_capacity: usize,
    pub workers: usize,
    pub loading_mode: bool,
    pub check_vertex: bool,
    pub checkpoint_path: Option<PathBuf>,
    pub failure_path: Option<PathBuf>,
}

impl Default for LoaderConfig {
    fn default() -> Self {
        Self {
            batch_size: 500,
            max_batch_bytes: 1024 * 1024,
            max_record_bytes: 4 * 1024 * 1024,
            channel_capacity: 64,
            workers: 4,
            loading_mode: false,
            check_vertex: true,
            checkpoint_path: None,
            failure_path: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadProgressEvent {
    VerticesCommitted(usize),
    EdgesCommitted(usize),
    FailureRecorded(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoadReport {
    pub vertices_loaded: usize,
    pub edges_loaded: usize,
    pub failures: usize,
}

pub struct LoaderBuilder {
    client: Client,
    mapping: LoadMapping,
    config: LoaderConfig,
    custom_sources: BTreeMap<String, Box<dyn InputSource>>,
    transforms: Vec<Arc<dyn FieldTransform>>,
    checkpoint_store: Option<Arc<dyn CheckpointStore>>,
    sink: Option<Arc<dyn SinkBackend>>,
    progress_sink: Option<Arc<dyn Fn(LoadProgressEvent) + Send + Sync>>,
}

impl std::fmt::Debug for LoaderBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoaderBuilder")
            .field("config", &self.config)
            .field("sources", &self.mapping.sources.len())
            .finish()
    }
}

impl LoaderBuilder {
    pub fn new(client: Client, mapping: LoadMapping) -> Self {
        Self {
            client,
            mapping,
            config: LoaderConfig::default(),
            custom_sources: BTreeMap::new(),
            transforms: Vec::new(),
            checkpoint_store: None,
            sink: None,
            progress_sink: None,
        }
    }

    pub fn with_config(mut self, config: LoaderConfig) -> Self {
        self.config = config;
        self
    }

    pub fn register_source(
        mut self,
        name: impl Into<String>,
        source: Box<dyn InputSource>,
    ) -> Self {
        self.custom_sources.insert(name.into(), source);
        self
    }

    pub fn register_transform(mut self, transform: Arc<dyn FieldTransform>) -> Self {
        self.transforms.push(transform);
        self
    }

    pub fn with_checkpoint_store(mut self, store: Arc<dyn CheckpointStore>) -> Self {
        self.checkpoint_store = Some(store);
        self
    }

    pub fn with_sink(mut self, sink: Arc<dyn SinkBackend>) -> Self {
        self.sink = Some(sink);
        self
    }

    pub fn on_progress(mut self, sink: Arc<dyn Fn(LoadProgressEvent) + Send + Sync>) -> Self {
        self.progress_sink = Some(sink);
        self
    }

    pub async fn run(mut self, cancel: CancellationToken) -> Result<LoadReport> {
        let mode_guard = if self.config.loading_mode {
            Some(self.client.graphs().enter_mode(GraphMode::Loading).await?)
        } else {
            None
        };

        let run_res = self.run_inner(cancel).await;
        if let Some(guard) = mode_guard {
            let _ = guard.release().await;
        }
        run_res
    }

    pub async fn retry_failures(
        client: &Client,
        failure_path: &std::path::Path,
        batch_size: usize,
    ) -> Result<LoadReport> {
        let records = crate::checkpoint::read_failure_records(failure_path)?;
        let mut vertices = Vec::new();
        let mut edges = Vec::new();
        for rec in records {
            if rec.raw.trim().is_empty() {
                continue;
            }
            if rec.kind == "vertex" {
                if let Ok(v) = serde_json::from_str::<NewVertex>(&rec.raw) {
                    vertices.push(v);
                }
            } else if rec.kind == "edge"
                && let Ok(e) = serde_json::from_str::<NewEdge>(&rec.raw)
            {
                edges.push(e);
            }
        }
        let step = batch_size.max(1);
        let mut report = LoadReport::default();
        for chunk in vertices.chunks(step) {
            client.graph().create_vertices(chunk).await?;
            report.vertices_loaded += chunk.len();
        }
        for chunk in edges.chunks(step) {
            client.graph().create_edges(chunk).await?;
            report.edges_loaded += chunk.len();
        }
        Ok(report)
    }

    async fn run_inner(&mut self, cancel: CancellationToken) -> Result<LoadReport> {
        let ckpt_store: Option<Arc<dyn CheckpointStore>> =
            self.checkpoint_store.clone().or_else(|| {
                self.config
                    .checkpoint_path
                    .as_ref()
                    .map(|p| Arc::new(FileCheckpointStore::new(p)) as Arc<dyn CheckpointStore>)
            });

        let mut ckpt = match &ckpt_store {
            Some(store) => store.load().await?,
            None => Default::default(),
        };

        let mut failure_writer = match &self.config.failure_path {
            Some(path) => Some(FailureWriter::create(path).await?),
            None => None,
        };

        let sink_backend: Arc<dyn SinkBackend> = self
            .sink
            .clone()
            .unwrap_or_else(|| Arc::new(RestBatchSink::new(self.client.clone())));

        let schema_types: BTreeMap<String, DataType> = self
            .client
            .schema()
            .list_property_keys()
            .await
            .map(|pks| pks.into_iter().map(|pk| (pk.name, pk.data_type)).collect())
            .unwrap_or_default();

        let mut report = LoadReport::default();

        // Phase 1: vertices barrier before edges.
        for vm in self.mapping.vertices.clone() {
            if cancel.is_cancelled() {
                break;
            }
            let Some(spec) = self
                .mapping
                .sources
                .iter()
                .find(|s| s.id == vm.source)
                .cloned()
            else {
                return Err(Error::new(
                    ErrorKind::Validation,
                    format!("vertex mapping references unknown source '{}'", vm.source),
                ));
            };
            let source = self.resolve_input_source(spec)?;
            let units = source.discover().await?;
            for unit in units {
                let resume = ckpt.units.get(&unit.id).and_then(|u| {
                    if u.completed && u.fingerprint_blake3 == unit.fingerprint_blake3 {
                        Some(CursorPosition {
                            byte_offset: u.size_bytes,
                            line_number: u.committed_line,
                        })
                    } else if u.fingerprint_blake3 == unit.fingerprint_blake3 {
                        Some(CursorPosition {
                            byte_offset: u.committed_byte_offset,
                            line_number: u.committed_line,
                        })
                    } else {
                        None
                    }
                });
                if let Some(u) = ckpt.units.get(&unit.id)
                    && u.completed
                    && u.fingerprint_blake3 == unit.fingerprint_blake3
                {
                    continue;
                }
                let mut stream = source.open_rows(&unit, resume).await?;
                let (tx, rx) =
                    mpsc::channel::<(RecordRow, NewVertex)>(self.config.channel_capacity);
                let mut join_set = JoinSet::new();
                let sink = Arc::clone(&sink_backend);
                let cfg = self.config.clone();
                let cancel_child = cancel.child_token();

                join_set.spawn(
                    async move { consume_vertex_batches(sink, rx, cfg, cancel_child).await },
                );

                let mut last_offset = resume.map_or(0, |r| r.byte_offset);
                let mut last_line = resume.map_or(0, |r| r.line_number);

                while let Some(row_res) = stream.next().await {
                    if cancel.is_cancelled() {
                        break;
                    }
                    let mut row = row_res?;
                    for tf in &self.transforms {
                        tf.apply(&mut row)?;
                    }
                    last_offset = row.byte_offset;
                    last_line = row.line_number;
                    let vertex = map_vertex(&row, &vm, &schema_types);
                    if tx.send((row, vertex)).await.is_err() {
                        break;
                    }
                }
                drop(tx);

                while let Some(res) = join_set.join_next().await {
                    let (ok_count, failures) = res.map_err(|e| {
                        Error::new(ErrorKind::Io, format!("worker join error: {e}"))
                    })??;
                    report.vertices_loaded += ok_count;
                    if let Some(sink) = &self.progress_sink {
                        sink(LoadProgressEvent::VerticesCommitted(ok_count));
                    }
                    for rec in failures {
                        report.failures += 1;
                        if let Some(fw) = &mut failure_writer {
                            fw.write_record(&rec).await?;
                        }
                        if let Some(sink) = &self.progress_sink {
                            sink(LoadProgressEvent::FailureRecorded(rec.line));
                        }
                    }
                }

                ckpt.units.insert(
                    unit.id.clone(),
                    UnitProgress {
                        fingerprint_blake3: unit.fingerprint_blake3.clone(),
                        size_bytes: unit.size_bytes,
                        committed_byte_offset: last_offset,
                        committed_line: last_line,
                        completed: !cancel.is_cancelled(),
                    },
                );
                if let Some(store) = &ckpt_store {
                    store.save(&ckpt).await?;
                }
            }
        }

        // Phase 2: edges after vertices barrier.
        for em in self.mapping.edges.clone() {
            if cancel.is_cancelled() {
                break;
            }
            let Some(spec) = self
                .mapping
                .sources
                .iter()
                .find(|s| s.id == em.source)
                .cloned()
            else {
                return Err(Error::new(
                    ErrorKind::Validation,
                    format!("edge mapping references unknown source '{}'", em.source),
                ));
            };
            let source = self.resolve_input_source(spec)?;
            let units = source.discover().await?;
            for unit in units {
                let mut stream = source.open_rows(&unit, None).await?;
                let mut batch: Vec<(RecordRow, NewEdge)> = Vec::new();
                while let Some(row_res) = stream.next().await {
                    if cancel.is_cancelled() {
                        break;
                    }
                    let mut row = row_res?;
                    for tf in &self.transforms {
                        tf.apply(&mut row)?;
                    }
                    let edge = map_edge(&row, &em, &schema_types);
                    batch.push((row, edge));
                    if batch.len() >= self.config.batch_size {
                        let chunk = std::mem::take(&mut batch);
                        let (ok_count, failures) =
                            commit_edge_batch_with_bisection(&sink_backend, &chunk).await?;
                        report.edges_loaded += ok_count;
                        for rec in failures {
                            report.failures += 1;
                            if let Some(fw) = &mut failure_writer {
                                fw.write_record(&rec).await?;
                            }
                        }
                    }
                }
                if !batch.is_empty() {
                    let (ok_count, failures) =
                        commit_edge_batch_with_bisection(&sink_backend, &batch).await?;
                    report.edges_loaded += ok_count;
                    for rec in failures {
                        report.failures += 1;
                        if let Some(fw) = &mut failure_writer {
                            fw.write_record(&rec).await?;
                        }
                    }
                }
            }
        }

        if let Some(fw) = &mut failure_writer {
            fw.flush().await?;
        }
        Ok(report)
    }

    fn resolve_input_source(
        &mut self,
        spec: crate::mapping::SourceSpec,
    ) -> Result<Box<dyn InputSource>> {
        if let Some(custom) = self.custom_sources.remove(&spec.id) {
            return Ok(custom);
        }
        match spec.kind.as_str() {
            "file" => Ok(Box::new(LocalFileSource::new(
                spec,
                self.config.max_record_bytes,
            ))),
            #[cfg(feature = "parquet")]
            "parquet" => Ok(Box::new(crate::sources::parquet::ParquetSource::new(
                spec.id, spec.path,
            ))),
            other => {
                if let Some(plugin) = lookup_source_plugin(other) {
                    (plugin.factory)(spec)
                } else {
                    Err(Error::new(
                        ErrorKind::Validation,
                        format!("unknown input source kind '{other}'"),
                    ))
                }
            }
        }
    }
}

async fn consume_vertex_batches(
    sink: Arc<dyn SinkBackend>,
    mut rx: mpsc::Receiver<(RecordRow, NewVertex)>,
    cfg: LoaderConfig,
    cancel: CancellationToken,
) -> Result<(usize, Vec<FailureRecord>)> {
    let mut batch: Vec<(RecordRow, NewVertex)> = Vec::new();
    let mut approx_bytes = 0usize;
    let mut committed = 0usize;
    let mut failures = Vec::new();

    while let Some(item) = rx.recv().await {
        if cancel.is_cancelled() {
            break;
        }
        approx_bytes += item.0.raw.len() + 64;
        batch.push(item);
        if batch.len() >= cfg.batch_size || approx_bytes >= cfg.max_batch_bytes {
            let chunk = std::mem::take(&mut batch);
            approx_bytes = 0;
            let (ok, mut fails) = commit_vertex_batch_with_bisection(&sink, &chunk).await?;
            committed += ok;
            failures.append(&mut fails);
        }
    }

    if !batch.is_empty() {
        let (ok, mut fails) = commit_vertex_batch_with_bisection(&sink, &batch).await?;
        committed += ok;
        failures.append(&mut fails);
    }

    Ok((committed, failures))
}

fn commit_vertex_batch_with_bisection<'a>(
    sink: &'a Arc<dyn SinkBackend>,
    items: &'a [(RecordRow, NewVertex)],
) -> crate::source::BoxFuture<'a, Result<(usize, Vec<FailureRecord>)>> {
    Box::pin(async move {
        if items.is_empty() {
            return Ok((0, Vec::new()));
        }
        let payload: Vec<GraphMutation> = items
            .iter()
            .map(|(_, v)| GraphMutation::Vertex(v.clone()))
            .collect();
        match sink.write_batch(&payload).await {
            Ok(_) => Ok((items.len(), Vec::new())),
            Err(err) if err.kind == ErrorKind::Validation => {
                if items.len() == 1 {
                    let (row, _) = &items[0];
                    return Ok((
                        0,
                        vec![FailureRecord {
                            unit_id: row.unit_id.clone(),
                            line: row.line_number,
                            kind: "vertex".to_owned(),
                            status: err.status,
                            error: err.to_string(),
                            raw: row.raw.clone(),
                        }],
                    ));
                }
                let mid = items.len() / 2;
                let (left_ok, mut left_fail) =
                    commit_vertex_batch_with_bisection(sink, &items[..mid]).await?;
                let (right_ok, mut right_fail) =
                    commit_vertex_batch_with_bisection(sink, &items[mid..]).await?;
                left_fail.append(&mut right_fail);
                Ok((left_ok + right_ok, left_fail))
            }
            Err(err) => Err(err),
        }
    })
}

fn commit_edge_batch_with_bisection<'a>(
    sink: &'a Arc<dyn SinkBackend>,
    items: &'a [(RecordRow, NewEdge)],
) -> crate::source::BoxFuture<'a, Result<(usize, Vec<FailureRecord>)>> {
    Box::pin(async move {
        if items.is_empty() {
            return Ok((0, Vec::new()));
        }
        let payload: Vec<GraphMutation> = items
            .iter()
            .map(|(_, e)| GraphMutation::Edge(e.clone()))
            .collect();
        match sink.write_batch(&payload).await {
            Ok(_) => Ok((items.len(), Vec::new())),
            Err(err) if err.kind == ErrorKind::Validation => {
                if items.len() == 1 {
                    let (row, _) = &items[0];
                    return Ok((
                        0,
                        vec![FailureRecord {
                            unit_id: row.unit_id.clone(),
                            line: row.line_number,
                            kind: "edge".to_owned(),
                            status: err.status,
                            error: err.to_string(),
                            raw: row.raw.clone(),
                        }],
                    ));
                }
                let mid = items.len() / 2;
                let (left_ok, mut left_fail) =
                    commit_edge_batch_with_bisection(sink, &items[..mid]).await?;
                let (right_ok, mut right_fail) =
                    commit_edge_batch_with_bisection(sink, &items[mid..]).await?;
                left_fail.append(&mut right_fail);
                Ok((left_ok + right_ok, left_fail))
            }
            Err(err) => Err(err),
        }
    })
}

fn coerce_property_value(raw: &str, data_type: Option<DataType>) -> JsonValue {
    let trimmed = raw.trim();
    match data_type {
        Some(DataType::Boolean) => trimmed
            .parse::<bool>()
            .map_or_else(|_| JsonValue::String(raw.to_owned()), JsonValue::Bool),
        Some(DataType::Byte | DataType::Int | DataType::Long) => {
            trimmed.parse::<i64>().map_or_else(
                |_| JsonValue::String(raw.to_owned()),
                |n| JsonValue::Number(n.into()),
            )
        }
        Some(DataType::Float | DataType::Double) => trimmed
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map_or_else(|| JsonValue::String(raw.to_owned()), JsonValue::Number),
        _ => JsonValue::String(raw.to_owned()),
    }
}

fn map_vertex(
    row: &RecordRow,
    vm: &VertexMapping,
    schema_types: &BTreeMap<String, DataType>,
) -> NewVertex {
    let mut properties = BTreeMap::new();
    for (src_col, raw_val) in &row.fields {
        let is_unmapped_id = vm.id_field.as_deref() == Some(src_col.as_str())
            && !vm.field_mapping.contains_key(src_col)
            && !schema_types.contains_key(src_col);
        if is_unmapped_id || vm.ignored.contains(src_col) || vm.null_values.contains(raw_val) {
            continue;
        }
        let target_key = vm
            .field_mapping
            .get(src_col)
            .cloned()
            .unwrap_or_else(|| src_col.clone());
        let mapped_val = vm
            .value_mapping
            .get(src_col)
            .and_then(|m| m.get(raw_val))
            .cloned()
            .unwrap_or_else(|| raw_val.clone());
        let dt = schema_types.get(&target_key).copied();
        properties.insert(target_key, coerce_property_value(&mapped_val, dt));
    }
    let id = vm
        .id_field
        .as_ref()
        .and_then(|f| row.fields.get(f))
        .map(|s| VertexId::from(s.as_str()));
    NewVertex {
        id,
        label: vm.label.clone(),
        properties,
    }
}

fn map_edge(
    row: &RecordRow,
    em: &EdgeMapping,
    schema_types: &BTreeMap<String, DataType>,
) -> NewEdge {
    let mut properties = BTreeMap::new();
    for (src_col, raw_val) in &row.fields {
        if em.ignored.contains(src_col)
            || em.null_values.contains(raw_val)
            || src_col == &em.source_field
            || src_col == &em.target_field
        {
            continue;
        }
        let target_key = em
            .field_mapping
            .get(src_col)
            .cloned()
            .unwrap_or_else(|| src_col.clone());
        let dt = schema_types.get(&target_key).copied();
        properties.insert(target_key, coerce_property_value(raw_val, dt));
    }
    let out_v = row
        .fields
        .get(&em.source_field)
        .map_or_else(|| VertexId::from(""), |s| VertexId::from(s.as_str()));
    let in_v = row
        .fields
        .get(&em.target_field)
        .map_or_else(|| VertexId::from(""), |s| VertexId::from(s.as_str()));
    NewEdge {
        label: em.label.clone(),
        out_v,
        in_v,
        out_v_label: em.source_label.clone(),
        in_v_label: em.target_label.clone(),
        properties,
    }
}
