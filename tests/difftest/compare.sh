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
# Compares the snapshots a matrix run produced. Every row has to match the
# reference row exactly; a diff is printed and the exit status carries the
# verdict, so this works both locally and as the last CI job.
#
# usage: compare.sh OUTPUT_DIR [REFERENCE]

set -euo pipefail

dir=${1:?directory of snapshots}
reference=${2:-java_java}
reference_file="${dir}/${reference}.json"

[[ -f ${reference_file} ]] || { echo "no snapshot for ${reference} in ${dir}" >&2; exit 2; }

status=0
found=0
for file in "${dir}"/*.json; do
    name=$(basename "${file}" .json)
    [[ ${name} == "${reference}" ]] && continue
    found=$((found + 1))
    if diff -u "${reference_file}" "${file}" > "${dir}/diff-${name}.txt"; then
        echo "   ${reference} == ${name}"
    else
        head -40 "${dir}/diff-${name}.txt"
        echo "   ${reference} != ${name}" >&2
        status=1
    fi
done

if [[ ${found} -eq 0 ]]; then
    echo "only ${reference} was produced, nothing to compare" >&2
    exit 2
fi
exit "${status}"
