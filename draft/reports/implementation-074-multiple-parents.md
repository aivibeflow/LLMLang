# U147 ordered copies of composed children

Parent `74e7af18590a1e6de2c63e7522f69310f72f751f`. The implementation
uses [ADR-054](../adr/054-structure-operations-and-object-behavior.md#composition-inheritance-and-specialization)
and the existing unified-conformance named AST on Linux x86-64.

## Scope and proof

Ordered constructors and qualified scalar reads already used distinct
physical paths. The earlier multiple-value route required a flat layout
and the solver looked up composed predicates only in parameter zero.
The new route reuses the selected physical walk for each immutable input.
It rejects missing selections, noncopyable components, cleanup, resource
authority and unsupported contract kinds. Every leaf and rule keeps its
argument index and qualified path. The coverage check independently
compares the declared boundary with the rule, in addition to the
whole-input or whole-result phase and exact layout, path and rule pins.

An unchanged provider returns a selected complete argument. A caller
uses a fresh result role subject only to the public state invariants.
The exact provider body is checked independently. A final Boolean guard
can select two permutations of the same call. Each arm checks all the
invariants and retains the guard, actual argument indices and selected
provider identity. There is no public guarantee equating the returned
record to an input. Signed, nested and input-field result relations
remain outside the adopted mapping. Nonempty scalar mappings still
require one unconditional substitution.

The fixture uses three parents in order, two occurrences of Positive
and one Negative between them. All three have an I64 amount and the
same Base parent with an I64 id. Each child has seven physical invariant
occurrences, including three distinct Base paths. The Negative rule
is checked at write and the others at operation exit. An ordinary
two-input caller has 14 input and 7 independent result checks. Its
guarded counterpart has 42 across both arms.

The explicit reads return scalar leaves. A bare parent alias cannot
become an independent owned result. That operation needs an explicit
valid construction or conversion. This route does not provide a general
conversion, move, destructor, method, implicit subtype coercion or
foreign class ABI. No new edition or proof authority is assumed.

## Focused checks

Five focused server tests and all five HTTP MCP scripts passed.
The new script ran eight native harnesses across the two stores.

Run from `draft/build/server` with `CARGO_PROFILE_DEV_DEBUG=0`.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
cargo test --locked --features unified-conformance --lib -- record_mutation::evidence record_result::result_receipts
for test in unified_multiple_parents unified_record_multiplicity unified_record_boundary unified_parent_record unified_component_joins_e2e
do
    python3 -B tests/"$test".py target/debug/llmlang-server || exit 1
done
```

The new HTTP MCP script publishes the provider and consumer, imports
clean Git checkouts on File and SQLite, checks 15 named function rows
per store and reconstructs each BodyHash and ImplHash. It checks the
direct callee or imported interface edge and required contract. The
two caller implementations select the same exact provider.

| Provider package function | ImplHash |
| --- | --- |
| pick | `d1662eacc4da8e83c7a58c0ac759074ae06c3664c3536933712acd2edb152a72` |
| choose | `b8cd1bfb45bbd4f4b889029c7a7c5ef2e77d99f22c5530dc8c644af882aab0d1` |
| swap | `59935421a059a09b371150c4ea3992fbf66728a78134087e336cb1ae53687880` |

The negative controls cover a stale import, missing component type,
incorrect order or nominal parent, ambiguous and invalid paths, repeated
slots, a bad guard arm, implicit conversion, independent bare parent
return and forbidden copies. Five invalid constructors per store isolate
one failure each at the child, each direct parent or the right base.
A receipt mutation checks a missing occurrence, a substituted sibling
and a changed declared boundary.

Native witnesses exercise both packages, both stores and Linux O0/O3.
They compare both guard outcomes and the scalar observations to explicit
expected tuples, including the independent base ids. Expected byte
offsets are 0, 16, 32 and 48 with total size 56. These are unchecked
native observations. No Darwin run or release matrix is included.
