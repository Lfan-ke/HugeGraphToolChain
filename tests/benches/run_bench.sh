#!/usr/bin/env bash
#
# Licensed to the Apache Software Foundation (ASF) under one or more
# contributor license agreements.  See the NOTICE file distributed with
# this work for additional information regarding copyright ownership.
# The ASF licenses this file to You under the Apache License, Version 2.0
# (the "License"); you may not use this file except in compliance with
# the License.  You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.

set -euo pipefail

usage() {
    cat <<'USAGE'
usage: run_bench.sh --hugegraph PATH [--java-loader DIR] [options]

  --hugegraph PATH    built Rust release binary
  --java-loader DIR   extracted apache-hugegraph-loader-* directory
  --url URL           server base URL, default http://127.0.0.1:18080
  --graph NAME        target graph, default hugegraph
  --vertices N        vertex count, default 20000
  --edges N           edge count, default 50000
  --threads N         concurrency, default 8
  --data DIR          dataset directory, default /tmp/hg-bench-data
USAGE
}

url="http://127.0.0.1:18080"
graph="hugegraph"
vertices=20000
edges=50000
threads=8
data="/tmp/hg-bench-data"
hugegraph=""
java_loader=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --hugegraph) hugegraph="$2"; shift 2 ;;
        --java-loader) java_loader="$2"; shift 2 ;;
        --url) url="$2"; shift 2 ;;
        --graph) graph="$2"; shift 2 ;;
        --vertices) vertices="$2"; shift 2 ;;
        --edges) edges="$2"; shift 2 ;;
        --threads) threads="$2"; shift 2 ;;
        --data) data="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown option $1" >&2; usage; exit 2 ;;
    esac
done

[[ -n "${hugegraph}" ]] || { usage; exit 2; }
[[ -x "${hugegraph}" ]] || { echo "missing binary: ${hugegraph}" >&2; exit 2; }

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
conn=(--url "${url}" --graph "${graph}")

echo "=== Environment ==="
uname -srm
lscpu | grep -E "Model name|CPU\(s\):" || true
free -h | grep Mem: || true
rustc --version || true
java -version 2>&1 | head -n 2 || true
ls -lh "${hugegraph}"
if [[ -n "${java_loader}" ]]; then du -sh "${java_loader}"; fi

rm -rf "${data}"
mkdir -p "${data}"
python3 "${here}/gen_dataset.py" --vertices "${vertices}" --edges "${edges}" --seed 20261205 --out "${data}"
sed -e "s|@VERTICES@|${data}/vertices.csv|" \
    -e "s|@EDGES@|${data}/edges.csv|" \
    "${here}/loader.json.in" > "${data}/loader.json"
mv "${data}/persons.csv" "${data}/vertices.csv"
mv "${data}/knows.csv" "${data}/edges.csv"

setup_schema() {
    "${hugegraph}" "${conn[@]}" graph clear "${graph}" "I'm sure to delete all data" >/dev/null 2>&1 || true
    curl -fsS -X POST "${url}/graphs/${graph}/schema/propertykeys" -H 'Content-Type: application/json' -d '{"name":"id","data_type":"TEXT"}' >/dev/null || true
    curl -fsS -X POST "${url}/graphs/${graph}/schema/propertykeys" -H 'Content-Type: application/json' -d '{"name":"name","data_type":"TEXT"}' >/dev/null || true
    curl -fsS -X POST "${url}/graphs/${graph}/schema/propertykeys" -H 'Content-Type: application/json' -d '{"name":"age","data_type":"INT"}' >/dev/null || true
    curl -fsS -X POST "${url}/graphs/${graph}/schema/propertykeys" -H 'Content-Type: application/json' -d '{"name":"weight","data_type":"DOUBLE"}' >/dev/null || true
    curl -fsS -X POST "${url}/graphs/${graph}/schema/vertexlabels" -H 'Content-Type: application/json' -d '{"name":"person","id_strategy":"CUSTOMIZE_STRING","properties":["id","name","age"],"nullable_keys":["id","name","age"]}' >/dev/null || true
    curl -fsS -X POST "${url}/graphs/${graph}/schema/edgelabels" -H 'Content-Type: application/json' -d '{"name":"knows","source_label":"person","target_label":"person","frequency":"SINGLE","properties":["weight"],"nullable_keys":["weight"]}' >/dev/null || true
}

echo "=== Cold Startup (5 runs avg ms) ==="
python3 - <<PY
import subprocess, time
def avg_ms(cmd):
    times = []
    for _ in range(5):
        t0 = time.perf_counter()
        subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
        times.append((time.perf_counter() - t0) * 1000.0)
    return sum(times)/len(times), min(times), max(times)
r_avg, r_min, r_max = avg_ms(["${hugegraph}", "--version"])
print(f"rust_cli_startup_ms: avg={r_avg:.2f} min={r_min:.2f} max={r_max:.2f}")
PY

echo "=== Rust Loader Benchmark (${vertices}V + ${edges}E) ==="
setup_schema
/usr/bin/time -f "rust_vertices: elapsed=%e s rss_kb=%M" \
    "${hugegraph}" "${conn[@]}" import "${data}/vertices.csv" \
    --label person --id-field id --batch-size 500 --threads "${threads}"
/usr/bin/time -f "rust_edges: elapsed=%e s rss_kb=%M" \
    "${hugegraph}" "${conn[@]}" import "${data}/edges.csv" --edges \
    --label knows --source-field src --source-label person --target-field dst --target-label person \
    --batch-size 500 --threads "${threads}"

echo "=== Rust Query Latency (50 runs g.V().count()) ==="
python3 - <<PY
import subprocess, time, statistics
lat = []
for _ in range(50):
    t0 = time.perf_counter()
    subprocess.run(["${hugegraph}", "--url", "${url}", "--graph", "${graph}", "gremlin", "exec", "g.V().count()"],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    lat.append((time.perf_counter() - t0) * 1000.0)
lat.sort()
print(f"rust_query_ms: p50={lat[25]:.2f} p95={lat[47]:.2f} p99={lat[49]:.2f} mean={statistics.mean(lat):.2f}")
PY

if [[ -n "${java_loader}" ]]; then
    echo "=== Java Loader Benchmark (${vertices}V + ${edges}E) ==="
    setup_schema
    host="$(echo "${url}" | sed -e 's|https\?://||' -e 's|:.*||')"
    port="$(echo "${url}" | sed -e 's|.*:||' -e 's|/.*||')"
    /usr/bin/time -f "java_total: elapsed=%e s rss_kb=%M" \
        "${java_loader}/bin/hugegraph-loader.sh" \
        -f "${data}/loader.json" -g "${graph}" \
        -h "${host}" -p "${port}" \
        --batch-size 500 --batch-insert-threads "${threads}" || true
fi
