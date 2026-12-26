# 0010 managed writer evidence

The [three selected exports](implementation-074-logical-transfer.md) retain
their signatures, bindings, source, layouts and implementation hashes from
`aa011f43647a4c0cccb78389ad17a4bc9c8987d3`. Only the obligation and run
tables and their indices changed. Both clean imports recovered 38
obligations and 76 runs. The transfer implementation remains
`5a7bceb10c00bb93bc381f6a18d18b0a6934de989f8157c2c2244d627abc4082`.

| Input | Digest |
| --- | --- |
| Rust runtime source bytes, SHA-256 | `fef246283c5f4e90006478bee9e5ba117ebec7e0b4d2e31d180310c264666024` |
| Lowered function block tokens | `43c89b901d2a1aeee7aacf1566b20250dbc5b3173ea0f2525635bf5c725dbd3a` |
| Transaction context | `d3852b5f30d55916a28bb83e26d7d1a8814ffaaefb8ff43bd20797eb6d0551b1` |
| Protocol query and ordered goals | `94a0392f242067626883834699dd5cca051a6617778b9b853836aa73fc93505e` |

## What the checks establish

1. [Inverse lowering](../src/server/native_region/protocol_inverse.rs)
   reconstructs the transaction from the lowered Rust block. It checks the
   region brand and callback signatures, resolves each rule through its
   physical role and before/candidate path, and compares the reprojected
   AST. The syntactic traversal finds admission, update, checked subtraction
   and addition and five reads. The early status return bypasses those
   calls. The refusal constructor bypasses update and reads. Native build
   checks the emitted implementation block and exact embedded runtime.
   The build inputs attach these digests, selected layouts and C ABI.
2. [Protocol extraction](../src/server/native_region/protocol.rs) reads
   the Rust implementation embedded in the server. Eleven control slots
   vary. The remaining source is pinned after normalizing those slots.
   This reviewed part fixes the lock and snapshot order, private candidate
   copy, initially empty lease, validator arguments, publication on drop
   and read-by-copy. Unrecognized changes require new review.
3. [State obligations](../src/server/state_solver/region_protocol.rs)
   quantify over busy state, arbitrary old and edited payload bits, edit
   option, validation result and callback unwind flags. One selector
   applies to the entire Copy payload. The ten Z3 checks cover reservation,
   busy refusal, validation order, arithmetic failure, explicit rejection,
   invalid candidate, publication, normal return, unwind discard and writer
   release. A busy refusal leaves the other writer's reservation intact.
   All other exits release this writer. Publication requires successful
   edit and validation without interruption.
4. Ordinary MCP verification requires all ten ordered rows. A cache hit
   must match the complete job and each report field. Each property has
   a separate verification context including the transaction and query.
   Historical runs alone cannot establish these premises. The two static
   operations retain 13 checks each. The 24 application queries remain
   separate and use the same transaction context. The driver verifies
   that the emitted attachment matches that evidence.

The local theorem assumes lock success and exclusion, Copy semantics,
callback isolation, Rust checked arithmetic and Rust drop on normal
exit or unwind. The reviewed source correspondence and the solver
translation are trusted checker code. Machine concurrency, poison,
process abort, compiler correctness and binary equivalence remain
outside the theorem. Compatibility stays `DEFERRED`. The five local
reads depend on the handle remaining private. They provide no general
concurrent snapshot guarantee.

## Focused controls

From `draft/build/server`, with the locked unified-conformance server,
run the following checks.

```sh
cargo test --locked --features unified-conformance --lib -- native_region::protocol state_solver::region_protocol
python3 -B tests/unified_managed_transfer.py target/debug/llmlang-server
for level in 0 3
do
  rustc --edition=2021 --test -C opt-level=$level tests/managed_runtime_protocol.rs -o /tmp/region-tests
  /tmp/region-tests
done
```

Two server tests check eleven solver counterexamples, five unreviewed
changes, missing and duplicate rows, stale source and emitted code.
File and SQLite each exercise ordinary authoring, commit, clean Git
recovery, exact replay, ten invalid source edits, seven application
counterexamples and six stale build inputs. Runtime observations are
unchecked. Each optimization and store covers 1,024 complete receipts,
48 symbolic calls and four CLI cases. Three Rust tests per optimization
cover the 24 normal old/new/edit/validation combinations, nested writer
refusal, arithmetic failure, panics in edit and validation, reacquisition
and a synchronized reader.

## Narrow public contract decision, proposed only

The sole current `record_result` maps every integer leaf unconditionally.
To expose this application's receipt to ordinary callers, one possible
extension is a disjoint exhaustive set of guarded complete mappings.
For example the zero branch would read

```text
when amount == 0 => record_result(status = 2, source = source,
    destination = destination, entries = 0, debit = 0, credit = 0)
```

For this proposal each guard refers only to entry parameters. Right
sides refer to inputs and are checked only under their guard. Require
the same complete cases at public, required and provided boundaries.
The remaining cases would distinguish positive insufficient funds (1),
sufficient funds with destination overflow (3), ready with injected
failure (4), and ready without injection (0). Test overflow by comparing
destination with U64 maximum minus amount. Failures preserve both balances
and zero the journal. Success subtracts and adds amount, with entries 1
and both journal amounts equal to amount. Normal success would require
the same local admission and availability premises as the application
proof. No independent system failure is modeled.

For input (1, 2, 1, true), returning destination as the source gives
(4, 2, 2, 0, 0, 0). The writer correctly discards the candidate yet the
receipt violates preservation. This is why protocol evidence cannot
supply a missing caller promise. No guarded syntax or contract is active.
