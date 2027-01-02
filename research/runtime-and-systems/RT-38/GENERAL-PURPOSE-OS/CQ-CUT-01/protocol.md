# RT-38 OS-03 · Completion delivery after a producer exits before signalling

Prospective **os-async-ipc/c1** comparison under [OS-03](../README.md#os-03-asynchronous-ipc).
Source inventory at `2a3720952fd8b85bb1027f64e72b0ab05c5c24f8` on PR #1098.
No study observations. Publish this protocol, [cases](cases.json), [host](host.py)
and [independent ledger](audit.py) before collecting any trace.

> Replay reordered replies, coalesced notifications, wraparound, queue saturation, cancellation and peer death against a separate operation model. Check terminal outcomes, authority transfer and buffer lifetime.

Can the consumer preserve every published outcome when the producer exits
after writing a strict prefix of reversed replies but before any eventfd
signal? In particular, can it retire only the remaining reads as peer-dead
after proving the reader has exited? [CQ-EVENTFD-01](../CQ-EVENTFD-01/REPORT.md)
identified this interruption. [CQ-LEASE-01](../CQ-LEASE-01/REPORT.md) covered
a death with no replies, [CQ-WAKE-01](../CQ-WAKE-01/REPORT.md) a live
sleeping waiter and an omitted recheck. Neither supplied this mixed cut
with live reader grants, late cancellation and buffer reuse. Retain those
prior results, including their negative controls and sleep limitations.

## Qualification and scope

Reuse the system Python SHA-256 and machine profile of the
[lease](../CQ-LEASE-01/cases.json) and [wake](../CQ-WAKE-01/cases.json)
experiments. Prior to registration, source and prerequisite checks found
the same interpreter digest as both pins, /usr/bin/python3 3.13.5,
Linux 6.18.64 x86_64, descriptor limits 16384/16384, procfs descriptor
access and the required API symbols. No study case or probe transfer ran.
Require assertions, a clean published checkout, standard descriptors
0, 1 and 2 only at each batch boundary, and soft limit at least 512.
Use only owned Linux objects. No network, root, platform changes, other
processes' files, external packages or paid runner.

## Exact schedules

Each row is a new forked worker, private Unix sequenced-packet socket,
nonblocking eventfd and shared anonymous mapping. One parent is the
supervisor and client. Generation is the one-based row index. The
single-byte tail and local head start at 254. There are 128 eight-byte
slots, indexed modulo 128. Advance cursors modulo 256. Slot fields are
little-endian generation u16, request ID u16 and result u32. Success
is 1, cancellation 2. Capture the complete image before publication,
at the cut, at readiness and after clearing. No signal carries a request ID.

| Row | Admissions | Published before gate | Signals | Worker exit |
| --- | ---: | ---: | ---: | ---: |
| burst | 100 | 100 | 1 | 0 |
| coalesce | 128 | 128 | 3 | 0 |
| before | 128 | 0 | 0 | 23 |
| one | 128 | 1 | 0 | 23 |
| split | 128 | 65 | 0 | 23 |
| all | 128 | 128 | 0 | 23 |

1. Reserve completion credit for IDs 1 through N. Retry N as a duplicate.
   At N=128 also refuse new IDs 129, 130 and 131 at admission, after
   cancellation acknowledgment and at the cut. The coalesce and all
   rows must fill the entire physical ring before consumption.
2. Create one distinct eight-byte memfd after fork per admission. The
   owner writes a generation/ID pair of little-endian u32 values.
   Transfer only its read-only reopen via SCM_RIGHTS. Close sender
   copies. Require the same device, inode, size and marker, O_RDONLY
   and EBADF for a positional write through each transferred descriptor.
3. Cancel N. Require an acknowledgment with a still-live reader probe
   and no released credit. Publish descending IDs, closing and probing
   each reader for EBADF before storing the record and advancing tail.
   N is cancelled if published. Send a late cancellation for N−1 when
   at least two records exist. That successful record must survive.
4. Before releasing the worker, require matching reader probes for the
   unpublished suffix, every credit still held, an empty bell and a live
   child by nonblocking waitpid. Then either finish all signal writes
   before polling, or exit 23 with the remaining readers still held.
   Poll the socket and bell for up to three seconds. On live rows,
   consume exactly one accumulated counter of 1 or 3 and then EAGAIN.
   On death require peer readiness, EOF, waitpid for the matching PID
   with raw status 5888 and two EAGAIN reads. Preserve the ring image
   across the gate. A pending notification is tested here. The separately
   recorded sleep witness belongs to CQ-WAKE-01.
5. Reject a stale generation. Drain by head and tail, preserving reverse
   order. Clear each cell. After EOF and reap only, retire the unpublished
   complement in original admission order as peer-dead, including a
   cancelled but never published request. Check exactly one terminal
   per admission. Reuse the owner buffer at settlement by writing and
   reading back generation + 100, preserving ID, then close it. Reject a
   duplicate terminal. Require no live reservations, zeroed slots,
   matching final cursors and original descriptor inventory. Normal
   workers stay live until the consumer requests shutdown.

```mermaid
flowchart LR
  A[Reserve and lend] --> B[Cancel and retain credit]
  B --> C[Publish reversed prefix]
  C --> D[One accumulated notification]
  C --> E[EOF and matching child exit]
  D --> F[Drain committed slots]
  E --> F
  F --> G[Retire any orphaned suffix]
  G --> H[Check ownership and inventory]
```

## Independent decision

The checker uses closed-form prefix and complement sets, constructs
absolute physical images starting at slot 126 and derives the operation
ledger separately from the host. Across each run expect 740 admissions,
422 published records and 318 orphaned reads. Require exact roster and
order and all raw checks on both runs. Compare logical outcomes per
matched row. PIDs and inodes are local to one batch. Require all 20
first-trace mutations rejected: omission, duplication, reordering, wrong
input pin, substituted object, writable reader, early refund, overbooking,
missing reader, missed late cancellation, wrong slot, signal count,
missing EOF, false exit, changed verdict, stale acceptance, double
settlement, wrong reuse marker, wrong cursor and descriptor leak.

A lost committed record, missed readiness, stale write, premature buffer
reuse or duplicate terminal falsifies the bounded candidate. Missing or
inconsistent evidence, an uncontrolled failure, failed mutation or timeout
precludes a positive verdict. Preserve all actual attempts. Seek separate
review before any c1 status change. No general ordering proof follows.
Linux counter accumulation differs from seL4 badge merging. This is a
gated userspace completion path with real Linux descriptor transfer.
No hostile peer, DMA, physical frame reclamation, arbitrary interleaving,
LLMLang binary, X64 proof or stock seL4 claim. Leave c2 open for matched
three-transport hardware measurements. No adoption under the
[X64 roadmap](../../RT-38-SEL4-X64-END-TO-END.md) or proposed
[ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Execution after publication

Confirm the full published SHA R on PR #1098. Use separate clean detached
worktrees at R for first and clean, and a fresh private OUT outside both
on /workspace/scratch. Capture argv, elapsed time, exits and stream hashes.
Stop after any process failure or timeout. One invocation per command,
no retries, no omitted rows, no post-observation changes.

```sh
D=research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-CUT-01
timeout -k 2s 45s /usr/bin/python3 -B "$D/host.py" "$R" first >"$OUT/first.jsonl" 2>"$OUT/first.stderr"
# Switch to the clean worktree at R.
timeout -k 2s 45s /usr/bin/python3 -B "$D/host.py" "$R" clean >"$OUT/clean.jsonl" 2>"$OUT/clean.stderr"
timeout -k 2s 30s /usr/bin/python3 -B "$D/audit.py" "$R" "$OUT/first.jsonl" "$OUT/clean.jsonl" >"$OUT/audit.json" 2>"$OUT/audit.stderr"
```
