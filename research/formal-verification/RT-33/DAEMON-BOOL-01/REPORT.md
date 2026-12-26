# RT-33 — Scoped Boolean evidence in a live daemon

**Study** `smt-32-37-integration`, c3 open. DAEMON-BOOL-01.
**All 24 jobs matched the independent table.** Popping the outer frame
changed UNSAT to SAT through both interfaces. A one-row shortfall
withheld a refutation, and neither cancelled cursor resumed. These are
bounded observations about the daemon's diagnostic tool.

## Registration and build

The coordinator independently confirmed publication on PR #1102 of
[protocol](protocol.md), [inputs](inputs.py), [collector](collect.py),
[audit](audit.py) and [server](../../../../draft/src/server/boolean_session.rs)
at `fde4cacfe429eedfd6913d5a92b712559964c832`. The clean detached checkout
matched that exact commit and tree `ff24ea6119e52da32bdffdbd99b201084b99aa4e`.
The previous local development binary was removed before building with
the registered locked offline command in an empty target directory.
The [environment](evidence/environment.txt) records CPython 3.12.16,
Rust and Cargo 1.85.1, Boogie 3.5.5.0, .NET 8.0.22 and Z3 4.13.3.
The [build log](evidence/build.log) contains seven unused-code warnings.
The [server SHA-256](evidence/binary.sha256) was
`c47cb76c0b42201bbf1c4ec8f90feca690eae0217e1e8779f51120cda9cd4734`
before and after the run. Build, collection and audit each exited zero.
One pass, no amendments, missing jobs, timeouts or retries.

## Evidence and controls

The [capture](evidence/raw.jsonl) has SHA-256
`505e847203e5e45df7f59bbf0c8801a99a770081b53f0cd80fb343743c88d6bc`.
Each row below represents one typed command job and one text job.
Both used the same live HTTP daemon. Each complete refutation identified
a false assertion for every valuation. Each model was the first satisfying
assignment in declaration order with b1 as the low bit.

| Input | Result on both routes | Rows per job |
| --- | --- | ---: |
| Exact negative b1 | UNSAT | 128 |
| Edit dropping a clause | SAT | 7 |
| Inner pop, b7 still asserted | UNSAT | 128 |
| Outer pop, b7 released | SAT | 2 |
| Plain, no assumptions | SAT | 2 |
| Short budget | Limit | 127 |
| Cancel then reuse cursor | Cancelled then stale | 4 |
| Zero budget | Limit | 0 |
| Evidence downgrade, theory mismatch, underflow, undeclared variable | Four unsupported requests per route | No search |

```mermaid
flowchart LR
    A[Assert b7 in outer frame] --> B[Push negative b4 then pop inner frame]
    B --> C[Assume negative b4 while b7 holds]
    B --> D[Pop outer frame before assuming negative b4]
    C --> E[128 rows refuted]
    D --> F[Model at second row]
```

The guarded clauses require b4 when b7 holds. Once the outer frame
was popped, b1 true and the other six variables false satisfied the
same negative b4 assumption. This distinction checks actual scope effects
beyond parsing. The [audit transcript](evidence/audit.txt) shows agreement
on all five completed scripts with fresh Z3 processes, and rejection of
all nine changes to roster, revision, binary, subject, cursor, verdict
or witness. The separate truth table checked all returned indices and
models. No false admissions among 14 jobs requiring refusal, exhaustion
or cancellation. Both stale follow-up requests also refused. There were
zero disagreements across the 12 matched pairs.

## Cost and reproducibility

Run `python3 -B research/formal-verification/RT-33/DAEMON-BOOL-01/evidence/counts.py`
from the result checkout to recompute totals from raw calls, audit output
and process status files. The [protocol](protocol.md) gives the original
commands and limits. Times below are elapsed nanoseconds. The control
calls include capabilities, workspace creation and two inspections.
The sentinel workspace had identical public views before and after.

| Phase | Count | Elapsed ns |
| --- | ---: | ---: |
| Control RPCs | 4 | 12,445,142 |
| Typed command RPCs | 108 | 545,422,366 |
| Text RPCs | 108 | 865,503,734 |
| All RPCs | 220 | 1,423,371,242 |
| Z3 child processes | 5 | 163,152,968 |

Per route there were 95 pending replies, 12 job outcomes and one stale
cursor response. Summed RPC time is included in the collector wall time
of 2,977,489,582 ns. Z3 time is included in the audit's 1,271,980,994 ns.
The separate build took 596,966,984,970 ns. These single-pass timings
include contention and give no performance ranking or population inference.

## Remaining scope

The server exports both command representations and checks terminal
evidence through its existing Boolean decoder. The typed MCP requests
do not demonstrate an LLMLang-authored direct API. This profile has one
terminal check, seven variables in the roster and cooperative cancellation
between four-row slices. The diagnostic does not admit workspace proofs,
authenticate source correspondence or interrupt a solver inside a slice.
The compiler, host and historical inputs remain trusted. No change to
ADR-082, ADR-083 or the earlier offline audit failure. Next exercise
required evidence in ordinary workspace verification with a fresh source
revision and explicit refusal of missing or mismatched certificates.
