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

use phf::phf_map;
use serde::{Deserialize, Serialize};

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RouteProfile {
    #[default]
    Legacy,
    GraphSpace,
    Modern,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ServerCapabilities {
    pub profile: RouteProfile,
    pub supports_graph_spaces: bool,
    pub supports_cypher: bool,
    pub supports_auth_v2: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointKind {
    Graphs,
    Schema,
    Vertices,
    Edges,
    Gremlin,
    Cypher,
    Traversers,
    Tasks,
    Auth,
    GraphSpaces,
    Versions,
}

static ENDPOINT_PATHS: phf::Map<&'static str, &'static str> = phf_map! {
    "graphs" => "/graphs",
    "schema" => "/schema",
    "vertices" => "/graph/vertices",
    "edges" => "/graph/edges",
    "gremlin" => "/gremlin",
    "cypher" => "/cypher",
    "traversers" => "/traversers",
    "tasks" => "/tasks",
    "auth" => "/auth",
    "graphspaces" => "/graphspaces",
    "versions" => "/versions",
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteResolver {
    pub profile: RouteProfile,
    pub graphspace: Option<String>,
    pub graph: String,
}

impl RouteResolver {
    pub fn new(profile: RouteProfile, graph: impl Into<String>) -> Self {
        Self {
            profile,
            graphspace: None,
            graph: graph.into(),
        }
    }

    pub fn with_graphspace(mut self, space: impl Into<String>) -> Self {
        self.graphspace = Some(space.into());
        self
    }

    pub fn graph_prefix(&self) -> String {
        match self.profile {
            RouteProfile::Legacy => format!("/graphs/{}", self.graph),
            RouteProfile::GraphSpace => {
                let space = self.graphspace.as_deref().unwrap_or("DEFAULT");
                format!("/graphspaces/{space}/graphs/{}", self.graph)
            }
            RouteProfile::Modern => {
                if let Some(space) = &self.graphspace {
                    format!("/v1/graphspaces/{space}/graphs/{}", self.graph)
                } else {
                    format!("/v1/graphs/{}", self.graph)
                }
            }
        }
    }

    pub fn resolve(&self, kind: EndpointKind, suffix: &str) -> String {
        let suffix = suffix.trim_start_matches('/');
        let base = match kind {
            EndpointKind::Versions => "/versions".to_owned(),
            EndpointKind::GraphSpaces => {
                let p = ENDPOINT_PATHS
                    .get("graphspaces")
                    .copied()
                    .unwrap_or("/graphspaces");
                match self.profile {
                    RouteProfile::Modern => format!("/v1{p}"),
                    _ => p.to_owned(),
                }
            }
            EndpointKind::Gremlin => {
                let p = ENDPOINT_PATHS.get("gremlin").copied().unwrap_or("/gremlin");
                match self.profile {
                    RouteProfile::Legacy | RouteProfile::GraphSpace => p.to_owned(),
                    _ => format!("{}{p}", self.graph_prefix()),
                }
            }
            EndpointKind::Graphs => "/graphs".to_owned(),
            EndpointKind::Schema => format!("{}/schema", self.graph_prefix()),
            EndpointKind::Vertices => format!("{}/graph/vertices", self.graph_prefix()),
            EndpointKind::Edges => format!("{}/graph/edges", self.graph_prefix()),
            EndpointKind::Cypher => format!("{}/cypher", self.graph_prefix()),
            EndpointKind::Traversers => format!("{}/traversers", self.graph_prefix()),
            EndpointKind::Tasks => format!("{}/tasks", self.graph_prefix()),
            EndpointKind::Auth => {
                let space = self.graphspace.as_deref().unwrap_or("DEFAULT");
                match self.profile {
                    RouteProfile::Legacy => format!("/graphs/{}/auth", self.graph),
                    RouteProfile::GraphSpace => format!("/graphspaces/{space}/auth"),
                    RouteProfile::Modern => format!("/v1/graphspaces/{space}/auth"),
                }
            }
        };

        if suffix.is_empty() {
            base
        } else {
            format!("{base}/{suffix}")
        }
    }
}
