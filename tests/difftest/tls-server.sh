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
#
# Brings up a HugeGraph 1.7.0 instance that speaks TLS, for the upstream HTTPS
# group. The group's fixture downloads `hugegraph.truststore` from the upstream
# binary branch and connects to whatever that file trusts, so the server has to
# present the certificate from the same branch: `dist/server/
# hugegraph-server.keystore`. A locally generated pair would be rejected.
#
# The store also has to exist before the server opens it, and `init-store.sh`
# cannot run with an authenticator in place, so the store is initialised with the
# plain factory and left that way — the HTTPS tests send credentials a server
# without an authenticator ignores.
#
# `--scheme http` starts the same instance without TLS. The HTTPS group needs
# that too: its base class opens a client on 8080 before the TLS case runs.
#
# `--authenticator` enables `StandardAuthenticator` with the password the
# fixtures send. The store still has to be created without it: the proxy's
# static initialiser cannot open a store that does not exist yet, so init-store
# runs with the plain factory and the proxy replaces it before the first start.
#
# usage: tls-server.sh --distro DIR --workdir DIR [--keystore FILE]
#                      [--port 8443] [--scheme https] [--gremlin-port 8182]
#                      [--authenticator] [--java-home DIR] start|stop

set -uo pipefail

distro=
workdir=
keystore=
port=8443
scheme=https
gremlin_port=8182
authenticator=0
java_home=${JAVA_HOME:-}
action=

while [[ $# -gt 0 ]]; do
    case "$1" in
        --distro) distro=$2; shift 2 ;;
        --workdir) workdir=$2; shift 2 ;;
        --keystore) keystore=$2; shift 2 ;;
        --port) port=$2; shift 2 ;;
        --scheme) scheme=$2; shift 2 ;;
        --gremlin-port) gremlin_port=$2; shift 2 ;;
        --authenticator) authenticator=1; shift ;;
        --java-home) java_home=$2; shift 2 ;;
        start|stop) action=$1; shift ;;
        -h|--help) sed -n '20,45p' "${BASH_SOURCE[0]}"; exit 0 ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
done

[[ -n ${workdir} && -n ${action} ]] || { echo "--workdir and start|stop are required" >&2; exit 2; }
[[ -n ${java_home} ]] || { echo "JAVA_HOME or --java-home must point at a JDK 11" >&2; exit 2; }

if [[ ${action} == stop ]]; then
    [[ -x ${workdir}/bin/stop-hugegraph.sh ]] && ( cd "${workdir}" && JAVA_HOME="${java_home}" bin/stop-hugegraph.sh >/dev/null 2>&1 )
    exit 0
fi

[[ -d ${distro} ]] || { echo "no distribution at ${distro}" >&2; exit 2; }
if [[ ${scheme} == https ]]; then
    [[ -f ${keystore} ]] || { echo "no keystore at ${keystore}" >&2; exit 2; }
fi

"${workdir}/bin/stop-hugegraph.sh" >/dev/null 2>&1 || true
sleep 2
rm -rf "${workdir}"
mkdir -p "${workdir}"
# A copy without the previous instance's data and logs: the store is created
# below, and inheriting one makes the server report it as uninitialised.
( cd "${distro}" && tar cf - --exclude=logs --exclude=rocksdb-data --exclude=data . ) \
    | ( cd "${workdir}" && tar xf - )

[[ ${scheme} == https ]] && cp "${keystore}" "${workdir}/conf/hugegraph-server.keystore"
find "${workdir}/conf/graphs" -maxdepth 1 -name '*.properties' ! -name 'hugegraph.properties' -delete

python3 - "${workdir}/conf/rest-server.properties" "${scheme}://127.0.0.1:${port}" "${scheme}" <<'PY'
import sys
path, url, scheme = sys.argv[1], sys.argv[2], sys.argv[3]
out = []
for line in open(path, encoding="utf-8"):
    if line.startswith("restserver.url="):
        line = f"restserver.url={url}\n"
    out.append(line)
text = "".join(out)
if scheme == "https" and "ssl.keystore_file" not in text:
    text += "ssl.keystore_file=conf/hugegraph-server.keystore\n"
    text += "ssl.keystore_password=hugegraph\n"
open(path, "w", encoding="utf-8").write(text)
PY

sed -i 's|^gremlin\.graph=.*|gremlin.graph=org.apache.hugegraph.HugeFactory|' \
    "${workdir}/conf/graphs/hugegraph.properties"
# The Gremlin server has a port of its own and the REST server talks to it, so
# two instances on one host have to be given different ones — otherwise the
# second starts, fails to bind 8182 and exits without a word.
sed -i "s|^#port: 8182|port: ${gremlin_port}|" "${workdir}/conf/gremlin-server.yaml"
sed -i "s|^#gremlinserver.url=.*|gremlinserver.url=http://127.0.0.1:${gremlin_port}|" \
    "${workdir}/conf/rest-server.properties"
if [[ ${authenticator} -eq 1 ]]; then
    # The image ships these three commented out, and `init-store` has to see them
    # so the admin user is created with the password the fixtures send. Turning
    # them on afterwards would leave a graph with no users in it.
    python3 - "${workdir}/conf/rest-server.properties" <<'PY'
import sys

path = sys.argv[1]
wanted = {
    "auth.authenticator": "org.apache.hugegraph.auth.StandardAuthenticator",
    "auth.admin_pa": "pa",
    "auth.graph_store": "hugegraph",
}
out = []
seen = set()
for line in open(path, encoding="utf-8"):
    key = line.split("=", 1)[0].lstrip("#").strip()
    if key in wanted:
        out.append(f"{key}={wanted[key]}\n")
        seen.add(key)
    else:
        out.append(line)
for key, value in wanted.items():
    if key not in seen:
        out.append(f"{key}={value}\n")
open(path, "w", encoding="utf-8").write("".join(out))
PY
fi

( cd "${workdir}" && yes pa | JAVA_HOME="${java_home}" bin/init-store.sh >/tmp/tls-init.log 2>&1 )
if [[ ${authenticator} -eq 1 ]]; then
    sed -i 's|^gremlin\.graph=.*|gremlin.graph=org.apache.hugegraph.auth.HugeFactoryAuthProxy|' \
        "${workdir}/conf/graphs/hugegraph.properties"
fi

# The store holds many files open; raise the limit as far as this host allows
# rather than to a fixed number, because a value above the hard limit fails and
# used to abort the start silently.
limit=$(ulimit -Hn 2>/dev/null || echo 1024)
[[ ${limit} == unlimited ]] && limit=65536
started=$(date +%s)
( cd "${workdir}" && ulimit -n "${limit}" 2>/dev/null; echo "open files: $(ulimit -n)"
  JAVA_HOME="${java_home}" bin/start-hugegraph.sh >/tmp/tls-start.log 2>&1
  echo "start script exit: $?" >&2
  tail -2 /tmp/tls-start.log )

# A cold JVM on a small runner takes over a minute to open the store, and the
# script that launches it returns as soon as the process is up, so readiness is
# waited for here rather than assumed.
code=000
for _ in $(seq 1 100); do
    code=$(curl -sk -u admin:pa -o /dev/null -w "%{http_code}" -m 5 "${scheme}://127.0.0.1:${port}/graphs" || true)
    [[ ${code} == 200 ]] && break
    sleep 2
done
echo "waited $(( $(date +%s) - started ))s"
echo "${scheme} endpoint: ${scheme}://127.0.0.1:${port}/graphs -> ${code}"
[[ ${code} == 200 ]] || {
    echo "--- what the server said"
    tail -20 "${workdir}/logs/hugegraph-server.log" 2>/dev/null
    echo "--- what the launcher said"
    cat /tmp/tls-start.log 2>/dev/null | tail -20
    echo "--- what the store initialiser said"
    tail -10 /tmp/tls-init.log 2>/dev/null
    exit 3
}
