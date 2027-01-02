# RT-33 — Offline Boolean evidence and CLI reply ordering

**Study** `smt-32-37-integration`, c3 open. CLIENT-BOOL-01. **The
registered audit failed.** Four positive CLI replies placed the evidence
field before the canonical text. The frozen oracle compared serialized
stdout, so agreement on field values alone could not pass the test.

## Question and registration

Can the ordinary offline client preserve evidence identity across typed
and text requests, refuse insufficient evidence and stop at a valuation
boundary? The coordinator confirmed publication of the [protocol](protocol.md)
and code on PR #1102 at `82c7331e69ab06245d6ea362415fff75b025716b`.
Before collection the clean detached checkout matched that SHA and tree
`02baf9c0eacf542873a829faa2fa454a526ac7dd`. One pass on Linux with
CPython 3.12.16 used [these inputs](inputs.py) and [runner](run.py).
No retries, protocol amendments, held-out evaluation or missing attempts.

## Observations and independent comparison

The [raw log](raw.jsonl) has SHA-256
`7199594c39d0b893f9d8b4da89f8c84690f379dd46d56b934b716e5d72383e4b`.
[Exit codes](client-bool.exit) were 0 for collection and 1 for the
[frozen audit](audit.py). [Collector stderr](client-bool.stderr) was
empty. The [traceback](client-bool.audit) records the first discrepancy.
The auditor stopped before its mutation tests. The table uses a separate
[post-collection breakdown](summary.py) of all rows against that same
oracle, including refusals. The capability probe matched both advertisements.

| Route | Attempts | UNSAT / SAT | Refused or cancelled | Exact mismatches | Elapsed ns |
| --- | ---: | ---: | ---: | ---: | ---: |
| CLI | 40 | 2 / 2 | 36 | 4 | 71,794,878,951 |
| Typed | 40 | 2 / 2 | 36 | 0 | 97,141,232 |
| Typed interrupt | 2 | 0 / 0 | 2 | 0 | 38,561,773 |
| Probe counted once | separate | — | — | 0 | 2,126,029,120 |
| Total with probe | 82 | 4 / 4 | 74 | 4 | 74,056,611,076 |

Each 40-row route had 12 invalid, 12 stale, six unsupported and six
limit outcomes. CLI exits were 0 for four successes and 1 for 36 refusals.
Each interrupt returned cancelled at the second poll. No expected refusal
or interruption yielded SAT or UNSAT (0/74 false admissions). Each
positive verdict matched its expected polarity. These are elapsed times
inside the collector, including CLI process startup and excluding the audit.
This census of two related archives cannot estimate population error rates.

```mermaid
flowchart LR
    A[82 captured attempts] --> B[Frozen exact audit]
    B --> C[Stopped on first CLI success]
    A --> D[Post hoc comparison of all rows]
    D --> E[Four CLI key permutations]
    E --> F[Reorder only in memory]
    F --> G[Check six altered logs]
```

The [diagnostics](diagnostics.txt) isolate first/exact, first/model,
zip/exact and zip/model. The client wrote status, key, evidence, canonical,
rows. The oracle put evidence last. On a private copy, the diagnostic
required the exact observed serialization and moved only that field.
The unchanged verifier then accepted all rows and rejected omission,
duplication, reordering, a changed verdict, a wrong subject and a stale
revision. This post hoc comparison cannot reverse the registered failure.
The original stdout, protocol, code and audit remain unchanged.

## Recheck without collecting

From the result checkout run the commands below. Expect the first Python
command to exit 1. Compare the second output to diagnostics.txt.

```sh
study=research/formal-verification/RT-33/CLIENT-BOOL-01
python3 -B "$study/audit.py" 82c7331e69ab06245d6ea362415fff75b025716b "$study/raw.jsonl"
python3 -B "$study/summary.py"
```

## Limits and next test

The two archived sequence wires supply historical evidence. The model
mutations have no source claim. Client metadata comparison relies on an
independent caller pin. This test establishes neither daemon admission
nor interruption within a running solver. No normative decision changes.
For the next live workspace study, pin response semantics and byte-level
requirements separately before measuring. Exercise negotiated evidence
and cancellation through server verification with fresh source bindings,
scoped assumptions and incremental commands.
