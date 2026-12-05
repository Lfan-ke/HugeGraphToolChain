# hugegraph-toolchain

[![License](https://img.shields.io/badge/license-Apache%202-0E78BA.svg)](https://www.apache.org/licenses/LICENSE-2.0.html)
[![CI](https://github.com/Lfan-ke/HugeGraphToolChain/actions/workflows/ci.yml/badge.svg?branch=rustify)](https://github.com/Lfan-ke/HugeGraphToolChain/actions/workflows/ci.yml)
[![Docs](https://github.com/Lfan-ke/HugeGraphToolChain/actions/workflows/docs.yml/badge.svg?branch=rustify)](https://github.com/Lfan-ke/HugeGraphToolChain/actions/workflows/docs.yml)
[![Rust](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://www.rust-lang.org/)
[![Ask DeepWiki](https://img.shields.io/badge/Ask-DeepWiki-blue)](https://deepwiki.com/apache/hugegraph-toolchain)

## What is HugeGraph Toolchain?

A pure-Rust suite of client SDKs, streaming data tools, and management utilities for [Apache HugeGraph](https://github.com/apache/hugegraph) graph database. Build applications, load data at high concurrency, and operate graphs with a single `17 MB` native binary and zero JVM runtime dependencies.

The toolchain targets HugeGraph `1.8/Modern`, `1.7/GraphSpace`, and `1.5/Legacy` REST APIs through centralized `RouteProfile` negotiation during `/versions` handshake, keeping schema, graph, Gremlin/Cypher, traverser, backup, and loader workflows uniform across server generations.

**Quick Navigation**: [Architecture](#architecture-overview) | [Quick Start](#quick-start) | [Modules](#module-overview) | [Cargo Dependencies](#cargo-dependencies) | [Build & Development](#build--development) | [Docker](#docker) | [Related Projects](#related-projects)

## Related Projects

**HugeGraph Ecosystem**:
1. [hugegraph](https://github.com/apache/hugegraph) - Core graph database (**[pd](https://github.com/apache/hugegraph/tree/master/hugegraph-pd)** / **[store](https://github.com/apache/hugegraph/tree/master/hugegraph-store)** / **[server](https://github.com/apache/hugegraph/tree/master/hugegraph-server)** / **[commons](https://github.com/apache/hugegraph/tree/master/hugegraph-commons)**)
2. [hugegraph-computer](https://github.com/apache/hugegraph-computer) - Distributed graph computing system
3. [hugegraph-ai](https://github.com/apache/hugegraph-ai) - Graph AI/LLM/Knowledge Graph integration
4. [hugegraph-website](https://github.com/apache/hugegraph-doc) - Documentation and website

## Architecture Overview

```mermaid
graph TB
    subgraph server ["HugeGraph Server"]
        SERVER[("Graph Database<br/>1.5 / 1.7 / 1.8+")]
    end

    subgraph distributed ["Distributed Mode (Optional)"]
        PD["hugegraph-pd<br/>(Placement Driver)"]
        STORE["hugegraph-store<br/>(Storage Nodes)"]
    end

    subgraph sdk ["Client SDK & Protocol"]
        CLIENT["hugegraph-client<br/>(Async & Blocking)"]
        GREMLIN["gremlin<br/>(TinkerPop 3.8 DSL & GraphSON)"]
        TRANSPORT["hugegraph-transport<br/>(rustls & RouteProfile)"]
    end

    subgraph tools ["Data & Operations"]
        FACADE["hugegraph<br/>(Umbrella Crate & CLI)"]
        LOADER["hugegraph-loader<br/>(Streaming ETL)"]
        TOOLS["hugegraph-tools<br/>(Ops & Migrate)"]
        BACKUP["hugegraph-backup<br/>(Gzip / Zstd / Zip / ObjectStore)"]
    end

    subgraph verify ["Verification & Enclave"]
        DIFFT["difft<br/>(Wire & Structural Diff)"]
        FFI["hugegraph-ffi<br/>(crates/verify: Kani / Bolero / Loom / Miri)"]
    end

    SERVER <-->|REST / Gremlin| TRANSPORT
    PD -.->|coordinates| STORE
    SERVER -.->|distributed backend| PD

    TRANSPORT --> CLIENT
    GREMLIN --> CLIENT
    CLIENT --> FACADE
    CLIENT --> LOADER
    CLIENT --> TOOLS
    BACKUP --> TOOLS
    FACADE --> TOOLS
    DIFFT --> CLIENT
    CLIENT --> FFI

    LOADER -.->|Sources| SRC["CSV | TSV | JSON | Parquet<br/>Postgres | MySQL | Kafka | S3 | WebHDFS"]

    style distributed stroke-dasharray: 5 5
%% +---------------------------------------------------------------------+
%% | HugeGraph Server (1.5 / 1.7 / 1.8+)  <-->  PD / Store (Optional)    |
%% +----------------------------------+----------------------------------+
%%                                    | REST / Gremlin
%%                                    v
%% +---------------------------------------------------------------------+
%% | hugegraph (Umbrella Crate & 17 MB Single-Binary CLI)                |
%% |   -> hugegraph-tools / hugegraph-backup / hugegraph-loader          |
%% |   -> hugegraph-client -> hugegraph-transport / gremlin / difft      |
%% |   -> hugegraph-common / hugegraph-model / hugegraph-macros          |
%% |   -> hugegraph-ffi (crates/verify: isolated unsafe + formal proofs) |
%% +---------------------------------------------------------------------+
```

<details>
<summary>ASCII diagram (for terminals/editors)</summary>

```
                    ┌─────────────────────────┐
                    │   HugeGraph Server      │
                    │   (1.5 / 1.7 / 1.8+)    │
                    └───────────┬─────────────┘
                                │ REST API / Gremlin
        ┌ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ┼ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ┐
          Distributed (Optional)│
        │   ┌───────────┐       │       ┌───────────┐   │
            │hugegraph- │◄──────┴──────►│hugegraph- │
        │   │    pd     │               │   store   │   │
            └───────────┘               └───────────┘
        └ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ┘
                                │
          ┌─────────────────────┼─────────────────────┐
          │                     │                     │
          ▼                     ▼                     ▼
 ┌────────────────┐    ┌────────────────┐    ┌────────────────┐
 │ hugegraph-     │    │ hugegraph      │    │ hugegraph-ffi  │
 │ client (Rust)  │◄───│ (Facade & CLI) │    │ (Kani/Bolero/  │
 └───────┬────────┘    └────────────────┘    │  Loom/Miri)    │
         │                                   └────────────────┘
 ┌───────┼───────────┬───────────────────┐
 │       │           │                   │
 ▼       ▼           ▼                   ▼
┌────────┐ ┌────────┐ ┌──────────┐ ┌───────────────────┐
│ loader │ │ backup │ │  tools   │ │  gremlin & difft  │
│ (ETL)  │ │ (Snap) │ │  (Ops)   │ │  (DSL & Contracts)│
└────────┘ └────────┘ └──────────┘ └───────────────────┘
```
</details>

## Quick Start

### Prerequisites

| Requirement | Version | Notes |
| :---: | :---: | :---: |
| Rust Toolchain | `1.100+` (Edition `2024`) | Required to build crates and the `hugegraph` binary |
| HugeGraph Server | `1.8`, `1.7.0`, or `1.5` | Auto-detected via `/versions` (`Modern`, `GraphSpace`, `Legacy`) |
| Docker | Optional | For running `hugegraph/hugegraph:1.7.0` or container builds |

### Choose Your Path

| I want to... | Use This | Get Started |
| :---: | :---: | :---: |
| Build a Rust app with HugeGraph | `hugegraph` / `hugegraph-client` | Async or `BlockingClient` ([example](#hugegraph-client)) |
| Load CSV/JSON/Parquet/DB data | `hugegraph-loader` / `hugegraph import` | `load.toml` or V2 `struct.json` ([docs](./docs/content/en/docs/loader.md)) |
| Backup, restore, migrate, or manage graphs | `hugegraph` CLI / `hugegraph-tools` | Single-binary commands ([docs](./docs/content/en/docs/tools.md)) |
| Parse/compile Gremlin & GraphSON | `gremlin` | Standalone TinkerPop 3.8 crate ([source](./crates/gremlin)) |
| Verify wire parity or FFI safety | `difft` / `hugegraph-ffi` | `cargo kani`, `bolero`, `loom`, `miri` ([source](./crates/verify)) |

### CLI & Container Quick Start

```bash
# Build single-binary CLI
cargo build --release -p hugegraph --features cli --bin hugegraph

# Connect and inspect server
./target/release/hugegraph --url http://127.0.0.1:8080 version
./target/release/hugegraph --url http://127.0.0.1:8080 doctor
./target/release/hugegraph --url http://127.0.0.1:8080 gremlin exec "g.V().count()"

# Bulk import CSV with 8 concurrent workers
./target/release/hugegraph --url http://127.0.0.1:8080 import persons.csv \
  --label person --id-field id --batch-size 500 --threads 8
```

## Module Overview

Before committing a new source or test file, run the same license-header and workspace governance checks enforced by CI:

```bash
cargo run --manifest-path dev/xtask/Cargo.toml -- verify-deps
cargo run --manifest-path dev/xtask/Cargo.toml -- release-check
```

Do not use shortened Apache headers: the complete header configured in `config/licenserc.yaml` is required.

### hugegraph-client

**Purpose**: Pure-Rust async (and optional `blocking`) SDK for HugeGraph Server.

**Key Features**:
- Schema management (`PropertyKey`, `VertexLabel`, `EdgeLabel`, `IndexLabel`, `apply`, `snapshot`, Groovy AST diff)
- Graph operations (single & batch vertices/edges, paginated streams `vertices_stream` / `edges_stream`)
- Gremlin & Cypher query execution and async job submission with parameter bindings
- Built-in traversers (26+ endpoints: shortest path, k-neighbor, k-out, customized paths, similarity, ranks)
- GraphSpaces, Auth, Variables, Tasks (`CancellationToken`), Metrics, White-IP, and KVStore handles
- Automatic `RouteProfile` (`Legacy` / `GraphSpace` / `Modern`), single-flight JWT refresh, and `--ca-cert` TLS

**Entry Point**: `hugegraph::Client` (`hugegraph_client::Client`)

**Quick Example**:
```rust
use hugegraph::prelude::*;

async fn run() -> hugegraph::Result<()> {
    let client = Client::builder("http://127.0.0.1:8080").connect().await?;
    let v = client
        .graph()
        .create_vertex(&NewVertex {
            id: None,
            label: "person".to_owned(),
            properties: [("name".to_owned(), serde_json::json!("Alice"))].into(),
        })
        .await?;
    println!("created vertex: {}", v.id);
    Ok(())
}
```

[Documentation](./docs/content/en/docs/client.md) | [Source](./crates/client)

---

### hugegraph-loader

**Purpose**: High-concurrency streaming data loader with bounded backpressure and atomic recovery.

**Key Features**:
- **Sources**: CSV, TSV, JSON, NDJSON, Apache Parquet (`parquet`), PostgreSQL (`jdbc-postgres`), MySQL (`jdbc-mysql`), Kafka (`kafka`), S3/GCS/Azure/Local (`object-store`), WebHDFS (`webhdfs`)
- Native `load.toml` and upstream HugeGraph V2 `struct.json` compatibility
- Vertex-before-edge barrier, `LineFramer`, and binary-bisection poison-row isolation into `failures.jsonl`
- Atomic `FileCheckpointStore` and `--retry-failures` replay
- Built-in field transforms plus bounded sandboxed `RhaiTransform` (`--features script`) for Groovy row-transform migration

**Entry Point**: `hugegraph load` / `hugegraph import` / `hugegraph_loader::LoaderBuilder`

**Quick Example**:
```bash
hugegraph --url http://127.0.0.1:8080 load --file load.toml
```

[Documentation](./docs/content/en/docs/loader.md) | [Source](./crates/loader)

---

### hugegraph-tools & hugegraph-backup

**Purpose**: Single-binary CLI operations, online migration, dump, and integrity-verified backup/restore.

**Key Features**:
- Full and incremental backup/restore (`gzip`, `zstd`, `zip`), `--retention`, `--clean`, and `ObjectStoreArchive`
- Per-shard `blake3` verification in `manifest.json` plus `LegacyJava` archive auto-detection
- `auth-backup` / `auth-restore` (`skip`, `fail`, `overwrite` conflict strategies)
- Online cross-server `migrate`, `dump` (`json`, `jsonl`, `kg`), and static Groovy schema `diff` / `apply-groovy`
- Compatible with legacy Java CLI flags (`graph-list`, `task-wait`, `gremlin-execute`, etc.)

**Entry Point**: `hugegraph` (`crates/hugegraph`)

**Quick Example**:
```bash
# Backup and restore a graph
hugegraph --url http://127.0.0.1:8080 backup --directory ./backup --compression zstd
hugegraph --url http://127.0.0.1:8080 restore --directory ./backup --clean
```

[Documentation](./docs/content/en/docs/tools.md) | [Tools Source](./crates/tools) | [Backup Source](./crates/backup)

---

### gremlin & difft

**Purpose**: Zero-HugeGraph standalone crates for TinkerPop 3.8 protocol and differential contract verification.

**Key Features**:
- `gremlin`: Typestate traversal DSL (`g::V`, `g::E`, `anon`, `P`, `TextP`), injection-safe bindings, GraphSON v2/v3/untyped codecs
- `difft`: Wire-byte request assertions, JSON structural diffing, `tests/contracts/{v1.5,v1.7,v1.8}` replay (`15` fixtures), and parity matrix generation

[Gremlin Source](./crates/gremlin) | [Difft Source](./crates/difft)

---

### hugegraph-ffi (`crates/verify`)

**Purpose**: Isolated C-ABI and JNI enclave for Java differential interop and formal verification.

**Key Features**:
- All 11 runtime crates forbid `unsafe` (`#![forbid(unsafe_code)]`); all required `unsafe` pointer/FFI boundaries are confined to `crates/verify` with mandatory `// SAFETY:` contracts enforced by `xtask verify-deps`
- Formally verified with **Kani** (`crates/verify/src/proofs.rs`), **Bolero** + **Loom** + **Proptest** (`crates/verify/tests/formal_verification.rs`), and **Miri** (`crates/verify/tests/capi_contract.rs`)

[Source](./crates/verify)

<details>
<summary><b>Foundational & Tooling Crates</b> (<code>common</code>, <code>model</code>, <code>macros</code>, <code>transport</code>, <code>xtask</code>)</summary>

- `crates/common` (`hugegraph-common`): `Error`/`ErrorKind`, `RetryPolicy`, `Clock`, `SecretString`, `write_atomic`, `blake3_hex`, `CompressionCodec`, `RelPath`, JVM-conformant `.properties` parser.
- `crates/model` (`hugegraph-model`): Graph/schema/task/auth/traverser DTOs and static Groovy schema AST parser (`schema::groovy`).
- `crates/macros` (`hugegraph-macros`): Optional `#[derive(GraphVertex)]` and `#[derive(GraphEdge)]` proc-macros.
- `crates/transport` (`hugegraph-transport`): `rustls` async HTTP client, `RouteProfile`, single-flight JWT login/refresh, and wire error envelopes.
- `dev/xtask`: Workspace governance CLI (`verify-deps`, `parity-matrix`, `doc-check`, `release-check`).

</details>

## Cargo Dependencies

```toml
[dependencies]
hugegraph = { version = "1.8", features = ["client"] }
# Or enable CLI / loader / backup / tools / macros:
# hugegraph = { version = "1.8", features = ["full"] }
```

## Build & Development

### Running Tests

| Suite | Scope | Command |
| :---: | :---: | :---: |
| Workspace Unit & Integration | All 12 crates (`--all-features`) | `cargo test --workspace --all-features` |
| Wire Contracts & Parity | `v1.5` / `v1.7` / `v1.8` contracts | `cargo test -p hugegraph-client --test contract_replay` |
| Formal Verification (Kani) | `unsafe` proofs & `bolero::check!` | `cargo kani -p hugegraph-ffi --default-unwind 64 && cargo kani -p hugegraph-ffi --test formal_verification --default-unwind 64` |
| Concurrency & Property FFI | `bolero`, `loom`, `proptest` | `cargo test -p hugegraph-ffi --test formal_verification` |
| Undefined Behavior (Miri) | C-ABI pointer safety | `cargo +nightly miri test -p hugegraph-ffi --test capi_contract` |
| Line Coverage (`>= 80%`) | Runtime workspace crates | `cargo llvm-cov --workspace --all-features --exclude hugegraph-ffi --exclude xtask --summary-only --fail-under-lines 80` |
| Cross-Compile & QEMU | `riscv64gc-unknown-linux-gnu` | `cargo check --workspace --all-features --target riscv64gc-unknown-linux-gnu` |
| Java vs Rust Benchmark | `20k` V + `50k` E vs Loader `1.7.0` | `bash tests/benches/run_bench.sh --hugegraph target/release/hugegraph --url http://127.0.0.1:8080` |

### Code Style & Governance

Workspace formatting, lints, dependency DAG, doc snippets, and license policy are enforced by:

```bash
cargo fmt --all -- --config-path config/rustfmt.toml --check
CLIPPY_CONF_DIR=config cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo run --manifest-path dev/xtask/Cargo.toml -- verify-deps
cargo run --manifest-path dev/xtask/Cargo.toml -- doc-check
cargo deny --config config/deny.toml check
```

## Docker

Build and run the multi-stage minimal `hugegraph` container image from the repository root:

| Image / File | Purpose | Notes |
| :---: | :---: | :---: |
| [`deploy/Dockerfile`](./deploy/Dockerfile) | Single-binary `hugegraph` runtime | Multi-stage `rust` builder + minimal runtime |

```bash
docker build -f deploy/Dockerfile -t hugegraph/hugegraph-toolchain-rs:latest .

docker run --rm \
  -v /path/to/config:/config \
  -v /path/to/data:/data \
  hugegraph/hugegraph-toolchain-rs:latest \
  --url http://host.docker.internal:8080 load --file /config/load.toml
```

## Documentation

- [Quick Start Guide](./docs/content/en/docs/quickstart.md) ([中文](./docs/content/cn/docs/quickstart.md))
- [Client SDK Guide](./docs/content/en/docs/client.md) ([中文](./docs/content/cn/docs/client.md))
- [Loader Guide](./docs/content/en/docs/loader.md) ([中文](./docs/content/cn/docs/loader.md))
- [Tools & Backup Guide](./docs/content/en/docs/tools.md) ([中文](./docs/content/cn/docs/tools.md))
- [Java to Rust Migration & Practice Guide](./docs/content/en/docs/java-to-rust-guide.md) ([中文](./docs/content/cn/docs/java-to-rust-guide.md))
- [Performance & Benchmarks](./docs/content/en/docs/performance.md) ([中文](./docs/content/cn/docs/performance.md))

## Contributing

Contributions are welcome! Please see [How to Contribute](https://hugegraph.apache.org/docs/contribution-guidelines/contribute/) for Apache HugeGraph guidelines.

[![contributors graph](https://contrib.rocks/image?repo=apache/hugegraph-toolchain)](https://github.com/apache/hugegraph-toolchain/graphs/contributors)

## Community & Contact

- [GitHub Issues](https://github.com/apache/hugegraph-toolchain/issues) - Report bugs and request features
- Email: [dev@hugegraph.apache.org](mailto:dev@hugegraph.apache.org) ([subscriber](https://hugegraph.apache.org/docs/contribution-guidelines/subscribe/) only)
- Slack: [ASF Channel](https://the-asf.slack.com/archives/C059UU2FJ23)
- WeChat: Apache HugeGraph (scan QR code below)

<img src="https://raw.githubusercontent.com/apache/hugegraph-doc/master/assets/images/wechat.png" alt="WeChat QR code" width="350"/>

## License

`hugegraph-toolchain` is licensed under the [Apache 2.0 License](LICENSE). See [NOTICE](NOTICE) for attribution details.
