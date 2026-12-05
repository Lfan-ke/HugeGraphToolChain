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

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

if [[ "${1:-}" == "--local" ]]; then
  echo "Verifying local ASF release readiness..."
  cargo run --manifest-path dev/xtask/Cargo.toml -- release-check
  cargo test --workspace --all-features
  echo "verify_rc.sh --local: PASS"
  exit 0
fi

TARBALL="${1:?usage: verify_rc.sh [--local | <source-tarball.tar.gz>]}"
SHA_FILE="${TARBALL}.sha512"
ASC_FILE="${TARBALL}.asc"

if [[ -f "$SHA_FILE" ]]; then
  sha512sum -c "$SHA_FILE"
else
  echo "missing sha512 checksum: $SHA_FILE" >&2
  exit 1
fi

if [[ -f "$ASC_FILE" ]]; then
  gpg --verify "$ASC_FILE" "$TARBALL"
else
  echo "missing GPG signature: $ASC_FILE" >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
tar -xzf "$TARBALL" -C "$TMP_DIR"
SRC_DIR="$(find "$TMP_DIR" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
cd "$SRC_DIR"
cargo run --manifest-path dev/xtask/Cargo.toml -- release-check
cargo test --workspace --all-features
echo "verify_rc.sh: PASS"
