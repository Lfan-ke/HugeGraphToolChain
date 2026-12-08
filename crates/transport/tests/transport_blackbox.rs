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

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use http::{Method, StatusCode};
use hugegraph_common::{ErrorKind, RetryPolicy, SecretString};
use hugegraph_transport::{
    BasicAuth, DifftRecorder, EndpointKind, HttpRequest, HttpResponse, HttpTransport,
    HttpTransportConfig, OutboundPolicy, RequestObserver, RouteProfile, RouteResolver, TokenAuth,
    Transport, decode_json_checked,
};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Debug, Default)]
struct CountingObserver {
    requests: AtomicUsize,
    responses: AtomicUsize,
    errors: AtomicUsize,
}

impl RequestObserver for CountingObserver {
    fn on_request(&self, _request: &HttpRequest) {
        self.requests.fetch_add(1, Ordering::SeqCst);
    }
    fn on_response(&self, _request: &HttpRequest, _response: &HttpResponse, _elapsed: Duration) {
        self.responses.fetch_add(1, Ordering::SeqCst);
    }
    fn on_error(
        &self,
        _request: &HttpRequest,
        _error: &hugegraph_common::Error,
        _elapsed: Duration,
    ) {
        self.errors.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn route_resolver_covers_all_profiles() {
    let legacy = RouteResolver::new(RouteProfile::Legacy, "hg");
    assert_eq!(
        legacy.resolve(EndpointKind::Schema, "propertykeys"),
        "/graphs/hg/schema/propertykeys"
    );
    assert_eq!(legacy.resolve(EndpointKind::Gremlin, ""), "/gremlin");
    assert_eq!(
        legacy.resolve(EndpointKind::Auth, "login"),
        "/graphs/hg/auth/login"
    );

    let gs = RouteResolver::new(RouteProfile::GraphSpace, "hg").with_graphspace("PROD");
    assert_eq!(
        gs.resolve(EndpointKind::Vertices, ""),
        "/graphspaces/PROD/graphs/hg/graph/vertices"
    );
    assert_eq!(gs.resolve(EndpointKind::Gremlin, ""), "/gremlin");
    assert_eq!(
        gs.resolve(EndpointKind::Auth, "login"),
        "/graphspaces/PROD/auth/login"
    );

    let modern = RouteResolver::new(RouteProfile::Modern, "hg").with_graphspace("PROD");
    assert_eq!(
        modern.resolve(EndpointKind::GraphSpaces, ""),
        "/v1/graphspaces"
    );
    assert_eq!(
        modern.resolve(EndpointKind::Cypher, ""),
        "/v1/graphspaces/PROD/graphs/hg/cypher"
    );
}

#[tokio::test]
async fn basic_and_token_auth_retries_503_and_notifies_observer() {
    let server = MockServer::start().await;
    let attempts = Arc::new(AtomicUsize::new(0));
    let attempts_clone = Arc::clone(&attempts);

    Mock::given(method("GET"))
        .and(path("/versions"))
        .and(header("authorization", "Basic YWRtaW46c2VjcmV0"))
        .respond_with(move |_req: &wiremock::Request| {
            let n = attempts_clone.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                ResponseTemplate::new(503).set_body_json(json!({ "message": "busy" }))
            } else {
                ResponseTemplate::new(200).set_body_json(json!({ "versions": { "core": "1.8.0" } }))
            }
        })
        .mount(&server)
        .await;

    let observer = Arc::new(CountingObserver::default());
    let mut cfg = HttpTransportConfig::new(server.uri());
    cfg.retry = RetryPolicy {
        max_attempts: 2,
        initial_backoff: Duration::from_millis(1),
        max_backoff: Duration::from_millis(5),
    };
    let transport = HttpTransport::new(cfg)
        .unwrap()
        .with_auth(Arc::new(BasicAuth::new(
            "admin",
            &SecretString::new("secret"),
        )))
        .with_observer(Arc::clone(&observer) as Arc<dyn RequestObserver>);

    let resp = transport
        .send(HttpRequest::new(Method::GET, "/versions"))
        .await
        .unwrap();
    assert_eq!(resp.status, StatusCode::OK);
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert_eq!(observer.requests.load(Ordering::SeqCst), 1);
    assert_eq!(observer.responses.load(Ordering::SeqCst), 1);
    assert_eq!(observer.errors.load(Ordering::SeqCst), 0);

    let err = decode_json_checked::<serde_json::Value>(
        StatusCode::BAD_REQUEST,
        br#"{"code":400,"message":"bad input","exception":"IllegalArgumentException"}"#,
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Validation);
    assert_eq!(err.server_code, Some(400));

    let _tok = TokenAuth::new(SecretString::new("abc"));

    let req = HttpRequest::new(Method::POST, "/graphs")
        .with_query("k", "v")
        .with_header("x-test", "1")
        .with_json_bytes(serde_json::to_vec(&json!({"ok": true})).unwrap());
    assert_eq!(req.query.len(), 1);
    assert_eq!(req.headers.len(), 2);
    assert!(req.body.is_some());

    for (status, expected) in [
        (StatusCode::UNAUTHORIZED, ErrorKind::Auth),
        (StatusCode::FORBIDDEN, ErrorKind::Auth),
        (StatusCode::NOT_FOUND, ErrorKind::NotFound),
        (StatusCode::CONFLICT, ErrorKind::Conflict),
        (StatusCode::TOO_MANY_REQUESTS, ErrorKind::RateLimited),
        (StatusCode::INTERNAL_SERVER_ERROR, ErrorKind::Server),
    ] {
        let e =
            decode_json_checked::<serde_json::Value>(status, br#"{"message":"err"}"#).unwrap_err();
        assert_eq!(e.kind, expected);
    }
}

#[tokio::test]
async fn ssrf_outbound_policy_difft_recorder_and_boxed_transport() {
    let strict = OutboundPolicy::strict_public();
    for blocked in [
        "file:///etc/passwd",
        "ftp://example.com/a",
        "http://127.0.0.1:8080/versions",
        "http://localhost:8080/versions",
        "http://10.0.0.1:8080",
        "http://172.16.0.5:8080",
        "http://192.168.1.1:8080",
        "http://169.254.169.254/latest/meta-data",
        "http://100.64.0.1:8080",
        "http://[::1]:8080",
        "http://[fc00::1]:8080",
        "http://[fe80::1]:8080",
    ] {
        let cfg = HttpTransportConfig::new(blocked).with_outbound_policy(strict.clone());
        let err = HttpTransport::new(cfg).unwrap_err();
        assert_eq!(
            err.kind,
            ErrorKind::Validation,
            "expected block for {blocked}"
        );
    }

    let ok_cfg =
        HttpTransportConfig::new("https://8.8.8.8:8443").with_outbound_policy(strict.clone());
    assert!(HttpTransport::new(ok_cfg).is_ok());

    let allowlisted = strict.allow_host("127.0.0.1");
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true })))
        .mount(&server)
        .await;

    let recorder = Arc::new(DifftRecorder::new());
    let cfg = HttpTransportConfig::new(server.uri()).with_outbound_policy(allowlisted);
    let boxed: Box<dyn hugegraph_transport::DynTransport> = Box::new(
        HttpTransport::new(cfg)
            .unwrap()
            .with_observer(Arc::clone(&recorder) as Arc<dyn RequestObserver>),
    );
    let resp = boxed
        .send_boxed(HttpRequest::new(Method::GET, "/versions"))
        .await
        .unwrap();
    assert_eq!(resp.status, StatusCode::OK);
    let recorded = recorder.take();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].method, "GET");
    assert_eq!(recorded[0].status, Some(200));
    assert!(recorder.records().is_empty());
}
