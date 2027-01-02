# Durable F32 verification across daemon and solver changes

- **Registry study ID** `backend-claim-correspondence`, criterion c4.
- **Experiment** `F32-VERIFIER-CATALOG-RESTART-01`.
- **Baseline** `b7613b228c28ca207c9b0a1570a987d4fd9a68c7`.
- **Preregistration** `c5b23bdb` and `42502f63`. [Frozen protocol](F32-VERIFIER-CATALOG-RESTART-01/protocol.json)
- **Status** Measured for the exact F32 role, two ordinary stores and two verifier builds. Broader production invalidation remains open.
- **Evidence** Ordinary authenticated Toolchain preview and publication, persisted local receipt observations and exact comparison against fresh scopes.

## Problem and design

The [same-version verifier-artifact study](RT-33-F32-VERIFIER-ARTIFACT-REUSE.md)
showed that changing the Z3 binary on a running daemon triggers
fresh ordinary verification even when the reported version
stays the same. It left persistence across process restart
unmeasured. A process-local memo can exhibit the same hit and
miss pattern as a correctly persisted receipt until the process
is replaced. A durable cache also needs to avoid treating a
prior solver's verdict as evidence from a different artifact.

The [runner](F32-VERIFIER-CATALOG-RESTART-01/check.py) keeps the
same stored `(value: F32) -> F32` identity body and the public
and provided claim `bits(result) == bits(value)`. The body
returns its input bit-for-bit by the fixture's definition. This
includes signed zero and every represented NaN payload. The
runner checks both ordinary obligations, their exact
implementation, contract and verification-context identities,
verified status, production reuse flags and solver start
counts. It compares the same subjects against the earlier
independently checked assertions and fresh invocations in new
catalogs. No new assertion transcript is inferred on a request
that starts zero solver checks.

```mermaid
flowchart LR
    S["Same stored F32 subject and exact role identities"] --> P["Ordinary preview"]
    A["Pinned solver A"] --> V["Configured path"]
    B["Same-version distinct solver B"] --> V
    V --> P
    J["Durable JSON or SQLite workspace"] --> P
    R["Separate daemon at each restart"] --> P
    P --> D["Check reused roles, direct starts and receipt counts"]
    F["Fresh isolated A and B catalogs"] --> D
```

A dedicated test keeps the configured path name, full
environment and temporary authentication value fixed across its
normal authenticated server launches. The actual executable is
selected through the same symbolic link. The second test uses
the normal daemon manager, which allocates a new ephemeral
credential each time; it verifies that process and credential
both changed without retaining them. The source of the cache
includes the current process environment in the floating
receipt scope. A routine authentication change could therefore
explain an apparent persistence miss if it affected that
environment. The runner observes both conditions on JSON and
SQLite and reads the receipt directory without modifying it.
No production cache data is involved.

## Results

Each row below occurred once per store in each of two runs.
The archived [raw ledger](F32-VERIFIER-CATALOG-RESTART-01/evidence.json)
preserves both stores and all role identities. There are seven
separate matched-environment daemons and two separate managed
daemons per store per run. The same-process controls are
additional requests on their associated launch.

| Matched environment | Direct checks | Reused roles / 2 | Receipt files before → after |
| --- | ---: | ---: | ---: |
| Initial A | 5 | 0 | 0 → 2 |
| Same-process A | 0 | 2 | 2 → 2 |
| Restart with A | 0 | 2 | 2 → 2 |
| First restart with B | 5 | 0 | 2 → 4 |
| Second restart with B | 0 | 2 | 4 → 4 |
| Restart and return to A | 0 | 2 | 4 → 4 |
| Isolated fresh A | 5 | 0 | 0 → 2 |
| Isolated fresh B | 5 | 0 | 0 → 2 |

Both stores published through ordinary `commit_workspace` after
returning to A. The first B requests matched their fresh
counterparts in direct checks and both exact proof roles. The
cache retained evidence for both binaries. Counting positive
files separately from verification role identities distinguishes
durable reuse without assuming a remote evidence package was
accepted.

Under the ordinary manager, initial A likewise ran five checks.
The repeat before restart, the first request after restart, and
its repeat all reused both roles without calling the solver.
The authentication value did change at restart. This is
consistent with the server removing it from the process
environment before serving requests. The manager control rules
out a dependency on that particular launch credential in the
tested path. It does not vary generic inherited settings.
[Server startup](../../../draft/src/server/http.rs#L229) ·
[Floating receipt scope](../../../draft/src/server/floating_native.rs#L45)

| Criterion | Checked result | Remaining boundary |
| --- | --- | --- |
| c4, verifier change and reusable evidence | Distinct verified artifacts with the same reported version force fresh checks on the first B restart. Matching artifacts reuse exact verified roles after a separate daemon starts on both durable stores. Fresh A/B experience agrees on their corresponding initial checks. | This is one trusted-solver F32 profile, not independent certificate admission. Applicable renderer versions, other contracts and route-wide invalidation still require ordinary matched tests. |

## Reproduction and scope

Use CPython 3.12.14, the pinned Linux x86-64 LLMLang server, and
the same Debian Z3 4.13.3-1 and 4.13.3-1.1 executables as in
the prior experiment. The runner checks their binary digests,
reported versions, pinned fixture files and the unchanged
production source range. It compares the stable role IDs
against the archived fresh reference from the earlier exact
query study. The trust boundary includes the unchanged
Toolchain, local storage integrity and solver verdicts.
Independent fresh executions, process separation and archive
comparison check different parts of the result. Receipt files,
authentication values and endpoint details remain private to
the disposable runs.

```sh
study=research/formal-verification/RT-33/F32-VERIFIER-CATALOG-RESTART-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    "$Z3_SOLVER_A" "$Z3_SOLVER_B" > "$out/$seed.json" || exit 1
  cmp "$out/$seed.json" "$study/evidence.json" || exit 1
done
```

The two runs produce the same categorical ledger. Direct checks
and file counts are discrete observations, so the table conveys
them without a latency plot. The experimental code issues
ordinary requests against isolated catalogs. No verification
or publication rule changes. Applicable renderer-version
invalidation remains an independent open test under the
[production correspondence criterion](../../research-management/registry/stage-1.json).
Mermaid links and the measured path were reviewed locally.
Hosted rendering and human review remain unmeasured.
