# ADR-046 binder-relative forwarding

[ADR-046](../adr/046-generic-user-functions.md) explicitly permits the
enclosing declaration's binder names in a complete type list. This
increment implements one such step for the existing by-value sum subset.
It supersedes the corresponding refusal in the [nested application
report](implementation-046-nested-calls.md). No language registry,
archive format, maintained publication or public contract changes.

## Selection and substitution

The supported graph starts with a Linux x86-64 closed caller and a
Linux x86-64 forwarder. The forwarder has one explicit local interface
call or one direct portable implementation pin. It targets a separately
checked sum declaration in its package. No recursion or second forwarder
can enter the leaf check. A closed caller may import the forwarder using
the usual exact interface requirement.

For example the named signature
`<Left, Right>(spare: Result<Left,Right>, item: Option<Right>) -> Option<Right>`
can forward to `choose<T, E>(item: Option<T>, spare: E) -> Option<T>`
using the following body.

```rust
{ options::choose::<Right, Result<Left,Right>>(item, spare) }
```

The [named reader](../src/library/named_function_text/sum_call.rs)
retains the identifiers and header. Its semantic body records ordered
arguments `["U","Result<T,U>"]` relative to the outer declaration and
slots `[1,0]`. The callee signature has a separate positional binder
environment. For the explicit outer tuple `[U8, Option<I32>]` the leaf
receives `[Option<I32>, Result<U8,Option<I32>>]`. The checker substitutes
simultaneously, checks each moved slot and the result again, and enforces
the existing depth budget on the resulting types. A renamed declaration
has the same semantic tree and a distinct exact header and ImplHash.

The [server](../src/server/sum_call.rs) replays the selected forwarder's
named text and canonical body, checks the selected leaf independently and
lowers explicit type arguments with the declared binder names. The
forwarding receipt uses the ordinary caller, selected leaf, contract and
ordered binder-relative tuple. The closed caller receipt uses the exact
forwarder, resolved provider inputs and concrete outer tuple.
[Dependency replay](../src/server/dependency_upgrade/selected.rs)
reconstructs the inner receipt in the provider's own catalog and table.
The forwarded dependency context binds the existing dependency context,
outer receipt, outer tuple, exact inner receipt and concrete inner tuple
under `llmlang-forwarded-sum-context/v1`. Other calls retain their
existing keys. No verification table columns are added.

## Checks and limits

The [driver](../../tools/bootstrap/check_forwarding_sums.py) uses HTTP
MCP to publish four leaf implementations, six forwarders and five
importing functions. It independently reconstructs the 11 edge contexts
and obligation IDs on each selection. The [ledger](implementation-046-forwarding.json)
also records the five dependency contexts and independently calculated
closed leaf tuples for each provider version. File/O0 and SQLite/O3 must
agree byte for byte. A replacement changes pick to an alternative leaf
that always returns its fallback. All five importing identities survive
repinning and all five dependency contexts change. The unchanged direct
leaf receipt survives. The old and new observed results for one are
Ok(7) and Err(42). These are unchecked native observations.

Each store checks clean Git recovery, ten native assertions, 16 invalid
forwarder applications or contracts, three malformed closed applications,
two stale build requests and two separately transplanted obligation
tables. The previous nested driver now uses an underscore in place of
the newly supported explicit enclosing binder in one refusal control.

The proof is structural with identical empty contracts. The only type
constraints are repeated occurrences, constructor shape and exact moves.
No quantified rule checker is available for nonempty requirements or
guarantees. Both remain refused. ADR-046 already states the obligation
to prove such rules parametrically or on a justified exhaustive domain.
No owner decision is needed for the implemented cases. Arbitrary mixed
type expressions, signatures outside the current sum grammar, forwarding
across an inner package boundary, deeper chains, recursion, inference and
generic native ABI exports remain outside this implementation.

From the repository root run

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_forwarding_sums.py "$server"
python3 -B tools/bootstrap/check_nested_specializations.py "$server"
```
