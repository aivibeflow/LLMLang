# C08 qualified updates across disjoint record arguments

Based on `fd6f305efbd3ecb28cccdf198aa852b6c604e9dd`. ADR-054 requires
preserving each physical parent occurrence and the declared check boundary
of each invariant. The previous single-root reader lost the destination
slot for a nested assignment through another argument. The multi-argument
reader could update only flat leaves.

## Admission and verification

The ordinary named reader keeps the old slot-zero path representation and
encodes a nonzero write with its argument slot and ordered component path.
At least two record arguments participate in the new route. A write needs
an exclusive loan or the unique owned input. A shared borrow only supplies
reads. Local scalar bindings snapshot values at their binding position.
The optional final Boolean controls a single early return. It is unavailable
as a data operand, so both the prefix and fallthrough must be safe for all
admitted input states. If the signature has an owned argument, every exit
must transfer that entire slot with the identical declaration.

Every component resolves through the selected declaration, type, layout
and static invariant contract. The solver establishes entry consistency,
uses independent symbols for each slot and physical leaf, and changes
only the written leaf. For each invariant it resolves the field operands
relative to their physical component. A write check is due immediately
when an operand changes. An operation-exit check is due for every affected
rule at the prefix return and again at the normal return. Earlier values
are never read again in place of a saved local. Unaffected siblings retain
their entry symbols. No exposure through a callback or nested operation is
available inside this update.

A guarded direct caller can permute whole, distinct arguments. The selected
provider must itself be in proof scope. Its write and read paths are remapped
to caller slots. Each guard arm retains the exact selected implementation,
required contract and argument order. State receipt coverage binds the
loan modes, transfer slot, step, component path, layouts, rule and effects
on fields. A missing prefix check or changed caller, provider, path, guard
or transfer cannot cover the expected job.

## Ordinary MCP evidence

`draft/build/server/tests/unified_parent_loans.py` authors five functions
on File and SQLite, verifies twice, commits and restores a clean Git checkout
into independent stores. The four operations are reauthored from canonical
text with independently recomputed BodyHash and ImplHash and selected
structure, call and contract edges. The fifth function constructs the
three-parent test record.

| Identity | Hash |
|---|---|
| family VersionHash | `f8ba98da2f9a6e7baaa38aaa679580f8ca8a23f2179c3b886b83f1c49fe4208c` |
| exchange | `d998fc0857d2e959e5bbd6284421baa696e9c28162bcbf9992f8e1ea4109a90a` |
| route | `db52592e181a71c057ce9edbc5e06fcfa862d8dd7fe405d07ef49e34e6c4e725` |
| patch | `6f7e12bfb23b381f5105b74f0137fcad4fdd6ef692cfe774758eb5cf0ce1dd75` |
| transfer | `4253552d066560f8b0492cdc8384d5497080a007a39d80df8711da05f837a48e` |

Each report contains 89 mutation checks. The five paths (exchange, two
route arms, patch and transfer) each check two roots with seven physical
components per root. The remaining 19 are the affected write and exit
checks, respectively 3, 3, 3, 5 and 5.

Per restored store, seven invalid sources and one stale selected provider
replacement must leave the workspace unchanged. Four further changes are
well typed but fail proof and commit. They repair an invalid write too late,
repair an enclosing invariant only after an early return, leave a sibling
invalid on the final path, or take a value from another identically typed
parent without the enclosing upper bound. Linux x86-64 O0 and O3 observations
check distinct sibling values, the frozen scalar, caller permutation and
both transferred states. Native diagnostics also reject overlapping mutable
borrows and use of a moved owner. These are unchecked compiler observations.

## Limits

This route supports fixed scalar leaves and invariant-only static components
with empty function clauses. It cannot use a second owner without a checked
disposition, move a borrowed parent, leak a loan, introduce a change scope,
invoke a destructor or assume a transaction. There is no admission here for
managed state, resources, transitions, arbitrary nested calls, owner rebinding
during mutation or forwarding a provider with an internal early return.
The separate immutable move chain and existing single-root routes remain
available. No change to record_result, foreign authority or edition gates.

## Focused reproduction

From `draft/build/server` run

```sh
cargo build --locked --bin llmlang-server --features unified-conformance
for test in parent_loans parent_linear record_call parent_record record_mutation
do
    python3 -B "tests/unified_${test}.py" target/debug/llmlang-server || exit 1
done
cargo test --locked --features unified-conformance --lib -- record_mutation::evidence verification_runs::tests::exact_observation state_solver::projected_receipts
```

From `draft/build/library` run
`cargo test --locked --lib -- named_function_text::record_mutation named_function_text::record_call`.

All 16 library tests, 7 server tests and 5 MCP scripts passed. The new
script exercised 16 refused authoring changes, 8 failed proof and commit
pairs, 4 unchecked native executions and 8 native compile refusals across
the two restored stores. No full release matrix was run.
