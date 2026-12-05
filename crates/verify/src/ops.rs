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
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::sync::Arc;

use http::Method;
use hugegraph_client::{AuthConfig, Client};
use hugegraph_common::{Error, ErrorKind, Result, SecretString};
use hugegraph_loader::{
    EdgeMapping, FileFormat, LoadMapping, LoaderBuilder, LoaderConfig, SourceSpec, VertexMapping,
};
use hugegraph_model::{EdgeLabel, NewEdge, NewVertex, PropertyKey, VertexLabel};
use hugegraph_transport::{
    AuthProvider, BasicAuth, DynTransport, HttpRequest, HttpTransport, HttpTransportConfig, NoAuth,
};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

pub async fn dispatch(request: Value) -> Value {
    match call(&request).await {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(err) => json!({ "ok": false, "error": err.to_string() }),
    }
}

pub async fn dispatch_bytes(request: &[u8]) -> String {
    let Ok(parsed) = serde_json::from_slice::<Value>(request) else {
        return json!({ "ok": false, "error": "invalid request JSON" }).to_string();
    };
    dispatch(parsed).await.to_string()
}

async fn call(request: &Value) -> Result<Value> {
    let op = req_str(request, "op")?;
    match op.as_str() {
        "request" => raw_request(request).await,
        "version" => Ok(json!(client(request)?.version().await?)),
        "graph.list" => Ok(json!(client(request)?.graphs().list().await?)),
        "graph.get" => {
            let c = client(request)?;
            let name = optional_str(request, "name").unwrap_or_else(|| c.resolver().graph.clone());
            Ok(json!(c.graphs().get(&name).await?))
        }
        "graph.create" => {
            let c = client(request)?;
            let name = req_str(request, "name")?;
            let cfg = request
                .get("config")
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or_else(|| json!({}));
            Ok(json!(c.graphs().create(&name, &cfg).await?))
        }
        "graph.clear" => {
            let c = client(request)?;
            let name = optional_str(request, "name").unwrap_or_else(|| c.resolver().graph.clone());
            c.graphs()
                .clear(&name, "I'm sure to delete all data")
                .await?;
            Ok(json!({ "cleared": name }))
        }
        "schema.property_key" => {
            let body = req_value(request, "body")?;
            let pk: PropertyKey = serde_json::from_value(body)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
            Ok(client(request)?.schema().create_property_key(&pk).await?)
        }
        "schema.vertex_label" => {
            let body = req_value(request, "body")?;
            let vl: VertexLabel = serde_json::from_value(body)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
            Ok(json!(
                client(request)?.schema().create_vertex_label(&vl).await?
            ))
        }
        "schema.edge_label" => {
            let body = req_value(request, "body")?;
            let el: EdgeLabel = serde_json::from_value(body)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
            Ok(json!(
                client(request)?.schema().create_edge_label(&el).await?
            ))
        }
        "vertices" => {
            let body = req_value(request, "body")?;
            let items: Vec<NewVertex> = serde_json::from_value(body)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
            Ok(json!(
                client(request)?.graph().create_vertices(&items).await?
            ))
        }
        "edges" => {
            let body = req_value(request, "body")?;
            let items: Vec<NewEdge> = serde_json::from_value(body)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
            Ok(json!(client(request)?.graph().create_edges(&items).await?))
        }
        "gremlin" => {
            let script = req_str(request, "script")?;
            let res = client(request)?
                .gremlin()
                .execute_raw(&script, Default::default())
                .await?;
            Ok(json!(res))
        }
        "import" => import_file(request).await,
        other => Err(Error::new(
            ErrorKind::Validation,
            format!("unknown bridge operation `{other}`"),
        )),
    }
}

async fn raw_request(request: &Value) -> Result<Value> {
    let method_str = req_str(request, "method")?;
    let method = Method::from_bytes(method_str.as_bytes())
        .map_err(|e| Error::new(ErrorKind::Validation, e.to_string()))?;
    let base = req_str(request, "url")?;
    let path = req_str(request, "path")?;

    let mut cfg = HttpTransportConfig::new(base);
    cfg.timeout = std::time::Duration::from_secs(60);
    let auth: Arc<dyn AuthProvider> = match (
        optional_str(request, "user"),
        optional_str(request, "password"),
    ) {
        (Some(u), Some(p)) if !u.is_empty() => Arc::new(BasicAuth::new(&u, &SecretString::new(p))),
        _ => Arc::new(NoAuth),
    };
    let transport = HttpTransport::new(cfg)?.with_auth(auth);

    let normalized_path = if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    };
    let mut req = HttpRequest::new(method, normalized_path);
    if let Some(q) = request.get("query").and_then(Value::as_object) {
        for (k, v) in q {
            let val = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            req = req.with_query(k.clone(), val);
        }
    }
    if let Some(body) = request.get("body").filter(|v| !v.is_null()) {
        let bytes =
            serde_json::to_vec(body).map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
        req = req.with_json_bytes(bytes);
    }

    let resp = transport.send_boxed(req).await?;
    if !resp.status.is_success() {
        return Err(hugegraph_transport::map_rest_error(resp.status, &resp.body));
    }
    if resp.body.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&resp.body).or_else(|_| {
        Ok(Value::String(
            String::from_utf8_lossy(&resp.body).into_owned(),
        ))
    })
}

async fn import_file(request: &Value) -> Result<Value> {
    let c = client(request)?;
    let path = req_str(request, "path")?;
    let label = req_str(request, "label")?;
    let edges = request
        .get("edges")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let batch_size = request
        .get("batch_size")
        .and_then(Value::as_u64)
        .unwrap_or(500) as usize;
    let concurrency = request
        .get("threads")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as usize;

    let src = SourceSpec {
        id: "ffi".to_owned(),
        kind: "file".to_owned(),
        path,
        format: FileFormat::Csv,
        header: Vec::new(),
        skipped_regex: None,
    };
    let mut mapping = LoadMapping {
        sources: vec![src],
        ..LoadMapping::default()
    };
    if edges {
        let source_field = req_str(request, "source_field")?;
        let target_field = req_str(request, "target_field")?;
        let source_label =
            optional_str(request, "source_label").unwrap_or_else(|| "person".to_owned());
        let target_label =
            optional_str(request, "target_label").unwrap_or_else(|| source_label.clone());
        mapping.edges.push(EdgeMapping {
            source: "ffi".to_owned(),
            label,
            source_label,
            target_label,
            source_field,
            target_field,
            ..EdgeMapping::default()
        });
    } else {
        mapping.vertices.push(VertexMapping {
            source: "ffi".to_owned(),
            label,
            id_field: optional_str(request, "id_field"),
            ..VertexMapping::default()
        });
    }

    let report = LoaderBuilder::new(c, mapping)
        .with_config(LoaderConfig {
            batch_size: batch_size.max(1),
            workers: concurrency,
            ..LoaderConfig::default()
        })
        .run(CancellationToken::new())
        .await?;
    if report.failures > 0 {
        return Err(Error::new(
            ErrorKind::Validation,
            format!("{} records failed to load", report.failures),
        ));
    }
    Ok(json!({
        "vertices_loaded": report.vertices_loaded,
        "edges_loaded": report.edges_loaded,
        "failures": report.failures,
    }))
}

fn client(request: &Value) -> Result<Client> {
    let base = req_str(request, "url")?;
    let graph = optional_str(request, "graph").unwrap_or_else(|| "hugegraph".to_owned());
    let space = optional_str(request, "space").unwrap_or_else(|| "DEFAULT".to_owned());
    let mut builder = Client::builder(base).graphspace(space).graph(graph);
    if let (Some(u), Some(p)) = (
        optional_str(request, "user"),
        optional_str(request, "password"),
    ) && !u.is_empty()
    {
        builder = builder.auth(AuthConfig::Basic {
            username: u,
            password: SecretString::new(p),
        });
    }
    builder.build()
}

fn req_str(request: &Value, key: &str) -> Result<String> {
    optional_str(request, key).ok_or_else(|| {
        Error::new(
            ErrorKind::Validation,
            format!("missing string field `{key}`"),
        )
    })
}

fn optional_str(request: &Value, key: &str) -> Option<String> {
    request
        .get(key)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn req_value(request: &Value, key: &str) -> Result<Value> {
    request
        .get(key)
        .filter(|v| !v.is_null())
        .cloned()
        .ok_or_else(|| Error::new(ErrorKind::Validation, format!("missing field `{key}`")))
}
