# First observation through an explicit traversal call

[ADR-045](../adr/045-generic-builtin-interfaces.md) gives the two portable
providers the same postcondition, `first_observation(value, predicate)`.
The [ordinary MCP replay](../../tools/bootstrap/check_observation_calls.py)
recreates these exact providers and publishes Linux x86-64 callers in
temporary packages. It changes no maintained catalog or prior receipt.

| Selected provider | ImplHash | Callback input |
| --- | --- | --- |
| stdlib.position | `34f8dc74f48460e75a09a18d07ecc15231b1cfdff4f487ae95959d1fbb34d715` | Shared<T> from Sequence<T> |
| stdlib.position_iter | `98ffd638e86aa16a997b72dc63bf399ef37583eea80b355a2ca8236f040070f4` | Owned T from MutIterator<T> |

The concrete caller, interface, provider and required contract all use
`8c957cf72501319d03fc2f7e709890a97477ef8021e1675dfead896e8cb7dd3a`.
For example, the owned specialization has this source.

```text
(value: MutIterator<ByteVec>, predicate: CallableMut<ByteVec,Bool>) -> Option<USize>
{
    call::<ByteVec>("98ffd638e86aa16a997b72dc63bf399ef37583eea80b355a2ca8236f040070f4", "8c957cf72501319d03fc2f7e709890a97477ef8021e1675dfead896e8cb7dd3a", value, predicate)
}
```

## Composition boundary

The [projection](../src/library/named_function_text/observation_call.rs)
accepts only a direct tail call with the two parameter names of that
rule, the same argument order, explicit ByteVec or I32 and unchanged
result. Replaying the named text and rebuilding the entire tree fixes
the receiver, callback transfer and specialization. The provider check
requires the exact portable typed body and contract for that mode.
Changing providers while keeping the shared contract digest fails.

The [caller check](../src/server/observation_call.rs) reconstructs the
ADR-029 obligation with the type argument. Both body and public checks
depend on a verified provider body and the exact caller's verified
refinement for the same implementation, contract and rule. Missing
premises downgrade the result to UNKNOWN even if the local formula was
solved. This dependency is checked separately from reuse of pure solver
results. The shared policy in `iterator_chain::reconcile` also checks
the prior event profiles.

The existing source-derived provider invariant supplies an ordered prefix
of false observations, one callback at each index. The wrapper introduces
no additional calls or branch. Its solver query takes an arbitrary normal
return with prefix length n and checks an arbitrary ordinal j. Success
adds one true callback at n and returns Some(n). Absence adds no callback.
A slice then has length n. For an iterator, exactly n+1 pulls have occurred
in either case, including the terminal empty event on absence. Counts are
mathematical integers. A false outcome at index USize::MAX traps on checked
increment and gives no normal result. The provider boundary test uses an
identity prefix at that index. No native witness traverses 2^64 items.

The reusable synchronous callback moves once into the provider. A slice
element is borrowed only during its callback. An iterator yield moves into
the callback, which may retain that owned value. No Copy or equality
capability is needed. The receiver borrow ends at return. These facts use
the typed call shape, provider source and ordinary ownership rules. The
ordinal formula alone cannot establish them. There is no assumption of
fusion, eventual return, a pure callback, or a particular Boolean response.
The legacy CallableMut inputs have no ADR-077 quoted callback contract.
An arrow callback cannot replace them. No general callback conversion,
borrow return, dispatch or iterator construction is admitted here.

## Replay evidence

File O0 and SQLite O3 reproduce the same two selections after clean Git
restore, restart and verification.

| Selection | VersionHash |
| --- | --- |
| Both ByteVec callers | `e59ee552eeb381778014e2de50d52bde1b911819ddac4d0c565f1c87caf1319d` |
| Add both I32 callers | `04269dfde439f556f67392dea05edea013cf5823758b2e46d22da0f0e6aca41d` |

Both prior caller obligations remain unchanged. The four current
obligations are distinct. The ledger of versions, caller/provider
identities, contract and rule hashes, BodyHashes and obligation keys is
`1d454a6ccdef0ad445cf328a7efacc46e5e1567fc74508c55f7cbbc8d61c06b9`.
Each store rejects eight provider mutations, 36 invalid caller selections,
stale build inputs and a transplanted prior obligation/run table pair.

Native results are unchecked. Equal-content vectors with distinct live
allocations witness which values were borrowed or moved, each stopping
position, exhaustion and the untouched suffix. A nonfused iterator
observes one empty event, then a fresh search can succeed at index zero.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::observation_call named_function_text::owned_event named_function_text::iterator_chain
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- --include-ignored observation_call:: iterator_chain:: owned_event:: sequence_proof::checked_iterator_observation sequence_proof::checked_slice_observation
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -B tools/bootstrap/check_observation_calls.py draft/build/server/target/debug/llmlang-server
```
