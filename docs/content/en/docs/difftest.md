---
title: "Differential testing"
linkTitle: "Difftest"
weight: 10
---

## Two kinds of comparison

| Question | Machinery | Status |
|----------|-----------|--------|
| Same dataset, two loaders: is the resulting graph identical? | `difftest/run.sh` | runs in CI on every push |
| One module swapped: does the remaining Java code still behave? | `difftest/matrix.sh` over JNI, JNA and JNR-FFI | six rows, one CI job each, plus a comparison job |
| Archive compatibility: can each tool read the other's backup? | `difftest/interop.sh` | both directions, in CI |
| Unit level: does a function agree with the JVM's own class? | `difftest/units.sh` | `.properties` parsing, in CI |
| Upstream tests, ported | `crates/hg-client/tests/upstream_port.rs` | runs against the live server in CI |
| CLI surface | `hugegraph/tests/cli_help.rs` | walks the whole command tree, no server |
| CLI behaviour | `hugegraph/tests/cli_commands.rs` | one test per command group, live server in CI |
| Cluster-backed import | `hg-loader/tests/postgres.rs`, `kafka.rs`, plus the CLI's `postgres_import` | PostgreSQL and Kafka services, in CI |
| Line coverage | `cargo llvm-cov` | reported per build in CI |

Both are exact: every row writes into its own graph, the graphs are read back
through the REST API rather than through either client, and the snapshots are
diffed record by record. A difference is a disagreement about the dataset, not
about formatting.

## The substitution matrix

| Row | Transport | Client | Loader | What it isolates |
|-----|-----------|--------|--------|------------------|
| `java_java` | Java | Java | Java | baseline: the JVM doing everything |
| `rust_transport` | **Rust, JNI** | Java | Java | the wire layer under a Java caller |
| `rust_client` | Rust | **Rust, JNA** | Java | the client API, including its own transport |
| `rust_loader` | Java | Java | **Rust, JNR-FFI** | bulk import with the Java client above it |
| `rust_cli` | Rust | Rust | Rust | the whole stack, in one process |
| `java_loader` | Java | Java | Java, upstream jar | the reference implementation |

Every row loads the same 2,000 vertices and 2,000 edges and must produce the
same graph. The rows are not cumulative on purpose: `rust_transport` keeps the
Java client so that a wire-level difference cannot hide behind the client, and
`rust_loader` keeps the Java client so that an import difference cannot hide
behind a client difference.

## One bridge per module

No single mechanism fits all four modules, so each was chosen on its merits:

- **JNI** for `hg-transport`: crossed once per HTTP request, and every other
  module crosses it. The call has to cost less than the request it wraps.
- **JNA** for `hg-client`: a wide, object-shaped surface. One generic JSON entry
  point beats a generated stub per method, and the Java classes stay where they
  are.
- **JNR-FFI** for `hg-loader`: one call that runs for seconds and moves a whole
  file. JNR binds the symbol once at load time and lets the call block without a
  JNA callback thread, which is the shape a load wants.
- **None** for `hg-tools`: it is already a separate process, so replacing it is
  an exec, not a bridge.

The three share one JSON envelope — `{"op": ..., ...}` in,
`{"ok": true, "data": ...}` out — so the Java host can exercise any of them
without a second protocol, and a Rust signature change stays a JSON change
rather than an ABI break.

## Unit-level comparison

The `.properties` reader is the one function whose specification is a JDK class
rather than the server, so it can be compared function against function:

- the corpus in `crates/hg-common/tests/data/properties` covers both comment
  markers, all three separators, an escaped separator in a key, `\uXXXX`
  escapes including a surrogate pair, continuations, CRLF, duplicate keys and
  the whitespace rules that differ between key and value;
- `difftest/units/Oracle.java` loads that corpus with `java.util.Properties`
  and prints a canonical dump, which is checked in as `expected.txt`;
- `difftest/units.sh` re-derives the dump with the JVM and diffs it against the
  Rust parser's dump, so neither side is taken on trust;
- `crates/hg-common/tests/properties_conformance.rs` asserts the same equality,
  so the guarantee also holds in CI without a JVM;
- `crates/hg-common/tests/parser_robustness.rs` generates inputs instead of
  listing them: arbitrary text must never panic the parser, and simple pairs
  must survive the round trip.

This is how the surrogate-pair bug was found: `\ud83d\ude00` was dropped
because neither half is a scalar on its own.

## Upstream tests

`hugegraph-toolchain/hugegraph-client/src/test/.../functional` is an
integration suite that needs a running server and calls the Java client. It
cannot run against this client unchanged, so its assertions are reproduced in
`crates/hg-client/tests/upstream_port.rs`, one test per upstream method, with
the same inputs and the same expectations: vertices and property updates, batch
insert, schema round trip, graph mode, and `kout`. Each test names its source
and binds its own labels, so the suite is safe on a shared graph.

The original suite is also run, unchanged, by `difftest/upstream.sh`, and in CI
by the `upstream` job: the runner provides Maven and a JDK, the job clones the
1.7.0 tag, and the suite runs against the same container the rest of the matrix
uses. Two runs, same commit range:

| Run | Tests | Passed | Failures | Errors | Skipped |
|-----|-------|--------|----------|--------|---------|
| 1.7.0 locally (WSL) | 383 | 279 | 5 | 95 | 4 |
| CI | 584 | 472 | 12 | 94 | 6 |

Two things decide what this run looks like, and both are properties of the
upstream fixtures rather than of this port.

**The connection pile-up.** `BaseClientTest.clear()` closes nothing — its
`client.close()` is commented out — so each test class adds a connection pool
that is never released. In one JVM the server eventually stops answering new
connections: a run counted 130 `java.net.ConnectException: Failed to connect to
/127.0.0.1:8080` while the server's own log showed it still running, with no
out-of-memory message. The job therefore runs the suite with `--fork-per-class`,
one JVM per class, which throws the pools away with the process. That took the
pile-up from about 34 classes to none:

| Run | Tests | Failures | Errors |
|-----|-------|----------|--------|
| one JVM | 428 | 11 | 146 |
| one JVM per class | 584 | 12 | 96 |

**What the 1.7.0 server does not implement.** Four classes assert behaviour the
server build does not have, independent of any client: `CypherApiTest` times out
(the Cypher endpoint is not enabled), `SameNeighborsBatchApiTest` gets `HTTP 404`
(the batch traverser endpoint does not exist), and `BatchUpdateElementApiTest`
and `VertexApiTest` expect a `ServerException` for exceeding the batch limit that
the server no longer raises. They are named in `--allow-failing` so the summary
distinguishes them from anything unexpected.

The job **gates on the classes, not on the counts**. Forks make the failing set
stable, so it is named once in `--allow-failing` and anything else failing fails
the job. Two of the named classes — the auth group and the TLS group — have jobs
of their own below, where the environment they need is arranged and where they
pass; three others are the server gaps above, plus `AuthManagerTest`, which needs
the same authenticator.

It also gates on the run having done something: a report that names no test, or
one whose tests were all skipped, exits non-zero. Without that, a filter that
matched a class and selected none of its methods reads exactly like a pass.

Two other things keep the number down as well: the auth group needs an
authenticator the container does not have, the HTTPS group needs a TLS endpoint,
and some tests download a dataset.

### The groups that need their own environment

Two groups cannot run against the plain container, and each was given one:

| Group | What it needs | Result |
|-------|---------------|--------|
| `api.auth.*` | an authenticator (`StandardAuthenticator`, admin password `pa`) | 39 tests, 0 failures, 1 skipped |
| `HugeClientHttpsTest` | a TLS endpoint on 8443 with the project's published certificate, plus the plain 8080 instance its base class opens | 9 tests, 0 failures |

The TLS group is the awkward one, and the reason is worth writing down. Its
fixture downloads `hugegraph.truststore` from the upstream binary branch and
then trusts exactly what that file contains, so the server has to present the
certificate from `dist/server/hugegraph-server.keystore` — same branch, and the
only copy of the private key. A locally generated pair is rejected, so the
keystore is fetched rather than made. That certificate predates the rule that a
certificate must carry a subject alternative name, so a plain JVM client refuses
it; HugeGraph's own client does not, which is why the group passes where a
hand-written `HttpsURLConnection` would not.

Two more things had to be arranged: `init-store.sh` cannot run with an
authenticator in place, so the store is created with the plain factory and the
proxy is enabled afterwards; and the Gremlin server binds a port of its own, so
two instances on one machine need different ones or the second exits silently.

`difftest/tls-server.sh` does all of that, and two CI jobs use it: the TLS group
and the auth group, each against a server started with the shape its fixtures
expect. The distribution for those servers is copied out of the image the rest
of the workflow already pulls (`docker cp` from `hugegraph/hugegraph:1.7.0`)
rather than unpacked from the release tarball — the tarball download alone ran
the job past its timeout once.

Locally the flaky part is the fixture's own download: it allows five seconds,
and a slow link to github.com turns the group into nine download errors rather
than nine TLS checks.

The auth group runs as `--group auth`, which expands to the nine auth test
classes. The name exists because surefire matches `-Dtest` against class names:
a package glob (`org.apache.hugegraph.api.auth.*`) selects nothing, the build
still succeeds, and the job then fails with no tests to explain it — which is
exactly what happened the first time. The group's server needs three settings
the image ships commented out (`auth.authenticator`, `auth.admin_pa`,
`auth.graph_store`), and `init-store.sh` has to see them so the admin user
exists; the factory is switched to `HugeFactoryAuthProxy` only afterwards,
because the proxy cannot open a store that does not exist yet.

Both jobs gate. Current result: auth **39 tests, 0 failures, 0 errors, 1
skipped**; TLS **9 tests, 0 failures, 0 errors**.

A caveat worth stating plainly: this runs *their* client against a server, so it
says nothing about this port. The port's own evidence is `upstream_port.rs` and
the substitution matrix, both of which run in CI.

## The command line

The CLI is the part a user touches directly, so it is tested twice. The first
file walks the command tree rather than listing it: it reads each command's
help, takes the subcommands it lists, and recurses. A command that is added is
covered immediately, and one that loses its help or its place in the tree fails
here. The same file pins the parsing contract — unknown commands and flags are
usage errors, required arguments are required, enumerations reject what they do
not know, and the global flags are accepted on both sides of the subcommand.

The second file drives every command group against a real server: graph create,
clone, get, list, mode-get, mode-set, clear and drop; all four schema kinds
including every data type, both identifier strategies, single and multiple
edges, and secondary and range indexes; CSV and JSONL import; dump; backup in
both layouts followed by restore; migrate; Gremlin and its scheduled form
together with the task commands; auth-backup and auth-restore where an
authenticator exists. Failures are checked too: a missing file and a missing
label have to be reported, not swallowed.

Writing these found three defects that the smoke test could not: an index label
was sent with `base_type` spelled `VERTEX` where the server only accepts
`VERTEX_LABEL`; `--format` was validated only after the first request, so a typo
turned into a schema call; and the help did not say that a JSON line is one flat
object, which is why an element-shaped object silently loaded nothing.

## Coverage

`cargo llvm-cov` runs in CI with the CLI suite included, because the CLI's
assertions live in a subprocess that a plain `cargo test` run never profiles:

| Metric | Covered | Total | Share |
|--------|---------|-------|-------|
| Lines | 5319 | 5881 | 90.4% |
| Functions | 786 | 894 | 87.9% |
| Regions | 6343 | 7283 | 87.1% |

The modules that were lowest are the ones the CLI suite reached:
`hg-client/managers/graph.rs` went from 39% to 84% of regions, `hg-tools/auth.rs`
from 46% to 88%, and `hg-tools/commands.rs`, which no test touched before, sits
at 83%. The remainder is mostly error paths that need a server to fail in a
specific way, plus the collectors and transports that only run against a live
cluster. The number moves by a fraction of a percent between runs — a retried
request or a skipped branch — which is why CI gates at 80% rather than at the
last value.

What a test binary cannot reach is covered by driving the boundary itself: the C
ABI is called through `hg_call`/`hg_free` with a stub server behind it, the
bridge's operation table has a test per operation, the layering rule is exercised
on synthetic `cargo metadata`, and the import's three answers to a failed record
are driven by a source that hands back bad rows on purpose. The JNI entry point
cannot be called without a JVM, so the part of it that decides what the request
looks like is a plain function with its own tests; what is left inside the entry
point is the marshalling, which the `rust_transport` row exercises for real.

Three of those files are worth naming because they pin things nothing else does.
`crates/hg-transport/tests/rest_contract.rs` covers what leaves the client, not
what comes back: a bearer token replacing the basic header, a query value that
contains `&`, a Cypher body sent unquoted, a gzip body the server can actually
decode, and a silent server that fails as an I/O error instead of hanging.
`crates/hg-loader/tests/source_contract.rs` covers the shapes a spreadsheet
produces — a quoted cell holding a comma and a newline, doubled quotes, CRLF, a
byte-order mark, an empty cell that must stay absent rather than become an empty
string, and a ragged row that must be reported instead of shifted.
`crates/hg-loader/tests/hdfs_contract.rs` runs the WebHDFS source against a stub
namenode, which is the only way to choose where a chunk boundary falls: a record
split across two reads has to be reassembled, and a file that does not end in a
newline still has a last record. That second case was a bug — the source dropped
it — found by writing the test.

The sources that need a cluster have both halves. `external_sources.rs` covers
the step before the first message — Kafka refusing an empty topic list, an
unreachable PostgreSQL reporting a configuration error without echoing the
DSN's password — and the `sources` job runs the other half against a real
PostgreSQL and a real broker: paging, the column types the loader maps, a query
the server rejects, messages in order, and a message that is not JSON. The last
of those was worth starting the broker for: a malformed message has to stop the
run, and only a broker can deliver one.

The same job runs `hdfs_contract.rs`, which needs no cluster: the source reads
byte ranges over HTTP, so a stub namenode decides where a chunk boundary falls.
That file is gated on the `hdfs` feature, and for a while no job built that
feature, so six tests existed and never ran. The step that builds it also runs
the seam test for the `webhdfs://` spelling — which caught the endpoint being
doubled, because the seam handed the source a base that already ended in
`/webhdfs/v1` and the source appends that itself.

That job then drives the command a user types. It creates the schema, imports a
table with `--source jdbc`, and asserts the server's own `g.V().count()` and
`values('pg_age').sum()` — so the flags, the query, the type conversion and the
write path are all on one path, and a mistake in any of them shows up as a
missing vertex rather than as a passing test.

## Archive interop

The backup format is the one place where the two implementations have to agree
on bytes rather than on behaviour, so it is tested in both directions:

| Producer | Consumer | Result |
|----------|----------|--------|
| Java `backup` (zipped shards) | Rust `restore` | restores, snapshot identical |
| Rust `backup --layout java` | Java `restore` | restores, snapshot identical |

Two details make this work, and both were found by running it:

- the Java tool zips each shard into `vertices0.zip` with one entry named after
  the shard, so the writer does the same and the reader accepts all three forms
  it may meet — plain, gzip and zipped;
- the Java `restore` command only writes into a graph in `RESTORING` mode, so
  the test sets the mode, restores, and sets it back.

## Test map

Every file below runs in CI on every push. "Server" says whether the file needs
one: the rest are hermetic and run in a second.

| File | Server | What it pins |
|------|--------|--------------|
| `hg-common/tests/properties_conformance.rs` | no | `.properties` parsing, against a dump produced by `java.util.Properties` |
| `hg-common/tests/parser_robustness.rs` | no | generated input never panics the parser; simple pairs survive a round trip |
| `hg-common/tests/error_contract.rs` | no | the error type's kinds and its message formatting |
| `hg-struct/tests/id_contract.rs` | no | every id shape decodes to the same value it was encoded from |
| `hg-transport/tests/retry.rs` | local stub | retry budget, which statuses are retried, status-to-error mapping |
| `hg-transport/tests/rest_contract.rs` | local stub | what leaves the client: auth headers, query encoding, raw text, gzip body, timeouts |
| `hg-client/tests/http_contract.rs` | local stub | paths and payloads of the request builders |
| `hg-client/tests/managers_stub.rs` | local stub | every manager, including graph spaces, auth collections and gremlin bindings |
| `hg-client/tests/upstream_port.rs` | yes | the upstream client's own assertions, reproduced |
| `hg-loader/tests/pipeline.rs` | local stub | batching, mapping and the write path |
| `hg-loader/tests/import_failures.rs` | local stub | the three answers to a failed record, for vertices and edges |
| `hg-loader/tests/source_contract.rs` | no | the shapes a spreadsheet produces: quotes, CRLF, BOM, ragged rows |
| `hg-loader/tests/hdfs_contract.rs` | local stub | chunk boundaries, reunion of split records, the last record without a newline, and the `webhdfs://` spelling reaching the same endpoint |
| `hg-loader/tests/external_sources.rs` | no | Kafka and PostgreSQL construction failures |
| `hg-loader/tests/postgres.rs` | PostgreSQL | paging, the column types the loader maps, a rejected query |
| `hg-loader/tests/kafka.rs` | Kafka | messages in order, a message that is not JSON |
| `hg-loader/src/source/open.rs` (unit) | no | WebHDFS locations, a format's closed set, the message a build without a feature prints |
| `hg-loader/tests/robustness.rs` | no | id parsing over generated values |
| `hg-tools/src/commands.rs` (unit) | no | config reading, derived-id dropping, enum parsing |
| `hg-tools/src/auth.rs` (unit) | local stub | auth export order and relation remapping on restore |
| `hg-ffi/tests/capi.rs` | local stub | the C ABI contract: pointers, lengths, freeing |
| `hg-ffi/tests/ops_stub.rs` | local stub | every operation in the bridge's table, and what it sends |
| `hugegraph/tests/cli_help.rs` | no | the whole command tree, and the parsing contract |
| `hugegraph/tests/cli_commands.rs` | yes | every command group, including its failure path |
| `hugegraph/tests/facade.rs` | no | the public crate's re-exports and feature list |
| `xtask` (unit) | no | the layering rule, on synthetic and on real metadata |

## Running it

```bash
# all six rows against one server
JAVA_HOME=/path/to/jdk11 ./difftest/matrix.sh \
  --rust target/release/hugegraph \
  --java-loader /path/to/apache-hugegraph-loader-incubating-1.7.0 \
  --url http://127.0.0.1:8080 --rows 2000

# one row, which is what each CI job does
./difftest/matrix.sh --row rust_client ... 

# compare snapshots produced elsewhere
./difftest/compare.sh difftest-out java_java
```

The scripts build the bridge, download the JNA and JNR jars, compile the Java
host and run the rows; `difftest/README.md` in the repository has the details.

### What only CI can run

Part of this suite cannot run on a developer's machine, so every such piece has
a job of its own, and none of them is allowed to pass by not running:

| Needs | Where it runs | Why not locally |
|-------|---------------|-----------------|
| Six substitution rows, archive interop, the whole upstream suite | `substitution`, `interop`, `upstream` jobs | a server container per row, JDK 11, and `ulimit -n` above anything a desktop shell grants |
| A JVM to call the JNI entry point | `substitution (rust_transport)` | the marshalling only exists inside a Java callback |
| `java.util.Properties` as the oracle | `differential (unit)` | compiles and runs a Java class per build |
| PostgreSQL and a broker | `sources` | service containers |
| TLS and an authenticator | `upstream suite (tls group)`, `(auth group)` | a second server instance with its own keystore and auth store |

Each step in those jobs runs through `difftest/ci-guard.sh`. A service-backed
suite returns early when its variable is unset — that is what keeps `cargo test`
hermetic on a laptop — so a service that failed to start would otherwise leave
a green job with nothing tested. The guard turns the suite's own "not set,
skipping" line into a failure, with the line quoted. It also sets
`RUST_TEST_NOCAPTURE`, because libtest otherwise keeps a passing test's stderr
to itself, where the line could not be read.
