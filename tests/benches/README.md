# HugeGraph Rust Toolchain Benchmarks

Deterministic dataset generator and reproducible benchmark harness comparing CLI cold-start, client query latency, and loader throughput.

## Generate Deterministic Dataset

```sh
python3 tests/benches/gen_dataset.py --vertices 100000 --edges 500000 --seed 20261205 --out target/bench-data
```
