---
title: "Java-to-Rust Refactoring Guide"
linkTitle: "Java-to-Rust Guide"
weight: 10
---

## Overview

Rewriting Apache HugeGraph Toolchain (Client, Loader, Tools) from Java to Rust (`edition = "2024"`, `rust-version = "1.100"`) follows a contract-first, incremental verification paradigm rather than a line-by-line port.

## Methodology

```
Wire Contracts + Java Oracle -> Pure-Rust Workspace -> Differential Matrix -> Formal & Coverage Gates
```

1. **Freeze Wire & Behavioral Contracts First**: Record JSON request/response fixtures across HugeGraph 1.5 (`Legacy`), 1.7 (`GraphSpace`), and 1.8 (`Modern`) in `tests/contracts/`. Replay them against `wiremock` before writing higher-level logic.
2. **Isolate `unsafe` at the FFI Boundary**: Enforce `#![forbid(unsafe_code)]` across all 11 core crates. Confine raw pointer and JNI/C-ABI code to `hugegraph-ffi` (`crates/verify`), backed by Miri (`cargo +nightly miri test`) and Kani formal proofs (`#[kani::proof]`).
3. **Replace JVM Runtime Reflection with Typed Abstractions**:
   - **Gremlin**: Typestate traversal builder (`g::V`, `has_label`, `limit`) compiled to `Bytecode` with parameterized bindings instead of string concatenation.
   - **Groovy Scripts**: Static AST extraction (`schema::groovy`) for schema/mapping declarations, paired with sandboxed `RhaiTransform` (`rhai` engine with operation/call-depth limits) for row-level transforms.
4. **Bounded-Memory Async Pipelines**: Replace JVM thread pools and buffered readers with `LineFramer` (explicit `max_record_bytes`), chunked batching, poison-row bisection, and BLAKE3-fingerprinted checkpoints.
5. **Single-Binary, LLM- & Container-Friendly CLI**: Ship one static/distroless-ready `hugegraph` binary (`deploy/Dockerfile`) with deterministic JSON/NDJSON output (`--output json|ndjson`), structured exit codes (`0`, `2`, `3`, `4`, `5`, `6`, `130`), and `llms.txt` discovery.

## Runnable Examples

Verify the workspace examples directly:

```sh
cargo check --workspace --examples --all-features
cargo run -p hugegraph --example quickstart_client
cargo run -p hugegraph --features full --example groovy_to_rhai
```

### Client & Typestate Traversal

```rust
use hugegraph::prelude::*;

let client = Client::builder("http://127.0.0.1:8080")
    .graphspace("DEFAULT")
    .graph("hugegraph")
    .build()?;
let traversal = g::V(std::iter::empty::<hugegraph::gremlin::Value>())
    .has_label(&["person"])
    .limit(10);
assert_eq!(client.resolver().graph, "hugegraph");
let _bytecode = traversal.to_bytecode();
```

### Sandboxed Rhai Row Transform

```rust
use std::collections::BTreeMap;
use hugegraph::loader::source::RecordRow;
use hugegraph::loader::{FieldTransform, RhaiTransform};

let tx = RhaiTransform::compile("row.name.trim(); row")?;
let mut row = RecordRow {
    unit_id: "inline".to_owned(),
    line_number: 1,
    byte_offset: 0,
    fields: BTreeMap::from([("name".to_owned(), "  marko  ".to_owned())]),
    raw: String::new(),
};
tx.apply(&mut row)?;
assert_eq!(row.fields["name"], "marko");
```
