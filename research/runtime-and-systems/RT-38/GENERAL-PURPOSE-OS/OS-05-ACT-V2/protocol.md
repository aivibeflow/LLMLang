# RT-38 OS-05 · Prospective amendment for activation evidence

**os-namespace-routing/c1 · unmeasured revision 2.** The [original
run](../OS-05-ACT-C1/REPORT.md) stopped on control 3 when swapped waves
put a null cleanup in the first slot. Its checker failure and all original
files remain part of the record. This amendment asks two separate questions.
Does the historical trace satisfy the corrected ledger? Does a new host
execution satisfy that ledger under the same forced schedule?

## Inputs and scope

Archive commit and amendment baseline
`51d4a6868becc1c27311fae98bdf4ff6f9f9b444`.
Original registered subject `0627bb50de5e39eb856ea42f6c7add599d95adb6`.
The sole historical subject is [raw/attempts.jsonl](../OS-05-ACT-C1/raw/attempts.jsonl)
with SHA-256 `30bad8ba45d2f8c4b0a7bad3ee273ba30743b1a5c5fe4a0cfb6223793b683db2`.
Use its original script digests, UID 1000, Linux 6.18.64 and Python 3.12.16
when checking historical metadata. Never relabel it as a new run.

The fresh subject uses this amendment's published SHA and input hashes.
[host.py](host.py), [service.py](service.py), [fixture.json](fixture.json)
and [pin.py](pin.py) are byte copies of the registered files. Only the
protocol and [checker](check.py) change. Preserve the [original schedule
and limits](../OS-05-ACT-C1/protocol.md#fixed-schedule) on Linux CPython
3.10 or newer. Two pending admissions A then B share generation 1,
failure EACTIVATE and child exit 23. The binding must clear. B then A
share a fresh ready generation 2. A then B reuse it without launching.
Both parent pipes must be closed after each child exits, including final
shutdown with status zero. Require distinct admission threads on each
cold pair. Allow a single worker on the warm pair.

```mermaid
flowchart LR
    Old[Immutable historical trace] --> A[Archive check]
    Host[One fresh execution] --> B[Fresh check]
    A --> X[Historical verdict]
    B --> Y[Fresh verdict]
```

## Amendment and decision rule

The independent ledger imports no host or service implementation.
It shares metadata collection and recorded host fields. Check ordered
wave identity before inspecting cleanup. Validate receipt length, PID,
status, descriptor pair and two closure flags before extracting fields.
A missing or null first receipt must be rejected explicitly. Launch
and admission lengths are checked before indexing. Keep the original
13 mutations in order and append deletion of the first cleanup field.

| Control | Required reason |
|---|---|
| omit, duplicate | count |
| order | wave-order |
| revision, client, false-success, leak, stale-binding | wave 1 |
| two-leaders, early-ready, old-generation | wave 2 |
| warm-launch | wave 3 |
| wrong-exit | shutdown |
| missing-cleanup | cleanup-shape |

For each subject separately require clean acceptance, all 14 matching
ordered labels and reasons, and zero exits. Only deliberate Rejection
exceptions count. Any other exception, missing record or timeout leaves
that check unresolved. Inspect any clean mismatch against the original
predictions. Never use one subject to fill missing observations in the
other. A successful historical recheck cannot repair the earlier run.

## Once after publication

Verify the published amendment is reachable on the shared PR branch,
record both SHAs and use a clean detached checkout of the amendment.
From this directory run the two independent blocks once in the same
shell without errexit. One archive check (10 seconds) and one fresh pair
of host and checker (30 seconds, six requests, two child starts).
No further attempts or paid runners. Keep both output directories,
including errors, even on failure.

```sh
export OS05_ACT_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d)"
mkdir "$OUT/archive" "$OUT/fresh"
timeout 10s python3 -B check.py archive > "$OUT/archive/check.jsonl" 2> "$OUT/archive/errors.txt"
echo "$?" > "$OUT/archive/exit.txt"
```

```sh
timeout 30s sh -c '
  python3 -B host.py > "$OUT/fresh/attempts.jsonl"
  h=$?
  python3 -B check.py fresh "$OUT/fresh/attempts.jsonl" > "$OUT/fresh/check.jsonl"
  c=$?
  echo "$h $c" > "$OUT/fresh/exits.txt"
  exit $((h || c))
' 2> "$OUT/fresh/errors.txt"
echo "$?" > "$OUT/fresh/timeout-exit.txt"
```

Keep c1 open. This covers a scheduled Linux prototype only. Other
interleavings, owner resource limits, invalidation and live translator
timing remain untested. No LLMLang implementation or seL4 evidence follows.
