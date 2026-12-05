---
title: "发布说明"
linkTitle: "发布说明"
weight: 11
---

## 发布准备检查

发布前通过 `xtask` 自动化门禁统一校验格式、依赖分层、对照矩阵、文档片段与构建产物：

```sh
cargo run -p xtask -- verify-deps
cargo run -p xtask -- parity-matrix
cargo run -p xtask -- doc-check
cargo run -p xtask -- release-check
```

## 单二进制与容器交付

- 发布二进制 `hugegraph` 通过 `cargo build --release -p hugegraph --features cli --bin hugegraph` 生成，无 JVM 与外部动态库运行时依赖。
- `deploy/Dockerfile` 提供基于最小镜像的多阶段构建，直接产出可运行 `hugegraph` 容器镜像。
- `cargo package --no-verify -p gremlin` 与 `cargo package --no-verify -p difft` 在每次 CI 中校验独立库可打包性。
