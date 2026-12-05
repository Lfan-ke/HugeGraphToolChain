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

use http::Method;
use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_model::{
    AuthAccess, AuthBelong, AuthGroup, AuthProject, AuthTarget, AuthUser, GraphSpace,
    GraphSpaceCreateRequest, LoginRequest, LoginResponse,
};
use hugegraph_transport::EndpointKind;
use serde::Deserialize;
use serde_json::{Value as JsonValue, json};

use crate::Client;

#[derive(Debug, Deserialize)]
struct UsersWrap {
    #[serde(default)]
    users: Vec<AuthUser>,
}

#[derive(Debug, Deserialize)]
struct GroupsWrap {
    #[serde(default)]
    groups: Vec<AuthGroup>,
}

#[derive(Debug, Deserialize)]
struct TargetsWrap {
    #[serde(default)]
    targets: Vec<AuthTarget>,
}

#[derive(Debug, Deserialize)]
struct BelongsWrap {
    #[serde(default)]
    belongs: Vec<AuthBelong>,
}

#[derive(Debug, Deserialize)]
struct AccessesWrap {
    #[serde(default)]
    accesses: Vec<AuthAccess>,
}

#[derive(Debug, Deserialize)]
struct ProjectsWrap {
    #[serde(default)]
    projects: Vec<AuthProject>,
}

#[derive(Debug, Clone, Copy)]
pub struct AuthHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> AuthHandle<'a> {
    pub async fn login(&self, req: &LoginRequest) -> Result<LoginResponse> {
        self.client
            .send_json(Method::POST, EndpointKind::Auth, "login", &[], req)
            .await
    }

    pub async fn logout(&self) -> Result<()> {
        self.client
            .send_empty(Method::DELETE, EndpointKind::Auth, "logout", &[])
            .await
    }

    pub async fn verify(&self) -> Result<JsonValue> {
        self.client
            .get_json(EndpointKind::Auth, "verify", &[])
            .await
    }

    pub async fn list_users(&self) -> Result<Vec<AuthUser>> {
        let wrap: UsersWrap = self
            .client
            .get_json(EndpointKind::Auth, "users", &[])
            .await?;
        Ok(wrap.users)
    }

    pub async fn create_user(&self, user: &AuthUser, password: &str) -> Result<AuthUser> {
        let mut body = serde_json::to_value(user).unwrap_or_else(|_| json!({}));
        if let Some(obj) = body.as_object_mut() {
            obj.insert(
                "user_password".to_owned(),
                JsonValue::String(password.to_owned()),
            );
        }
        self.client
            .send_json(Method::POST, EndpointKind::Auth, "users", &[], &body)
            .await
    }

    pub async fn list_groups(&self) -> Result<Vec<AuthGroup>> {
        let wrap: GroupsWrap = self
            .client
            .get_json(EndpointKind::Auth, "groups", &[])
            .await?;
        Ok(wrap.groups)
    }

    pub async fn create_group(&self, group: &AuthGroup) -> Result<AuthGroup> {
        self.client
            .send_json(Method::POST, EndpointKind::Auth, "groups", &[], group)
            .await
    }

    pub async fn list_targets(&self) -> Result<Vec<AuthTarget>> {
        let wrap: TargetsWrap = self
            .client
            .get_json(EndpointKind::Auth, "targets", &[])
            .await?;
        Ok(wrap.targets)
    }

    pub async fn create_target(&self, target: &AuthTarget) -> Result<AuthTarget> {
        self.client
            .send_json(Method::POST, EndpointKind::Auth, "targets", &[], target)
            .await
    }

    pub async fn list_belongs(&self) -> Result<Vec<AuthBelong>> {
        let wrap: BelongsWrap = self
            .client
            .get_json(EndpointKind::Auth, "belongs", &[])
            .await?;
        Ok(wrap.belongs)
    }

    pub async fn create_belong(&self, belong: &AuthBelong) -> Result<AuthBelong> {
        self.client
            .send_json(Method::POST, EndpointKind::Auth, "belongs", &[], belong)
            .await
    }

    pub async fn list_accesses(&self) -> Result<Vec<AuthAccess>> {
        let wrap: AccessesWrap = self
            .client
            .get_json(EndpointKind::Auth, "accesses", &[])
            .await?;
        Ok(wrap.accesses)
    }

    pub async fn create_access(&self, access: &AuthAccess) -> Result<AuthAccess> {
        self.client
            .send_json(Method::POST, EndpointKind::Auth, "accesses", &[], access)
            .await
    }

    pub async fn list_projects(&self) -> Result<Vec<AuthProject>> {
        let wrap: ProjectsWrap = self
            .client
            .get_json(EndpointKind::Auth, "projects", &[])
            .await?;
        Ok(wrap.projects)
    }

    pub async fn create_project(&self, project: &AuthProject) -> Result<AuthProject> {
        self.client
            .send_json(Method::POST, EndpointKind::Auth, "projects", &[], project)
            .await
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpacesHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> SpacesHandle<'a> {
    fn ensure_supported(&self) -> Result<()> {
        if !self.client.inner.capabilities.supports_graph_spaces {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "GraphSpace API requires HugeGraph >= 1.7 (GraphSpace or Modern profile)",
            ));
        }
        Ok(())
    }

    pub async fn list(&self) -> Result<Vec<String>> {
        self.ensure_supported()?;
        let map: BTreeMap<String, JsonValue> = self
            .client
            .get_json(EndpointKind::GraphSpaces, "", &[])
            .await?;
        Ok(map.into_keys().collect())
    }

    pub async fn get(&self, name: &str) -> Result<GraphSpace> {
        self.ensure_supported()?;
        self.client
            .get_json(EndpointKind::GraphSpaces, name, &[])
            .await
    }

    pub async fn create(&self, req: &GraphSpaceCreateRequest) -> Result<GraphSpace> {
        self.ensure_supported()?;
        self.client
            .send_json(Method::POST, EndpointKind::GraphSpaces, "", &[], req)
            .await
    }

    pub async fn delete(&self, name: &str) -> Result<()> {
        self.ensure_supported()?;
        self.client
            .send_empty(Method::DELETE, EndpointKind::GraphSpaces, name, &[])
            .await
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VariablesHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> VariablesHandle<'a> {
    pub async fn all(&self) -> Result<BTreeMap<String, JsonValue>> {
        let path = format!("{}/variables", self.client.inner.resolver.graph_prefix());
        let resp = self
            .client
            .inner
            .transport
            .send_boxed(hugegraph_transport::HttpRequest::new(Method::GET, path))
            .await?;
        hugegraph_transport::decode_json_checked(resp.status, &resp.body)
    }

    pub async fn set(&self, key: &str, value: &JsonValue) -> Result<JsonValue> {
        let path = format!(
            "{}/variables/{key}",
            self.client.inner.resolver.graph_prefix()
        );
        let bytes = serde_json::to_vec(&json!({ "data": value })).unwrap_or_default();
        let req = hugegraph_transport::HttpRequest::new(Method::PUT, path).with_json_bytes(bytes);
        let resp = self.client.inner.transport.send_boxed(req).await?;
        hugegraph_transport::decode_json_checked(resp.status, &resp.body)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MetricsHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> MetricsHandle<'a> {
    pub async fn json(&self) -> Result<JsonValue> {
        let req = hugegraph_transport::HttpRequest::new(Method::GET, "/metrics")
            .with_query("type", "json");
        let resp = self.client.inner.transport.send_boxed(req).await?;
        hugegraph_transport::decode_json_checked(resp.status, &resp.body)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WhiteIpHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> WhiteIpHandle<'a> {
    pub async fn get(&self) -> Result<JsonValue> {
        let resp = self
            .client
            .inner
            .transport
            .send_boxed(hugegraph_transport::HttpRequest::new(
                Method::GET,
                "/white-ip-list",
            ))
            .await?;
        hugegraph_transport::decode_json_checked(resp.status, &resp.body)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct KvStoreHandle<'a> {
    pub(crate) client: &'a Client,
}

impl<'a> KvStoreHandle<'a> {
    pub async fn get(&self, key: &str) -> Result<JsonValue> {
        let path = format!(
            "{}/kvstore/{key}",
            self.client.inner.resolver.graph_prefix()
        );
        let resp = self
            .client
            .inner
            .transport
            .send_boxed(hugegraph_transport::HttpRequest::new(Method::GET, path))
            .await?;
        hugegraph_transport::decode_json_checked(resp.status, &resp.body)
    }
}
