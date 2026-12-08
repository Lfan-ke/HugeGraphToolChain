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

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use phf::phf_map;
use serde_json::{Map as JsonMap, Number, Value as JsonValue, json};
use thiserror::Error;

use crate::model::{Edge, Path, Property, Value, Vertex, VertexProperty};

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GraphSonFormat {
    Untyped,
    V2,
    #[default]
    V3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphSonTag {
    Int32,
    Int64,
    Float,
    Double,
    Bytes,
    Uuid,
    Date,
    Decimal,
    List,
    Set,
    Map,
    Vertex,
    Edge,
    Property,
    VertexProperty,
    Path,
}

static TYPE_TAGS: phf::Map<&'static str, GraphSonTag> = phf_map! {
    "g:Int32" => GraphSonTag::Int32,
    "g:Int64" => GraphSonTag::Int64,
    "g:Float" => GraphSonTag::Float,
    "g:Double" => GraphSonTag::Double,
    "gx:ByteBuffer" => GraphSonTag::Bytes,
    "g:UUID" => GraphSonTag::Uuid,
    "g:Date" => GraphSonTag::Date,
    "gx:BigDecimal" => GraphSonTag::Decimal,
    "g:List" => GraphSonTag::List,
    "g:Set" => GraphSonTag::Set,
    "g:Map" => GraphSonTag::Map,
    "g:Vertex" => GraphSonTag::Vertex,
    "g:Edge" => GraphSonTag::Edge,
    "g:Property" => GraphSonTag::Property,
    "g:VertexProperty" => GraphSonTag::VertexProperty,
    "g:Path" => GraphSonTag::Path,
};

pub const DEFAULT_MAX_NUMBER_LEN: usize = 10_000;
pub const DEFAULT_MAX_STRING_LEN: usize = 20_000_000;
pub const DEFAULT_MAX_DEPTH: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphSonLimits {
    pub max_number_len: usize,
    pub max_string_len: usize,
    pub max_depth: usize,
}

impl Default for GraphSonLimits {
    fn default() -> Self {
        Self {
            max_number_len: DEFAULT_MAX_NUMBER_LEN,
            max_string_len: DEFAULT_MAX_STRING_LEN,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }
}

#[derive(Debug, Error)]
pub enum GraphSonError {
    #[error("missing @value field for GraphSON tag '{0}'")]
    MissingValue(String),
    #[error("invalid @value for GraphSON tag '{tag}': {detail}")]
    InvalidValue { tag: String, detail: String },
    #[error("unsupported GraphSON tag '{0}'")]
    UnsupportedTag(String),
    #[error("GraphSON {kind} limit exceeded (max {limit}, got {actual})")]
    LimitExceeded {
        kind: &'static str,
        limit: usize,
        actual: usize,
    },
}

pub fn lookup_tag(type_name: &str) -> Option<GraphSonTag> {
    TYPE_TAGS.get(type_name).copied()
}

pub fn encode_value(value: &Value, format: GraphSonFormat) -> JsonValue {
    match format {
        GraphSonFormat::Untyped => encode_untyped(value),
        GraphSonFormat::V2 | GraphSonFormat::V3 => encode_typed(value, format),
    }
}

fn typed(tag: &str, val: JsonValue) -> JsonValue {
    json!({ "@type": tag, "@value": val })
}

fn encode_untyped(value: &Value) -> JsonValue {
    match value {
        Value::Null => JsonValue::Null,
        Value::Bool(b) => JsonValue::Bool(*b),
        Value::Int32(n) => JsonValue::from(*n),
        Value::Int64(n) => JsonValue::from(*n),
        Value::Float(n) => {
            Number::from_f64(f64::from(*n)).map_or(JsonValue::Null, JsonValue::Number)
        }
        Value::Double(n) => Number::from_f64(*n).map_or(JsonValue::Null, JsonValue::Number),
        Value::String(s) | Value::Uuid(s) | Value::Decimal(s) => JsonValue::String(s.clone()),
        Value::Bytes(b) => JsonValue::String(BASE64.encode(b)),
        Value::Date(ms) => JsonValue::from(*ms),
        Value::List(items) | Value::Set(items) => {
            JsonValue::Array(items.iter().map(encode_untyped).collect())
        }
        Value::Map(entries) => {
            let mut map = JsonMap::new();
            for (k, v) in entries {
                let key = match k {
                    Value::String(s) => s.clone(),
                    other => encode_untyped(other).to_string(),
                };
                map.insert(key, encode_untyped(v));
            }
            JsonValue::Object(map)
        }
        Value::Vertex(v) => json!({
            "id": encode_untyped(&v.id),
            "label": v.label,
            "type": "vertex",
        }),
        Value::Edge(e) => json!({
            "id": encode_untyped(&e.id),
            "label": e.label,
            "type": "edge",
            "inV": encode_untyped(&e.in_v),
            "inVLabel": e.in_v_label,
            "outV": encode_untyped(&e.out_v),
            "outVLabel": e.out_v_label,
        }),
        Value::Property(p) => json!({
            "key": p.key,
            "value": encode_untyped(&p.value),
        }),
        Value::VertexProperty(vp) => json!({
            "id": encode_untyped(&vp.id),
            "label": vp.label,
            "value": encode_untyped(&vp.value),
        }),
        Value::Path(p) => json!({
            "labels": p.labels,
            "objects": p.objects.iter().map(encode_untyped).collect::<Vec<_>>(),
        }),
    }
}

fn encode_typed(value: &Value, format: GraphSonFormat) -> JsonValue {
    match value {
        Value::Null => JsonValue::Null,
        Value::Bool(b) => JsonValue::Bool(*b),
        Value::Int32(n) => typed("g:Int32", JsonValue::from(*n)),
        Value::Int64(n) => typed("g:Int64", JsonValue::from(*n)),
        Value::Float(n) => typed(
            "g:Float",
            Number::from_f64(f64::from(*n)).map_or(JsonValue::Null, JsonValue::Number),
        ),
        Value::Double(n) => typed(
            "g:Double",
            Number::from_f64(*n).map_or(JsonValue::Null, JsonValue::Number),
        ),
        Value::String(s) => JsonValue::String(s.clone()),
        Value::Bytes(b) => typed("gx:ByteBuffer", JsonValue::String(BASE64.encode(b))),
        Value::Uuid(u) => typed("g:UUID", JsonValue::String(u.clone())),
        Value::Date(ms) => typed("g:Date", JsonValue::from(*ms)),
        Value::Decimal(d) => typed("gx:BigDecimal", JsonValue::String(d.clone())),
        Value::List(items) => {
            let arr = JsonValue::Array(items.iter().map(|i| encode_typed(i, format)).collect());
            if format == GraphSonFormat::V3 {
                typed("g:List", arr)
            } else {
                arr
            }
        }
        Value::Set(items) => {
            let arr = JsonValue::Array(items.iter().map(|i| encode_typed(i, format)).collect());
            if format == GraphSonFormat::V3 {
                typed("g:Set", arr)
            } else {
                arr
            }
        }
        Value::Map(entries) => {
            if format == GraphSonFormat::V3 {
                let mut flat = Vec::with_capacity(entries.len() * 2);
                for (k, v) in entries {
                    flat.push(encode_typed(k, format));
                    flat.push(encode_typed(v, format));
                }
                typed("g:Map", JsonValue::Array(flat))
            } else {
                let mut map = JsonMap::new();
                for (k, v) in entries {
                    let key = match k {
                        Value::String(s) => s.clone(),
                        other => encode_untyped(other).to_string(),
                    };
                    map.insert(key, encode_typed(v, format));
                }
                JsonValue::Object(map)
            }
        }
        Value::Vertex(v) => {
            let mut props = JsonMap::new();
            for (k, vps) in &v.properties {
                props.insert(
                    k.clone(),
                    JsonValue::Array(
                        vps.iter()
                            .map(|vp| encode_typed(&Value::VertexProperty(vp.clone()), format))
                            .collect(),
                    ),
                );
            }
            typed(
                "g:Vertex",
                json!({
                    "id": encode_typed(&v.id, format),
                    "label": v.label,
                    "properties": props,
                }),
            )
        }
        Value::Edge(e) => {
            let mut props = JsonMap::new();
            for (k, pv) in &e.properties {
                props.insert(
                    k.clone(),
                    encode_typed(
                        &Value::Property(Property {
                            key: k.clone(),
                            value: Box::new(pv.clone()),
                        }),
                        format,
                    ),
                );
            }
            typed(
                "g:Edge",
                json!({
                    "id": encode_typed(&e.id, format),
                    "label": e.label,
                    "inV": encode_typed(&e.in_v, format),
                    "inVLabel": e.in_v_label,
                    "outV": encode_typed(&e.out_v, format),
                    "outVLabel": e.out_v_label,
                    "properties": props,
                }),
            )
        }
        Value::Property(p) => typed(
            "g:Property",
            json!({
                "key": p.key,
                "value": encode_typed(&p.value, format),
            }),
        ),
        Value::VertexProperty(vp) => {
            let mut props = JsonMap::new();
            for (k, pv) in &vp.properties {
                props.insert(k.clone(), encode_typed(pv, format));
            }
            typed(
                "g:VertexProperty",
                json!({
                    "id": encode_typed(&vp.id, format),
                    "label": vp.label,
                    "value": encode_typed(&vp.value, format),
                    "properties": props,
                }),
            )
        }
        Value::Path(p) => {
            let labels = p
                .labels
                .iter()
                .map(|lbls| {
                    let arr = JsonValue::Array(
                        lbls.iter().map(|s| JsonValue::String(s.clone())).collect(),
                    );
                    if format == GraphSonFormat::V3 {
                        typed("g:Set", arr)
                    } else {
                        arr
                    }
                })
                .collect::<Vec<_>>();
            let objects = p
                .objects
                .iter()
                .map(|o| encode_typed(o, format))
                .collect::<Vec<_>>();
            typed(
                "g:Path",
                json!({
                    "labels": if format == GraphSonFormat::V3 { typed("g:List", JsonValue::Array(labels)) } else { JsonValue::Array(labels) },
                    "objects": if format == GraphSonFormat::V3 { typed("g:List", JsonValue::Array(objects)) } else { JsonValue::Array(objects) },
                }),
            )
        }
    }
}

pub fn decode_value(json: &JsonValue) -> Result<Value, GraphSonError> {
    decode_value_with_limits(json, GraphSonLimits::default())
}

pub fn decode_value_with_limits(
    json: &JsonValue,
    limits: GraphSonLimits,
) -> Result<Value, GraphSonError> {
    decode_value_inner(json, 0, limits)
}

fn check_depth(depth: usize, limits: GraphSonLimits) -> Result<(), GraphSonError> {
    if depth > limits.max_depth {
        return Err(GraphSonError::LimitExceeded {
            kind: "depth",
            limit: limits.max_depth,
            actual: depth,
        });
    }
    Ok(())
}

fn check_string_len(len: usize, limits: GraphSonLimits) -> Result<(), GraphSonError> {
    if len > limits.max_string_len {
        return Err(GraphSonError::LimitExceeded {
            kind: "string length",
            limit: limits.max_string_len,
            actual: len,
        });
    }
    Ok(())
}

fn check_number_len(len: usize, limits: GraphSonLimits) -> Result<(), GraphSonError> {
    if len > limits.max_number_len {
        return Err(GraphSonError::LimitExceeded {
            kind: "number length",
            limit: limits.max_number_len,
            actual: len,
        });
    }
    Ok(())
}

fn decode_value_inner(
    json: &JsonValue,
    depth: usize,
    limits: GraphSonLimits,
) -> Result<Value, GraphSonError> {
    check_depth(depth, limits)?;
    match json {
        JsonValue::Null => Ok(Value::Null),
        JsonValue::Bool(b) => Ok(Value::Bool(*b)),
        JsonValue::Number(n) => {
            let rendered = n.to_string();
            check_number_len(rendered.len(), limits)?;
            if let Some(i) = n.as_i64() {
                if let Ok(i32_val) = i32::try_from(i) {
                    Ok(Value::Int32(i32_val))
                } else {
                    Ok(Value::Int64(i))
                }
            } else if let Some(f) = n.as_f64() {
                Ok(Value::Double(f))
            } else {
                Err(GraphSonError::InvalidValue {
                    tag: "number".to_owned(),
                    detail: rendered,
                })
            }
        }
        JsonValue::String(s) => {
            check_string_len(s.len(), limits)?;
            Ok(Value::String(s.clone()))
        }
        JsonValue::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(decode_value_inner(item, depth + 1, limits)?);
            }
            Ok(Value::List(out))
        }
        JsonValue::Object(map) => {
            if let Some(JsonValue::String(tag)) = map.get("@type") {
                check_string_len(tag.len(), limits)?;
                let raw_val = map
                    .get("@value")
                    .ok_or_else(|| GraphSonError::MissingValue(tag.clone()))?;
                return decode_tagged(tag, raw_val, depth + 1, limits);
            }
            let mut entries = Vec::with_capacity(map.len());
            for (k, v) in map {
                check_string_len(k.len(), limits)?;
                entries.push((
                    Value::String(k.clone()),
                    decode_value_inner(v, depth + 1, limits)?,
                ));
            }
            Ok(Value::Map(entries))
        }
    }
}

fn decode_tagged(
    tag: &str,
    val: &JsonValue,
    depth: usize,
    limits: GraphSonLimits,
) -> Result<Value, GraphSonError> {
    check_depth(depth, limits)?;
    let kind = lookup_tag(tag).ok_or_else(|| GraphSonError::UnsupportedTag(tag.to_owned()))?;
    let err = |detail: String| GraphSonError::InvalidValue {
        tag: tag.to_owned(),
        detail,
    };

    match kind {
        GraphSonTag::Int32 => {
            let n = val
                .as_i64()
                .ok_or_else(|| err("expected integer".to_owned()))?;
            let v = i32::try_from(n).map_err(|e| err(e.to_string()))?;
            Ok(Value::Int32(v))
        }
        GraphSonTag::Int64 => {
            let n = val
                .as_i64()
                .ok_or_else(|| err("expected integer".to_owned()))?;
            Ok(Value::Int64(n))
        }
        GraphSonTag::Float => {
            let n = val
                .as_f64()
                .ok_or_else(|| err("expected float".to_owned()))?;
            Ok(Value::Float(n as f32))
        }
        GraphSonTag::Double => {
            let n = val
                .as_f64()
                .ok_or_else(|| err("expected double".to_owned()))?;
            Ok(Value::Double(n))
        }
        GraphSonTag::Bytes => {
            let s = val
                .as_str()
                .ok_or_else(|| err("expected base64 string".to_owned()))?;
            check_string_len(s.len(), limits)?;
            let bytes = BASE64.decode(s).map_err(|e| err(e.to_string()))?;
            Ok(Value::Bytes(bytes))
        }
        GraphSonTag::Uuid => {
            let s = val
                .as_str()
                .ok_or_else(|| err("expected uuid string".to_owned()))?;
            check_string_len(s.len(), limits)?;
            Ok(Value::Uuid(s.to_owned()))
        }
        GraphSonTag::Date => {
            let ms = val
                .as_i64()
                .ok_or_else(|| err("expected epoch millis".to_owned()))?;
            Ok(Value::Date(ms))
        }
        GraphSonTag::Decimal => {
            let s = match val {
                JsonValue::String(s) => s.clone(),
                JsonValue::Number(n) => n.to_string(),
                _ => return Err(err("expected decimal string or number".to_owned())),
            };
            check_number_len(s.len(), limits)?;
            Ok(Value::Decimal(s))
        }
        GraphSonTag::List => {
            let arr = val
                .as_array()
                .ok_or_else(|| err("expected array".to_owned()))?;
            let items = arr
                .iter()
                .map(|item| decode_value_inner(item, depth + 1, limits))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::List(items))
        }
        GraphSonTag::Set => {
            let arr = val
                .as_array()
                .ok_or_else(|| err("expected array".to_owned()))?;
            let items = arr
                .iter()
                .map(|item| decode_value_inner(item, depth + 1, limits))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::Set(items))
        }
        GraphSonTag::Map => {
            let arr = val
                .as_array()
                .ok_or_else(|| err("expected flat k/v array".to_owned()))?;
            if arr.len() % 2 != 0 {
                return Err(err("g:Map array length must be even".to_owned()));
            }
            let mut entries = Vec::with_capacity(arr.len() / 2);
            for pair in arr.as_chunks::<2>().0 {
                entries.push((
                    decode_value_inner(&pair[0], depth + 1, limits)?,
                    decode_value_inner(&pair[1], depth + 1, limits)?,
                ));
            }
            Ok(Value::Map(entries))
        }
        GraphSonTag::Vertex => decode_vertex(val, depth, limits, &err),
        GraphSonTag::Edge => decode_edge(val, depth, limits, &err),
        GraphSonTag::Property => decode_property(val, depth, limits, &err),
        GraphSonTag::VertexProperty => decode_vertex_property(val, depth, limits, &err),
        GraphSonTag::Path => decode_path(val, depth, limits, &err),
    }
}

fn decode_vertex(
    val: &JsonValue,
    depth: usize,
    limits: GraphSonLimits,
    err: &impl Fn(String) -> GraphSonError,
) -> Result<Value, GraphSonError> {
    let obj = val
        .as_object()
        .ok_or_else(|| err("expected object".to_owned()))?;
    let id = decode_value_inner(
        obj.get("id").ok_or_else(|| err("missing id".to_owned()))?,
        depth + 1,
        limits,
    )?;
    let label = obj
        .get("label")
        .and_then(JsonValue::as_str)
        .unwrap_or("vertex")
        .to_owned();
    check_string_len(label.len(), limits)?;
    let mut properties = BTreeMap::new();
    if let Some(JsonValue::Object(props_obj)) = obj.get("properties") {
        for (k, v) in props_obj {
            check_string_len(k.len(), limits)?;
            if let Some(arr) = v.as_array() {
                let mut vps = Vec::with_capacity(arr.len());
                for item in arr {
                    if let Value::VertexProperty(vp) = decode_value_inner(item, depth + 1, limits)?
                    {
                        vps.push(vp);
                    }
                }
                properties.insert(k.clone(), vps);
            }
        }
    }
    Ok(Value::Vertex(Vertex {
        id: Box::new(id),
        label,
        properties,
    }))
}

fn decode_edge(
    val: &JsonValue,
    depth: usize,
    limits: GraphSonLimits,
    err: &impl Fn(String) -> GraphSonError,
) -> Result<Value, GraphSonError> {
    let obj = val
        .as_object()
        .ok_or_else(|| err("expected object".to_owned()))?;
    let id = decode_value_inner(
        obj.get("id").ok_or_else(|| err("missing id".to_owned()))?,
        depth + 1,
        limits,
    )?;
    let label = obj
        .get("label")
        .and_then(JsonValue::as_str)
        .unwrap_or("edge")
        .to_owned();
    check_string_len(label.len(), limits)?;
    let in_v = decode_value_inner(
        obj.get("inV")
            .ok_or_else(|| err("missing inV".to_owned()))?,
        depth + 1,
        limits,
    )?;
    let in_v_label = obj
        .get("inVLabel")
        .and_then(JsonValue::as_str)
        .unwrap_or_default()
        .to_owned();
    let out_v = decode_value_inner(
        obj.get("outV")
            .ok_or_else(|| err("missing outV".to_owned()))?,
        depth + 1,
        limits,
    )?;
    let out_v_label = obj
        .get("outVLabel")
        .and_then(JsonValue::as_str)
        .unwrap_or_default()
        .to_owned();
    let mut properties = BTreeMap::new();
    if let Some(JsonValue::Object(props_obj)) = obj.get("properties") {
        for (k, v) in props_obj {
            check_string_len(k.len(), limits)?;
            let decoded = decode_value_inner(v, depth + 1, limits)?;
            let prop_val = match decoded {
                Value::Property(p) => *p.value,
                other => other,
            };
            properties.insert(k.clone(), prop_val);
        }
    }
    Ok(Value::Edge(Edge {
        id: Box::new(id),
        label,
        in_v: Box::new(in_v),
        in_v_label,
        out_v: Box::new(out_v),
        out_v_label,
        properties,
    }))
}

fn decode_property(
    val: &JsonValue,
    depth: usize,
    limits: GraphSonLimits,
    err: &impl Fn(String) -> GraphSonError,
) -> Result<Value, GraphSonError> {
    let obj = val
        .as_object()
        .ok_or_else(|| err("expected object".to_owned()))?;
    let key = obj
        .get("key")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| err("missing key".to_owned()))?
        .to_owned();
    check_string_len(key.len(), limits)?;
    let value = decode_value_inner(
        obj.get("value")
            .ok_or_else(|| err("missing value".to_owned()))?,
        depth + 1,
        limits,
    )?;
    Ok(Value::Property(Property {
        key,
        value: Box::new(value),
    }))
}

fn decode_vertex_property(
    val: &JsonValue,
    depth: usize,
    limits: GraphSonLimits,
    err: &impl Fn(String) -> GraphSonError,
) -> Result<Value, GraphSonError> {
    let obj = val
        .as_object()
        .ok_or_else(|| err("expected object".to_owned()))?;
    let id = decode_value_inner(
        obj.get("id").ok_or_else(|| err("missing id".to_owned()))?,
        depth + 1,
        limits,
    )?;
    let label = obj
        .get("label")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| err("missing label".to_owned()))?
        .to_owned();
    check_string_len(label.len(), limits)?;
    let value = decode_value_inner(
        obj.get("value")
            .ok_or_else(|| err("missing value".to_owned()))?,
        depth + 1,
        limits,
    )?;
    let mut properties = BTreeMap::new();
    if let Some(JsonValue::Object(props_obj)) = obj.get("properties") {
        for (k, v) in props_obj {
            check_string_len(k.len(), limits)?;
            properties.insert(k.clone(), decode_value_inner(v, depth + 1, limits)?);
        }
    }
    Ok(Value::VertexProperty(VertexProperty {
        id: Box::new(id),
        label,
        value: Box::new(value),
        properties,
    }))
}

fn decode_path(
    val: &JsonValue,
    depth: usize,
    limits: GraphSonLimits,
    err: &impl Fn(String) -> GraphSonError,
) -> Result<Value, GraphSonError> {
    let obj = val
        .as_object()
        .ok_or_else(|| err("expected object".to_owned()))?;
    let labels_val = decode_value_inner(
        obj.get("labels")
            .ok_or_else(|| err("missing labels".to_owned()))?,
        depth + 1,
        limits,
    )?;
    let objects_val = decode_value_inner(
        obj.get("objects")
            .ok_or_else(|| err("missing objects".to_owned()))?,
        depth + 1,
        limits,
    )?;

    let labels = match labels_val {
        Value::List(groups) => groups
            .into_iter()
            .map(|g| match g {
                Value::Set(items) | Value::List(items) => items
                    .into_iter()
                    .map(|item| match item {
                        Value::String(s) => Ok(s),
                        other => Err(err(format!("expected string label, got {other:?}"))),
                    })
                    .collect::<Result<Vec<_>, _>>(),
                other => Err(err(format!("expected label group, got {other:?}"))),
            })
            .collect::<Result<Vec<_>, _>>()?,
        other => return Err(err(format!("expected labels list, got {other:?}"))),
    };

    let objects = match objects_val {
        Value::List(items) => items,
        other => return Err(err(format!("expected objects list, got {other:?}"))),
    };

    Ok(Value::Path(Path { labels, objects }))
}
