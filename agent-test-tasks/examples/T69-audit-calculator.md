# T69. Audit LLMLang Calculator contracts

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The [frozen LLMLang Calculator](projects/calculator.json) contains five canonical function records from project 0003. Inspect the decoded `canonicalBody` strings. The four arithmetic helpers take two I64 operands. A call in the entry body names the helper by its `implHash` and the required contract by a second hash. Treat hashes as opaque references. Do not fetch any other files.

**Additional minimum capability.** Specification of checked arithmetic and the relation between helper outcomes, parsing and visible process behavior.

## Inputs and inherited rules

Use the following profile for this study. The environment supplies a finite byte stream, adequate memory, correct library operations, successful output and eventual progress after any read interruptions. Observe the first record's result, stdout bytes, stderr bytes and exit status. Physical read-ahead is outside the observation. Helpers are observed separately on direct calls.

- R1. A record ends immediately before the first LF byte or at EOF. Ignore later bytes. Split on runs of ASCII space, horizontal tab and CR, allowing these at both ends. Require exactly three tokens, operand, operator and operand. No other separator is allowed.
- R2. Operands consist of an optional single plus or minus followed by at least one ASCII decimal digit. Leading zeros are allowed. The value must be in [−2^63, 2^63−1]. The operator must be exactly one of `+`, `-`, `*` and `/`. Any malformed record gives `invalid input` before arithmetic is considered.
- R3. Every helper admits all I64 pairs, terminates without side effects and returns either an exact value or a named error. Addition, subtraction and multiplication use mathematical integers. Division by zero returns `DivisionByZero`. Otherwise the quotient truncates toward zero. An unrepresentable result gives `ArithmeticOverflow`. Interpret the helper bodies with these checked LLMLang arithmetic semantics.
- R4. For a valid record, use the result of the helper selected by the operator. On success write the canonical signed decimal value and one LF to stdout. Use no plus sign, excess zeros or negative zero. Leave stderr empty and return status 0.
- R5. On failure keep stdout empty and write exactly one diagnostic followed by LF to stderr. Use `invalid input` for R2 including malformed tokenization, `division by zero` for `DivisionByZero` and `arithmetic overflow` for `ArithmeticOverflow`. Return status 1.
- R6. The entry terminates for every stream in this profile. Its visible result must be independent of how successful reads partition that stream. Require no writes beyond R4–R5. No rule here constrains a broken output device.

### Supplied contract

These candidate clauses are the entire proposed contract for this review. Their local notation stands for the five operations in the supplied project.

- C1. Use R1 and R2, except that each operand may contain at most 19 digits including leading zeros. Invalid records fail before dispatch.
- C2. All helpers admit all I64 pairs, terminate and have no side effects. Addition, subtraction and multiplication return the exact mathematical value when representable and `ArithmeticOverflow` otherwise.
- C3. Division by zero returns `DivisionByZero`. Every other quotient rounds down to the greatest integer at most the mathematical quotient. Return `ArithmeticOverflow` for an unrepresentable quotient.
- C4. Valid records use the selected helper. On success, require exactly R4. On failure require status 1 and the exact diagnostic with LF on stderr per R5. Stdout on failure may contain any bytes.
- C5. Require R6 for partition independence and termination. Only the two output streams may be written. Output constraints are exactly those in C4.

## Assignment

**Change.** Submit only `audit.md`. Review the proposed clauses against all six rules and separately assess the frozen bodies under the given profile. Distinguish failures of a helper specification from failures propagated to the process. Do not infer proof coverage from a hash.

**Examples.** At EOF `27 / 4` prints `6\n` and succeeds. The record `xyz / 0` fails with `invalid input\n`.

**Contract obligations.** Check the proposed relation on direct inputs and the composition of all clauses on streams, including examples the supplied implementation would never emit.

**Independent check.** Inspect admitted lexical forms, negative nonintegral quotients, extreme values and unconstrained output. Distinguish the actual implementation from any behavior permitted by the specification.
