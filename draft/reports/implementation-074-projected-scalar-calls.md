# U147 · Pure scalar calls in qualified parent construction

This extends [explicit parent construction](implementation-074-explicit-parent.md)
at `f8819dc9e75d457b36eaaae9d51bd4c8eaac66db` in the unified conformance
profile. For example, a destination member can use
`family::copy(family::pick(child.right.amount, child.left.amount))`.
Local lookup freezes the selected portable implementation and exact
required contract. Canonical text retains direct pins. Each typed node
has its own ordered operands and signature. The dependency graph and
named reference table deduplicate identical pins.

## Admission and proof

This route requires nonempty I64 actuals from qualified physical scalar
paths or earlier nested results. The ordinary synchronous I64 provider
must return a parameter or integer literal directly. This restriction
establishes purity and excludes failure operations for the scalar ABI.
Only identical required and provided contract pins are admitted. Each
rule must be one whitespace-separated comparison of parameters or
canonical decimal I64 literals, with `result` on the left of each
postcondition. At least one postcondition is required.

Every occurrence creates a separate bounded result in left-to-right
operand order, before its consumer. The construction query starts with
the existing child invariants and checks each destination boundary.
Working backwards over the calls, replace each goal G with
`(guard ⇒ pre) ∧ ((guard ⇒ post) ⇒ G)`. The guard conjoins enclosing
branch choices. Thus a provider cannot justify its own precondition,
and inactive calls provide no result facts. The root proof covers call
preconditions. Provider body checks and compatibility remain independent.
Exact call sites, rules, guards, operands and result places enter the
projected premise digest and are compared on history replay.

## Focused evidence

| Function | ImplHash |
| --- | --- |
| copy | `d7e65ac6805822e284a6734d631fd0126dc8f6689a5ed9b1e28ae4e62792d190` |
| pick | `f857cc74c10c46626f7588cbea6f414fdcb6d8d93a1fc330a284e4b1eaacf377` |
| fromleft | `7b558650ba8ccb691f6d0e03be6f0f63d7eb462dca765db428713309132b9ef8` |
| guarded | `493c88b000c3839ab7b2adf29c49eb55090d0285f4a7c0a5b98d6f186f65f406` |

`unified_projected_calls.py` verifies twice, commits, restores a clean
Git checkout to File and SQLite, verifies again and reauthors both
constructors. Each store checks canonical BodyHash and ImplHash, graph
edges, four compatibility claims with verified runs and four construction
checks with three or six ordered sites per constructor. A contradictory
nested guard keeps an otherwise invalid call inactive.

Each store refuses six authoring mutations covering a missing pin,
changed contract, wrong arity, absent name, ambiguous field and loan.
Four further programs fail verification and commit per store. Swapping
same-type operands violates the outer call precondition. A reachable
else arm fails at flag false. Weakening a guarantee to `result <= x`
admits a negative result countermodel at the base boundary even though
the implementation returns x. A provider returning zero for `result == x`
fails with a source-confirmed postcondition counterexample while both
caller checks pass under that guarantee.

Four Linux x86-64 O0/O3 harness runs across both stores checked six
result pairs each against independent expectations. Native observations
are unchecked. The emitter preserves nested evaluation and consumes
the infallible provider's internal Result wrapper.

All eight focused library tests, six server tests and five MCP scripts passed.

Run from `draft/build/server` with the existing proof tools available.

```sh
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked --features unified-conformance
cargo test --locked --features unified-conformance --lib -- state_solver::projected_receipts record_mutation::evidence verification_runs::tests::exact_observation
for test in unified_projected_calls unified_explicit_parent unified_component_joins_e2e unified_counted_scalars_e2e unified_nested_failure
do
    python3 -B tests/$test.py target/debug/llmlang-server || exit 1
done
(cd ../library && cargo test --locked --lib -- named_function_text::parent_record)
```

General scalar arithmetic bodies, fallible or owning calls, dynamically
selected providers, implicit conversion, bare parent extraction and
new record_result relations remain outside this route. No edition,
foreign authority, Darwin execution or full matrix claim.
