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
 * The client surface the harness uses. It is deliberately the small part of
 * the Java client that a load needs: graph lifecycle, schema creation, element
 * batches and one Gremlin call.
 *
 * <p>Both implementations take and return the server's own JSON, so the
 * harness never depends on how either side models a vertex.
 */
public interface Client {

    String getGraph(String graph) throws Exception;

    void createGraph(String graph, String config) throws Exception;

    void clear(String graph) throws Exception;

    void propertyKey(String graph, String body) throws Exception;

    void vertexLabel(String graph, String body) throws Exception;

    void edgeLabel(String graph, String body) throws Exception;

    void vertices(String graph, String body) throws Exception;

    void edges(String graph, String body) throws Exception;

    String gremlin(String graph, String script) throws Exception;
}
