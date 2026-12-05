---
title: "Java 到 Rust 重构方法"
linkTitle: "重构实践"
weight: 9
---

本页总结将 Apache HugeGraph Java 工具链重构为原生 Rust 工作区过程中沉淀的工程范式，并给出对应可运行的接口设计约束。

## 以契约驱动替代直接翻译

不逐行将 Java 类与继承树搬运为 Rust 结构体，而是先按线框协议与业务语义划分边界：

- 用 `tests/contracts/{v1.5,v1.7,v1.8}/` 固定 HTTP 方法、路径前缀、请求头与返回体契约，共沉淀 `15` 组版本对照夹具。
- 用 `RouteProfile`（`Legacy` / `GraphSpace` / `Modern`）统一处理 `1.5`、`1.7` 与 `1.8+` 路径差异，避免在业务层散落版本分支。
- 用 `ErrorKind` 枚举（`Validation`、`Config`、`Io`、`Codec`、`Transport`、`Auth`、`NotFound`、`Conflict`、`RateLimited`、`Timeout`、`Server`、`Unsupported`、`Cancelled`）替代 Java 非受检异常体系，并映射到确定性 CLI 退出码。

## 隔离不安全边界与形式化验证

除 `crates/verify`（`hugegraph-ffi`）外，全工作区开启 `#![forbid(unsafe_code)]`。所有必需的裸指针与 C-ABI/JNI 边界集中于 `crates/verify/src/capi.rs`，并由 `crates/verify/src/proofs.rs` 中的 `5` 组 `#[cfg(kani)]` 模型检验证明覆盖空指针、非 UTF-8 切片、边界长度与内存释放不变量。

## Groovy 脚本去 JVM 化

- **Schema 脚本**：静态解析 Groovy 链式调用并直接生成 `SchemaSpec` 与增量 diff，不再在客户端侧拉起 GroovyShell。
- **数据清洗脚本**：通过 Rhai 沙盒引擎提供受操作步数与调用深度约束的轻量脚本能力，并优先提供零解析开销的内置 Rust 转换器。

## 持续校验链

本地与 CI 共用同一套校验命令：`cargo fmt --check`、`xtask verify-deps`、`cargo deny`、`cargo clippy --workspace --all-targets --all-features -- -D warnings`、`cargo test --workspace --all-features`、`cargo llvm-cov`（80% 行覆盖率门槛）与 `riscv64gc-unknown-linux-gnu` 交叉编译检查。
