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

pub mod admin;
pub mod graph;
pub mod graphs;
pub mod query;
pub mod schema;
pub mod session;
pub mod tasks;
pub mod traverser;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use gremlin::{GremlinError, GremlinRequest, GremlinTransport, ResultSet};
use http::Method;
use hugegraph_common::{Error, ErrorKind, Result, RetryPolicy, SecretString};
use hugegraph_model::VersionInfo;
use hugegraph_transport::{
    AuthProvider, BasicAuth, DynTransport, EndpointKind, HttpRequest, HttpTransport,
    HttpTransportConfig, NoAuth, OutboundPolicy, RequestObserver, RouteProfile, RouteResolver,
    ServerCapabilities, TokenAuth, TokenLoginAuth, decode_json_checked,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub use admin::{
    AuthHandle, KvStoreHandle, MetricsHandle, SpacesHandle, VariablesHandle, WhiteIpHandle,
};
pub use graph::{EdgeQuery, GraphHandle, PropertyAction, VertexQuery};
pub use graphs::{GraphModeGuard, GraphsHandle};
pub use gremlin;
pub use query::{CypherHandle, GremlinHandle};
pub use schema::{SchemaHandle, UserdataAction};
pub use session::{CypherResult, GraphSession};
pub use tasks::TasksHandle;
pub use traverser::TraverserHandle;

#[derive(Debug, Clone)]
pub enum AuthConfig {
    None,
    Basic {
        username: String,
        password: SecretString,
    },
    Token(SecretString),
    TokenLogin {
        username: String,
        password: SecretString,
    },
}

pub type Auth = AuthConfig;

impl AuthConfig {
    pub fn basic(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self::Basic {
            username: username.into(),
            password: SecretString::new(password),
        }
    }

    pub fn token(token: impl Into<String>) -> Self {
        Self::Token(SecretString::new(token))
    }

    pub fn token_login(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self::TokenLogin {
            username: username.into(),
            password: SecretString::new(password),
        }
    }
}

pub struct ClientBuilder {
    base_url: String,
    graphspace: Option<String>,
    graph: String,
    profile: Option<RouteProfile>,
    auth: AuthConfig,
    timeout: Duration,
    retry: RetryPolicy,
    ca_cert_pem: Option<Vec<u8>>,
    observer: Option<Arc<dyn RequestObserver>>,
    transport: Option<Arc<dyn DynTransport>>,
    outbound_policy: OutboundPolicy,
}

impl std::fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("base_url", &self.base_url)
            .field("graphspace", &self.graphspace)
            .field("graph", &self.graph)
            .field("profile", &self.profile)
            .finish()
    }
}

impl ClientBuilder {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            graphspace: None,
            graph: "hugegraph".to_owned(),
            profile: None,
            auth: AuthConfig::None,
            timeout: Duration::from_secs(30),
            retry: RetryPolicy::default(),
            ca_cert_pem: None,
            observer: None,
            transport: None,
            outbound_policy: OutboundPolicy::default(),
        }
    }

    pub fn graphspace(mut self, space: impl Into<String>) -> Self {
        self.graphspace = Some(space.into());
        self
    }

    pub fn graph(mut self, graph: impl Into<String>) -> Self {
        self.graph = graph.into();
        self
    }

    pub fn profile(mut self, profile: RouteProfile) -> Self {
        self.profile = Some(profile);
        self
    }

    pub fn auth(mut self, auth: AuthConfig) -> Self {
        self.auth = auth;
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn retry(mut self, retry: RetryPolicy) -> Self {
        self.retry = retry;
        self
    }

    pub fn ca_cert_pem(mut self, pem: Vec<u8>) -> Self {
        self.ca_cert_pem = Some(pem);
        self
    }

    pub fn ca_cert_path(mut self, path: &std::path::Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(|e| {
            Error::new(ErrorKind::Io, format!("failed to read CA cert: {e}"))
                .with_file(path.display().to_string())
                .with_source(e)
        })?;
        self.ca_cert_pem = Some(bytes);
        Ok(self)
    }

    pub fn observer(mut self, observer: Arc<dyn RequestObserver>) -> Self {
        self.observer = Some(observer);
        self
    }

    pub fn transport(mut self, transport: Arc<dyn DynTransport>) -> Self {
        self.transport = Some(transport);
        self
    }

    pub fn outbound_policy(mut self, policy: OutboundPolicy) -> Self {
        self.outbound_policy = policy;
        self
    }

    pub fn build(self) -> Result<Client> {
        let profile = self.profile.unwrap_or_else(|| {
            if self.graphspace.is_some() {
                RouteProfile::GraphSpace
            } else {
                RouteProfile::Legacy
            }
        });
        let resolver = build_resolver(profile, self.graphspace.as_deref(), &self.graph);
        let transport = self.build_transport(&resolver)?;
        let capabilities = capabilities_for_profile(profile);
        Ok(Client {
            inner: Arc::new(ClientInner {
                transport,
                resolver,
                capabilities,
            }),
        })
    }

    pub async fn connect(self) -> Result<Client> {
        let initial_profile = self.profile.unwrap_or_else(|| {
            if self.graphspace.is_some() {
                RouteProfile::GraphSpace
            } else {
                RouteProfile::Legacy
            }
        });
        let probe_resolver =
            build_resolver(initial_profile, self.graphspace.as_deref(), &self.graph);
        let transport = self.build_transport(&probe_resolver)?;

        let resp = transport
            .send_boxed(HttpRequest::new(Method::GET, "/versions"))
            .await?;
        let version_info: VersionInfo = decode_json_checked(resp.status, &resp.body)?;
        let detected_profile = self
            .profile
            .unwrap_or_else(|| detect_profile(&version_info));
        let resolver = build_resolver(detected_profile, self.graphspace.as_deref(), &self.graph);
        let capabilities = capabilities_for_profile(detected_profile);

        Ok(Client {
            inner: Arc::new(ClientInner {
                transport,
                resolver,
                capabilities,
            }),
        })
    }

    fn build_transport(&self, resolver: &RouteResolver) -> Result<Arc<dyn DynTransport>> {
        if let Some(t) = &self.transport {
            return Ok(Arc::clone(t));
        }
        let mut cfg = HttpTransportConfig::new(&self.base_url);
        cfg.timeout = self.timeout;
        cfg.retry = self.retry;
        cfg.ca_cert_pem = self.ca_cert_pem.clone();
        cfg.outbound_policy = self.outbound_policy.clone();

        let auth: Arc<dyn AuthProvider> = match &self.auth {
            AuthConfig::None => Arc::new(NoAuth),
            AuthConfig::Basic { username, password } => {
                Arc::new(BasicAuth::new(username, password))
            }
            AuthConfig::Token(tok) => Arc::new(TokenAuth::new(tok.clone())),
            AuthConfig::TokenLogin { username, password } => {
                let login_path = resolver.resolve(EndpointKind::Auth, "login");
                Arc::new(TokenLoginAuth::new(login_path, username, password.clone()))
            }
        };

        let mut http = HttpTransport::new(cfg)?.with_auth(auth);
        if let Some(obs) = &self.observer {
            http = http.with_observer(Arc::clone(obs));
        }
        Ok(Arc::new(http))
    }
}

fn build_resolver(profile: RouteProfile, graphspace: Option<&str>, graph: &str) -> RouteResolver {
    let mut r = RouteResolver::new(profile, graph);
    if let Some(space) = graphspace {
        r = r.with_graphspace(space);
    }
    r
}

fn detect_profile(info: &VersionInfo) -> RouteProfile {
    let core = info
        .versions
        .get("core")
        .map(String::as_str)
        .unwrap_or("1.5.0");
    let api = info
        .versions
        .get("api")
        .map(String::as_str)
        .unwrap_or("0.60");
    if parse_minor(api) >= (0, 72) {
        RouteProfile::Modern
    } else if parse_minor(core) >= (1, 7) {
        RouteProfile::GraphSpace
    } else {
        RouteProfile::Legacy
    }
}

fn parse_minor(v: &str) -> (u32, u32) {
    let mut parts = v.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor)
}

fn capabilities_for_profile(profile: RouteProfile) -> ServerCapabilities {
    match profile {
        RouteProfile::Legacy => ServerCapabilities {
            profile,
            supports_graph_spaces: false,
            supports_cypher: false,
            supports_auth_v2: false,
        },
        RouteProfile::GraphSpace => ServerCapabilities {
            profile,
            supports_graph_spaces: true,
            supports_cypher: true,
            supports_auth_v2: true,
        },
        _ => ServerCapabilities {
            profile,
            supports_graph_spaces: true,
            supports_cypher: true,
            supports_auth_v2: true,
        },
    }
}

pub(crate) struct ClientInner {
    pub(crate) transport: Arc<dyn DynTransport>,
    pub(crate) resolver: RouteResolver,
    pub(crate) capabilities: ServerCapabilities,
}

#[derive(Clone)]
pub struct Client {
    pub(crate) inner: Arc<ClientInner>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("resolver", &self.inner.resolver)
            .field("capabilities", &self.inner.capabilities)
            .finish()
    }
}

impl Client {
    pub fn builder(base_url: impl Into<String>) -> ClientBuilder {
        ClientBuilder::new(base_url)
    }

    pub fn capabilities(&self) -> &ServerCapabilities {
        &self.inner.capabilities
    }

    pub fn resolver(&self) -> &RouteResolver {
        &self.inner.resolver
    }

    pub async fn version(&self) -> Result<VersionInfo> {
        self.get_json(EndpointKind::Versions, "", &[]).await
    }

    pub fn schema(&self) -> SchemaHandle<'_> {
        SchemaHandle { client: self }
    }

    pub fn graph(&self) -> GraphHandle<'_> {
        GraphHandle { client: self }
    }

    pub fn gremlin(&self) -> GremlinHandle<'_> {
        GremlinHandle { client: self }
    }

    pub fn cypher(&self) -> CypherHandle<'_> {
        CypherHandle { client: self }
    }

    pub fn traverser(&self) -> TraverserHandle<'_> {
        TraverserHandle { client: self }
    }

    pub fn tasks(&self) -> TasksHandle<'_> {
        TasksHandle { client: self }
    }

    pub fn graphs(&self) -> GraphsHandle<'_> {
        GraphsHandle { client: self }
    }

    pub fn auth(&self) -> AuthHandle<'_> {
        AuthHandle { client: self }
    }

    pub fn spaces(&self) -> SpacesHandle<'_> {
        SpacesHandle { client: self }
    }

    pub fn variables(&self) -> VariablesHandle<'_> {
        VariablesHandle { client: self }
    }

    pub fn metrics(&self) -> MetricsHandle<'_> {
        MetricsHandle { client: self }
    }

    pub fn white_ip(&self) -> WhiteIpHandle<'_> {
        WhiteIpHandle { client: self }
    }

    pub fn kvstore(&self) -> KvStoreHandle<'_> {
        KvStoreHandle { client: self }
    }

    pub(crate) async fn get_json<T: DeserializeOwned>(
        &self,
        kind: EndpointKind,
        suffix: &str,
        query: &[(&str, String)],
    ) -> Result<T> {
        let mut req = HttpRequest::new(Method::GET, self.inner.resolver.resolve(kind, suffix));
        for (k, v) in query {
            req = req.with_query(*k, v.clone());
        }
        let resp = self.inner.transport.send_boxed(req).await?;
        decode_json_checked(resp.status, &resp.body)
    }

    pub(crate) async fn send_json<B: Serialize, T: DeserializeOwned>(
        &self,
        method: Method,
        kind: EndpointKind,
        suffix: &str,
        query: &[(&str, String)],
        body: &B,
    ) -> Result<T> {
        let bytes = serde_json::to_vec(body).map_err(|e| {
            Error::new(ErrorKind::Codec, format!("failed to serialize JSON: {e}")).with_source(e)
        })?;
        let mut req = HttpRequest::new(method, self.inner.resolver.resolve(kind, suffix))
            .with_json_bytes(bytes);
        for (k, v) in query {
            req = req.with_query(*k, v.clone());
        }
        let resp = self.inner.transport.send_boxed(req).await?;
        decode_json_checked(resp.status, &resp.body)
    }

    pub(crate) async fn send_empty(
        &self,
        method: Method,
        kind: EndpointKind,
        suffix: &str,
        query: &[(&str, String)],
    ) -> Result<()> {
        let mut req = HttpRequest::new(method, self.inner.resolver.resolve(kind, suffix));
        for (k, v) in query {
            req = req.with_query(*k, v.clone());
        }
        let resp = self.inner.transport.send_boxed(req).await?;
        if !resp.status.is_success() {
            return Err(hugegraph_transport::map_rest_error(resp.status, &resp.body));
        }
        Ok(())
    }
}

impl GremlinTransport for Client {
    async fn execute(
        &self,
        request: GremlinRequest,
    ) -> std::result::Result<ResultSet, GremlinError> {
        let mut bindings = BTreeMap::new();
        for (k, v) in request.bindings {
            bindings.insert(
                k,
                gremlin::encode_value(&v, gremlin::GraphSonFormat::Untyped),
            );
        }
        let mut aliases = request.aliases;
        if aliases.is_empty() && self.inner.resolver.profile != RouteProfile::Legacy {
            let qualified = match self.inner.resolver.profile {
                RouteProfile::GraphSpace => {
                    let space = self
                        .inner
                        .resolver
                        .graphspace
                        .as_deref()
                        .unwrap_or("DEFAULT");
                    format!("{space}-{}", self.inner.resolver.graph)
                }
                _ => self.inner.resolver.graph.clone(),
            };
            aliases.insert("graph".to_owned(), qualified.clone());
            aliases.insert("g".to_owned(), format!("__g_{qualified}"));
        }
        let payload = serde_json::json!({
            "gremlin": request.gremlin,
            "bindings": bindings,
            "language": request.language,
            "aliases": aliases,
        });
        let resp: serde_json::Value = self
            .send_json(Method::POST, EndpointKind::Gremlin, "", &[], &payload)
            .await
            .map_err(|e| GremlinError::Transport(e.to_string()))?;
        let data = resp
            .get("result")
            .and_then(|r| r.get("data"))
            .and_then(serde_json::Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(gremlin::decode_value)
                    .collect::<std::result::Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(|e| GremlinError::Codec(e.to_string()))?
            .unwrap_or_default();
        Ok(ResultSet {
            data,
            meta: BTreeMap::new(),
        })
    }
}
