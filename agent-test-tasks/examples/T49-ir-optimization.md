# T49. IR optimization

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** An empty checked quotient routine and an interface to capture the typed intermediate representation (IR) immediately before and after a single optimization.

**Additional minimum capability.** Typed control flow, checked signed operations, explicit failure edges, ordered effects and replayable IR translation validation.

## Inputs and inherited rules

The arguments in order are I32 values `x,d,e` and Booleans `enabled,replace`. Division truncates toward zero. A zero denominator gives `ZeroDivisor`. Dividing the minimum I32 by −1 gives `Overflow`. Addition outside I32 also gives `Overflow`. The first error stops evaluation immediately and returns `Err(error)` with the exact event prefix already emitted. A normal result is `Ok(value)` with its exact event trace. Emission always succeeds.

## Assignment

**Change.** Implement the following source behavior. Always emit `Begin`. If disabled, emit `Skip` and return x successfully. Otherwise compute `q = x / d`, emit `First(q)`, choose denominator e when replace is true and d otherwise, then divide x by the chosen denominator to get r. Emit `Second(r)` before returning the checked sum `q + r`.

Capture the ordinary lowering containing both checked divides. Optimize the IR so when enabled is true and replace is false, execution reuses q after a successful first divide and executes exactly one divide. With replace true, compute the correct second quotient or failure for arbitrary e. For equal e and d on that path, one or two divides are permitted on success. Neither division may execute on the disabled path. Retain the checked final sum and event order. Show the original and transformed control flow and count executed divides on each successful path. Keep the source and its public contract fixed throughout this transformation.

**Examples.** For `(-7,3,0,true,false)` return `Ok(-4)` with `[Begin,First(-2),Second(-2)]`. Changing replace to true gives `Err(ZeroDivisor)` with `[Begin,First(-2)]`. For `(7,0,0,false,true)` return `Ok(7)` with `[Begin,Skip]`.

**Formal deliverable.** Bind the exact typed SPG, contracts and both actual IR artifacts through checked decoding. Give Lean kernel-checked proofs of source-to-original correspondence and original-to-optimized preservation for all input values, including termination and failure traces. Show nonvacuity on each branch and both error classes. List assumptions and axioms, pin the pass and semantics versions and provide independent replay commands. Include negative controls for an eagerly evaluated divide and a changed operand under a stale proof. Mark unsupported lowering or correspondence as `unsupported`.

**Contract obligations.** Establish dominance of the reused definition along the success edge and equality of its operands where reused. Preserve truncation, error precedence, checked arithmetic and ordered emissions. The optimized route may neither reach undefined integer operations nor justify an unchecked sum by assuming it fits.

**Independent check.** Decode both IR subjects, compare the branch traces and failure points with a mathematical interpreter and instrument divide counts separately from the semantic trace. Exercise both division errors and final addition overflow. A matching numerical result with the wrong events fails.
