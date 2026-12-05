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
use std::pin::Pin;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use hugegraph_common::{Error, ErrorKind, Result, SecretString};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, RwLock};

use crate::traits::HttpRequest;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait AuthProvider: Send + Sync + std::fmt::Debug {
    fn apply<'a>(&'a self, request: &'a mut HttpRequest) -> BoxFuture<'a, Result<()>>;

    fn refresh_on_unauthorized<'a>(
        &'a self,
        _client: &'a reqwest::Client,
        _base_url: &'a str,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async { Ok(false) })
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NoAuth;

impl AuthProvider for NoAuth {
    fn apply<'a>(&'a self, _request: &'a mut HttpRequest) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }
}

#[derive(Debug, Clone)]
pub struct BasicAuth {
    header_value: String,
}

impl BasicAuth {
    pub fn new(username: &str, password: &SecretString) -> Self {
        let raw = format!("{username}:{}", password.expose());
        let encoded = BASE64.encode(raw.as_bytes());
        Self {
            header_value: format!("Basic {encoded}"),
        }
    }
}

impl AuthProvider for BasicAuth {
    fn apply<'a>(&'a self, request: &'a mut HttpRequest) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            request
                .headers
                .insert("authorization".to_owned(), self.header_value.clone());
            Ok(())
        })
    }
}

#[derive(Debug, Clone)]
pub struct TokenAuth {
    token: SecretString,
}

impl TokenAuth {
    pub fn new(token: SecretString) -> Self {
        Self { token }
    }
}

impl AuthProvider for TokenAuth {
    fn apply<'a>(&'a self, request: &'a mut HttpRequest) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            request.headers.insert(
                "authorization".to_owned(),
                format!("Bearer {}", self.token.expose()),
            );
            Ok(())
        })
    }
}

#[derive(Debug, Serialize)]
struct LoginPayload<'a> {
    user_name: &'a str,
    user_password: &'a str,
}

#[derive(Debug, Deserialize)]
struct LoginReply {
    token: String,
}

#[derive(Debug)]
pub struct TokenLoginAuth {
    login_path: String,
    username: String,
    password: SecretString,
    token: Arc<RwLock<Option<String>>>,
    refresh_lock: Arc<Mutex<()>>,
}

impl TokenLoginAuth {
    pub fn new(
        login_path: impl Into<String>,
        username: impl Into<String>,
        password: SecretString,
    ) -> Self {
        Self {
            login_path: login_path.into(),
            username: username.into(),
            password,
            token: Arc::new(RwLock::new(None)),
            refresh_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn with_initial_token(self, token: impl Into<String>) -> Self {
        if let Ok(mut guard) = self.token.try_write() {
            *guard = Some(token.into());
        }
        self
    }

    async fn do_login(&self, client: &reqwest::Client, base_url: &str) -> Result<String> {
        let url = format!(
            "{}/{}",
            base_url.trim_end_matches('/'),
            self.login_path.trim_start_matches('/')
        );
        let resp = client
            .post(&url)
            .json(&LoginPayload {
                user_name: &self.username,
                user_password: self.password.expose(),
            })
            .send()
            .await
            .map_err(|e| {
                Error::new(ErrorKind::Auth, format!("login request failed: {e}")).with_source(e)
            })?;
        let status = resp.status().as_u16();
        if !resp.status().is_success() {
            return Err(Error::new(ErrorKind::Auth, "token login rejected").with_status(status));
        }
        let reply: LoginReply = resp.json().await.map_err(|e| {
            Error::new(ErrorKind::Codec, format!("invalid login response: {e}")).with_source(e)
        })?;
        Ok(reply.token)
    }
}

impl AuthProvider for TokenLoginAuth {
    fn apply<'a>(&'a self, request: &'a mut HttpRequest) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let guard = self.token.read().await;
            if let Some(tok) = guard.as_deref() {
                request
                    .headers
                    .insert("authorization".to_owned(), format!("Bearer {tok}"));
            }
            Ok(())
        })
    }

    fn refresh_on_unauthorized<'a>(
        &'a self,
        client: &'a reqwest::Client,
        base_url: &'a str,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            let stale = self.token.read().await.clone();
            let _single_flight = self.refresh_lock.lock().await;
            let current = self.token.read().await.clone();
            // Another caller already refreshed while we waited on the lock.
            if current.is_some() && current != stale {
                return Ok(true);
            }
            let fresh = self.do_login(client, base_url).await?;
            *self.token.write().await = Some(fresh);
            Ok(true)
        })
    }
}
