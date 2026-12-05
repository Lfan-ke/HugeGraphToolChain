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
python3="${PYTHON:-python3}"
url=http://127.0.0.1:8081
user=
password=
rust=
java_tools=
rows=200
data=difftest-data
out=difftest-out
keep=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --rust) rust=$2; shift 2 ;;
        --java-tools) java_tools=$2; shift 2 ;;
        --url) url=$2; shift 2 ;;
        --user) user=$2; shift 2 ;;
        --password) password=$2; shift 2 ;;
        --rows) rows=$2; shift 2 ;;
        --data) data=$2; shift 2 ;;
        --out) out=$2; shift 2 ;;
        --keep) keep=1; shift ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
done

[[ -n ${rust} && -n ${java_tools} ]] || { echo "--rust and --java-tools are required" >&2; exit 2; }
[[ -n ${JAVA_HOME:-} ]] || { echo "JAVA_HOME must point at a JDK" >&2; exit 2; }

rust=$(realpath "${rust}")
java_tools=$(realpath "${java_tools}")
mkdir -p "${data}" "${out}"
data=$(realpath "${data}")
out=$(realpath "${out}")
rm -rf "${out}/java-archive" "${out}/rust-archive"

hg() {
    "${rust}" --url "${url}" --graphspace DEFAULT \
        ${user:+--user "${user}" --password "${password}"} "$@"
}

java_tool() {
    local args=(--url "${url}")
    [[ -n ${user} ]] && args+=(--user "${user}" --password "${password}")
    ( cd "${java_tools}" && JAVA_HOME="${JAVA_HOME}" bin/hugegraph "${args[@]}" "$@" )
}

config() {
    local factory=org.apache.hugegraph.HugeFactory
    [[ -n ${user} ]] && factory=org.apache.hugegraph.auth.HugeFactoryAuthProxy
    cat <<EOF
gremlin.graph=${factory}
backend=rocksdb
serializer=binary
store=$1
rocksdb.data_path=rocksdb-data/data_DEFAULT-$1
rocksdb.wal_path=rocksdb-data/wal_DEFAULT-$1
EOF
}

schema() {
    local g=$1
    hg --graph "${g}" schema property-key --name name --data-type TEXT >/dev/null
    hg --graph "${g}" schema property-key --name age --data-type INT >/dev/null
    hg --graph "${g}" schema property-key --name weight --data-type DOUBLE >/dev/null
    hg --graph "${g}" schema vertex-label --name person \
        --id-strategy CUSTOMIZE_STRING --properties name,age >/dev/null
    hg --graph "${g}" schema edge-label --name knows \
        --source person --target person --properties weight >/dev/null
}

reset_graph() {
    local g=$1
    hg --graph "${g}" graph mode-set NONE >/dev/null 2>&1 || true
    if ! hg graph get "${g}" >/dev/null 2>&1; then
        config "${g}" > "${out}/${g}.properties"
        hg graph create "${g}" --config "${out}/${g}.properties" >/dev/null
    fi
    hg graph clear "${g}" >/dev/null
    schema "${g}"
}

snapshot() {
    local graph=$1 dest=$2
    if [[ -n ${user} ]]; then
        "${python3}" "${here}/snapshot.py" --url "${url}" --graph "${graph}" \
            --user "${user}" --password "${password}" --out "${dest}"
    else
        "${python3}" "${here}/snapshot.py" --url "${url}" --graph "${graph}" --out "${dest}"
    fi
}

"${python3}" "${here}/dataset.py" --rows "${rows}" --dir "${data}"

echo "== source graph"
reset_graph interop_src
hg --graph interop_src import "${data}/vertices.csv" --label person --id-field pid >/dev/null
hg --graph interop_src import "${data}/edges.csv" --edges --label knows \
    --source-field frm --target-field to >/dev/null
snapshot interop_src "${out}/src.json"
grep -q '"id"' "${out}/src.json"

echo "== java backup -> rust restore"
mkdir -p "${out}/java-archive"
java_tool --graph interop_src backup -d "${out}/java-archive" >/dev/null
reset_graph interop_rust_from_java
hg --graph interop_rust_from_java restore -d "${out}/java-archive" >/dev/null
snapshot interop_rust_from_java "${out}/rust-from-java.json"
diff -u "${out}/src.json" "${out}/rust-from-java.json"

echo "== rust backup (java layout) -> java restore"
mkdir -p "${out}/rust-archive"
hg --graph interop_src backup -d "${out}/rust-archive" --layout java >/dev/null
reset_graph interop_java_from_rust
hg --graph interop_java_from_rust graph mode-set RESTORING >/dev/null
java_tool --graph interop_java_from_rust restore -d "${out}/rust-archive" -t vertex,edge >/dev/null
hg --graph interop_java_from_rust graph mode-set NONE >/dev/null
snapshot interop_java_from_rust "${out}/java-from-rust.json"
diff -u "${out}/src.json" "${out}/java-from-rust.json"

if [[ ${keep} -eq 0 ]]; then
    rm -rf "${data}"
fi
echo "archive interop: bidirectional match verified"
