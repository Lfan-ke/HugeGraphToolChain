# Differential & Upstream Test Harness

- `units.sh`: compares `java.util.Properties` against `hugegraph-common` over `crates/common/tests/data/properties`.
- `run.sh`: compares `hugegraph import` against upstream `hugegraph-loader` on identical CSV input.
- `matrix.sh`: progressive substitution matrix (`java_java`, `rust_transport` via JNI, `rust_client` via JNA, `rust_loader` via JNR-FFI, `rust_cli`, `java_loader`) backed by `crates/verify` (`hugegraph-ffi`).
- `interop.sh`: bidirectional Java↔Rust backup/restore verification.
- `upstream.sh` / `tls-server.sh`: runs upstream Apache `hugegraph-client` JUnit suites (`--fork-per-class`, auth group, TLS group).
- `ci-guard.sh`: fails CI if a live/service-gated Rust integration suite skips itself.
