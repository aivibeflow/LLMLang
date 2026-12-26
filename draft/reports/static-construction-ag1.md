# AG1 static construction and proof reuse

Historical evidence for the previous literal profile. See [initializer calls](static-initializer-calls.md) for the current construction checks and reproduction steps.

The starting draft was [f3abc648](https://github.com/aivibeflow/LLMLang/commit/f3abc6485ebfca2fb4a5158c7a95a363d8d8c010).
The [seventh integration](seventh-integration.md) tested uncontracted
initializers. Its server rejected a structure contract on a static.

## What is admitted

The [graph check](../src/library/state_contract/startup.rs) uses the
existing exact, closed literal reader. It checks each contracted scalar
record, including repeated subobjects inside uncontracted records, against
its attached structure contract. Cold admission evaluates the typed
predicates independently of every receipt. Arithmetic uses checked
integer addition and subtraction. A false predicate blocks admission.

The admitted contracted record is copyable and has one or more Boolean
or fixed integer fields up to 64 bits. Its self view uses static
compatibility and invariant rules at write or operation exit. A contracted
record with parents or aggregate fields, deferred or disabled compatibility,
transition rules, transaction boundaries, cleanup or resource obligations
is outside this path. No managed domain mapping is inferred.

[Workspace verification](../src/server/lib.rs) constructs a solver job
for every such occurrence at whole-package verification. The
[state verifier](../src/server/state_solver.rs) asserts the literal field
values and negates each invariant. SMT symbols bind the owner, local name,
declaration ContentHash, postorder position, exact structure and contract.
The verdict key also includes the rule rows and exact construction. Static
obligations have no function subject. They use local receipts or checked
Alethe replay and do not enter caller-based verification history.

## Evidence

Run [the HTTP MCP driver](../build/server/tests/unified_static_contract_e2e.py)
with a unified-conformance server, Z3 and Boogie. For the second command
configure LLMLANG_CERTIFICATE_CVC5 and LLMLANG_CERTIFICATE_CARCARA.

```sh
python3 -B draft/build/server/tests/unified_static_contract_e2e.py "$server"
python3 -B draft/build/server/tests/unified_static_contract_e2e.py "$server" --certificates
```

Both stores used the same sequence. The initial invariant reads field
`n` and requires zero. Changing only `other` from 0 to 1 keeps that
predicate identical and changes the selected declaration. Changing the
invariant to require `other == 1` keeps the literal fixed. The old contract
is still in the workspace, so its independent compatibility check can hit.

| Ordinary verdict route per store | Verdict hits | Misses | Direct Z3 checks |
| --- | ---: | ---: | ---: |
| First verify | 0 | 3 | 2 |
| Same input | 3 | 0 | 0 |
| Changed initializer | 2 | 1 | 1 |
| Changed invariant | 2 | 2 | 2 |
| Reopened daemon with persistent receipts | 4 | 0 | 0 |

The certificate route skips the construction verdict cache. Carcara
rechecks the same certificate on repeat and after restart. Corrupt bytes
and the previous proof copied to the new key each require fresh solving.
A separate integer inequality probe produced an incomplete cvc5 proof.
Only the equality cases above claim checked Alethe replay.

The Rust publication regression uses a nested counter with `n >= 0`.
It compares the full unchanged function table, refuses stale edits,
reimports the older version, reopens both stores and compiles startup
probes observing 0 and 1. Native observations are unchecked.

## Remaining scope

[ADR-062](../adr/062-package-private-static-variables.md) specifies
package-local resolution and mutable storage. The current canonical body
grammar has no admitted static access expression. The remaining design
question is how to encode a package-local place and its borrow or
synchronization evidence at an observation boundary, including how a
caller establishes that the applicable invariant holds at that point.
Both local and qualified field attempts fail. No arbitrary read receives
an initializer or invariant assumption. Compatibility proof reuse here
covers the unchanged contract alone. It does not demonstrate a function
reading mutable state. The ordinary commit guard still requires a
publication root for a package containing only a private static.

No historical codecs, identity formulas, hardware approvals or native
verification status change. U147 and the final cold matrix remain open.
