# T60. Specify checked lowering

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The read-only [existing lowering project](projects/lowering.py) and its frozen public API.

**Additional minimum capability.** Quantification over machine inputs, checked arithmetic and observation of ordered effects.

## Inputs and inherited rules

The compiler takes a program and emits a program for the same register machine. The optimizer `lower(program)` runs before any initial register value is known. The machine function `run(program, initial)` is a frozen observer. Only the contract of `lower` is in scope.

- R1. A program is a tuple of zero to six instructions. An instruction is `("add", d)` with a signed eight-bit integer d or `("emit", t)` with integer tag t in {0,1}. Signed eight-bit values range from −128 to 127 inclusive. All such programs are admitted.
- R2. Start with any signed eight-bit integer and an empty trace. Addition uses mathematical integers. The first out-of-range sum stops execution with `("Overflow", None, trace)`. Emit appends the pair (tag, current value) without changing the value. Completing the program returns `("Ok", final value, trace)`. Trace is an ordered tuple including repetitions.
- R3. For each admitted program, lowering terminates deterministically without any external effect or mutation. Its result is a legal program no longer than the input and contains no addition of zero.
- R4. For every allowed initial value the two programs have identical complete observations under R2. All output encodings meeting R3 and R4 are acceptable. Machine steps are unobservable except through the stated observations.

## Assignment

**Change.** Write only `contract.md` for `lower`. Specify the relation between the source and every permitted output independently of the optimizer's choice of rewrites.

**Examples.** An empty program stays empty. For `[add 0, emit 1, add 4]`, one valid result is `[emit 1, add 4]`. Both versions at initial 123 return 127 with trace [(1,123)]. At initial 124 both overflow after the same event with value 124.

**Contract obligations.** Cover both outcomes, ordered prefixes at failure, the full integer domain and the encoding restrictions. Assess the frozen optimizer separately from the required relation.

**Independent check.** Use an independent interpreter on all 256 initial values for each selected program. Distinguish cancellation of opposite deltas from a safe same-sign merge. Include repeated tags, a lost error and an output that is equivalent but longer.
