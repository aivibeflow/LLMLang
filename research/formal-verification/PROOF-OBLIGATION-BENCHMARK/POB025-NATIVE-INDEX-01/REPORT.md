# POB-025 signed index diagnostics in ordinary workspace verification

**POB025-NATIVE-INDEX-01 · [contract-corpus-routing/c3](../../../research-management/registry/stage-1.json) · Partial, open.**

Ordinary MCP verification generated both bounded checks on all three
original typed bodies. The shifted body failed bounds at every last
position and selection at every admitted position. **All three workspaces
remained UNSUPPORTED and all three commits returned VerificationFailed.**
This establishes diagnostic generation in the server. It grants no
verification credit, release authority or change to ADR-082 or ADR-083.

## Observation and independent comparison

The [earlier roster](../C3-FULL-ROSTER-01/REPORT.md) reported unsupported
roles without a signed-index check. The [protocol](protocol.md) fixes
the exact grammar and original [typed subjects](../POB-025-TYPED-INDEX-WITNESSES-01/bodies.json).
The [MCP observations](raw/observations.jsonl) preserve one line per
workspace in the order below. Each includes SPG readback, identities,
revision, request scope, verification and commit response. The contract
hash is b21f23616d79acb9fb155cf022de56251280c853b6eb237bc1d473e70e5f19b8
for all three distinct implementations.

|Input expression|O1 computed in range|O2 requested slot and packed value|Redirects|
|---|---:|---:|---:|
|Request|6/6|6/6|0|
|Length minus remaining distance|6/6|6/6|0|
|Request plus one|3/6|0/6|3|

The six coordinates are all valid signed requests for lengths 1, 2
and 3. Length zero has no admitted request. The [server](../../../../draft/src/server/bounded_index.rs)
checks the signed term before the guard. A physical-load check alone
would miss each redirected case. For length 2 and request 0, the shifted
body instead loads slot 1. Even equal byte values cannot conceal the
256 difference in the slot component.

~~~mermaid
flowchart TD
 A[Six admitted requests in shifted body] --> B[Three last positions]
 A --> C[Three interior positions]
 B --> D[O1 fails before redirect to minus two]
 C --> E[O1 holds but slot differs]
 D --> F[O2 fails on all six]
 E --> F
 F --> G[Diagnostic only, commit blocked]
~~~

The [independent checker](check.py) used fixed case semantics and
enumerated byte values separately from the Rust interval argument.
It checked all 256 possible values for a shared slot or redirect and
65,536 combinations per distinct valid slot pair. These are finite
arithmetic comparisons, not native executions of all arrays. It checked
the dependency on O1, the exact ordered case data, source, contract
rules, revision, matching reports and two unsupported roles. Each preview
had two distinct run IDs and an empty formal checks list. History IDs
do not establish a proof. All [eight controls](raw/controls.txt) were
rejected, including corruptions applied to both report copies. The
checker trusts local SPG resolution and the pinned source-to-expression
mapping. It does not prove the recognizer sound or authenticate MCP.

## Build and chronology

The [published protocol](https://github.com/aivibeflow/LLMLang/commit/6e804d904d3be33c64c147e3997d6138d87a9bec)
matched the clean checkout and PR 1102 head at initial lookup, tree
309ce09b53e82bfd512c43042dedd9f84831b830. Before building, a second
tip-equality preflight stopped because the ref advanced. Git confirmed
97056d422c7b759425058a0907f09fff661ffca4 was the direct child. The
checkout remained on the exact registered parent. No build or observation
had started and no protocol changed.

The [run record](raw/run.json) pins the server tree, dependency trees,
lockfile, compiler versions, input library hashes and Cargo fingerprints.
The integrated source includes both native shared-action caching and
Boolean sessions. Both server crates were freshly compiled from that tree.
The earlier development binary was excluded. [Compiler commands](raw/build.jsonl)
record the direct artifacts selected using Cargo fingerprints, Rust 1.85.1,
edition 2021 and debuginfo=0. The dependency checkout had later local
manifest edits. Comparison used its original committed fb97a395b462bfdd9d4d3190f12c917c68503634
manifests, lockfile, SPG source and build tree, all identical to the
registered counterparts. All 16 external direct versions in dep-info
matched the lockfile. The read-only libraries were hashed before building
and checked against the relink inputs afterwards. This trusts the local
Cargo artifacts and does not reconstruct every transitive dependency.
The resulting server SHA-256 was
26386a1a34fa20943ead53cfdc385a60474161482768effb70f35cafa3886869.

One build, one three-workspace series and one checker invocation exited
zero. Preparation through artifact verification took 146.131 s of
1,800 s, including 135.662 s compiling and linking. This excludes
initial checkout, tip reconciliation and reporting. The series took
4.915 s of 180 s and the checker 0.648 s of 60 s. The [compiler log](raw/relink.stderr.gz)
retains seven dead-code warnings. [Probe stderr](raw/probe.stderr) and
[checker stderr](raw/check.stderr) were empty. No trial was repeated.

For separate reproduction follow the [registered commands](protocol.md#reproduction-and-stopping)
with a matching debug dependency target and fresh directory. The exact
recorded invocation paths are in the run record. To check preserved
file digests and extract case counts without rerunning the series use
the following from the repository root with the protocol commit available.

~~~sh
python3 -B research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-NATIVE-INDEX-01/raw/audit.py
~~~

## Remaining decision

The benchmark asks for generated obligations and route comparison.
The bounded diagnostic lives inside a refusal and has no admissible
proof object. A supported route must independently validate typed
source correspondence, signed arithmetic, load semantics, dependent
result and public refinement before any positive admission. Test a
changed slot, redirect and stale dependency against that checker while
retaining the shifted refusal. POB-006 still needs its separate live-owner
release check on the inner lexical exit. Neither global coverage nor
matrix-wide regression was measured here.
