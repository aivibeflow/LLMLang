# Reserve once and return a ByteVec or a caller-selected error

This focused U150 change builds on `7a868f63537c72eee4c0693de84edafbfb2a997b`.
It uses [ADR-052](../adr/052-ownership-and-memory-model.md) and decisions B, F and G
in the [sequence rules](../adr/implementation-073-075-sequences-loop-family.md).
The [source test](../build/server/tests/unified_fallible_copy_e2e.py) stages the
shipped stdlib append body `b2328050` and its exact rule as a private local
function. Its caller combines the checked sum guard used by the stdlib join
`f27ec019` with the input plus spare reservation pattern of `b4199476`.
The test authors a new caller with a fallible reservation and explicit error paths.
No shipped catalog changes.

## Checked scope

The Linux x86-64 signature is
`(input: ByteSlice, spare: USize, failure: U8) -> {"result":["ByteVec","U8"]}`.
The [projection](../src/library/named_function_text/fallible_copy.rs) checks
the complete control flow, types and binding uses. The caller provides the
empty contract. Its internal check discharges the operation's obligations
without exporting a new predicate.

1. When the input length exceeds the maximum USize minus spare, return
   `Err(failure)` before attempting allocation. Otherwise the checked sum
   fits. No premise guarantees available memory.
2. Call `allocation::try_values` once. Refusal returns the same error and
   creates no owner. Success creates a fresh owner with logical capacity
   equal to the sum and zero initialized bytes. Its storage is disjoint from
   the live shared input.
3. Move the payload into one local. The only call lends that local exclusively
   and passes the complete shared input. The selected synchronous append
   preflights available room and pushes each visited byte. Its separately
   checked prefix induction preserves earlier bytes. A failed append would
   drop the local on exit. For this exact provider, successful reservation
   leaves enough room, so that branch is unreachable.
4. After the loan ends, `allocation::into_values` consumes the local once.
   The result has exactly the input length and content. Spare capacity
   contributes no readable bytes. Native Vec capacity can exceed the
   requested logical capacity. The recipient owns the eventual drop.

The [caller check](../src/server/fallible_copy.rs) models arbitrary reservation
refusal, the capacity guard, ownership transfer and the initialized frame
at an arbitrary index. Its append postcondition depends on the exact local
body-conformance receipt. Verification, publication and native build check
the selected identities. Six solver mutations cover the guard boundary,
undersizing, ignored refusal, exposing spare bytes, double transfer and
shifted input. The receipt test removes each receipt and damages each
required field separately.

## Reproduction

From the repository root with the project toolchain and Z3 available, run

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B draft/build/server/tests/unified_fallible_copy_e2e.py draft/build/server/target/debug/llmlang-server
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- fallible_copy::
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- fallible_copy:: --include-ignored
```

File and SQLite authoring produce identical rows after a second submission
with renamed locals and changed formatting. The test constructs the expected
AST independently and recomputes BodyHash and target-specific ImplHash.

| Identity | SHA-256 |
| --- | --- |
| Local append | `c7d2343012155cd5789a531748e5c513912a42068be185b0635d62ad9e63ca9a` |
| Caller body | `ca49e1ef33e147c409afd806f4db14aee0cc2ed603b0fce265d7c3d64d1c4b04` |
| Caller implementation | `cc7ee1ead093c0f33d94562eccef38130419b4965517fee7c2c300c0dad66533` |
| Fixture package | `e4b0be4db5388b93676ecfd7a9347a9d5cd5bf13db2021f40a25a795888fde4c` |

Each cold import into the opposite store starts unchecked. After reopening,
the test checks stale version rejection and builds before workspace replay.
The [driver](../build/server/tests/fixtures/fallible_copy_driver.rs) uses the
existing fallible-output GlobalAlloc observer pattern, with release counts.
Each O0 and O3 run observes 12 success cases, three maximum-spare refusals,
one denied 329862-byte request and a successful retry. The observer only
measures the tested executions. It provides no proof of allocator availability.

General growth of an existing vector, partial initialization, other element
types, foreign storage, suspension and general framing pipelines remain
outside this check. The Linux foreign read and read_exact gates are unchanged.
