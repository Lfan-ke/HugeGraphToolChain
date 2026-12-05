---
title: "Migration from Java"
linkTitle: "Migration"
weight: 8
---

## Scope

The port covers the Java toolchain's client SDK, its loader and its command
line tool. Hubble, the Spark connector and the four deployment commands are
not part of it; the reference implementation stays in
`apache/hugegraph-toolchain`.

## Packages

| Java | Rust | Notes |
|------|------|-------|
| `org.apache.hugegraph.client` | `hg-client` | one crate for the driver package |
| `org.apache.hugegraph.structure` | `hg-struct` | domain and wire types are the same types |
| `org.apache.hugegraph.rest` (in `hugegraph-common`) | `hg-transport` | HTTP, auth, retries, error envelope |
| `org.apache.hugegraph.loader` | `hg-loader` | file, HDFS, JDBC and Kafka sources |
| `org.apache.hugegraph.tools` | `hg-tools` | subcommands, one binary |
| `hugegraph-client` Gremlin/GraphSON part | `gremlin` | standalone, no `hg-*` dependency |
| — | `difft` | new: record-and-replay comparison |

The Java `structure` package has no separate DTO layer, and the port keeps that
decision: `hg-struct` types are serialized directly, so a field cannot drift
between "model" and "wire".

## Managers

| Java driver | Rust | Status |
|-------------|------|--------|
| `SchemaManager` | `client.schema()` | complete |
| `GraphManager` | `client.graph()` | complete |
| `GremlinManager` | `client.gremlin()` | complete, including async jobs |
| `CypherManager` | `client.cypher()` | complete |
| `VariablesManager` | `client.variables()` | complete |
| `TaskManager` | `client.tasks()` | complete |
| `AuthManager` | `client.auth()` | complete |
| `GraphsManager` | `client.graphs()` | complete, including mode and clone |
| `GraphSpaceManager` | `client.graph_spaces()` | complete |
| `TraverserManager` | `client.traversers()` | `kneighbor`, `kout`, `shortest_path`, plus `run` for any other |
| `MetricsManager` | `client.metrics()` | system, backend, statistics |
| `VersionManager` | `client.versions()` | complete |
| `PDManager`, `HStoreManager`, `VermeerManager` | — | deferred; they need PD gRPC |
| `ComputerManager`, `JobManager` (non-Gremlin), `WhiteIpListManager`, `SchemaTemplateManager`, `ServiceManager` | — | deferred |

## Commands

Every Java business subcommand has an equivalent except the deployment group:

| Java | Rust | Status |
|------|------|--------|
| `graph-create`, `graph-clone`, `graph-list`, `graph-get`, `graph-clear`, `graph-drop`, `graph-mode-set`, `graph-mode-get` | `graph create`, `clone`, `list`, `get`, `clear`, `drop`, `mode-set`, `mode-get` | ported |
| `task-list`, `task-get`, `task-delete`, `task-cancel`, `task-clear` | `task list`, `get`, `delete`, `cancel`, `clear` | ported |
| `gremlin-execute` | `gremlin` | ported |
| `gremlin-schedule` | `gremlin-schedule` | ported |
| `backup`, `restore`, `dump`, `migrate`, `schedule-backup` | same names | ported |
| `auth-backup`, `auth-restore` | same names | ported |
| `deploy`, `start-all`, `stop-all`, `clear` | — | out of scope: they manage an installation |

Two commands are additions rather than ports: `version` and `schema`. The Java
tool has no schema helpers because schema creation normally happens through the
client; a CLI wrapper is convenient when scripting a first load.

## Behavioural differences

- **Gremlin responses are plain JSON.** HugeGraph does not emit typed GraphSON
  (`@type`), so `gremlin::wire` classifies items by `type` and `labels`, the
  same way `ResultSet.parseResultClass` does.
- **Backup archives.** The default layout is `manifest.json` plus
  `vertices.jsonl.gz`; `--layout java` writes the zipped shards the Java tool
  produces, and `restore` reads both layouts, including plain, gzip and zipped
  shards, so each tool restores the other's archive.
- **Loader inputs.** The Java loader's `graph` source reads through PD, which
  is deferred; the Flink CDC and Spark loaders are not ported.
- **Edge endpoints.** Rust `import --edges` takes vertex *ids*, as the batch
  endpoint does. The Java loader also accepts the primary-key fields of the
  endpoint vertices: with `--check-vertex` it looks the vertices up instead of
  deriving ids, which costs one request per distinct key. That lookup is not
  ported, so an edge file that references business keys has to be rewritten to
  ids; deriving the id locally is not an option either, because the encoding
  differs per type (a numeric key `5` becomes `3:15` on a label with id 3).
- **Scheduling.** `schedule-backup` takes an interval in seconds rather than a
  cron expression.

## Error model

Java throws a hierarchy of runtime exceptions. The port has one `Error` enum
with `is_retryable()` and a stable `kind()`, plus dedicated `Unauthorized`,
`NotFound` and `Timeout` variants so callers can branch without string
matching.
