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

use std::time::Duration;

use http::Method;
use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_model::{TaskInfo, TaskStatus};
use hugegraph_transport::EndpointKind;
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::Client;

#[derive(Debug, Deserialize)]
struct TasksWrap {
    #[serde(default)]
    tasks: Vec<TaskInfo>,
}

#[derive(Debug, Clone, Copy)]
pub struct TasksHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> TasksHandle<'a> {
    pub async fn list(&self, status: Option<TaskStatus>) -> Result<Vec<TaskInfo>> {
        let mut query = Vec::new();
        if let Some(st) = status {
            let s = serde_json::to_string(&st)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
            query.push(("status", s.trim_matches('"').to_owned()));
        }
        let wrap: TasksWrap = self
            .client
            .get_json(EndpointKind::Tasks, "", &query)
            .await?;
        Ok(wrap.tasks)
    }

    pub async fn get(&self, id: i64) -> Result<TaskInfo> {
        self.client
            .get_json(EndpointKind::Tasks, &id.to_string(), &[])
            .await
    }

    pub async fn cancel(&self, id: i64) -> Result<()> {
        self.client
            .send_empty(
                Method::PUT,
                EndpointKind::Tasks,
                &id.to_string(),
                &[("action", "cancel".to_owned())],
            )
            .await
    }

    pub async fn delete(&self, id: i64) -> Result<()> {
        self.client
            .send_empty(Method::DELETE, EndpointKind::Tasks, &id.to_string(), &[])
            .await
    }

    pub async fn wait(
        &self,
        id: i64,
        poll_interval: Duration,
        cancel: CancellationToken,
    ) -> Result<TaskInfo> {
        loop {
            let info = self.get(id).await?;
            if info.task_status.is_terminal() {
                return Ok(info);
            }
            tokio::select! {
                () = cancel.cancelled() => {
                    return Err(Error::new(
                        ErrorKind::Timeout,
                        format!("cancelled while waiting for task {id}"),
                    ));
                }
                () = tokio::time::sleep(poll_interval) => {}
            }
        }
    }
}
