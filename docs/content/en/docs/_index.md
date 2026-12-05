---
title: "Documentation"
linkTitle: "Documentation"
weight: 20
icon: fa-solid fa-book
---

## HugeGraph Rust toolchain

The documentation covers the three deliverables of the rewrite: the client SDK
(`hg-client`), the bulk loader (`hg-loader`) and the CLI (`hugegraph`).

| Page | Scope |
|------|-------|
| [Quick start](quickstart) | Install, connect, run a Gremlin query |
| [Client SDK](client) | Schema, graph elements, queries, authentication |
| [Loader](loader) | CSV sources, mappings, batching and failure handling |
| [CLI](tools) | Command reference |
| [Architecture](architecture) | Crates, dependency rules and design decisions |
| [Status](status) | Implemented endpoints, known gaps, differences from Java |
| [Performance](performance) | How throughput is measured and recorded |
| [Migration from Java](migration) | Package, manager and command mapping, with the gaps |
| [Differential testing](difftest) | Same dataset through both loaders, and the module swap matrix |
| [Release](release) | What is publishable now, the umbrella decision, and the checklist |

The [API reference](/api/hugegraph/) is generated from the same commit.

The Java toolchain remains the reference implementation. When this
documentation and the Java behaviour disagree, the Java behaviour wins and the
difference is a bug here.
