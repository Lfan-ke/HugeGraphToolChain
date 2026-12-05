---
title: "运维与备份工具"
linkTitle: "运维与备份工具"
weight: 5
---

`hugegraph-tools` 与 `hugegraph-backup` 将图管理、Schema 应用、备份恢复、迁移、导出与权限备份整合至同一套 Rust API 与 `hugegraph` 命令行工具。

## 主要命令

| 命令组 | 功能说明 |
| :---: | :---: |
| `backup` / `restore` | 全量或增量备份、恢复 Schema/顶点/边，支持 `--compression gzip\|zstd`、`--retention` 保留策略与 `--clean` 清空重建 |
| `auth-backup` / `auth-restore` | 导出与恢复用户、用户组、目标与权限策略，支持 `skip` / `fail` / `overwrite` 冲突策略 |
| `migrate` | 跨服务端、跨版本或跨图空间在线迁移 Schema 与图数据 |
| `dump` | 导出为 `json`、`jsonl` 或 `kg` 知识图谱格式 |
| `schema` | 查看、导出 Schema，以及对 Groovy Schema 文件执行 `schema diff` 与 `schema apply-groovy` |
| `graph` / `space` / `task` / `doctor` | 图创建/克隆/清空/删除、读写模式切换、图空间管理、任务等待与服务端连通诊断 |

## 归档格式与完整性校验

原生归档 `ArchiveFormatMode::NativeV1` 为每个分片记录 `blake3` 摘要并写入 `manifest.json`，读取时自动校验防篡改；同时兼容读取 Java 工具链生成的 `ArchiveFormatMode::LegacyJava` Gzip 备份目录，并支持通过 `ObjectStoreArchive` 读写远端对象存储。
