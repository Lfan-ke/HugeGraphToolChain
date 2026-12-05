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

use std::ptr;

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use serde_json::{Value, json};

/// JNI entry point for `org.apache.hugegraph.difftest.NativeTransport.send`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_apache_hugegraph_difftest_NativeTransport_send<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    method: JString<'local>,
    base: JString<'local>,
    path: JString<'local>,
    body: JString<'local>,
    query: JString<'local>,
    username: JString<'local>,
    password: JString<'local>,
) -> jstring {
    let request = request_json(
        &text(&mut env, &method),
        &text(&mut env, &base),
        &text(&mut env, &path),
        &text(&mut env, &body),
        &text(&mut env, &query),
        &text(&mut env, &username),
        &text(&mut env, &password),
    );

    let answer = crate::call(request.as_bytes());
    let text = String::from_utf8_lossy(&answer).into_owned();
    match env.new_string(text) {
        Ok(value) => value.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

fn request_json(
    method: &str,
    base: &str,
    path: &str,
    body: &str,
    query: &str,
    username: &str,
    password: &str,
) -> String {
    json!({
        "op": "request",
        "method": method,
        "url": base,
        "path": path,
        "body": parse(body),
        "query": parse(query),
        "user": empty_to_null(username),
        "password": empty_to_null(password),
    })
    .to_string()
}

fn text(env: &mut JNIEnv<'_>, value: &JString<'_>) -> String {
    env.get_string(value)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn parse(raw: &str) -> Value {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Value::Null;
    }
    serde_json::from_str(trimmed).unwrap_or(Value::Null)
}

fn empty_to_null(raw: &str) -> Value {
    if raw.is_empty() {
        Value::Null
    } else {
        Value::from(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_body_and_credentials_map_to_null() {
        assert_eq!(parse(""), Value::Null);
        assert_eq!(parse("   "), Value::Null);
        assert_eq!(parse("null"), Value::Null);
        assert_eq!(parse("{invalid"), Value::Null);
        assert_eq!(empty_to_null(""), Value::Null);
        assert_eq!(empty_to_null("admin"), json!("admin"));
    }

    #[test]
    fn builds_request_envelope_for_get_and_post() {
        let get_req: Value = serde_json::from_str(&request_json(
            "GET",
            "http://127.0.0.1:8080",
            "graphspaces/DEFAULT/graphs",
            "",
            "",
            "",
            "",
        ))
        .unwrap();
        assert_eq!(get_req["op"], "request");
        assert!(get_req["body"].is_null());
        assert!(get_req["user"].is_null());

        let post_req: Value = serde_json::from_str(&request_json(
            "POST",
            "http://127.0.0.1:8080",
            "graphspaces/DEFAULT/graphs/hugegraph/graph/vertices/batch",
            r#"[{"label":"person"}]"#,
            r#"{"page":"1"}"#,
            "admin",
            "pa",
        ))
        .unwrap();
        assert_eq!(post_req["body"][0]["label"], "person");
        assert_eq!(post_req["query"]["page"], "1");
        assert_eq!(post_req["user"], "admin");
        assert_eq!(post_req["password"], "pa");
    }
}
