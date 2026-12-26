# Explicit sum propagation and scalar failures

Base `92b052d5cdba7fbbe350cd54a429d079dce674a3`. Absence from the
[named corpus](implementation-073-075-ast-vocabulary.json) does not imply
a missing wire tag. The base already had v1 try expressions, discarded
expressions, fail statements, single-input pure propagation and a checked
scalar failure route. This change keeps their wire and hash domains.

## Two distinct exit paths

Under [ADR-034](../adr/034-built-in-function-prefix.md), an explicit
`return builtin__fail("InvalidInput");` belongs in package `builtin`.
The package check now visits tagged statements as well as positional
ones, including unbound functions and nested branches. The active size
fixture now declares its explicit failure in that package. The existing
scalar verifier still checks each error guard and normal postcondition.
A free-standing `fail` call has no new spelling. The specialized
`CheckedScalarError` payload remains inferred only in an outcome match.
There is no conversion between that channel and a user sum.

The [named reader](../src/library/named_function_text/parametric_sum.rs)
extends [by-value generic sums](implementation-073-075-parametric-sums.md)
and the concrete Option of Bool and Result of Bool and I32 route.
Each question mark consumes a live slot with the complete enclosing sum
type, including both Result arguments. An immutable binding keeps the
success payload. A discarded success drops at statement end. A success
constructor can take the attempt directly. Exhaustive tail matches can
carry these steps in an arm. Concrete inputs must all have the declared
sum type and the concrete body must contain a propagation.

The server independently reprojects the printed source, checks exact
typed tree equality and requires the empty contract. The
[exit checker and lowering](../src/server/structural_result/propagation.rs)
track positional moves separately per arm and emit one match per attempt.
Failure returns the original Err payload or None immediately. Ordinary
scopes implement [ADR-063](../adr/063-structure-cleanup.md) destruction
order. No trait conversion, capability on a type variable, unsafe code,
generic call specialization or behavioral proof for arbitrary sums is
introduced. Native witnesses instantiate providers from the Rust client.

## Focused evidence

Build the locked llmlang-server binary with unified-conformance in
`draft/build/server`. Run each driver with Python 3 and the binary path.

* [Propagation](../build/server/tests/unified_propagation_e2e.py) checks
  eight bodies, positional ASTs, hashes, trivia replay and sixteen
  refusals including a nonempty contract. Each native run compares 125
  Result and 18 Option outcomes and observes 22 non-Copy ownership paths,
  including all four exits of a three-input provider.
  Version `1e1822931561b1811164e9eb81aa5a5f2f0996783fd8807afc99abad83d04b0e`.
* [Failure](../build/server/tests/unified_fail_e2e.py) checks InvalidInput,
  DivisionByZero and ArithmeticOverflow with exact labels, positional
  trees and hashes. Wrong-package and invalid argument controls fail at
  apply. A reversed guard fails verification and commit.
  Version `f813202e978f5194701bb15ca5984ee6ad44c396e993531d64db0d87283240b5`.

Both drivers recover identical function rows and versions from Git in
fresh File and SQLite stores and execute Linux x86-64 at O0 and O3.
Existing size, two single-input sum, eleven generic provider and nested
cleanup probes also passed. This is focused coverage only.
