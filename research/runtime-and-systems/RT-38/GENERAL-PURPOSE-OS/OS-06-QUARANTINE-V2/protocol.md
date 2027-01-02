# RT-38 OS-06 · Quarantine before counter reconstruction, revision 2

**os-recovery/c1 · prospective amendment.** Revision 1 stopped before
any observed pair because its Python lacked the seal constants.
Keep the [setup failure](../OS-06-QUARANTINE-C1/REPORT.md) at
`29a6cbd7e2e7a6bb9fad8651b74436981ff231c9` unchanged.
The [first quarantine protocol](../OS-06-QUARANTINE-C1/protocol.md)
was registered at `bcb0a109a6e8f9b94b860cf677aaeb60f4b45274`.
This revision changes interpreter selection, metadata checks and the
host prerequisites. The fixture, strict parser and independent oracle
including all mutations are byte copies. No historical pair exists.

## Environment qualification before registration

Only [qualify.py](qualify.py) was executed as a capability probe, using
`/usr/bin/python3 -B qualify.py` on a disposable empty memory file
without study inputs. The [receipt](qualification.json) records CPython
3.13.5 on Linux 6.18.64 x86_64, built-in fcntl and binary SHA-256
`889c603f0d17cb54060951bcf4c4f9b8c9ebd9e52b392c70209bbb9755d797d9`.
The native constants F_ADD_SEALS and F_GET_SEALS are 1033 and 1034.
The native seal bits SEAL, SHRINK, GROW and WRITE are 1, 2, 4 and 8.
MFD_ALLOW_SEALING is 2. The empty file went from mask 0 to 15 with
return code zero. No header substitutions or numeric fallback are used.

Before any case the runner repeats this empty-file probe once and writes
its JSON receipt as the first line of captured stderr. Require an exact
match, including zero file size, binary digest, platform, interpreter
paths and constants. No other stderr is expected. Both host and checker
require the pinned interpreter. Use sys.executable for all children.
On any prerequisite failure stop before collecting pairs. Preserve
the failed receipt and exits. Never fall back to writable inputs.

## Recovery question

Original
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
with the pinned system Python and memfd sealing. Six pairs, twelve child
processes, two seconds per child within thirty seconds overall. Preserve
the whole output directory including failures. No retries or paid runner.

```sh
export OS06_QUARANTINE_V2_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d)"
timeout 30s sh -c '
  /usr/bin/python3 -B host.py > "$OUT/attempts.jsonl"
  h=$?
  /usr/bin/python3 -B check.py "$OUT/attempts.jsonl" > "$OUT/check.jsonl"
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
