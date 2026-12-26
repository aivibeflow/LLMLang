# Concrete sum control flow in ordinary scalar verification

Parent `73567273d4b6eb3bd9e3ab61d8e7c7404784ab74`.
The [named match and propagation route](implementation-073-075-guarded-sums.md)
now accepts scalar clauses on concrete providers. The prior empty-contract
restriction remains for generic providers and for structural record moves.

## Predicate scope

[ADR-037](../adr/037-scalar-contract-language.md) defines scalar predicates.
[ADR-039](../adr/039-unified-compilation-and-contract-verification.md)
permits a rule to mention a subset of the checked signature's parameters.
The fragment mixes Option of Bool and Result of Bool and I32 with Bool and
I32 inputs. A tail match can also return Bool or I32. Each requires clause
can name the scalar inputs. Each ensures clause can additionally name
a scalar result. An arm guard reads its bound Boolean in the program.
The verifier uses that guard as a path condition.

For example, the [MCP fixture](../build/server/tests/unified_sum_contracts_e2e.py)
requires `fallback` and ensures `result` for this Bool observation.

```
match choice {
    Some(on) if on => return on,
    Some(off) => fallback,
    None => fallback,
}
```

Returning `off` on the second arm breaks this promise at Some(false)
with a true fallback. The positive and negative bodies have distinct
implementation identities. A public contract admitting false fallback
also fails refinement against the original provided precondition.

The source predicate grammar supplies no selectors for these sums and
no arm-local contract names. A sum-returning implementation can constrain
scalar inputs on every exit. It cannot assert a scalar postcondition on
the returned sum. In particular the explicit Result error constructor
is a returned value. No conversion to a checked scalar failure is made.

## Proof boundary

The [projection](../src/server/structural_result/proof.rs) first requires
exact named replay, typed AST agreement and the existing positional exit
check. The ordinary proof view expands each concrete input into a Boolean
tag and its scalar payload variables. Each valuation denotes one valid
value. Inactive payloads are ignored. All valuations of each active
payload are represented, including every I32 error. Guard failure uses
the verified plain suffix, with a fresh scope for each arm. Each failed
attempt exits before the continuation. The private Boolean result for
sum returns records only the success tag. The predicate scope check
excludes this result and all generated variables, including for public
refinement. Private components cannot serve as a scalar call signature.

The [ordinary backend](../src/server/scalar_backend.rs) compiles the
resulting scalar branches and emits its usual Boogie body, domain and
refinement obligations. The report and counterexample arguments use the
private scalar variables. A false tag selects None or Err. Neither the
stored signature nor the implementation, contract and binding identities
are replaced. No new evidence format or cache namespace is introduced.
These leaf providers have no dependency calls. Their concrete payloads
have no destructors. The existing generic non-Copy exit witnesses remain
separate native controls, without any new generic proof claim.

## Focused replay

From `draft/build/server` run the following commands.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_sum_contracts_e2e.py target/debug/llmlang-server
```

The five body and public refinement pairs verified with Boogie source
SHA-256 `ec1f029fc14132fa22cd739da301bf8d78b82ebf658cb83fc0c16b61a9ec756a`.
A warm verify and commit had zero verdict misses. Three body changes,
three changes to provided preconditions and one broader public contract
each missed the verdict cache and failed both verify and commit. The six
body failures yielded confirmed counterexamples. Nine malformed predicates
or moves failed at apply.

Named replay and both clean Git imports retained version
`6a1876666ec1f0314a4726c0a6d86a1b6e4bb62a22c71ebf1f351648aa3d9b71`
and every function row. Each store reverified the restored workspace,
refused a changed binding, a wrong version and an unexpected import,
and executed 67 native comparisons per Linux x86-64 O0 and O3 build.
