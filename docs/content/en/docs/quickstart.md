---
title: "Quick Start"
linkTitle: "Quick Start"
weight: 1
---

## Requirements

- Rust 1.100 or newer. The repository pins the toolchain in
  `rust-toolchain.toml`, so `rustup` selects it automatically.
- A running HugeGraph server, version 1.8 or newer.

## Build

```bash
git clone https://github.com/Lfan-ke/HugeGraphToolChain.git
cd HugeGraphToolChain
cargo build --workspace
cargo test --workspace --all-features
```

## Install the CLI

```bash
cargo install --path hugegraph --features cli
```

The result is one binary named `hugegraph`.

## First query

```bash
hugegraph --url http://localhost:8080 --graph hugegraph version
hugegraph --url http://localhost:8080 --graph hugegraph gremlin 'g.V().limit(5)'
```

`--url` accepts both `http://localhost:8080` and
`http://localhost:8080/apis`; the `/apis` prefix is added once.

Authentication uses either basic credentials or a bearer token:

```bash
hugegraph --url http://localhost:8080 --username admin --password secret \
  --graph hugegraph gremlin 'g.V().count()'
```

## From Rust

```rust
use hugegraph::client::HugeClient;

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = HugeClient::builder("http://localhost:8080", "hugegraph").build()?;
let result = client.gremlin().query("g.V().limit(5)").await?;
for item in result.iter() {
    println!("{}", serde_json::to_string(item)?);
}
# Ok(())
# }
```
