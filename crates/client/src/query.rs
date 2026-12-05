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

use gremlin::{GremlinRequest, GremlinTransport, ResultSet, State, Traversal, Value};
use http::Method;
use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_model::{CypherRequest, GremlinJobRequest};
use hugegraph_transport::EndpointKind;
use serde::Deserialize;
use serde_json::{Value as JsonValue, json};

use crate::Client;

#[derive(Debug, Deserialize)]
struct TaskIdResponse {
    task_id: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct GremlinHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> GremlinHandle<'a> {
    pub async fn execute<S: State>(&self, traversal: &Traversal<S>) -> Result<ResultSet> {
        let (script, bindings) = traversal.to_script_with_bindings();
        self.execute_raw(script, bindings).await
    }

    pub async fn execute_raw(
        &self,
        script: impl Into<String>,
        bindings: BTreeMap<String, Value>,
    ) -> Result<ResultSet> {
        let req = GremlinRequest::new(script).with_bindings(bindings);
        self.client
            .execute(req)
            .await
            .map_err(|e| Error::new(ErrorKind::Server, e.to_string()))
    }

    pub async fn submit_job(&self, req: &GremlinJobRequest) -> Result<i64> {
        let path = format!("{}/jobs/gremlin", self.client.inner.resolver.graph_prefix());
        let bytes = serde_json::to_vec(req).map_err(|e| {
            Error::new(ErrorKind::Codec, format!("failed to serialize job: {e}")).with_source(e)
        })?;
        let http_req =
            hugegraph_transport::HttpRequest::new(Method::POST, path).with_json_bytes(bytes);
        let resp = self.client.inner.transport.send_boxed(http_req).await?;
        let parsed: TaskIdResponse =
            hugegraph_transport::decode_json_checked(resp.status, &resp.body)?;
        Ok(parsed.task_id)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CypherHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> CypherHandle<'a> {
    pub async fn execute(&self, req: &CypherRequest) -> Result<JsonValue> {
        if !self.client.inner.capabilities.supports_cypher {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "Cypher endpoint requires GraphSpace or Modern server profile",
            ));
        }
        let body = json!({
            "cypher": req.query,
        });
        self.client
            .send_json(Method::POST, EndpointKind::Cypher, "", &[], &body)
            .await
    }

    pub async fn submit_job(&self, req: &CypherRequest) -> Result<i64> {
        if !self.client.inner.capabilities.supports_cypher {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "Cypher job endpoint requires GraphSpace or Modern server profile",
            ));
        }
        let path = format!("{}/jobs/cypher", self.client.inner.resolver.graph_prefix());
        let bytes = serde_json::to_vec(&json!({ "cypher": req.query })).map_err(|e| {
            Error::new(
                ErrorKind::Codec,
                format!("failed to serialize cypher job: {e}"),
            )
            .with_source(e)
        })?;
        let http_req =
            hugegraph_transport::HttpRequest::new(Method::POST, path).with_json_bytes(bytes);
        let resp = self.client.inner.transport.send_boxed(http_req).await?;
        let parsed: TaskIdResponse =
            hugegraph_transport::decode_json_checked(resp.status, &resp.body)?;
        Ok(parsed.task_id)
    }
}
