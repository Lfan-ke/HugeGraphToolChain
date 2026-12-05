---
title: "性能基准"
linkTitle: "性能基准"
weight: 7
---

## 可复现基准测试套件

仓库在 `tests/benches/` 下提供可复现基准脚本（`gen_dataset.py`、`loader.json.in` 与 `run_bench.sh`），用于测量冷启动耗时、面向实时 HugeGraph `1.7.0` 服务的批量写入吞吐、`/usr/bin/time` 峰值内存 RSS 以及端到端 Gremlin 查询延迟。

传入 `--java-loader <DIR>` 时，脚本会在同一服务端实例上使用完全一致的数据集（`20,000` 顶点 + `50,000` 边，种子 `20261205`，`--batch-size 500`，`--threads 8`）运行 Apache HugeGraph Loader `1.7.0` 做同场对照。

```sh
cargo build --release -p hugegraph --features cli --bin hugegraph
bash tests/benches/run_bench.sh \
  --hugegraph target/release/hugegraph \
  --url http://127.0.0.1:18080 \
  --vertices 20000 \
  --edges 50000 \
  --threads 8
```

## 本机实测基线

| 项 | 值 |
| :---: | :---: |
| CPU | `AMD Ryzen 5 5600H`（12 vCPU） |
| 内存 | `11 GiB`（WSL2） |
| 操作系统 | `Linux 6.6.87.2-microsoft-standard-WSL2 x86_64`（`Ubuntu 26.04`） |
| 编译器 | `rustc 1.100.1`，`--release` |
| 服务端 | `hugegraph/hugegraph:1.7.0` 容器 |
| 发布二进制大小 | `hugegraph`，`17 MB` |

| 测试项 | 实测结果 | 峰值 RSS |
| :---: | :---: | :---: |
| CLI 冷启动（`hugegraph --version`，5 次） | 均值 `7.71 ms`（最小 `6.84 ms`，最大 `8.84 ms`） | — |
| 批量写入 `20,000` 顶点（`--batch-size 500 --threads 8`） | `1.17 s`（`17,094 顶点/秒`，`0` 失败） | `29,128 KB`（`28.4 MB`） |
| 批量写入 `50,000` 边（`--batch-size 500 --threads 8`） | `3.16 s`（`15,823 边/秒`，`0` 失败） | `55,420 KB`（`54.1 MB`） |
| 端到端 Gremlin 查询（`g.V().count()`，50 次 CLI 调用） | `p50 = 25.12 ms`，`p95 = 35.50 ms`，`p99 = 515.82 ms`，均值 `35.66 ms` | — |

## 持续集成同场对比

`.github/workflows/ci.yml` 中的 `benchmark (java vs rust)` 任务在 `ubuntu-26.04` 上拉起 `hugegraph/hugegraph:1.7.0` 服务容器，同场运行 OpenJDK 11 + Apache HugeGraph Toolchain `1.7.0` 与发布版 `hugegraph`，并将完整对比摘要写入 `$GITHUB_STEP_SUMMARY`。
