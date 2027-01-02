# CQ-LEASE-01 — Linux descriptor transfer and settlement after peer exit

Register under [OS-03](../README.md#os-03-asynchronous-ipc) `os-async-ipc` c1.
The paired allocation traces also address part of [OS-02](../README.md#os-02-components-and-resources)
`os-resource-domains` c1. Baseline `ed32158eb28f48ae07b0334746b26b567a9c39ce`.
Publish this file, [inputs](cases.json), [binding](pin.py),
[host](host.py) and [checker](check.py) together before any observations.

## Scope and falsifier

[LEASE-FD-01](../LEASE-FD-01/REPORT.md) used one process. Its
[archive qualification](../LEASE-FD-AUDIT-01/REPORT.md) supplied no new
allocations. [CQ-EVENTFD-01](../CQ-EVENTFD-01/REPORT.md) inherited
inputs across fork and serialized each batch through child exit.
Can a long-lived worker receive exactly the intended read-only handles,
return reversed completions through wrap, and leave two outstanding
loans safely settleable by the supervisor on an explicit exit?

Reject the Linux candidate for a wrong admission, observed writable
transfer, mismatched object or marker, stale or duplicate terminal,
premature settlement, missing close, leaked parent descriptor or
inconsistent publication. Missing evidence, environment failure, crash,
timeout or failed negative control prevents a positive finding.
Keep both studies open pending criterion review. OS-02 requires real
untyped regions, object and slot accounting, frames and outstanding
leases, including revocation and reuse. The 10,000 repetitions below
apply only to this Linux trace. They cannot supply those missing classes.

## Host profile and preflight

Before registration, metadata checks found Linux 6.18.64 x86_64,
system CPython 3.13.5 at /usr/bin/python3 with the SHA-256 in cases.json,
a descriptor limit of 16,384, unlimited CPU and file-size rlimits,
over 10 GB free and /proc/self/fd present. Python exposes fork,
memfd, positional I/O, anonymous shared mmap, Unix sequenced packets,
send_fds, recv_fds and eventfd. The [prior system interpreter
qualification](../OS-06-QUARANTINE-V2/qualification.json) records the
same binary. No study workload was executed for this inventory.
At execution require the pinned interpreter and platform, at least
64 permitted descriptors, the listed interfaces and a clean registered
checkout. An unavailable operation is a recorded failure. No fallback.

## Frozen host trace

Use one private socketpair, anonymous two-slot shared completion ring,
nonblocking eventfd and one forked worker per policy. No external
server or persistent named resource. Create the input files after fork.
Run central then delegated with the same 10,000 normal epochs per
policy, then one additional exit epoch per policy. Each epoch begins
with an independent failed construction (negative truncate on an owned
memfd must give EINVAL followed by EBADF after close).

Offer A1, duplicate A1, A2, B3 and B4 in that order. Reserve a completion
for each acceptance. Duplicate IDs take precedence over capacity.
Central admits the first two distinct keys. Delegated limits each
owner to one concurrent reservation. Require full-queue refusal once
two reservations exist. A and B are allocation labels in the parent.

For each accepted key, extend a fresh memfd to 4096 bytes, check all
bytes zero, then write the two-byte little-endian epoch and one-byte ID.
Reopen only this fixture's own file read-only through /proc/self/fd.
Close the writer. Send both readers via SCM_RIGHTS in one sequenced
packet and close both sender copies. The child must observe matching
device/inode pairs, sizes and markers. Its one-byte write must fail
with EBADF. The receiver probes only the transferred descriptors.
This is a check of their access mode, with no confinement claim.

```mermaid
sequenceDiagram
    participant P as Parent
    participant W as Worker
    P->>W: Transfer two readers after fork
    W->>P: Return identity, data and write probes
    alt Normal epoch
        P->>W: Cancel first request or authorize publication
        W->>W: Close each reader and publish in reverse order
        W->>P: One eventfd signal and socket close receipts
        P->>W: Late cancel on even epochs
        W->>P: Acknowledge late cancel on even epochs
        P->>P: Drain by cursor and release reservations
    else Exit epoch
        P->>W: Exit 23 while both readers are live
        P->>P: Observe EOF and waitpid before settlement
    end
```

Odd normal epochs cancel ID 1 before publication. Even epochs cancel
after publication and require a late acknowledgement with success
preserved. Each completion contains the little-endian epoch, ID and
one cancellation byte. Start both 8-bit cursors at 255. Publish the
second accepted key then ID 1. One eventfd write covers both records.
Require read 1 then EAGAIN, valid records in both physical slots, a
zeroed ring body after drain and no retained loans. The socket handshake
orders accesses. It supplies no weak-memory or blocked-wake evidence.

In epoch 10001 the child exits deliberately after confirming both
received handles and before publication. Require socket EOF, exit 23,
two EAGAIN reads, empty ring, unchanged cursors and exactly two
peer-dead terminals in admission order. The worker has no descendants.
Parent settlement uses observed process exit. No direct post-exit
child descriptor probe is possible. Compare the parent's open descriptor
numbers before setup and after teardown for each policy.

## Independent ledger and decision

The checker derives the two rosters independently from the policy
rules, absolute ticket numbers and epoch parity. It encodes both slots
directly and compares every row including control flow, closure and
terminal lists. Object numbers are observations. Match them across
the transfer and require distinct live objects. Compare all 20,002
rows in order, the provenance header and two policy inventories.
Report offers, refusals by reason, successful and cancelled completions,
peer-dead terminals, counter wraps and retained handles per policy.
Use the paired epoch as the comparison unit. Counts exhaust the fixed
roster and give no workload prevalence or timing estimate.

Require all 14 evidence controls below to produce their exact reason.
The first four use stream prefixes. The remaining controls change one
field of a captured row. Each successful rejection emits a separate
receipt. Unexpected exceptions abort and never count as rejections.

| Mutation | Required reason |
|---|---|
| omit | missing |
| duplicate, swap | order for each |
| stale | source |
| write | rights |
| alias | collision |
| refund | reservation |
| overbook | admission |
| wrap | ring |
| wrong-status | terminal |
| lost-signal | bell |
| survivor | exit |
| leak | lease |
| rollback | rollback |

## Execution after publication

Set CQ_REV to the full published SHA and run from this directory
in a clean checkout at that revision. Use a local 45-second deadline
per command, two invocations total, no network, paid runner or retries.
Only one child is live at a time. Expected raw output is below 32 MiB.
Preserve commands, platform, exits, stderr and hashes, including partial
streams. For storage compress raw.jsonl losslessly with gzip -n and
verify the decompressed hash. Keep failed rows and diagnostics.

```sh
timeout 45s /usr/bin/python3 -B host.py "$CQ_REV" > raw.jsonl 2> host.stderr
timeout 45s /usr/bin/python3 -B check.py "$CQ_REV" raw.jsonl > checks.jsonl 2> check.stderr
```

This experiment omits adversarial mutation, forced revocation, concurrent
races, physical accounting, fragmentation and reclamation latency. A fresh
zero-filled file cannot establish sanitization of a reused frame. One
batched signal does not measure kernel notification merging. Preserve
the separate OS-03 100-in-128 and sleep-race obligations at their original
scope. Stock endpoint integration and hardware measurements remain open.
