# Replacing a checked callback provider

Base `47f4924ae5d5bdf4f3f888531d84a58d17e32eb1`, rows 080–082, 090 and
130. [ADR-073](../adr/073-unified-imports-and-foreign-calling-conventions.md)
requires separate evidence for the retained caller contract, provider
conformance and selected build.

## What verification consumes

The [dependency gate](../src/server/dependency_upgrade.rs) resolves each
checked application on every target reached by the importing package.
The [retained callback inputs](../src/server/dependency_upgrade/callbacks/retained.rs)
bind the exact application and local consumer, the consumer's callback
requirement, the caller's interface, callable boundary, language and
registry. An owned record also binds the exact supported layout closure.
The digest identifies these inputs. It grants no proof by itself.

The concrete dependency check additionally includes the importing
VersionHash, target, binding scope, provider version and pins, implementation,
provided and public contracts, refinement and implementation evidence.
Pointer identity uses a structural body check with an empty contract.
Only an exact unsafe identity can pass. This preserves no authority to
read, write, retain or free a pointer. For records the solver separately
checks universal contract implication and the selected field projections.
For scalar applications the source effect walk follows transitive helpers.
An incoming change behind a stable relay rechecks affected scalar
applications against the tentative selection without storing those
tentative results as live receipts.

The [build check](../src/server/dependency_upgrade/selected.rs) now
includes checked package callbacks in `refinement_contexts` even when
the public contract is identical. It rechecks the selected application
and exact binding against the build walk and includes the target graph
digest and provider evidence. A build of a single target selects only its
reachable providers. Previous build receipts lacking the new contexts
must be regenerated. Ordinary non-callback scalar calls retain their
existing build checks.

## Focused replay

Run on Linux x86-64 with the unified conformance toolchain and cc.

```sh
cd draft/build/server
cargo build --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_callback_repin_e2e.py target/debug/llmlang-server
python3 -B tests/unified_record_callback_repin_e2e.py target/debug/llmlang-server
cargo test --locked --features unified-conformance --lib -- \
  dependency_upgrade:: publication::callback_tests:: typed_foreign_tail_imported_ \
  checked_callback_pointer_indirect unified_build_replays_only_the_exact_active_dependency_receipt \
  unified_replacement_invalidates_verified_and_replayed_transitive_inputs
```

The [two-target HTTP test](../build/server/tests/unified_callback_repin_e2e.py)
uses File and SQLite daemons and reopens each committed store.
Both retain importer `43ccff9e03ba6bbe34b9ebfc78cc45d7ccd217948231e136d298d7539b98c9e7`
and scalar modular query `8ad32cf92d604185d0dcc479f5899e00f3af989c8d39f7f63b7583baecd6817a`.
The pointer body remains unchanged. The new Linux scalar body selects
an I64 helper and returns 9 instead of 7. The abstract macOS arm keeps its
previous implementation. Dropping just the macOS pointer binding blocks
verify and commit. Changing const to mutable fails during apply on both
targets. Restoring the provider reproduces the committed Linux build.
Omitted, stale, truncated and corrupted contexts fail replay independently.
A separate File case repins the relay's leaf after caller verification.
The unchanged relay version and direct caller pin cannot authorize the
stale commit or the earlier proof context.

The [record HTTP test](../build/server/tests/unified_record_callback_repin_e2e.py)
uses File and a local C fixture calling a checked two-I32 callback.
The retained guarantee is `result.x == value.y`. Assigning value.x to
result.x produces a concrete field counterexample and blocks commit.
The subsequent replacement still requires the original implementation
`afadff8a3aa110f066c1eae825a6e59210bdf9a5c1892f5b4e3f9428f8f11c28`
as the expected binding. The accepted implementation is
`fed921b588c98ed8af14969a12cd1a4c5388ab176f19cf7f040a16026a222da3`.
Changing the other
projection preserves the implication query and changes the implementation
query. With input (17, 30) the two Linux shared builds return (30, 17)
and (30, 30). The importing version stays
`e55cc079cf0e8512e837b72c3ff9e1dfd34a8c059d9b51c430dd3f565793bbf3`.
The C fixture supplies a concrete invocation, without a theorem about
arbitrary foreign behavior.

Coverage remains partial. These cases exercise the admitted unary callback
forms. No general effect or ownership variance, arbitrary indirect target
selection, cross-backend certificate portability or native Darwin execution
is established. The record model remains limited to its Linux ABI.
