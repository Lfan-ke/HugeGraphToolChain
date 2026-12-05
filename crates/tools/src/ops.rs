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
use std::time::Duration;

use hugegraph_client::Client;
use hugegraph_common::Result;
use hugegraph_model::{
    CypherRequest, GraphInfo, GraphMode, GraphSpace, GraphSpaceCreateRequest, GremlinJobRequest,
    SchemaDiff, SchemaSnapshot, SchemaSpec, TaskInfo, TaskStatus,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy)]
pub struct GraphOps<'a> {
    pub client: &'a Client,
}

impl<'a> GraphOps<'a> {
    pub async fn list(&self) -> Result<Vec<String>> {
        self.client.graphs().list().await
    }

    pub async fn get(&self, name: &str) -> Result<GraphInfo> {
        self.client.graphs().get(name).await
    }

    pub async fn create(&self, name: &str, config: &JsonValue) -> Result<GraphInfo> {
        self.client.graphs().create(name, config).await
    }

    pub async fn clone_graph(&self, name: &str, clone_from: &str) -> Result<GraphInfo> {
        self.client.graphs().clone_graph(name, clone_from).await
    }

    pub async fn clear(&self, name: &str, confirm: &str) -> Result<()> {
        self.client.graphs().clear(name, confirm).await
    }

    pub async fn drop(&self, name: &str, confirm: &str) -> Result<()> {
        self.client.graphs().drop(name, confirm).await
    }

    pub async fn mode(&self) -> Result<GraphMode> {
        self.client.graphs().mode().await
    }

    pub async fn set_mode(&self, mode: GraphMode) -> Result<GraphMode> {
        self.client.graphs().set_mode(mode).await
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SchemaOps<'a> {
    pub client: &'a Client,
}

impl<'a> SchemaOps<'a> {
    pub async fn show(&self) -> Result<SchemaSnapshot> {
        self.client.schema().snapshot().await
    }

    pub async fn diff(&self, spec: &SchemaSpec) -> Result<SchemaDiff> {
        let current = self.client.schema().snapshot().await?;
        Ok(spec.diff_against(&current))
    }

    pub async fn apply(&self, spec: &SchemaSpec) -> Result<SchemaDiff> {
        self.client.schema().apply(spec).await
    }

    pub async fn apply_groovy(&self, groovy: &str) -> Result<SchemaDiff> {
        self.client.schema().apply_groovy(groovy).await
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TaskOps<'a> {
    pub client: &'a Client,
}

impl<'a> TaskOps<'a> {
    pub async fn list(&self, status: Option<TaskStatus>) -> Result<Vec<TaskInfo>> {
        self.client.tasks().list(status).await
    }

    pub async fn get(&self, id: i64) -> Result<TaskInfo> {
        self.client.tasks().get(id).await
    }

    pub async fn cancel(&self, id: i64) -> Result<()> {
        self.client.tasks().cancel(id).await
    }

    pub async fn delete(&self, id: i64) -> Result<()> {
        self.client.tasks().delete(id).await
    }

    pub async fn clear_completed(&self) -> Result<usize> {
        let tasks = self.client.tasks().list(None).await?;
        let mut deleted = 0usize;
        for t in tasks {
            if t.task_status.is_terminal() {
                self.client.tasks().delete(t.id).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }

    pub async fn wait(
        &self,
        id: i64,
        poll: Duration,
        cancel: CancellationToken,
    ) -> Result<TaskInfo> {
        self.client.tasks().wait(id, poll, cancel).await
    }
}

#[derive(Debug, Clone, Copy)]
pub struct QueryOps<'a> {
    pub client: &'a Client,
}

impl<'a> QueryOps<'a> {
    pub async fn gremlin(&self, script: &str) -> Result<Vec<hugegraph_client::gremlin::Value>> {
        let res = self
            .client
            .gremlin()
            .execute_raw(script, BTreeMap::new())
            .await?;
        Ok(res.data)
    }

    pub async fn gremlin_schedule(&self, script: &str) -> Result<i64> {
        let req = GremlinJobRequest {
            gremlin: script.to_owned(),
            bindings: BTreeMap::new(),
            language: "gremlin-groovy".to_owned(),
            aliases: BTreeMap::new(),
        };
        self.client.gremlin().submit_job(&req).await
    }

    pub async fn cypher(&self, query: &str) -> Result<JsonValue> {
        self.client
            .cypher()
            .execute(&CypherRequest {
                query: query.to_owned(),
            })
            .await
    }

    pub async fn cypher_schedule(&self, query: &str) -> Result<i64> {
        self.client
            .cypher()
            .submit_job(&CypherRequest {
                query: query.to_owned(),
            })
            .await
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpaceOps<'a> {
    pub client: &'a Client,
}

impl<'a> SpaceOps<'a> {
    pub async fn list(&self) -> Result<Vec<String>> {
        self.client.spaces().list().await
    }

    pub async fn get(&self, name: &str) -> Result<GraphSpace> {
        self.client.spaces().get(name).await
    }

    pub async fn create(&self, req: &GraphSpaceCreateRequest) -> Result<GraphSpace> {
        self.client.spaces().create(req).await
    }

    pub async fn delete(&self, name: &str) -> Result<()> {
        self.client.spaces().delete(name).await
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorReport {
    pub server_version: BTreeMap<String, String>,
    pub profile: String,
    pub mode: GraphMode,
    pub unlocked_loading: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DoctorOps<'a> {
    pub client: &'a Client,
}

impl<'a> DoctorOps<'a> {
    pub async fn diagnose(&self, unlock_loading: bool) -> Result<DoctorReport> {
        let version = self.client.version().await?;
        let mut mode = self.client.graphs().mode().await?;
        let mut unlocked = false;
        if unlock_loading && mode == GraphMode::Loading {
            mode = self.client.graphs().set_mode(GraphMode::None).await?;
            unlocked = true;
        }
        Ok(DoctorReport {
            server_version: version.versions,
            profile: format!("{:?}", self.client.capabilities().profile),
            mode,
            unlocked_loading: unlocked,
        })
    }
}
