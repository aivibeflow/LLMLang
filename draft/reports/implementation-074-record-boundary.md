# U147 whole-value record call boundaries

Parent `6415a8f562012085540a4dc4e77f85ad888742a3`. This is a focused
unified-conformance extension on the existing Linux x86-64 layout and
ordinary synchronous call profile. The edition and public syntax are unchanged.

## What is checked

The named record body accepts an empty update list only for a single
owned slot returned unchanged with the identical declaration. The package
requires a copyable declaration and exact layout before admitting this
identity. Each composed occurrence requires its own selected layout,
copy policy and static invariant contract. The walk checks the selected
physical layout of each parent and embedded field. Leaves must be host
order fixed-width integers or Booleans. Existing direct and imported
tail calls use their original reference and record type encodings.

For one whole copyable argument and the same result, the supported
function contract has no clauses. The only public requirements and
guarantees are the static record invariants. The verifier builds the
caller job from the exact signature and declarations. Identity providers
return the input state. Call results have fresh bounded variables for
every scalar leaf, constrained by the public invariants. The solver
checks satisfiability before checking both boundary implications. These
implications are conditional on valid inputs and provider conformance.
They make no field equality claim between the input and output.

The exact selected implementation must also be in proof scope. Its
body is checked independently. The negative provider writes 17 and 18
to fields required to be equal. Its operation-exit check fails even
though all four caller boundary checks pass. Commit is refused.
A valid alternative provider writes 17 to both fields. Its caller
uses the same public invariant model without replaying either write.
The existing selected dependency walk still requires exact prototype,
contract, binding, version and supported target. No broader contract
refinement rule was added.

The evidence coverage check reconstructs both phases for every rule.
Its identity includes the physical component path, root and component
declaration, type and layout, rule, argument slots and selected call pins
where applicable. The nested case checks fourteen rows per function,
two phases for one root predicate and two predicates on each of two
parent occurrences and one embedded occurrence. The flat case checks four.

## Focused reproduction

The focused run passed 14 named-record library tests, two server
evidence tests and five HTTP MCP scripts. The scripts ran against
the unified-conformance binary with debug symbols disabled.

From `draft/build/library` run

```sh
cargo test --locked --lib -- named_function_text::record_
```

From `draft/build/server` run

```sh
cargo test --locked --features unified-conformance --lib -- record_mutation::evidence
cargo build --locked --features unified-conformance --bin llmlang-server
for test in unified_record_boundary unified_record_call unified_record_package unified_component_joins_e2e unified_record_values_e2e
do
    python3 -B tests/"$test".py target/debug/llmlang-server || exit 1
done
```

The boundary test publishes four packages and restores independent
Git checkouts on File and SQLite. For six implementations it checks
semantic body and implementation digests, exact dependency edges,
meaningful names, reauthoring from canonical text and fresh verification.
The derived implementation identities are

| Shape | Provider | Direct caller | Import caller |
| --- | --- | --- | --- |
| Flat | `8ccf2b929d180fda7b6356a2f205e36332baf83647068442b64888e9c6962e62` | `844f69ca6c8f78371ee1fe44a055d84963bcc271f7ea5c9563f5b8d09493358e` | `f120acb166f2113384bf8a6b2afde165b9b37b5771636b7d6b0530ff2cbc3ec6` |
| Composed | `d070dddf8ca8def66cfa61d19721c0490a16e00e1375287cdb4a95df29428f9b` | `56297e0fb19e46fdaf92ecc61e434489b77161cc042be00892fb2c07533c053e` | `953bf32bfd85a921bd6fe34cdfa4133da12e07ef6d07511770df6f87bbcd2950` |

Controls cover noncopyable roots and children, duplicate and borrowed
arguments, field substitution, absent function, missing type or layout,
wrong ABI, stale version, changed direct binding and mismatched public
promise. A prior constructor unit test expected the syntax-only reader
to reject an immutable copy. The current reader already represents it.
The test now checks its wire round trip and rejects a reference alias.
Declaration-level refusal is checked through MCP.

The 16 native harness runs cover four packages on two stores at O0 and
O3. They compare five signed boundary inputs, both nested constructor
choices and the original input after a by-value call against independent
Rust expectations. These are unchecked Linux observations.

## Remaining limits

No signed or nested `record_result` relation is inferred. The existing
unsigned mapping from scalar arguments does not express a relationship
between arbitrary input and output record fields. The new whole-value
path excludes transitions, cleanup, resources, loans, aliasing, method
dispatch, implicit parent conversion, arbitrary call chains and dynamic
providers. Existing mutation forwarding remains separate. No edition
adoption, new ownership policy, Darwin execution or full release matrix.
