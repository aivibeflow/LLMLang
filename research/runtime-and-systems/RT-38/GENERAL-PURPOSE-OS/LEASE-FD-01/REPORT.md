# RT-38 OS-02 · Linux descriptor leases and an interrupted ledger check

**LEASE-FD-01 · os-resource-domains · inconclusive under the registered rule**

Both 12-step host traces ended with all logical credits available and
no tracked descriptors. The [checker](check.py) reached the evidence
controls and crashed on the third mutation. The [protocol](protocol.md)
requires all ten rejections. Both criteria remain open.

## Question and observed policy difference

When the owner cancels while a duplicate remains readable, which owner
can use the spare credit? The [fixture](cases.json) gives the central
pool two credits. Delegation adds individual limits of one each for A
and B. The [host](host.py) uses two labels in one process. Each charge
covers one private memfd object, including its tracked duplicate.

| Policy | Created out of five normal requests | Refused | Peak charges | Peak live descriptors | Final free credits |
|---|---|---|---:|---:|---|
| Central | A1, A2, A4 | B1, A3 | 2 | 2 | root 2 |
| Delegated | A1, B1, A4 | A2, A3 | 2 | 2 | root 2, A 1, B 1 |

The separate partial construction A0 opened a zero-length object under
each policy. The negative length produced EINVAL (22). Immediately
after close, fstat returned EBADF (9). Both free vectors returned to
their initial values. The table counts peaks in post-step snapshots.

At step 3 the owner and borrower shared the same device, inode and
4096-byte marker digest. At step 4 the owner descriptor 3 closed and
descriptor 4 retained that identity and digest. Each policy kept one
root credit charged through cancellation. At step 5 central admitted
A2, consuming the last credit. Delegation refused A2 and admitted B1
at step 6. Both refused A3 at step 7, closed the duplicate at step 8
and admitted A4 at step 9. Closing the refused key reported absence.
All ordinary fresh-file probes matched the digest of 4096 zero bytes.

```mermaid
flowchart LR
    A[Cancel A1 owner] --> L[Duplicate readable, one credit free]
    L --> C[Central admits A2 and refuses B1]
    L --> D[Delegated refuses A2 and admits B1]
    C --> S[Settle duplicate]
    D --> S
    S --> R[Both admit A4]
```

## Fault prefixes and independent check

The [raw stream](raw.jsonl) contains the two ordinary traces followed
by the six control prefixes, central then delegated for each fault.
Each step records the action, key, outcome, syscall evidence and
post-state. Descriptor observations give fd, device, inode, length
and content SHA-256 in that order.

| Raw lines | Fault and last step | Live object without a charge | Final cleanup per policy |
|---|---|---|---|
| 3–4 | rollback-leak, 1 | A0 after failed construction | Close A0 |
| 5–6 | early-credit, 4 | A1 through its duplicate after cancellation | Close duplicate |
| 7–8 | alias-leak, 8 | A1 through its duplicate after claimed settlement | Close duplicate and A2 or B1 |

Each recorded cleanup probe returned EBADF. The independent ledger uses
fixed lifetime intervals and recomputes marker digests, reference
balances, closes and ownership relationships. It takes initial descriptor
numbers and object identities from host observations and shares
[provenance validation](pin.py). Its initial verification of the eight
original rows returned before the failing call to controls. A separate
read of the saved data confirmed the admission lists, post-step peaks,
final balances and uncharged sets in the tables. These counts describe
one paired trace without a sampling distribution.

### Why the verdict is inconclusive

The [traceback](check.py.stderr) and the fixed loop order in
[check.py](check.py#L115) identify the interruption. Omission and
duplication reached the handled rejection path. Swapping the ordinary
rows put delegated data in the central position. At step 5 the central
ledger expects an opened A2 descriptor. The delegated refusal has an
empty evidence object. Accessing its missing `opened` field raised
`KeyError` at line 50. The mutation loop handles `ValueError` only.
The crash earns no rejection credit. This reconstruction follows control
flow because the checker emits its summary only at the end.

Of ten planned evidence challenges, two reached handled rejection, one
interrupted the checker and seven remained unevaluated (hash, credit,
alias, contents, close, result and cleanup). A future registration
should check policy and step shape before reading action-specific fields
and require a distinct receipt per mutation. Preserve this failed run
when qualifying any replacement checker.

## Reproduction and scope

The published registration was `ac9ec2d11d8c70ce5d1da1789a2b7424a7a98eef`.
From a clean checkout of this exact SHA, the two local invocations used
Python 3.12.16 on Linux 6.18.64 x86_64. Each ran once with a ten-second
limit and no retries or paid runner.

```sh
cd research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/LEASE-FD-01
LEASE_REV=ac9ec2d11d8c70ce5d1da1789a2b7424a7a98eef
timeout 10s python3 -B host.py "$LEASE_REV" > raw.jsonl 2> host.py.stderr
timeout 10s python3 -B check.py "$LEASE_REV" raw.jsonl > check.json 2> check.py.stderr
```

The [receipt](receipt.json) retains the exact commands and stream hashes.
Host exit was 0 with [empty stderr](host.py.stderr). Checker exit was
1 with [zero-byte stdout](check.json). The latter contains no JSON
verdict. Inode numbers, descriptor numbers and traceback paths can
vary across checkouts.

[OS-02](../README.md#os-02-components-and-resources) still requires
the 10,000-cycle comparison, independent reconciliation across actual
resource classes, isolated delegation, reuse and reclamation measures.
Cancellation here is a scripted close. The observation set covers only
tracked descriptors, explicit application quotas and file contents.
Process isolation, concurrent cancellation, actual authority transfer
and resource reuse outside this process remain untested.
