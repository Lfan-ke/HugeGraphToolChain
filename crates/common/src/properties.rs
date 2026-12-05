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

use crate::error::{Error, ErrorKind, Result};

pub fn parse_properties(input: &str) -> Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    let mut logical_line = String::new();

    for raw_line in input.lines() {
        let trimmed_start = raw_line.trim_start();
        if logical_line.is_empty()
            && (trimmed_start.is_empty()
                || trimmed_start.starts_with('#')
                || trimmed_start.starts_with('!'))
        {
            continue;
        }
        let line_content = if logical_line.is_empty() {
            trimmed_start
        } else {
            raw_line.trim_start()
        };
        if let Some(without_slash) = strip_trailing_continuation(line_content) {
            logical_line.push_str(without_slash);
            continue;
        }
        logical_line.push_str(line_content);
        insert_entry(&logical_line, &mut map)?;
        logical_line.clear();
    }

    if !logical_line.is_empty() {
        insert_entry(&logical_line, &mut map)?;
    }

    Ok(map)
}

fn strip_trailing_continuation(s: &str) -> Option<&str> {
    let trailing_slashes = s.bytes().rev().take_while(|&b| b == b'\\').count();
    if trailing_slashes % 2 == 1 {
        Some(&s[..s.len() - 1])
    } else {
        None
    }
}

fn insert_entry(line: &str, map: &mut BTreeMap<String, String>) -> Result<()> {
    let mut sep_idx = None;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '=' || ch == ':' {
            sep_idx = Some(idx);
            break;
        }
    }

    let (raw_key, raw_val) = match sep_idx {
        Some(idx) => (&line[..idx], &line[idx + 1..]),
        None => (line, ""),
    };
    let key = unescape_prop(raw_key.trim())?;
    let val = unescape_prop(raw_val.trim_start())?;
    if !key.is_empty() {
        map.insert(key, val);
    }
    Ok(())
}

fn unescape_prop(s: &str) -> Result<String> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if hex.len() != 4 {
                    return Err(Error::new(
                        ErrorKind::Codec,
                        "invalid unicode escape in properties",
                    )
                    .with_value(s));
                }
                let code = u32::from_str_radix(&hex, 16).map_err(|_| {
                    Error::new(ErrorKind::Codec, "invalid hex in unicode escape").with_value(s)
                })?;
                let decoded = char::from_u32(code).ok_or_else(|| {
                    Error::new(ErrorKind::Codec, "invalid unicode scalar").with_value(s)
                })?;
                out.push(decoded);
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_comments_continuations_and_escapes() {
        let raw = "\
# comment
! bang comment
rest.url = http://127.0.0.1:8080
gremlin.timeout: 30
query = g.V()\\
  .limit(10)
title = hello\\u0020world
";
        let props = parse_properties(raw).unwrap();
        assert_eq!(props.get("rest.url").unwrap(), "http://127.0.0.1:8080");
        assert_eq!(props.get("gremlin.timeout").unwrap(), "30");
        assert_eq!(props.get("query").unwrap(), "g.V().limit(10)");
        assert_eq!(props.get("title").unwrap(), "hello world");
    }
}
