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
# Runs the upstream client suite unchanged, against this server.
#
# It is the "as-is" half of the upstream story: `crates/hg-client/tests/
# upstream_port.rs` carries the assertions, this runs the original tests. The
# suite is integration-only, so it needs a running server; the upstream fixtures
# assume the default graph "hugegraph" on http://localhost:8080 with no
# authentication.
#
# Prerequisites, none of which this script downloads:
#   * the upstream source at the 1.7.0 tag (`hugegraph-toolchain`),
#   * a Maven installation,
#   * a JDK 11,
#   * a HugeGraph 1.7.0 server answering on port 8080 without an authenticator.
#
# The verdict is on *which* classes failed, not on how many cases did: two of the
# groups need an environment this repository does not run (a TLS endpoint and an
# authenticator), and the number of cases those groups reach varies between runs.
# `--allow-failing` names the classes that may fail for that reason; any other
# failing class fails the run.
#
# usage: upstream.sh --source DIR --maven PATH --java-home DIR
#                    [--module NAME] [--url URL]
#                    [--only CLASS[,CLASS]] [--exclude CLASS[,CLASS]]
#                    [--group auth] [--fork-per-class]
#                    [--allow-failing GLOB[,GLOB]]

set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source_dir=
maven=
java_home=${JAVA_HOME:-}
module=hugegraph-client
url=http://127.0.0.1:8080
exclusions=()
only=()
allowed=()
reuse_forks=1

while [[ $# -gt 0 ]]; do
    case "$1" in
        --source) source_dir=$2; shift 2 ;;
        --maven) maven=$2; shift 2 ;;
        --java-home) java_home=$2; shift 2 ;;
        --module) module=$2; shift 2 ;;
        --url) url=$2; shift 2 ;;
        --exclude) exclusions+=("$2"); shift 2 ;;
        --only) IFS=, read -r -a parts <<< "$2"; only+=("${parts[@]}"); shift 2 ;;
        --group)
            # Named groups exist because surefire matches `-Dtest` against class
            # names: a package glob silently selects nothing and the run then
            # "passes" with no tests, which is worse than failing.
            case "$2" in
                auth)
                    only+=(AccessApiTest GroupApiTest UserApiTest TargetApiTest
                           ProjectApiTest BelongApiTest LoginApiTest LogoutApiTest
                           TokenApiTest)
                    ;;
                *) echo "unknown group \`$2\`; known: auth" >&2; exit 2 ;;
            esac
            shift 2 ;;
        --allow-failing) IFS=, read -r -a parts <<< "$2"; allowed+=("${parts[@]}"); shift 2 ;;
        --fork-per-class)
            # One JVM per test class. The fixtures never close their clients, so
            # a shared JVM accumulates connection pools until the server stops
            # answering; a fresh JVM per class throws them away with the process.
            reuse_forks=0
            shift ;;
        -h|--help) sed -n '20,40p' "${BASH_SOURCE[0]}"; exit 0 ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
done

[[ -n ${source_dir} && -n ${maven} && -n ${java_home} ]] || {
    echo "--source, --maven and --java-home are required" >&2
    exit 2
}

# `--url` only guards the run: the suite takes its own endpoints from its
# fixtures, which is why the HTTPS group needs a server on 8443 and this check
# needs to be told where to look.
code=$(curl -sk -o /dev/null -w '%{http_code}' -m 3 "${url}/versions" || true)
if [[ ${code} != 200 ]]; then
    echo "no server on ${url} (got ${code}); start one first" >&2
    exit 2
fi

export JAVA_HOME=${java_home}
export PATH="${java_home}/bin:${PATH}"

source_dir=$(cd "${source_dir}" && pwd)
report="${source_dir}/${module}/target/surefire-reports"

cd "${source_dir}"
rm -rf "${report}"

# `--only` and `--exclude` become surefire filters. `--only` is how a group that
# needs its own environment is run on its own; `--exclude` removes one from a
# whole-suite run.
test_filter=()
if [[ ${#only[@]} -gt 0 ]]; then
    joined=$(printf ',%s' "${only[@]}")
    test_filter=("-Dtest=${joined#,}")
    echo "only: ${only[*]}"
elif [[ ${#exclusions[@]} -gt 0 ]]; then
    joined=$(printf ',!%s' "${exclusions[@]}")
    test_filter=("-Dtest=${joined#,}")
    echo "excluding: ${exclusions[*]}"
fi

"${maven}" -B -pl "${module}" test -DfailIfNoTests=false -DforkCount=1 \
    -DreuseForks=$([[ ${reuse_forks} -eq 1 ]] && echo true || echo false) \
    "${test_filter[@]}" > /tmp/upstream-suite.log 2>&1
status=$?

summary=3
echo "reports: ${report}"
if [[ ! -d ${report} ]]; then
    echo "no surefire reports: the test filter matched nothing"
fi
export UPSTREAM_ALLOW="${allowed[*]:-}"
if [[ -d ${report} ]]; then
    python3 - "${report}" <<'PY'
import fnmatch
import glob
import os
import re
import sys

allowed = [p for p in os.environ.get("UPSTREAM_ALLOW", "").split() if p]

total = {"run": 0, "fail": 0, "err": 0, "skip": 0}
failing = []
for path in sorted(glob.glob(sys.argv[1] + "/*.txt")):
    text = open(path, encoding="utf-8", errors="ignore").read()
    m = re.search(r"Tests run: (\d+), Failures: (\d+), Errors: (\d+), Skipped: (\d+)", text)
    if not m:
        continue
    run, fail, err, skip = map(int, m.groups())
    total["run"] += run
    total["fail"] += fail
    total["err"] += err
    total["skip"] += skip
    if fail or err:
        failing.append((os.path.basename(path)[:-4], run, fail, err))

print("tests={run} failures={fail} errors={err} skipped={skip}".format(**total))

# A report that names no test is a run that proved nothing: the usual cause is a
# filter that matched a class but selected none of its methods. Saying so loudly
# is the difference between a green job and a green job that tested nothing.
if total["run"] == 0:
    print("no tests ran: the report holds no test case")
    sys.exit(4)
if total["run"] == total["skip"]:
    print("every one of the {run} tests was skipped".format(**total))
    sys.exit(4)

unexpected = []
for name, run, fail, err in failing:
    excused = any(fnmatch.fnmatch(name, pattern) for pattern in allowed)
    print("  {name}: run={run} fail={fail} err={err}{note}".format(
        name=name, run=run, fail=fail, err=err,
        note=" (allowed)" if excused else ""))
    if not excused:
        unexpected.append(name)
if unexpected:
    print("unexpected failing classes: " + ", ".join(unexpected))
    sys.exit(3)
sys.exit(0)
PY
    summary=$?
fi

echo "maven exit: ${status} (see /tmp/upstream-suite.log)"
if [[ ${status} -ne 0 && ${summary} -ne 0 ]]; then
    # The full build log is long and the summary above only covers the tests
    # that ran, so the tail is what explains a failure that produced no report.
    echo "--- last lines of the build log"
    tail -25 /tmp/upstream-suite.log
fi

# A missing report counts as a failure: the run is only meaningful if the suite
# produced one.
exit "${summary}"
