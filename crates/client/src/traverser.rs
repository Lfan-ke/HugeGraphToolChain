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

use http::Method;
use hugegraph_common::Result;
use hugegraph_model::traverser::{
    AdamicAdarRequest, AllShortestPathsRequest, CountRequest, CrosspointsRequest,
    CustomizedCrosspointsRequest, CustomizedPathsRequest, EdgesScanRequest,
    FusiformSimilarityRequest, JaccardSimilarRequest, JaccardSimilarityRequest, KneighborRequest,
    KoutRequest, MultiNodeShortestPathRequest, NeighborRankRequest, PathsRequest, PathsResponse,
    PersonalRankRequest, RanksResponse, RaysRequest, ResourceAllocationRequest, RingsRequest,
    SameNeighborsRequest, Shard, ShortestPathRequest, SingleSourceShortestPathRequest,
    TemplatePathsRequest, VerticesScanRequest, WeightedShortestPathRequest,
};
use hugegraph_transport::EndpointKind;
use serde::Deserialize;
use serde_json::Value as JsonValue;

use crate::Client;

#[derive(Debug, Deserialize)]
struct ShardsWrap {
    #[serde(default)]
    shards: Vec<Shard>,
}

#[derive(Debug, Clone, Copy)]
pub struct TraverserHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> TraverserHandle<'a> {
    pub async fn shortest_path(&self, req: &ShortestPathRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "shortestpath",
                &[],
                req,
            )
            .await
    }

    pub async fn all_shortest_paths(&self, req: &AllShortestPathsRequest) -> Result<PathsResponse> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "allshortestpaths",
                &[],
                req,
            )
            .await
    }

    pub async fn weighted_shortest_path(
        &self,
        req: &WeightedShortestPathRequest,
    ) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "weightedshortestpath",
                &[],
                req,
            )
            .await
    }

    pub async fn single_source_shortest_path(
        &self,
        req: &SingleSourceShortestPathRequest,
    ) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "singlesourceshortestpath",
                &[],
                req,
            )
            .await
    }

    pub async fn multi_node_shortest_path(
        &self,
        req: &MultiNodeShortestPathRequest,
    ) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "multinodeshortestpath",
                &[],
                req,
            )
            .await
    }

    pub async fn paths(&self, req: &PathsRequest) -> Result<PathsResponse> {
        self.client
            .send_json(Method::POST, EndpointKind::Traversers, "paths", &[], req)
            .await
    }

    pub async fn customized_paths(&self, req: &CustomizedPathsRequest) -> Result<PathsResponse> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "customizedpaths",
                &[],
                req,
            )
            .await
    }

    pub async fn template_paths(&self, req: &TemplatePathsRequest) -> Result<PathsResponse> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "templatepaths",
                &[],
                req,
            )
            .await
    }

    pub async fn crosspoints(&self, req: &CrosspointsRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "crosspoints",
                &[],
                req,
            )
            .await
    }

    pub async fn customized_crosspoints(
        &self,
        req: &CustomizedCrosspointsRequest,
    ) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "customizedcrosspoints",
                &[],
                req,
            )
            .await
    }

    pub async fn kout(&self, req: &KoutRequest) -> Result<JsonValue> {
        self.client
            .send_json(Method::POST, EndpointKind::Traversers, "kout", &[], req)
            .await
    }

    pub async fn kout_get(
        &self,
        source: &hugegraph_model::VertexId,
        direction: &str,
        label: &str,
        max_depth: usize,
        nearest: bool,
    ) -> Result<JsonValue> {
        let src = match source {
            hugegraph_model::VertexId::Int64(n) => n.to_string(),
            hugegraph_model::VertexId::String(s) => format!("\"{s}\""),
        };
        let query = [
            ("source", src),
            ("direction", direction.to_owned()),
            ("label", label.to_owned()),
            ("max_depth", max_depth.to_string()),
            ("nearest", nearest.to_string()),
        ];
        self.client
            .get_json(EndpointKind::Traversers, "kout", &query)
            .await
    }

    pub async fn kneighbor(&self, req: &KneighborRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "kneighbor",
                &[],
                req,
            )
            .await
    }

    pub async fn rays(&self, req: &RaysRequest) -> Result<PathsResponse> {
        self.client
            .send_json(Method::POST, EndpointKind::Traversers, "rays", &[], req)
            .await
    }

    pub async fn rings(&self, req: &RingsRequest) -> Result<PathsResponse> {
        self.client
            .send_json(Method::POST, EndpointKind::Traversers, "rings", &[], req)
            .await
    }

    pub async fn same_neighbors(&self, req: &SameNeighborsRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "sameneighbors",
                &[],
                req,
            )
            .await
    }

    pub async fn jaccard_similarity(&self, req: &JaccardSimilarityRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "jaccardsimilarity",
                &[],
                req,
            )
            .await
    }

    pub async fn jaccard_similar(&self, req: &JaccardSimilarRequest) -> Result<RanksResponse> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "jaccardsimilar",
                &[],
                req,
            )
            .await
    }

    pub async fn adamic_adar(&self, req: &AdamicAdarRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "adamicadar",
                &[],
                req,
            )
            .await
    }

    pub async fn resource_allocation(&self, req: &ResourceAllocationRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "resourceallocation",
                &[],
                req,
            )
            .await
    }

    pub async fn personal_rank(&self, req: &PersonalRankRequest) -> Result<RanksResponse> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "personalrank",
                &[],
                req,
            )
            .await
    }

    pub async fn neighbor_rank(&self, req: &NeighborRankRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "neighborrank",
                &[],
                req,
            )
            .await
    }

    pub async fn count(&self, req: &CountRequest) -> Result<JsonValue> {
        self.client
            .send_json(Method::POST, EndpointKind::Traversers, "count", &[], req)
            .await
    }

    pub async fn fusiform_similarity(&self, req: &FusiformSimilarityRequest) -> Result<JsonValue> {
        self.client
            .send_json(
                Method::POST,
                EndpointKind::Traversers,
                "fusiformsimilarity",
                &[],
                req,
            )
            .await
    }

    pub async fn vertices_by_ids(&self, req: &VerticesScanRequest) -> Result<JsonValue> {
        self.client
            .send_json(Method::POST, EndpointKind::Traversers, "vertices", &[], req)
            .await
    }

    pub async fn edges_by_ids(&self, req: &EdgesScanRequest) -> Result<JsonValue> {
        self.client
            .send_json(Method::POST, EndpointKind::Traversers, "edges", &[], req)
            .await
    }

    pub async fn vertex_shards(&self, split_size: u64) -> Result<Vec<Shard>> {
        let wrap: ShardsWrap = self
            .client
            .get_json(
                EndpointKind::Traversers,
                "vertices/shards",
                &[("split_size", split_size.to_string())],
            )
            .await?;
        Ok(wrap.shards)
    }

    pub async fn edge_shards(&self, split_size: u64) -> Result<Vec<Shard>> {
        let wrap: ShardsWrap = self
            .client
            .get_json(
                EndpointKind::Traversers,
                "edges/shards",
                &[("split_size", split_size.to_string())],
            )
            .await?;
        Ok(wrap.shards)
    }
}
