# LEASE-FD-AUDIT-01 — Qualify the ledger on the archived Linux traces

Registration for [OS-02](../README.md#os-02-components-and-resources),
`os-resource-domains` c1 subset. Freeze this file, [archive manifest](archive.json),
[ledger](ledger.py) and [driver](qualify.py) together on PR #1098
before executing the qualification.

## Question and prior evidence

Can the replacement ledger reconcile the eight original traces and reject
all ten original changes for specified reasons, including the policy swap
that interrupted [LEASE-FD-01](../LEASE-FD-01/REPORT.md)? Separately,
can it reject a malformed step under the correct policy before trying to
read its missing field? These are exposed regression cases. The earlier
inconclusive result and its [traceback](../LEASE-FD-01/check.py.stderr)
remain the evidence for the original run.

The host registration was `ac9ec2d11d8c70ce5d1da1789a2b7424a7a98eef`.
The immutable archive is `aa61bf9c878a8e9d129307f263d2c9edf639cd53`.
The manifest pins SHA-256 for all eleven archived files, including
the empty checker output. The [raw stream](../LEASE-FD-01/raw.jsonl)
digest is `c4816ed10f05001663c2821b785183ced3e7d5f3d47d3934d9466664fb07fbfb`.

| Qualification code | SHA-256 |
|---|---|
| ledger.py | `f367a8b9e26cb697f2634dd96f87c49227b93a0681e988ac33867cbdc48ca3f1` |
| qualify.py | `3c311fc7203d20643215e0134d82c440a52d937e3ff62823cf51c1e8d8ea3018` |

## Fixed positive roster and independent check

Check Git ancestry, byte equality to the archive and original registration
where applicable, the archived receipt hashes and the original exits 0
and 1. Read data only. Neither the old checker nor the host is invoked.
Require central then delegated in each pair, in this order.

| Pair | Steps per row | Required uncharged live object at last snapshot |
|---|---:|---|
| Ordinary | 12 | None |
| rollback-leak | 1 | A0 |
| early-credit | 4 | A1 |
| alias-leak | 8 | A1 |

Acceptance of a fault prefix means exact agreement with its intended
discrepancy and cleanup. Independent of the allocator, the ledger uses
the [original post-step intervals](../LEASE-FD-01/protocol.md#independent-expectations)
to derive admissions, charge and descriptor sets, alias relationships,
content digests, free vectors, close errors and cleanup. Descriptor and
inode numbers are observations. Check their continuity and distinctness
while live. Validate the full roster and source before any step, then
step shape, action, key, expected outcome and exact evidence keys before
reading action-specific probes.

```mermaid
flowchart TD
    A[Pin archive and qualification code] --> B[Validate policies and row shapes]
    B --> C[Reconcile all eight prefixes]
    C --> D[Fresh copy per mutation]
    D --> E[Flush start with sample digest]
    E --> F{Ledger outcome}
    F -->|Explicit rejection or acceptance| G[Flush receipt and compare reason]
    F -->|Unexpected exception| H[Abort and retain stderr]
    G --> I[Require all eleven exact reasons]
```

## Negative controls in order

Use a separate deep copy of the original roster each time. Rows and
steps below are one-based. Preserve the ten [original mutations](../LEASE-FD-01/check.py#L115)
and add one independently targeted shape control.

| Name | Change | Required rejection |
|---|---|---|
| omit | Drop row 8 | count |
| duplicate | Append row 1 | count |
| order | Swap rows 1 and 2 | policy |
| stale | Zero row 1 fixture hash | source |
| credit | Increment row 1 step 4 free root count | credit |
| alias | Increment duplicate inode at row 1 step 3 | alias |
| contents | Zero duplicate digest at row 1 step 4 | contents |
| close | Change row 1 step 1 close errno to zero | close |
| result | Replace row 1 step 6 refusal with created | result |
| cleanup | Empty row 3 cleanup | cleanup |
| missing-opened | Delete only opened from row 1 step 5 evidence | evidence-shape |

Only the ledger's explicit Rejection with the exact reason earns credit.
An accepted change or wrong reason fails qualification. A crash, missing
receipt, provenance mismatch, timeout or truncated stream precludes a
positive finding. Preserve partial output and never infer a rejection
from process failure. A positive finding requires exit 0, empty stderr,
one bound input record, eight ordered original receipts, eleven ordered
start/control pairs with matching digests and reasons, and one successful
summary. Report the first ten separately from the additional shape case.
Sample hashes cover sorted compact JSON. The archive hash covers raw bytes.

## Execution after publication

Use a clean checkout with both historical commits reachable. Set AUDIT_REV
to the full published qualification SHA. From this directory run once
on Linux with Python 3.12, ten seconds total, no retries, network or paid
runner. Retain command, version, exits, stdout, stderr and stream hashes.

```sh
timeout 10s python3 -B qualify.py "$AUDIT_REV" > receipts.jsonl 2> qualify.stderr
```

This tests a corrected checker against known data. It adds no host
observations, workload repetitions, independent participants or resource
classes. Both registry criteria stay open regardless of outcome.
