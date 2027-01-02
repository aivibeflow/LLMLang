# RT-38 OS-06 · Quarantine before counter reconstruction

**os-recovery/c1 · prospective extension.** Baseline and original
[append report](../OS-06-APPEND-C1/REPORT.md) revision
`69c5b10b0eddb4d1e8696b52f7fb1595e24cf2c1`. The original [protocol](../OS-06-APPEND-C1/protocol.md)
at `08480af175dd6f074bcc60cb646d161fbef75680` compared recovery
from complete unique records. Its conflict was a later request. Here
the input itself can contain two different values for the same ID.
Does rebuilding an ID map preserve enough information to refuse
uncertain state before publishing a counter to LLMLang clients?

## Frozen inputs and alternatives

[host.py](host.py) seeds one private Linux memory file per ordered
[fixture](fixture.json) and seals writes, growth, shrinkage and further
seal changes before either child. Require F_GET_SEALS equal to 15.
Record the exact bytes before and after each child. No external device,
repair, truncation or append is allowed. The script provides the same
sealed descriptor as the unused checkpoint argument. Both requests
refer to an ID present in every fixture. A changed postimage or an
unexpected write error fails the comparison.

Compare the unmodified [original worker](../OS-06-APPEND-C1/worker.py)
in generation 2 reconstruction mode, SHA-256
`5db841ba68efadcae0692d9b84f94bbcdc64e5874b2fc5c6dcbfad243d682ded`,
then [strict.py](strict.py). The latter requires two ASCII digits, a
colon, one uppercase ASCII letter and LF per record. Each ID must be
unique. Any incomplete or repeated record quarantines the entire file.
Quarantine means a null restored count, two QUARANTINE verdicts and
exit 20. The strict worker has no append operation. This choice sacrifices
availability even when identical duplicates could be harmless.

```mermaid
flowchart LR
    S[Seed and seal private bytes] --> L[Original reconstruction]
    S --> F[Strict framing and ID check]
    F -->|valid| C[Publish count]
    F -->|uncertain| Q[Refuse entire file]
    L --> O[Independent byte and verdict ledger]
    C --> O
    Q --> O
```

All cases start with `01:A` and LF. In the table + means concatenate
and LF is byte 0a. Query 02:B then 02:X. R means RETAINED and C means
CONFLICT. The original predictions use split lines and last value by ID.
Original exit is zero. The clean strict result must match count 2 and RC.

| Case | Suffix | Original count | B then X | Strict status |
|---|---|---:|---|---|
| clean | 02:B LF | 2 | RC | CLEAN |
| missing-lf | 02:B | 2 | RC | INCOMPLETE |
| partial | 02: | 2 | CC | INCOMPLETE |
| conflict-bx | 02:B LF + 02:X LF | 3 | CR | CONFLICTING_ID |
| conflict-xb | 02:X LF + 02:B LF | 3 | RC | CONFLICTING_ID |
| identical | 02:B LF + 02:B LF | 3 | RC | DUPLICATE |

## Decision and bounded execution

[check.py](check.py) uses a literal hexadecimal ledger and response
table independent of the two parsers. It shares [metadata](pin.py),
the host observations and Python. Require all 12 ordered rows including
request, exit, stderr, two responses, bytes and pins. Require explicit
rejection at the registered position for all 12 mutations covering
omission, duplication, order, revision, subject, seals, completed input,
lost refusal, inverted duplicate order response, false acceptance,
appended bytes and incorrect reason. These are in-memory evidence edits.

Reject a recognition prediction on a confirmed mismatch. A published
counter on damaged input falsifies strict quarantine. A clean refusal
also fails. Report each pair separately. Missing observations, unexpected
exceptions or incomplete controls leave the comparison unresolved.

After publication record the remote tip, published SHA and ancestry
check. In a clean detached checkout of that SHA run once here on Linux
with CPython 3.10 or later and memfd sealing. Six pairs, twelve child
processes, two seconds per child within thirty seconds overall. Preserve
the whole output directory including failures. No retries or paid runner.

```sh
export OS06_QUARANTINE_PROTOCOL="$(git rev-parse HEAD)"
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

Keep c1 and c2 open. Preconstructed byte strings model damaged input.
This cannot measure torn-write frequency, persistent storage behavior,
recovery on mutable media, power loss, LLMLang implementation or seL4
assurance. Journal, replica and planned migration still need comparison.
