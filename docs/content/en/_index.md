---
title: Apache HugeGraph Rust Toolchain
description: A native client, bulk loader and CLI for Apache HugeGraph, written in Rust.
---

## The toolchain, without the JVM

This repository is the Rust rewrite of the HugeGraph toolchain: a typed client
SDK, a bounded bulk loader and a single-binary CLI. It targets the same REST
API as the Java implementation and is validated against it.

> **Status:** under active development. The [status page](docs/status) lists
> exactly which commands and endpoints are implemented today.

| Goal | Approach |
|------|----------|
| No JVM at runtime | Static binaries and small container images |
| Predictable import memory | One batch in flight, explicit batch size |
| Callable from other tools | One binary plus a typed library |

## Start here

| I want to... | Read |
|--------------|------|
| Build and run a first query | [Quick start](docs/quickstart) |
| Use the SDK from Rust | [Client SDK](docs/client) |
| Import CSV data | [Loader](docs/loader) |
| Back up or restore a graph | [CLI](docs/tools) |
| Understand the module layout | [Architecture](docs/architecture) |
