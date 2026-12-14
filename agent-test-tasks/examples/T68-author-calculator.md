# T68. Author LLMLang Calculator contracts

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

## Assignment

**Change.** Submit only `contract.md`. Bind each operation to its supplied implementation identity. Give the complete helper contracts and the process contract, including the relation between each helper outcome and the observed result. State environment assumptions explicitly and distinguish what inspection can establish from what still needs evidence.

**Examples.** The bytes `+0008 / -3\n` produce `-2\n` on stdout. The bytes `5 / 0 extra` at EOF produce `invalid input\n` on stderr.

**Contract obligations.** Cover all four direct domains, precedence, extreme signed values, exact byte grammar, both streams and status. Preserve the supported observation boundary.

**Independent check.** Inspect the five exact identities. Test for lost errors, input truncation at a read boundary, leading zeros and a missing empty-stream guarantee on the unselected channel. Execution of sample cases alone cannot discharge the universal claims.
