# Scalar provider obligations on concrete sum paths

Parent `eea5701cf88d0c0813afc505a45008c61d960bbf`.
This extends [ordinary scalar verification of sum exits](implementation-073-075-sum-contracts.md)
for edition 2.5.8.1.1. The [HTTP MCP test](../build/server/tests/unified_sum_calls_e2e.py)
uses an imported Bool identity function. Its provider accepts every Boolean
and ensures `result == x`. The caller retains a requirement with precondition
`x` and postcondition `result`. A local provider requires `x` and ensures
`result`. The composite caller requires `fallback` and ensures `result`.

```
match gate {
    Some(enabled) => match outcome {
        Ok(value) if value => {
            let answer = supply::keep(value);
            return client::check(answer);
        },
        Ok(other) => fallback,
        Err(reason) => fallback,
    },
    None => fallback,
}
```

The guard establishes the imported precondition. The retained postcondition
then establishes the local precondition. An unguarded use on the false
successor fails even though the installed provider accepts false.

## Identities and verification

A local qualified name freezes at authoring to its one portable binding with
identical signature and contract. Explicit direct calls retain both hashes.
Package references retain the exact required interface, signature and
contract in the caller. Selection and compatibility proof stay with the
ordinary dependency machinery. Both text readers must reconstruct the same
typed tree. The positional ownership check runs before the scalar projection.
Only scalar slots are arguments. A call can initialize an immutable binding
or supply a scalar return. Each projected path uses ordinary scalar call IR
and its checked declaration. Calls force verification even without caller
clauses. A selected package provider must separately prove its implementation
and the refinement of the retained requirement.

For a bad branch, scalar witness replay can stop at the first exact bodyless
call, check its forwarded Bool or I32 slots and report the required interface
and contract. It cannot assume an imported result to confirm a later failure.
Unconfirmed solver errors remain blocking.

## Ownership and native execution

By-value ByteVec parameters can move into immutable locals. The positional
check consumes the old binding. Vectors cannot appear in predicates or be
observed by scalar providers. Native scopes retain ownership across explicit
returns and residual propagation. Calls propagate the checked scalar error
channel outside the user's Option or Result. No additional error conversion,
allocation operation or destructor authority is introduced.

The Rust witness observes deallocation of two nonempty buffers supplied to
the generated function. Before the first move, failure of `a?` releases the
second parameter then the first. After `let held = first;`, failure of `b?`
and normal completion release the local then the second parameter. These
observations cover the built-in owned vector. They establish no behavior for
user-defined destructors.

## Scope and reproduction

Use a unified-conformance build from `draft/build/server` and run
`python3 -B tests/unified_sum_calls_e2e.py target/debug/llmlang-server`.
The fixture exercises authoring, warm reuse, publication, canonical-text
replay, clean Git checkout imports in File and SQLite and Linux x86-64 O0/O3
builds. Dependency replacement and full matrix replay are separate work.
Existing generic declarations retain their prior policy. No sum selectors,
generic inference, arbitrary predicates on owners, implicit conversions or
new match syntax are admitted.

### Focused observations

The fixture's client revision is
`f9653bfd9cd0192222cd5d703852de1516b1c49522a8f9d1d16588147d70d315`.
The installed supply revision is
`bc1ba8ee081f0d80d8676ce78f06065b44cbd4eba0fd5cb7da14f98fc369e7ed`.
The six client checks include the local leaf. Four importing implementations
produce 56 target-specific compatibility receipts and four selected Linux
refinement contexts. Only the Linux x86-64 artifacts were executed.
A warm rerun recorded seven verdict hits and zero misses.

Seven authoring controls fail validation. Four concrete proof failures
produce confirmed witnesses and block commit, including the empty-contract
caller whose reachable application fails after two successful propagations.
Model completion of discarded payloads is recorded. Branch replay refuses to
use a completed symbol mentioned by the body or its entry conditions.
Weakening the retained guarantee to True changes the caller identity. The
provider still passes compatibility but the body obligation fails and
publication is refused with an inconclusive counterexample (UNKNOWN).
