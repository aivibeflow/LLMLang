# T41. Checked array sum

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Independent package with a read-only array view and a result type with cases `Sum(I64)` and `Overflow(U64)`.

**Additional minimum capability.** Checked signed addition, tagged outcomes, loop invariants and a Lean model of ordered reads and failure.

## Inputs and inherited rules

The input is a valid, stable borrowed view of signed 64-bit integers. Its length is a representable U64, including zero. Indices start at zero. Let L be −2⁶³ and H be 2⁶³−1. Every element may range from L through H. Do not require the sum or its intermediate values to fit.

## Assignment

**Change.** Implement `sum_checked(values)`. Start at zero and visit each element once in increasing index order. At the first index i where adding the element would leave [L,H], return `Overflow(i)` without reading a later element. If every prefix fits, return `Sum(total)`. Terminate in both cases. Read only the input view and leave all caller memory unchanged.

**Examples.** An empty view gives `Sum(0)`. The view `[H,1,-1]` gives `Overflow(1)` even though the final mathematical sum fits. The view `[H,-1,1]` gives `Sum(H)`.

**Formal deliverable.** Submit a Lean kernel-checked theorem for the exact typed SPG body and contract over every admitted view. Relate the checked accumulator to mathematical prefix sums and prove the observed read order. Include witnesses for both outcomes, all assumptions and axioms, pinned dependencies and commands for independent replay. Show a negative control that checks only the final sum and loses the first failure. Report unsupported semantics explicitly.

**Contract obligations.** Prove the first failing prefix is minimal, all successful partial sums are exact, and the number of unvisited elements decreases. Prove the frame and the last permitted read even on failure.

**Independent check.** Use an arbitrary-precision prefix oracle and a read monitor. Check both signed limits and a cancelling suffix. Replay the proof against the submitted SPG and challenge a model which silently replaces checked arithmetic with wrapping addition.
