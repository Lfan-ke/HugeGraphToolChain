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
python3="${PYTHON:-python3}"

url=http://127.0.0.1:8080
user=
password=
rust=
java_loader=
rows=2000
data=difftest-data
out=difftest-out
row_arg=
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
        --row) row_arg=$2; shift 2 ;;
        --keep) keep=1; shift ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
done

[[ -n ${rust} ]] || { echo "--rust is required" >&2; exit 2; }
[[ -n ${JAVA_HOME:-} ]] || { echo "JAVA_HOME must point at a JDK" >&2; exit 2; }

mkdir -p "${data}" "${out}"
host=$(echo "${url}" | sed -e 's|https\?://||' -e 's|:.*||')
port=$(echo "${url}" | sed -e 's|.*:||')
if [[ ${port} == "${host}" ]]; then port=80; fi

selected=(java_java rust_transport rust_client rust_loader rust_cli java_loader)
if [[ -n ${row_arg} ]]; then
    selected=("${row_arg}")
fi

needs_bridge=0
for r in "${selected[@]}"; do
    case "${r}" in
        java_java|rust_transport|rust_client|rust_loader) needs_bridge=1 ;;
    esac
done

bridge_dir="${here}/bridge"
lib_dir="${bridge_dir}/lib"
classes="${bridge_dir}/classes"

if [[ ${needs_bridge} -eq 1 ]]; then
    cargo build --release --manifest-path "${root}/Cargo.toml" -p hugegraph-ffi
    target_dir="${CARGO_TARGET_DIR:-${root}/target}"
    native_dir="${target_dir}/release"

    mkdir -p "${lib_dir}" "${classes}"
    jna_ver=5.14.0
    jnr_ver=2.2.16
    jffi_ver=1.3.13
    asm_ver=9.6
    mvn_central="https://repo1.maven.org/maven2"
    jars=(
        "net/java/dev/jna/jna/${jna_ver}/jna-${jna_ver}.jar"
        "com/github/jnr/jnr-ffi/${jnr_ver}/jnr-ffi-${jnr_ver}.jar"
        "com/github/jnr/jffi/${jffi_ver}/jffi-${jffi_ver}.jar"
        "com/github/jnr/jffi/${jffi_ver}/jffi-${jffi_ver}-native.jar"
        "org/ow2/asm/asm/${asm_ver}/asm-${asm_ver}.jar"
        "org/ow2/asm/asm-commons/${asm_ver}/asm-commons-${asm_ver}.jar"
        "org/ow2/asm/asm-analysis/${asm_ver}/asm-analysis-${asm_ver}.jar"
        "org/ow2/asm/asm-tree/${asm_ver}/asm-tree-${asm_ver}.jar"
        "org/ow2/asm/asm-util/${asm_ver}/asm-util-${asm_ver}.jar"
        "com/github/jnr/jnr-a64asm/1.0.0/jnr-a64asm-1.0.0.jar"
        "com/github/jnr/jnr-x86asm/1.0.2/jnr-x86asm-1.0.2.jar"
    )
    for rel in "${jars[@]}"; do
        jar_name=$(basename "${rel}")
        jar_path="${lib_dir}/${jar_name}"
        if [[ ! -f "${jar_path}" ]] || ! "${JAVA_HOME}/bin/jar" tf "${jar_path}" >/dev/null 2>&1; then
            rm -f "${jar_path}" "${jar_path}.tmp"
            curl -fsSL --retry 8 --retry-all-errors --retry-delay 3 -o "${jar_path}.tmp" "${mvn_central}/${rel}"
            "${JAVA_HOME}/bin/jar" tf "${jar_path}.tmp" >/dev/null
            mv -f "${jar_path}.tmp" "${jar_path}"
        fi
    done

    mapfile -t sources < <(find "${bridge_dir}/src" -name '*.java')
    "${JAVA_HOME}/bin/javac" -d "${classes}" -cp "${lib_dir}/*" "${sources[@]}"
    export DIFFTEST_NATIVE_DIR="${native_dir}"
fi

native_dir="${DIFFTEST_NATIVE_DIR:-${root}/target/release}"
java_args=(-cp "${classes}:${lib_dir}/*" -Djna.library.path="${native_dir}"
    -Djava.library.path="${native_dir}" -Ddifftest.native="${native_dir}/libhugegraph_ffi.so"
    org.apache.hugegraph.difftest.Harness)

hg() {
    "${rust}" --url "${url}" --graphspace DEFAULT \
        ${user:+--user "${user}" --password "${password}"} "$@"
}

graph_config() {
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

prepare_cli() {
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

snapshot() {
    local graph=$1 dest=$2
    if [[ -n ${user} ]]; then
        "${python3}" "${here}/snapshot.py" --url "${url}" --graph "${graph}" \
            --user "${user}" --password "${password}" --out "${dest}"
    else
        "${python3}" "${here}/snapshot.py" --url "${url}" --graph "${graph}" --out "${dest}"
    fi
}

run_row() {
    local row=$1 graph="difft_matrix_$1"
    echo "== ${row} (${graph})"
    case "${row}" in
        java_java|rust_transport|rust_client|rust_loader)
            graph_config "${graph}" > "${out}/${graph}.properties"
            "${JAVA_HOME}/bin/java" "${java_args[@]}" --mode "${row}" --base "${url}" --graph "${graph}" \
                --data "${data}" --config "${out}/${graph}.properties" \
                ${user:+--user "${user}" --password "${password}"} \
                > "${out}/${graph}.log" 2>&1 || {
                tail -20 "${out}/${graph}.log" >&2
                echo "${row} failed" >&2
                return 1
            }
            ;;
        rust_cli)
            prepare_cli "${graph}"
            hg --graph "${graph}" import "${data}/vertices.csv" --label person \
                --id-field pid --batch-size 500 >/dev/null
            hg --graph "${graph}" import "${data}/edges.csv" --edges --label knows \
                --source-field frm --target-field to --batch-size 500 >/dev/null
            ;;
        java_loader)
            [[ -n ${java_loader} ]] || { echo "--java-loader required for java_loader row" >&2; return 2; }
            prepare_cli "${graph}"
            sed -e "s|@VERTICES@|$(realpath "${data}")/vertices.csv|" \
                -e "s|@EDGES@|$(realpath "${data}")/edges.csv|" \
                "${here}/loader.json.in" > "${data}/loader.json"
            "${java_loader}/bin/hugegraph-loader.sh" -f "${data}/loader.json" \
                -g "${graph}" -h "${host}" -p "${port}" --batch-size 500 \
                ${user:+--username "${user}" --password "${password}"} \
                > "${out}/${graph}.log" 2>&1 || {
                tail -20 "${out}/${graph}.log" >&2
                echo "${row} failed" >&2
                return 1
            }
            ;;
    esac
    snapshot "${graph}" "${out}/${row}.json"
    echo "   $(grep -c '"id"' "${out}/${row}.json") records"
}

"${python3}" "${here}/dataset.py" --rows "${rows}" --dir "${data}"

for row in "${selected[@]}"; do
    run_row "${row}"
done

if [[ ${#selected[@]} -eq 1 ]]; then
    if [[ ${keep} -eq 0 ]]; then rm -rf "${data}"; fi
    exit 0
fi

echo "== compare"
"${here}/compare.sh" "${out}" "${selected[0]}"
status=$?
if [[ ${keep} -eq 0 ]]; then rm -rf "${data}"; fi
exit "${status}"
