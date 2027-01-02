# U135 proof-bearing checkpoint baseline

**Partial engineering evidence only** for plan-adr row 135, unified-spg-scale
c1, on 50671aae5615bd80af067419c2546ba82904aa4e. The largest incremental
wall cost was first verification. For N=100 the median paired increase
was 1,788.777 ms. Migration added 347.887 ms and had the highest absolute
Rust heap peak, 21,050.973 KiB in the proof arm. Keep U135 open.

[All stage medians, ranges and paired differences](observations.md) come
from [raw records](raw.json.gz), SHA-256
`821a408946df3168dd7f3cccf27caf028dc74157e52b4d95d6c45e6687ac6408`.
Three matched pairs per size, one host, 45.080 s collection including
controls. The [protocol](protocol.md) was pushed at
b9a0962dcd6ec5a2de226f0194c05bc0e0a490b6 on the isolated branch.
Cargo emitted additional executable targets in two prebuild attempts.
After fixing target selection, the [stopped literal arm](stopped.json.gz)
at cb457dffded193a3b3e23f280d881413bf4a2edd took 0.176 s and exposed
a fourth journal event. We required that event, published the correction
at e1362d38f54ee3554ff44cc92845a125eb843ab5 and restarted all pairs.
No workload or cutoff changed. The older helper discovery study remains
[blocked](../proof-workload-control-blocked.md).

## Subject and independent checks

Each pair compares fresh JSON server state at seed zero, with N distinct
I64 constant-return functions f0 through f(N−1), one unused I64 argument
each, and parameterless main returning −1. The only treatment is one shared
ensures rule `result >= -1` instead of no rules. No imports, call edges,
requires rules, primitive assumptions or external providers. The identity
of every submitted body, public and provided contract, domain probe,
procedure, Boogie source digest, tool receipt, mapping bytes, migrated
obligation, verification context and run is in the raw proof rows.
Boogie 3.5.5.0 and Z3 4.13.3 are trusted backend results here.
For these bodies an independent semantic check needs only the exhaustive
literal roster and comparison to −1. Each literal satisfies the rule for
every argument and the identical public contract refines itself.

```mermaid
flowchart LR
  A[Fresh workspace] --> V[Verify twice at revision 1]
  V --> C[Commit] --> M[Offline migration]
  M --> S[Repeat library stages on converted package]
  M --> P[Saved bytes and mapping]
  P --> I[Separate Rust package audit]
  V --> J[Join checks and exact mapped identities]
  I --> J
```

The independent process reloads the original converted bytes, rederives
VersionHash and checks exact identities and one VERIFIED body obligation
per function. The Python [replay](check.py) joins the actual audit to
the submission via [ensure_proof](../proof_workload.py). All 12 separate
audits passed. Each of six proof arms verified 11 or 101 bodies and
refinements, with both domains inhabited. Only body checks become migrated
obligations. All six replay mutations were rejected. The replay trusts
the Rust audit and generated query digest. It cannot independently certify
the solver or reconstruct the VIR from retained bytes.

## Costs and scope

First and repeat verification use identical requests. Commit and offline
migration each run once per arm. The suffix 2 on library stages means a
second operation on identical content, using a fresh publication path.
No OS cache flush. Each build and rebuild checks all rows. Graph admission
includes validation. Closure independently validates the stamped selection.
Hash covers only that projection. Publish saves a binary package. Resolve
loads it, selects the exact version and rehashes it, followed by untimed
full equality. These operations overlap in work and must not be summed
as a production pipeline. The declared entry reaches only itself, hence
one selected implementation and stable version across N within treatment.

For N=100 the following journal counts held in all three proof arms.
Counts are hits / misses, scoped to requests. The final event comes from
the verify backend inside migration.

| Request | Generation | Verdicts | Median ms |
|---|---:|---:|---:|
| First verify | 4 / 102 | 0 / 101 | 1806.092 |
| Repeat verify | 5 / 0 | 101 / 0 | 208.227 |
| Commit | 5 / 0 | 101 / 0 | 265.430 |
| Migration (build_verification) | 1 / 102 | 101 / 0 | 651.310 |

Literal verdict lookups were zero throughout. The 11-body proof arms
already cost 181.847 ms on repeat. A verdict hit still requires the
[tool probes, fingerprint and receipt restoration](https://github.com/aivibeflow/LLMLang/blob/50671aae5615bd80af067419c2546ba82904aa4e/draft/src/server/boogie_verify.rs).
[Migration](https://github.com/aivibeflow/LLMLang/blob/50671aae5615bd80af067419c2546ba82904aa4e/draft/src/server/migration.rs) generates a new
plan and checks mapped identities and verification history. Time these
components separately before optimizing. Hit counts alone cannot assign
the residual duration. Repeated verification retains earlier reports,
and measured peaks include retained test data, including the first
proof projection. The proof workload generates and stores checks and
101 runs versus zero at N=100, so time and heap changes include evidence
handling. Median process high-water RSS at N=100 was 50,668 KiB proof
and 35,100 KiB literal. The stage meter tracks successful live Rust
allocation requests including realloc size changes with atomic counters.
It excludes allocator slack, foreign memory, helper processes and stacks.
The 1 MiB held-allocation control passed in every arm. Instrumentation
adds work. No per-stage RSS or uninstrumented speed claim follows.

**Rebuild anomaly.** The extra peak rose by exactly 1,310,720 bytes on
the first proof rebuild and the second literal rebuild relative to the
other rebuild in each arm. This explains both >15× growth flags.
A separately [registered trace](allocation.md) at
a772c4b88ce7673a6d00d1975d173a31835b3e12 found the same
[allocation stack](trace.json) in both audited arms. Index insertion
validates named text, whose scalar replay parses tokens. The locked
proc-macro2 1.0.107 fallback get_cursor adds a file to the thread-local
source map and its vector grows. The capacity step shifts between calls.
[FunctionIndex](https://github.com/aivibeflow/LLMLang/blob/a772c4b88ce7673a6d00d1975d173a31835b3e12/draft/src/library/semantic_identity.rs)
also validates at from_row, insert and warning. Profile repeated named
text projection and source-map retention on long-lived threads before
changing any validation. A single traced allocation does not bound
lifetime growth or prove the absence of other rescans.

**Shape controls.** The independent single-run chain exercises whole
closures at 100, 1,000 and 5,000. At 5,000 rebuild took 278.921 ms,
VersionHash 12.684 ms and closure validation 35.453 ms. The separate
wide stamped test took 102.779 ms at 5,000 and rejected omitted bindings
and changed exports. The unchanged boundary test saved and reloaded
1,048,576 bytes, rejected 1,048,577 without staging residue and checked
7,820 vs 7,821 distinct contracts and 15,877 vs 15,878 functions sharing
one contract. This is a per-version uncompressed row limit.

## Reproduction and remaining gate

Check the saved records and reproduce the table offline from this directory.

```sh
python3 -B check.py raw.json.gz
python3 -B summary.py raw.json.gz | diff -u observations.md -
```

The historical [collection commands](https://github.com/aivibeflow/LLMLang/blob/c6d7b892bad421873cffcdde75791b8ec7bc23df/research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/checkpoint-50671aae/README.md#reproduction-and-remaining-gate)
use the migration fixture at the recorded revisions. The [measurement driver](https://github.com/aivibeflow/LLMLang/blob/e1362d38f54ee3554ff44cc92845a125eb843ab5/research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/checkpoint-50671aae/run.py)
ran at `e1362d38f54ee3554ff44cc92845a125eb843ab5` and the [allocation trace](https://github.com/aivibeflow/LLMLang/blob/a772c4b88ce7673a6d00d1975d173a31835b3e12/research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/checkpoint-50671aae/trace.py)
at `a772c4b88ce7673a6d00d1975d173a31835b3e12`. Both used the same draft sources.

The driver created an exclusive temporary Cargo integration target using
the pinned fixtures, [heap meter](https://github.com/aivibeflow/LLMLang/blob/e1362d38f54ee3554ff44cc92845a125eb843ab5/research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/checkpoint-50671aae/heap.rs) and [library stages](https://github.com/aivibeflow/LLMLang/blob/e1362d38f54ee3554ff44cc92845a125eb843ab5/research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/checkpoint-50671aae/surfaces.rs).
It removed that target after compilation and refused changed draft inputs.
The migration measurements describe that archived fixture. A future
comparison needs a released source and destination under
[ADR-079](../../../../../draft/adr/079-release-only-package-migration.md),
with both revisions pinned in a new protocol.
Also test large reachable proof graphs, long-lived allocation growth,
helper memory and actual provider resolution before general acceptance.
No production code, required CI gate, shared registry or plan was changed.
