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

use hugegraph_common::{Error, ErrorKind, Result};

use super::{
    EdgeLabel, IdStrategySpec, IndexBaseType, IndexLabel, PropertyKey, SchemaSpec, VertexLabel,
};
use crate::value::{Cardinality, DataType, Frequency, IndexType};

pub fn parse_groovy_schema(input: &str) -> Result<SchemaSpec> {
    let cleaned = strip_comments(input);
    let mut spec = SchemaSpec::default();
    let mut rest = cleaned.as_str();

    while let Some(pos) = rest.find("schema.") {
        rest = &rest[pos + "schema.".len()..];
        let stmt_end = find_statement_end(rest);
        let stmt = &rest[..stmt_end];
        parse_statement(stmt.trim(), &mut spec)?;
        rest = &rest[stmt_end..];
    }

    Ok(spec)
}

fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;

    while i < bytes.len() {
        let b = bytes[i];
        if !in_single && !in_double {
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                continue;
            }
        }
        if b == b'\'' && !in_double && (i == 0 || bytes[i - 1] != b'\\') {
            in_single = !in_single;
        } else if b == b'"' && !in_single && (i == 0 || bytes[i - 1] != b'\\') {
            in_double = !in_double;
        }
        out.push(b as char);
        i += 1;
    }
    out
}

fn find_statement_end(s: &str) -> usize {
    let mut depth = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let bytes = s.as_bytes();

    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'\'' && !in_double && (idx == 0 || bytes[idx - 1] != b'\\') {
            in_single = !in_single;
        } else if b == b'"' && !in_single && (idx == 0 || bytes[idx - 1] != b'\\') {
            in_double = !in_double;
        } else if !in_single && !in_double {
            match b {
                b'(' => depth += 1,
                b')' => depth = (depth - 1).max(0),
                b';' if depth == 0 => return idx,
                b'\n' if depth == 0 => {
                    let rest_trim = s[idx + 1..].trim_start();
                    if !rest_trim.starts_with('.') {
                        return idx;
                    }
                }
                _ => {}
            }
        }
    }
    s.len()
}

fn split_chain(stmt: &str) -> Vec<(String, Vec<String>)> {
    let mut calls = Vec::new();
    let mut i = 0;
    let bytes = stmt.as_bytes();

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'.') {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        let name = stmt[name_start..i].to_owned();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'(' {
            i += 1;
            let args_start = i;
            let mut depth = 1i32;
            let mut in_single = false;
            let mut in_double = false;
            while i < bytes.len() && depth > 0 {
                let b = bytes[i];
                if b == b'\'' && !in_double && (i == 0 || bytes[i - 1] != b'\\') {
                    in_single = !in_single;
                } else if b == b'"' && !in_single && (i == 0 || bytes[i - 1] != b'\\') {
                    in_double = !in_double;
                } else if !in_single && !in_double {
                    if b == b'(' {
                        depth += 1;
                    } else if b == b')' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                i += 1;
            }
            let args_str = &stmt[args_start..i];
            if i < bytes.len() && bytes[i] == b')' {
                i += 1;
            }
            calls.push((name, split_args(args_str)));
        } else if !name.is_empty() {
            calls.push((name, Vec::new()));
        } else {
            i += 1;
        }
    }
    calls
}

fn split_args(args_str: &str) -> Vec<String> {
    let trimmed = args_str.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_single = false;
    let mut in_double = false;
    let bytes = trimmed.as_bytes();

    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\'' && !in_double && (i == 0 || bytes[i - 1] != b'\\') {
            in_single = !in_single;
        } else if b == b'"' && !in_single && (i == 0 || bytes[i - 1] != b'\\') {
            in_double = !in_double;
        } else if b == b',' && !in_single && !in_double {
            out.push(unquote(trimmed[start..i].trim()));
            start = i + 1;
        }
    }
    out.push(unquote(trimmed[start..].trim()));
    out
}

fn unquote(s: &str) -> String {
    if ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
        && s.len() >= 2
    {
        s[1..s.len() - 1].to_owned()
    } else {
        s.to_owned()
    }
}

fn parse_statement(stmt: &str, spec: &mut SchemaSpec) -> Result<()> {
    let calls = split_chain(stmt);
    let Some((head, head_args)) = calls.first() else {
        return Ok(());
    };
    let name = head_args.first().cloned().ok_or_else(|| {
        Error::new(ErrorKind::Codec, "schema statement missing name").with_value(stmt)
    })?;

    match head.as_str() {
        "propertyKey" => {
            let mut pk = PropertyKey {
                name,
                data_type: DataType::Text,
                cardinality: Cardinality::Single,
                aggregate_type: Default::default(),
                write_type: Default::default(),
                user_data: BTreeMap::new(),
            };
            for (method, _) in &calls[1..] {
                match method.as_str() {
                    "asText" => pk.data_type = DataType::Text,
                    "asInt" => pk.data_type = DataType::Int,
                    "asLong" => pk.data_type = DataType::Long,
                    "asFloat" => pk.data_type = DataType::Float,
                    "asDouble" => pk.data_type = DataType::Double,
                    "asBoolean" => pk.data_type = DataType::Boolean,
                    "asDate" => pk.data_type = DataType::Date,
                    "asUuid" => pk.data_type = DataType::Uuid,
                    "asBlob" => pk.data_type = DataType::Blob,
                    "asDecimal" => pk.data_type = DataType::Decimal,
                    "valueSingle" => pk.cardinality = Cardinality::Single,
                    "valueList" => pk.cardinality = Cardinality::List,
                    "valueSet" => pk.cardinality = Cardinality::Set,
                    _ => {}
                }
            }
            spec.property_keys.push(pk);
        }
        "vertexLabel" => {
            let mut vl = VertexLabel {
                name,
                id_strategy: IdStrategySpec::Automatic,
                properties: Vec::new(),
                nullable_keys: Vec::new(),
                ttl: 0,
                ttl_start_time: None,
                enable_label_index: true,
                user_data: BTreeMap::new(),
            };
            let mut primary_keys = Vec::new();
            for (method, args) in &calls[1..] {
                match method.as_str() {
                    "useAutomaticId" => vl.id_strategy = IdStrategySpec::Automatic,
                    "useCustomizeStringId" => vl.id_strategy = IdStrategySpec::CustomizeString,
                    "useCustomizeNumberId" => vl.id_strategy = IdStrategySpec::CustomizeNumber,
                    "useCustomizeUuidId" => vl.id_strategy = IdStrategySpec::CustomizeUuid,
                    "usePrimaryKeyId" => {
                        vl.id_strategy = IdStrategySpec::PrimaryKey {
                            primary_keys: primary_keys.clone(),
                        }
                    }
                    "primaryKeys" => {
                        primary_keys = args.clone();
                        vl.id_strategy = IdStrategySpec::PrimaryKey {
                            primary_keys: primary_keys.clone(),
                        };
                    }
                    "properties" => vl.properties.extend(args.iter().cloned()),
                    "nullableKeys" => vl.nullable_keys.extend(args.iter().cloned()),
                    "enableLabelIndex" => {
                        vl.enable_label_index = args.first().is_none_or(|v| v == "true");
                    }
                    _ => {}
                }
            }
            spec.vertex_labels.push(vl);
        }
        "edgeLabel" => {
            let mut el = EdgeLabel {
                name,
                source_label: String::new(),
                target_label: String::new(),
                frequency: Frequency::Single,
                properties: Vec::new(),
                sort_keys: Vec::new(),
                nullable_keys: Vec::new(),
                ttl: 0,
                ttl_start_time: None,
                enable_label_index: true,
                user_data: BTreeMap::new(),
            };
            for (method, args) in &calls[1..] {
                match method.as_str() {
                    "link" if args.len() >= 2 => {
                        el.source_label = args[0].clone();
                        el.target_label = args[1].clone();
                    }
                    "sourceLabel" if !args.is_empty() => el.source_label = args[0].clone(),
                    "targetLabel" if !args.is_empty() => el.target_label = args[0].clone(),
                    "singleTime" => el.frequency = Frequency::Single,
                    "multiTimes" => el.frequency = Frequency::Multiple,
                    "properties" => el.properties.extend(args.iter().cloned()),
                    "sortKeys" => el.sort_keys.extend(args.iter().cloned()),
                    "nullableKeys" => el.nullable_keys.extend(args.iter().cloned()),
                    _ => {}
                }
            }
            spec.edge_labels.push(el);
        }
        "indexLabel" => {
            let mut il = IndexLabel {
                name,
                base_type: IndexBaseType::VertexLabel,
                base_value: String::new(),
                index_type: IndexType::Secondary,
                fields: Vec::new(),
                user_data: BTreeMap::new(),
            };
            for (method, args) in &calls[1..] {
                match method.as_str() {
                    "onV" if !args.is_empty() => {
                        il.base_type = IndexBaseType::VertexLabel;
                        il.base_value = args[0].clone();
                    }
                    "onE" if !args.is_empty() => {
                        il.base_type = IndexBaseType::EdgeLabel;
                        il.base_value = args[0].clone();
                    }
                    "by" => il.fields.extend(args.iter().cloned()),
                    "secondary" => il.index_type = IndexType::Secondary,
                    "range" => il.index_type = IndexType::Range,
                    "search" => il.index_type = IndexType::Search,
                    "shard" => il.index_type = IndexType::Shard,
                    "unique" => il.index_type = IndexType::Unique,
                    _ => {}
                }
            }
            spec.index_labels.push(il);
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_groovy_schema_and_diffs() {
        let groovy = r#"
            // Property keys
            schema.propertyKey("name").asText().ifNotExist().create()
            schema.propertyKey("age").asInt().ifNotExist().create()
            schema.vertexLabel("person").properties("name", "age").primaryKeys("name").ifNotExist().create()
            schema.edgeLabel("knows").link("person", "person").multiTimes().properties("age").ifNotExist().create()
            schema.indexLabel("personByAge").onV("person").by("age").range().ifNotExist().create()
        "#;
        let spec = parse_groovy_schema(groovy).unwrap();
        assert_eq!(spec.property_keys.len(), 2);
        assert_eq!(spec.vertex_labels.len(), 1);
        assert_eq!(
            spec.vertex_labels[0].id_strategy,
            IdStrategySpec::PrimaryKey {
                primary_keys: vec!["name".to_owned()]
            }
        );
        assert_eq!(spec.edge_labels[0].frequency, Frequency::Multiple);
        assert_eq!(spec.index_labels[0].index_type, IndexType::Range);
    }
}
