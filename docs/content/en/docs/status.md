---
title: "Status"
linkTitle: "Status"
weight: 6
---

## Implemented components

| Area | Crate / Command | State |
| :---: | :---: | :---: |
| Core & Models | `hugegraph-common`, `hugegraph-model`, `hugegraph-macros` | implemented |
| Transport & Auth | `hugegraph-transport` (`Legacy`, `GraphSpace`, `Modern`, single-flight JWT) | implemented |
| Gremlin & GraphSON | `gremlin` (TinkerPop 3.8 typestate DSL, v2/v3/untyped) | implemented |
| Differential Testing | `difft` (wire assertions, JSON diff, parity matrix) | implemented |
| Client SDK | `hugegraph-client` (schema, graph, gremlin, cypher, 26+ traversers, tasks, auth, spaces) | implemented |
| Backup & Dump | `hugegraph-backup` (`manifest.json` + `blake3`, legacy Java reader, JSON/JSONL/KG) | implemented |
| Loader | `hugegraph-loader` (`LineFramer`, V2 `struct.json` + `load.toml`, bisection, checkpoints) | implemented |
| CLI | `hugegraph` (`--features cli`, modern subcommands + Java aliases) | implemented |
| PD / HStore / Vermeer | gRPC-based distributed storage/compute | phase 2 |
