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

import java.io.FileReader;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;

/**
 * Runs one row of the substitution matrix.
 *
 * <p>The workflow is fixed, so the only thing a row changes is which
 * implementation sits under {@link Client}: the harness always creates the same
 * schema, loads the same file in the same batches, and prints the counts it
 * read back. Whether the graph then matches every other row is decided outside,
 * by comparing snapshots taken over REST.
 *
 * <p>Usage:
 * <pre>
 *   Harness --mode java_java|rust_transport|rust_client|rust_loader \
 *           --base http://127.0.0.1:8080 --graph difftest_java_java \
 *           --data dir --config graph.properties [--user u --password p]
 * </pre>
 */
public final class Harness {

    private static final int BATCH = 500;

    private Harness() {
    }

    public static void main(String[] args) throws Exception {
        Map<String, String> options = parse(args);
        String mode = required(options, "mode");
        String base = required(options, "base");
        String graph = required(options, "graph");
        String data = required(options, "data");
        String config = required(options, "config");
        String user = options.getOrDefault("user", "");
        String password = options.getOrDefault("password", "");
        String space = options.getOrDefault("space", "DEFAULT");

        Client client;
        if ("java_java".equals(mode)) {
            client = new JavaClient(new JavaTransport(base, user, password), space);
        } else if ("rust_transport".equals(mode)) {
            client = new JavaClient(new NativeTransport(base, user, password), space);
        } else if ("rust_client".equals(mode)) {
            client = new RustClient(base, space, user, password);
        } else if ("rust_loader".equals(mode)) {
            // Schema and lifecycle stay in Java; only the load is replaced.
            client = new JavaClient(new JavaTransport(base, user, password), space);
        } else {
            throw new IllegalArgumentException("unknown mode `" + mode + "`");
        }

        prepare(client, graph, config);

        if ("rust_loader".equals(mode)) {
            JnrLoader loader = new JnrLoader(base, space, user, password);
            System.out.println(loader.load(graph, data + "/vertices.csv", "person", false,
                                           "pid", null, null, BATCH, 4));
            System.out.println(loader.load(graph, data + "/edges.csv", "knows", true,
                                           null, "frm", "to", BATCH, 4));
        } else {
            Csv vertices = new Csv(data + "/vertices.csv");
            for (int at = 0; at < vertices.size(); at += BATCH) {
                client.vertices(graph, vertexBatch(vertices.slice(at, BATCH)));
            }

            Csv edges = new Csv(data + "/edges.csv");
            for (int at = 0; at < edges.size(); at += BATCH) {
                client.edges(graph, edgeBatch(edges.slice(at, BATCH)));
            }
        }

        System.out.println("mode=" + mode + " graph=" + graph);
        System.out.println("vertices=" + count(client, graph, "g.V().count()"));
        System.out.println("edges=" + count(client, graph, "g.E().count()"));
    }

    /** Creates the graph when it is missing, then empties and reshapes it. */
    private static void prepare(Client client, String graph, String config) throws Exception {
        try {
            client.getGraph(graph);
        } catch (Exception missing) {
            client.createGraph(graph, properties(config));
        }
        client.clear(graph);
        client.propertyKey(graph, "{\"name\":\"name\",\"data_type\":\"TEXT\"}");
        client.propertyKey(graph, "{\"name\":\"age\",\"data_type\":\"INT\"}");
        client.propertyKey(graph, "{\"name\":\"weight\",\"data_type\":\"DOUBLE\"}");
        client.vertexLabel(graph, "{\"name\":\"person\",\"id_strategy\":\"CUSTOMIZE_STRING\","
                + "\"properties\":[\"name\",\"age\"]}");
        client.edgeLabel(graph, "{\"name\":\"knows\",\"source_label\":\"person\","
                + "\"target_label\":\"person\",\"properties\":[\"weight\"]}");
    }

    private static String vertexBatch(List<String[]> rows) {
        StringBuilder out = new StringBuilder("[");
        for (String[] row : rows) {
            if (out.length() > 1) {
                out.append(',');
            }
            out.append("{\"id\":").append(Json.quote(row[0]))
               .append(",\"label\":\"person\",\"properties\":{\"name\":")
               .append(Json.quote(row[1]))
               .append(",\"age\":").append(row[2]).append("}}");
        }
        return out.append(']').toString();
    }

    private static String edgeBatch(List<String[]> rows) {
        StringBuilder out = new StringBuilder("[");
        for (String[] row : rows) {
            if (out.length() > 1) {
                out.append(',');
            }
            out.append("{\"label\":\"knows\",\"outV\":").append(Json.quote(row[0]))
               .append(",\"inV\":").append(Json.quote(row[1]))
               .append(",\"outVLabel\":\"person\",\"inVLabel\":\"person\",\"properties\":{\"weight\":")
               .append(row[2]).append("}}");
        }
        return out.append(']').toString();
    }

    /**
     * Reads the single number out of a Gremlin answer.
     *
     * <p>The Java side returns the server envelope, `{"result": {"data": [n]}}`,
     * while the Rust client returns the result set itself, `{"data": [n]}`.
     * Both are the same information, so the readback accepts either rather than
     * forcing one side to reshape it.
     */
    private static long count(Client client, String graph, String script) throws Exception {
        String answer = client.gremlin(graph, script);
        String result = Json.value(answer, "result");
        String data = Json.value(result == null ? answer : result, "data");
        if (data == null || data.length() < 2) {
            throw new IllegalStateException("no count in " + answer);
        }
        return Json.asLong(data.substring(1, data.length() - 1).split(",")[0]);
    }

    /** Turns the server's `.properties` document into the JSON object the API takes. */
    private static String properties(String path) throws Exception {
        Properties properties = new Properties();
        try (FileReader reader = new FileReader(path, StandardCharsets.UTF_8)) {
            properties.load(reader);
        }
        StringBuilder out = new StringBuilder("{");
        for (String name : properties.stringPropertyNames()) {
            if (out.length() > 1) {
                out.append(',');
            }
            out.append(Json.quote(name)).append(':')
               .append(Json.quote(properties.getProperty(name)));
        }
        return out.append('}').toString();
    }

    private static Map<String, String> parse(String[] args) {
        Map<String, String> options = new HashMap<>();
        for (int i = 0; i < args.length; i++) {
            String arg = args[i];
            if (!arg.startsWith("--")) {
                throw new IllegalArgumentException("unexpected argument `" + arg + "`");
            }
            options.put(arg.substring(2), args[++i]);
        }
        return options;
    }

    private static String required(Map<String, String> options, String name) {
        String value = options.get(name);
        if (value == null) {
            throw new IllegalArgumentException("missing --" + name);
        }
        return value;
    }
}
