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
use std::pin::Pin;

use futures::Stream;
use http::Method;
use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_model::{
    BatchEdgeRequest, BatchVertexRequest, Direction, Edge, EdgeId, NewEdge, NewVertex, Page,
    Vertex, VertexId,
};
use hugegraph_transport::{EndpointKind, HttpRequest, decode_json_checked};
use serde::Deserialize;
use serde_json::Value as JsonValue;

use crate::Client;

#[derive(Debug, Clone, Default)]
pub struct VertexQuery {
    pub label: Option<String>,
    pub properties: BTreeMap<String, JsonValue>,
    pub limit: Option<usize>,
    pub page: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EdgeQuery {
    pub vertex_id: Option<VertexId>,
    pub direction: Option<Direction>,
    pub label: Option<String>,
    pub properties: BTreeMap<String, JsonValue>,
    pub limit: Option<usize>,
    pub page: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VerticesPageRaw {
    #[serde(default)]
    vertices: Vec<Vertex>,
    #[serde(default)]
    page: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EdgesPageRaw {
    #[serde(default)]
    edges: Vec<Edge>,
    #[serde(default)]
    page: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyAction {
    Append,
    Eliminate,
}

fn format_vertex_id_segment(id: &VertexId) -> String {
    match id {
        VertexId::Int64(n) => n.to_string(),
        VertexId::String(s) => format!("\"{s}\""),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GraphHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> GraphHandle<'a> {
    pub async fn create_vertex(&self, vertex: &NewVertex) -> Result<Vertex> {
        self.client
            .send_json(Method::POST, EndpointKind::Vertices, "", &[], vertex)
            .await
    }

    pub async fn create_vertices(&self, vertices: &[NewVertex]) -> Result<Vec<VertexId>> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Vertices,
                "batch",
                &[],
                &vertices,
            )
            .await
    }

    pub async fn update_vertices(&self, req: &BatchVertexRequest) -> Result<Vec<VertexId>> {
        self.client
            .send_json(Method::PUT, EndpointKind::Vertices, "batch", &[], req)
            .await
    }

    pub async fn update_vertex_properties(
        &self,
        id: &VertexId,
        label: &str,
        properties: BTreeMap<String, JsonValue>,
        action: PropertyAction,
    ) -> Result<Vertex> {
        let action_str = match action {
            PropertyAction::Append => "append",
            PropertyAction::Eliminate => "eliminate",
        };
        let body = serde_json::json!({
            "id": id,
            "label": label,
            "properties": properties,
        });
        self.client
            .send_json(
                Method::PUT,
                EndpointKind::Vertices,
                &format_vertex_id_segment(id),
                &[("action", action_str.to_owned())],
                &body,
            )
            .await
    }

    pub async fn get_vertex(&self, id: &VertexId) -> Result<Option<Vertex>> {
        let path = self
            .client
            .inner
            .resolver
            .resolve(EndpointKind::Vertices, &format_vertex_id_segment(id));
        let resp = self
            .client
            .inner
            .transport
            .send_boxed(HttpRequest::new(Method::GET, path))
            .await?;
        if resp.status == http::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        decode_json_checked(resp.status, &resp.body).map(Some)
    }

    pub async fn delete_vertex(&self, id: &VertexId) -> Result<()> {
        self.client
            .send_empty(
                Method::DELETE,
                EndpointKind::Vertices,
                &format_vertex_id_segment(id),
                &[],
            )
            .await
    }

    pub async fn list_vertices(&self, query: &VertexQuery) -> Result<Page<Vertex>> {
        let mut params = Vec::new();
        if let Some(label) = &query.label {
            params.push(("label", label.clone()));
        }
        if !query.properties.is_empty() {
            let encoded = serde_json::to_string(&query.properties).map_err(|e| {
                Error::new(ErrorKind::Codec, format!("invalid properties filter: {e}"))
                    .with_source(e)
            })?;
            params.push(("properties", encoded));
        }
        if let Some(limit) = query.limit {
            params.push(("limit", limit.to_string()));
        }
        if let Some(page) = &query.page {
            params.push(("page", page.clone()));
        }
        let raw: VerticesPageRaw = self
            .client
            .get_json(EndpointKind::Vertices, "", &params)
            .await?;
        Ok(Page {
            items: raw.vertices,
            page: raw.page,
            seen_keys: Default::default(),
        })
    }

    pub fn vertices_stream(
        &self,
        mut filter: VertexQuery,
    ) -> Pin<Box<dyn Stream<Item = Result<Vertex>> + Send + 'a>> {
        let client = self.client;
        let initial_page = filter.page.take().unwrap_or_default();
        Box::pin(
            futures::stream::try_unfold((Some(initial_page), false), move |state| {
                let mut q = filter.clone();
                async move {
                    let (next_page, done) = state;
                    if done {
                        return Ok(None);
                    }
                    q.page = next_page;
                    let page = client.graph().list_vertices(&q).await?;
                    let next = page.page.clone();
                    let finished = next.is_none();
                    Ok(Some((
                        futures::stream::iter(page.items.into_iter().map(Ok)),
                        (next, finished),
                    )))
                }
            })
            .try_flatten_stream(),
        )
    }

    pub async fn create_edge(&self, edge: &NewEdge) -> Result<Edge> {
        self.client
            .send_json(Method::POST, EndpointKind::Edges, "", &[], edge)
            .await
    }

    pub async fn create_edges(&self, edges: &[NewEdge]) -> Result<Vec<EdgeId>> {
        self.client
            .send_json(Method::POST, EndpointKind::Edges, "batch", &[], &edges)
            .await
    }

    pub async fn update_edges(&self, req: &BatchEdgeRequest) -> Result<Vec<EdgeId>> {
        self.client
            .send_json(Method::PUT, EndpointKind::Edges, "batch", &[], req)
            .await
    }

    pub async fn get_edge(&self, id: &EdgeId) -> Result<Option<Edge>> {
        let path = self
            .client
            .inner
            .resolver
            .resolve(EndpointKind::Edges, &id.0);
        let resp = self
            .client
            .inner
            .transport
            .send_boxed(HttpRequest::new(Method::GET, path))
            .await?;
        if resp.status == http::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        decode_json_checked(resp.status, &resp.body).map(Some)
    }

    pub async fn delete_edge(&self, id: &EdgeId) -> Result<()> {
        self.client
            .send_empty(Method::DELETE, EndpointKind::Edges, &id.0, &[])
            .await
    }

    pub async fn list_edges(&self, query: &EdgeQuery) -> Result<Page<Edge>> {
        let mut params = Vec::new();
        if let Some(vid) = &query.vertex_id {
            params.push(("vertex_id", format_vertex_id_segment(vid)));
        }
        if let Some(dir) = query.direction {
            let s = match dir {
                Direction::Out => "OUT",
                Direction::In => "IN",
                Direction::Both => "BOTH",
            };
            params.push(("direction", s.to_owned()));
        }
        if let Some(label) = &query.label {
            params.push(("label", label.clone()));
        }
        if !query.properties.is_empty() {
            let encoded = serde_json::to_string(&query.properties).map_err(|e| {
                Error::new(ErrorKind::Codec, format!("invalid properties filter: {e}"))
                    .with_source(e)
            })?;
            params.push(("properties", encoded));
        }
        if let Some(limit) = query.limit {
            params.push(("limit", limit.to_string()));
        }
        if let Some(page) = &query.page {
            params.push(("page", page.clone()));
        }
        let raw: EdgesPageRaw = self
            .client
            .get_json(EndpointKind::Edges, "", &params)
            .await?;
        Ok(Page {
            items: raw.edges,
            page: raw.page,
            seen_keys: Default::default(),
        })
    }

    pub fn edges_stream(
        &self,
        mut filter: EdgeQuery,
    ) -> Pin<Box<dyn Stream<Item = Result<Edge>> + Send + 'a>> {
        let client = self.client;
        let initial_page = filter.page.take().unwrap_or_default();
        Box::pin(
            futures::stream::try_unfold((Some(initial_page), false), move |state| {
                let mut q = filter.clone();
                async move {
                    let (next_page, done) = state;
                    if done {
                        return Ok(None);
                    }
                    q.page = next_page;
                    let page = client.graph().list_edges(&q).await?;
                    let next = page.page.clone();
                    let finished = next.is_none();
                    Ok(Some((
                        futures::stream::iter(page.items.into_iter().map(Ok)),
                        (next, finished),
                    )))
                }
            })
            .try_flatten_stream(),
        )
    }
}

trait TryFlattenStreamExt: Stream + Sized {
    fn try_flatten_stream<S, T>(self) -> impl Stream<Item = Result<T>>
    where
        Self: Stream<Item = Result<S>>,
        S: Stream<Item = Result<T>>,
    {
        futures::StreamExt::flat_map(self, |res| match res {
            Ok(inner) => futures::future::Either::Left(inner),
            Err(err) => {
                futures::future::Either::Right(futures::stream::once(async move { Err(err) }))
            }
        })
    }
}

impl<T: Stream> TryFlattenStreamExt for T {}
