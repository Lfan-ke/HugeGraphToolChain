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

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ValueDecodeError {
    #[error("type mismatch: expected {expected}, got {actual}")]
    TypeMismatch {
        expected: &'static str,
        actual: &'static str,
    },
    #[error("numeric overflow converting {value} to {target}")]
    Overflow { value: i64, target: &'static str },
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Null,
    Bool(bool),
    Int32(i32),
    Int64(i64),
    Float(f32),
    Double(f64),
    String(String),
    Bytes(Vec<u8>),
    Uuid(String),
    Date(i64),
    Decimal(String),
    List(Vec<Value>),
    Set(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Vertex(Vertex),
    Edge(Edge),
    Property(Property),
    VertexProperty(VertexProperty),
    Path(Path),
}

impl Value {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Null => "Null",
            Self::Bool(_) => "Bool",
            Self::Int32(_) => "Int32",
            Self::Int64(_) => "Int64",
            Self::Float(_) => "Float",
            Self::Double(_) => "Double",
            Self::String(_) => "String",
            Self::Bytes(_) => "Bytes",
            Self::Uuid(_) => "Uuid",
            Self::Date(_) => "Date",
            Self::Decimal(_) => "Decimal",
            Self::List(_) => "List",
            Self::Set(_) => "Set",
            Self::Map(_) => "Map",
            Self::Vertex(_) => "Vertex",
            Self::Edge(_) => "Edge",
            Self::Property(_) => "Property",
            Self::VertexProperty(_) => "VertexProperty",
            Self::Path(_) => "Path",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vertex {
    pub id: Box<Value>,
    pub label: String,
    #[serde(default)]
    pub properties: BTreeMap<String, Vec<VertexProperty>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub id: Box<Value>,
    pub label: String,
    pub in_v: Box<Value>,
    pub in_v_label: String,
    pub out_v: Box<Value>,
    pub out_v_label: String,
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Property {
    pub key: String,
    pub value: Box<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VertexProperty {
    pub id: Box<Value>,
    pub label: String,
    pub value: Box<Value>,
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub labels: Vec<Vec<String>>,
    pub objects: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseStatus {
    pub code: i32,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub attributes: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultSet {
    pub data: Vec<Value>,
    #[serde(default)]
    pub meta: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseEnvelope {
    pub request_id: Option<String>,
    pub status: ResponseStatus,
    pub result: ResultSet,
}

pub trait FromValue: Sized {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError>;
}

impl FromValue for Value {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        Ok(value)
    }
}

impl FromValue for bool {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::Bool(v) => Ok(v),
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "Bool",
                actual: other.kind_name(),
            }),
        }
    }
}

impl FromValue for i32 {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::Int32(v) => Ok(v),
            Value::Int64(v) => i32::try_from(v).map_err(|_| ValueDecodeError::Overflow {
                value: v,
                target: "i32",
            }),
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "Int32",
                actual: other.kind_name(),
            }),
        }
    }
}

impl FromValue for i64 {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::Int64(v) => Ok(v),
            Value::Int32(v) => Ok(i64::from(v)),
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "Int64",
                actual: other.kind_name(),
            }),
        }
    }
}

impl FromValue for f64 {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::Double(v) => Ok(v),
            Value::Float(v) => Ok(f64::from(v)),
            Value::Int32(v) => Ok(f64::from(v)),
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "Double",
                actual: other.kind_name(),
            }),
        }
    }
}

impl FromValue for String {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::String(v) | Value::Uuid(v) | Value::Decimal(v) => Ok(v),
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "String",
                actual: other.kind_name(),
            }),
        }
    }
}

impl FromValue for Vertex {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::Vertex(v) => Ok(v),
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "Vertex",
                actual: other.kind_name(),
            }),
        }
    }
}

impl FromValue for Edge {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::Edge(v) => Ok(v),
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "Edge",
                actual: other.kind_name(),
            }),
        }
    }
}

impl FromValue for Path {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::Path(v) => Ok(v),
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "Path",
                actual: other.kind_name(),
            }),
        }
    }
}

impl<T: FromValue> FromValue for Vec<T> {
    fn from_value(value: Value) -> Result<Self, ValueDecodeError> {
        match value {
            Value::List(items) | Value::Set(items) => {
                items.into_iter().map(T::from_value).collect()
            }
            other => Err(ValueDecodeError::TypeMismatch {
                expected: "List",
                actual: other.kind_name(),
            }),
        }
    }
}
