---
title: "架构设计"
linkTitle: "架构设计"
weight: 2
---

## 工作区分层

工作区按依赖严格分层，共包含 12 个运行与验证 crate 及 1 个辅助工具 crate `xtask`：

| 层级 | Crate | 职责 |
| :---: | :---: | :---: |
| 门面与 CLI | `hugegraph` | 统一公开门面、`blocking` 同步封装、`hugegraph` 单二进制 CLI |
| 业务与工作流 | `hugegraph-tools`、`hugegraph-loader` | 运维/备份编排、异步批量导入管线与断点恢复 |
| 领域与持久化 | `hugegraph-client`、`hugegraph-backup` | REST 异步句柄、全量/增量归档、Gzip/Zstd/Zip 与对象存储后端 |
| 协议与查询 | `hugegraph-transport`、`gremlin`、`difft` | HTTP 路由与单飞认证、TinkerPop 3.8 DSL 与 GraphSON、差分测试 |
| 基础与模型 | `hugegraph-common`、`hugegraph-model`、`hugegraph-macros` | 统一错误与重试、原子写、Schema/图 DTO、Groovy AST 解析、`#[derive(GraphVertex)]` |
| 安全边界 | `hugegraph-ffi` | 全仓库唯一允许 `unsafe` 的 C-ABI/JNI 桥接层，附带 Kani 形式化验证 |

## 版本路由适配

`Client::connect` 在握手阶段读取 `/versions` 响应并自动选择 `RouteProfile`：

| 服务端版本 | 路由配置 | 路径前缀 |
| :---: | :---: | :---: |
| HugeGraph `1.5` | `RouteProfile::Legacy` | `/graphs/{graph}` |
| HugeGraph `1.7` | `RouteProfile::GraphSpace` | `/graphspaces/{space}/graphs/{graph}` |
| HugeGraph `1.8+` | `RouteProfile::Modern` | `/graphspaces/{space}/graphs/{graph}` |
