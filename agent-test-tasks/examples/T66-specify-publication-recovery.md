# T66. Specify publication recovery

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The read-only [publication service](projects/recovery.py) represents durable storage as an immutable tuple. A driver serializes concurrent calls at their storage steps. The Python functions describe a single step each.

**Additional minimum capability.** History invariants, idempotency, crash boundaries and a shared order for overlapping observations.

## Inputs and inherited rules

- R1. A request is (key, expected base revision, payload). Keys and payloads are nonempty strings. Revisions are unbounded nonnegative integers. The log starts empty. Valid logs are finite with unique keys and base i−1 in entry i, numbering from 1. Payloads may repeat. The revision is the length of the log.
- R2. `recover` reads the durable log without changing it and returns its revision with its last payload, or `(0,"root")` for the empty log. There is only one active publication per package. Restart retains exactly the durable log.
- R3. First look up the key anywhere in the log. An exact repeated request returns `Published` with its original entry number. A used key with any changed argument returns `KeyConflict` with the current revision. Neither case writes.
- R4. A new key with a mismatched base returns `Conflict` with the current revision and leaves no reservation. Otherwise append exactly the request and return `Published` with the new revision. Preserve all earlier entries.
- R5. `stop` is `none`, `before` or `after`. The last two model an interruption before the atomic decision or after that decision but before the reply. Both lose the reply (`None`). The first interruption leaves the log untouched. The second retains the decision's exact durable effects. The driver receives the durable log even when the caller receives no reply.
- R6. Every finite history of publications, recoveries and retries must admit one order of atomic steps respecting nonoverlapping calls and restart boundaries. Entirely overlapping invocations can run in either order. The order must explain all replies, durable prefixes and the final log together. A call interrupted before its decision has no effect. Every uninterrupted call terminates. There are no other effects.

## Assignment

**Change.** Submit only `contract.md` specifying `publish`, `recover` and their joint history under R1–R6. Include interrupted operations, competing writers and subsequent retries. Leave all source files unchanged.

**Examples.** From empty, publish `(x,0,A)` with `after`. The reply is lost. After restart `recover` returns `(1,A)`. Retrying the identical request returns `Published(1)` without appending.

**Contract obligations.** Distinguish original and current revision, key reuse and base mismatch, lost acknowledgment and lost update. Admit either legal winner while excluding incompatible observations.

**Independent check.** Compare complete histories to a serial oracle. Enumerate both writer orders with both interruption cuts. Repeat reads after restart and retry an earlier key after at least one subsequent publication.
