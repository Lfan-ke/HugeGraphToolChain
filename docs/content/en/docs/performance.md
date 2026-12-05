---
title: "Performance"
linkTitle: "Performance"
weight: 7
---

## What is measured

Two kinds of numbers matter for this rewrite:

| Kind | Status | Tool |
|------|--------|------|
| Codec and archive throughput | measured on any machine | `cargo test --release -- --ignored` |
| Loader throughput against a live server | measured, Rust and Java on the same host | `hugegraph import` vs `hugegraph-loader` |

The first set is reproducible without a graph server, so it is part of the
repository. The second set was run with both toolchains against one server; the
numbers below record how.

## Running the benchmarks

```bash
cargo test --release -p gremlin   --test bench_parse   -- --ignored --nocapture
cargo test --release -p hg-backup --test bench_archive -- --ignored --nocapture
```

Each test prints its measurement and fails only if throughput drops below a
sanity floor, so a regression is visible without a separate harness.

## What the numbers mean

- **GraphSON decode** — how fast a `{"result": {"data": [...]}}` envelope is
  parsed into typed items, which bounds how quickly a client can consume a
  large result set.
- **Archive round trip** — how fast vertices are written to a gzip archive and
  read back, which bounds backup and restore time.

## Recording a result

A result is only meaningful with its environment, so record:

| Field | Example |
|-------|---------|
| Commit | `d1a5131` |
| CPU / cores | `Ryzen 7 7840HS / 16` |
| Memory | `32 GiB` |
| OS | `Ubuntu 26.04 (WSL2)` |
| Rust | `1.100.1` |
| GraphSON decode | `xxx MiB/s` |
| Archive write / read | `xxx / xxx vertices/s` |

## Measured baseline

| Field | Value |
|-------|-------|
| Commit | `6597e99` |
| CPU / cores | `Ryzen 5 5600H / 6 cores, 12 threads` |
| Memory | `16 GiB` |
| OS | `Windows 11`, `x86_64-pc-windows-gnu` |
| Rust | `1.100.1`, release profile |
| GraphSON decode | `37.4 MiB/s`, `426k items/s` (10k vertices per response, 20 rounds) |
| Archive write | `69.7k vertices/s` (gzip, 20k records) |
| Archive read | `1.02M vertices/s` (gzip, 20k records) |

The decode figure is dominated by `serde_json` parsing one 1.3 MiB document
per round; it scales with record size rather than JSON depth. Archive write is
bounded by deflate, read is bounded by the JSON lines parser, which is why the
two differ by an order of magnitude.

## Loader against a live server

Both loaders wrote the same two files into the same HugeGraph 1.7.0 instance
(RocksDB, authentication on), one after the other, with an empty graph and the
same schema. The dataset is 100,000 vertices with three properties and 100,000
edges with one property; `batch_size` is 500 for both tools.

| Field | Value |
|-------|-------|
| CPU / cores | `Ryzen 5 5600H`, 6 cores, 12 threads |
| Memory | `16 GiB`, WSL2 limit |
| OS | `Ubuntu 26.04` on WSL2, server and tools on the same host |
| Server | HugeGraph 1.7.0, RocksDB, `StandardAuthenticator` |
| Rust | `1.100.1`, release profile, `--threads 8` |
| Java | OpenJDK 11, `hugegraph-loader` 1.7.0, `--batch-insert-threads 8` |

| Loader | Vertices/s | Edges/s | Wall clock | Peak RSS |
|--------|-----------:|--------:|-----------:|---------:|
| Rust, 8 batches in flight | 172,000 | 91,000 | 1.7 s (two runs) | 22 MiB |
| Java, 8 insert threads | 140,000 | 148,000 | 3.1 s (one run) | 305 MiB |
| Rust, 1 batch at a time | 64,000 | 31,000 | 4.8 s (two runs) | 9 MiB |

Two conclusions:

- **Concurrency is the whole difference.** A single request costs about 16 ms
  on this server, against roughly 40 ms per Java insert thread, so the Rust
  loader overtakes the Java one on vertices as soon as it writes batches in
  parallel. Vertices clear 172k/s where Java reaches 140k/s.
- **Edges remain slower.** The batch endpoint takes `outVLabel`/`inVLabel` on
  every edge, which the Rust loader sends and the Java one resolves from a
  cache, and that cost does not parallelise as well: 91k/s against 148k/s.

The memory difference is the JVM itself: 22 MiB against 305 MiB for the same
work, and no start-up cost to speak of.

`--compress` was measured on the edge run and changes nothing at this batch
size: 1.08 s against 1.11 s over two rounds each, within noise. A 500-edge
batch is around 50 KiB, small enough that deflate costs as much as it saves, so
the flag stays off by default.

### Reproducing it

`tools/bench-loader/run.sh` generates the dataset, resets the graph, and runs
both loaders with the same batch size and concurrency:

```bash
./tools/bench-loader/run.sh \
  --hugegraph target/release/hugegraph \
  --java-loader /path/to/apache-hugegraph-loader-incubating-1.7.0 \
  --url http://127.0.0.1:8081 --rows 100000 --threads 8
```

The commands it issues are:

```bash
# server with authentication on, graph `bench` with the schema below
hugegraph --url http://127.0.0.1:8081 --username admin --password pa   --graph bench import vertices.csv --label person --id-field pid --threads 8
hugegraph --url http://127.0.0.1:8081 --username admin --password pa   --graph bench import edges.csv --edges --label knows   --source-field frm --target-field to --threads 8
```

The Java side uses the same files through a JSON mapping and
`--batch-insert-threads 8`; the vertex label is `CUSTOMIZE_STRING` and the
edges reference the ids in the file, so both tools send identical payloads.
