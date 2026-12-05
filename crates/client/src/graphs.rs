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

use std::future::Future;

use http::Method;
use hugegraph_common::Result;
use hugegraph_model::{GraphInfo, GraphMode};
use hugegraph_transport::EndpointKind;
use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use crate::Client;

#[derive(Debug, Deserialize)]
struct GraphsWrap {
    #[serde(default)]
    graphs: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ModeEnvelope {
    mode: GraphMode,
}

#[derive(Debug, Clone, Copy)]
pub struct GraphsHandle<'a> {
    pub(crate) client: &'a Client,
}

#[derive(Debug)]
pub struct GraphModeGuard {
    client: Client,
    previous: GraphMode,
    released: bool,
}

impl GraphModeGuard {
    pub async fn release(mut self) -> Result<()> {
        self.released = true;
        self.client.graphs().set_mode(self.previous).await?;
        Ok(())
    }
}

impl<'a> GraphsHandle<'a> {
    pub async fn list(&self) -> Result<Vec<String>> {
        let wrap: GraphsWrap = self.client.get_json(EndpointKind::Graphs, "", &[]).await?;
        Ok(wrap.graphs)
    }

    pub async fn get(&self, name: &str) -> Result<GraphInfo> {
        self.client.get_json(EndpointKind::Graphs, name, &[]).await
    }

    pub async fn create(&self, name: &str, config: &JsonValue) -> Result<GraphInfo> {
        self.client
            .send_json(Method::POST, EndpointKind::Graphs, name, &[], config)
            .await
    }

    pub async fn clone_graph(&self, name: &str, clone_from: &str) -> Result<GraphInfo> {
        let body = json!({ "clone_graph_name": clone_from });
        self.client
            .send_json(Method::POST, EndpointKind::Graphs, name, &[], &body)
            .await
    }

    pub async fn clear(&self, name: &str, confirm_message: &str) -> Result<()> {
        self.client
            .send_empty(
                Method::DELETE,
                EndpointKind::Graphs,
                &format!("{name}/clear"),
                &[("confirm_message", confirm_message.to_owned())],
            )
            .await
    }

    pub async fn drop(&self, name: &str, confirm_message: &str) -> Result<()> {
        self.client
            .send_empty(
                Method::DELETE,
                EndpointKind::Graphs,
                name,
                &[("confirm_message", confirm_message.to_owned())],
            )
            .await
    }

    pub async fn mode(&self) -> Result<GraphMode> {
        let path = format!("{}/mode", self.client.inner.resolver.graph_prefix());
        let resp = self
            .client
            .inner
            .transport
            .send_boxed(hugegraph_transport::HttpRequest::new(Method::GET, path))
            .await?;
        let env: ModeEnvelope = hugegraph_transport::decode_json_checked(resp.status, &resp.body)?;
        Ok(env.mode)
    }

    pub async fn set_mode(&self, mode: GraphMode) -> Result<GraphMode> {
        let path = format!("{}/mode", self.client.inner.resolver.graph_prefix());
        let bytes = serde_json::to_vec(&ModeEnvelope { mode }).unwrap_or_default();
        let req = hugegraph_transport::HttpRequest::new(Method::PUT, path).with_json_bytes(bytes);
        let resp = self.client.inner.transport.send_boxed(req).await?;
        let env: ModeEnvelope = hugegraph_transport::decode_json_checked(resp.status, &resp.body)?;
        Ok(env.mode)
    }

    pub async fn enter_mode(&self, mode: GraphMode) -> Result<GraphModeGuard> {
        let previous = self.mode().await.unwrap_or(GraphMode::None);
        self.set_mode(mode).await?;
        Ok(GraphModeGuard {
            client: self.client.clone(),
            previous,
            released: false,
        })
    }

    pub async fn with_mode<F, Fut, T>(&self, mode: GraphMode, f: F) -> Result<T>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        let guard = self.enter_mode(mode).await?;
        let outcome = f().await;
        let release_res = guard.release().await;
        match (outcome, release_res) {
            (Ok(val), Ok(())) => Ok(val),
            (Err(err), _) => Err(err),
            (Ok(_), Err(rel_err)) => Err(rel_err),
        }
    }
}
