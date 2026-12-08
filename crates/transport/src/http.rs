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
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use http::StatusCode;
use hugegraph_common::{Error, ErrorKind, Result, RetryPolicy};
use url::Url;

use crate::auth::{AuthProvider, NoAuth};
use crate::envelope::map_rest_error;
use crate::observer::{NoopObserver, RequestObserver};
use crate::runtime::{AsyncRuntime, TokioRuntime};
use crate::traits::{HttpRequest, HttpResponse, Transport};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundPolicy {
    pub allow_private_networks: bool,
    pub allowed_hosts: Vec<String>,
}

impl Default for OutboundPolicy {
    fn default() -> Self {
        Self::allow_private()
    }
}

impl OutboundPolicy {
    pub fn allow_private() -> Self {
        Self {
            allow_private_networks: true,
            allowed_hosts: Vec::new(),
        }
    }

    pub fn strict_public() -> Self {
        Self {
            allow_private_networks: false,
            allowed_hosts: Vec::new(),
        }
    }

    pub fn allow_host(mut self, host: impl Into<String>) -> Self {
        self.allowed_hosts.push(host.into().to_ascii_lowercase());
        self
    }

    pub fn is_restricted_ip(ip: IpAddr) -> bool {
        is_restricted_ip(ip)
    }

    pub fn check_url(&self, url: &Url) -> Result<()> {
        let scheme = url.scheme();
        if scheme != "http" && scheme != "https" {
            return Err(Error::new(
                ErrorKind::Validation,
                format!("unsupported outbound URL scheme '{scheme}'"),
            ));
        }
        let Some(host) = url.host_str() else {
            return Err(Error::new(
                ErrorKind::Validation,
                "outbound URL missing host",
            ));
        };
        if self.allow_private_networks {
            return Ok(());
        }
        let host_lower = host.trim_matches(['[', ']']).to_ascii_lowercase();
        if self
            .allowed_hosts
            .iter()
            .any(|allowed| allowed == &host_lower)
        {
            return Ok(());
        }
        if host_lower == "localhost" || host_lower.ends_with(".localhost") {
            return Err(Error::new(
                ErrorKind::Validation,
                format!("outbound SSRF policy blocked loopback host '{host}'"),
            ));
        }
        if let Ok(ip) = host_lower.parse::<IpAddr>()
            && is_restricted_ip(ip)
        {
            return Err(Error::new(
                ErrorKind::Validation,
                format!("outbound SSRF policy blocked restricted IP '{ip}'"),
            ));
        }
        Ok(())
    }
}

fn is_restricted_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_restricted_ipv4(v4),
        IpAddr::V6(v6) => is_restricted_ipv6(v6),
    }
}

fn is_restricted_ipv4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_multicast()
        || o[0] == 0
        || o[0] >= 224
        || (o[0] == 100 && (64..=127).contains(&o[1]))
}

fn is_restricted_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_restricted_ipv4(v4);
    }
    let seg0 = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (seg0 & 0xfe00) == 0xfc00
        || (seg0 & 0xffc0) == 0xfe80
}

#[derive(Debug, Clone)]
pub struct HttpTransportConfig {
    pub base_url: String,
    pub timeout: Duration,
    pub retry: RetryPolicy,
    pub ca_cert_pem: Option<Vec<u8>>,
    pub outbound_policy: OutboundPolicy,
}

impl HttpTransportConfig {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            timeout: Duration::from_secs(30),
            retry: RetryPolicy::default(),
            ca_cert_pem: None,
            outbound_policy: OutboundPolicy::default(),
        }
    }

    pub fn with_outbound_policy(mut self, policy: OutboundPolicy) -> Self {
        self.outbound_policy = policy;
        self
    }
}

#[derive(Debug, Clone)]
pub struct HttpTransport {
    client: reqwest::Client,
    base_url: String,
    retry: RetryPolicy,
    auth: Arc<dyn AuthProvider>,
    observer: Arc<dyn RequestObserver>,
    runtime: Arc<dyn AsyncRuntime>,
    outbound_policy: OutboundPolicy,
}

impl std::fmt::Debug for dyn AsyncRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AsyncRuntime")
    }
}

impl HttpTransport {
    pub fn new(config: HttpTransportConfig) -> Result<Self> {
        let base_trimmed = config.base_url.trim_end_matches('/').to_owned();
        let parsed_base = Url::parse(&base_trimmed).map_err(|e| {
            Error::new(ErrorKind::Validation, format!("invalid base URL: {e}"))
                .with_value(&base_trimmed)
                .with_source(e)
        })?;
        config.outbound_policy.check_url(&parsed_base)?;
        let mut builder = reqwest::Client::builder()
            .timeout(config.timeout)
            .gzip(true);
        if let Some(pem) = &config.ca_cert_pem {
            let cert = reqwest::Certificate::from_pem(pem).map_err(|e| {
                Error::new(
                    ErrorKind::Validation,
                    format!("invalid CA certificate PEM: {e}"),
                )
                .with_source(e)
            })?;
            builder = builder.add_root_certificate(cert);
        }
        let client = builder.build().map_err(|e| {
            Error::new(
                ErrorKind::Transport,
                format!("failed to build HTTP client: {e}"),
            )
            .with_source(e)
        })?;
        Ok(Self {
            client,
            base_url: base_trimmed,
            retry: config.retry,
            auth: Arc::new(NoAuth),
            observer: Arc::new(NoopObserver),
            runtime: Arc::new(TokioRuntime),
            outbound_policy: config.outbound_policy,
        })
    }

    pub fn with_auth(mut self, auth: Arc<dyn AuthProvider>) -> Self {
        self.auth = auth;
        self
    }

    pub fn with_observer(mut self, observer: Arc<dyn RequestObserver>) -> Self {
        self.observer = observer;
        self
    }

    fn build_url(&self, req: &HttpRequest) -> Result<Url> {
        let joined = format!("{}/{}", self.base_url, req.path.trim_start_matches('/'));
        let mut url = Url::parse(&joined).map_err(|e| {
            Error::new(ErrorKind::Validation, format!("invalid request URL: {e}"))
                .with_value(&joined)
                .with_source(e)
        })?;
        if !req.query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in &req.query {
                pairs.append_pair(k, v);
            }
        }
        self.outbound_policy.check_url(&url)?;
        Ok(url)
    }

    async fn send_once(&self, req: &HttpRequest) -> Result<HttpResponse> {
        let mut signed = req.clone();
        self.auth.apply(&mut signed).await?;
        let url = self.build_url(&signed)?;

        let mut builder = self.client.request(signed.method.clone(), url);
        for (k, v) in &signed.headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        if let Some(body) = &signed.body {
            builder = builder.body(body.clone());
        }

        let resp = builder.send().await.map_err(|e| {
            let kind = if e.is_timeout() {
                ErrorKind::Timeout
            } else {
                ErrorKind::Transport
            };
            Error::new(kind, format!("HTTP request failed: {e}")).with_source(e)
        })?;

        let status = resp.status();
        let mut headers = BTreeMap::new();
        for (k, v) in resp.headers() {
            if let Ok(val) = v.to_str() {
                headers.insert(k.as_str().to_owned(), val.to_owned());
            }
        }
        let body = resp.bytes().await.map_err(|e| {
            Error::new(
                ErrorKind::Transport,
                format!("failed to read HTTP body: {e}"),
            )
            .with_source(e)
        })?;

        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
    async fn send_with_retry(&self, request: &HttpRequest) -> Result<HttpResponse> {
        let attempts = self.retry.max_attempts.max(1);
        for idx in 0..attempts {
            let attempt = async {
                let resp = self.send_once(request).await?;
                if resp.status == StatusCode::UNAUTHORIZED
                    && self
                        .auth
                        .refresh_on_unauthorized(&self.client, &self.base_url)
                        .await?
                {
                    let retry_resp = self.send_once(request).await?;
                    if retry_resp.status.is_server_error()
                        || retry_resp.status == StatusCode::TOO_MANY_REQUESTS
                    {
                        return Err(map_rest_error(retry_resp.status, &retry_resp.body));
                    }
                    return Ok(retry_resp);
                }
                if resp.status.is_server_error() || resp.status == StatusCode::TOO_MANY_REQUESTS {
                    return Err(map_rest_error(resp.status, &resp.body));
                }
                Ok(resp)
            }
            .await;

            match attempt {
                Ok(resp) => return Ok(resp),
                Err(err) if err.is_retryable() && idx + 1 < attempts => {
                    self.runtime
                        .sleep(self.retry.backoff_for_attempt(idx))
                        .await;
                }
                Err(err) => return Err(err),
            }
        }
        unreachable!("attempts >= 1 guarantees loop returns")
    }
}

impl Transport for HttpTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse> {
        let started = Instant::now();
        self.observer.on_request(&request);
        let res = self.send_with_retry(&request).await;
        let elapsed = started.elapsed();
        match &res {
            Ok(resp) => self.observer.on_response(&request, resp, elapsed),
            Err(err) => self.observer.on_error(&request, err, elapsed),
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use difft::{WireExpectation, WireRequest, assert_request_wire};
    use hugegraph_common::SecretString;
    use serde_json::json;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::auth::TokenLoginAuth;
    use crate::envelope::decode_json_checked;
    use crate::routes::{EndpointKind, RouteProfile, RouteResolver};

    #[tokio::test]
    async fn concurrent_401_triggers_single_flight_login() {
        let server = MockServer::start().await;
        let login_calls = Arc::new(AtomicUsize::new(0));
        let login_calls_clone = Arc::clone(&login_calls);

        Mock::given(method("POST"))
            .and(path("/graphs/hugegraph/auth/login"))
            .respond_with(move |_req: &wiremock::Request| {
                login_calls_clone.fetch_add(1, Ordering::SeqCst);
                ResponseTemplate::new(200).set_body_json(json!({ "token": "fresh-jwt" }))
            })
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/graphs/hugegraph/schema"))
            .and(header("authorization", "Bearer fresh-jwt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true })))
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/graphs/hugegraph/schema"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;

        let auth = Arc::new(
            TokenLoginAuth::new(
                "/graphs/hugegraph/auth/login",
                "admin",
                SecretString::new("secret"),
            )
            .with_initial_token("stale-jwt"),
        );
        let transport = HttpTransport::new(HttpTransportConfig::new(server.uri()))
            .unwrap()
            .with_auth(auth);

        let resolver = RouteResolver::new(RouteProfile::Legacy, "hugegraph");
        let schema_path = resolver.resolve(EndpointKind::Schema, "");

        let mut handles = Vec::new();
        for _ in 0..8 {
            let t = transport.clone();
            let p = schema_path.clone();
            handles.push(tokio::spawn(async move {
                t.send(HttpRequest::new(http::Method::GET, p)).await
            }));
        }

        for h in handles {
            let resp = h.await.unwrap().unwrap();
            assert_eq!(resp.status, StatusCode::OK);
        }
        assert_eq!(login_calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn wire_bytes_and_http200_gremlin_error_envelope() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/gremlin"))
            .respond_with(|req: &wiremock::Request| {
                let wire = WireRequest {
                    method: http::Method::POST,
                    path_and_query: "/gremlin".to_owned(),
                    headers: req
                        .headers
                        .iter()
                        .filter_map(|(k, v)| {
                            v.to_str()
                                .ok()
                                .map(|s| (k.as_str().to_owned(), s.to_owned()))
                        })
                        .collect(),
                    body: req.body.clone(),
                };
                assert_request_wire(
                    &wire,
                    &WireExpectation {
                        method: Some(http::Method::POST),
                        path_and_query: Some("/gremlin".to_owned()),
                        json_body: Some(json!({ "gremlin": "g.V().count()" })),
                        ..WireExpectation::default()
                    },
                )
                .unwrap();

                ResponseTemplate::new(200).set_body_json(json!({
                    "status": { "code": 500, "message": "script eval failed" }
                }))
            })
            .mount(&server)
            .await;

        let transport = HttpTransport::new(HttpTransportConfig::new(server.uri())).unwrap();
        let req = HttpRequest::new(http::Method::POST, "/gremlin")
            .with_json_bytes(br#"{"gremlin":"g.V().count()"}"#.to_vec());
        let resp = transport.send(req).await.unwrap();
        let err = decode_json_checked::<serde_json::Value>(resp.status, &resp.body).unwrap_err();
        assert_eq!(err.server_code, Some(500));
    }
}
