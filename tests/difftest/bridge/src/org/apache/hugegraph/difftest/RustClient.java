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

import java.nio.charset.StandardCharsets;

import com.sun.jna.Library;
import com.sun.jna.Native;
import com.sun.jna.Pointer;
import com.sun.jna.ptr.LongByReference;

/**
 * The Rust client wearing the Java interface, reached through JNA.
 *
 * <p>JNA rather than JNI because the surface is wide and object-shaped: the
 * arguments are JSON documents and the answer is a JSON document, so one
 * generic entry point beats a generated stub per method. The JNI module handles
 * the case where the boundary is crossed per request instead.
 */
public final class RustClient implements Client {

    /** The C ABI exported by `hg-ffi`. */
    interface Bridge extends Library {
        Pointer hg_call(byte[] request, long requestLen, LongByReference outLen);

        void hg_free(Pointer buffer, long len);
    }

    private final Bridge bridge;
    private final String base;
    private final String space;
    private final String user;
    private final String password;

    public RustClient(String base, String space, String user, String password) {
        this.bridge = Native.load("hugegraph_ffi", Bridge.class);
        this.base = base;
        this.space = space == null ? "DEFAULT" : space;
        this.user = user;
        this.password = password;
    }

    @Override
    public String getGraph(String graph) throws Exception {
        return call("graph.get", graph, null);
    }

    @Override
    public void createGraph(String graph, String config) throws Exception {
        call("graph.create", graph, "\"name\":" + Json.quote(graph) + ",\"config\":" + config);
    }

    @Override
    public void clear(String graph) throws Exception {
        call("graph.clear", graph, null);
    }

    @Override
    public void propertyKey(String graph, String body) throws Exception {
        call("schema.property_key", graph, "\"body\":" + body);
    }

    @Override
    public void vertexLabel(String graph, String body) throws Exception {
        call("schema.vertex_label", graph, "\"body\":" + body);
    }

    @Override
    public void edgeLabel(String graph, String body) throws Exception {
        call("schema.edge_label", graph, "\"body\":" + body);
    }

    @Override
    public void vertices(String graph, String body) throws Exception {
        call("vertices", graph, "\"body\":" + body);
    }

    @Override
    public void edges(String graph, String body) throws Exception {
        call("edges", graph, "\"body\":" + body);
    }

    @Override
    public String gremlin(String graph, String script) throws Exception {
        return call("gremlin", graph, "\"script\":" + Json.quote(script));
    }

    private String call(String op, String graph, String extra) {
        StringBuilder request = new StringBuilder("{");
        request.append("\"op\":").append(Json.quote(op))
               .append(",\"url\":").append(Json.quote(this.base))
               .append(",\"space\":").append(Json.quote(this.space))
               .append(",\"graph\":").append(Json.quote(graph));
        if (this.user != null && !this.user.isEmpty()) {
            request.append(",\"user\":").append(Json.quote(this.user))
                   .append(",\"password\":").append(Json.quote(this.password));
        }
        if (extra != null) {
            request.append(',').append(extra);
        }
        request.append('}');

        byte[] bytes = request.toString().getBytes(StandardCharsets.UTF_8);
        LongByReference length = new LongByReference();
        Pointer answer = this.bridge.hg_call(bytes, bytes.length, length);
        if (answer == null) {
            throw new IllegalStateException("the bridge returned no buffer");
        }
        try {
            byte[] body = answer.getByteArray(0, (int) length.getValue());
            return Envelope.unwrap(new String(body, StandardCharsets.UTF_8));
        } finally {
            this.bridge.hg_free(answer, length.getValue());
        }
    }
}
