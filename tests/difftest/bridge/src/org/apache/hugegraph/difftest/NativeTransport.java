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

import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;

/**
 * The Rust transport wearing the Java interface.
 *
 * <p>One JNI call per HTTP request, which is the whole point of choosing JNI
 * here: this boundary is crossed by every other module, so the call has to be
 * cheaper than the request it wraps.
 */
public final class NativeTransport implements Transport {

    static {
        System.loadLibrary("hugegraph_ffi");
    }

    private final String base;
    private final String user;
    private final String password;

    public NativeTransport(String base, String user, String password) {
        this.base = base;
        this.user = user == null ? "" : user;
        this.password = password == null ? "" : password;
    }

    @Override
    public String get(String path) {
        return call("GET", path, null, null);
    }

    @Override
    public String post(String path, String body) {
        return call("POST", path, body, null);
    }

    @Override
    public String delete(String path, String query) {
        return call("DELETE", path, null, query);
    }

    private String call(String method, String path, String body, String query) {
        String answer = send(method, this.base, path, body == null ? "" : body,
                             queryJson(query), this.user, this.password);
        return Envelope.unwrap(answer);
    }

    /** Turns `a=b&amp;c=d` into the object the Rust side takes, decoding as it goes. */
    private static String queryJson(String query) {
        if (query == null || query.isEmpty()) {
            return "";
        }
        StringBuilder out = new StringBuilder("{");
        for (String pair : query.split("&")) {
            int at = pair.indexOf('=');
            String key = at < 0 ? pair : pair.substring(0, at);
            String value = at < 0 ? "" : pair.substring(at + 1);
            if (out.length() > 1) {
                out.append(',');
            }
            out.append(Json.quote(URLDecoder.decode(key, StandardCharsets.UTF_8)))
               .append(':')
               .append(Json.quote(URLDecoder.decode(value, StandardCharsets.UTF_8)));
        }
        return out.append('}').toString();
    }

    private static native String send(String method, String base, String path, String body,
                                      String query, String user, String password);
}
