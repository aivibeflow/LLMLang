# RT-38 OS-05 · Retained access after Linux pathname replacement

**Stage 6 · os-namespace-routing/c2 · partial evidence.** On this Linux
host the old read/write descriptor could still modify the original file
after the owner removed write permission and replaced its last name.
Conversely, restoring write permission on the replacement allowed a
fresh read/write open while the existing reader still failed to write.

## Registration and execution

The [protocol](protocol.md), [fixture](fixture.json), [host probe](host.py),
[checker](check.py) and [metadata code](pin.py) were frozen at
`24dcf1dbcb78d8667ccfec2a47f4be5b11114a9c`. Before the run, fetching
`refs/pull/1098/head` and `refs/heads/research/registry-completion-wave-1`
returned that same commit for both. Both ancestry checks passed. The
detached checkout was clean. Its tree was
`a0149d092b0e9e178cd7d30f8fec82e644e0962d`.

I ran the [registered commands](protocol.md#one-run-after-publication)
once under the 30 second limit, with no retries. A single owner (effective
UID 1000) used Python 3.12.16 on Linux 6.18.64. A and B were directory
descriptors in a private temporary directory under /tmp, in one process.
The [ordered snapshots](raw/attempts.jsonl) record every request, result,
input digest and open handle. Each handle array gives device, inode, mode
bits in decimal, link count, access mode (0 read-only, 2 read/write) and
the first three bytes.

## Observations

| Steps | Observed result |
|---|---|
| 1–4 | The owner opened A read/write and B read-only. Changing A to 0400 made a new read/write open fail with EACCES. |
| 5–8 | Replacing A's report dropped the original link count to zero. A new read/write open again returned EACCES. A read-only open saw DEF. Both B opens saw XYZ. |
| 9–12 | The unlinked original accepted a write and read back LBC. Writing via the replacement reader returned EBADF both before and after the owner changed its file to 0600. |
| 13–16 | A fresh read/write open succeeded. Its write became visible as PEF through both replacement descriptors. The old descriptor separately wrote QBC. B's reader returned EBADF on write and both B views retained XYZ. |

The three live objects were distinguishable throughout their overlapping
lifetimes. Device and inode below are local identifiers for this run.

```mermaid
flowchart LR
    Old[Old A read/write] --> X["39/150640 · QBC · zero links"]
    Name[A/data/report] --> Y["39/150644 · PEF"]
    Reader[A read-only] --> Y
    Writer[New A read/write] --> Y
    B[Both B readers] --> Z["39/150643 · XYZ"]
```

Five of seven opens succeeded. Two were denied by the observed permission
checks. Three of six positional writes transferred one byte each and the
three read-only attempts failed. Both mode changes and the rename
succeeded. These are counts from one ordered trace, with dependent steps.

## Independent check and implications

The registered ordinal ledger accepted all 16 steps and rejected all
12 [altered traces](raw/check.jsonl), including retargeting, changed
rights and stale reads. The [two program exits](raw/exits.txt) and
[wrapper exit](raw/timeout-exit.txt) were zero. [Stderr](raw/errors.txt)
was empty. No unexpected error occurred.

Run `python3 -B audit.py` here for the [archive-only audit](audit.py).
It recomputes the transition effects from path bindings, object modes and
access grants captured at open. It checks every snapshot, input digest,
control result and exit without invoking the probe. It agreed with the
ordinal ledger. Both checks share the fixture, Python and reported host
observations. They assign identities on first sight and check equality
and distinctness thereafter. Neither independently observes system calls.

The [earlier routing model](../OS-05-C1/REPORT.md) closed handles immediately.
For a Linux-compatible LLMLang facade, resolving the current name on each
write would select the wrong object. Recomputing access solely from the
current file mode would predict the wrong outcome in both directions.
A candidate contract should distinguish name resolution, live object
identity and the grant acquired at open. Explicit revocation needs its
own test.

**c2 remains open.** The two directories did not exercise separate
credentials, translator delegation or confinement. Next, compare a live
resolver with a bounded reference graph on cycles, parent traversal and
symlinks, retaining the old descriptor through a rebind. This Linux trace
establishes no LLMLang implementation, seL4 isolation or ADR-084 proof.
The c1 obligations remain unchanged.
