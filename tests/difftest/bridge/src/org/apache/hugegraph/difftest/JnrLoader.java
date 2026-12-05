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

import java.io.File;
import java.nio.charset.StandardCharsets;

import jnr.ffi.LibraryLoader;
import jnr.ffi.Pointer;
import jnr.ffi.annotations.In;
import jnr.ffi.byref.LongLongByReference;

/**
 * The Rust loader, called through JNR-FFI.
 *
 * <p>Why a third mechanism instead of reusing JNA: a load is one call that runs
 * for seconds and moves a whole file, where the client is many small calls.
 * JNR binds the call at load time and lets the call block for as long as it
 * needs without a JNA callback thread, which is the shape a loader wants. The
 * three modules are therefore bound by the three mechanisms that fit them
 * rather than by one mechanism applied to all.
 */
public final class JnrLoader {

    /** The C ABI exported by `hg-ffi`, seen through JNR. */
    public interface Bridge {
        Pointer hg_call(@In byte[] request, @In long requestLen, LongLongByReference outLen);

        void hg_free(@In Pointer buffer, @In long len);
    }

    private final Bridge bridge;
    private final String base;
    private final String space;
    private final String user;
    private final String password;

    public JnrLoader(String base, String space, String user, String password) {
        String library = System.getProperty("difftest.native");
        if (library == null || library.isEmpty()) {
            this.bridge = LibraryLoader.create(Bridge.class).load("hugegraph_ffi");
        } else {
            this.bridge = LibraryLoader.create(Bridge.class)
                                       .load(new File(library).getAbsolutePath());
        }
        this.base = base;
        this.space = space == null ? "DEFAULT" : space;
        this.user = user == null ? "" : user;
        this.password = password == null ? "" : password;
    }

    /** Loads one CSV file and returns the counters the Rust loader reported. */
    public String load(String graph, String path, String label, boolean edges, String idField,
                       String sourceField, String targetField, int batchSize, int threads) {
        StringBuilder request = new StringBuilder("{");
        request.append("\"op\":\"import\"")
               .append(",\"url\":").append(Json.quote(this.base))
               .append(",\"space\":").append(Json.quote(this.space))
               .append(",\"graph\":").append(Json.quote(graph))
               .append(",\"path\":").append(Json.quote(path))
               .append(",\"label\":").append(Json.quote(label))
               .append(",\"batch_size\":").append(batchSize)
               .append(",\"threads\":").append(threads)
               .append(",\"edges\":").append(edges);
        if (this.user != null && !this.user.isEmpty()) {
            request.append(",\"user\":").append(Json.quote(this.user))
                   .append(",\"password\":").append(Json.quote(this.password));
        }
        if (edges) {
            request.append(",\"source_field\":").append(Json.quote(sourceField))
                   .append(",\"target_field\":").append(Json.quote(targetField));
        } else {
            request.append(",\"id_field\":").append(Json.quote(idField));
        }
        request.append('}');

        byte[] bytes = request.toString().getBytes(StandardCharsets.UTF_8);
        LongLongByReference length = new LongLongByReference();
        Pointer answer = this.bridge.hg_call(bytes, bytes.length, length);
        if (answer == null) {
            throw new IllegalStateException("the bridge returned no buffer");
        }
        try {
            int size = (int) length.longValue();
            byte[] body = new byte[size];
            answer.get(0, body, 0, size);
            return Envelope.unwrap(new String(body, StandardCharsets.UTF_8));
        } finally {
            this.bridge.hg_free(answer, length.longValue());
        }
    }
}
