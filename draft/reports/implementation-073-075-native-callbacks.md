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

The native boundary uses an ordinary foreign export root. General non-scalar source calls, indirect target closure, lifetime and ownership proofs, and transitive publication through such calls still require graph and proof integration. A retained prototype alone grants no execution authority. ELF checks establish file form and symbol availability, without proving a binary's source-level signature or behavior. Darwin native execution and the combined cold matrix are deferred.
