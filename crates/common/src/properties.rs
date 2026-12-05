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
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::{Error, ErrorKind, Result};

pub fn parse_properties(input: &str) -> Result<BTreeMap<String, String>> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut map = BTreeMap::new();
    for (line_no, line) in logical_lines(input) {
        if let Some((key, value)) = split_line(&line, line_no)? {
            map.insert(key, value);
        }
    }
    Ok(map)
}

pub fn parse_properties_file(path: &Path) -> Result<BTreeMap<String, String>> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        Error::new(
            ErrorKind::Io,
            format!("cannot read {}: {e}", path.display()),
        )
        .with_file(path.display().to_string())
        .with_source(e)
    })?;
    parse_properties(&raw)
}

fn logical_lines(input: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut start = 1;

    for (index, raw) in input.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if current.is_empty() {
            start = index + 1;
            current.push_str(line);
        } else {
            let trimmed = line.trim_start_matches([' ', '\t', '\u{0c}']);
            current.push_str(trimmed);
        }

        let trailing = current.chars().rev().take_while(|&c| c == '\\').count();
        if trailing % 2 == 1 {
            current.pop();
            continue;
        }
        out.push((start, std::mem::take(&mut current)));
    }
    if !current.is_empty() {
        out.push((start, current));
    }
    out
}

fn split_line(line: &str, line_no: usize) -> Result<Option<(String, String)>> {
    let chars: Vec<char> = line.chars().collect();
    let mut idx = 0;

    while idx < chars.len() && is_blank(chars[idx]) {
        idx += 1;
    }
    if idx == chars.len() || chars[idx] == '#' || chars[idx] == '!' {
        return Ok(None);
    }

    let mut key = String::new();
    let mut escaped = false;
    let mut had_separator = false;

    while idx < chars.len() {
        let ch = chars[idx];
        if escaped {
            push_escape(&mut key, ch, &chars, &mut idx, line_no)?;
            escaped = false;
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
                idx += 1;
            }
            '=' | ':' => {
                idx += 1;
                had_separator = true;
                break;
            }
            c if is_blank(c) => {
                idx += 1;
                had_separator = true;
                break;
            }
            _ => {
                key.push(ch);
                idx += 1;
            }
        }
    }

    if had_separator {
        while idx < chars.len() && is_blank(chars[idx]) {
            idx += 1;
        }
        if idx < chars.len() && (chars[idx] == '=' || chars[idx] == ':') {
            idx += 1;
            while idx < chars.len() && is_blank(chars[idx]) {
                idx += 1;
            }
        }
    }

    let mut value = String::new();
    while idx < chars.len() {
        if chars[idx] == '\\' {
            idx += 1;
            if idx < chars.len() {
                push_escape(&mut value, chars[idx], &chars, &mut idx, line_no)?;
            }
            continue;
        }
        value.push(chars[idx]);
        idx += 1;
    }

    Ok(Some((key, value)))
}

fn push_escape(
    out: &mut String,
    ch: char,
    chars: &[char],
    idx: &mut usize,
    line_no: usize,
) -> Result<()> {
    match ch {
        't' => out.push('\t'),
        'n' => out.push('\n'),
        'r' => out.push('\r'),
        'f' => out.push('\u{0c}'),
        'u' => {
            let (code, last) = hex4(chars, *idx, line_no)?;
            *idx = last;
            if is_high_surrogate(code)
                && let Some((low, low_last)) = low_surrogate_after(chars, last, line_no)
            {
                let scalar = 0x1_0000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                out.push(char::from_u32(scalar).unwrap_or('\u{fffd}'));
                *idx = low_last;
            } else {
                out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
            }
        }
        other => out.push(other),
    }
    *idx += 1;
    Ok(())
}

fn hex4(chars: &[char], u: usize, line_no: usize) -> Result<(u32, usize)> {
    if u + 4 >= chars.len() {
        return Err(Error::new(
            ErrorKind::Codec,
            format!("line {line_no}: invalid unicode escape in properties"),
        ));
    }
    let mut code = 0u32;
    for offset in 1..=4 {
        let Some(hex) = chars.get(u + offset).and_then(|c| c.to_digit(16)) else {
            return Err(Error::new(
                ErrorKind::Codec,
                format!("line {line_no}: invalid hex in unicode escape"),
            ));
        };
        code = code * 16 + hex;
    }
    Ok((code, u + 4))
}

fn is_high_surrogate(code: u32) -> bool {
    (0xd800..=0xdbff).contains(&code)
}

fn low_surrogate_after(chars: &[char], last: usize, line_no: usize) -> Option<(u32, usize)> {
    if chars.get(last + 1) != Some(&'\\') || chars.get(last + 2) != Some(&'u') {
        return None;
    }
    let (code, at) = hex4(chars, last + 2, line_no).ok()?;
    (0xdc00..=0xdfff).contains(&code).then_some((code, at))
}

fn is_blank(ch: char) -> bool {
    ch == ' ' || ch == '\t' || ch == '\u{0c}'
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
