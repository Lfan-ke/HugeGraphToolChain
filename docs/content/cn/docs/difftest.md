---
title: "差分测试"
linkTitle: "差分测试"
weight: 10
---

`difft` 与 `tests/contracts/`、`tests/difftest/` 共同构成面向 HugeGraph Java 客户端与服务端的双轨验证体系。

## 线框契约回放

`crates/client/tests/contract_replay.rs` 回放 `tests/contracts/{v1.5,v1.7,v1.8}/` 下的 `15` 组契约夹具，覆盖版本握手、GraphSpace 路径前缀、Schema 增删查与遍历器请求体，并将结果汇总生成 `docs/compatibility/parity-matrix.md`。

```sh
cargo run -p xtask -- parity-matrix
```

## 上游集成与 Java 互操作

- `tests/difftest/upstream.sh`：拉起实时 `hugegraph/hugegraph:1.7.0` 容器，验证原生 Rust 客户端与上游 Java 测试套件的行为一致性。
- `crates/verify`：通过 `jni` 与 C-ABI 提供可与 JVM 进程对接的验证边界，所有 `unsafe` 路径均附带 Kani 验证证明。
