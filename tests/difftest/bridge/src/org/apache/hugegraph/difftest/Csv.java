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

import java.io.BufferedReader;
import java.io.FileReader;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Reads the unquoted, header-first CSV that `dataset.py` writes. */
public final class Csv {

    private final Map<String, Integer> columns = new HashMap<>();
    private final List<String[]> rows = new ArrayList<>();

    public Csv(String path) throws Exception {
        try (BufferedReader reader = new BufferedReader(new FileReader(path))) {
            String header = reader.readLine();
            if (header == null) {
                throw new IllegalArgumentException(path + " is empty");
            }
            String[] names = header.split(",");
            for (int i = 0; i < names.length; i++) {
                this.columns.put(names[i].trim(), i);
            }
            String line;
            while ((line = reader.readLine()) != null) {
                if (line.isEmpty()) {
                    continue;
                }
                this.rows.add(line.split(","));
            }
        }
    }

    public int size() {
        return this.rows.size();
    }

    public String get(String[] row, String column) {
        Integer index = this.columns.get(column);
        if (index == null) {
            throw new IllegalArgumentException("no column `" + column + "`");
        }
        return row[index];
    }

    public List<String[]> slice(int from, int count) {
        int end = Math.min(from + count, this.rows.size());
        return this.rows.subList(from, end);
    }
}
