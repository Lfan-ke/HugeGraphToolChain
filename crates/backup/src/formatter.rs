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

use hugegraph_common::{Error, ErrorKind, Result};
use hugegraph_model::{Edge, Vertex};
use serde_json::json;

pub trait DumpFormatter: Send + Sync + std::fmt::Debug {
    fn format_vertices(&self, vertices: &[Vertex]) -> Result<Vec<u8>>;
    fn format_edges(&self, edges: &[Edge]) -> Result<Vec<u8>>;

    fn format_vertex(&self, vertex: &Vertex, out: &mut dyn std::io::Write) -> Result<()> {
        let bytes = self.format_vertices(std::slice::from_ref(vertex))?;
        out.write_all(&bytes)
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()).with_source(e))
    }

    fn format_edge(&self, edge: &Edge, out: &mut dyn std::io::Write) -> Result<()> {
        let bytes = self.format_edges(std::slice::from_ref(edge))?;
        out.write_all(&bytes)
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()).with_source(e))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct JsonFormatter;

impl DumpFormatter for JsonFormatter {
    fn format_vertices(&self, vertices: &[Vertex]) -> Result<Vec<u8>> {
        serde_json::to_vec_pretty(&json!({ "vertices": vertices }))
            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))
    }

    fn format_edges(&self, edges: &[Edge]) -> Result<Vec<u8>> {
        serde_json::to_vec_pretty(&json!({ "edges": edges }))
            .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct JsonlFormatter;

impl DumpFormatter for JsonlFormatter {
    fn format_vertices(&self, vertices: &[Vertex]) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        for v in vertices {
            let line = serde_json::to_vec(v)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))?;
            out.extend_from_slice(&line);
            out.push(b'\n');
        }
        Ok(out)
    }

    fn format_edges(&self, edges: &[Edge]) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        for e in edges {
            let line = serde_json::to_vec(e)
                .map_err(|err| Error::new(ErrorKind::Codec, err.to_string()).with_source(err))?;
            out.extend_from_slice(&line);
            out.push(b'\n');
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct KgDumpFormatter;

impl DumpFormatter for KgDumpFormatter {
    fn format_vertices(&self, vertices: &[Vertex]) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        for v in vertices {
            let record = json!({
                "type": "vertex",
                "id": v.id,
                "label": v.label,
                "properties": v.properties,
            });
            let line = serde_json::to_vec(&record)
                .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()).with_source(e))?;
            out.extend_from_slice(&line);
            out.push(b'\n');
        }
        Ok(out)
    }

    fn format_edges(&self, edges: &[Edge]) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        for e in edges {
            let record = json!({
                "type": "edge",
                "id": e.id,
                "label": e.label,
                "outV": e.out_v,
                "inV": e.in_v,
                "properties": e.properties,
            });
            let line = serde_json::to_vec(&record)
                .map_err(|err| Error::new(ErrorKind::Codec, err.to_string()).with_source(err))?;
            out.extend_from_slice(&line);
            out.push(b'\n');
        }
        Ok(out)
    }
}
