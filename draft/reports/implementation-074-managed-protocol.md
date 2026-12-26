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

## Run reuse and compatible rebind

The follow-up to `36789153feb10bd2f53ca28d4aa4cb662d7c5230`
requires all ten distinct local run identities for a protocol replay.
The server regenerates the ordered properties and their verification
contexts. For each property it looks up the exact projected obligation,
matches its full row, then checks a locally recorded verdict for the full
run. Its key includes the property, the state query with the transaction
and role signature, structure dependencies, server, solver, host and
environment. A target build uses only its already selected dependencies.
A different projection causes fresh verification.

A missing or damaged marker discards the entire candidate set. The
ordinary state verdict cache cannot substitute for the set. The solver
then checks all ten properties. A workspace can record fresh local runs.
A build checks the evidence against the emitted implementation and returns
`managed_protocol_checks` separately from deterministic `build_inputs`.
Local run IDs are diagnostic and never enter package binding identity.
The build neither publishes replacement runs nor upgrades compatibility.

The isolated [MCP rebind test](../build/server/tests/unified_managed_repin.py)
uses the local C export of the real package, which has no imports.
It changes `amount > source` to `source < amount` and binds that implementation
to the same interface. The checked-in application stays unchanged. Whole
workspace verification can include an unbound function. The native report
must contain only the selected transaction. Its ABI and layouts stay
identical while its implementation, transaction context and ten obligation
IDs change. Old build inputs must fail. A clean Git import has no local
markers, even when all the package runs have VERIFIED status. After a
fresh check, a second verify can reuse the ten newly recorded local runs.

Run from `draft/build/server` with
`python3 -B tests/unified_managed_repin.py target/debug/llmlang-server`.

| Test selection | File and SQLite identity |
| --- | --- |
| Compatible binding version | `59d49f4e54864d1dcaf69107a2d11362bf9e0719e69ca5e29d95ecd84ca23d21` |
| Compatible implementation | `a209269e2bc2dadd0870a2405cd651177d9fd5cefeceef51d7f7d33f0521fe2b` |
| Compatible transaction context | `18144d5bfe353351fbcdeb472b7b5c19558af994a124935728e9c30321fb9c70` |
| Compatible query | `b46393bfe14b416126d42168234a7485689eb23bb0ce50e9eb0a646c7dd64391` |
| Reordered receipt version | `fefcf0fbe1379decf6faf93159c02c3310234021ea9edabc53158d54dbec7935` |
| Reordered receipt layout | `44a983d1b9c6f96fd1e40de074251d42cb74a89254568bf4f98212052d673d03` |
| Reordered implementation | `8d5c1e4f061bf793b60feca3afbeab8bbfa5eca09479db19146ec2a8e762d1b8` |
| Reordered transaction context | `fc308672f5c883cc7c5b463dbaf5adce3fa63087a162a6f29a28659fe48f67d1` |

The separate layout fixture reverses source and destination in the
receipt declaration. The old constructor order fails at apply. All
three corrected constructors preserve the business relations, including
the failure path. A separate ctypes declaration checks physical offsets
and decodes the two U64 fields by name. Both fixtures passed clean Git
recovery on both stores. Each store exercised four return cases on six
rebind builds and two reordered builds. These 64 observations are
unchecked. No application catalog rows or contract clauses changed.
