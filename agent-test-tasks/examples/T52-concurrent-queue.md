# T52. Concurrent queue

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Implement a two-slot FIFO with delayed publication. Three producers P, Q and R each submit one distinct value named after the producer. Two consumers C and D compete to take items.

**Additional minimum capability.** Atomic reservation, generation-checked slot reuse, explicit cancellation and a traceable projection from physical slots to logical queue order.

## Inputs and inherited rules

Initially both slots are free and the next sequence is 0. Producer outcomes are independently fixed to publish or cancel. The harness orders attempts, resolutions, takes and stale replays. A step is atomic. Observe the slots, next sequence, producer states and a single ordered delivery log containing consumer and value. No producer may start a second request.

## Assignment

**Change.** On a successful reservation, allocate sequence n, increment the counter and assign slot n modulo 2 to that producer. Return a token containing the producer and n. A producer can reserve only while unassigned. A failed reservation leaves it unassigned. Return `Full` without consuming a number if two sequences remain outstanding. A slot stays occupied while its sequence is outstanding.

For each reserved token, resolve once to a published value or a cancelled marker according to its input. A mismatched or already resolved token returns `Stale` with no effect. Discard consecutive cancelled markers at the head immediately after every resolution or removal. A cancelled tail behind a live head still occupies space.

Either consumer may take the head. Return `Empty` for no outstanding sequence and `Waiting` for an unresolved head, even if a later item is published. Otherwise atomically remove the published head and append one delivery. Unsuccessful takes leave the log unchanged.

**Examples.** P reserves 0, Q reserves 1 and publishes first. C sees `Waiting`. P cancels, freeing slot 0. R reserves 2. Replaying P's token returns `Stale`. D can take Q before R resolves.

**Formal deliverable.** Kernel-check in Lean the exact typed SPG bodies and contracts for token validation, head removal and cancellation trimming, including wrap to a reused physical slot. In TLA+ model all eight outcome choices, sequences 0–2, next counter 0–3, both consumers and all interleavings. TLC must check safety without fairness. For eventual drain require weak fairness of each producer's successful reservation and resolution and of a successful take by either consumer collectively. Removing resolution fairness must expose a stalled head. Give the correspondence from the Lean-checked slot updates to each logical action and log append. Independently replay the proofs, TLC runs and a counterexample for validation by slot alone. Report unsupported evidence explicitly and leave the affected claim open.

Provide exact SPG and contract identities, Lean sources and axiom report, TLA+ module and TLC configurations, tool versions, replay commands and checked traces. Record assumptions and the scope of each result separately. A finite TLC result covers only the declared bounds.

**Contract obligations.** Outstanding sequences form a contiguous suffix of reservations with at most two entries. Deliver each published value at most once in reservation order, skipping only cancelled entries. A successful claim and its log entry are indivisible.

**Independent check.** Replay a logical list with pending entries. Race both consumers, cancel a tail first and resend a removed token after slot reuse. Verify order and producer status even for histories with identical output counts.
