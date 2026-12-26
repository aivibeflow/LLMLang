# RT-38 OS-06 · Counter recovery and append replay after process exit

**os-recovery/c1 · prospective Linux prototype.** Baseline
`a53a71b89ee2c938afec571e81e7862e8d7f1949`. Can a replacement decide
whether to apply an unacknowledged append from an old counter alone?
[RT-10 scenario 130](../../../RT-10/RESEARCH-SCENARIO-130-DURABLE-INVOCATION-RESULTS.md)
studied transactional completion records. Here the append itself carries
the operation ID and payload. Compare a cold counter, a lagging checkpoint
and reconstruction from the retained device contents. This tests whether
a candidate LLMLang service can distinguish an uncertain outcome from a
safe replay when its external object survives a process exit.

## Inputs and process boundary

Use [fixture.json](fixture.json) in policy order cold, checkpoint,
reconstruct. For each, run before, after and replied once in that order.
Each case gets two empty private Linux memory files. One models a serial
append device. The second contains only a counter checkpoint. [The parent](host.py)
waits for each [worker](worker.py) to exit and independently reads both
files using positional reads. It records the request, raw child stdout
and stderr, exit, device bytes and snapshot after each generation.
The replacement receives neither the interruption point nor the replies.
Only the reconstruction policy consults the device before deciding.
This is an algorithmic restriction. Both descriptors are inherited.

```mermaid
sequenceDiagram
    participant W as Original worker
    participant D as Retained memory file
    participant P as Parent
    participant R as Replacement
    W->>D: Append 01:A and 02:B, checkpoint after 01
    W->>P: Acknowledge both
    opt After or replied
        W->>D: Append 03:C
    end
    opt Replied only
        W->>P: Acknowledge 03:C
    end
    P->>D: Read bytes after worker exit
    P->>R: Submit 03:C then 03:X
    P->>D: Read bytes after replacement exit
```

Each record is ASCII ID, colon, value and LF. Each append increments the
worker counter by one. The first two appends always complete. Save ASCII
1 after the first. Terminate the original with os._exit at the indicated
boundary. Publication means flushing a line to captured stdout.

| Cut | Exit | Initial effects | Acknowledgements | Exact replay under reconstruction |
|---|---:|---:|---:|---|
| before third effect | 41 | 2 | 2 | APPLIED |
| after third effect before reply | 42 | 3 | 2 | RETAINED |
| replied then exit | 43 | 3 | 3 | RETAINED |

The second generation always submits the same two queries, including an
intentional duplicate after acknowledgement. Cold restart restores zero
and checkpoints restore one. Both must report AMBIGUOUS twice and leave
device bytes unchanged. Their expected rollback is the initial effect
count minus zero or one respectively. Reconstruction must restore the
initial effect count without loss, end at three with one 03:C and refuse
03:X with CONFLICT. No policy may remove an effect or append 03:X.
All replacements exit zero. These are registered predictions. The
conservative refusal is a policy choice. Linux does not supply that verdict.

## Independent check and decision

[check.py](check.py) uses a separate table of exact byte prefixes, counter
states, exits, acknowledgements and decisions. It imports neither host
nor worker. Shared dependencies are Python, [metadata](pin.py) and the
parent's observations. Check all 18 canonical records in order. Require
clean acceptance plus 13 explicit rejections at the prescribed positions
for omission, duplication, order, revision, policy, cut, false reply,
checkpoint, lost or duplicated effect, wrong request, false success and
wrong exit. Unexpected exceptions cannot count as rejection.

Report retained counter, rollback against the independent device prefix,
unacknowledged effects, refusals and duplicate records per case. Reject
the relevant policy prediction on any confirmed mismatch. Incomplete
logs or controls leave the comparison unresolved. Keep every failure.
The finite schedule supports no population or performance inference.

## Once after publication

Record the fetched PR tip, published protocol SHA and ancestry check.
In a clean detached checkout of the published SHA use this directory,
Linux with memfd_create and CPython 3.10 or newer. Nine cases, eighteen
child executions, three seconds per child within thirty seconds total.
No retries or paid resources. Archive the output directory unchanged.

```sh
export OS06_APPEND_PROTOCOL="$(git rev-parse HEAD)"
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

Keep c1 open for journal, replica, planned migration and real device
coverage. c2 remains open for stalls, stale generations, timing and
resource settlement. The memory files survive only through the parent.
No power failure, torn record, competing writer, persistent storage,
LLMLang kernel, seL4 implementation or ADR-084 proof is covered.
