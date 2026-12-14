# T44. In-place sorting

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The P03 fixture with an exclusively borrowed mutable array and observations of reads and writes.

**Additional minimum capability.** Mutable slices, multiset reasoning, frame checks and Lean proofs for nested iteration.

## Inputs and inherited rules

Use a valid I64 array of length n and two U64 offsets with 0 ≤ lo ≤ hi ≤ n. The length and valid address calculations are representable. Every I64 value, including duplicates and signed extremes, is legal. The caller grants the routine access only to the half-open interval [lo,hi). The array remains live and no other writer runs.

## Assignment

**Change.** Implement `sort_range(values, lo, hi) -> Unit` in place with a constant number of scalar temporaries, no allocation and no recursion. Return normally with the selected interval in nondecreasing order. Preserve the exact number of occurrences of every value inside it. Preserve all caller memory outside the interval and never read or write an element there, even temporarily. Empty and one-element intervals must terminate unchanged.

**Examples.** Sorting [1,5) of `[8,4,-1,4,0,-6]` gives `[8,-1,0,4,4,-6]`. Sorting [2,2) of the result has no effect.

**Formal deliverable.** Give a Lean kernel-checked theorem about the exact typed SPG body, contract and observed memory effects. Prove ordering, multiset equality to the entry slice, access bounds and termination of each loop. Provide legal empty and duplicate-rich witnesses, all assumptions and axioms, pinned dependencies and commands for independent replay. Include a negative control producing sorted output with a lost duplicate. Report unsupported fragments explicitly.

**Contract obligations.** Exclude changes to multiplicity even if the set, length and sum agree. Show the frame holds throughout. Check for unsigned underflow on empty intervals and when moving toward the lower bound.

**Independent check.** Use an independent frequency map and adjacent comparisons, with guarded offsets and a write monitor. Challenge a set-only invariant and an implementation that restores a changed guard. Check the source proof covers the same observations.
