# Public errno calls from portable bodies

Base `613b025bd71e35b86100ae387e8c64ee508b30cc`. The maintained
[descriptor selection](implementation-080-scalar-boundary.md) has no
portable scalar-adapter caller. The independent MCP fixture `observer`
uses that selection without modifying it.

## Conditional forwarding

Seven ordinary, unscoped scalar bodies forward `dup`, `dup3`, `fsync`,
`ftruncate`, `fchmod`, `close` and `lseek`. Their export bindings select
Linux x86-64 only. For example, the `(fd: I32) -> I32` body
`{ return libc::fsync(fd); }` requires and provides the same
`fsync_with_errno(fd)` predicate.

Previously, the arithmetic contract parser rejected this opaque predicate.
[The forwarding check](../src/server/errno_adapter/forward.rs) now checks
an exact signature, a single matching public postcondition and a typed
projection consisting entirely of the original call with every parameter
in order. Returning that call directly propagates the result, error and
effects without an intervening operation. The proof uses the retained public
interface only. It does not translate the predicate to arithmetic or
expose a raw syscall result, errno slot, target or provider assumption.

[Dependency admission](../src/server/dependency_upgrade.rs) and
[build replay](../src/server/dependency_upgrade/selected.rs) check the actual
selection separately. Both require the exact interface and provider contract
and rerun the existing pinned adapter and pointer-origin checks for body
conformance and public refinement. The check for dependency compatibility
can succeed under the recorded assumptions. The caller report is
`PARTIALLY_VERIFIED` and all 14 body and public obligations have
`PROVED_UNDER_ASSUMPTION` runs. [Run projection](../src/server/verification_runs.rs)
rechecks the structural evidence before using its modular query as the
obligation input. It keeps the binding context for public refinement.
No stored status substitutes for the proof.

## Replacement and limits

[The replay receipt](implementation-080-public-errno-calls.json) records
the per-operation queries and exact selection contexts. A second fixture
publishes just the seven existing libc implementations against the same
builtin and syscall pins. Changing this publication preserves the seven
caller identities, caller VersionHash, public queries and 14 obligation
identities. All seven concrete contexts change. The old build inputs and
old import fail replay. This demonstrates reuse of structural evidence
after rechecking it, without skipping verification. There is no second
approved implementation of a given role in this test.

Unrestricted bindings produced 91 missing-target failures across the seven
callers and commit failed. The checks also reject swapped dup3 descriptors,
a changed width, a stronger result promise and added provider effect or
platform claims. The caller does not obtain descriptor ownership, replacement
rights, durability, progress or foreign memory access. General arithmetic
reasoning over these predicates, other targets and File read_exact remain
outside this evidence.

## Reproduce

Run from the repository root with Rust, Git, Python z3-solver and Linux
strace injection support. The two cold store runs produced byte-identical
receipts. Native O0 and O3 observations include real success and error
returns and 17 injected scalar endpoints per level per store. These are
unchecked observations. The witness never acquires the errno slot.

```sh
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path "$manifest" --features unified-conformance --lib -- errno_adapter::tests scalar_descriptor_vectors portable_binding_does_not_expand exact_observation_receipt_identity
out=$(mktemp -d)
for store in file sqlite
do
  PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_public_errno_calls.py draft/build/server/target/debug/llmlang-server "$out/$store" "$store"
  cmp "$out/$store/proofs.json" draft/reports/implementation-080-public-errno-calls.json
done
```
