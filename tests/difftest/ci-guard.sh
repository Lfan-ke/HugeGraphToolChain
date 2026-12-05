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

export RUST_TEST_NOCAPTURE=1

log=$(mktemp)
trap 'rm -f "${log}" || true' EXIT

status=0
"$@" 2>&1 | tee "${log}" || status=$?
if [[ ${status} -ne 0 ]]; then
    exit "${status}"
fi

if grep -q "not set, skipping" "${log}"; then
    {
        echo "::error::a suite in this job skipped itself: the environment it needs was not there"
        grep -n "not set, skipping" "${log}"
    } >&2
    exit 1
fi
