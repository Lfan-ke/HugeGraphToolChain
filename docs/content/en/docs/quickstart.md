---
title: "Quick Start"
linkTitle: "Quick Start"
weight: 1
---

## Requirements

- Rust 1.100 or newer (pinned in `rust-toolchain.toml`).
- A running Apache HugeGraph server (1.5, 1.7, or 1.8+).

## Build & Test

```bash
git clone https://github.com/Lfan-ke/HugeGraphToolChain.git
cd HugeGraphToolChain
cargo build --workspace --all-features
cargo test --workspace --all-features
```

## Install the CLI

```bash
cargo install --path crates/hugegraph --features full
```

This builds a single `hugegraph` binary with all optional connectors (`parquet`, `jdbc-postgres`, `jdbc-mysql`, `kafka`, `object-store`, `script`, `zstd`).

## First Query

```bash
hugegraph --url http://127.0.0.1:8080 --graph hugegraph version
hugegraph --url http://127.0.0.1:8080 --graphspace DEFAULT --graph hugegraph query gremlin 'g.V().limit(5)'
```

Authentication uses basic credentials or a bearer token, with optional custom TLS CA certificate:

```bash
hugegraph --url https://127.0.0.1:8443 --ca-cert ca.pem \
  --username admin --password secret \
  --graph hugegraph query gremlin 'g.V().count()'
```

## From Rust

```rust
use hugegraph::prelude::*;

async fn run() -> Result<()> {
    let client = Client::builder("http://127.0.0.1:8080")
        .graphspace("DEFAULT")
        .graph("hugegraph")
        .build()?;
    let version = client.version().await?;
    println!("server version: {:?}", version.versions);
    Ok(())
}

fn main() {
    let _ = run;
}
```
