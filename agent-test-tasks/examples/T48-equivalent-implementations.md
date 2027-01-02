# T48. Equivalent implementations

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Two empty implementations of the same capped account processor, one sequential and one operating on chunks of a read-only command stream.

**Additional minimum capability.** Prefix summaries, ordered event traces, checked signed differences and relational proofs for independently compiled typed bodies.

## Inputs and inherited rules

Opening balance `b` and capacity `c` are U32 with `b ≤ c`. Each command is `Credit(a)` or `Debit(a)` for a U32 amount, including zero. The stream contains at most 2³²−1 commands. It arrives as a finite sequence of chunks, also at most 2³²−1 in number, with arbitrary boundaries and empty chunks allowed. Indices start at zero in the flattened stream. Assume storage for the input and event trace.

## Assignment

**Change.** The sequential processor visits commands in order. A credit adds its amount and a debit subtracts it in mathematical integers. If the proposed balance exceeds capacity or falls below zero, keep the last valid balance, append `Rejected(index, High)` or `Rejected(index, Low)` respectively and stop. Otherwise commit that balance and append `Applied(index, balance)`, including for a zero amount. Return the final balance and the complete ordered event trace. Neither processor changes the input.

The second processor must compute each chunk's net signed delta and smallest and largest prefix deltas relative to zero, including the empty prefix. Use these summaries to certify whole valid chunks and locate the first failing chunk. Recover its earliest invalid command. Produce exactly the same observations as the sequential processor. Summarizing immutable later inputs is permitted. Later events or balance updates are forbidden after rejection. Expose both implementations and the summary function separately. Calling the sequential processor for the entire input cannot satisfy the chunk assignment.

**Examples.** With opening 4 and capacity 5, chunks `[[Credit(2),Debit(2)]]` give balance 4 and only `Rejected(0,High)` despite net delta zero. With opening 3, capacity 5 and chunks `[[],[Debit(3)],[Credit(5)]]`, return balance 5 with `Applied(0,0)` then `Applied(1,5)`.

**Formal deliverable.** Provide a Lean kernel-checked equivalence proof over the two exact typed SPG implementations, their contracts and dependencies, with checked correspondence to both decoded bodies. For every admitted stream and partition, prove both satisfy the specified sequential behavior. Exhibit nonvacuity with empty, successful and failing streams. Record assumptions and axioms, pin the environment and supply independent replay commands. Include negative controls for a net-only summary and a reordered trace yielding the same balance. Return `unsupported` for any unavailable binding or proof capability.

**Contract obligations.** Prove termination, representability of intermediate arithmetic, summary composition under concatenation, soundness and completeness of the chunk test, the first failure's absolute position, prefix effects and full trace equality. No intermediate wrap or implementation-defined overflow may determine a decision.

**Independent check.** Compare both results with an unbounded integer interpreter under repartitioning. Inspect each summary before comparing outputs. Exercise empty chunks, zero capacity, net-zero invalid chunks and a legal short prefix followed by an invalid suffix whose signed delta exceeds I64.
