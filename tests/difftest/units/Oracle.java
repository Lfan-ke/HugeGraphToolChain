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

import java.io.File;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Properties;
import java.util.TreeMap;

/**
 * The JVM's own `.properties` reader, used as the oracle for the Rust parser.
 *
 * <p>HugeGraph configures itself through this class, so "matches the JVM" is
 * the specification the Rust port has to meet. The output is a canonical dump:
 * one section per file, keys sorted, tabs and newlines escaped, so the same
 * text can be produced by the Rust side and compared byte for byte.
 *
 * <p>Usage: {@code java Oracle <corpus-dir>}
 */
public final class Oracle {

    private Oracle() {
    }

    public static void main(String[] args) throws Exception {
        File[] files = new File(args[0]).listFiles((dir, name) -> name.endsWith(".properties"));
        if (files == null) {
            throw new IllegalArgumentException("no corpus at " + args[0]);
        }
        Arrays.sort(files);
        StringBuilder out = new StringBuilder();
        for (File file : files) {
            out.append("== ").append(file.getName()).append('\n');
            Properties properties = new Properties();
            try (Reader reader = Files.newBufferedReader(file.toPath(), StandardCharsets.UTF_8)) {
                properties.load(reader);
            }
            TreeMap<String, String> sorted = new TreeMap<>();
            for (String name : properties.stringPropertyNames()) {
                sorted.put(name, properties.getProperty(name));
            }
            for (var entry : sorted.entrySet()) {
                out.append(escape(entry.getKey()))
                   .append('\t')
                   .append(escape(entry.getValue()))
                   .append('\n');
            }
        }
        System.out.print(out);
    }

    /** Keeps one record on one line, so the dump can be diffed as text. */
    private static String escape(String value) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < value.length(); i++) {
            char ch = value.charAt(i);
            switch (ch) {
                case '\\':
                    out.append("\\\\");
                    break;
                case '\t':
                    out.append("\\t");
                    break;
                case '\n':
                    out.append("\\n");
                    break;
                case '\r':
                    out.append("\\r");
                    break;
                default:
                    if (ch < 0x20 || ch > 0x7e) {
                        out.append(String.format("\\u%04x", (int) ch));
                    } else {
                        out.append(ch);
                    }
            }
        }
        return out.toString();
    }
}
