# Native C callback boundary on Linux x86-64

This focused implementation check for ADR-073 rows 052, 102, 133 and 134 starts at
`50671aae5615bd80af067419c2546ba82904aa4e`. The code under test is
`1258d7cd3a42fa69774eff0d7e0d766c7f98e598`. The host used rustc 1.85.1, GCC 14.2.0, and GNU binutils 2.44.

## Reproduction

Run from the repository root.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- abi_contract native_candidates
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified_callback_export unified_shared_provider_is_bound unified_foreign_declaration unified_native:: unified_build_receipt_records unified_archive_staging unified_transitive_foreign linux_shared_imports abi_evidence_is_canonical a_foreign_declaration_migrates
```

The library run passed 25 tests with 355 filtered out. The server run passed 21 tests with 658 filtered out. Neither run had failures or ignored tests. These are focused checks. They exercise the MCP tool handlers in process, without the HTTP transport.

## What the checks establish

- [ABI computation](../src/library/abi_contract.rs) retains each function pointer's position, exact spelling and independently classified C signature. Each callback starts with fresh register pools. Empty callback lists are omitted. The two target models exercise C and reject incompatible conventions and layouts.
- [Provider selection](../src/library/native_candidates.rs) checks actual selected artifacts across all 16 native policy and availability combinations. [Discovery](../src/server/unified_native.rs) reports conflicting forms sharing a digest so the selector can reject an archive copied to the shared path. Failure after selection terminates the build.
- The [server controls](../src/server/lib.rs) use ordinary tool calls to author, verify, commit and build a unified foreign export. A C client compiles against the generated header and passes a nullable function pointer with integer and floating operands. The selected provider invokes it and returns it to the client. The client checks pointer identity, values and invocation count with each linkage. A changed nested convention invalidates replay. The native implementation remains an external assumption.
- A separate retained-interface control checks the exact caller-owned signature against the selected Linux provider. It rejects changed pointer mutability, a changed callback result and an unavailable target binding. The authoring controls reject unsupported conventions, malformed function pointers and a safety override.

## Integration limits

The native boundary uses an ordinary foreign export root. The follow-up below extends this to direct qualified source calls. Indirect target closure, lifetime and ownership proofs and general source expressions remain open. A retained prototype alone grants no execution authority. ELF checks establish file form and symbol availability, without proving a binary's source-level signature or behavior. Darwin native execution and the combined cold matrix are deferred.

## Qualified source calls through a pinned foreign interface

The follow-up starts at `abf0efb6a205e398fd20308a8cffa1f84f80c38b`. It covers the direct source-call subset of U052, U102, U133 and U134. For example, the caller can use the following body with an explicit unsafe signature, a retained `vendor.adapt` prototype and an exact native package import.

```rust
{ return unsafe { vendor::adapt(arg, n) }; }
```

[Named source](../src/library/named_function_text/foreign_tail.rs) must reconstruct the [same typed call](../src/library/canonical_ast/foreign_tail.rs) from its prototype and retained requirement. The operands must permute the caller parameters exactly once. The synchronous caller, retained interface and selected foreign declaration must agree on the argument and result types and have identical rule-free contracts. The implementation requires the Linux x86-64 target and C convention. By-value records require identical copyable, native-byte-order layouts. Retention of a foreign declaration is limited to the selected provider's identical record used directly in that requirement.

[Verification](../src/server/foreign_tail.rs) recomputes the selected dependency obligation, validates the provider artifact and records a conditional implementation check. The proof context includes the native receipt. Commit rechecks the selection and rejects changes since successful verification. A build can replay the exact selection with `expected_native_resolutions`. Without that input, the existing build policy discovers providers afresh.

[Server tests](../src/server/foreign_tail_tests.rs) issue ordinary in-process MCP operations to create, verify and publish two packages. They reopen the file store and build the caller as a C shared library. Both a real archive and a shared provider are available. C clients compile against the generated header and exercise both provider preferences. The calls reorder parameters and check a two-integer record result, data-pointer identity, nullable function pointers and provider invocation through a callback. Negative cases cover operand order, missing unsafe syntax, absent interface, pointer mutability disagreement with the pinned provider, unsupported convention and target, a selected shared library missing its symbol despite an available archive, a provider switch between verification and commit and stale symbol or layout evidence.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- abi_contract native_candidates foreign_tail
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail unified_callback_export unified_shared_provider_is_bound unified_foreign_declaration unified_native:: unified_build_receipt_records unified_archive_staging unified_transitive_foreign linux_shared_imports abi_evidence_is_canonical a_foreign_declaration_migrates dependency_upgrade::tests
```

The follow-up library run passed 26 tests with 355 filtered out. The server run passed 34 tests with 648 filtered out. Both had zero failures and zero ignored tests. The wrong retained pointer prototype failed during graph membership validation, before native lowering.

The C implementation, pointer validity and callback behavior remain external assumptions. This path does not invoke an indirect target in LLMLang. It does not admit arbitrary expressions, ownership transfer, dereferencing, lifetime or nonempty contract proofs. Closed indirect sets, lifecycle roots, other profiles, Darwin execution and the combined cold run remain separate obligations.
