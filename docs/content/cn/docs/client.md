---
title: "客户端 SDK"
linkTitle: "客户端 SDK"
weight: 3
---

`hugegraph-client` 提供基于 Tokio 的全异步客户端，核心入口为 `Client::builder` 与 `Client::connect`，覆盖全部常用图操作句柄：

| 句柄 | 覆盖能力 |
| :---: | :---: |
| `schema()` | 属性键、顶点标签、边标签、索引标签的增删查、追加、快照与差异对比 |
| `graph()` | 顶点与边的单条及批量写入、分页流式读取 `vertices_stream` / `edges_stream` |
| `gremlin()` / `cypher()` | 同步执行与异步任务提交，自动将参数绑定写入请求防止注入 |
| `traverser()` | 最短路径、k-out/k-neighbor、定制路径、相似度与排名等 26+ 图遍历接口 |
| `tasks()` / `graphs()` | 异步任务查询、等待（支持 `CancellationToken` 取消）、取消与图生命周期管理 |
| `auth()` / `spaces()` / `variables()` | 用户、用户组、权限目标、访问策略、项目、图空间及全局变量管理 |

## 同步与派生宏

需要阻塞式调用时可通过 `hugegraph::blocking::BlockingClient` 包装内部运行时；模型结构体可通过 `#[derive(GraphVertex)]` 与 `#[derive(GraphEdge)]` 自动生成 DTO 转换。

```rust
use hugegraph::prelude::*;
```
