# RT-33 — Typed Boolean sessions and stale evidence at publication

**Study** `smt-32-37-integration` · TYPED-INTEGRATION-01 · stage 2

**Four altered external UNSAT entries passed the original cache check.**
All four failed after adding an independent finite-domain check. The
actual solvers returned SAT on all four underlying queries. No solver
disagreed with the oracle in either matched matrix.

**c4 meets the bounded comparison test. c3 remains open.** The research
interface supports negotiation and real cancellation on its declared
routes. An ordinary LLMLang caller still lacks this interface. No result
changes [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md),
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md),
production verification or proof admission.

## Question, scope and registration

Can identical typed claims and supported SMT-LIB commands recover
the same evidence when execution, cache reads and revision updates
overlap? Can a complete-looking stale or changed result become current?

The base is `24d7c4f40ab8f71474a4c612d620f93cd7967720`.
The [protocol](protocol.md) and [signed roster](roster.py) were published
at `b9d531b6f88bd662a4a143e74a6ac180bb6762b7` before measurement.
The first collection and [additional challenge protocol](challenge-protocol.md)
were published at `0dd0d58e26ab5c02b936c5fab7b0ebf16c50feb1`
before the live client and altered-status tests. Remote heads matched
both pins. The additional comparison responded to two limitations in the
first experiment. Its cancellation intent was set before dispatch and
external status validation depended on the returned transcript.

The [command study](../RT-33-SMT-TYPED-COMMAND-PROFILE.md) tested a
smaller grammar. The [resource](../RT-33-SMT-TYPED-RESOURCE.md) and
[notice](../RT-33-SMT-TYPED-CANCEL-NOTICE.md) studies used launch limits
and held replies. The [cache](../RT-33-SMT-PARALLEL-CACHE-REVISION.md),
[state](../RT-33-SMT-STATE-CERTIFICATE-REVISION.md) and
[float](../RT-33-SMT-FLOAT-BOUNDARY.md) studies distinguish receipt scope
from ordinary service behavior. Here we place two pending completions
on opposite sides of a revision change, test both publication orders,
and independently check what was authorized.

## c3 · What actually ran

The [Python interface](interface.py) takes immutable command tuples or
canonical text, a source record, job, revision, solver, required evidence,
profile and limits. It checks the selected scenario against its frozen
source and ordered command list. It supports seven declared Boolean
constants in QF_UF, signed literals, disjunctions, push and pop by one,
check-sat and check-sat-assuming, followed by exit. A complete get-value
request is generated only after SAT on external streams. It is a reply
continuation outside the initial byte budget. The preset command grammar
does not admit arbitrary scripts, whitespace variants or raw options.

The [transport](execute.py) checks the typed and text round trip. Typed
calls use an SMT-LIB rendering for correspondence and budget checks.
The compiled [SAT session](../SAT-INCREMENTAL-01/REPORT.md) receives
signed rows directly. It never consumes SMT-LIB. Text input to that route
is first parsed into typed commands. Z3 and cvc5 receive actual interactive
commands, including scoped assertions and assumptions. A fresh check
flattens the active assertions and assumptions into explicit rows in
another process. Ordered histories and their owners remain distinct.

| Route | Negotiated result and controls | Scope |
|---|---|---|
| Compiled C++ worker | Complete models or reverse unit propagation (RUP) through empty on UNSAT. Analysis signal, same-process retry, wrong-ID continuation. | Existing finite session binary. No product or Lean refinement claim. |
| Z3 4.13.3 | Complete checked models and solver-only negative status. At one resource unit both inputs returned UNKNOWN with max. resource limit exceeded. | No checked external refutation. |
| cvc5 1.4.2, 282d5e0 | Same evidence policy. Both one-unit runs returned UNKNOWN with resourceout. | No assumption that the units equal Z3 units. |

Both inputs met their exact byte bounds. Each matrix rejected all 57
negative negotiations before solver launch, including one byte below,
unsupported evidence, unknown symbols, wrong sorts, pop underflow, reset
and unsupported limits or cancellation. None of six cancelled or limited
requests published or populated the cache. The two matching cancellations
returned CANCELLED, then SAT on a distinct solve in the same PID. The four
external limited runs succeeded under restored budgets in new processes.

In the [separate live client](live.py), the original request contains no
cancellation. A second thread waits for a real intermediate resolvent and
calls cancel by ID before any answer. Both matching requests delivered
SIGUSR1. Both unrelated requests were refused, then explicitly resumed
with SIGUSR2. All eight inactive requests were refused. Only the two
retries and two uninterrupted SAT answers entered the local client
publication list. The [live trace](live.gz) retains signal order, PID,
partial analysis, unchanged state and fresh evidence. This cooperative
gate does not establish arbitrary asynchronous interruption.

**Remaining c3 test.** [SMT-32](../../../../plan-smt.md#e-integration-independence-and-certification)
calls for the direct typed LLMLang API. The ordinary server source tree
at this base and at the float study pin is identical, Git tree
`13334cefbc0292e144faf2ac0044bab31259426c`. The earlier 100 rejected
negotiation fields and notice outcomes remain historical observations.
[Workspace verification](../../../../draft/src/server/main.rs#L901)
and [internal solver dispatch](../../../../draft/src/server/z3_solver.rs#L176)
do not supply this research client. Repeat the target, unrelated ID,
limit and stronger-evidence requests against a maintained public typed
session when it exposes those controls. Require an actual interrupted
search and clean recovery there. No service edits were made.

## c4 · Independent comparison and stale results

The [collector](collect.py) exercises eight programs on two inputs and
three engines. Four clauses over x1, x2 and x3 cover all sign choices
on the latter two, forcing x1. The edit removes the last clause and
permits a counterexample under −1. Another four clauses guarded by −7
require x4 when x7 holds. The other programs change source origin,
polarity, dependency identity, assumptions, a pushed scope or a ten-check
session. These programs are related controlled cases on one Boolean
family. The source envelope is a fixture, with no claim of extraction
from an arbitrary LLMLang function.

The [store](store.py) uses WAL SQLite and independent connections.
The key covers job and revision, exact source and binding, polarity,
command history, assumption order, input route, profile, wire, solver
executable, adapter, algorithm, cache and checker code, evidence policy,
budget and cancellation request. [Live validation](admission.py) checks
both fresh and cached results. The publication transaction rechecks the
active revision and key, and on hits the exact cache entry.

```mermaid
sequenceDiagram
    participant Old as Old query
    participant DB as Active revision and receipts
    participant New as Replacement query
    Old->>DB: Read revision 1 or its cached evidence
    Note over Old: Hold checked result before publication
    New->>DB: Activate revision 2
    Note over New: Compute and hold replacement
    Note over Old,New: Release in both orders
    Old->>DB: Compare revision and subject
    DB-->>Old: Refuse stale completion
    New->>DB: Publish current evidence
    DB-->>New: Return revalidated hit
```

The [independent audit](audit_integration.py) reconstructs each wire,
scope and ledger. It enumerates all 128 assignments with integer masks,
checks complete external models, and uses the [earlier independent
replayer](../SAT-INCREMENTAL-01/audit.py) for the compiled worker's
resolution, RUP and frame obligations. It shares the roster and recorded
process replies. No live checker or adapter supplies the expected result.
An initial audit grouped both frames before the first nested check. It
failed on the scope input. Replaying the base push at the actual boundary
fixed the reader without changing any raw attempt. [Sensitivity checks](controls.py)
reject 13 omissions, duplications, substitutions and order changes.

| Per complete matrix | Result |
|---|---|
| 48 six-way batch members, one cold and one warm wave per program | All 48 cold misses stored. All 48 warm hits revalidated. Each engine gave 16 SAT and 18 UNSAT checks per cold set. |
| Independent isolated checks across matrix, recovery, revisions and writers | 210 processes, 84 SAT and 126 UNSAT. Zero status disagreements or different returned models. The oracle admits any satisfying total assignment. |
| Revision cuts | 48 of 48 stale attempts refused, including 24 pending hits and 24 pending fresh results. Half of replacements change the answer. Half retain identical wire under a new origin. All 48 replacements stored and revalidated. |
| Two simultaneous cold writers per engine and route | Six pairs, six sole insertions, six duplicate acknowledgments and six subsequent hits. Both writers had results ready before either committed. |
| Overall normal path | 168 dispatches and 126 successful cache reads before revision checking. Of the latter, 102 published current hits and 24 lost their revision. There were 132 insertions and six unresolved outcomes. |
| Separate corrupted cache probes | All 108 refused, including changed context with plausible answer bytes, changed model with recomputed checksum, missing empty derivation and solver-only promotion. No unexpected admissions on this set. |

Six concurrent requests run per cold and warm wave. Revision tests
overlap requests at publication, with old work already checked when the
new revision activates. This does not mean both solvers were computing
simultaneously across that cut. Old cached rows can survive under their
old keys. The active ledger must not accept them after the switch.

### Counterexample and stronger policy

[Original matrix](run1.jsonl.gz) and [stronger matrix](run2.jsonl.gz)
agree on all counts above. A separate [controlled intervention](challenge.py)
started from genuine external SAT results for the edited body. It replaced
the cached response with UNSAT, removed value traffic and recomputed the
unkeyed checksum. The altered payloads are explicitly labeled
`altered_cache_fixture`. No solver produced these negative responses.

| Policy | False publications on the four altered entries | Restored hits | Later stale refusals |
|---|---:|---:|---:|
| [Original status replay](original-negative.gz) | 4/4 | 4/4 | 4/4 |
| [Additional finite check](strengthened-negative.gz) | 0/4 | 4/4 | 4/4 |

The [stronger build](variant.py) appends [enumeration](finite.py) to the
admission checker in a disposable directory. Its distinct digest enters
the key. It tests satisfiability on every completed check under the active
assertions and unit assumptions, including hits. It cannot authenticate
a solver's provenance or provide a proof for a different theory.
The [independent challenge audit](check_challenge.py) reconstructs the
precise altered response, validates each original and isolated answer,
and checks the resulting ledger. The first policy is inadequate if a
writer can replace both transcript and digest. Preserve separate evidence
levels and require independent applicability and semantic checks before
authority is granted. No inference of safety outside these finite cases
or recommendation to promote this cache follows.

### Costs

Milliseconds, median across 16 program and route pairs per backend.
Cold and warm times include batch synchronization, checking and SQLite
publication. Isolated times sum fresh process calls per program without
cache publication. A positive paired difference favors reuse.

| Policy and engine | Cold | Warm | Isolated | Median cold minus warm | Warm faster |
|---|---:|---:|---:|---:|---:|
| Original session | 18.143 | 10.906 | 8.393 | 7.965 | 13/16 |
| Original Z3 | 28.632 | 21.440 | 18.239 | 12.871 | 13/16 |
| Original cvc5 | 20.153 | 12.396 | 10.422 | 7.874 | 12/16 |
| Stronger session | 18.452 | 13.723 | 8.100 | 9.728 | 14/16 |
| Stronger Z3 | 25.208 | 14.887 | 20.101 | 13.112 | 14/16 |
| Stronger cvc5 | 19.743 | 11.827 | 10.234 | 6.977 | 12/16 |

Matrix collection took 6.266 and 5.525 seconds including worker builds.
The live client took 2.112 seconds and altered-status collections took
0.721 and 0.609 seconds. Reproduction took 6.026, 5.254, 1.612, 0.393
and 0.392 seconds respectively. No case timed out or required a producer
retry. Shared host, fixed order and correlated programs preclude a speedup
claim. Timings, PIDs and concurrent insertion winners may vary.

## Reproduce and inspect

Linux x86-64, CPython 3.12.14, GCC 14.2.0 and the binary hashes in
[roster.py](roster.py). The C++ build uses C++20 and -O2. Trust includes
the host, compiler, runtime, OS signals, SQLite and Python checks.
Use a full history checkout for source comparison. From this directory
the first command audits archived data, the second reruns all collectors
and checks into an empty directory with pinned Z3 on PATH and CVC5
pointing to the pinned executable. Budget 300 seconds per phase, 60 for
compilation and five per worker response.

```sh
bash replay.sh
bash replay.sh "$(mktemp -d)"
```

Archived audit output follows.

```text
{"counts": {"capability": 6, "cvc5_SAT": 16, "cvc5_UNSAT": 18, "different_valid_models": 0, "dispatch": 168, "duplicate": 6, "hit": 102, "invalid": 108, "isolated_SAT": 84, "isolated_UNSAT": 126, "lookup": 126, "matrix": 48, "race": 48, "refusals": 57, "session_SAT": 16, "session_UNSAT": 18, "stale": 48, "stored": 132, "unresolved": 6, "writers": 6, "z3_SAT": 16, "z3_UNSAT": 18}, "median_ms": {"cvc5_cold": 20.153, "cvc5_isolated": 10.422, "cvc5_warm": 12.396, "session_cold": 18.143, "session_isolated": 8.393, "session_warm": 10.906, "z3_cold": 28.632, "z3_isolated": 18.239, "z3_warm": 21.44}}
{"counts": {"capability": 6, "cvc5_SAT": 16, "cvc5_UNSAT": 18, "different_valid_models": 0, "dispatch": 168, "duplicate": 6, "hit": 102, "invalid": 108, "isolated_SAT": 84, "isolated_UNSAT": 126, "lookup": 126, "matrix": 48, "race": 48, "refusals": 57, "session_SAT": 16, "session_UNSAT": 18, "stale": 48, "stored": 132, "unresolved": 6, "writers": 6, "z3_SAT": 16, "z3_UNSAT": 18}, "median_ms": {"cvc5_cold": 19.743, "cvc5_isolated": 10.234, "cvc5_warm": 11.827, "session_cold": 18.452, "session_isolated": 8.1, "session_warm": 13.723, "z3_cold": 25.208, "z3_isolated": 20.101, "z3_warm": 14.887}}
4 live calls, 2 target cancellations, 2 wrong IDs, 8 inactive requests refused
4 altered statuses, 4 false hits, 4 valid restores, 4 stale refusals
4 altered statuses, 0 false hits, 4 valid restores, 4 stale refusals
ordinary server source tree 13334cefbc0292e144faf2ac0044bab31259426c
rejected ['missing', 'duplicate', 'reorder', 'dropped assumption', 'hit origin', 'wrong polarity', 'solver substitution', 'isolated verdict', 'lost cancellation', 'stale admission', 'wrong winner', 'no overlap', 'second writer']
run1.jsonl.gz {'seconds': 6.266179750999072}
session warm faster 13 median paired ms 7.965
z3 warm faster 13 median paired ms 12.871
cvc5 warm faster 12 median paired ms 7.874
run2.jsonl.gz {'seconds': 5.524543376999645}
session warm faster 14 median paired ms 9.728
z3 warm faster 14 median paired ms 13.112
cvc5 warm faster 12 median paired ms 6.977
```

The second collection reproduced the acceptance counts and counterexamples.
The comparison does not cover authenticated storage, other theories, all
interleavings or a maintained parallel scheduler. The study stays partial.

```research-verdict
{
  "study": "smt-32-37-integration",
  "criterion": "c4",
  "protocol": {"commit": "b9d531b6f88bd662a4a143e74a6ac180bb6762b7", "path": "research/formal-verification/RT-33/TYPED-INTEGRATION-01/protocol.md"},
  "observations": ["research/formal-verification/RT-33/TYPED-INTEGRATION-01/run1.jsonl.gz", "research/formal-verification/RT-33/TYPED-INTEGRATION-01/run2.jsonl.gz", "research/formal-verification/RT-33/TYPED-INTEGRATION-01/original-negative.gz", "research/formal-verification/RT-33/TYPED-INTEGRATION-01/strengthened-negative.gz"],
  "independent_check": "research/formal-verification/RT-33/TYPED-INTEGRATION-01/audit_integration.py",
  "controls": "Per policy all 48 stale publications and 108 damaged entries refused. Separate altered-status test exposed four false original hits.",
  "paired_analysis": "48 cold and warm pairs, six writer races and 210 independent fresh checks per policy. Zero actual solver disagreements across the Boolean roster.",
  "cost": "6.266 and 5.525 seconds per matrix, 0.721 and 0.609 seconds for the negative controls. Paired timing table includes every program and backend.",
  "outcome": "Both completion orders preserved revision isolation. A recomputed checksum admitted false external status in four of four controls. Finite rechecking refused all four.",
  "limitations": "Closed Boolean workload and research SQLite coordinator. External negative status is not a proof. No ordinary service or product admission claim."
}
```
