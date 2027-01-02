# RT-33 — Cancelling an incremental SAT session inside resolution

**Study** `smt-13-19-sat-search` · SAT-INCREMENTAL-01 · stage 2 c3

**Finding.** All 336 completed incremental queries agreed with independent
fresh processes and enumeration. All 56 actual cancellations preserved the
committed state. A deliberately broken worker that ignored cancellation
gave the right answer on its next query in all eight cases. Checking only
that answer would have missed all eight unauthorized commits.

## Question and evidence boundary

The registered test is “Compare incremental assumptions, scoped learned
clauses and interruption recovery with fresh solving.” This completes
that comparison for the finite research reference. It leaves production
admission and self-hosting under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
unchanged. The source base is `17ac035a809a40acd5ff17b7b97290075aaaa34e`.

The [Boolean boundary](../RT-33-SAT-BOOLEAN-BOUNDARY.md) timed out at a
forwarder. [SAT-TRAIL](../SAT-TRAIL-01/REPORT.md) tested shorter budgets
and copies of recovered state. [SAT-EXECUTABLE](../SAT-EXECUTABLE-01/REPORT.md),
[SAT-CDCL](../SAT-CDCL-01/REPORT.md) and [SAT-OPT](../SAT-OPT-01/REPORT.md)
establish separate reference properties for c1 and c2. None exposes a
persistent process with a cancellable intermediate resolvent. We used
a compiled [C++ worker](worker.cpp) to make that state observable. No Lean
result transfers automatically to this worker. The hypothesis fails if a
cancelled request commits, leaks a fact, loses its parent or changes the
next logical execution, even with a correct final answer.

## State, scope and intervention

The [protocol](protocol.md) and [roster](fixtures.py) were published at
`08f268cd10b1018dcfe8881eaf1aeb0c36a36a4b` before collection.
The [fault protocol](controls-protocol.md) was published with the original
transcript at `c67bb8a354adc58d8de0d9e7a3d5820d2ee756db` before the separate
mutant builds. Both remote branch tips matched their local pins.

For G(x) take the four clauses x ∨ ±(x+1) ∨ ±(x+2) with all sign pairs.
The base contains G(1) and G(4) guarded by adding −7 to each latter
clause. It forces +1, and +7 implies +4. Setting −7 permits −4. Row and
literal reversal and polarity changes on 2 and 6 yield eight related
presentations. These are deterministic controls on one family.
They give no independent estimate of general solver reliability.

A stack frame contains original rows and ordered learned additions.
A query copies the stack, flattens each original and learned block in
order, then appends its temporary unit assumptions. On conflict the worker
resolves falsified literals against propagation reasons in reverse trail
order until only decisions remain. It learns that row and restarts. Empty
ends a refutation. A complete consistent assignment ends a SAT search.
The only learning that can commit is from an assumption-free solve in
the current frame. Pop drops the child. Discharge discards the temporary
database and clears the assumption input before publishing a result.

```mermaid
flowchart LR
 A["Committed stack"] --> B["Private transaction"]
 B --> C["Intermediate resolvent, discharge or tentative pop"]
 C --> D["Controller observes prefix and sends signal"]
 D -->|SIGUSR1| E["Discard transaction and report CANCELLED"]
 D -->|SIGUSR2| F["Finish and swap state"]
 E --> A
 F --> G["Next command in same process"]
 A --> H["Fresh process with active originals and assumptions"]
```

The [controller](collect.py) receives a prefix from the live worker,
checks its PID and calls os.kill. SIGUSR1 and SIGUSR2 are blocked until
sigsuspend atomically unmasks them. The handler writes a signal number.
SIGUSR1 unwinds private work. SIGUSR2 allows the matching continuation.
There is no script that writes a cancelled verdict on behalf of the
worker. Analysis stops after a resolution, with an implication reason
still to eliminate and a previous learned row already staged. Discharge
stops after cleanup but before publication. Pop stops after removal in
the private copy. Ordinary execution stays in the same process across
commands. Recovery retries from the committed stack and repeats search.
The worker does not resume the cancelled instruction or accept arbitrary
asynchronous cancellation outside these cooperative boundaries.

## Independent checks and paired results

[Raw attempts](attempts.jsonl.gz) contain command wires, PID, sent and
received signals, tentative and committed rows, conflicts, proof steps
and models. Each event begins with 1 for decision, 2 for propagation, 3
for conflict, 4 for resolution and 5 for addition. References are zero
based in the active database. A learned clause is the tail of event 5.
[Audit](audit.py) shares the frozen command list and wire conventions.
It imports no worker or controller. It enumerates all 128 assignments,
evaluates each original scope, validates every signed total model, and
checks implication reasons, resolvents, and reverse unit propagation
(RUP) without search hints. Every persisted addition is also checked at
its owning scope against its original rows and ancestors before reuse.
A valid refutation ends in a checked empty row. Interrupted prefixes
provide diagnostic information only.

| Registered comparison | Observed result |
|---|---|
| Interrupted arm and matched arm omitting cancelled commands | 104 SAT and 64 UNSAT per arm. All 224 committed command transcripts including initial push and scope operations agree after PID removal. |
| Fresh process for every solve request, with active original clauses and assumptions as explicit rows | 240 SAT and 136 UNSAT. These include 32 SAT and 8 UNSAT targets of cancelled solves. All completed pairs agree. All 208 returned SAT models equal their fresh counterparts. |
| Refutation transport | Only 16 of 128 UNSAT pairs have identical newly added clause sequences. All 128 on both routes validate including any inherited derivations. Equality of proof bytes would reject valid alternate proofs. |
| Scoped use | 680 unit events use saved rows across both arms including interrupted prefixes. 48 negative-scope probes admit −4 and become inconsistent with a leaked +4. Repeated warm base and child queries use +1 and +4 respectively without new learning. |
| Actual cancellation | 32 analyses, 8 assumption discharges and 16 pops report CANCELLED, no answer model and unchanged committed frames. Every matching continue reaches the identical gate prefix. The nested failed pop still returns UNSAT on recheck. Successful outer pop admits −4 again. |

All 15 offline transcript edits failed the checker. These included missing,
duplicated and reordered commands, changed PID, lost assumption, absent
signal, fake success, invalid model or resolution, missing empty row,
state leaks and a wrong fresh verdict.

## Compiled counterexamples

[Fault injection](faults.py) builds four one-change workers plus the original.
The original binary SHA-256 matches the primary run. The [separate check](check_faults.py)
replays each unmodified prefix and checks that the first faulty transaction
is rejected. The [control log](controls.jsonl.gz) retains all 32 paired
prefixes with fresh final probes.

| Injected defect | Cases | Consequence |
|---|---:|---|
| Persist assumption-dependent learning | 8 | A temporary +4 survives into −7, −4. |
| Copy a popped child lemma into its parent | 8 | The parent incorrectly rejects −4. |
| Commit tentative learning on cancelled discharge | 8 | Even with CANCELLED on the wire the next probe wrongly returns UNSAT. |
| Ignore the delivered cancel signal | 8 | A SAT model and learned state escape before authorization. The later SAT answer agrees. |

For the first 24 the checker can validate an empty derivation **only
relative to the corrupted premise set**. Every corresponding original
and fresh final probe is SAT with −4. The three leaks demonstrate why
an answer checker must bind the premises to the active frame. The initial
fault checker expected identical private snapshots. It rejected its own
comparison on the temporary and popped faults. Inspection showed that
those mutations already change tentative learning before the signal.
The corrected checker reconstructs exactly the expected private
difference and keeps the original observations and decision rule.

## Reproduction and cost

Linux x86-64 6.18.64, glibc 2.41, GCC 14.2.0, CPython 3.12.14.
The logs pin source and executable digests. The primary executable is
`4c6941827184afa177b521c911b1046199542bd6d9460b8599ebdd61ab292a36`.
The scripts require a trusted local fixture, standard C++ runtime, Linux
signal numbers and full Git history. Run from this directory.

```sh
timeout 300 python3 -B audit.py attempts.jsonl.gz
timeout 300 python3 -B check_faults.py controls.jsonl.gz
out=$(mktemp -d)
timeout 300 python3 -B collect.py "$out/session.gz"
timeout 300 python3 -B audit.py "$out/session.gz"
timeout 300 python3 -B faults.py "$out/faults.gz"
timeout 300 python3 -B check_faults.py "$out/faults.gz"
```

The two audit outputs on both runs were

```text
{"counts": {"SAT": 208, "UNSAT": 128, "cancel_analysis": 32, "cancel_discharge": 8, "cancel_pop": 16, "cancel_target_SAT": 32, "cancel_target_UNSAT": 8, "fresh_SAT": 240, "fresh_UNSAT": 136, "identical_transactions": 224, "same_model": 208, "same_new_refutation_rows": 16, "scope_witnesses": 48, "warm_units": 680}, "rejections": ["omit", "duplicate", "reorder", "missing signal", "false SAT", "wrong model", "lost assumption", "bad resolution", "missing empty row", "partial commit", "leak temporary", "leak popped", "cancelled pop", "new PID", "false fresh verdict"]}
{'temporary': 8, 'popped': 8, 'discharge': 8, 'ignored': 8}
```

Primary and fault collection including compilation took 3.782 and 8.859
seconds. Reproduction took 3.967 and 8.621 seconds. Each build had 60
seconds and each response five seconds. No case timed out or required
a collection retry. Removing process IDs, elapsed seconds and loader
output with varying addresses gave identical records, including binary
digests. Repetition checks reproducibility. Independent acceptance rests
on enumeration, scoped proof replay and the counterexamples above.

## Decision and limits

This meets the registered c3 comparison for the stated finite experiment
under [SMT-19](../../../../plan-smt.md#c-sat-core). Preserve atomic
scope publication and check evidence against the complete active input.
The executable, trusted parser, compiler, ABI, signal handling and Python
audit have no end-to-end correctness proof. There is no claim about
arbitrary interruption points, native LLMLang implementation, concurrency,
latency or performance. A product follow-up should replay the same
sequences through the typed LLMLang session with authenticated state and
interrupts during its own propagation and analysis. No verification policy,
draft or accepted architecture changes here.

```research-verdict
{
  "study": "smt-13-19-sat-search",
  "criterion": "c3",
  "protocol": {"commit": "08f268cd10b1018dcfe8881eaf1aeb0c36a36a4b", "path": "research/formal-verification/RT-33/SAT-INCREMENTAL-01/protocol.md"},
  "observations": ["research/formal-verification/RT-33/SAT-INCREMENTAL-01/attempts.jsonl.gz", "research/formal-verification/RT-33/SAT-INCREMENTAL-01/controls.jsonl.gz"],
  "independent_check": "research/formal-verification/RT-33/SAT-INCREMENTAL-01/audit.py",
  "controls": "All complete controls fit. Fifteen transcript edits and four compiled defects across eight presentations were rejected.",
  "paired_analysis": "336 completed incremental solves agree with fresh processes and enumeration. All 56 cancellations preserve committed state. One finite family, no population estimate.",
  "cost": "One primary build and five control builds including collection took 12.641 seconds. One full repeat took 12.588 seconds. No timed out or excluded case.",
  "outcome": "Scoped learning, assumptions, discharge and actual cancellation inside resolution and pop matched fresh solving and the uninterrupted arm.",
  "limitations": "Seven variables, trusted signed fixtures and cooperative signal boundaries in a separate C++ research worker. No LLMLang product admission or proof transfer."
}
```
