# Explicit type equality and fixed Result payloads

[ADR-046](../adr/046-generic-user-functions.md) gives repeated uses of
one binder the same resolved type. It gives that binder no operation for
comparing its values. [ADR-054](../adr/054-structure-operations-and-object-behavior.md)
requires an exact structure selection and retention of applicable
invariants. It leaves general template constraints and instantiation
rules open. An I32 or record chosen at a downstream call cannot justify
using that capability in an unconstrained declaration.

## Verified subset

The [scalar observer proof](implementation-046-contracts.md) now includes
Result pairs with the same binder in both positions or with one fixed
Bool or I32 and one binder. For example, the declarations below all
specialize to the same parameter types when T is I32.

```text
<T>(item: Result<T,T>, value: I32, other: I32) -> I32
<T>(item: Result<T,I32>, value: I32, other: I32) -> I32
<T>(item: Result<I32,T>, value: I32, other: I32) -> I32
```

The [named reader](../src/library/named_function_text/sum_call.rs)
retains the three different abstract headers. The substitution checks
each occurrence against the ordered explicit tuple. The caller still
needs the exact selected implementation, contract and dependency inputs.
The wire reader recovers the abstract signature even for a scalar return.

In the [solver projection](../src/server/structural_result/observer.rs),
every sum has a private constructor bit. A fixed payload has an additional
arbitrary value of its declared sort. Only its own arm can bind it. The
inactive payload cannot affect the return. Matching a repeated abstract
binder exposes no scalar value. Even in a closed caller the position of
a fixed payload is determined from the checked declaration and argument
permutation. A local call forwards these private components. An imported
call consumes only the visible public relation. Both routes require
separate provider conformance and caller obligations.

For Result<Bool,T>, the accepted single Boolean success guard reads the
actual Ok binding. Failure of that guard takes the ordinary Ok suffix.
Err bypasses both success arms. The two source readers check the same
canonical match, including its fallthrough, before projection. The
single-guard limit is checked before normalization. This extends neither
the public predicate vocabulary nor the set of operations on T.

The test declarations require nonnegative value and other, and guarantee
a nonnegative result. Returning an arbitrary fixed I32 payload instead
fails on a negative input on either side. No invariant on that payload
is implied by a particular successful specialization.

## Simultaneous failure

The previous probe returned UNKNOWN because the diagnostic reader only
replayed the singular Boogie disposition. [Replay](../src/server/boogie_report.rs)
now separates models under the plural disposition too. The verifier,
query inputs, proof keys, timeout and positive acceptance gates are unchanged.
For the swapped tail call with requires `value >= 0` and ensures
`result == value`, one replay supplies a negative callee argument. A
second supplies legal arguments but a permitted callee outcome violating
the caller guarantee. Both are confirmed contract witnesses.

The second replay is limited to a single exact observer tail call with
variable arguments. It checks the interface identity, orders and types
the forwarded arguments, and tries scalar values of the result type
already present at the call. It checks both preconditions, the callee
guarantee and the failed caller guarantee. This demonstrates a gap in
the modular implication. It makes no assertion about observed machine
execution. Unconfirmed models remain inconclusive. A unit control checks
message isolation across models and truncated input.

## Checks and remaining scope

[The ordinary MCP test](../../tools/bootstrap/check_sum_constraints.py)
rebuilds [five exact edge receipts](implementation-046-constraints.json)
for four portable providers, an imported generic forwarder and four
explicit Linux callers. File/O0 and SQLite/O3 each recover the packages
from clean Git in a fresh daemon and run nine native assertions. Native
execution remains unchecked. The two stores reproduce the same ledger.
Each store exercises 15 refusals including two false payload guarantees,
three inaccessible contract operands, three illegal operations on T,
the simultaneous failure, a different package's version, four malformed
or mismatched instantiations and a truncated obligation table. The prior
replacement test covers stale build inputs and transplanted runs.

The minimal open language question is what evidence, if any, a declaration
can require for a payload operation. For instance, a function comparing
two T values would need an explicit operation with a specified relation
and a proof obligation binding it to each selected instance. A field
projection would need a named layout and invariant requirement. Neither
has been added. Public predicates naming a match-local binding or an
internal tag still fail. A public relation describing an active payload
would require defined constructor and selector semantics in the contract
language. No edition, active catalog or proof schema changed.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- boogie_report::tests
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_sum_constraints.py "$server"
python3 -B tools/bootstrap/check_sum_contracts.py "$server"
```
