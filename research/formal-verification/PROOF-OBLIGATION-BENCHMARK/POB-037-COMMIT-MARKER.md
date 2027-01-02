# POB-037 — Prepared and atomically published state after process exit

**Registry study ID:** `contract-corpus-routing`, c3

**Research item:** POB-037 / `POB-037-COMMIT-MARKER`

**Status:** Completed for the exact process cuts and ordinary packed-value projections. The broader criterion remains open.

**Baseline:** `cb892961ffb18600f0ce3cfc7f08d733d96b3e1b`

**Evidence type:** Executable SQLite process exits, ordinary Toolchain, emitted Boogie and exact finite C ABI observations.

**Decision status:** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Problem and hypotheses

The [POB-037 case](cases/POB-037.json) distinguishes a committed update from a proposal that already survives a process exit. A recovery route can observe a valid commit marker and still return the wrong visible value if it reads the proposal too soon. O1 specifies the commit marker. O2 specifies the recovered value, using the marker to distinguish precommit and committed states. The [registered protocol](POB-037-COMMIT-MARKER/protocol.json) fixes the old values 0, 1 and 2, three restart cuts numbered 0 before prepare, 1 after prepare and 2 after the commit decision, and an independent admission flag.

The working SQLite fixture requests an atomic marker-and-value publication only when the flag is one. A false flag leaves that publication unavailable by design and marks the row outside the benchmark assumption. Both branches use the same sync configuration. The read-only prepared-value control is deliberately given only the marker contract for its positive publication. Its full-goal comparison asks whether an unchanged marker can conceal the incorrect recovery value.

## Prior art and alternatives

[POB-033](POB033-JOURNAL-RECOVERY.md) uses a separate undo record to roll back a value already changed. Here a prepared value remains separate from the committed value and recovery reads without performing a rollback. [POB-017](POB017-DURABLE-RETRY.md) checks duplicate request delivery and exact cached responses in a different SQLite workflow. This case introduces one request, a commit marker published alongside the current value and a read-only choice of what to recover at each cut.

The reference reads the published value directly. The alternative selects the final committed log entry, whose publication is part of the same transaction as the committed-state update. The control prefers a prepared value if present. It exercises an invalid interpretation of the toy storage schema using only the fixture's own files.

## Method and assumptions

The SQLite writer uses rollback journal mode and requests FULL synchronization. A bootstrap transaction stores the original value with marker zero and a baseline committed record. At cut 1 a separate complete transaction has written a prepared increment. At cut 2 in the admitted profile, one transaction changes the marker and visible value and inserts the incremented committed log entry. Each writer exits abruptly at the named boundary without connection cleanup. A separately launched read-only process reopens the file and records the committed row, proposal and log entries before interpreting the three recovery routes.

An ordinary LLMLang value function projects the marker and recovered value to `4 × marker + recovered`. The bound of three on the recovered value makes the fields independently decodable. Two strong variants carry the actual O1 and O2 predicates, and the prepared-value body is separately verified with the marker predicate alone and tested under the strong claim. The Boogie capture records the ordinary procedure and distinct provider body and public-refinement checks. One positive shared artifact exposes three C entry points. The independent audit reconstructs expected database rows, interprets the actual emitted arithmetic/control-flow fragment for the finite inputs and compares both with the C ABI results.

```mermaid
flowchart LR
    A["Core row: marker 0 and old value"] --> B["Separate prepared next value"]
    B --> C["One SQLite transaction publishes marker 1, next value and committed log"]
    A --> D["Read-only reopen at cut 0"]
    B --> E["Read-only reopen at cut 1"]
    C --> F["Read-only reopen at cut 2"]
    E --> G["Prepared-only control exposes next without publication"]
    D --> H["Compare direct value and committed-log recovery"]
    E --> H
    F --> H
    H --> K["Compare exact packed ABI and submitted Boogie"]
```

The scope records process exits after completed actions. A result from a fresh process does not establish behavior for power loss, failed storage, partial replication or shutdown during a database transaction.

**Fixture:** [SQLite processes](POB-037-COMMIT-MARKER/sqlite_fixture.py), [canonical projection bodies](POB-037-COMMIT-MARKER/bodies.json), [ordinary Toolchain runner](POB-037-COMMIT-MARKER/check.py) and [independent audit](POB-037-COMMIT-MARKER/audit.py).

**Tool versions:** CPython 3.12.14, SQLite from the CPython runtime, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3 in the pinned Linux x86-64 Toolchain environment. Exact SQLite version and tool digests appear in the raw receipt.

**Expected output:** Exit zero with 18 persisted cases, 54 native calls and one ordinary full-goal refusal. The seeded reruns retain the actual process observations and submitted proof inputs.

## Criteria and observations

| Scoped check | Falsifier | Observed result and evidence | Remaining work |
| --- | --- | --- | --- |
| Check O1 and O2 on every exact cut | A committed state appears before admitted publication, or the reference and committed-log recovery disagree. | After 18 writer exits and 18 fresh read-only reopens, the reference and committed-log routes agree with the independent row-and-log oracle. In the nine admitted histories, cuts 0 and 1 return the old value with marker zero. Cut 2 returns exactly one increment with marker one. The nine other histories are outside the assumption. | No in-flight SQLite commit cut, storage failure or crash of the operating system. |
| Detect the mismatch while retaining verified O1 | A missing marker still permits an advanced recovery value under the complete admitted claim. | The prepared-value observation exposes the increment at all three admitted cut-1 points while O1 holds. The marker-only ordinary claim verifies and publishes. Under the complete claim Boogie rejects body conformance with a source-confirmed witness `flag=1, prior=0, cut=1`, whose packed result is 1 instead of 0. Public refinement of the equal declarations still verifies. Required commit refuses. | The bounded projection is separate from verification of a storage implementation. |
| Compare ordinary positive obligations and exact native finite returns | Missing or swapped contract fields, a mismatched packed outcome, or inequal direct/log observations. | The reference and committed-log projections both pass complete normal verification and publish. The C artifact's 54 calls agree with persisted observations, including diagnostic probes outside the admitted scope. The audit checks actual provider and public procedures and interprets their submitted finite body paths. | Further route and recovery-protocol qualification remains open under c3. |

The [first raw receipt](POB-037-COMMIT-MARKER/evidence-37.json) and [second seeded receipt](POB-037-COMMIT-MARKER/evidence-91.json) include observed committed snapshots, all current recovery values, exact proof roles and native outcomes. The [audit ledger](POB-037-COMMIT-MARKER/audit.json) contains all 54 finite benchmark classifications and checks the captured Boogie projection against the storage observations. The table and flow diagram convey exact categorical counts without a timing plot.

## Limitations and decision boundary

O1 only fixes the marker inspection. Correct O2 also requires that recovery use published data, as the prepared-value counterexample illustrates. Atomicity is assumed at the selected SQLite operation boundary, and the observed process sequence follows that boundary rather than testing SQLite behavior inside it. The ordinary body and public checks concern the exact scalar projection. The native artifact is marked `unchecked` at build time after the ordinary package publication, and separate observations compare its results with SQLite. Neither checker results nor the local process cuts independently prove SQLite or physical durability. No protocol or verification gate changes follow.

## Reproduction and traceability

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-037-COMMIT-MARKER
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" "$out/wire-$seed" > "$out/$seed.json" || exit 1
  cmp "$study/evidence-$seed.json" "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$out/wire-$seed" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
```

The ledger reproduces the exact finite results and two [Boogie inputs](POB-037-COMMIT-MARKER/wire/). The diagram was checked against the actual process actions. Hosted Mermaid rendering remains unverified. The scoped observations extend the [stage 1 contract corpus record](../../research-management/registry/stage-1.json) and [the PLAN verification gate](../../../PLAN.md#review-and-verification-gates).
