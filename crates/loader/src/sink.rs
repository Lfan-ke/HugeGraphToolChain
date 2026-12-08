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

use hugegraph_client::Client;
use hugegraph_common::Result;
use hugegraph_model::{NewEdge, NewVertex};

use crate::source::BoxFuture;

#[derive(Debug, Clone)]
pub enum GraphMutation {
    Vertex(NewVertex),
    Edge(NewEdge),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BatchOutcome {
    pub vertices_written: usize,
    pub edges_written: usize,
}

pub trait SinkBackend: Send + Sync {
    fn write_batch<'a>(&'a self, batch: &'a [GraphMutation])
    -> BoxFuture<'a, Result<BatchOutcome>>;
}

#[derive(Debug, Clone)]
pub struct RestBatchSink {
    client: Client,
}

impl RestBatchSink {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

impl SinkBackend for RestBatchSink {
    fn write_batch<'a>(
        &'a self,
        batch: &'a [GraphMutation],
    ) -> BoxFuture<'a, Result<BatchOutcome>> {
        Box::pin(async move {
            let mut vertices = Vec::new();
            let mut edges = Vec::new();
            for item in batch {
                match item {
                    GraphMutation::Vertex(v) => vertices.push(v.clone()),
                    GraphMutation::Edge(e) => edges.push(e.clone()),
                }
            }
            let mut outcome = BatchOutcome::default();
            if !vertices.is_empty() {
                self.client.graph().create_vertices(&vertices).await?;
                outcome.vertices_written = vertices.len();
            }
            if !edges.is_empty() {
                self.client.graph().create_edges(&edges).await?;
                outcome.edges_written = edges.len();
            }
            Ok(outcome)
        })
    }
}
