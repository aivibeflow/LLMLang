# U147 hosted Rust helper boundary

Base `80ce7f5d2ca93ac5b74f13e4f046541b469af593`. This is a focused Linux
check. No package, ABI declaration, semantic hash, provider pin, hardware
grant or language feature changed.

## What fails closed

[ADR-076, executable closure](../adr/076-target-profile-capability-bitset.md#L139)
requires checked runtime effects for a strict entry. The package static plan
and `scalar_runtime_free` in [native.rs](../src/server/native.rs#L6220)
exclude LLMLang runtime requirements but rustc still introduces a GNU
startup path, memory operations and unwinding. The existing test returning
7 with one U64 static had accepted an entry restriction on those source
features alone. [SourceEffects::compile_context](../src/server/dependency_upgrade/effects.rs)
now reports UnsupportedProfile at the hosted startup/shutdown boundary,
including the attempted link digest when available. Source exclusions
still fail first. Verification and commit cannot discharge a strict entry
with this evidence. Ordinary execution remains available. Reopening strict
admission requires checked feature summaries for the exact reachable
startup, helper, dispatch and shutdown paths or checked lowering that
eliminates them. A trust declaration alone is insufficient.

## What an ordinary build consumes

[build_selected](../src/server/lib.rs#L5407) adds the optional
`build_inputs.hosted_link_sha256` for unified auto Linux x86-64 scalar
executables without selected imports or pinned heavy loops. Existing
receipts for this subset require rebuilding. Exact replay checks all
known fields before compilation, then checks the complete receipt after
linking and before publishing. Libraries, freestanding syscall profiles,
C shared candidates, staged foreign providers and other targets retain
their own checks. The [MCP schema](../src/server/mcp_schema.rs#L476)
accepts the digest in both directions.

[The reader](../src/server/unified_native/inventory/hosted.rs) consumes
the selected optimization, rustc launcher/compiler identities, configuration
digest for x86_64-unknown-linux-gnu with target-cpu=x86-64, ELF64 little
endian EM_X86_64 PIE form, interpreter, ordered DT_NEEDED and selected
GNU runtime object bytes (including transitive prerequisites). The existing
C toolchain and server mappings must agree. The executable's GNU version
index selects the required file and version. A versioned FUNC import must
match an exported FUNC or GNU IFUNC there. The three conventional weak
unresolved startup hooks are recorded as optional only when absent in
that inventory. There is no search for an arbitrary same-named definition.

This describes link requirements under the current host tools. Runtime
interposition, IFUNC dispatch, the internals of these system libraries,
C prototypes, actual memory behavior and future deployment are unchecked.
No selected library becomes an approved foreign provider. Other executable
classes and unlinked rlibs do not gain this link evidence. Public caller
obligations and provider proofs remain separate. The portable caller
continues to depend on the required public contract and selected scope.
The final link evidence belongs to the executable build.

## Focused reproduction

Run from the repository root with GNU readelf, cc, the installed Rust
targets and the existing server test dependencies. Supply the path to
qemu-i386 on hosts without native IA32 execution.

```sh
cd draft/build/server
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo build --locked --offline --features unified-conformance --bin llmlang-server
cargo test --locked --offline --features unified-conformance --lib -- \
  hosted_helper function_features_availability only_features_hosted_main \
  only_features_machine_availability portable_binding_does_not_expand_platform_entry_scope \
  compatible_body_replacement_reuses_only_the_contract_based_caller_proof \
  both_apis_reject_stronger_preconditions_changed_effects_and_missing_interfaces
python3 -B tests/hosted_helper_e2e.py target/debug/llmlang-server
python3 -B tests/capability_eligibility.py target/debug/llmlang-server
python3 -B tests/unified_target_word_e2e.py target/debug/llmlang-server --qemu-i386 "$QEMU_I386"
```

The fixture uses the existing hosted-entry shape, once with an empty
contract for ordinary build replay and separately with the exact entry
restriction. It is independently authored, outside the maintained catalog.
The schema also now describes the existing `static_startup` evidence
from [static_image.rs](../src/server/publication/static_image.rs). The
previous schema rejected this field even on a successful build. Controls
cover a changed eight-byte U64 layout, wrong target ABI, missing and stale
link receipt, opposite optimization and an i686 request for the pinned
entry. Rust controls cover contradictory target facts, unsupported
features, missing definitions, version index, provider, and OBJECT versus
FUNC. An unversioned export cannot satisfy the versioned requirement.

Eight focused Rust tests passed in two invocations. The schema-validated
File and SQLite runs each committed, restored via clean Git, and replayed
both O0 and O3 with equal build inputs per mode. All four restored binaries
returned 7 with 63 versioned imports including memcpy. Both stores refused
strict verification and commit. The capability harness passed. The existing
word harness passed on both stores for native Linux x86-64 and emulated
i686 (QEMU 10.0.13, host IA32 execution unavailable). These are unchecked
observations. The word run preceded the final startup schema correction.
No full matrix or Darwin execution was performed.
