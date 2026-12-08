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
use hugegraph_common::{ErrorKind, Result};
use hugegraph_model::schema::{
    EdgeLabel, IndexLabel, PropertyKey, SchemaDiff, SchemaSnapshot, SchemaSpec, VertexLabel,
    groovy::parse_groovy_schema,
};
use hugegraph_transport::{EndpointKind, HttpRequest, decode_json_checked, map_rest_error};
use serde::Deserialize;
use serde_json::{Value as JsonValue, json};

use crate::Client;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserdataAction {
    Append,
    Eliminate,
}

impl UserdataAction {
    pub fn as_query_str(self) -> &'static str {
        match self {
            Self::Append => "append",
            Self::Eliminate => "eliminate",
        }
    }
}

#[derive(Debug, Deserialize)]
struct TaskIdResponse {
    #[serde(default)]
    task_id: Option<i64>,
}

#[derive(Debug, Clone, Copy)]
pub struct SchemaHandle<'a> {
    pub(crate) client: &'a Client,
}

#[derive(Debug, Deserialize)]
struct PropertyKeysWrap {
    #[serde(default)]
    propertykeys: Vec<PropertyKey>,
}

#[derive(Debug, Deserialize)]
struct VertexLabelsWrap {
    #[serde(default)]
    vertexlabels: Vec<VertexLabel>,
}

#[derive(Debug, Deserialize)]
struct EdgeLabelsWrap {
    #[serde(default)]
    edgelabels: Vec<EdgeLabel>,
}

#[derive(Debug, Deserialize)]
struct IndexLabelsWrap {
    #[serde(default)]
    indexlabels: Vec<IndexLabel>,
}

impl<'a> SchemaHandle<'a> {
    pub async fn snapshot(&self) -> Result<SchemaSnapshot> {
        self.client.get_json(EndpointKind::Schema, "", &[]).await
    }

    pub async fn list_property_keys(&self) -> Result<Vec<PropertyKey>> {
        let wrap: PropertyKeysWrap = self
            .client
            .get_json(EndpointKind::Schema, "propertykeys", &[])
            .await?;
        Ok(wrap.propertykeys)
    }

    pub async fn get_property_key(&self, name: &str) -> Result<PropertyKey> {
        self.client
            .get_json(EndpointKind::Schema, &format!("propertykeys/{name}"), &[])
            .await
    }

    pub async fn create_property_key(&self, pk: &PropertyKey) -> Result<JsonValue> {
        self.client
            .send_json(Method::POST, EndpointKind::Schema, "propertykeys", &[], pk)
            .await
    }

    pub async fn delete_property_key(&self, name: &str) -> Result<()> {
        self.client
            .send_empty(
                Method::DELETE,
                EndpointKind::Schema,
                &format!("propertykeys/{name}"),
                &[],
            )
            .await
    }

    pub async fn update_property_key_userdata(
        &self,
        name: &str,
        userdata: &BTreeMap<String, JsonValue>,
        action: UserdataAction,
    ) -> Result<JsonValue> {
        let body = json!({
            "name": name,
            "userdata": userdata,
        });
        self.client
            .send_json(
                Method::PUT,
                EndpointKind::Schema,
                &format!("propertykeys/{name}"),
                &[("action", action.as_query_str().to_owned())],
                &body,
            )
            .await
    }

    pub async fn list_vertex_labels(&self) -> Result<Vec<VertexLabel>> {
        let wrap: VertexLabelsWrap = self
            .client
            .get_json(EndpointKind::Schema, "vertexlabels", &[])
            .await?;
        Ok(wrap.vertexlabels)
    }

    pub async fn get_vertex_label(&self, name: &str) -> Result<VertexLabel> {
        self.client
            .get_json(EndpointKind::Schema, &format!("vertexlabels/{name}"), &[])
            .await
    }

    pub async fn create_vertex_label(&self, vl: &VertexLabel) -> Result<VertexLabel> {
        self.client
            .send_json(Method::POST, EndpointKind::Schema, "vertexlabels", &[], vl)
            .await
    }

    pub async fn append_vertex_label(
        &self,
        name: &str,
        properties: &[String],
    ) -> Result<VertexLabel> {
        let body = json!({
            "name": name,
            "properties": properties,
        });
        self.client
            .send_json(
                Method::PUT,
                EndpointKind::Schema,
                &format!("vertexlabels/{name}"),
                &[("action", "append".to_owned())],
                &body,
            )
            .await
    }

    pub async fn delete_vertex_label(&self, name: &str) -> Result<()> {
        self.client
            .send_empty(
                Method::DELETE,
                EndpointKind::Schema,
                &format!("vertexlabels/{name}"),
                &[],
            )
            .await
    }

    pub async fn list_edge_labels(&self) -> Result<Vec<EdgeLabel>> {
        let wrap: EdgeLabelsWrap = self
            .client
            .get_json(EndpointKind::Schema, "edgelabels", &[])
            .await?;
        Ok(wrap.edgelabels)
    }

    pub async fn get_edge_label(&self, name: &str) -> Result<EdgeLabel> {
        self.client
            .get_json(EndpointKind::Schema, &format!("edgelabels/{name}"), &[])
            .await
    }

    pub async fn create_edge_label(&self, el: &EdgeLabel) -> Result<EdgeLabel> {
        self.client
            .send_json(Method::POST, EndpointKind::Schema, "edgelabels", &[], el)
            .await
    }

    pub async fn append_edge_label(&self, name: &str, properties: &[String]) -> Result<EdgeLabel> {
        let body = json!({
            "name": name,
            "properties": properties,
        });
        self.client
            .send_json(
                Method::PUT,
                EndpointKind::Schema,
                &format!("edgelabels/{name}"),
                &[("action", "append".to_owned())],
                &body,
            )
            .await
    }

    pub async fn delete_edge_label(&self, name: &str) -> Result<()> {
        self.client
            .send_empty(
                Method::DELETE,
                EndpointKind::Schema,
                &format!("edgelabels/{name}"),
                &[],
            )
            .await
    }

    pub async fn list_index_labels(&self) -> Result<Vec<IndexLabel>> {
        let wrap: IndexLabelsWrap = self
            .client
            .get_json(EndpointKind::Schema, "indexlabels", &[])
            .await?;
        Ok(wrap.indexlabels)
    }

    pub async fn get_index_label(&self, name: &str) -> Result<IndexLabel> {
        self.client
            .get_json(EndpointKind::Schema, &format!("indexlabels/{name}"), &[])
            .await
    }

    pub async fn create_index_label(&self, il: &IndexLabel) -> Result<JsonValue> {
        self.client
            .send_json(Method::POST, EndpointKind::Schema, "indexlabels", &[], il)
            .await
    }

    pub async fn delete_index_label(&self, name: &str) -> Result<()> {
        self.client
            .send_empty(
                Method::DELETE,
                EndpointKind::Schema,
                &format!("indexlabels/{name}"),
                &[],
            )
            .await
    }

    pub async fn update_index_label_userdata(
        &self,
        name: &str,
        userdata: &BTreeMap<String, JsonValue>,
        action: UserdataAction,
    ) -> Result<JsonValue> {
        let body = json!({
            "name": name,
            "userdata": userdata,
        });
        self.client
            .send_json(
                Method::PUT,
                EndpointKind::Schema,
                &format!("indexlabels/{name}"),
                &[("action", action.as_query_str().to_owned())],
                &body,
            )
            .await
    }

    pub async fn create_index_label_task(&self, il: &IndexLabel) -> Result<Option<i64>> {
        let resp = self.create_index_label(il).await?;
        Ok(resp.get("task_id").and_then(JsonValue::as_i64))
    }

    pub async fn delete_index_label_task(&self, name: &str) -> Result<Option<i64>> {
        let req = HttpRequest::new(
            Method::DELETE,
            self.client
                .inner
                .resolver
                .resolve(EndpointKind::Schema, &format!("indexlabels/{name}")),
        );
        let resp = self.client.inner.transport.send_boxed(req).await?;
        if resp.body.is_empty() {
            if !resp.status.is_success() {
                return Err(map_rest_error(resp.status, &resp.body));
            }
            return Ok(None);
        }
        let parsed: TaskIdResponse = decode_json_checked(resp.status, &resp.body)?;
        Ok(parsed.task_id)
    }

    pub async fn apply(&self, spec: &SchemaSpec) -> Result<SchemaDiff> {
        let current = self.snapshot().await?;
        let diff = spec.diff_against(&current);
        for pk in &diff.create_property_keys {
            self.create_property_key(pk).await?;
        }
        for vl in &diff.create_vertex_labels {
            self.create_vertex_label(vl).await?;
        }
        for (name, props) in &diff.append_vertex_properties {
            self.append_vertex_label(name, props).await?;
        }
        for el in &diff.create_edge_labels {
            self.create_edge_label(el).await?;
        }
        for (name, props) in &diff.append_edge_properties {
            self.append_edge_label(name, props).await?;
        }
        for il in &diff.create_index_labels {
            self.create_index_label(il).await?;
        }
        Ok(diff)
    }

    pub async fn apply_groovy(&self, groovy: &str) -> Result<SchemaDiff> {
        let spec = parse_groovy_schema(groovy)?;
        self.apply(&spec).await
    }

    pub async fn ensure_property_key(&self, pk: &PropertyKey) -> Result<PropertyKey> {
        match self.get_property_key(&pk.name).await {
            Ok(existing) => Ok(existing),
            Err(err) if err.kind == ErrorKind::NotFound => {
                let _ = self.create_property_key(pk).await?;
                match self.get_property_key(&pk.name).await {
                    Ok(created) => Ok(created),
                    Err(e) if e.kind == ErrorKind::NotFound => Ok(pk.clone()),
                    Err(e) => Err(e),
                }
            }
            Err(err) => Err(err),
        }
    }

    pub async fn ensure_vertex_label(&self, vl: &VertexLabel) -> Result<VertexLabel> {
        match self.get_vertex_label(&vl.name).await {
            Ok(existing) => Ok(existing),
            Err(err) if err.kind == ErrorKind::NotFound => self.create_vertex_label(vl).await,
            Err(err) => Err(err),
        }
    }

    pub async fn ensure_edge_label(&self, el: &EdgeLabel) -> Result<EdgeLabel> {
        match self.get_edge_label(&el.name).await {
            Ok(existing) => Ok(existing),
            Err(err) if err.kind == ErrorKind::NotFound => self.create_edge_label(el).await,
            Err(err) => Err(err),
        }
    }

    pub async fn ensure_index_label(&self, il: &IndexLabel) -> Result<IndexLabel> {
        match self.get_index_label(&il.name).await {
            Ok(existing) => Ok(existing),
            Err(err) if err.kind == ErrorKind::NotFound => {
                let _ = self.create_index_label(il).await?;
                match self.get_index_label(&il.name).await {
                    Ok(created) => Ok(created),
                    Err(e) if e.kind == ErrorKind::NotFound => Ok(il.clone()),
                    Err(e) => Err(e),
                }
            }
            Err(err) => Err(err),
        }
    }
}
