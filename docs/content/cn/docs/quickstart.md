---
title: "快速上手"
linkTitle: "快速上手"
weight: 1
---

## 构建单一二进制命令行

```sh
cargo build --release -p hugegraph --features cli --bin hugegraph
```

构建产物为 `target/release/hugegraph`（约 `17 MB`），同时提供命令行入口与门面库 `hugegraph`。也可直接通过 `deploy/Dockerfile` 构建多阶段最小容器镜像。

## 连接服务端与查询

```sh
export HUGEGRAPH_URL="http://127.0.0.1:8080"
hugegraph version
hugegraph doctor
hugegraph graph list
hugegraph gremlin exec "g.V().count()"
```

连接时可通过 `--ca-cert <PATH>` 指定自签名 TLS 根证书，通过 `--graphspace` 与 `--graph` 指定目标图空间与图实例。

## 运行库示例

仓库在 `crates/hugegraph/examples/` 下提供三个可直接编译运行的示例：

- `quickstart_client`：连接服务端、建 Schema、写入顶点与边并执行 Gremlin 查询。
- `loader_pipeline`：配置输入源与断点存储执行批量导入与失败行重试。
- `groovy_to_rhai`：将 Groovy Schema 与脚本转换迁移为原生 Rust 与沙盒化 Rhai 规则。
