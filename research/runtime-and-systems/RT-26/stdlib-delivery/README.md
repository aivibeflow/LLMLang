# A surviving owner for published Linux reads

This is an isolated development adapter for the
[ordinary delivery gap](../HOSTED-TO-STDLIB-GAP.md) on
`e6e790707fa9339bcc724f8475091c338e478392`. It changes no package,
scheduler, admission rule or research verdict. The
[host stream trial](../HOSTED-ATTRIBUTION-01/REPORT.md) covered a
different provider. The [synchronous fixture](../../../../draft/build/server/tests/fixtures/mediated_sync_read.rs)
already checks delivery of a partial native result. Here the question
is how to retain exclusive access and settle that result when the
initiating child can disappear.

The [production admission proposal](ADMISSION.md) compares visibility
policies and distinguishes the two kernel boundary selections. It
identifies the caller and scheduling checks still needed for admission.

## Proposed host boundary

[The adapter](provider.rs) takes ownership of a selected Linux File.
A trusted host creates a fresh [ledger](../../../../draft/src/server/read_quota.rs)
for that descriptor, the selected exports and a cumulative logical byte
ceiling. Only the borrowed owner can submit. It creates a new shared
child scope and checked invocation number on each attempt. The scope
allocation, queue entry, private channel and exact operation receipt
bind the invocation to the native child. The slot and number alone
confer no authority. A single file permits one loan at a time.

```mermaid
stateDiagram-v2
    [*] --> Held: reserve destination length through ancestors
    Held --> NeverStarted: queued job dropped or start refused
    Held --> Running: worker consumes start right
    Running --> Running: child cancellation or owner revocation
    Running --> Private: synchronous package returns defined progress
    Private --> Delivered: owner claims exact receipt
    Private --> Discarded: waiter dropped before claim
    Running --> Unresolved: missing terminal evidence
```

Only a matching completed result can resolve a running hold. An
unresolved operation retains capacity. Closing the grant prevents new
starts. Child cancellation leaves the host's independent claim right
intact. Dropping the pending handle during work detaches its receiver.
The worker retains the loan and its completed private waiter then
discards on failed handoff. No destination reference crosses into the
worker. The host keeps the File alive until scope drain.

The [movable scheduler](../../../../draft/src/server/native_local_tasks.rs)
provides the host I/O scope and blocking pool. The coroutine delegates
one whole operation. Neither a blocking read nor a synchronous wait
runs on its worker. A blocked provider can still delay host scope exit
indefinitely. Keep its peer independently able to finish.

| Typed package result | Visible bytes at claim |
| --- | --- |
| read returns Bytes(k) | first k |
| read returns EmptyRequest, Eof or an error | none |
| read_exact succeeds | entire request |
| read_exact returns TransferError | first transferred bytes, with original cause |

These cases follow the [selected bodies](../../../../draft/packages/stdlib/functions.json)
and [ADR-060](../../../../draft/adr/060-stdlib-io-sync-files.md).
The provider writes private staging storage. Even an unspecified error
suffix stays private. An outer exact read owns one reservation across
all retries and nested primitive reads. The
[existing waiter](../../../../draft/src/server/mediated_read.rs)
commits the payload length once, then the exclusive owner copies that
bounded prefix without suspension or allocation and returns the original
typed result. A replay cannot deliver twice. Discard exposes neither bytes
nor result and makes no logical debit. Staging costs memory and a copy,
but makes zero delivery checkable without undoing writes to caller memory.

## Development check

Use Linux x86-64 and Rust 1.85.1 from the repository root.

~~~sh
(cd draft/build/server && CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --bin llmlang-server)
python3 -B research/runtime-and-systems/RT-26/stdlib-delivery/check.py draft/build/server/target/debug/llmlang-server
~~~

[The driver](check.py) imports the actual packages through MCP and
builds the stdlib once. It resolves export symbols and nominal types
from the build and package tables. [The controls](controls.rs) use
the resulting native stdin, read, read_exact and close operations.
The parent checks the shared file offset independently of the ledger.
The pipe control waits for two bytes to leave the queue, cancels while
the writer remains open, then releases EOF. Claim and discard must give
different destination and ledger results for the same consumed input.
Other checks reject competing access, over-budget submission, stale
and duplicate claims and submission after revocation. These are focused
adapter regressions. No performance or population inference applies.

## What still needs admission

The host presumes a trusted selected provider with bounded progress,
exclusive access, synchronous return and no retained pointer. It assumes
normal execution without panic, crash or hostile native code. It keeps
in-memory invocation records for the scope lifetime. It cannot protect
a second alias or an arbitrary raw syscall. The
[conditional File analysis in #1069](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/reports/implementation-074-synchronous-read.md)
does not supply an admitted ordinary File loop. Its
[memory reader](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/reports/implementation-080-read-exact.md)
has a different receiver and no kernel call.

Production needs explicit selection of this effect domain and approved
foreign memory and descriptor premises for the actual typed call graph.
Bind the active grant generation and task lifetime before publication,
route only the outer mediated call through the pool and preserve raw
syscall semantics. Reject strict requests lacking that coverage under
[ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md).
A separate registered service evaluation must join worker and delegated
intervals to each original invocation once under
[ADR-056](../../../../draft/adr/056-resource-accounting-and-attribution.md).
No CPU, virtual, resident, staging or transport bound follows from the
API byte ceiling. RT-26 c3 remains open.
