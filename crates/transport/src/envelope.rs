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

use http::StatusCode;
use hugegraph_common::{Error, ErrorKind, Result};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value as JsonValue;

#[derive(Debug, Deserialize)]
struct RestErrorBody {
    #[serde(default)]
    code: Option<i32>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    cause: Option<String>,
    #[serde(default)]
    exception: Option<String>,
}

pub fn map_rest_error(status: StatusCode, body: &[u8]) -> Error {
    let parsed = serde_json::from_slice::<RestErrorBody>(body).ok();
    let msg = parsed
        .as_ref()
        .and_then(|p| p.message.clone().or_else(|| p.cause.clone()))
        .unwrap_or_else(|| String::from_utf8_lossy(body).into_owned());
    let kind = match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ErrorKind::Auth,
        StatusCode::NOT_FOUND => ErrorKind::NotFound,
        StatusCode::CONFLICT => ErrorKind::Conflict,
        StatusCode::TOO_MANY_REQUESTS => ErrorKind::RateLimited,
        StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT => ErrorKind::Timeout,
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => ErrorKind::Validation,
        _ => ErrorKind::Server,
    };
    let mut err = Error::new(kind, msg).with_status(status.as_u16());
    if let Some(code) = parsed.as_ref().and_then(|p| p.code) {
        err = err.with_server_code(code);
    }
    if let Some(ex) = parsed.and_then(|p| p.exception) {
        err = err.with_field("exception").with_value(ex);
    }
    err
}

pub fn decode_json_checked<T: DeserializeOwned>(status: StatusCode, body: &[u8]) -> Result<T> {
    if !status.is_success() {
        return Err(map_rest_error(status, body));
    }

    if let Ok(val) = serde_json::from_slice::<JsonValue>(body)
        && let Some(status_obj) = val.get("status").and_then(JsonValue::as_object)
        && let Some(code) = status_obj.get("code").and_then(JsonValue::as_i64)
        && code >= 400
    {
        let mut msg = status_obj
            .get("message")
            .and_then(JsonValue::as_str)
            .unwrap_or("gremlin/cypher execution failed")
            .to_owned();
        if let Some(errors) = status_obj
            .get("attributes")
            .and_then(|a| a.get("errors"))
            .and_then(JsonValue::as_array)
            && !errors.is_empty()
        {
            let formatted: Vec<String> = errors
                .iter()
                .filter_map(|item| {
                    let obj = item.as_object()?;
                    let err_msg = obj.get("message").and_then(JsonValue::as_str)?;
                    let err_code = obj.get("code").and_then(JsonValue::as_str);
                    let hint = obj.get("hint").and_then(JsonValue::as_str);
                    let mut out = match err_code {
                        Some(c) => format!("[{c}] {err_msg}"),
                        None => err_msg.to_owned(),
                    };
                    if let Some(h) = hint {
                        out.push_str(&format!(" (hint: {h})"));
                    }
                    Some(out)
                })
                .collect();
            if !formatted.is_empty() {
                msg.push_str(": ");
                msg.push_str(&formatted.join("; "));
            }
        }
        let code_i32 = i32::try_from(code).unwrap_or(500);
        let kind = if code == 400 {
            ErrorKind::Validation
        } else {
            ErrorKind::Server
        };
        return Err(Error::new(kind, msg)
            .with_status(status.as_u16())
            .with_server_code(code_i32));
    }

    serde_json::from_slice(body).map_err(|e| {
        Error::new(
            ErrorKind::Codec,
            format!("failed to decode JSON response: {e}"),
        )
        .with_status(status.as_u16())
        .with_source(e)
    })
}
