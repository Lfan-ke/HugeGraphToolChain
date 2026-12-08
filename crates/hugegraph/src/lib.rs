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

//! Apache HugeGraph Rust SDK and Toolchain facade.
//!
//! ```rust
//! use hugegraph::prelude::*;
//!
//! let builder = Client::builder("http://127.0.0.1:8080")
//!     .graphspace("DEFAULT")
//!     .graph("hugegraph");
//! let client = builder.build().expect("valid client config");
//! assert_eq!(client.resolver().graph, "hugegraph");
//! ```

#[cfg(feature = "blocking")]
pub mod blocking;
#[cfg(feature = "cli")]
pub mod cli;

pub use hugegraph_common as common;
pub use hugegraph_model as model;

#[cfg(feature = "client")]
pub use gremlin;
#[cfg(feature = "backup")]
pub use hugegraph_backup as backup;
#[cfg(feature = "client")]
pub use hugegraph_client as client;
#[cfg(feature = "loader")]
pub use hugegraph_loader as loader;
#[cfg(feature = "macros")]
pub use hugegraph_macros::{GraphEdge, GraphVertex};
#[cfg(feature = "tools")]
pub use hugegraph_tools as tools;

pub mod prelude {
    pub use hugegraph_common::{Error, ErrorKind, Result, SecretString};
    pub use hugegraph_model::{
        Cardinality, DataType, Direction, Edge, EdgeId, GraphMode, NewEdge, NewVertex, Vertex,
        VertexId,
    };

    #[cfg(feature = "client")]
    pub use gremlin::{GremlinTransport, P, TextP, g};
    #[cfg(feature = "client")]
    pub use hugegraph_client::{Auth, AuthConfig, Client, ClientBuilder, GraphSession};
    #[cfg(feature = "macros")]
    pub use hugegraph_macros::{GraphEdge, GraphVertex};
}
