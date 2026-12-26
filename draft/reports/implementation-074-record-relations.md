# U147 public field mappings at ordinary record calls

Parent `584dd988e3eb1048a00ab09038475fe0b275c395`. The new case is an
ordinary, safe, synchronous tail call with one copyable flat record and
fixed-width unsigned scalar arguments. All inputs must be passed once.
The result must have the input record's exact declaration and Linux
x86-64 layout. The state contract must consist of static invariants.

## Scope decision

[The current language reference](../docs/lang.md#L573) specifies
`record_result` as the sole ensures clause, with one field name per
mathematical integer expression, unsigned fixed-width inputs and fields,
and exact equality of provided, public and required contracts.
[The implementation rules](../adr/implementation-073-075-ast.md#L95)
also admit a moved result whose last assignment to every field reads
an unsigned scalar argument directly. Those providers were already
verified. The previous call projector accepted only empty contracts
and record slots. This change connects those two existing forms.

The signed scalar expression semantics and physical paths used by
structure invariants do not specify a signed function postcondition
domain or a nested left-hand side in this mapping. `left.low = x`,
signed fields, Boolean fields, additional requires clauses, record-input
field expressions and arbitrary relational predicates remain unsupported.
The existing checked foreign callback predicate adapter has separate
authority. No callback, ownership, cleanup or edition change is involved.

## Proof and evidence

The named AST and wire format retain ordered argument indices, widths,
record type, direct implementation or imported interface reference and
the required contract. The provider must independently discharge its
body and exact call refinement. At the caller the verifier substitutes
the actual scalar slots into the **public** mapping, checks every result
range and compares each mathematical value to the caller's own claim.
The state solver separately checks both public state boundaries and
the provider's writes. The checked provider's internal expressions
never become caller premises.

A selected import's compatibility report now distinguishes exact
record-result identity from empty-contract identity. Discovery requires
the selected provider's own proof and the caller's checks. Cached
record-result rows must agree with their entire job metadata, including
the implementation, contract, rule and, for forwarding, the selected
reference, actual slot order, layout and type. The query key includes
the solver script and guarantee.

A counterexample where the mathematical answer is 2^64 previously
failed while decoding a Z3 response. Record-result diagnostics now
preserve integers beyond JSON's supported i64/u64 range as exact
decimal strings. In-range values remain numbers. No proof arithmetic
or other solver model decoding changed.

## Reproduction

The focused run passed 15 library tests, four server tests and seven HTTP
MCP scripts. The listed commands were run with debug symbols disabled.

From `draft/build/library` run

```sh
cargo test --locked --lib -- named_function_text::record_
```

From `draft/build/server` run

```sh
cargo test --locked --features unified-conformance --lib -- record_result::result_receipts_bind_selection_and_permutation record_mutation::evidence record_model_keeps_unbounded_counterexamples_exact
cargo build --locked --features unified-conformance --bin llmlang-server
for test in unified_record_relations unified_record_mutation unified_record_callback_repin_e2e unified_invariant_constructor unified_signed_record_values_e2e unified_record_boundary unified_record_package
do
    python3 -B tests/"$test".py target/debug/llmlang-server || exit 1
done
```

The new HTTP MCP test uses `record_result(low = x + (y / 0), high = x, tag = t)`
with the specified totalized mathematical division. The callee signature
orders arguments as x, p, t, y and both callers use p, y, x, t. The public
mapping is instantiated with slots [2, 0, 3, 1]. A same-width swap fails
at the caller. A provider that sets both numeric fields to y preserves
the equality invariant but fails its functional proof. Neither failing
caller is discoverable or committable. Additional controls cover a
weakened contract, stale import, missing layout selection, malformed
callee expression, nested field, extra requires, forbidden copy,
width mismatch, repeated argument and loan substitution.

The test reopens independent Git checkouts on File and SQLite, checks
discovery, repeats verification, reconstructs both callers from named
text and independently hashes their semantic bodies and implementations.
The eight Linux native harnesses compare 15 input pairs each across O0
and O3 and check the original record remains unchanged. These are
unchecked observations. No Darwin or full release matrix ran.

| Identity | SHA-256 |
| --- | --- |
| Public contract | `b2cb7ee3fd1ae90e821a5cf4fc1115e03fec7638723d8a8e3b7dcb79ea89ca4e` |
| Provider implementation | `530dd65ac02f24bee4f3880c92fd218582eca9425ef02e42115c13ef538c008c` |
| Direct caller | `cc2b333b57072539a386750070ef18b738a1d60a3a39ba271147920b86d6959f` |
| Imported caller | `377c0ef64b7da88f47bbee53dbacf21a05bf1bef2d535cc85803ae4ba114ed7a` |
| points version | `fd9e41ed42a73784d0a57d6cc6b4be561629595243ec1ae8586002ce3b8776b9` |
| consumer version | `97940a57007d01adf0fb4b8065cd3cd13f5b41745102ac5b319193987a201bc0` |
