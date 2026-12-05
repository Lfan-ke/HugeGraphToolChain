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

import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;

/**
 * The Java client: it assembles the paths and payloads and hands them to
 * whatever {@link Transport} it was given.
 *
 * <p>This is the class that stays in place when only the transport is swapped,
 * which is what makes row 1 a test of the wire layer rather than of the client.
 */
public final class JavaClient implements Client {

    private final Transport transport;
    private final String space;

    public JavaClient(Transport transport, String space) {
        this.transport = transport;
        this.space = space == null ? "DEFAULT" : space;
    }

    private String graphs(String graph) {
        return "graphspaces/" + this.space + "/graphs/" + graph;
    }

    @Override
    public String getGraph(String graph) throws Exception {
        return this.transport.get(graphs(graph));
    }

    @Override
    public void createGraph(String graph, String config) throws Exception {
        this.transport.post(graphs(graph), config);
    }

    @Override
    public void clear(String graph) throws Exception {
        this.transport.delete(graphs(graph) + "/clear", confirm("I'm sure to delete all data"));
    }

    /** Builds an encoded `confirm_message`, as the server requires for a clear. */
    private static String confirm(String message) {
        return "confirm_message=" + URLEncoder.encode(message, StandardCharsets.UTF_8);
    }

    @Override
    public void propertyKey(String graph, String body) throws Exception {
        this.transport.post(graphs(graph) + "/schema/propertykeys", body);
    }

    @Override
    public void vertexLabel(String graph, String body) throws Exception {
        this.transport.post(graphs(graph) + "/schema/vertexlabels", body);
    }

    @Override
    public void edgeLabel(String graph, String body) throws Exception {
        this.transport.post(graphs(graph) + "/schema/edgelabels", body);
    }

    @Override
    public void vertices(String graph, String body) throws Exception {
        this.transport.post(graphs(graph) + "/graph/vertices/batch", body);
    }

    @Override
    public void edges(String graph, String body) throws Exception {
        this.transport.post(graphs(graph) + "/graph/edges/batch", body);
    }

    @Override
    public String gremlin(String graph, String script) throws Exception {
        String qualified = this.space + "-" + graph;
        String body = "{\"gremlin\":" + Json.quote(script)
                + ",\"aliases\":{\"graph\":" + Json.quote(qualified)
                + ",\"g\":" + Json.quote("__g_" + qualified) + "}}";
        return this.transport.post("gremlin", body);
    }
}
