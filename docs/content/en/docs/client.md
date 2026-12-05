---
title: "Client SDK"
linkTitle: "Client SDK"
weight: 2
---

`hugegraph-client` provides a multi-version async client (`Legacy`, `GraphSpace`, `Modern` route profiles) with `rustls` TLS, single-flight JWT refresh on `401`, streaming vertex/edge pagination, and `GraphModeGuard`.

```rust
use hugegraph::prelude::*;

let client = Client::builder("http://127.0.0.1:8080")
    .graphspace("DEFAULT")
    .graph("hugegraph")
    .build()?;
```
