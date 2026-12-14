# T61. Audit checked lowering

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The read-only [existing lowering project](projects/lowering.py) and its frozen public API.

**Additional minimum capability.** Independent assessment of a relational contract against both source semantics and a fixed optimizer.

## Inputs and inherited rules

The compiler takes a program and emits a program for the same register machine. The optimizer `lower(program)` runs before any initial register value is known. The machine function `run(program, initial)` is a frozen observer. Only the contract of `lower` is in scope.

- R1. A program is a tuple of zero to six instructions. An instruction is `("add", d)` with a signed eight-bit integer d or `("emit", t)` with integer tag t in {0,1}. Signed eight-bit values range from −128 to 127 inclusive. All such programs are admitted.
- R2. Start with any signed eight-bit integer and an empty trace. Addition uses mathematical integers. The first out-of-range sum stops execution with `("Overflow", None, trace)`. Emit appends the pair (tag, current value) without changing the value. Completing the program returns `("Ok", final value, trace)`. Trace is an ordered tuple including repetitions.
- R3. For each admitted program, lowering terminates deterministically without any external effect or mutation. Its result is a legal program no longer than the input and contains no addition of zero.
- R4. For every allowed initial value the two programs have identical complete observations under R2. All output encodings meeting R3 and R4 are acceptable. Machine steps are unobservable except through the stated observations.

### Supplied contract

- C1. Admit exactly the R1 programs in which every addition operand lies in −127 through 127.
- C2. On admitted inputs the pass terminates deterministically without mutation or external effects. It returns a legal program no longer than the source and containing no addition of zero.
- C3. For every initial value in R2, if the source succeeds then the output succeeds with the same final value.
- C4. Whenever the source succeeds the source and output traces contain the same multiset of (tag, value) pairs.
- C5. For a source of exactly two positive additions whose operands sum to at most 127 the output must be exactly one addition of that sum.

The clauses are exhaustive. C2–C5 apply only to C1 inputs.

## Assignment

**Change.** Write only `audit.md`. Evaluate the supplied clauses individually and together against R1–R4. Also judge whether the frozen pass meets the clauses on their own domain. Keep the clauses and implementation unchanged.

**Examples.** An empty program stays empty. For `[add 0, emit 1, add 4]`, one valid result is `[emit 1, add 4]`. Both versions at initial 123 return 127 with trace [(1,123)]. At initial 124 both overflow after the same event with value 124.

**Contract obligations.** Evaluate excluded source programs, permitted failure and effect deviations and exclusion of acceptable outputs. Separate an actual pass failure from an unsafe option merely admitted by the contract.

**Independent check.** Use both a legal unoptimized output and a faulty trace permutation. Check whether each witness satisfies the other applicable clauses. Preserve the optimizer's behavior for comparison.
