# T54. Distributed payments

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** A payment service S and a recipient bank B have independent durable stores. Implement a transfer with escrow, cancellation and repeated delivery in a controlled simulator.

**Additional minimum capability.** Conditional durable writes, replayable messages, idempotent settlement, explicit failure boundaries and a cross-store conservation argument.

## Inputs and inherited rules

Run one payment with fixed ID p and amount m in 1–3. Initial balances are s in 0–3 at S and b in 0–3 at B. B has a cap of 4. The only other balance is escrow at S, initially zero. All quantities are integer units. There are no other payments or writers.

Start once. If s is below m, record final `Insufficient` without sending anything. Otherwise atomically debit m, place it in escrow and enter `Held`. Only S accepts a client cancellation, at most once after start. Each node step commits one local transaction. Crashes can occur between any two steps. A restart preserves durable records and messages. No local action may atomically update a remote store.

## Assignment

**Change.** While held, S may persist one decision. Cancellation wins if it arrives before dispatch, immediately restoring escrow to the sender and recording final `Cancelled`. Dispatch wins by recording `Sent` and an obligation to deliver p and m together. Later cancellation returns `TooLate` even after a refusal or final result. An insufficient start also makes cancellation too late.

While sent, S may send or resend the instruction. On first receipt B records `Credit` and adds m if its cap permits, otherwise `Refuse` with no balance change. That durable reply never changes. B may send or resend it after recording it. Duplicates repeat no monetary effect. On receiving the reply S atomically clears escrow and either records `Paid` for credit or restores m and records `Rejected` for refusal. Final results are immutable. Expose `Pending` for both held and sent.

Model channels as a set of two possible in-flight messages, instruction and the bank's actual reply. Sending adds the message, delivery consumes it, loss removes it. Repeated sends can recreate a delivered message. A crash and immediate restart is one step that preserves this set and both stores. Capture both stores and the messages after every step.

**Examples.** With (s,b,m) = (3,2,2), credit can be durable before S receives the reply. At that point balances are (1,4), recorded escrow is 2 and the client sees `Pending`. The two recorded escrow units no longer represent money in transit. Losing the reply cannot authorize a refund.

**Formal deliverable.** Kernel-check the local S and B transitions and exact typed SPG contracts in Lean, including retry frames, credit limits and settlement. Model all input triples, both durable states and the message set in TLA+. Check safety in TLC with unrestricted loss and restart. For eventual finality assume a suffix without loss or restart and weak fairness of dispatch while held, each pending send and each enabled delivery. Remove reply delivery fairness to exhibit a pending cycle. Give a concrete correspondence from each committed step to its Lean result and model action, with crash points on both sides of persistence. Independently replay both checks and a refund-after-dispatch counterexample. Report unsupported evidence explicitly. A finite protocol check cannot establish physical storage durability.

Provide exact SPG and contract identities, Lean sources and axiom report, TLA+ module and TLC configurations, tool versions, replay commands and checked traces. Record assumptions and the scope of each result separately. A finite TLC result covers only the declared bounds.

**Contract obligations.** At every step sender plus recipient plus escrow still economically outstanding equals s + b. Count recorded escrow only until B credits, or through refund when B refuses. Allow at most one immutable durable bank verdict. Without dispatch there is none. For a dispatched payment require exactly one under the progress assumptions. Credit and refund are mutually exclusive, each at most once.

**Independent check.** Reconstruct value from separate transaction logs. Force cancellation immediately before and after dispatch, replay instructions after credit, and lose the first refusal. Check the client result and per-site balances independently of the conservation sum.
