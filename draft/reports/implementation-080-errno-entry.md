# Restricted errno entry on Linux x86-64

Base `ecdd750c7c9913c9ea2929b0be0113f511c37d0a`.
**Decision requested, neither alternative adopted.** Keep ordinary late
loading and the existing C signatures. For restricted callers I recommend
starting with the prelinked route below. A successful pointer-origin check
cannot establish [ADR-053's lookup requirement](../adr/053-threads-coroutines-and-local-storage.md#L246).

## Worked decision

Suppose a worker will enter a restricted callback that reads LLMLANG_ERRNO.
Before entry the host must establish the exact loaded context owner shared
by the worker and adapter, a live initialized C int unique to this thread,
stable selection and valid lifetime through the last synchronous use.
Fresh slots start at zero. Preparation must preserve an existing value.
The loader and access path must exclude lazy allocation and scheduler
transitions during the interval. A nonblocking claim additionally requires
evidence about synchronization and the actual operation. Even a prepared
slot cannot make fsync nonblocking.

1. **Prelinked only.** Establish these facts at startup and for each new
   worker before dispatch. Pin the same provider and loader configuration
   through cleanup. If any fact is missing, decline restricted entry and
   return control to ordinary context. A thread predating a late load has
   no such evidence merely because dlopen succeeded. DT_NEEDED and a warm
   lookup alone are insufficient.
2. **Allow late loading after separately approved fallible preparation.**
   Decide who prepares each thread in ordinary context and how that host
   reports failure before dispatch. Preparation would need a recoverable
   capacity or allocation check and the same guarantees for all later
   accesses. On failure leave the callback unentered. The existing accessor
   has no failure result and calling it speculatively cannot provide this
   guarantee. No such API exists in this change.

In either case stop admission on invalidation, drain outstanding callbacks
and cleanup before unload, and discard evidence on thread exit, owner
change or relevant loader change. Never transfer the pointer to another
thread or retain it across a yield or migration. A worker's thread slot
does not establish an active task's slot. Ordinary unprepared calls may
allocate. Restricted entry remains unproved.

## Current selection inventory

[Exact bindings and receipts](implementation-080-errno-entry.json) come from
four separate clean Git restores per store. Counts exclude private helpers.

| libc selection | Bound | Can reach slot | C exports | C exports reaching slot |
| --- | ---: | ---: | ---: | ---: |
| Labeled 57 | 20 | 17 | 17 | 15 |
| Unified linux-core | 6 | 5 | 0 | 0 |
| Unified linux-descriptors | 11 | 10 | 0 | 0 |
| Unified linux-syscall-examples | 1 | 0 | 0 | 0 |
| Occurrences | 38 | 32 | 17 | 15 |

There are 31 distinct selected ImplHashes, 27 reaching the slot. Core
selects the three accessors, close and lseek plus errno_message. Descriptors
retains those exact six bindings and adds dup, dup3, fsync, ftruncate and
fchmod. The examples select only errno_message. The separate seven-call
[observer](implementation-080-public-errno-calls.md) is excluded.

[Labeled libc 57](../packages/libc/README.md) has the actual C accessor.
Nine error branches call errno_location directly (close, dup, dup3,
ftruncate, lseek, openat, read, truncate and write). Five call errno_set
(fchmod, fsync, pipe2, pread and pwrite). The unexported get and set call
location. The diagnostic formats a supplied number. The two pthread
exports return error codes directly. The counts concern selected call
edges, excluding arbitrary work inside callbacks.

The labeled report is PARTIALLY_VERIFIED. Its 22 origin checks comprise
three bodies, three public refinements and 16 call refinements. Both slot
premises remain ASSUMED. All 14 labeled syscall wrappers have the empty
public contract. These checks grant no syscall postconditions. In particular,
the 13 labeled non-seek bodies test raw < 0, while lseek checks the Linux
error interval. No unified conditional proof transfers by name.

## Implementation and tests

The [native build](../src/server/lib.rs#L2355) used to match a verified
body by implementation alone inside a fresh verification report.
[Replay](../src/server/pointer_origin.rs#L702) reconstructs the exact
origin check using the selected body, contract and slot evidence. It
requires one complete match. Unified bodies also require the matching
PROVED_UNDER_ASSUMPTION result from the selected adapter plan. Missing,
duplicate, stale or strengthened checks fail. This affects build admission
only. No package, public contract, ABI or primitive digest changed.

Eight focused Rust tests passed. File and SQLite each refused 51 labeled
export mutations (two unsupported effect fields and one bad signature per
symbol) and five build controls covering stale identity, independent
shared startup, unified-only receipt input and unsupported effects. The
[maintained C witness](../../tools/bootstrap/errno_labeled_witness.c)
observed all 14 failure cases with separate host errno and successful pipe
I/O at O0 and O3. All native outputs are unchecked.

The [loader witness](../../tools/bootstrap/errno_prepared_witness.c) used
llmlang_c_errno_location through the generated header's public ABI. Across
both stores and optimization levels 16 late-load workers each had no TLS
block and one visible malloc on first lookup. All 16 prelinked workers
already had storage and saw none. Two workers per run started before
adapter load and two afterward. The [observations](implementation-080-errno-prepared.json)
matched the earlier fixture byte for byte. This counter sees only calls
routed through the executable's malloc symbol. It cannot prove absence of
allocation, locks or scheduler transitions.

## Reproduce

Use the [prepared probe prerequisites](implementation-080-errno-prepared.md#reproduce).

```sh
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path "$manifest" --features unified-conformance --lib -- native_errno_requires errno_slot_evidence errno_adapter::tests scalar_descriptor_vectors portable_binding_does_not_expand exact_observation_receipt_identity mixed_native_receipts
out=$(mktemp -d)
export PYTHONPATH=draft/build/server/tests:tools/bootstrap
for store in file sqlite
do
  python3 -Bu tools/bootstrap/check_errno_entry.py draft/build/server/target/debug/llmlang-server "$out/$store" "$store"
  cmp "$out/$store/entry.json" draft/reports/implementation-080-errno-entry.json
  cmp "$out/$store/current/preparation.json" draft/reports/implementation-080-errno-prepared.json
  python3 -Bu tools/bootstrap/check_errno_tls.py draft/build/server/target/debug/llmlang-server "$out/fixture-$store" "$store"
  cmp "$out/fixture-$store/receipt.json" draft/reports/implementation-080-errno-tls.json
done
```
