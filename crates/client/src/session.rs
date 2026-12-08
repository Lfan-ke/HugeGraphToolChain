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
use std::sync::Arc;

use gremlin::{GremlinRequest, GremlinTransport, ResultSet};
use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_model::CypherRequest;
use serde_json::Value as JsonValue;

use crate::Client;

pub type CypherResult = JsonValue;

pub trait GraphSession: Send + Sync {
    fn execute_gremlin(
        &self,
        req: GremlinRequest,
    ) -> impl Future<Output = Result<ResultSet>> + Send + use<'_, Self>;

    fn execute_cypher(
        &self,
        req: CypherRequest,
    ) -> impl Future<Output = Result<CypherResult>> + Send + use<'_, Self>;
}

impl GraphSession for Client {
    async fn execute_gremlin(&self, req: GremlinRequest) -> Result<ResultSet> {
        self.execute(req)
            .await
            .map_err(|e| Error::new(ErrorKind::Server, e.to_string()))
    }

    async fn execute_cypher(&self, req: CypherRequest) -> Result<CypherResult> {
        self.cypher().execute(&req).await
    }
}

impl<'a, T: GraphSession + ?Sized> GraphSession for &'a T {
    fn execute_gremlin(
        &self,
        req: GremlinRequest,
    ) -> impl Future<Output = Result<ResultSet>> + Send + use<'_, 'a, T> {
        (**self).execute_gremlin(req)
    }

    fn execute_cypher(
        &self,
        req: CypherRequest,
    ) -> impl Future<Output = Result<CypherResult>> + Send + use<'_, 'a, T> {
        (**self).execute_cypher(req)
    }
}

impl<T: GraphSession + ?Sized> GraphSession for Box<T> {
    fn execute_gremlin(
        &self,
        req: GremlinRequest,
    ) -> impl Future<Output = Result<ResultSet>> + Send + use<'_, T> {
        (**self).execute_gremlin(req)
    }

    fn execute_cypher(
        &self,
        req: CypherRequest,
    ) -> impl Future<Output = Result<CypherResult>> + Send + use<'_, T> {
        (**self).execute_cypher(req)
    }
}

impl<T: GraphSession + ?Sized> GraphSession for Arc<T> {
    fn execute_gremlin(
        &self,
        req: GremlinRequest,
    ) -> impl Future<Output = Result<ResultSet>> + Send + use<'_, T> {
        (**self).execute_gremlin(req)
    }

    fn execute_cypher(
        &self,
        req: CypherRequest,
    ) -> impl Future<Output = Result<CypherResult>> + Send + use<'_, T> {
        (**self).execute_cypher(req)
    }
}
