# ADR-045/046 shared inputs and borrowed cursors

The unified profile now accepts a shared parameter alongside one
independent owned sum, under the existing empty-contract checks.

```text
<T>(anchor: Shared<T>, item: Option<T>) -> Option<T>
{ let payload = item?; Some(payload) }

<T>(anchor: Shared<T>, item: Result<T,T>) -> Result<T,T>
{ match item { Ok(anchor) => Err(anchor), Err(reason) => Ok(reason) } }
```

The declaration has one abstract binder. The lexical binding in the
first arm of the second example moves the Ok payload. The outer anchor
remains a loan, including in the sibling arm. The named projector and
callable source checker reconstruct the same typed body. Canonical
validation reserves the first binding ID but leaves it out of the active
value environment. There is no read, copy, address-taking, capture or
move of that slot. The only exits carry owned sums, including the None
exit of propagation. No borrow can be retained beyond the call by
these bodies. This argument uses the closed body grammar and exact
replay. Empty contracts do not promise an identity or tag relation.

A tail call forwards the existing shared parameter, with injective
argument slots and exact substituted types. Both the abstract header
and closed caller retain the shared role. Only the inner value type
can be an explicit specialization argument. Linux lowering emits a
reference to that type and passes the existing reference unchanged.
No general borrowing coercion, mutable input, returned Shared value,
recursive instantiation, payload capability or inference follows.

## Reproduction

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_borrow_inputs.py "$server"
python3 -B tools/bootstrap/check_sum_ownership.py "$server"
python3 -B tools/bootstrap/check_sum_constraints.py "$server"
python3 -B tools/bootstrap/check_forwarding_sums.py "$server"
```

The [MCP check](../../tools/bootstrap/check_borrow_inputs.py) compares
File O0 and SQLite O3 after clean Git import and process restart. It
recomputes seven call obligations per selection. One edge forwards a
binder. Six specialize the two paths at ByteVec, Option<ByteVec> and
I32. Replacing flip changes the four imported contexts, including
three unchanged keep bindings in that package. The three local call
obligations and all caller implementation identities remain stable.
Stale build inputs, transplanted obligations, a wrong pin, eight invalid
declarations and eight invalid calls fail on each store.

| Selection | VersionHash |
| --- | --- |
| Initial provider | b90693aa42a9c4c74544c8978cb7c0f33bfef1fa78c5d3f9637a3b4be90148a6 |
| Replacement | 1ed108543c571c5f79cc4a1018f9c17c56336baa50be3bb3bf77ea7b9cc22511 |
| Caller with separate exact import pins | dcb9e22504873bee3b9c3e97e5d320497ae0cb7d54896ad4a25b97e577bd3e2d |
| Temporary combined iterator witness | 0faaa58ddea372527fdee34398a48a200db000fed806ecb62ed1ab2ba5ff0335 |

The combined ledger digest is
`c7bf3db5340990f9668fc46fd598996785ea167d43c1b85b261d5a6a381a0051`.

## Exact lifetime boundary

The existing stdlib.iter implementation
`5ecd24bdd0b10bca494c39e2a66fbd719fd63e87b55913e16c600b395e4d934f`
has one Sequence source. The native signature ties the iterator and
its shared items to that source by lifetime elision. stdlib.next
`1eda5da52fce5accec677611290fdbdfe6ddb45040b5ed2d3ba64d56065949ac`
borrows the iterator exclusively for a single event. Each provider has
verified body conformance and public refinement. A second source, a
changed source role and a mismatched element fail admission.

Standalone rlibs share a Rust crate identity. The test selects the
identical keep0 implementation, obligation and context alongside the
two cursor providers in a single temporary MCP build. It changes no
maintained package. Rust drives iter, next and keep0 over two non-Copy
vectors and observes both yielded references after dropping the cursor.
The references still identify the source elements. Normal mutation is
possible after last use. Rust separately refuses a reference escaping
the sequence and mutation while a yielded reference remains live.

The chain driver and allocation observations are unchecked native
evidence. The source proofs cover the exact providers and the explicit
shared call edge. They do not verify a general LLMLang iterator-chain
caller, arbitrary returned lifetimes, allocator behavior, termination,
or correctness of compiled code.
