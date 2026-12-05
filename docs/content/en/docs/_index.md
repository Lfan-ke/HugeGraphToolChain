---
title: "Documentation"
linkTitle: "Documentation"
weight: 20
icon: fa-solid fa-book
---

## HugeGraph Rust Toolchain

This documentation covers the pure-Rust Apache HugeGraph Toolchain (`edition = "2024"`, `rust-version = "1.100"`): the Client SDK (`hugegraph-client`), the streaming bulk Loader (`hugegraph-loader`), and the operational CLI (`hugegraph`).

| Page | Scope |
| :--- | :--- |
| [Quick start](quickstart) | Install, build, connect, and run a Gremlin query |
| [Client SDK](client) | Schema, graph elements, Gremlin/Cypher, traversers, tasks, auth, spaces |
| [Loader](loader) | Bounded-memory `LineFramer`, file/Parquet/JDBC/Kafka/ObjectStore/WebHDFS, checkpoints |
| [Tools & CLI](tools) | Single-binary `hugegraph` CLI, backup/restore, doctor, and Java aliases |
| [Architecture](architecture) | 12-crate DAG, `unsafe` isolation, and design decisions |
| [Status](status) | Implemented capabilities, coverage, and verification gates |
| [Performance](performance) | Reproducible Java vs Rust benchmark methodology and numbers |
| [Migration from Java](migration) | Package, manager, command, and Groovy-to-Rhai migration guide |
| [Java-to-Rust Guide](java-to-rust-guide) | Reusable refactoring methodology, contract-first & Kani workflow, examples |
| [Differential Testing](difftest) | Wire contracts, loader differential testing, and substitution matrix |
| [Release](release) | Publishable crates, ASF license hygiene, and release verification |
