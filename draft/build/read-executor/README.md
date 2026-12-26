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
