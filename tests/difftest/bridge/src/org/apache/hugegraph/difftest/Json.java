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
 * Just enough JSON for a harness that has no JSON library on its classpath.
 *
 * <p>The harness only ever needs three things: build a request, read one field
 * out of an answer, and turn a quoted string back into text. A dependency that
 * has to be downloaded before the matrix can run would be a worse trade than
 * eighty lines of scanner, so this class stops at those three.
 */
public final class Json {

    private Json() {
    }

    /** Wraps a string in quotes, escaping what a JSON string must escape. */
    public static String quote(String value) {
        if (value == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder(value.length() + 2);
        out.append('"');
        for (int i = 0; i < value.length(); i++) {
            char ch = value.charAt(i);
            switch (ch) {
                case '"':
                    out.append("\\\"");
                    break;
                case '\\':
                    out.append("\\\\");
                    break;
                case '\n':
                    out.append("\\n");
                    break;
                case '\r':
                    out.append("\\r");
                    break;
                case '\t':
                    out.append("\\t");
                    break;
                default:
                    if (ch < 0x20) {
                        out.append(String.format("\\u%04x", (int) ch));
                    } else {
                        out.append(ch);
                    }
            }
        }
        return out.append('"').toString();
    }

    /** Returns the raw value text for `key`, or null when the key is absent. */
    public static String value(String json, String key) {
        if (json == null) {
            return null;
        }
        int at = json.indexOf("\"" + key + "\"");
        if (at < 0) {
            return null;
        }
        int i = at + key.length() + 2;
        i = skip(json, i);
        if (i >= json.length() || json.charAt(i) != ':') {
            return null;
        }
        i = skip(json, i + 1);
        return i >= json.length() ? null : scan(json, i);
    }

    /** Removes the quotes from a JSON string, leaving other values untouched. */
    public static String unquote(String raw) {
        if (raw == null || raw.length() < 2 || raw.charAt(0) != '"') {
            return raw;
        }
        StringBuilder out = new StringBuilder(raw.length());
        for (int i = 1; i < raw.length() - 1; i++) {
            char ch = raw.charAt(i);
            if (ch != '\\' || i + 1 >= raw.length() - 1) {
                out.append(ch);
                continue;
            }
            char next = raw.charAt(++i);
            switch (next) {
                case 'n':
                    out.append('\n');
                    break;
                case 'r':
                    out.append('\r');
                    break;
                case 't':
                    out.append('\t');
                    break;
                case 'u':
                    if (i + 4 < raw.length()) {
                        out.append((char) Integer.parseInt(raw.substring(i + 1, i + 5), 16));
                        i += 4;
                    }
                    break;
                default:
                    out.append(next);
            }
        }
        return out.toString();
    }

    /** Parses an integer value; returns -1 when it is not one. */
    public static long asLong(String raw) {
        if (raw == null) {
            return -1;
        }
        try {
            return Long.parseLong(raw.trim());
        } catch (NumberFormatException err) {
            return -1;
        }
    }

    private static int skip(String text, int at) {
        while (at < text.length() && Character.isWhitespace(text.charAt(at))) {
            at++;
        }
        return at;
    }

    /** Returns the text of one JSON value starting at `at`. */
    private static String scan(String text, int at) {
        char first = text.charAt(at);
        if (first == '"') {
            int i = at + 1;
            while (i < text.length()) {
                char ch = text.charAt(i);
                if (ch == '\\') {
                    i += 2;
                    continue;
                }
                if (ch == '"') {
                    return text.substring(at, i + 1);
                }
                i++;
            }
            return text.substring(at);
        }
        if (first == '{' || first == '[') {
            int depth = 0;
            boolean inString = false;
            for (int i = at; i < text.length(); i++) {
                char ch = text.charAt(i);
                if (inString) {
                    if (ch == '\\') {
                        i++;
                    } else if (ch == '"') {
                        inString = false;
                    }
                    continue;
                }
                if (ch == '"') {
                    inString = true;
                } else if (ch == '{' || ch == '[') {
                    depth++;
                } else if (ch == '}' || ch == ']') {
                    depth--;
                    if (depth == 0) {
                        return text.substring(at, i + 1);
                    }
                }
            }
            return text.substring(at);
        }
        int end = at;
        while (end < text.length() && ",}] \n\r\t".indexOf(text.charAt(end)) < 0) {
            end++;
        }
        return text.substring(at, end);
    }
}
