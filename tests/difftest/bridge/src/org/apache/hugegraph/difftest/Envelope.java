/*
 * Licensed to the Apache Software Foundation (ASF) under one or more
 * contributor license agreements.  See the NOTICE file distributed with
 * this work for additional information regarding copyright ownership.
 * The ASF licenses this file to You under the Apache License, Version 2.0
 * (the "License"); you may not use this file except in compliance with
 * the License.  You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

package org.apache.hugegraph.difftest;

/**
 * The Rust side answers every bridge call with `{"ok": bool, "data": ...}` or
 * `{"ok": false, "error": "..."}`. Unwrapping here keeps the two bridges on one
 * error path, so a failure reads the same whether it came through JNI or JNA.
 */
public final class Envelope {

    private Envelope() {
    }

    public static String unwrap(String raw) {
        if (raw == null || raw.isEmpty()) {
            throw new IllegalStateException("bridge returned nothing");
        }
        String ok = Json.value(raw, "ok");
        if ("false".equals(ok)) {
            throw new IllegalStateException("bridge: " + Json.unquote(Json.value(raw, "error")));
        }
        String data = Json.value(raw, "data");
        if (data == null) {
            throw new IllegalStateException("bridge answer has no data: " + raw);
        }
        return data;
    }
}
