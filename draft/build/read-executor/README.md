# Hosted read executor

This Linux x86-64 Rust host API runs bounded file reads on the
[LLMLang movable scheduler](../../src/server/native_local_tasks.rs).
The [entry point](../../src/server/read_executor.rs) enables blocking
workers for this scope. The ordinary movable scope retains its prior
behavior. The API adds no language builtin and does not intercept raw
syscalls, native extensions or ordinary published stdlib reads.

Use Rust and Cargo 1.85.1. The package has no external dependencies.

~~~sh
manifest=draft/build/read-executor/Cargo.toml
cargo test --locked --offline --release --manifest-path "$manifest"
cargo run --locked --offline --release --manifest-path "$manifest" --example read_once -- README.md 64 32
~~~

The example writes up to 32 bytes to stdout, with the remaining
scope balance on stderr. A maximum greater than 64 in this example
fails admission with status 2 before any file read. Opening the input
and copying already delivered bytes to stdout are outside the grant.

## Contract

The trusted host creates a fresh cumulative grant with `run(ceiling,
body)`. Only the borrowed scope can admit work. Each `submit(file,
maximum)` consumes the file, chooses a fresh invocation and creates a
shared child account. Capacity denial consumes the file handle but
does no read. The host must explicitly clone a descriptor before
submission if it needs another handle. Each permitted read reserves
its full maximum through the root before task submission. Admission
and the final start right check use the [same ledger](../../src/server/read_quota.rs).
Closing the scope blocks new admissions and pending starts. A running
provider retains its settlement right.

The task switches from source to destination worker and delegates one
`File::read` to the runtime blocking pool. Keep providers able to
finish independently. A blocking read can delay scope exit indefinitely.
The native child handle, owned job and one-shot result channel bind
the account to this invocation. Slot and invocation numbers are
scope-relative diagnostics. Neither number grants access.

`cancel()` requests task cancellation. It cannot cancel an in-flight
kernel read or revoke the host's independent delivery right. Poll
`cancelled()` for the native terminal disposition and `receipt()`
for the opaque provider receipt. A child can be cancelled and still
have an exact provider result. If the job never started, its reservation
is abandoned and no provider receipt is available. If no receipt is
available after terminal cleanup the API reports `NoReceipt`. It does
not infer a zero charge from a lost running operation.

`take(&receipt)` checks the exact provider capability, accounts for
the delivered length and exposes the bytes once. A receipt from another
operation fails. A duplicate take returns `AlreadyTaken`. Dropping the
child instead discards unclaimed results, including ones still in flight
once their completion is known. EOF and a delivered read error each
count as one operation and zero bytes. A discard contributes neither.
`balance()` samples held bytes, spent bytes, remaining capacity and
delivered operations under one ledger lock.

This is strict admission of logical bytes only for this provider, in
the sense of [ADR-057](../../adr/057-resource-limits-and-policy.md).
Memory, physical traffic, operation count and arbitrary I/O outside
this API are unbounded by this grant. The in-memory ledger keeps
per-invocation records for the scope lifetime. Use bounded scope
lifetimes. There is no crash recovery or cross-process authorization.

## Optional Unix stream grants

Use [the stream adapter](../../src/server/read_meter.rs) when the host
owns the Unix socket. Inside the same callback as above, call
`scope.streams(Limits { staging, dequeued, lifetime, spacing })`.
Import `Limits` from `llmlang_read_executor::read_meter`. The host
can issue multiple independent grants. Each remains subject to the
scope's shared logical byte limit. Use bounded lifetimes and supply
peers independently of the runtime. See the [stream tests](tests/streams.rs)
for live usage.

`grant.submit(stream, maximum)` moves one UnixStream into the task
and returns a child and a read-only trace. The root first reserves
logical delivery. The blocking worker checks the stream grant again
at the point of starting its operation. A denial there produces a
PermissionDenied receipt, no stream read and no staging lease.
As with other error results, taking this counts one logical operation
and zero bytes. The socket handle is consumed even on refusal.

`grant.revoke()` closes that generation once. Already admitted stream
operations retain their rights. The lifetime is relative to issuance.
Spacing specifies minimum time between grant starts on a monotonic
clock, with no deferred queue or automatic retry. Neither setting
interrupts blocking calls. There is no ambient grant or user callback
for overriding a denial.

`grant.usage()` reports outstanding staging reservations, their
simultaneous high water, cumulative returned stream bytes, starts and
revocation. The shared mutex reserves the whole maximum against both
staging and transport. The provider frees the staging buffer, replaces
the transport reservation by actual progress and releases unused
capacity before returning its result to the owner. A discarded result
still consumed transport. These limits exclude allocator overhead,
temporary copies, results, aliases and reads outside this grant.

`trace.identity()` gives process-local grant generation and scope
invocation. Pair this with the child's scheduler slot. The trace
survives the handle and contains no authority. `trace.snapshot()`
returns a prefix. Read it after terminal cleanup for a complete
execution. Sum available thread CPU nanosecond differences across
suspensions and cleanup once. Add the provider interval separately
for inclusive CPU. An absent clock sample means missing coverage.
A buffer record distinguishes initialized bytes, addressable Vec
capacity and a mincore sample of whole interior 4096-byte pages.
A missing resident sample means unavailable or no full pages.
These observations impose no CPU, address space or residency caps.

### Staging coverage per stream grant

Use `grant.usage().buffers` for observations from the same grant mutex.
`live_capacity` counts registered Vec capacities from initialization
through deallocation. `peak_capacity` is the maximum simultaneous sum
for this generation. Neither includes allocation before registration.
A grant can still have active reservations while no buffer is registered.

At buffer release, `initialized_bytes` counts the whole initialized
slice even for short reads. `sampled_bytes` and `resident_bytes` sum
the successfully queried interior page spans and their resident subset.
`unsampled_buffers` counts failed samples and buffers with no full page.
Use the trace for individual samples. A denied start or failed allocation
has no initialized buffer. Page reuse can contribute repeatedly, so the
sums describe observations across operations. They provide no bound on
unique pages, process memory or simultaneous residency.
