# T43. Binary search

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The P02 fixture with a sorted read-only view, an I64 key and a result type `Found(U64)` or `Missing`.

**Additional minimum capability.** Quantified predicates over ordered slices, machine index arithmetic, a decreasing measure and Lean source proofs.

## Inputs and inherited rules

The borrowed I64 view is nondecreasing and stable for the call. It can include duplicates and both signed extremes. For every valid view its length n fits U64 and all element addresses are representable. Use zero-based indices relative to the view.

## Assignment

**Change.** Implement `search(values, key)` with a half-open interval initially [0,n). While it is nonempty, inspect a central element using nonwrapping arithmetic. Either central index is admissible for an even width. For example, use `lo + floor((hi − lo) / 2)`. On equality return `Found` with that index. Otherwise discard the midpoint and the impossible side. Return `Missing` when the interval is empty. Do not require the first occurrence. Read only in the view, change no caller memory and terminate.

**Examples.** For `[-8,-2,7,11]` the key 7 gives `Found(2)` and 8 gives `Missing`. For `[3,3,3]`, index 1 is a valid match. Empty input always gives `Missing` without a read.

**Formal deliverable.** Supply a Lean kernel-checked proof tied to the exact typed SPG and contract. Prove that any possible match stays in the interval until a match is found, and that discarded regions exclude the key. Include witnesses for duplicates and absence, declared assumptions and axioms, exact dependencies and independent replay commands. Demonstrate rejection when an update can leave the interval unchanged. Report unsupported features explicitly.

**Contract obligations.** Guarantee an in-range equal element on success and absence over the entire input on failure. Prove safe midpoint arithmetic, strict decrease of interval width, bounded reads and the memory frame.

**Independent check.** Compare membership with a linear scan. Check returned indices against their elements, observe probes and verify interval updates separately. A search timeout alone does not demonstrate nontermination. Require a repeated nonempty interval witness for the defective update.
