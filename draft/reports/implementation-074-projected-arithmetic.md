# U147 · Checked arithmetic in explicit ancestor construction

This isolated extension of [projected scalar calls](implementation-074-projected-scalar-calls.md)
starts at `da51b49552c4ea1f09ac474045f8ef5e0e92b544`. It retains the
existing named direct-call representation and the unified conformance gate.

## Scope and proof obligations

An admitted portable synchronous I64 provider has a single return of a
finite expression tree. Only parameter and integer leaves and checked I64
addition and subtraction are allowed. Structural descent terminates with
no calls, branches, loops or suspension. The ordinary scalar body proof
checks each intermediate operation against the signed bounds. Any
overflow reaches an error outcome, which cannot satisfy the accepted
error-free contract. Even a declared overflow alternative disqualifies
the provider from this constructor path.

The shared scalar contract compiler parses each exact rule. The projection
maps formal names to argument slots and translates mathematical integer
addition and subtraction under the six existing comparisons. Each clause
must be a single comparison. Each postcondition must compare the result
on the left. At least one is required. The selected required and provided
contract hashes must agree. The caller uses only those public clauses.

The test constructs an independent positive parent. When the flag holds,
the parent's amount is `delta(advance(child.left.amount), child.left.amount)`.
The child contract gives 0 through 5 for this amount. The advance public
precondition bounds the mathematical sum x + 1 by I64 maximum.
Its guarantee supplies the first operand of delta. The latter requires
x ≥ y and y ≥ 0 and promises x − y. The other arm computes the base id
through stable, whose body evaluates (x − 1) + 1 for x ≥ 0, and separately
advances the left amount. Four guarded places retain evaluation order,
including two distinct advance occurrences. Both destination boundaries
use the existing weakest precondition and input assumptions.

## Reproduction

Run from `draft/build/server` with the existing scalar proof tools.

```sh
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked --features unified-conformance
cargo test --locked --features unified-conformance --lib -- state_solver::projected_receipts contract_frontend::tests scalar_backend::tests boogie_lower::tests verification_runs::tests::exact_observation
for test in unified_projected_arithmetic unified_projected_calls unified_explicit_parent unified_local_identity_e2e
do
    python3 -B tests/$test.py target/debug/llmlang-server || exit 1
done
```

Four focused server unit tests and all four HTTP MCP scripts passed.

The HTTP MCP test authors, verifies twice, commits, restores a clean Git
checkout separately on File and SQLite, verifies, recomputes the canonical
BodyHash and ImplHash, checks dependency edges and reauthors named text.
Each store checks three exact body conformance runs and three call
compatibility runs in addition to the current verification.

| Identity | Digest |
| --- | --- |
| family VersionHash | `bb8ee2971fc15da1f51c71c7b0ce68c247c1ca2578178994ac95653bde72cedc` |
| guarded ImplHash | `69378f05de5ae9aceb33cc1182aa158b551e6b12f0ed4899b003a7f439340b80` |
| advance ImplHash | `aa8d0686457b79aa816996d9948c88e66a8b669b4b531ce7960f10df1657e9b5` |
| delta ImplHash | `784335d992da4e0fec3504468b84d182d4f4230b63e8d9bca9bb03a200cab66c` |
| stable ImplHash | `7d31c55ca11838437bc4294608d2d58869e40cd9fcaf8eeb7bd964d5fecac72b` |

Per store, missing implementation and mismatched contract pins and a
provider declaring ArithmeticOverflow fail authoring. Six programs fail
verification and commit.

* Swapping the two I64 delta operands fails its precondition on the true arm.
* Advancing the unbounded nonnegative sibling fails on the false arm at I64 maximum.
* The weak guarantee result ≤ x + 1 permits a negative destination amount.
* Returning x − 1 under the promise x + 1 fails independent body verification.
* Computing (x + 1) − 1 or (x − 1) + 1 without a domain restriction fails
  at I64 maximum or minimum respectively. These and the wrong-result case
  have source-confirmed provider witnesses while the caller checks pass.

Four unchecked Linux x86-64 native observations at O0/O3 across both
stores check six independently expected result pairs each, including
zero and I64 maximum base ids. These witnesses assume valid record inputs.
Multiplication, division, Boolean-result calls, general control flow,
fallible and owning providers remain outside this path. No new record_result,
implicit parent conversion, edition, ownership or foreign policy is adopted.
No Darwin execution or full matrix.
