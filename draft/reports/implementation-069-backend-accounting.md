# CI backend accounting and mixed verification example

Based on `92e438caadf43474c302b647148eea010f7487c2`. The Required CI
workflow already downloads five server, four Linux syscall and one native
concurrency journal. Its existing CLI invocation picks up these optional
fields. The process-cases workflow invokes the same CLI separately.
The example below uses two local jobs and the production CLI. It does
not represent a rerun of those ten shards.

## Boundaries

* Public MCP cache_stats and the journal v1 base fields stay unchanged.
  Each completed workspace verification pass reports once, including
  failed proof and later rejected commit cases. Earlier errors can exit
  before a journal record. Independent backend verifications have their
  own build_verification records, including work triggered by imports.
  A build using existing evidence need not trigger a verification record.
* The optional backend object tracks work independently of the capped
  identity trace. Each scalar verification entering preparation sees an
  existing assembled input or attempts assembly, even if lowering or
  backend discovery later fails. Several inputs can occur per operation.
  Digest reuse is a request-local proof scope match. It confers no
  permission to reuse a proof. Generation lookups include disk restores,
  so disk and overall hit counts must never be added.
* The two version process counters cover the scalar verifier's version
  requests, counted after successful process spawn. Proof batches have
  independent request, spawn and bounded-response completion counts.
  Completion includes unsuccessful proofs and nonzero exit codes.
  A known batch request can fail before spawn. A started process can
  time out or fail to deliver a complete response. Boogie-controlled Z3
  activity is unobserved. The direct Z3 unit is one instrumented Solver
  check attempt, including counterexample checks, regardless of worker
  process reuse. Models and unsat-core retrieval are part of that check.
* A keyed Boogie function lookup restores all, some or none of its
  procedures. No-key cases are separate. Partial and full restores
  overlap verdict hits. Fresh procedure counts precede process launch
  and include input-domain probes. A procedure has no fixed conversion
  to a solver check. Diagnostic trace submissions are not spawn counters.
* Successful history admissions partition into package and local checked
  certificates and exact local verdicts. A local verdict also contributes
  to verdict hits. History rechecks may overlap the certificate evidence
  reported by checks. No unchecked package status is counted. A secondary
  receipt or certificate hit resolves a history miss. Remaining misses
  are eligible for further work without implying a solver start.
* The collector checks direct outcomes, batch bounds and history admission
  totals. Invalid optional backend detail loses only that breakdown. Old
  and missing records retain explicit coverage. Summary JSON preserves
  the per-job and per-operation splits. No journal data enters admission.
  With journalling off, the added counters have an inactive thread-local
  guard. They allocate no counter block and skip receipt scans, event
  construction and serialization. The lazy-scope test checks callbacks
  stay unexecuted. No claim of zero machine instructions is made.

## Reproduction

Use a fresh output directory and a Linux unified-conformance server with
the supported Boogie and Z3 installations. From the repository root run

```sh
out=$(mktemp -d)
for store in file sqlite
do
  python3 -B draft/build/server/tests/verification_ci_backend.py "$binary" "$out" "$store" || exit 1
  cat "$out/$store"/*/ci > "$out/$store.jsonl"
done
python3 -B tools/ci_cache_statistics.py \
  --job mixed/file="$out/file.jsonl" --job mixed/sqlite="$out/sqlite.jsonl" \
  --output "$out/summary.json"
python3 -B tools/test_ci_cache_statistics.py
```

The focused run passed 13 Python summary tests and 9 Rust tests filtered
by cache_stats, ci_trace, boogie_process, boogie_verify and verification_runs.
Each store recorded 24 verify, 8 commit and 2 independent backend operations.
The per-operation backend sums and per-job totals were checked against
the combined report. Of 68 records, 10 intentionally disabled identity
events. The remaining records dropped 140 events at the trace cap.

The scalar workload includes a selected provider and caller, calculator
preview, commit and restart. The Linux caller built with both bindings
without fresh solver work. The maintained builtin, syscalls and stdlib
imports exercised independent backend passes. The historical stdlib
certificate control used disposable workspace copies. Two certificates
rechecked per store, then corrupting both payloads brought direct Z3
checks from 21 to 23 and package hits from two to zero. Further controls
covered a changed promise, missing and replaced backend, damaged receipts,
a local verdict and a secondary hit. Partial receipts and incomplete
processes are covered by synthetic summary tests only.
## LLMLang verification cache

| CI suite | Operations | Direct Z3 checks | Package rows | Local rows | Certificates rechecked | Z3 checks avoided by history | By package rows | History hit rate | Package share of direct Z3 checks + history savings |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed/file | 34 | 55 | 2 | 1 | 2 | 3 | 2 | 3/41 (7.3%) | 2/58 (3.4%) |
| mixed/sqlite | 34 | 55 | 2 | 1 | 2 | 3 | 2 | 3/41 (7.3%) | 2/58 (3.4%) |
| Total | 68 | 110 | 4 | 2 | 4 | 6 | 4 | 6/82 (7.3%) | 4/116 (3.4%) |

Coverage includes recorded workspace verify and commit verification passes and independent backend verification during builds or imports. Direct Z3 checks exclude Boogie subprocesses. The history hit rate divides admissions by attempted history lookups. Missing journals are excluded.

### Diagnostic proof identities

Reporting operations 58, without trace (legacy or disabled) 10, invalid detail 0. Dropped events 140, unavailable identities 0.

| Route | Events | Keys | Repeated keys | Cross-job keys | Later events in same workspace | Of these, reported reuse |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| boogie_batch | 14 | 12 | 2 | 0 | 0 | 0 |
| boogie_receipt | 164 | 44 | 24 | 0 | 92 | 82 |
| boolean_certificate | 4 | 2 | 2 | 2 | 0 | 0 |
| sequence | 58 | 58 | 0 | 0 | 0 | 0 |
| z3 | 86 | 20 | 20 | 20 | 0 | 0 |

Repeats describe observed inputs only. Admission requires applicable proof evidence. The JSON breakdown separates declared cold and negative controls, decisions and outcomes.

Boogie batches started (separate from direct Z3): 22 across 68/68 recorded operations with batch counters.

### Cache lookup coverage

Generation hits 342/564 (60.6%), including disk restores. Disk hits 48/228 (21.1%) across 68/68 operations. Verdict hits 134/406 (33.0%). Each denominator is hits plus misses for that lookup family.
Reported certificates generated 4, replayed 4. Certificate evidence may overlap history rechecks. A recheck alone is never a verdict hit.

Backend detail covers 68/68 recorded operations (0 invalid backend details, 0 invalid disk details).

### Backend detail for covered operations

| Measurement | Count or hit rate |
| --- | --- |
| Scalar preparation hits / attempts | 38/64 (59.4%) |
| Missing scalar backend before version probes | 4 |
| Version processes started by scalar verification, Boogie / Z3 | 50 / 60 |
| Boogie version observations reused | 10 |
| Proof scope digest hits / attempts | 10/60 (16.7%) |
| Full receipt hits / attempted function lookups | 110/272 (40.4%) |
| Partial receipts / misses / functions without key | 0 / 162 / 0 |
| Restored / fresh scalar procedures | 220 / 324 |
| Requested proof batches, scalar / dependency refinement | 22 / 0 |
| Proof processes started / completed | 22 / 22 |
| Unstarted / started without completion | 0 / 0 |
| Direct Z3 checks, SAT / UNSAT / unknown / error | 0 / 110 / 0 / 0 |
| History hits, package recheck / local recheck / local verdict | 4 / 0 / 2 |

Direct Z3 counts check attempts, including transport errors. Z3 work inside Boogie is unobserved. Process completion includes unsuccessful proofs. Procedures include domain probes. Full and partial receipts overlap verdict hits. Unavailable keys are outside the lookup denominator. History hits count admissions, while rows above count reported evidence.

### Verification history misses

| CI suite | Reporting operations | No candidate | Candidates unadmitted | Secondary hits among misses |
| --- | ---: | ---: | ---: | ---: |
| mixed/file | 34/34 | 2 | 36 | 1 |
| mixed/sqlite | 34/34 | 2 | 36 | 1 |
| Total | 68/68 | 4 | 72 | 2 |

The two candidate columns partition reported history misses. Secondary hits are the subset discharged by local receipt or certificate replay before the solver path. Remaining misses in covered records 74. These may reach a solver. Older records have no breakdown.

Native cleanup proof lookups were unmeasured in the supplied journals.
