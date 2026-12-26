# SEQUENCE-REPLAY-01 · A cancelled client can follow a successful preview

**Decision.** Retain the [preview adapter](../../../../draft/build/server/boolean_replay.py)
for source-edit trials. All 16 registered jobs matched the [protocol](protocol.md).
In four cases the server returned successful evidence before the client
cancelled local checking. A caller must distinguish the absence of a local
verdict from the absence of a recorded preview.

This is partial evidence for [smt-32-37-integration](../../../research-management/registry/stage-2.json)
c3. That criterion remains open. The test extends [daemon clause sessions](../DAEMON-BOOL-01/REPORT.md)
and [required replay](../REQUIRED-BOOL-01/REPORT.md) to bind the original
assertion stream, a row limit and a locally checked certificate in one
workspace request. It tests two known stdlib body obligations, with no
held-out cases or population estimate.

## One registered pass

The coordinator approved commit
`f81f7050a68262db0080f5e768888965b66d078e`, tree
`ce00c198e5450db1cac54458fe73c1ca55f1073f`. A clean detached checkout
with no prior target directory passed the version and input checks.
The [environment](evidence/environment.txt) identifies Rust 1.90.0,
Python 3.12.14, Boogie 3.5.5 on .NET 8.0.22 and Z3 4.13.3.
The locked offline build produced [server SHA-256](evidence/binary.sha256)
`173a61868b7d9c585e3486b3c09000dc9b36e1fa5c806f339bcec40302615bc7`.
This differs from the development binary. The capture binds the newly built
executable. No binary reproducibility claim follows.

The [collector](collect.py) recorded [70 events](evidence/raw.jsonl.gz),
SHA-256 `df675d6f84c2f2ada92c877d41b287c2a35a381fccc906b76930d67193ff64af`.
One header, five setup calls and four events for each of 16 jobs account
for the entire trace. The daemon imported builtin, syscalls, darwin_io
and stdlib in order. Each job queried the tool schema and called
verify_workspace once. The typed input required structural agreement
with the exact [wire](../BOOL-WIRE-REFINEMENT-01/service.json). Both
routes then sent the same stream over MCP.

| Case | first typed / wire | zip typed / wire | Local result |
| --- | --- | --- | --- |
| Exact at revision 0 | 2 / 2 rows | 4 / 4 rows | Four checked UNSAT certificates |
| One row short | 1 / 1 allowed | 3 / 3 allowed | Four BooleanReplayLimit refusals |
| Cancel at poll 4 | Successful previews | Successful previews | Four cancellations without verdict or payload |
| Revision 1 requested | StaleRevision twice | StaleRevision twice | Four stale refusals |

The successful previews each had exactly one rechecked run for the
requested subject with no solver call on that row. The [independent audit](audit.py)
used Python standard libraries and external Z3, importing neither client
nor daemon. It reconstructed the ordered requests, checked the schema,
matched implementation and context against the stdlib obligations and
compared the decoded bytes with the original payload and package run.
For each of eight returned certificates the key matched the manifest and
exact wire, and every witness selected the sole assertion. Setting the
last index to 255 caused eight rejections out of eight copies. Two fresh
Z3 processes each reported only UNSAT on the original wire plus check-sat.
See the [solver output and per-job decisions](evidence/audit.stdout).

There were zero disagreements across 16 jobs and zero local admissions
among the 12 required refusals or cancellations. The four cancellations
occurred after one local witness according to the poll count and frozen
client control flow. The trace records polls, without independently
instrumenting individual witness evaluations.

## Costs and reproduction

| RPC group | Calls | Sum of elapsed nanoseconds |
| --- | ---: | ---: |
| Setup | 5 | 5,908,081,196 |
| Schema | 16 | 388,453,776 |
| Exact | 4 | 18,611,637,165 |
| Short | 4 | 18,726,948 |
| Cancel | 4 | 15,972,579,684 |
| Stale | 4 | 120,895,170 |
| Total | 37 | 41,020,373,939 |

[Build](evidence/build.json), [collection](evidence/collector.json)
and [audit](evidence/audit.json) exited zero in 156,762,075,571,
42,625,206,135 and 439,927,833 ns respectively. RPC times are included
in collection. The fresh solver calls took 18,848,025 and 12,733,331 ns
inside the audit. No retries, exclusions, missing calls or timeouts.
The [phase wrapper](phase.py) recorded stdout and stderr separately in
[evidence](evidence/). The [build log](evidence/build.stderr) includes
seven warnings. These are single-pass costs without a performance ranking.

From the result checkout, recompute totals with
`python3 -B research/formal-verification/RT-33/SEQUENCE-REPLAY-01/counts.py`.
For the independent decision, use the recorded Z3 version and set Z3 to
its absolute path. The following reads the archived capture and runs
only the external checks.

```sh
study=research/formal-verification/RT-33/SEQUENCE-REPLAY-01
timeout 120 python3 -B "$study/audit.py" "$study/evidence"
```

## Remaining boundary

The row budget applies to the selected replay alone. The local callback
cannot interrupt solver execution or roll back a workspace change. The
original lowering, build, host and package history remain trusted. Neither
commit admission nor a native typed daemon transport was tested. Other
theories, incremental and parallel execution remain outside this run.
Next use a real source edit that changes the lowered assertion stream,
require the prior pin to fail and independently check the newly issued
evidence before considering stronger workspace policy.
