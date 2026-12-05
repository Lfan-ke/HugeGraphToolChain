---
title: "数据导入工具"
linkTitle: "数据导入工具"
weight: 4
---

`hugegraph-loader` 以纯异步流式管线替代基于 JVM 线程池的 `hugegraph-loader`，支持原版 V2 `struct.json` 与原生 `load.toml` 配置，也可直接通过 `hugegraph import` 免配置快速导入 CSV/TSV/JSON 文件。

## 输入源与格式

| 特性开关 | 支持输入源与转换 |
| :---: | :---: |
| 默认开启 | 本地文件 `CSV` / `TSV` / `JSON` / `NDJSON`、`LineFramer`、断点与失败行记录 |
| `parquet` | Apache Parquet 列式文件流式读取 |
| `jdbc-postgres` / `jdbc-mysql` | PostgreSQL 与 MySQL 数据库表查询导入 |
| `kafka` | Kafka 主题分区消费导入 |
| `object-store` | S3 / GCS / Azure Blob / 本地对象存储 |
| `webhdfs` | WebHDFS 分块 HTTP 读取 |
| `script` | 基于沙盒化 Rhai 脚本的行级字段清洗与转换（指令上限 `10_000`） |

## 容错与断点续传

- **先点后边屏障**：管线确保所有顶点批处理完成后再启动边批处理，避免悬空边校验失败。
- **毒药行二分隔离**：当批量请求触发服务端 4xx/5xx 拒绝时，自动二分定位单条问题数据并写入 `failures.jsonl`，其余合法行正常提交。
- **断点与重放**：`FileCheckpointStore` 通过原子写持久化已完成单元与偏移量；修复失败数据后可通过 `LoaderBuilder::retry_failures` 或 `--retry-failures` 重放失败记录。
