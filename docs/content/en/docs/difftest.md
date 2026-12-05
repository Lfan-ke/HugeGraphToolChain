---
title: "Differential Testing"
linkTitle: "Differential Testing"
weight: 7
---

## Verification Layers

The Rust toolchain verifies behavioral equivalence against Apache HugeGraph Java Toolchain 1.7.0 across five independent layers:

| Layer | Location | Oracle |
| :--- | :--- | :--- |
| Wire Contracts | `tests/contracts/{v1.5,v1.7,v1.8}/` (15 fixtures) | `crates/client/tests/contract_replay.rs` + `difft` |
| Upstream Ported Suite | `crates/client/tests/upstream_port.rs` | Live `hugegraph/hugegraph:1.7.0` server |
| Loader Differential Suite | `tests/difftest/{run.sh,dataset.py,snapshot.py}` | Rust `hugegraph` vs Java `hugegraph-loader` |
| Substitution Matrix | `tests/difftest/matrix.sh` + `bridge/` | 6 swap points (`java_java`, `rust_transport`, `rust_client`, `rust_loader`, `rust_cli`, `java_loader`) |
| Archive Interop | `tests/difftest/interop.sh` | Bidirectional backup/restore between Rust and Java tools |

## Wire Contracts & Parity Matrix

Every contract fixture in `tests/contracts/` pins the exact HTTP method, path, headers, and JSON request/response envelope for HugeGraph 1.5 (`Legacy`), 1.7 (`GraphSpace`), and 1.8 (`Modern`). Running `cargo run --manifest-path dev/xtask/Cargo.toml -- parity-matrix` regenerates `docs/compatibility/parity-matrix.md` directly from these fixtures.

## Properties & FFI Verification

- **Properties Conformance**: `crates/common/tests/properties_conformance.rs` and `parser_robustness.rs` compare `parse_properties` output against a `java.util.Properties` oracle corpus and fuzz-test arbitrary UTF-8 inputs.
- **FFI Safety**: All `unsafe` code is isolated in `crates/verify` (`hugegraph-ffi`), exercised under Miri (`cargo +nightly miri test -p hugegraph-ffi --test capi_contract`) and formally verified with Kani (`cargo kani -p hugegraph-ffi --default-unwind 64`).

## Substitution Matrix

Using `hugegraph-ffi` (JNA/JNR-FFI bridge under `tests/difftest/bridge/`), each layer of the Java toolchain can be swapped independently for its Rust counterpart on the same 2,000-row dataset, and the resulting graph snapshots are compared structurally via `tests/difftest/compare.sh`.

```sh
bash tests/difftest/run.sh \
  --rust target/debug/hugegraph \
  --java-loader apache-hugegraph-toolchain-incubating-1.7.0/apache-hugegraph-loader-incubating-1.7.0 \
  --url http://127.0.0.1:8080 \
  --rows 2000
```
