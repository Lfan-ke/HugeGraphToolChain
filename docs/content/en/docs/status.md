---
title: "Status"
linkTitle: "Status"
weight: 6
---

## Implemented Components

| Area | Crate / Artifact | State |
| :---: | :---: | :---: |
| Core & Models | `hugegraph-common`, `hugegraph-model`, `hugegraph-macros` | Implemented |
| Transport & Auth | `hugegraph-transport` (`Legacy`, `GraphSpace`, `Modern`, single-flight JWT, `--ca-cert`) | Implemented |
| Gremlin & GraphSON | `gremlin` (TinkerPop 3.8 typestate DSL, v2/v3/untyped) | Implemented |
| Differential Testing | `difft` (wire assertions, JSON structural diff, parity matrix) | Implemented |
| Client SDK | `hugegraph-client` (schema, graph, gremlin, cypher, 26+ traversers, tasks, auth, spaces, variables) | Implemented |
| Backup & Dump | `hugegraph-backup` (`manifest.json` + `blake3`, gzip/zstd/zip, `ObjectStoreArchive`, legacy Java reader, JSON/JSONL/KG) | Implemented |
| Loader | `hugegraph-loader` (`LineFramer`, V2 `struct.json` + `load.toml`, bisection, checkpoints, `retry_failures`, Parquet/Postgres/MySQL/Kafka/ObjectStore/WebHDFS/Rhai) | Implemented |
| Tools & CLI | `hugegraph-tools`, `hugegraph` (`17 MB` single binary, modern subcommands + Java aliases, `deploy/Dockerfile`) | Implemented |
| Formal Verification | `hugegraph-ffi` (`crates/verify`, isolated `unsafe` C-ABI/JNI boundary, `10` Kani proofs + `bolero` + `loom` + `miri`) | Implemented |
| PD / HStore / Vermeer | gRPC-based distributed storage/compute | Phase 2 |

## Verification Metrics

| Gate | Verified Result |
| :---: | :---: |
| Runtime line coverage (`cargo llvm-cov --workspace --all-features --exclude hugegraph-ffi --exclude xtask`) | `81.05%` (`6227 / 7683` lines; CI gate `--fail-under-lines 80`) |
| Wire protocol contracts (`tests/contracts/{v1.5,v1.7,v1.8}`) | `15` differential fixtures verified |
| Formal proof harnesses (`crates/verify/`) | `10` `#[cfg(kani)]` harnesses (`6` in `proofs.rs` + `4` `bolero::check!` in `formal_verification.rs`) + `loom` + `miri` |
| Runnable examples (`crates/hugegraph/examples/`) | `quickstart_client`, `loader_pipeline`, `groovy_to_rhai` |
| Cross-compilation & dependency policy | `riscv64gc-unknown-linux-gnu` + `cargo-deny` (`config/deny.toml`) |
