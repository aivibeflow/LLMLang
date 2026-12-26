# U147 · Fixed-width and Boolean constructor calls

This extends [checked I64 projected calls](implementation-074-projected-arithmetic.md)
at `ba72f03e27862d8348258789bf00c9766172a30d` in the unified conformance profile.

## Production route

* Resolve the implementation and identical required/provided contract pins
  through the portable direct catalog. Named replay uses the saved exact
  scalar signatures. Package admission resolves them again. The AST checks
  repeated pin consistency, nested result types and argument counts.
  Layout admission compares each physical parent leaf and destination
  against the selected revision, including sign, width and Boolean type.
* A terminating provider is a synchronous single return over a finite
  tree of bindings, literals, checked addition, subtraction, multiplication
  and division, comparisons and Boolean logic. The existing scalar verifier
  checks intermediate failures, short circuiting and the public postcondition
  over the provider's full declared domain. No errors are allowed. The
  existing exact-identity refinement route remains mandatory.
* Caller proofs bind each evaluated occurrence to a bounded slot of the
  declared type. Guard calls run before the two arms, operands left to
  right, and consumers after their operands. A Boolean result selects
  the whole record, a component or an individual scalar field. Lowering
  retains the source branch. The constructor query conditions nested
  preconditions and guarantees on the same Boolean slot, then checks
  each invariant at its declared boundary. No provider expression enters
  a caller premise.
* Public clauses use the typed scalar contract frontend. The SMT translation
  implements the same mathematical `quotient` as `boogie_lower.rs` using
  magnitudes and truncation toward zero. Its total contract value at zero
  is zero. A checked body division by zero still fails. Signed minimum
  divided by negative one also fails at the checked operation.

## Focused HTTP MCP evidence

`unified_projected_group.py` selects version
`1c1bb48c3ada7683ea87a66c3d0627520caf68e698218a4a9f43f1e9fd4a5d53`
with constructor ImplHash
`e69f5c362ad612aab57e1fc9e31c35e71915a999552b87f28d1ab934c3abfc5a`.
The constructor independently builds a copyable parent from two sibling
paths. Its 13 calls cover Bool and I8/I16/I32/I64/U8/U16/U32/U64.
A positive guard selects the square divided by its original input.
Zero selects a sibling value. Another call combines a qualified Boolean
with a comparison result. The U8 result composes a halving call with
`x - (x / 2u8) * 2u8` under the corresponding public quotient equation.

After authoring, repeated verification and commit, a clean Git checkout
is imported separately into File and SQLite. Each verifies again, checks
ordered guard and argument evidence at two destination boundaries,
recomputes BodyHash and ImplHash, reauthors the canonical text, checks
13 exact call edges and contract pins, and checks verified runs for 13
body conformance and 13 call compatibility obligations.

Per store seven authoring mutations cover missing implementation, wrong
contract, signedness of input or result, integer guard, nested Boolean
in an integer position and implicit loan. Seven programs fail verification
and commit. A non-strict guard or testing the wrong sibling admits a zero
divisor. A wrong Boolean field fails the write invariant. The independent
provider checks give source-confirmed witnesses for a false comparison
promise, zero denominator, I64 minimum divided by negative one and
overflow of an intermediate multiplication before division by two.
In these four cases the caller verifies under the advertised contract.

Four unchecked Linux x86-64 O0/O3 harness runs exercise both branches and
compare negative odd division, zero, U8 maximum, I8 minimum and U64 maximum
against independent expected values. They assume valid input records.

## Limits

The ordinary scalar reader explicitly rejects `x % 2u8` as an unsupported
operator. The canonical remainder node is restricted to positive literal
divisors on U8, U64 and USize, including the specialized framing renderer
in the RFC. The ordinary scalar reader, Boogie operator dispatch, replay
and native operand emitter lack a corresponding complete path. General
signed or variable-divisor remainder would also exceed that AST rule.
No new operator is admitted. The state solver has no USize or target-word
slot in this route. Arguments remain physical leaves or nested call results.
Fallible providers, arbitrary provider control flow, ownership, new
record_result clauses and implicit conversion remain outside this change.

## Reproduction

Eight library tests, eight server tests and five focused MCP scripts passed.

From `draft/build/server` with the existing proof tools installed, run

```sh
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked --features unified-conformance
(cd ../library && cargo test --locked --lib -- named_function_text::parent_record)
cargo test --locked --features unified-conformance --lib -- state_solver::projected_receipts contract_frontend::tests boogie_lower::tests verification_runs::tests::exact_observation record_mutation::evidence
for test in unified_projected_group unified_projected_calls unified_projected_arithmetic unified_explicit_parent unified_component_joins_e2e
do
    python3 -B tests/$test.py target/debug/llmlang-server || exit 1
done
```
