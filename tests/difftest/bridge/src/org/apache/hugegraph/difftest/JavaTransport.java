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

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.zip.GZIPInputStream;

/**
 * The transport the JVM ships with: one {@link HttpURLConnection} per request.
 *
 * <p>This is the baseline every other row is measured against, so it does the
 * same thing the Rust transport does and nothing more: JSON in, JSON out, basic
 * auth when credentials exist, gzip decoded on the way back.
 */
public final class JavaTransport implements Transport {

    private final String base;
    private final String user;
    private final String password;

    public JavaTransport(String base, String user, String password) {
        this.base = base.endsWith("/") ? base.substring(0, base.length() - 1) : base;
        this.user = user;
        this.password = password;
    }

    @Override
    public String get(String path) throws Exception {
        return send("GET", path, null, null);
    }

    @Override
    public String post(String path, String body) throws Exception {
        return send("POST", path, body, null);
    }

    @Override
    public String delete(String path, String query) throws Exception {
        return send("DELETE", path, null, query);
    }

    private String send(String method, String path, String body, String query) throws Exception {
        String target = this.base + "/" + path + (query == null || query.isEmpty() ? "" : "?" + query);
        HttpURLConnection connection = (HttpURLConnection) new URL(target).openConnection();
        connection.setRequestMethod(method);
        connection.setRequestProperty("Accept", "application/json");
        connection.setRequestProperty("Content-Type", "application/json");
        if (this.user != null && !this.user.isEmpty()) {
            String token = this.user + ":" + this.password;
            String encoded = Base64.getEncoder()
                                   .encodeToString(token.getBytes(StandardCharsets.UTF_8));
            connection.setRequestProperty("Authorization", "Basic " + encoded);
        }
        if (body != null) {
            connection.setDoOutput(true);
            try (OutputStream out = connection.getOutputStream()) {
                out.write(body.getBytes(StandardCharsets.UTF_8));
            }
        }

        int status = connection.getResponseCode();
        InputStream stream = status >= 400 ? connection.getErrorStream()
                                          : connection.getInputStream();
        if (stream == null) {
            stream = new ByteArrayInputStream(new byte[0]);
        }
        String answer = read(stream);
        if (status >= 400) {
            throw new IllegalStateException(method + " " + path + " -> " + status + ": " + answer);
        }
        return answer;
    }

    /** Reads the body, transparently inflating it: the server gzips regardless. */
    private static String read(InputStream stream) throws Exception {
        byte[] raw = stream.readAllBytes();
        stream.close();
        if (raw.length > 1 && (raw[0] & 0xff) == 0x1f && (raw[1] & 0xff) == 0x8b) {
            try (InputStream gzip = new GZIPInputStream(new ByteArrayInputStream(raw));
                 ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                gzip.transferTo(out);
                raw = out.toByteArray();
            }
        }
        return new String(raw, StandardCharsets.UTF_8);
    }
}
