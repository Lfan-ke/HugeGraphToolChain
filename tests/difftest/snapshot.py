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
"""Dumps the observable state of a graph as canonical JSON.

Both loaders write into their own graph; comparing these files says whether
they produced the same graph, independently of how either one talks to the
server.
"""

import argparse
import base64
import gzip
import json
import sys
import urllib.request


def fetch(url: str, auth: str | None) -> dict:
    request = urllib.request.Request(url)
    request.add_header("Accept-Encoding", "identity")
    if auth:
        token = base64.b64encode(auth.encode()).decode()
        request.add_header("Authorization", f"Basic {token}")
    with urllib.request.urlopen(request, timeout=180) as response:
        raw = response.read()
    # The server gzips even when the client asks for identity.
    if raw[:2] == b"\x1f\x8b":
        raw = gzip.decompress(raw)
    return json.loads(raw)


def canonical(base: str, graph: str, key: str, auth: str | None) -> list:
    url = f"{base}/graphspaces/DEFAULT/graphs/{graph}/graph/{key}?limit=-1"
    items = []
    for item in fetch(url, auth).get(key, []):
        entry = {
            "id": item.get("id"),
            "label": item.get("label"),
            "properties": item.get("properties") or {},
        }
        if key == "edges":
            entry.update(
                {
                    "inV": item.get("inV"),
                    "inVLabel": item.get("inVLabel"),
                    "outV": item.get("outV"),
                    "outVLabel": item.get("outVLabel"),
                }
            )
        items.append(entry)
    items.sort(key=lambda entry: json.dumps(entry, sort_keys=True))
    return items


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--url", required=True)
    parser.add_argument("--graph", required=True)
    parser.add_argument("--user")
    parser.add_argument("--password", default="")
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    auth = f"{args.user}:{args.password}" if args.user else None
    state = {
        "vertices": canonical(args.url, args.graph, "vertices", auth),
        "edges": canonical(args.url, args.graph, "edges", auth),
    }
    with open(args.out, "w", encoding="utf-8") as handle:
        json.dump(state, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(
        f"{args.graph}: {len(state['vertices'])} vertices, "
        f"{len(state['edges'])} edges -> {args.out}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
