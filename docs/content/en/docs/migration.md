---
title: "Migration from Java"
linkTitle: "Migration"
weight: 8
---

## Scope

The Rust toolchain covers Apache HugeGraph Client, Loader, and Tools, targeting HugeGraph 1.5 (`Legacy`), 1.7 (`GraphSpace`), and 1.8 (`Modern`) REST APIs. Hubble, Spark Connector, and cluster deployment scripts (`deploy`, `start-all`, `stop-all`, `clear`) remain outside this toolchain's scope.

## Package Mapping

| Java Package | Rust Crate | Notes |
| :--- | :--- | :--- |
| `org.apache.hugegraph.rest` | `hugegraph-transport` | HTTP transport, `RouteProfile`, single-flight JWT/Basic auth, TLS + `--ca-cert` |
| `org.apache.hugegraph.structure` | `hugegraph-model` | Domain & wire DTOs, Groovy schema AST parser (`schema::groovy`) |
| `org.apache.hugegraph.driver` | `hugegraph-client` | Async handles (`schema`, `graph`, `gremlin`, `cypher`, `traverser`, `tasks`, `auth`, `spaces`, `variables`) |
| `org.apache.hugegraph.loader` | `hugegraph-loader` | `LineFramer`, CSV/JSON/NDJSON/Parquet/Postgres/MySQL/Kafka/ObjectStore/WebHDFS, Rhai |
| `org.apache.hugegraph.tools` | `hugegraph-tools` + `hugegraph-backup` | Operational workflows, gzip/zstd/zip archives, BLAKE3 manifests |
| Gremlin & GraphSON | `gremlin` | TinkerPop 3.8 typestate DSL, GraphSON v2/v3/untyped codecs |
| — | `hugegraph` | Facade crate (`prelude`, `blocking`, `cli` single binary) |
| — | `difft` | Wire assertions, JSON structural diff, parity matrix |
| — | `hugegraph-ffi` | Isolated C-ABI / JNI bridge (`unsafe` confined here, Miri + Kani verified) |

## Groovy Migration Guide

Java schema and loader scripts written in Groovy are migrated without embedding a JVM:

1. **Schema Groovy (`schema.propertyKey(...)`, `schema.vertexLabel(...)`, `schema.edgeLabel(...)`, `schema.indexLabel(...)`)**: Parsed statically by `hugegraph_model::schema::groovy` into `SchemaSpec`, previewed with `hugegraph schema diff <input.groovy>`, and applied directly via `hugegraph schema apply-groovy <input.groovy>`.
2. **Row-level Loader Transforms**: Converted to sandboxed `RhaiTransform` (`--features script`, bounded by `max_operations = 10_000` and `max_call_levels = 16`) or built-in declarative transforms (`TrimTransform`, `NullNormalizeTransform`, `RegexExtractTransform`, `ValueMapTransform`).

```sh
hugegraph schema diff legacy_schema.groovy
hugegraph schema apply-groovy legacy_schema.groovy
```

## CLI & Java Alias Mapping

The `hugegraph` binary supports both modern subcommands and legacy Java tool flags:

| Java Command | Rust Subcommand | Notes |
| :--- | :--- | :--- |
| `graph-list`, `graph-get`, `graph-create`, `graph-clear`, `graph-drop` | `graph list`, `get`, `create`, `clear`, `drop` | Positional confirmation phrase for destructive ops |
| `graph-mode-set`, `graph-mode-get` | `graph mode-get`, `graph mode-set <MODE>` | Reads or sets `NONE` / `RESTORING` / `MERGING` |
| `task-list`, `task-get`, `task-wait`, `task-cancel`, `task-delete` | `task list`, `get`, `wait`, `cancel`, `delete` | Async task polling respects Ctrl-C |
| `gremlin-execute`, `gremlin-schedule` | `gremlin exec`, `gremlin schedule` | Parameterized bindings |
| `backup`, `restore` | `backup`, `restore` | `--compression gzip\|zstd`, `--types`, `--incremental`, `--retention`, `--clean`, `--retry` |
| `hugegraph-loader.sh -f ...` | `hugegraph load -f ...` / `hugegraph import ...` | Checkpoints, poison-row bisection, `--retry-failures` |

## Error Model & Exit Codes

Instead of Java's unchecked exception hierarchy, all crates return `hugegraph_common::Result<T>` with typed `ErrorKind` variants (`Validation`, `Config`, `Io`, `Codec`, `Transport`, `Auth`, `NotFound`, `Conflict`, `RateLimited`, `Timeout`, `Server`, `Unsupported`, `Cancelled`) and deterministic CLI exit codes (`0`, `2`, `3`, `4`, `5`, `6`, `130`).
