# LEASE-FD-01 — When may a cancelled owner return a resource credit?

Proposed registration under [OS-02](../README.md#os-02-components-and-resources),
`os-resource-domains` c1 subset. Baseline
`a53a71b89ee2c938afec571e81e7862e8d7f1949`. Publish this file together
with the [trace](cases.json), [host](host.py), [ledger](check.py) and
[revision binding](pin.py) before observations. No results are included.

## Question and rationale

Can a central pool and a pool with delegated limits both balance their
charges after a failed construction, cancellation with a live duplicate,
exhaustion and final teardown? Which owner can use the second credit
while the first object's lease remains unsettled?

The [PC99 capacity control](../../PC99-TWO-READY-QUEUE-01/REPORT.md)
shares CSpace and VSpace across threads. OS-01 still requires isolated
tasks and the ABI pairings. The [Linux IPC study](../CQ-EVENTFD-01/REPORT.md)
used logical reservations. Here real private Linux memfd objects give
a way to test whether a second handle survives closure of its owner.
[RT-25](../../../RT-25/RT-25-COMPONENT-ALLOCATOR-OWNERSHIP-2026-11-25.md)
motivates tracking creator identity. [RT-26](../../../RT-26/RT-26-DELEGATED-QUOTA-RECLAMATION-2026-11-25.md)
motivates deferring credit while a lease remains unsettled.

## Accounting contract

One root has two reusable logical object credits. Central admits any
owner while a root credit remains. Delegated additionally limits A and
B to one each. These are application counters in a single process.
Each accepted object reserves one credit before construction. A duplicate
adds a descriptor and a live borrowing obligation under the same charge.
Cancellation closes the creating descriptor. Only the last close may
restore capacity.

```mermaid
flowchart LR
    R[Reserve credit] --> M[Create memfd]
    M -->|Invalid size| F[Close partial handle and roll back]
    M -->|4096 bytes| O[Check zeroes and write marker]
    O --> D[Duplicate descriptor]
    D --> C[Cancel owner and retain charge]
    C --> S[Close duplicate and restore capacity]
    O -->|No borrower| T[Close and restore capacity]
```

Run the same 12 operations in fixture order, central then delegated.
A0 creates a real zero-length object. Inject a negative ftruncate length
and require EINVAL, close and full rollback. Grow each normal object to
4096 bytes, verify zero contents, then write its two ASCII key bytes
2048 times. Observe the device, inode, size and SHA-256 of each held
descriptor after every operation. Probe each closed descriptor with
fstat immediately before further allocation and require EBADF.
Numeric descriptor reuse after close is allowed. Require distinct live
objects to have distinct device/inode pairs and the A1 duplicate to
match its owner in identity and contents, including after cancellation.

### Independent expectations

The checker uses fixed post-step intervals independent of the allocator.
Both policies charge A1 at steps 2–7, with two descriptors at step 3
and only the duplicate at steps 4–7. A2 can use the spare central credit
at step 5 through step 9. Under delegation A2 must be refused, leaving
B1 admissible at step 6 through step 10. Central must refuse B1. Both
must refuse A3 at step 7. Settlement at step 8 permits A4 at steps 9–11.
Closing a refused request reports absence. At step 12 require zero live
handles, no charges and the original free vector under both policies.

Physical descriptor and inode numbers come from the creation or first
duplicate observation. Reconstruct their required relationships and all
post-step bytes, admissions, close results and balances independently.
The two scripts share only provenance validation. The ledger checks
the tracked handle set. It cannot establish the absence of untracked
aliases process-wide.

## Controls and decision

Run each control in file order under central then delegated from fresh
pools. Stop at its named boundary and record the inconsistent state
before closing every remaining tracked handle in a final cleanup block.
Require EBADF on each cleanup probe.

| Mutation | Required uncharged live object |
|---|---|
| rollback-leak | A0 after partial failure and accounting rollback |
| early-credit | A1 still readable through the duplicate after cancellation |
| alias-leak | A1 still readable after the claimed settlement |

Require both ordinary traces, all six exact fault prefixes and rejection
of ten altered evidence copies covering omission, duplication, order,
input hash, available credit, alias identity, contents, close errno,
admission result and cleanup. Any ordinary premature credit, retained
handle, wrong owner admission or marker discrepancy falsifies the
candidate for that policy. Preserve all failures. Missing rows, unexpected
host errors, broken controls or unexplained reference differences prevent
a positive conclusion. Report each policy's admissions, refusals, peak
charges, peak live descriptors and final balance from the raw traces.

## Execution after publication

Use a clean checkout of the exact published SHA as LEASE_REV. Linux,
Python 3.12, one local command invocation each from this directory,
ten seconds per command, no retries, paid runner or network. Record
kernel, architecture, Python version, commands, exits, stderr and output
hashes. Keep raw observations including fault prefixes and cleanup.

```sh
timeout 10s python3 -B host.py "$LEASE_REV" > raw.jsonl
timeout 10s python3 -B check.py "$LEASE_REV" raw.jsonl > check.json
```

## Limits

One paired trace cannot replace the planned 10,000 cycles per policy.
The 4096 bytes are file length. Physical frames, untyped regions, kernel
objects, CNode slots, pinned pages and allocator overhead require separate
accounting. A and B are labels without process isolation. Cancellation is
an explicit action, with no thread race or ADR-053 cleanup implementation.
Fresh zero-filled files do not establish same-frame sanitization.
Capability delegation, revocation, sibling scheduling, fragmentation,
reclamation cost and stock seL4 IPC remain untested. Both criteria stay open.
