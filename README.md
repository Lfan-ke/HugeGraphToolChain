# Apache HugeGraph Rust Toolchain

Pure-Rust implementation of the Apache HugeGraph client, Gremlin traversal/GraphSON protocol, streaming data loader, backup/restore tools, and single-binary CLI.

## Workspace Layout

- `crates/gremlin` (`gremlin`): Standalone TinkerPop 3.8 traversal DSL, GraphSON v2/v3/untyped codec, and `GremlinTransport`.
- `crates/difft` (`difft`): Standalone differential fixture loader, JSON normalizer, raw wire-byte assertions, and parity matrix renderer.
- `crates/common` (`hugegraph-common`): Runtime-agnostic errors, retry, clock, secrets, atomic FS, compression, relative paths, and `.properties` parser.
- `crates/model` (`hugegraph-model`): Domain DTOs, schema algebra, Groovy schema parser, graph elements, 26+ traversers, auth, spaces, and tasks.
- `crates/macros` (`hugegraph-macros`): Optional `#[derive(GraphVertex)]` and `#[derive(GraphEdge)]` proc-macros.
- `crates/transport` (`hugegraph-transport`): Async `rustls` HTTP transport, `Legacy`/`GraphSpace`/`Modern` route profiles, single-flight JWT refresh, and error envelopes.
- `crates/client` (`hugegraph-client`): Multi-version async SDK, resource handles, streaming pagination, and `GraphModeGuard`.
- `crates/backup` (`hugegraph-backup`): Archive store, `blake3`-verified `manifest.json` writer/reader, legacy Java reader, and dump formatters.
- `crates/loader` (`hugegraph-loader`): Bounded streaming import pipeline, `LineFramer`, binary-bisection poison-row isolation, and atomic checkpoints.
- `crates/tools` (`hugegraph-tools`): Graph, schema, task, query, space, backup/restore/migrate/dump, and doctor orchestrators.
- `crates/hugegraph` (`hugegraph`): Umbrella facade (`client`, `blocking`, `loader`, `backup`, `tools`, `macros`, `cli`) and `hugegraph` binary.
- `dev/xtask`: Governance CLI (`verify-deps`, `parity-matrix`, `doc-check`, `release-check`).
- `dev/release`: ASF release candidate verification script (`verify_rc.sh`).
- `tests/`: Versioned wire contracts (`contracts/`), deterministic dataset generator (`benches/`), and live-server integration docs (`integration/`).
- `config/`: Formatter, clippy, license header, typo, and `cargo-deny` configurations.

## Verification

```sh
cargo fmt --all -- --config-path config/rustfmt.toml --check
CLIPPY_CONF_DIR=config cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run --manifest-path dev/xtask/Cargo.toml -- verify-deps
cargo run --manifest-path dev/xtask/Cargo.toml -- parity-matrix
cargo run --manifest-path dev/xtask/Cargo.toml -- doc-check
cargo run --manifest-path dev/xtask/Cargo.toml -- release-check
```

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
