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

url=http://127.0.0.1:8081
user=
password=
rust=
java_loader=
rows=2000
data=difftest-data
out=difftest-out
keep=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --rust) rust=$2; shift 2 ;;
        --java-loader) java_loader=$2; shift 2 ;;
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

[[ -n ${rust} && -n ${java_loader} ]] || { echo "--rust and --java-loader are required" >&2; exit 2; }
[[ -n ${JAVA_HOME:-} ]] || { echo "JAVA_HOME must point at a JDK" >&2; exit 2; }

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
python3="${PYTHON:-python3}"
mkdir -p "${data}" "${out}"
rm -f "${out}"/*.json

conn=(--url "${url}" --graphspace DEFAULT)
if [[ -n ${user} ]]; then
    conn+=(--user "${user}" --password "${password}")
fi

hg() {
    "${rust}" "${conn[@]}" "$@"
}

host=$(echo "${url}" | sed -e 's|https\?://||' -e 's|:.*||')
port=$(echo "${url}" | sed -e 's|.*:||')
if [[ ${port} == "${host}" ]]; then port=80; fi

graph_config() {
    local factory=org.apache.hugegraph.HugeFactory
    if [[ -n ${user} ]]; then
        factory=org.apache.hugegraph.auth.HugeFactoryAuthProxy
    fi
    cat <<EOF
gremlin.graph=${factory}
backend=rocksdb
serializer=binary
store=$1
rocksdb.data_path=rocksdb-data/data_DEFAULT-$1
rocksdb.wal_path=rocksdb-data/wal_DEFAULT-$1
EOF
}

prepare_graph() {
    local graph=$1
    if ! hg graph get "${graph}" >/dev/null 2>&1; then
        graph_config "${graph}" > "${out}/${graph}.properties"
        hg graph create "${graph}" --config "${out}/${graph}.properties" >/dev/null
    fi
    hg graph clear "${graph}" >/dev/null
    hg --graph "${graph}" schema property-key --name name --data-type TEXT >/dev/null
    hg --graph "${graph}" schema property-key --name age --data-type INT >/dev/null
    hg --graph "${graph}" schema property-key --name weight --data-type DOUBLE >/dev/null
    hg --graph "${graph}" schema vertex-label --name person \
        --id-strategy CUSTOMIZE_STRING --properties name,age >/dev/null
    hg --graph "${graph}" schema edge-label --name knows \
        --source person --target person --properties weight >/dev/null
}

"${python3}" "${here}/dataset.py" --rows "${rows}" --dir "${data}"

echo "== rust: import"
prepare_graph difft_rust
hg --graph difft_rust import "${data}/vertices.csv" --label person \
    --id-field pid --batch-size 500 >/dev/null
hg --graph difft_rust import "${data}/edges.csv" --edges --label knows \
    --source-field frm --target-field to --batch-size 500 >/dev/null

echo "== java: import"
prepare_graph difft_java
sed -e "s|@VERTICES@|$(realpath "${data}")/vertices.csv|" \
    -e "s|@EDGES@|$(realpath "${data}")/edges.csv|" \
    "${here}/loader.json.in" > "${data}/loader.json"

loader_args=(-f "${data}/loader.json" -g difft_java -h "${host}" -p "${port}")
if [[ -n ${user} ]]; then
    loader_args+=(--username "${user}" --password "${password}")
fi
"${java_loader}/bin/hugegraph-loader.sh" "${loader_args[@]}" \
    --batch-size 500 > "${out}/java-loader.log" 2>&1 || {
        tail -20 "${out}/java-loader.log" >&2
        echo "java loader failed" >&2
        exit 1
    }

snap() {
    local graph=$1 dest=$2
    if [[ -n ${user} ]]; then
        "${python3}" "${here}/snapshot.py" --url "${url}" --graph "${graph}" \
            --user "${user}" --password "${password}" --out "${dest}"
    else
        "${python3}" "${here}/snapshot.py" --url "${url}" --graph "${graph}" --out "${dest}"
    fi
}

echo "== snapshot"
snap difft_rust "${out}/rust.json"
snap difft_java "${out}/java.json"

echo "== compare"
if diff -u "${out}/rust.json" "${out}/java.json" > "${out}/diff.txt"; then
    echo "identical: $(grep -c '"id"' "${out}/rust.json") records"
else
    head -60 "${out}/diff.txt"
    echo "graphs differ, see ${out}/diff.txt" >&2
    exit 1
fi

if [[ ${keep} -eq 0 ]]; then
    rm -rf "${data}"
fi
