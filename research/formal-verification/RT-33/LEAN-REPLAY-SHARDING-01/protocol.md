# LEAN-REPLAY-SHARDING-01

RT-33, smt-07-12-proof-checker c3, remaining replay limitation only.
Research base ec5f665bd3f86b253d9b70ee72a31c0c381832dc on #1098.
Preserve the [earlier result](../LRAT-PARSER-CORRESPONDENCE-01/REPORT.md)
and [its exact inputs](../LRAT-PARSER-CORRESPONDENCE-01/raw.json.gz).
No policy change, external contact, logical relaxation or production claim.

## Questions and fixed decisions

Does the released checker fail for multiple targets when its constituent
modules pass with identical artifacts? Is this sensitive to target order,
parallel dispatch, region release or stack settings? Can one replay the
entire Main closure and reproduce the per-module checks under isolation?
Any absent module, changed expected hash, missing declaration, changed
axiom report or unchecked final theorem invalidates a coverage claim.
A signal, timeout or unrecognized mode cannot count as success.

Pin Linux x86-64 Lean 4.36.0 commit
611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9 from that receipt. Copy the
eight exact sources into a clean directory in order Ordered, Trace,
Strict, Wire, Dimacs, Guards, Bridge, Main. Recompile with warnings fatal,
match logs and generated C. Hash OLean artifacts before and after every
replay. Repeat the build separately and compare. Inventory the Main
import graph, library object hashes, declaration counts, unsafe and
partial exclusions, theorem names and all 25 printed axiom checks.
Keep any disagreement visible. Lean.Replay omits unsafe and partial
constants and compares generated constructors and recursors separately.

1. Run leanchecker -v on the complete list, reversed list and complete
   list with LEAN_NUM_THREADS=1, LEAN_STACK_SIZE_KB=65536 and 64 MiB
   stack. Run one process per target in order. Find the first failing
   prefix by ascending size starting at two. Repeat that prefix and its
   reverse. If a pair signals, both constituent singletons must pass to
   claim cardinal minimality among these inputs. Otherwise report only
   a prefix boundary. Probe a tiny fresh two-module dependency and
   independent pair as controls, with both orders and singletons.
2. Use separate leanchecker --fresh Main to replay from the empty kernel
   and the release's lean4lean on the eight individual imports plus
   --fresh Main where supported. Preserve exact outputs and qualify the
   independence of the checker, loader and libraries. Distinguished
   fallback requires eight successful exact-target checks plus independent
   closure accounting. Do not substitute the imported environment for a
   successful empty-environment check.
3. In disposable code generated from the release's LeanChecker.lean,
   compare serial and task dispatch, with and without explicit
   env.freeRegions, on the boundary and full cohort. Keep the identical
   replay call. Record ordered stage markers for load, import, replay
   and cleanup. No-release probes are single-use short-lived diagnostic
   processes. Instrumentation is not the release. Do not infer a specific
   memory fault or universal safety from correlations.
4. Alter source, remove an imported object, introduce an extra axiom
   and substitute a trivial theorem for the final decoder_history.
   Require each altered set to fail identity or coverage. Show separately
   whether the compiler or replay itself catches it. Reject a missing
   shard and changed dependency record in the receipt audit.

```mermaid
flowchart LR
  A[Archived sources] --> B[Two clean builds]
  B --> C[Combined and prefix runs]
  B --> D[Eight isolated targets]
  B --> E[Fresh Main closure]
  B --> F[Alternate checker]
  C --> G[Instrumented dispatch and release]
```

Use direct child wait status, signal, stdout, stderr, elapsed time,
wait4 peak RSS, task sampling, stack limits and Linux cgroup events.
Do not infer OOM from an exit number. Disable core dumps. Run children
sequentially with a 90 s ceiling each, 240 s for fresh closure replay,
sampled 6 GiB RSS guard per child, 1800 s overall. No performance
extrapolation. Preserve unsuccessful observations, register any changed
trials before repeat. Publish protocol and executable before measurement
on the isolated remote branch and verify its SHA. Report the smallest
observed reproduction, unsupported coverage and next discriminating test.
