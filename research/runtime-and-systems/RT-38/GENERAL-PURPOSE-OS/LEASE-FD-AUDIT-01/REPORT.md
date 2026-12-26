# RT-38 OS-02 · Descriptor ledger qualification on archived traces

**LEASE-FD-AUDIT-01 · os-resource-domains · partial evidence for c1**

The replacement ledger reconciled all eight archived traces and rejected
the ten original mutations plus one additional malformed record for the
registered reasons. The [original study](../LEASE-FD-01/REPORT.md)
remains inconclusive. Its checker exited 1 on the policy swap. This
qualification used the original bytes and executed no host workload.

## What the two regressions distinguish

The original checker tried to read an opening probe from a refused
allocation when the two policies changed places. The [new ledger](ledger.py)
validates the entire policy roster before any step and checks exact
evidence keys before reading action-specific fields. In a separate
copy of the correctly ordered rows, the driver deleted the opening probe
at central step 5. The two inputs took distinct rejection paths.

```mermaid
flowchart LR
    R[Eight rows] --> P{Policy order}
    P -->|Swapped| O[Reject policy]
    P -->|Correct| S{Required step fields}
    S -->|Missing opened| M[Reject evidence-shape]
    S -->|Present| L[Reconcile object and charge lifetimes]
```

## Original rows

[Receipts](receipts.jsonl) 2–9 follow the [archived stream](../LEASE-FD-01/raw.jsonl)
in order. Each pair contains central then delegated. The ledger derived
resource lifetimes from fixed intervals, checked the descriptor identities,
marker digests and balances at each step, and reconciled final cleanup.
The six fault prefixes matched the deliberately inconsistent states.

| Archive rows | Steps per row | Uncharged object before final cleanup | Tracked handles closed in final cleanup per row |
|---|---:|---|---:|
| 1–2 ordinary | 12 | None | 0 |
| 3–4 rollback-leak | 1 | A0 | 1 |
| 5–6 early-credit | 4 | A1 | 1 |
| 7–8 alias-leak | 8 | A1 | 2 |

## Evidence mutations

The [driver](qualify.py) changed a fresh copy for each challenge.
Each start record and its corresponding control receipt share a sample
digest. Only an explicit rejection with the registered reason counts.
Lines 10–29 cover the ten original challenges. Lines 30–31 cover the
additional missing-field challenge. Line 32 records the successful summary.

| Mutation | Expected reason | Observed reason |
|---|---|---|
| omit | count | count |
| duplicate | count | count |
| order | policy | policy |
| stale | source | source |
| credit | credit | credit |
| alias | alias | alias |
| contents | contents | contents |
| close | close | close |
| result | result | result |
| cleanup | cleanup | cleanup |
| missing-opened | evidence-shape | evidence-shape |

A separate read of the saved stream checked all 32 records against the
[protocol](protocol.md). Recomputing sorted compact JSON hashes from
the archive and each specified edit matched all eight row digests and
all eleven start/control pairs. Recounting live object names without
charges and cleanup entries gave the table above.

## Reproduction and limits

The [manifest](archive.json) binds eleven files from archive
`aa61bf9c878a8e9d129307f263d2c9edf639cd53` and the host registration
`ac9ec2d11d8c70ce5d1da1789a2b7424a7a98eef`. The original empty output
and [traceback](../LEASE-FD-01/check.py.stderr) are part of this binding.
Use a clean checkout of the following qualification revision with both
historical commits reachable. Run once from the repository root.

```sh
cd research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/LEASE-FD-AUDIT-01
AUDIT_REV=3fd654967df369d2692be443ab79fc8c522dd2e6
timeout 10s python3 -B qualify.py "$AUDIT_REV" > receipts.jsonl 2> qualify.stderr
sha256sum receipts.jsonl qualify.stderr
```

The [run record](run.json) preserves the command, environment, exit 0
and stream hashes. The single local invocation on Linux 6.18.64 x86_64
with Python 3.12.16 produced [empty stderr](qualify.stderr). No retries
or paid runner were used.

The registered rule qualifies this checker for the exposed archive
and named changes. The ledger uses observed initial descriptor numbers
and object identities. It cannot discover omitted untracked aliases.
These fixed regressions provide no sampling estimate or fresh allocation
cycles. Both [OS-02](../README.md#os-02-components-and-resources)
criteria stay open. A separate prospective study must test new traces,
the required resource classes and repeated teardown under both policies.
