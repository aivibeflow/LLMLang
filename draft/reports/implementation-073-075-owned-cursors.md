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

## Conditional moves and fallible owner transfer

The five-form observations above belong to checkpoint
`29aca523e1baf9ea7622b9d27ea8a136ecd83548`. Running the same command on
this descendant publishes two additional bodies. It retains the previous
five BodyHashes and both helper implementations. The seven forms and
reservation have no behavioral obligations. The test re-verifies the
two append obligations after each cold import and compares their identities,
including the solver fingerprint. It requires SQLite to replay the complete
File build inputs and refuses altered registry or generated-source digests.

* `choose` constructs the forward cursor from one owned allocation and a
  reverse pop pull from the other. The conditional return moves exactly one
  cursor. The native adapter dispatches to that cursor once per pull. The
  other buffer is released before the caller observes the return. Both
  directions run with zero through five pulls on three initialized bytes.
* `transfer` moves a byte allocation into local state, reserves a second
  owner as an option and moves the last initialized byte into it on success.
  Cancellation releases the pending owner before local state. Empty input
  releases the matched owner before state. Denied allocation and capacity
  overflow leave only state to release. Zero capacity returns the rejected
  byte. Success transfers the output in a result and releases the input.
  Seven cases include forced allocator denial with and without cancellation.
  The witness checks the original allocation addresses and release order.

These are non-Copy allocation, sum and cursor **values**. The [closed
element rules](../adr/implementation-073-075-sequences-loop-family.md)
still exclude non-byte allocations and owner-valued iterator elements.
The test refuses text and nested allocation elements and source-level
`iterator::next`. Reverse release here concerns local initialization and
drop scopes. It does not change [edition-specific structure
destruction](../adr/063-structure-cleanup.md) or establish destructor order
for arbitrary collection elements.

The seven-form package version is
`ecae31a17f1827e73e5ee9ef974d0eba9878cb2a2b8faf8a4ae0311f9fe0345c`.
The four linked builds emitted source SHA-256
`f0be21ce5c0696038383005566d8755c39470074e1facc017ee0dded6d1b4122`
with runtime profile `auto`, component registry
`455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6`
and capability graph
`9546aeca616f615e1f06b8a4d3e4c1ecc6b8d9a94365f043a2d143210b0c5d05`.
The hosted runtime is unchanged.
