# Owned byte cursors through ordinary publication

This focused check extends the [AST vocabulary inventory](implementation-073-075-parametric-sums.md)
at base `92b052d5cdba7fbbe350cd54a429d079dce674a3`. It leaves the historical corpus and
its counts unchanged. The [sequence and loop decision](../adr/implementation-073-075-sequences-loop-family.md)
already defines the three typed expressions. The callable-source projection,
specialized iterator payloads and hosted intrinsics alone do not establish ordinary
named publication.

The [MCP test](../build/server/tests/unified_owned_cursor_e2e.py) publishes five
monomorphic Linux x86-64 forms with the empty provided contract.

| Source operation | Ownership at the only return |
| --- | --- |
| `allocation::pop` on an exclusive byte allocation | The caller keeps the allocation. The result moves the last initialized byte or returns absence without modifying empty storage. |
| `iterator::into_iter` on an owned byte allocation or ByteVec | The forward cursor takes the initialized vector without copying spare capacity. |
| `iterator::into_iter` on an explicitly sized local byte array | The forward cursor takes the array in index order. Every literal has an explicit byte suffix. |
| `iterator::from_fn` with an explicitly typed move pull | The sole capture owns the allocation. Each pull performs one pop, so subsequent pulls after exhaustion continue to return absence. |

The source checks reject other control paths, implicit pull typing, aliases, extra
operations, shadowed intrinsics and reused owners. The printer preserves the
local spelling. Renaming the capture leaves the normalized body and implementation
hashes unchanged. Cold imports reproduce the complete function rows.

The [native consumer](../build/server/tests/fixtures/owned_cursor_driver.rs)
checks reservation overflow, failed append without mutation, empty and partial
storage, repeated exhaustion, early drop and consumer unwind. It observes
allocation and release counts for a distinct byte capacity. A separate
negative compilation checks reuse of a transferred allocation. The native
consumer drives the cursor externally. Source-level iterator consumption,
arbitrary callbacks, generic elements and destructor-bearing elements remain
outside this check. Empty-contract admission makes no sequence proof claim
for these five bodies. The append helper retains its two sequence checks.

Run from `draft/build/server` with rustc 1.85.1 and the configured solver tools.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --features unified-conformance --bin llmlang-server
python3 -B tests/unified_owned_cursor_e2e.py target/debug/llmlang-server
```

The focused package version was
`d65cc2b8654b2fb4dacf3bda55adaed0f317e35c56689d55e1138e80001fbac6`.
File and SQLite at O0 and O3 emitted source SHA-256
`ab0bef20f4b5f218976cd2ad137d27e54c09b293a09d0eaa0bd25611c9293243`.
The command prints the body and implementation identities for replay.
