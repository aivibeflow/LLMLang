# Fixed heavy placement and edition readiness

## Decision for the owner

Keep the [existing build experiment](../build/server/README.md#experimental-pinned-countdown)
on hosted Linux x86-64. The next decision is whether to adopt
**fixed, preclassified pinned batches only** as an edition guarantee
after placement, lifetime and checkpoint coverage are demonstrated.
I recommend that scope first. Dynamic submission would additionally
need an explicit scoped pinned submission interface, a specified
owner of refused work, handles and outcome ownership, placement failure
and shutdown behavior. The current movable scope cannot express this
by changing the meaning of a `ComputationI64` argument.

- The callable profile is `2.5.8.1.1` with v15 table encoding.
  Under [ADR-038](../adr/038-composite-language-version.md) those
  revisions select syntax 2, core semantics 5, types 8, effects and
  execution 1, modules and packages 1. The separately supported
  `2.5.9.1.1` changes types to 9 for exact layouts and uses v16.
  It does not enable heavy placement. A private worker-count experiment
  alone needs no new language coordinate. [T16](../../plan-threads.md#t16-stage-cpu-heavy-stackful-scheduling)
  requires edition adoption and native evidence for a public profile.
- A guarantee changing only execution semantics would require a new
  `effects_execution` revision in an explicitly supported tuple.
  New scoped handles or callable restrictions would also require a
  reviewed type revision. Adopting [ADR-070](../adr/070-scheduling-effect-contracts.md)
  source clauses also requires syntax and repository support for the
  normalized scheduling rule. No revision or grammar is allocated here.
  A rotating handoff needs `coroutine_switch`. Account for clock calls,
  synchronization, waits and cleanup separately. The synchronous driver
  can block. No coroutine may block its thread. `effects(suspends)`
  alone supplies no negative scheduling guarantee.
- Retain existing manifests and historical identities. Re-author
  affected wrappers and contracts, rebind exact providers and recompute
  affected interface, contract and implementation hashes. Recompute
  selected roots and VersionHash where applicable, then revalidate
  dependent obligations, toolchain contexts and artifact inputs.
  A normalized bound changes the consuming contract identity. A
  build-only policy or quantum does not change the source ImplHash.
  Preserve the component registry digest if the ordered names stay fixed.

## Current route and change

The current wrapper is
`task_run_cancellable_fiber_pair_i64(TaskCancelRef, FiberEntryI64, TaskCancelRef, ComputationI64) -> Option<TaskPairOutcomeI64>`.
Only the selected direct closure in main reaches the checked copy.
The pinned launcher binds distinct controls, executes one heavy slot
and one ordinary peer on the same worker, and drains before returning.
A pause request retains the permit until saved handoff. Waiting retains
the admission place. Cleanup reacquires a permit before terminal release.
The ordinary peer has no heavy grant. The movable scope submission
wrappers accept stackless computations. The movable fiber pair uses
a separate worker transfer path. Neither the blocking adapter nor a
worker switch is a route to heavy placement.

The previous compiler counted one syntactic site in a two-iteration
`while` as one fixed launch. A File MCP publication on
`29f5be1ab2ab06677066125f9826038dec4899ca` built successfully and
returned zero after both launches. The opt-in transformation now refuses
the selected launch in repeating regions, including a while guard.
It does not prove trip counts. A loop known by the author to execute
only once must still move the selected launch outside the loop.
The check establishes single-site placement per main invocation,
without promising a launch on paths that return early. It leaves
unselected ordinary launches and the original provider untouched.

## Evidence

The mixed public fixture authors two pinned exports, a movable export
and an async peer. It verifies, commits, imports into a fresh store
and reopens on File and SQLite. Ordinary and uniform artifacts each
ran at O0 and O3 on both stores. The peer saw both ordinary loop
invocations complete before it ran. It observed the selected single
fiber unfinished only in the rotating build. All eight executions
matched. The 22 refusals cover repeated placement under each policy
and optimization, movable, async and missing targets, independent
runtime and C shared output. Refusals preserved existing artifact bytes.
The existing cancellation fixture added 12 successful executions and
six configuration refusals. All native results are UNCHECKED.

The [previous worker tests](implementation-071-pool-eligibility.md)
cover occupied workers, stale and duplicate acknowledgments and
cleanup. Six of those cases passed again at both O0 and O3 using the
same harness after confirming identical dispatcher, stack and policy
sources. Both stores
reopened the same original application
`afabcfa5cb0928fbb1b52a1616454b35d18a0adfa87e9e24afa263b06be4fad6`.
All 37 ASSUMED boundary rows including 79 calls were identical to the
previous checkpoint. The [ADR-040](../adr/040-native-primitive-contracts.md)
v3 source list excludes the placement pass, policy module and stack
assembly. Its unchanged digest
`sha256:eb137f61ca731bf145236cd9c6b3a87325f413c6c545b50ec0914333f9803360`
cannot attest to those files. Extending the source list requires a
new digest domain and replay tests. The server digest participates
in the scheduling context, which refreshed to
`5efdad40ba744b780c3bb3aeb09d1809a900809a1a4192cf22dd8fd2e7c5a43d`
on the tested build. Function projections were unchanged.

From `draft/build/server` on Linux x86-64 run

```sh
set -e
cargo test --locked --features unified-conformance --lib native::pinned_heavy_loop::tests
cargo build --locked --features unified-conformance --bin llmlang-server
export PYTHONPATH=tests:.
python3 -B tests/heavy_placement_e2e.py target/debug/llmlang-server
python3 -B tests/heavy_accounting_e2e.py target/debug/llmlang-server
```
