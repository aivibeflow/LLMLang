# RT-38 OS-05 · Retained descriptor rights across rebinding

**os-namespace-routing/c2 · unmeasured protocol.** Baseline
`4d5d85ecc3c8de35c78726e4fb5511a8c590ebd8`.
The [serial model](../OS-05-C1/REPORT.md) closed every handle immediately.
[RT-10](../../../RT-10/RT-10-POSIX-FILE-IDENTITY-2026-11-25.md) distinguished
replacement, offsets and slot reuse. Here the question is whether a live
grant survives both a permission reduction and replacement, and whether
expanding permissions grants an existing reader write access. A runtime
that resolves the name again or derives descriptor rights from current
file mode would give different answers. This informs the LLMLang handle
contract without deciding it.

## Host fixture and independent predictions

Use one non-root Linux owner, CPython 3.10+, a private directory in /tmp
and two directory descriptors A and B. They select relative paths in one
process. They provide no sandbox or separate credentials. The sole ordered
input is [fixture.json](fixture.json). The two reports start at mode 0600,
next at 0400. Names denote distinct regular files. All reads and one-byte
writes use offset zero. Observe every live handle after every operation.

```mermaid
flowchart LR
  Old[Old A descriptor RW] --> X[ABC original]
  A[A/data/report] -. before .-> X
  A -->|after rename| Y[DEF replacement]
  R[Reader R] --> Y
  W[Later writer RW] --> Y
  B[B/data/report and both B handles] --> Z[XYZ sibling]
```

[host.py](host.py) issues real host calls. In each handle array record
device, inode, permission bits, link count, access mode and three bytes.
Open, chmod and replacement report zero for success. Writes report bytes
written. Errors use errno names. [check.py](check.py) imports no producer
logic. It uses a fixed ledger of grant intervals and expected bytes,
assigning arbitrary device/inode pairs by first observation and requiring
three distinct identities while all remain live. Shared dependencies
are Python, the request list and [input metadata](pin.py).

| Steps | Required observation |
|---|---|
| 1–4 | A opens RW, B opens R. Restrict A to 0400. A fresh RW open fails with EACCES. |
| 5–8 | Rename next over A's report. Original has zero links. Fresh RW fails with EACCES, R sees DEF. B reopens the same XYZ. |
| 9–12 | Old writes LBC. Reader writes fail with EBADF both before and after chmod to 0600. |
| 13–16 | Fresh RW updates both replacement views to PEF. Old writes QBC independently. B's R write fails with EBADF, both B views retain XYZ. |

Require exact agreement for all 16 requests, results and postconditions.
The clean trace must pass and all 12 single controls in check.py must
fail. These cover omission, duplication, order, stale revision, wrong
client, false open, retargeting, lost write, extra rights, changed write
verdict, sibling corruption and stale data. A complete counterexample
rejects the corresponding prediction after independent inspection.
If the clean trace fails, controls are not run and the claim stays open
pending diagnosis. Missing data, unexpected privilege, unsupported calls
or missed controls leave the comparison unresolved. Retain every failure.

## One run after publication

Verify the published commit is reachable on the shared PR branch, record
both SHAs and use a clean detached checkout of that protocol commit.
From this directory run the following once. No retries, paid runners or
timing comparisons. Archive the whole output directory with the report.

```sh
export OS05_C2_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d)"
timeout 30s sh -c '
  python3 -B host.py > "$OUT/attempts.jsonl"
  h=$?
  python3 -B check.py "$OUT/attempts.jsonl" > "$OUT/check.jsonl"
  c=$?
  echo "$h $c" > "$OUT/exits.txt"
  exit $((h || c))
' 2> "$OUT/errors.txt"
echo "$?" > "$OUT/timeout-exit.txt"
```

This finite trace cannot establish revocation semantics, OS isolation,
an LLMLang or seL4 implementation or any proof under proposed ADR-084.
Keep c2 open for cyclic delegation, parent traversal, symlinks and live
resolver integration. No c1 decision changes.
