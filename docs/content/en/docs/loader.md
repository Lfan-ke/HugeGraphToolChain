---
title: "Loader"
linkTitle: "Loader"
weight: 3
---

`hugegraph-loader` is a bounded-memory streaming import engine built on `tokio::sync::mpsc`, `LineFramer` (`\n`, `\r\n`, and bare `\r` with explicit `max_record_bytes`), vertex-before-edge barriers, binary-bisection poison-row isolation on HTTP `400`, and `blake3` atomic checkpoints.

Both legacy V2 `struct.json` and native `load.toml` mapping formats are supported.
