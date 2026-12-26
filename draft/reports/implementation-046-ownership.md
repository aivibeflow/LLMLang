# Explicit owned sum transfers

[ADR-046](../adr/046-generic-user-functions.md) and
[ADR-052](../adr/052-ownership-and-memory-model.md) permit moving an
abstract value without an operation on its contents. This extends the
[repeated binder check](implementation-046-constraints.md) to by-value
results, immutable local moves and exact applications of the existing
Linux identity provider to whole Option and Result values.

## Declaration and instance

The [named reader](../src/library/named_function_text/parametric_sum.rs)
checks a live typed slot for each immutable move. Moving consumes the
source. Consuming a shadowing pattern binding cannot reveal an earlier
binding of the same name in that arm. Matching consumes the sum and
each arm receives an independent environment. Propagation consumes the
operand and exposes only its success payload on the continuing path.
The ordinary typed reader must reconstruct the same canonical body.
The unit test checks that renaming the local preserves this identity.

The [application reader](../src/library/named_function_text/sum_call.rs)
checks every occurrence of a repeated binder against the same explicit
argument. The caller must move each argument slot once. It retains the
abstract header, exact call reference, ordered type arguments and value
permutation. The existing identity declaration is accepted here only
for whole sum instances. [Provider replay](../src/server/sum_call.rs)
runs the existing Linux identity body, target and contract checks.
The nominal record path retains its own layout and invariant gates.

The proof for these empty-contract declarations is structural. It checks
the abstract transfer, independently selected provider and exact typed
application. It supplies no postcondition about which alternative a
function returns. In particular, a replacement can preserve this
contract while changing the selected alternative. The previous
nonempty observer proofs and diagnostic replay remain separate.

## Ordinary MCP evidence

[The test](../../tools/bootstrap/check_sum_ownership.py) authors four
portable generic declarations, one Linux generic forwarder, one Linux
identity provider and fourteen closed callers. It uses ByteVec,
Option<ByteVec> and I32 at the same declaration and checks two further
explicit whole-sum identity applications. The concrete non-Copy witness
is ByteVec. No copy, clone, comparison or field capability is derived
from the specialization.

| Selected package | VersionHash |
|---|---|
| Initial base | `64ad92d1970c1af6a0947d1b27f7e29d741f9904b88549ac9270c7530750f24d` |
| Replacement base | `3c65f6f11d8b03c7eb6f2278ec8425580bd758c41ae19a6f514e7060b2d1c4f8` |
| Relay at both pins | `65467e0e27557b9a7022156af7d10b6bda0dec5085917554d612eda592205632` |

File/O0 and SQLite/O3 each restore both graphs from independent Git
checkouts in fresh processes. The test reconstructs all 15 call keys
per selection and compares the full before/after evidence across stores.
Repinning the provider changes the ten imported obligations and their
dependency contexts. All caller ImplHashes and five local obligations
stay identical. Stale build inputs and transplanted old obligations fail.
The ordered test ledger digest is
`a10655c19a8b94af4ed38135e485d49c280618014c74b7ef85868e32750c46de`.

Each store checks 22 refusals covering abstract moves and scope, borrows,
missing self selection, stale pin, ordered application errors, stale
build inputs and stale obligations. Each of four native builds executes
18 allocation-transfer cases and eight I32 controls. The witness checks
the returned allocation address, contents and deallocation counts,
including unused fallback disposal and early error propagation.
Native execution remains unchecked. These observations supply no
allocator or compiler correctness theorem.

## Boundaries

The unified user signature reader rejects Shared<T> returns. The native
generic Shared input lowering and specifically admitted borrowed
iterator returns do not define an arbitrary returned payload's source
lifetime. A body returning a borrow of an arm-local owner is refused.
The self-call probe fails at unresolved interface selection. No ordinary
termination evidence for a recursive sum provider is available here.
This change leaves the acyclic selection rule intact and introduces no
borrow escape, generic record layout, recursion or inference policy.

## Reproduce

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_sum_ownership.py "$server"
python3 -B tools/bootstrap/check_sum_constraints.py "$server"
python3 -B tools/bootstrap/check_forwarding_sums.py "$server"
```
