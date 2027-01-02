# POB-031 — Conditional completion on exact recurring periods

- **Registry study:** `contract-corpus-routing` · c3
- **Experiment:** `POB-031-PERIODIC-PROGRESS`
- **Status:** Completed for the bounded case. Physical scheduler progress and the broader criterion remain open.
- **Outcome:** Ordinary cyclic step and first-service index published. Ignore-service and stalled-phase variants failed body conformance.
- **Baseline:** `341e984f3976185cbcd00f98bedc462025aeb7d9`, with maintained server source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type:** Ordinary exact scalar verification, independently interpreted submitted programs and finite native state observations
- **Updated:** 2026-12-20
- **Decision status:** Exploratory. The evidence gates and scheduler policy are unchanged.

## Problem and hypotheses

[POB-031](cases/POB-031.json) asks whether a continuously enabled request
is eventually completed when a fixed period of service choices repeats and
contains a service action. Its O1 concerns handling an eligible service
choice. Its O2 concerns conditional completion on the repeated period.
A finite relational proof for one step can establish local handling,
but composition also needs the phase transition to visit every declared
position. The [preregistered protocol](POB-031-PERIODIC-PROGRESS/protocol.json)
separately tests source-level handling and the phase necessary for the
temporal conclusion.

The first fault ignores every service action while advancing normally,
as in the seed. The second preserves handling at each supplied phase but
keeps the phase unchanged. A full wrong-body admission, a mismatch
between the submitted body and observed output, or a pending cycle for
the reference under its premise would falsify the scoped evidence. The
independent historical alternative finds the first enabled action without
stepping and supplies a cross-check for completion time.

## Prior art and alternatives

The [ordinary route census](CURRENT-ROUTE-CENSUS.md) records POB-031 as
finite or related evidence without an ordinary anchor. Its
[historical oracle](composed_oracles.py) evaluates 14 distinct periods,
including three with no service action outside the premise. The earlier
[POB-009](POB009-BOUNDED-PROGRESS.md) verifies a three-tick trace with a
stipulated first-two-ticks condition, and
[POB-023](POB-023-BOUNDED-COUNTDOWN-TRACE.md) compares bounded countdown
traces with a separate local scalar proof. POB-031 verifies the exact
phase and event relation and composes recurrence until the finite
state repeats. The distinct phase control would be invisible to an
observer of local handled and pending values alone.

## Formal model and assumptions

The initial state is `(phase,pending) = (0,1)`. A logical period has
length 1, 2 or 3 and binary service choices. Three scalar cells carry
the logical period as a prefix and pad it with arbitrary bits. The
state transition returns `4*next_phase + 2*handled + pending_after`.
The ordinary step contract constrains each valid phase, the exact
choice there and the pending bit. It describes the normal cyclic phase
advance and wrapping. It requires a service event and a cleared pending
bit exactly when both the current choice and pending are 1. The locator
returns the first service index plus one, with 0 indicating no service
within the period. The full transition relation includes all-idle
periods. Only the temporal claim imposes service in the period.

A lasso is a finite prefix followed by a repeated cycle. The independent
audit starts at the exact initial state, follows decoded transition
observations and stops after the first identical state recurs. With the
period fixed and supplied as input, equal phase and pending identify an
identical deterministic state. A cycle reached with pending 1 cannot
contain a completion. In the reference, phase advances once per step and
hence visits an enabled choice within a full traversal of every admitted
period. That unique completion clears pending. The other two variants
test the two pieces of this composition independently.

```mermaid
flowchart LR
    S["One fixed period; initially phase zero and pending"] --> T["Ordinary step observes current action and phase"]
    T --> E["Decode next phase, service and pending"]
    E --> R["Continue to exact repeated state"]
    S --> L["Ordinary first-service index"]
    L --> C["Compare completion position and recurrence"]
    R --> C
    C --> A["Admitted: service must occur"]
    C --> X["All-idle: outside temporal premise"]
```

The externally supplied sequence is part of the test hypothesis. Even an
ordinary proof that a function permits particular scheduling effects
would establish no assumption that a real scheduler performs them.
[ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md)

## Experiments and method

**Fixture:** [Seed](cases/POB-031.json), [preregistration](POB-031-PERIODIC-PROGRESS/protocol.json),
[canonical bodies](POB-031-PERIODIC-PROGRESS/bodies.json), ordinary
[runner](POB-031-PERIODIC-PROGRESS/check.py) and independent
[auditor](POB-031-PERIODIC-PROGRESS/audit.py). The runner binds kind,
canonical source, selected graph contract and corresponding publication
result. Pass-through wrappers preserve the exact submitted Boogie and Z3
material.
**Tool versions:** CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5.0 and
Z3 4.13.3 on Linux x86-64. Each receipt identifies exact tool and support
file bytes.
**Expected output:** Two ordinary admitted bodies, two source-confirmed
refusals and independently matching finite traces in O0 and O3.

The checker independently interprets each selected Boogie body after
matching its body-conformance and public-refinement identities. It
compares the emitted precondition across 6,400 diagnostic carrier
states and checks the exact guarantee on the admitted roster. Across
the four bodies there are 384 admitted body/state combinations.
The two verified snapshots are used directly when building the native
positive artifacts. The negative variants execute only as separately
published plain-contract subjects with exact body equality. Native rows
are cross-checked against the independently evaluated submitted bodies,
then composed to the first repeated state. The historical finite oracle
is replayed to cross-check the three original variants and the exclusion
of all-idle periods.

## Completion criteria and observations

| Scoped criterion | Observed outcome and independent check | Remaining work |
| --- | --- | --- |
| O1 · Normal service handling and scheduled phase transition | Reference verifies under the complete step contract, and the separately authored locator verifies its exact first-service relation. Both ordinary commits publish. Both faults were rejected under the reference step contract and the required commit withheld publication. | Applies to exact supplied binary schedule and scalar states. Physical service is outside the fixture. |
| O2 · Conditional completion on each admitted lasso | The exact returned state transition completes within one cycle on all 11 admitted periods. The verified locator independently agrees with the observed first-service time. Remaining cycles and all-idle outside-premise rows are retained in the [audit](POB-031-PERIODIC-PROGRESS/audit.json). | The recurrence is an independently checked finite composition over the ordinary behavioral proof and observed transitions. No ordinary temporal prover or host scheduler was exercised. |
| Controls · Separate service from advancement | Ignoring service preserves phase advance and fails handled and pending on exactly 24 of 96 legal carrier states. Stalling preserves both local service fields on every carrier state and fails phase identity on 80 of 96. The complete recurring interpretation distinguishes their effects. | No claim that either injected fault models an actual production scheduler. |

Each of the three recurrence variants has the same denominator of
14 logical periods, 11 admitted and three all-idle outside the premise.
The native input coverage is 24 padded periods, 96 carrier states and
68 distinct logical state/period pairs. All four bodies at both
optimizations yield 768 native observations per seed. O0 and O3 agree
on every decoded result. The independently recomputed outcomes are
identical across the two seeds.

| Candidate | Completed among 11 admitted periods | Recurrent pending among 11 admitted | Completed among three outside premise |
| --- | ---: | ---: | ---: |
| Reference | 11 | 0 | 0 |
| Ignore service | 0 | 11 | 0 |
| Stall phase | 7 | 4 | 0 |
| First-service locator | 11 | Outside scope of direct index | 0 |

### Negative results and exact witnesses

For period `[1,0,0]`, phase 0 and pending 1, ordinary source confirmation
records ignore-service returning `(next=1, handled=0, pending=1)`.
The full contract requires `(1,1,0)`. For period `[0,0]`, phase 0
and pending 1, the stalled-phase witness returns `(0,0,1)` against
required `(1,0,1)`. The latter is a local step-contract failure even
outside the temporal premise. A separate admitted lasso `[0,1]`
shows its progress effect: the reference completes on step 2, the ignore
variant recurs while pending across both phases, and the stall repeats
phase 0 while pending. All witness roles and artifact identities are
retained in the [raw receipts](POB-031-PERIODIC-PROGRESS/replay-37.json.gz).

## Limitations and decision boundary

The ordinary proof checks local scalar bodies. Completion follows for
all exact tested periods from deterministic state equality and a fixed
period premise. The experiment neither samples a host scheduler nor
proves the temporal property of an LLMLang task runtime. It reports
source-confirmed faults and native return values with separate roles.
A checked temporal or runtime correspondence claim needs an explicit
service assumption, a pinned scheduling implementation and evidence
that composes its transitions with the same abstract state relation.

## Draft impact and traceability

The result adds a conditional finite-progress anchor to
[Stage 1](../../research-management/registry/stage-1.json) under
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). It
supplies no scheduling guarantee for [ADR-053](../../../draft/adr/053-threads-coroutines-and-local-storage.md)
or [ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md).
The exact backend capture is evidence about the existing verification
route.

## Reproduction and quality-gate review

Run from the repository root in the pinned ordinary environment. The
[seed 37](POB-031-PERIODIC-PROGRESS/replay-37.json.gz) and
[seed 91](POB-031-PERIODIC-PROGRESS/replay-91.json.gz) receipts retain
the exact observed artifact identities. The
[archive](POB-031-PERIODIC-PROGRESS/wire) retains the exact captured
solver inputs. Compressed files preserve their original byte content.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-031-PERIODIC-PROGRESS
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/wire-$seed" > "$out/replay-$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/replay-$seed.json" "$out/wire-$seed" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
```

Q1–Q5 review covered finite scope and exact seed, separate obligation
and verdict pins, complete independent recurrence and emitted predicate
comparison, distinct failures and unadmitted periods, and limits on
runtime claims. Hosted Mermaid rendering and separate external review
were not performed.
