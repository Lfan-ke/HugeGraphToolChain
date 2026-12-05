---
title: "从 Java 迁移"
linkTitle: "从 Java 迁移"
weight: 8
---

## 覆盖范围

Rust 工具链覆盖 Apache HugeGraph Client、Loader 与 Tools，面向 HugeGraph `1.5`（`Legacy`）、`1.7`（`GraphSpace`）与 `1.8`（`Modern`）REST API。Hubble、Spark Connector 与集群部署脚本不在本工具链范围内。

## 包与 Crate 对应关系

| Java 包 | Rust Crate | 说明 |
| :---: | :---: | :---: |
| `org.apache.hugegraph.rest` | `hugegraph-transport` | HTTP 传输、`RouteProfile`、单飞 JWT/Basic 认证、TLS 与 `--ca-cert` |
| `org.apache.hugegraph.structure` | `hugegraph-model` | 领域与线框 DTO、Groovy Schema AST 解析器（`schema::groovy`） |
| `org.apache.hugegraph.driver` | `hugegraph-client` | 异步句柄（`schema`、`graph`、`gremlin`、`cypher`、`traverser`、`tasks`、`auth`、`spaces`、`variables`） |
| `org.apache.hugegraph.loader` | `hugegraph-loader` | `LineFramer`、CSV/JSON/NDJSON/Parquet/Postgres/MySQL/Kafka/ObjectStore/WebHDFS、Rhai |
| `org.apache.hugegraph.tools` | `hugegraph-tools` + `hugegraph-backup` | 运维工作流、Gzip/Zstd/Zip 归档、`blake3` 清单 |
| Gremlin & GraphSON | `gremlin` | TinkerPop 3.8 类型状态 DSL、GraphSON v2/v3/untyped 编解码 |
| — | `hugegraph` | 门面 crate（`prelude`、`blocking`、`cli` 单二进制） |
| — | `difft` | Wire 断言、JSON 结构差分、对照矩阵 |
| — | `hugegraph-ffi` | 隔离的 C-ABI / JNI 桥接层（`unsafe` 限定于此，通过 Kani 验证） |

## Groovy 迁移方案

无需嵌入 JVM 即可迁移 Groovy 编写的 Schema 与导入转换脚本：

- **Schema Groovy 脚本**：由 `hugegraph_model::schema::groovy` 静态词法解析为 `SchemaSpec`，可通过 `hugegraph schema diff <input.groovy>` 预览变更，并通过 `hugegraph schema apply-groovy <input.groovy>` 直接应用。
- **行级导入转换**：迁移为沙盒化 `RhaiTransform`（`--features script`，限制 `max_operations = 10_000` 与 `max_call_levels = 16`）或内置声明式转换（`TrimTransform`、`NullNormalizeTransform`、`RegexExtractTransform`、`ValueMapTransform`）。

```sh
hugegraph schema diff legacy_schema.groovy
hugegraph schema apply-groovy legacy_schema.groovy
```

## 命令行与 Java 别名对照

| Java 命令 | Rust 子命令 | 说明 |
| :---: | :---: | :---: |
| `graph-list`、`graph-get`、`graph-create`、`graph-clear`、`graph-drop` | `graph list`、`get`、`create`、`clear`、`drop` | 破坏性操作需传入位置确认短语 |
| `graph-mode-set`、`graph-mode-get` | `graph mode-get`、`graph mode-set <MODE>` | 读取或设置 `NONE` / `RESTORING` / `MERGING` |
| `task-list`、`task-get`、`task-wait`、`task-cancel`、`task-delete` | `task list`、`get`、`wait`、`cancel`、`delete` | 异步任务等待支持 `Ctrl-C` 取消 |
| `gremlin-execute`、`gremlin-schedule` | `gremlin exec`、`gremlin schedule` | 参数化绑定执行 |
| `backup`、`restore` | `backup`、`restore` | 支持 `--compression gzip\|zstd`、`--incremental`、`--retention`、`--clean` |
| `hugegraph-loader.sh -f ...` | `hugegraph load -f ...` / `hugegraph import ...` | 断点续传、毒药行二分隔离、`--retry-failures` |
