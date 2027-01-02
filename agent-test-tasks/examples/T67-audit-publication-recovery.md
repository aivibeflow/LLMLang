# T67. Audit publication recovery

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

### Supplied contract

- C1. Use the inputs, log invariants and recovery rule of R1–R2. Preserve all earlier entries. Uninterrupted calls terminate and have no effects beyond the specified log and replies.
- C2. A used key is resolved first. Any differing argument gives `KeyConflict` at the current revision. An exact replay gives `Published` with any revision between its entry number and the current revision inclusive. Neither writes.
- C3. For a fresh key, a mismatched base gives `Conflict` at the current revision without any write or reservation. A matching base appends exactly this request and returns `Published` with the new revision.
- C4. A stop before the decision returns no reply and changes nothing. A stop after the decision retains the decision and loses the reply. A normal call returns its answer. A restart restores the durable log.
- C5. For each observed call individually, some sequential ordering of the calls using C1–C4 must explain that call's reply and its resulting log. For each observed durable prefix and the final log, some such ordering must explain that observation. Each ordering respects real time and restarts. Ignore the other observations when checking a single observation.

## Assignment

**Change.** Submit only `audit.md` assessing the supplied clauses against R1–R6. Evaluate individual operations, allowed histories and the limits of what the unchanged source can establish about its driver. Keep the clauses and service unchanged.

**Examples.** After a successful publication of `(a,0,X)`, a different request `(a,0,Y)` returns `KeyConflict(1)`. The log retains its sole entry. Repeated recovery returns the same active revision and payload.

**Contract obligations.** Separate universal agreement on one history from individually explainable observations. Judge whether each permitted response in the replay range has the required meaning.

**Independent check.** Use late retries, multiple fresh writers from one base, distinct legal serial histories and incompatible replies. Check whether a defect applies to the supplied clauses, to the frozen functions or to an unobserved external driver.
