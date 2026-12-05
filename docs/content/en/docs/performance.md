---
title: "Performance"
linkTitle: "Performance"
weight: 7
---

## Reproducible Benchmark Harness

The repository ships a reproducible benchmark harness under `tests/benches/` (`gen_dataset.py`, `loader.json.in`, and `run_bench.sh`). It measures cold CLI startup, deterministic bulk vertex and edge loading against a live HugeGraph `1.7.0` server, peak RSS memory via `/usr/bin/time`, and end-to-end Gremlin query latency.

When `--java-loader <DIR>` is supplied, the same script executes the identical dataset (`20,000` vertices + `50,000` edges, seed `20261205`, `--batch-size 500`, `--threads 8`) against Apache HugeGraph Loader `1.7.0` on the same server instance.

```sh
cargo build --release -p hugegraph --features cli --bin hugegraph
bash tests/benches/run_bench.sh \
  --hugegraph target/release/hugegraph \
  --url http://127.0.0.1:18080 \
  --vertices 20000 \
  --edges 50000 \
  --threads 8
```

## Measured Rust Baseline (HugeGraph 1.7.0)

| Field | Value |
| :---: | :---: |
| CPU | `AMD Ryzen 5 5600H` (12 vCPU) |
| Memory | `11 GiB` (WSL2) |
| OS | `Linux 6.6.87.2-microsoft-standard-WSL2 x86_64` (`Ubuntu 26.04`) |
| Rust | `rustc 1.100.1`, `--release` |
| Server | `hugegraph/hugegraph:1.7.0` (Docker container) |
| Release Binary | `hugegraph`, `17 MB` |

| Workload | Measured Result | Peak RSS |
| :---: | :---: | :---: |
| Cold CLI startup (`hugegraph --version`, 5 runs) | `avg = 7.71 ms` (`min = 6.84 ms`, `max = 8.84 ms`) | — |
| Bulk load `20,000` vertices (`--batch-size 500 --threads 8`) | `1.17 s` (`17,094 vertices/s`, `0` failures) | `29,128 KB` (`28.4 MB`) |
| Bulk load `50,000` edges (`--batch-size 500 --threads 8`) | `3.16 s` (`15,823 edges/s`, `0` failures) | `55,420 KB` (`54.1 MB`) |
| End-to-end Gremlin query (`g.V().count()`, 50 CLI invocations) | `p50 = 25.12 ms`, `p95 = 35.50 ms`, `p99 = 515.82 ms`, `mean = 35.66 ms` | — |

## Continuous Side-by-Side CI Comparison

The `benchmark (java vs rust)` job in `.github/workflows/ci.yml` runs on `ubuntu-26.04` with a `hugegraph/hugegraph:1.7.0` service container, OpenJDK 11, Apache HugeGraph Toolchain `1.7.0`, and the release `hugegraph` binary, publishing the full Java vs Rust comparison table to `$GITHUB_STEP_SUMMARY` on every CI run.
