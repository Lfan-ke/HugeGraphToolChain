#!/usr/bin/env bash
# Licensed to the Apache Software Foundation (ASF) under one
# or more contributor license agreements.  See the NOTICE file
# distributed with this work for additional information
# regarding copyright ownership.  The ASF licenses this file
# to you under the Apache License, Version 2.0 (the
# "License"); you may not use this file except in compliance
# with the License.  You may obtain a copy of the License at
#
#   http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing,
# software distributed under the License is distributed on an
# "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
# KIND, either express or implied.  See the License for the
# specific language governing permissions and limitations
# under the License.

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "${here}/../.." && pwd)"
corpus="${root}/crates/common/tests/data/properties"
expected="${corpus}/expected.txt"

[[ -n ${JAVA_HOME:-} ]] || { echo "JAVA_HOME must point at a JDK" >&2; exit 2; }
command -v cargo >/dev/null || { echo "cargo is required" >&2; exit 2; }

units="${here}/units"
mkdir -p "${units}/classes"
"${JAVA_HOME}/bin/javac" -d "${units}/classes" "${units}/Oracle.java"
"${JAVA_HOME}/bin/java" -cp "${units}/classes" Oracle "${corpus}" > "${units}/from-jvm.txt"

cargo run --quiet --manifest-path "${root}/Cargo.toml" \
    -p hugegraph-common --example properties_dump -- "${corpus}" > "${units}/from-rust.txt"

status=0
if diff -u "${expected}" "${units}/from-jvm.txt"; then
    echo "   golden == java"
else
    echo "   golden != java (regenerate expected.txt)" >&2
    status=1
fi
if diff -u "${units}/from-jvm.txt" "${units}/from-rust.txt"; then
    echo "   java == rust"
else
    echo "   java != rust" >&2
    status=1
fi

echo
echo "$(grep -c '^==' "${expected}") files, $(grep -cve '^==' -e '^$' "${expected}") properties compared"
exit "${status}"
