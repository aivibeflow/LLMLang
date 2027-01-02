# Proof Obligation Benchmark — finite case and ordinary route index

The [Stage 1 corpus criterion](../../research-management/registry/stage-1.json) asks whether generated obligations and chosen routes agree with independently specified expectations. The [coverage matrix](COVERAGE-MATRIX.md) measures a different question, whether the finite development seeds exercise the intended labels and witnesses. This audit freezes all 40 exact seed IDs and the 13 ordinary Toolchain families named in the [preregistration](CASE-ROUTE-INDEX-01/preregister.json). It reruns the maintained finite smoke and independently checks decisive values and gate outcomes from exact archived runs.

## What the index counts

The exact 40-case roster and 108 abstract variant results cover 80 of 80 designated finite cells. Among those seeds, 13 have exact ordinary Toolchain route evidence in the frozen scope. The audit independently reconciles 2,656 stored native observations from those cases, along with selected raw or source-confirmed faults and unsupported routes. This total counts one selected archived run per case. It counts native histories at their delivered-prefix granularity for POB-017, direct ABI calls for POB-021, and exact array entries for the other archived observations. It excludes additional reported POB-021 round-trip calls and does not sum multiple replays of the same execution design.

```mermaid
flowchart LR
    S[40 fixed seed definitions] --> F[108 finite variant outcomes]
    S --> R[13 exact ordinary authored families]
    R --> P[Submitted obligation and gate receipts]
    R --> X[Archived native observations]
    P --> A[Independent scoped comparison]
    X --> A
    S --> U[27 without exact audited ordinary route in the frozen slice]
    A --> B[Keep separate model and backend claims]
```

The [machine index](CASE-ROUTE-INDEX-01/coverage.json) records every ID, revision, scope, case hash, finite verdict and first witness. Each reviewed ordinary route also records exact report and receipt hashes and the result of its independent check. A missing ordinary entry means there is no exact audited receipt for that fixed seed within this documented slice. Similar requirements in another corpus, generated transition families, and standalone proof exercises can inform a candidate. They do not establish that its exact ordinary body and required contract were selected.

## Exact ordinary observations reviewed

| Fixed case | Decisive independent outcome | Route boundary |
| --- | --- | --- |
| [007 transfer](POB-007-TRANSFER-COMPOSITION.md) | 640 packed returns agree with the reference and the weakened frame arm. Independent expectations give 48 rollback and 80 frame differences. | Ordinary Boogie and native routes. Separate Why3 queries hash to six UNSAT and two SAT observations, and a separately pinned Lean model supplies finite laws. The finance-only publication omits the frame. |
| [009 progress](POB009-BOUNDED-PROGRESS.md) | 28 stored outputs reproduce the earliest service event. Each of two mutations changes all six admitted schedules. | Ordinary scalar supplied-schedule proof with bounded progress. Wider or actual scheduling remains open. |
| [010 reassociation](POB010-ARITHMETIC-ROUTING.md) | 500 exact sums agree. Inner subtraction differs on 100 triples. | Ordinary checked I64 arithmetic over overflow-free inputs. |
| [012 checked addition](POB012-FOUR-BIT-ROUTING.md) | 512 outputs agree, with 64 overflow pairs per mode. The wrapped return fails strong publication. | I64 encoding of the four-bit bound and overflow tag. |
| [013 non-vacuity](TOOLCHAIN-ROUTING.md) | Seven outputs exactly admit 0, 1 and 2. Empty admission loses those three points and the archived confirmed witness is in that set. | Ordinary scalar predicate. |
| [014 option](POB014-OPTION-ROUTING.md) | Twenty-four outputs distinguish present zero from absence. The typed and scalar positives agree on the finite representations. | Scalar proof admitted. Typed Option and typed fault claims are unsupported; their native runs use plain contracts. |
| [015 rational division](POB015-DEFINED-DIVISION.md) | 200 encoded outcomes reproduce exact rational reduction and the distinct undefined tag. All five zero denominators distinguish the fault. | Ordinary scalar proof and native. Typed Option claim unsupported and the error tag is an application result. |
| [016 call guard](POB016-CALL-PRECONDITION.md) | Both ordinary guarded forms supply the magnitude. The raw alternative violates the exact bound for −2 and −1 despite equal results in all 30 native observations. | Call precondition proof distinguishes behavior that an output-only check misses. |
| [017 retries](POB017-DURABLE-RETRY.md) | 588 deliveries reconstruct storage and retained first replies independently. The negative changes 26 final histories and 54 prefixes per mode. | Ordinary verified pure step plus separately staged real SQLite commit and reopen. |
| [018 rounding](POB018-NEAREST-EVEN.md) | Thirty native outputs match exact nearest-even half rounding. Four ties distinguish the away-from-zero control. | Integer-encoded halves and exact Boogie arithmetic. No IEEE operation in the candidate. |
| [019 exact mass](POB019-EXACT-MASS.md) | Ten native values and exact weights reproduce the two half-mass results. The biased tally gives 1/4; a changed input measure gives 3/4 without changing the map. | Four real call occurrences plus a finite assumed measure. No runtime random-source claim. |
| [021 wire default](POB021-WIRE-DEFAULT.md) | Eight encoded envelopes per reader at each level preserve the age/presence distinction. Across 80 direct calls, only genuine absence defaults; the blocked truthiness body changes both explicit-false records. | Exact authored versioned binding, application encoding and byte comparison. No built-in migration route. |
| [024 dropped bound](TOOLCHAIN-ROUTING.md) | Seven source-equivalent results reproduce the bound and show that omitted upper constraint admits 3 and 4. | Scalar translation proof. Separate partial foreign and unsupported required cases retain their recorded ordinary dispositions. |

Recorded backend status, fresh analysis and source confirmation have different roles. This audit checks exact captured files against their archived identities and independently recomputes finite behavior. It does not launch the old solver, compiler, Lean kernel, native executables or storage fixtures again. The ordinary Boogie results and the added Why3/SMT return statuses are historical observations whose scope remains tied to their submitted input. A verified no-obligation build, exact artifact digest, or equal numerical result does not supply the missing strong claim.

## Remaining exact case work

At the frozen scope the index does not have an audited ordinary route for POB-001–006, 008, 011, 020, 022, 023 or 025–040. The [later POB-008 FIFO publication](POB008-SEQUENTIAL-FIFO.md) is outside this preregistered cohort. The 27 figure describes the frozen scope rather than a current absence count. POB-023 is also outside the named fresh audit roster.

Several bounded gaps can use different existing implementation paths. POB-025 can test a guarded dependent index through actual owned storage, preserving refusal at the range boundary. POB-026 and POB-027 can compare the declared conditional admission boundary against native arithmetic. POB-033 can join an actual staged durable journal and a typed ordinary transition. The queue and acquisition families need matching histories and exact ownership observations before nearby implementations can fill their rows. A single scalar projection supplies neither a native memory model nor a second independently qualified backend.

The full criterion remains open. The 13 studied paths predominantly exercise the ordinary scalar verifier and do not cover the other fixed cases or all native, Lean, SMT and TLA+ route families. The corresponding [coverage and review protocol](COVERAGE-AND-REVIEW.md) requires distinct evidence for unsupported, stale and incomplete cases and an independent scope review. The current index is a fixed baseline for directing that work.

## Reproduce

Use Git and CPython 3.12.14 with the baseline tree and preregistered Git blobs available. The scope uses 5577e0c4 and the recorded exact producer blobs for POB-007, POB-017 and POB-021. The [runner](CASE-ROUTE-INDEX-01/check.py) hashes the chosen original blobs, verifies the finite smoke inputs and recomputes the ordinary observations and bounds. Hash seeds 37 and 91 yield identical machine-readable coverage. The diagram and table distinguish the routes and evidence boundaries without a timing chart.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/CASE-ROUTE-INDEX-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" > /tmp/llmlang-pob-route-index.json
cmp "$study/coverage.json" /tmp/llmlang-pob-route-index.json
```
