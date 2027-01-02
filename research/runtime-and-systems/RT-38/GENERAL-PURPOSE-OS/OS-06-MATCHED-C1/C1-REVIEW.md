# OS-06 · Review of the six recovery policies

**os-recovery/c1 is met for the two serial Linux fixtures.** Together
with the [c2 review](../OS-06-GAP-C2/C2-REVIEW.md), this completes the
registered study. A restarted service could answer a query while its
state lagged behind effects already visible to the receiver. Replaying
output solely because a service cursor moved backward risks duplication.

The [registered test](../../../../research-management/registry/stage-6.json)
reads “Compare cold restart, reconstruction, checkpoint, journal, replica
and planned migration on a counter and a device operation. Reconstruct
retained state and rollback from independent logs.”

## Evidence for the decision

The [protocol](protocol.md) was published at
`fadb5d2f63e0fc5f3f66b580fc969eb9fce96d03`. The [raw observations](raw/attempts.jsonl)
first appeared at `e0e00780b64f4ff476dd0a070f36d9f65bc12058`.
Review verified ancestry, the absence of those observations at registration
and unchanged inputs, protocol, runner, workers and checker. The
[original report](REPORT.md#criterion-to-evidence-mapping) preserves the
pre-review status and maps each policy to its trace pair. Earlier unmatched
comparisons do not supply any of the twelve cells.

Each policy used the same three acknowledged operations within its subject.
Each numeric pair below gives **retained / rolled back** in the specified
unit. Rollback is the last endpoint value minus the published v2 state.

| Policy | Raw rows | Counter units | Terminal cursor bytes | Evidence available to v2 |
| --- | --- | ---: | ---: | --- |
| Cold restart | 1, 7 | 0 / 18 | 0 / 13 | No recovery input |
| Reconstruction | 2, 8 | 18 / 0 | 13 / 0 | Live register or receiver spool |
| Checkpoint | 3, 9 | 2 / 16 | 3 / 10 | Snapshot after operation one |
| Journal | 4, 10 | 18 / 0 | 13 / 0 | All three logged deltas |
| Replica | 5, 11 | 7 / 11 | 9 / 4 | Two deltas at the live standby |
| Planned migration | 6, 12 | 18 / 0 | 13 / 0 | Converted export after safe resumption |

Ten crash cases ended the source with code 41. In each planned migration,
an incompatible candidate rejected the old representation and exited 65.
The source resumed at its previous value. A second candidate staged a
converted export before orderly retirement and publication. These two
cooperative transfers test a different lifecycle at the same boundary.

The diagram shows the two independent endpoint histories and how each
was compared with the successor. No ACK value supplies an endpoint sample.

```mermaid
flowchart LR
  A[Parent samples private memfd] --> B[Counter history 0, 2, 7, 18]
  C[Raw PTY master reads] --> D[Byte history 0, 3, 9, 13]
  B --> E[Select history for this subject]
  D --> E
  F[Published v2 value] --> G[Locate retained prefix]
  E --> G
  G --> H[Subtract from last endpoint value]
```

The [frozen checker](check.py) verifies exact requests, captures, lifecycle,
prefix predictions, queries and cleanup. The separate post-run
[derivation](derive.py) instead locates the observed state directly in
the decoded samples or cumulative peer lengths, with no policy lookup.
It checks the read-only quote minus seven against that state. Both the
integration review and this replay reproduced the [table](table.txt)
byte for byte. The two histories have unique prefix values. For example,
the replica's position of nine matches the second PTY record, leaving
four bytes outside its service state. All thirteen bytes reached the peer.

## Reproduction and scope

Run the archive checks in a clean disposable detached checkout at the
result commit using Bash, Linux 6.18.64, UID 1000 and the pinned system
Python 3.13.5. No service processes are launched by this review.

```bash
set -eu
pin=fadb5d2f63e0fc5f3f66b580fc969eb9fce96d03
result=e0e00780b64f4ff476dd0a070f36d9f65bc12058
dir=research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-MATCHED-C1
out=$(mktemp -d /workspace/scratch/os06-review.XXXXXXXX)
git merge-base --is-ancestor "$pin" "$result"
test -z "$(git ls-tree "$pin" -- "$dir/raw/attempts.jsonl")"
git diff --exit-code "$pin" "$result" -- "$dir"/{protocol.md,fixture.json,worker.py,host.py,pin.py,check.py}
git archive "$result" "$dir" | tar -x -C "$out"
report="$out/$dir"
git checkout -q --detach "$pin"
export OS06_MATCHED_PROTOCOL="$pin"
(cd "$dir" && /usr/bin/python3 -B check.py "$report/raw/attempts.jsonl") > "$out/check" 2> "$out/errors"
cmp "$out/check" "$report/raw/check.jsonl"
cmp "$out/check" "$report/raw/audit.jsonl"
test ! -s "$out/errors"
/usr/bin/python3 -B "$report/derive.py" > "$out/table"
cmp "$out/table" "$report/table.txt"
/usr/bin/python3 -B -c 'import json,sys; rows=list(map(json.loads,open(sys.argv[1]))); print(len(rows[0]["accepted"]),sum("rejected" in x for x in rows))' "$out/check"
sha256sum < "$out/table"
git checkout -q --detach "$result"
```

Output gives accepted rows, rejected controls and the derived table digest.

```text
12 29
f8ee2d2806166cd4b97fb9600623ddda28ec199049758808b00da286c11af03a  -
```

The checker reproduced [all 29 rejections](raw/audit.jsonl), including
equal-length byte corruption and an altered retained value. The [host and
checker](raw/exits.txt), [wrapper](raw/timeout-exit.txt) and [archive
audit](raw/audit.exit) returned zero. The two incompatible imports were
planned controls. There were no extra runs or exclusions.

Each cell has one fixed schedule. The results give no performance ranking
or population estimate. The PTY is a Linux character device backed by a
surviving receiver. The spool and register are volatile. The checker
trusts host captures and cannot see transient changes between samples.
A fresh write after promotion, physical persistence, overlapping writer
authority and LLMLang/seL4 implementation remain outside this verdict.

```research-verdict
{
  "study": "os-recovery",
  "criterion": "c1",
  "protocol": {
    "commit": "fadb5d2f63e0fc5f3f66b580fc969eb9fce96d03",
    "path": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-MATCHED-C1/protocol.md"
  },
  "observations": [
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-MATCHED-C1/raw/attempts.jsonl"
  ],
  "independent_check": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-MATCHED-C1/check.py",
  "controls": "All 12 intact traces passed and all 29 mutations were rejected. Both incompatible candidates exited 65 before publication.",
  "paired_analysis": "Within each subject all six policies shared the same three operations. Cold, checkpoint and replica retained zero, one and two operations respectively. Reconstruction, journal and planned transfer retained all three.",
  "cost": "One local run within 30 seconds, 12 cells, 26 private children and 36 source operations including two migration cells with planned admission refusals. No retries, exclusions, human evaluation or paid runners.",
  "outcome": "Counter rollback was 18, 16 and 11 units for cold, checkpoint and replica. Corresponding PTY rollback was 13, 10 and 4 bytes. The other three policies had zero rollback on both subjects.",
  "limitations": "One serial schedule per cell with a surviving parent and receiver. No post-promotion device write, hardware durability, concurrent fencing or LLMLang/seL4 guarantee."
}
```
