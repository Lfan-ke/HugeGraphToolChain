# HugeGraph Integration & Live Server Suite

Live integration tests target a real HugeGraph Server (`1.5` / `1.7` / `1.8`):

```sh
HUGEGRAPH_LIVE_URL=http://127.0.0.1:8080 HUGEGRAPH_REQUIRE_LIVE=1 \
  cargo test -p hugegraph-client --test live_server
```

When `HUGEGRAPH_REQUIRE_LIVE=1` is set in CI, missing `HUGEGRAPH_LIVE_URL` fails the suite rather than skipping silently.
