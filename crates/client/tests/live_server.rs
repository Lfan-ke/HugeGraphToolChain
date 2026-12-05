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

use hugegraph_client::Client;

#[tokio::test]
async fn live_server_roundtrip() {
    let url = std::env::var("HUGEGRAPH_LIVE_URL").ok();
    let required = std::env::var("HUGEGRAPH_REQUIRE_LIVE").ok().as_deref() == Some("1");
    let Some(base_url) = url else {
        if required {
            panic!("HUGEGRAPH_REQUIRE_LIVE=1 but HUGEGRAPH_LIVE_URL is unset");
        }
        return;
    };

    let client = Client::builder(base_url).connect().await.unwrap();
    let version = client.version().await.unwrap();
    assert!(!version.versions.is_empty());
    let graphs = client.graphs().list().await.unwrap();
    assert!(!graphs.is_empty());
}
