# One owned record in a local stackless pair

This extends the cold-frame checks at
`39eb33978d54034f36ae5160b70b34e8afbca836`. The previous frame report
describes the boundary at that commit. The new route uses the existing
ADR-053 by-value move and ADR-063 associated release. It changes no
runtime operation, public scheduling authority or release syntax.

## Checked scope

A synchronous Linux x86-64 library driver takes one flat non-Copy record
by value. A local async worker takes that same record, optionally after a
borrowed cancellation control. Its result is I64. Construction consumes the
driver parameter exactly once. The control, when present, stays borrowed.
Moving a cold token transfers both facts. No worker access, alias, partial
move, overwrite or explicit disposal of the record is expressible in this
projection. The worker can yield and request cancellation. The usual
result-only completion obligations and selected hosted providers apply.

The caller authenticates the nominal declaration and ordered arguments.
The lifecycle checker independently resolves the Linux layout and logical
type, the owner's interface, its public scheduling clause and the selected
exclusive release receiver. The current implementation handles I64 fields
and literal I64 writes returning Unit. The public permission must exclude
thread blocking even when the provider privately advertises zero effects.
The existing static verifier checks provider conformance, public refinement
and invariant obligations. The frame preserves the caller's state by
identity until the release, with no writes or escaping aliases in between.
The completion job records the invariant contract and selected release
identities, plus the live parameter on every suspension and lexical exit.

Admission failure consumes the unpolled pair. An earlier failed submission
before construction leaves the driver responsible for the parameter.
The driver cannot retain a second owner after submission. An admitted
pre-cancelled slot drops its cold frame. A pending poll leaves the owner in
that frame until resumption or cancellation. An immediate normal return
after a request may still win. The reviewed runner and its primitives
remain **ASSUMED**. There is no progress guarantee.

## Evidence

Run in `draft/build/server` with the repository toolchain.

```sh
cargo build --offline --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_frame_owner_e2e.py target/debug/llmlang-server
python3 -B tests/unified_frame_cleanup_e2e.py target/debug/llmlang-server
cargo test --offline --locked --features unified-conformance --lib -- completion:: completion_protocol:: native::scheduling:: record_mutation::evidence::
(cd ../library && cargo test --offline --locked --lib -- canonical_ast::hosted::)
```

File and SQLite published the same VersionHash
`a27e64342a7e1a377c9aab033f9465aac80f7446c890dbedc377c931771a6eb8`.
The fixture compares 40 completion checks after Git import. Changing a
frame release receipt and recomputing its integrity hash forces one
reconstruction. A stale native binding or feature context is rejected.
Replacing the release binding while retaining the old checked implementation
leaves an unselected provider in the workspace. Verification and commit
refuse it. This does not establish a successful replacement workflow.

Linux O0 and O3 run the actual artifact, then a separate instrumented copy
of the compiler input. The trace records the held value at the selected
release implementation. All native results are **UNCHECKED**.

| Value | Path | Release calls |
| --- | --- | --- |
| 1 | Return after yield | 1 |
| 2 | Peer cancellation after the worker entered | 1 |
| 3 | Pre-cancelled before first poll | 1 |
| 4 | Non-admission after cold construction | 1 |
| 5 | Own request followed by yield | 1 |
| 6 | Immediate return after own request | 1 |
| 7 | Earlier driver error before transfer | 1 |

Controls include wrong worker parameters, spent and duplicated moves,
untransferred owner, explicit drop, opaque call, missing and wider release
bounds, blocking public permission and unclassified release arithmetic.

T07b remains partial. No language-level throwing worker, generalized
Result payload, nested record, foreign resource, dynamic dispatch or
movable executor is admitted here. The error cases are existing driver
returns. The mixed artifact check admits one selected release and the
closed hosted pair operations only. Executables, stackful paths,
`only_features` mixtures and external imports remain gated.
