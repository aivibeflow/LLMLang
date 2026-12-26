# Complete nested owner in a hosted frame

This extends the [one-owner route](implementation-070-owned-frame.md) at
`d0c6bd62403f950d27db76b4267eaab7304cdf21`. The driver moves one complete
value at cold construction. The same parameter remains live at a parked
yield. Before transfer the driver owns the whole tree. Afterwards the frame
owns it, including on non-admission and cancellation before first poll.

The verifier resolves each parent and inline field against its exact
declaration, logical type, selected Linux x86-64 layout and enclosing
layout's nested pin. Every component needs a non-Copy static declaration,
invariant and the existing associated exclusive release. Release providers
must pass ordinary mutation and contract checks. Each public bound must
exclude thread blocking even if the selected implementation has a stricter
bound. The helper check still admits only literal I64 writes returning Unit.

The completion evidence records every physical occurrence in the current
complete-value destruction order. The emitted cleanup map instead has one
entry per declaration. The artifact check reconciles every occurrence with
that map, checks the selected provider and rejects extra cleanups or calls
from a release. Flat receipts retain their original shape.

## Focused replay

Run from `draft/build/server`.

```sh
cargo build --offline --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_frame_tree_e2e.py target/debug/llmlang-server
python3 -B tests/unified_frame_owner_e2e.py target/debug/llmlang-server
cargo test --offline --locked --features unified-conformance --lib -- completion:: completion_protocol:: native::scheduling:: record_mutation::evidence::
```

The tree test changes the selected leaf release in an ordinary workspace,
removes the superseded implementation in that transaction and commits.
File and SQLite recover VersionHash
`dd4aa80bc1b8b8e212398fbceb97099fe060c9c396a6c92abc5f6a7fff6ab866`
from a fresh Git checkout. All three leaf occurrences must identify the
replacement. A forged path from `base.first` to `base.right` with recomputed
receipt integrity forces one fresh check out of 40 after restart.
A build expecting the former leaf provider must fail.

The unmodified Linux library is exercised at O0 and O3. A separate traced
recompilation checks entry values and order for each of the seven paths
in the linked report. Each path releases the root, then `base`,
`base.first`, `left` and `right` exactly once. That gives 35 releases per
store and optimization level. Negative controls include projecting either
sibling, aliasing or moving twice, explicit disposal, missing or too broad
leaf effects, a blocking public bound and an unclassified release helper.

Native observations are **UNCHECKED**. Hosted primitive boundaries remain
**ASSUMED**. This covers complete values in the local stackless pair only.
The error path is a driver return. T07b remains partial for throwing
workers, partial ownership, multiple independent owners, foreign resources,
callbacks and stackful or cross-executor capture.

## Mixed control and owner

The existing mixed signature takes a borrowed `TaskCancelRef` in frame
slot 0 and one complete owned value in slot 1. The driver's parameter 0
moves into slot 1 at cold construction. The driver keeps the cancellation
control alive until the pair settles or refuses admission. The worker may
use the borrow after yielding. The borrow is never a second release target.
This uses the existing typed projection, ownership ledger, selected worker
check and cleanup lowering unchanged.

Run the following in `draft/build/server` to exercise this combination.

```sh
python3 -B tests/unified_frame_tree_e2e.py target/debug/llmlang-server --mixed
```

The normal path yields and then requests cancellation of a separate local
control. Its success value distinguishes a fresh request from a failed
one. The peer-cancel path enters the same worker but cancels it while
parked. Self-request cases instead borrow the submitting slot's control.
The other paths cover pre-cancel, non-admission and driver failure before
capture. No borrow is acquired on that last path. A forged receipt
reclassifies a detached borrow as retained, with its integrity hash
recomputed. Reopening must reconstruct that check while reusing the other
39. The fixture also checks a forward reference, a mutable borrow, reversed
arguments, owner aliasing, repeated transfer and reuse of a moved token.
This adds evidence for the existing shared control only. No constructor
ordering change applies to the complete owner.

The mixed fixture recovered the same VersionHash on File and SQLite,
`5d38a5f616bc277e1d91604135d480691c5b1b49075e440612c1135681fdb794`.
The hosted **ASSUMED** and native **UNCHECKED** boundaries above apply.
