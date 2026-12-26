# ADR-046 explicit forwarding through published packages

This extends the [one-step implementation](implementation-046-forwarding.md)
to finite acyclic single-tail chains in the existing by-value sum profile.
The [named reader](../src/library/named_function_text/sum_call.rs) uses
the ordinary package reference and retained quantified signature. The
outer tuple may be concrete or relative to enclosing binder positions.
Each substitution is simultaneous. Each projected body is checked before
and after substitution, including every parameter slot, result, move and
the depth of the resulting sum types. Only a complete explicit tuple
can start a concrete instance.

## What binds a chain

[Declaration replay](../src/server/sum_call.rs) checks the named and
semantic body in its own package. It walks the local prefix iteratively,
checks local interface selection or direct portable pins, and checks the
retained import requirement when the prefix ends in a package call.

[Selected replay](../src/server/dependency_upgrade/selected.rs) walks
the ordered provider path. Each package edge needs the owning slot and
version, exact signature, current target binding, interface, required and
provided contract, and provider import inputs. The checker reconstructs
each compatibility obligation in the owning publication and requires the
exact stored row. It checks the terminal implementation independently.
A repeated package and implementation pair is rejected even if its type
arguments differ. The build uses its selected dependency map. It cannot
pick an unrelated provider from the live catalog.

The one-hop dependency hash keeps its existing preimage. Longer paths
bind the ordered sequence of inner receipts and composed tuples in the
forwarded context. Selected builds also bind the graph digest, target,
owner version, body, application, obligation, tuple and forwarding path.
There are no new table fields. No maintained package or historical fixture
was regenerated.

## Executable evidence

The [HTTP MCP driver](../../tools/bootstrap/check_sum_chains.py) and
[ledger](implementation-046-chains.json) cover five publications. The
selected path has four edges.

| Caller | Selected declaration | Explicit tuple in caller | Value slots |
|---|---|---|---|
| client.pick | relay.top | U8, Option<I32> | 0, 1 |
| relay.top | relay.middle | T, U | 0, 1 |
| relay.middle | bridge.route | T, U | 0, 1 |
| bridge.route | red.choose or blue.choose | U, Result<T,U> | 1, 0 |

The final concrete tuple is `[Option<I32>, Result<U8,Option<I32>>]`.
Both leaves have the same named signature and empty public contract.
Red returns the supplied option. Blue returns None. The driver checks
three inputs per selection with Linux x86-64 native witnesses. These
six observations per store remain unchecked.

The bridge replacement changes its implementation and version. Its old
declaration is still checked independently but no longer selected.
The relay and client versions and their caller implementations survive.
All three imported obligations and dependency contexts change. The local
relay obligation stays identical. The ledger records the selected edges
only and independently reconstructs their context and obligation hashes.

The stores correctly reject a relay repin that would leave the already
published client with an obsolete receipt. The successful case restores
the original providers from clean Git in a separate store without that
client, replaces the bridge, repins the relay and publishes the same
client source again. A fresh daemon restores the resulting graph before
the second build. This demonstrates ordered republication. An atomic
in-place upgrade of all five live packages was not tested.

Both File/O0 and SQLite/O3 passed 16 rejection controls each. They cover
seven invalid forwarding expressions, nonempty requires and ensures,
a wrong-package version, a dependency cycle, the stale incoming client,
stale build inputs, and three independently transplanted obligation tables.
The previous 11-edge ledger is byte-identical. Its former refusal of a
second forwarding step now checks a missing local interface instead.
Nine focused library tests passed.

## Contract boundary

The implementation only admits identical empty contracts and the existing
structural binder and move constraints. For example, an unconditional
`ensures false` on bridge.route is rejected before publication. No
quantified evidence is generated. ADR-046 already requires parametric
proof or a justified exhaustive domain. The implementation still needs
a checker that types predicates over the abstract header, checks the
provider over all admitted substitutions and proves the instantiated
caller obligations. A finite tuple sample cannot discharge that rule.
No new owner decision, predicate syntax, implicit inference, recursion,
generic ABI export or foreign authority was used.

## Reproduce

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_sum_chains.py "$server"
python3 -B tools/bootstrap/check_forwarding_sums.py "$server"
```
