# ADR-073/074/075 implementation design — historical data inventory and migration dependency graph

Status: implementation inventory for plan item 107, the input to the migration algorithm of item 108 and to items 109–128. Not a new accepted ADR. No historical profile, formula, package, fixture or receipt is changed here, and no open boundary is decided here: every point that needs a decision is marked **open owner decision**. Baseline: `15f78aea` on branch `implement/adr-073-075-migration-inv`. Normative decisions: [073](073-unified-imports-and-foreign-calling-conventions.md), [074](074-bodyhash-and-duplicate-discovery.md), [075](075-content-addressed-binding-versions.md), [020](020-immutable-objects-and-implhash-calls.md), [050](050-function-target-scopes.md), [061](061-exact-package-dependency-versions.md), [069](069-package-verification-run-history.md). Companion designs: [canonical AST](implementation-073-075-ast.md), [unified profile](implementation-073-075-unified-profile.md), [float equivalence oracle](implementation-073-075-float-equivalence-oracle.md).

## 1. Problem, objective and scope

### 1.1 Problem

Plan item 107 reads, verbatim: "**Migration.** Inventory historical profiles, packages, objects, versions, references, receipts and verification evidence. Define the complete migration dependency graph." Its acceptance criterion reads, verbatim: "All historical data needed for recovery and migration is accounted for." Its predecessors are 023 (the unified profile specification), 039 (the vertical integration test) and 068 (publication computes VersionHash and Snapshot ID without a manual label). Its components are the historical SPG readers, migration, mapping, verification and replay tests ([plan-adr.md](../../plan-adr.md), rows 107–128).

Items 109–128 move every active package to the unified profile. Each of them needs an exact answer to three questions that no document answers in one place: which historical data exists and where it is stored; which identities are recomputed and which stored data depends on them; and where the stored data is not sufficient, so that no algorithm can be deterministic until a decision is made.

### 1.2 Why the result matters to LLMLang

ADR-075 replaces binding version labels with content-addressed `VersionHash` values, ADR-073 removes `manifest.dependencies` in favor of `IMPORTS`, and ADR-074 replaces source-text implementation identity with a canonical AST `BodyHash`. Every active package must therefore be re-published under new identities ([unified profile, section 8.4](implementation-073-075-unified-profile.md#84-migration-contract)). The historical identities are the only bridge: direct call pins name old `ImplHash` values, verification evidence names old obligations and old contexts, and the server catalog is keyed by old Snapshot IDs. A category of historical data that is not inventoried is either lost or, worse, reused as evidence for an object that it does not certify.

### 1.3 Objective

This document is the inventory. It registers every historical data category found at the baseline with its location, its counts and the code that defines it; it draws the migration dependency graph and the order it imposes; it lists every identity that is recomputed and the cascade of each recomputation; it names the points where the stored data is not sufficient, each marked as an open owner decision; and it gives the counts, the ten main risks and a breakdown of items 112–120 with their order. Section 9 states how the acceptance criterion is met and what a reader of the tree cannot account for.

### 1.4 Scope

In scope: the three historical wire profiles and the server state formats; the ten shipped packages under `draft/packages`, the ten examples under `draft/examples` and the two checked-in package fixtures; the server state directory; verification evidence and receipts; identities and archived sources embedded in the server code; the migration primitives that already exist; and the research material that bears on migration.

Out of scope: the migration algorithm itself (item 108), any implementation, any decision on an open boundary, any change to a historical formula, and enabling the unified profile.

### 1.5 Status vocabulary and terminology

| Term | Meaning in this document |
|---|---|
| measured | A count taken from the tree at the baseline |
| classification | A status taken from the committed equivalence snapshot of section 3.9 |
| proposed model | The graph of section 4: an ordering model for item 108, not evidence |
| **open owner decision** | A point this document does not decide; the decision that is needed is stated |
| edition | The manifest's `language_version` string, for example `2.5.8.1.1` |
| historical profile | V15, V16 or V17, the three repository wire profiles named by `manifest.json:profile` |
| unified profile | The profile of the companion design, identified by `profile` equal to `language_version` |
| label | A binding version label: a package-scoped string such as `0.4.32` or `39`, stored in the `versions` and `bindings` tables |
| snapshot | One immutable catalog entry (package name, selection, manifest, tables), keyed by its Snapshot ID |
| pin | A direct reference by exact `ImplHash` inside a function body, spelled `call("<ImplHash>", "<ContractHash>", …)` |
| obligation | One row of `verification_obligations`: a check that a caller owes for its body, a call or its public contract |
| run | One row of `verification_runs`: the recorded outcome of one obligation under one toolchain |
| receipt | Evidence kept outside the package tables: request receipts, local proof receipts, build receipts |
| certificate | The optional `certificate` member of a run row |

Code citations have the form `file:line` or `file:first-last`, relative to `draft/src/`. The prefixes `library/` and `server/` name the two source directories under it, `draft/src/library` and `draft/src/server`.

## 2. Method and sources

The inventory was taken read-only at `15f78aea`. No file was changed and no build or test was run. Counts are the numbers of entries in each table's `<table>.index.json`; they were compared with the numbers of records in the `<table>.json` text dumps of the same package, with zero mismatches over the 22 package directories. Scans of function bodies are keyword scans of the stored source text; they show which construct families occur and are not a semantic classification. Code statements cite the window that carries them.

## 3. Registry of historical data

### 3.1 Wire profiles

| Profile | `manifest.json:profile` | Selection rule | Tables | Packages on disk at the baseline |
|---|---|---|---|---|
| V15 | `llmlang.spg.tables.v15` | Base profile of every edition except `2.5.9.1.1` (`library/record.rs:1285-1292`) | 15 | 21 directories: 9 shipped packages, 10 examples, 2 fixtures |
| V16 | `llmlang.spg.tables.v16` | Edition equal to the exact-layouts edition `2.5.9.1.1` (`library/record.rs:1285-1292`, `library/language_version.rs:15`) | 15 | None; only packages built by tests |
| V17 | `llmlang.spg.tables.v17` | Edition `2.5.8.1.1` and the `v17` name (`library/record.rs:1293-1296`); for an in-memory package, the presence of an `imports` table (rule R-4, `library/spg.rs:327-339`) | 16 | 1: `packages/darwin_io` |
| Unified | Equal to `language_version` (`library/record.rs:1281-1283`) | Owner decision of 2026-12-12 | 17 | None; the production wire profile is not enabled |

All 22 package directories on disk carry edition `2.5.8.1.1`, registry digest `455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6` and an empty entry point.

**Manifest** (`library/spg.rs:167-176`, `283-291`). The stored members are `profile`, `language_version`, `language_component_registry_digest` (omitted when empty) and `dependencies`, a map from the dependency's package name to its exact selected label. A unified manifest carries exactly the first three members, and a `dependencies` member is rejected even when it is empty (rule R-1, `library/spg.rs:314-322`).

**Container** (`library/spg.rs:77-81`). Each table has one `<table>.dump` with the magic `LLSPG\x0b\r\n` and one LZ4-compressed Protobuf frame per record behind a 40-byte header (compressed length, raw length, 32-byte storage Content Hash); one `<table>.index.json` from Content Hash to frame offset; and an optional `<table>.json` ProtoJSON dump. A record is at most 1 MiB before compression and metadata at most 16 MiB. The 15 historical tables are listed at `library/spg.rs:59-75`; the 14 registered build targets at `library/spg.rs:84-99`.

**Record schemas** (`table_records!`, `library/record.rs:1518-1661`; key construction `1379-1413`):

| Table | Wire profile | Storage key | Columns |
|---|---|---|---|
| `versions` | all | `version_hash` | `version_hash`, `version` (the label), `binding_hash` |
| `bindings` | all | `version_hash:interface_hash:arch:os` | plus `impl_hash` |
| `exports` | all | `version_hash:interface_hash` | plus `declaration` (`abi`, `symbol`, optional `signature`) |
| `functions` | V15 | `impl_hash` | `function_signature_hash`, `provided_contract_hash`, `arch`, `os`, and either `canonical_body` (source text) or `c_import` |
| `functions` | V17 | `impl_hash` | the same columns; a foreign body is the message `{"foreign": {"importHash", "symbol"}}` |
| `imports` | V17 | `import_hash` | `provider` (`abi`, `library`, `linkage`) |
| `function_signatures` | all | `function_signature_hash` | `function_signature_content` (the signature text, parameter names included) |
| `contracts` | all | `contract_hash` | `contract_kind`, optional `state_signature`, `user_request_texts`, `review_records` |
| `contract_rules` | all | `contract_hash:rule_hash` | `kind`, optional `error_label`, `predicate`, `check_boundary` |
| `interfaces` | all | `interface_hash` | `name`, `public_contract_hash` |
| `constants` | all | `constant_hash` | `name`, `canonical_declaration` |
| `structures` | V15 | `struct_impl_hash` | `type_hash`, optional `contract_hash`, `canonical_declaration` |
| `structures` | V16 | `struct_impl_hash` | `identity_hash`, optional `contract_hash`, `canonical_declaration` |
| `structure_types` | V15 | `type_hash` | `identity_hash`, `aggregate_kind`, `ordered_member_types` |
| `structure_types` | V16 | `type_hash` | `layout_hash` |
| `structure_layouts` | V15 | `layout_hash` | `type_hash`, `target_abi_profile`, `layout_descriptor` |
| `structure_layouts` | V16 | `layout_hash` | `struct_impl_hash`, `target_abi_profile`, `layout_descriptor` |
| `structure_bindings` | V15 | `version_hash:name`, with `:arch:os` appended when scoped | `name`, `struct_impl_hash`, optional `arch`, `os` |
| `structure_bindings` | V16 | `version_hash:structure_name:abi:version` | `structure_name`, `target_abi_profile`, `type_hash` |
| `verification_obligations` | all | `obligation_hash` | `kind`, `caller_impl_hash`, optional `callee_impl_hash`, `struct_impl_hash`, `public_contract_hash`, `caller_required_contract_hash`; `verification_context_hash` |
| `verification_runs` | all | `run_id` | `obligation_hash`, `status`, `toolchain_digest`, `checked_at`, optional `certificate` |

A historical `functions` row admits exactly one storage shape: source text, a V17 foreign body, or (V15 only) a `c_import` column (`library/record.rs:1346-1363`). The ProtoJSON projection chooses the V17 message when the table is `imports` or the row carries a foreign body, and the edition-derived base profile otherwise (`library/spg.rs:135-142`).

### 3.2 Identity formulas

**Identities stored in SPG records.** Every identity is `SHA-256(domain ‖ preimage)`; the historical server families join the parts through JSON serialization, the library families through a NUL byte.

| Identity | Historical domain tag and preimage | Defined at | Under the unified profile |
|---|---|---|---|
| FunctionSignatureHash | `llmlang-function-signature/v2` over the domain, the edition, the literal `sha256:`, the registry digest and the signature text | `library/signature.rs:835-846` | Reused unchanged |
| ImplHash, authored scalar body | `llmlang-server-implementation-v1` over signature, body (source text), provided contract hash, plus `arch` and `os` when either is set | `server/changes.rs:412-421` | Replaced by `llmlang-implementation/v2` (`library/semantic_identity.rs:30-47`) |
| ImplHash, native body | `llmlang-native-source-impl/v2` over the typed signature, the source body, the provided contract hash, the map from interface call to `InterfacePin` (name, provider `version_hash`, interface hash, required contract hash), plus `arch` and `os` | `server/native.rs:222-227`, `server/native.rs:1918-1947` | Replaced |
| ImplHash, V15 C import | `llmlang-server-c-import-v1` over signature, `c_import`, provided contract hash | `server/changes.rs:423-435` | Replaced by the foreign envelope |
| `import_hash` (V17) | `llmlang-c-import-provider/v1` over the provider | `library/c_abi.rs:622` | Replaced by the storage key `library:type` |
| RuleHash | `llmlang-server-rule-v1` over the rule | `server/changes.rs:390-392` | Record reused unchanged |
| ContractHash | `llmlang-server-contract-v3` over kind, state signature, edition, the `sha256:`-prefixed registry digest and the ordered rule hashes | `server/changes.rs:394-410` | Record reused unchanged; ProvidedContractHash keeps its formula |
| InterfaceHash | `llmlang-server-interface-v1` over name and public contract hash | `server/changes.rs:437-442` | Record reused unchanged |
| ConstantHash | `llmlang-constant/v1` | `library/constant.rs:82` | Record reused unchanged |
| Structure identities, legacy family | `llmlang-structure-shape/v1`, `llmlang-structure-type/v2`, `llmlang-structure-declaration/v1`, `llmlang-structure-layout/v1` (Linux x86-64 C ABI, version 1) | `library/structure.rs:462-500`, `library/structure.rs:738-750` | Replaced by the exact family; **open owner decision** (O-3) |
| Structure identities, exact family | `llmlang-structure-shape/v2`, `llmlang-structure-declaration/v2`, `llmlang-structure-layout/v2`, `llmlang-structure-type/v3` | `library/structure_layout.rs:212-215`, `library/structure_layout.rs:247-249`, `library/structure_layout.rs:280-285` | Reused unchanged |
| State contract and rule (absent on disk) | `llmlang-state-contract/v1`, `llmlang-state-rule/v1` | `library/state_contract.rs:324-341` | Not exercised by any stored row |
| `version_hash` | `llmlang-server-version-v1` over `{"version": label}` | `server/changes.rs:444-446` | Replaced by VersionHash `llmlang-selected-publication/v1` (`library/selected_manifest.rs:18`) |
| `binding_hash` | `llmlang-server-bindings-v3`, `-v4`, `-v5` or `-v6` over the binding rows of one label, with structure bindings and native exports by edition | `server/changes.rs:448-470` | No unified spelling (U-VER-1) |
| Storage Content Hash | `llmlang-spg-content/v1` over canonical JSON `{"key", "content"}` | `library/record.rs:951-955` | Reused unchanged |
| Snapshot ID | `llmlang-server-snapshot/v1` over the serialized whole `Program` (name, selection, manifest, tables) | `server/lib.rs:3913-3932` | Replaced by `llmlang-spg-snapshot/v1` (`library/record.rs:985-1010`); the framing is proposed (O-7) |

Two properties of the historical formulas drive the migration graph of section 4. The native `ImplHash` includes the provider's `version_hash`, so a caller's identity depends on the version label of the package it calls. The historical `version_hash` is the hash of the label string, so every row stamped with it is keyed by a label, not by content.

**Identities of evidence, receipts and build inputs.** The server and library sources contain 98 distinct domain tags at the baseline. The table groups them; the complete list of the last group follows it.

| Group | Count | Domain tags | Stored in a package |
|---|---|---|---|
| Stored SPG identities | 26 | The rows of the table above, including the four `llmlang-server-bindings-*` tags | Yes, as keys and hash columns |
| Unified-profile identities | 6 | `llmlang-semantic-ast/v1`, `llmlang-implementation/v2`, `llmlang-static-variable-v1`, `llmlang-selected-publication/v1`, `llmlang-spg-snapshot/v1`, `llmlang-pinned-selection/v1` | Only in unified packages, none on disk |
| Verification evidence | 6 | `llmlang-verification-context/v1`, `llmlang-verification-context/v2`, `llmlang-verification-obligation/v1`, `llmlang-verification-input/v1`, `llmlang-verification-run/v2`, `llmlang-verification-toolchain/v1` | Yes, as `verification_context_hash`, `obligation_hash`, `run_id` and `toolchain_digest` |
| Receipts and certificates | 5 | `llmlang-canonical-proof-query/v1`, `llmlang-local-verdict/v1`, `llmlang-local-run/v1`, `llmlang-certificate-query/v1`, `llmlang-bool-enumeration/v1` | Only the certificate format, in the `certificate` member |
| Offline-conversion identities | 2 | `llmlang-function-signature/v1`, `llmlang-upgrade-v9-verification-context/v1` (`server/upgrade.rs:474`, `server/upgrade/unsigned.rs:1053`) | No |
| Schema identifiers (not hashes) | 4 | `llmlang-spg/v1`, `llmlang-primitive-contracts/v1`, `llmlang-linux-syscall-contracts/v3`, `llmlang-ci-cache-stats/v1` | No |
| Build and verification inputs | 49 | Derived at build or verification time: generic integer specializations, primitive boundaries and the runtime fingerprint, proof queries, cleanup and admission projections | No |

<details>
<summary>Build and verification input identities (49 domain tags)</summary>

- Generic integer specializations (`server/generic_arithmetic.rs`): `llmlang-fixed-integer-binding/v1`, `llmlang-fixed-integer-contract-rule/v1`, `llmlang-fixed-integer-contract/v1`, `llmlang-fixed-integer-implementation/v1`, `llmlang-fixed-integer-interface/v1`.
- Primitive boundaries and runtime fingerprint (`server/primitive_contracts.rs`, `server/callable_source.rs`, `server/syscall_contracts.rs`): `llmlang-atomic-primitive/v1`, `llmlang-c-import-boundary/v1`, `llmlang-cpu-supports-boundary/v1`, `llmlang-host-thread-primitive/v1`, `llmlang-libc-io-primitive/v1`, `llmlang-register-asm-boundary/v1`, `llmlang-unsafe-source-boundary/v1`, `llmlang-guarded-floating-provider/v1`, `llmlang-trap-boundary/v1`, `llmlang-private-worker-mapping-call/v1`, `llmlang-primitive-runtime/v3`.
- Boogie (`server/boogie_lower.rs`, `server/boogie_verify.rs`): `llmlang-boogie-generator-input/v1`, `llmlang-boogie-public-declaration/v1`, `llmlang-boogie-query/v2`, `llmlang-rust-boogie-proof/v2`.
- State proofs (`server/state_solver.rs`): `llmlang-rust-state-proof/v2`, `llmlang-state-query/v1`, `llmlang-state-composition-input/v1`.
- Floating point (`server/floating_native.rs`): `llmlang-floating-query/v1`, `llmlang-rust-floating-proof/v3`, `llmlang-rust-floating-guard-unsat/v1`, `llmlang-floating-public-caller/v1`, `llmlang-floating-public-generator-input/v1`.
- Sequences and concurrency (`server/sequence_proof.rs`, `server/concurrency_checks.rs`): `llmlang-sequence-query/v1`, `llmlang-sequence-toolchain/v1`, `llmlang-concurrency-query/v1`, `llmlang-rust-concurrency-proof/v2`.
- Cleanup proofs (`server/native/provider_cleanup.rs`, `server/native/cleanup_verification.rs`, `server/native/cleanup_exit.rs`, `server/native_resource/affine/cleanup_exit.rs`): `llmlang-pinned-cleanup-projection/v1`, `llmlang-imported-cleanup-call/v1`, `llmlang-imported-cleanup-provider/v1`, `llmlang-imported-native-cleanup-proof/v1`, `llmlang-own-provider-cleanup/v1`, `llmlang-own-provider-cleanup-proof/v1`, `llmlang-bounded-cleanup-exit/v1`, `llmlang-native-cleanup-query/v1`.
- Portable admission and backend inputs (`server/provider_admission.rs`, `server/lib.rs`, `server/scalar_backend.rs`, `server/parameter_discovery.rs`, `server/native_region.rs`): `llmlang-portable-provider-admission/v1`, `llmlang-portable-caller-proof-input/v1`, `llmlang-backend-obligation-input/v1`, `llmlang-backend-validation-input/v1`, `llmlang-resolved-calls-input/v1`, `llmlang-scalar-projection-input/v1`, `llmlang-parameter-discovery/v1`, `llmlang-managed-role-mapping/v1`.
- Linking (`server/c_abi.rs:443-446`): `llmlang-archive-library/v1`.

</details>

### 3.3 Shipped packages

Ten directories under `draft/packages`. Table 1 gives the profile, the label and the dependency pins of each manifest.

Table 1. Shipped packages: profile, label and dependency pins (measured).

| Package | Wire profile | Label | `dependencies` (package → label) |
|---|---|---|---|
| `builtin` | V15 | `0.4.32` | none |
| `syscalls` | V15 | `39` | `builtin` `0.4.32` |
| `darwin_io` | V17 | `0.3.0` | none in the manifest; `packages/README.md` lists `builtin` `0.4.32` (section 5, point 13) |
| `libm` | V15 | `0.6.32` | `builtin` `0.4.32` |
| `linux_net` | V15 | `0.1.2` | none |
| `stdlib` | V15 | `0.9.42` | `builtin` `0.4.32`, `darwin_io` `0.3.0`, `syscalls` `39` |
| `libc` | V15 | `57` | `builtin` `0.4.32`, `stdlib` `0.9.42`, `syscalls` `39` |
| `bootstrap_rust_compiller` | V15 | `24` | `builtin` `0.4.32`, `stdlib` `0.9.42` |
| `bootstrap_scalar_stdio` | V15 | `1` | `builtin` `0.4.32`, `stdlib` `0.9.42`, `syscalls` `39` |
| `bootstrap_spg_framing` | V15 | `1` | `builtin` `0.4.32`, `stdlib` `0.9.42` |

A label is scoped to a package name, and the catalog admits one snapshot per `(name, label)` (`server/lib.rs:3117-3137`). The labels `1` and `24` therefore identify different versions of different packages, and no label is unique across packages.

Table 2. Shipped packages: records per table (measured). Target scopes: P is portable (empty `arch` and `os`), L is `x86_64`/`linux`, M is `aarch64`/`macos`.

| Package | Functions | Signatures | Contracts | Rules | Interfaces | Bindings | Constants | Structures | Structure types | Structure bindings | Exports | Imports | Obligations | Runs | Function scopes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `builtin` | 4 | 85 | 9 | 8 | 4 | 4 | 0 | 0 | 0 | 0 | 0 | — | 4 | 4 | 3 L, 1 P |
| `syscalls` | 358 | 298 | 359 | 358 | 355 | 355 | 5 | 0 | 0 | 0 | 0 | — | 717 | 358 | 358 L |
| `darwin_io` | 10 | 10 | 8 | 9 | 10 | 10 | 0 | 0 | 0 | 0 | 0 | 1 | 10 | 20 | 10 M |
| `libm` | 134 | 88 | 46 | 567 | 153 | 157 | 0 | 0 | 0 | 0 | 0 | — | 289 | 1518 | 24 L, 110 P |
| `linux_net` | 2 | 2 | 2 | 2 | 2 | 2 | 0 | 1 | 1 | 1 | 0 | — | 4 | 4 | 2 L |
| `stdlib` | 53 | 47 | 26 | 31 | 42 | 53 | 5 | 5 | 4 | 5 | 0 | — | 145 | 103 | 11 L, 11 M, 31 P |
| `libc` | 23 | 23 | 8 | 7 | 23 | 20 | 0 | 0 | 0 | 0 | 17 | — | 71 | 54 | 20 L, 3 P |
| `bootstrap_rust_compiller` | 33 | 25 | 1 | 0 | 2 | 2 | 0 | 0 | 0 | 0 | 0 | — | 96 | 38 | 2 L, 31 P |
| `bootstrap_scalar_stdio` | 4 | 3 | 1 | 0 | 4 | 4 | 0 | 0 | 0 | 0 | 0 | — | 4 | 1 | 4 L |
| `bootstrap_spg_framing` | 55 | 43 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0 | — | 233 | 88 | 1 L, 54 P |
| Total | 676 | 624 | 461 | 982 | 596 | 608 | 10 | 6 | 5 | 6 | 17 | 1 | 1573 | 2188 | |

Each package has one `versions` row. No package stores a `structure_layouts` row. Every directory holds all fifteen table files, including empty ones.

Table 3. Recorded runs by status (measured). `ASSUMED` is assigned to primitive boundaries (`server/primitive_contracts.rs:269`, `server/syscall_contracts.rs:792`); `PROVED_UNDER_ASSUMPTION` is a `VERIFIED` result that rests on primitive assumptions (`server/verification_runs.rs:341-344`); `UNKNOWN` is an undecided solver outcome (`server/verification_runs.rs:536-557`).

| Package | VERIFIED | PROVED_UNDER_ASSUMPTION | ASSUMED | UNKNOWN | Certificates |
|---|---|---|---|---|---|
| `builtin` | 0 | 0 | 4 | 0 | 0 |
| `syscalls` | 0 | 0 | 358 | 0 | 0 |
| `darwin_io` | 0 | 0 | 20 | 0 | 0 |
| `libm` | 1197 | 0 | 144 | 177 | 0 |
| `linux_net` | 4 | 0 | 0 | 0 | 0 |
| `stdlib` | 67 | 18 | 18 | 0 | 2 |
| `libc` | 11 | 24 | 19 | 0 | 0 |
| `bootstrap_rust_compiller` | 17 | 21 | 0 | 0 | 0 |
| `bootstrap_scalar_stdio` | 0 | 1 | 0 | 0 | 0 |
| `bootstrap_spg_framing` | 55 | 33 | 0 | 0 | 0 |
| Total | 1351 | 97 | 563 | 177 | 2 |

Further measured properties of the shipped packages:

- **Storage shapes.** 666 `functions` rows store source text; the 10 rows of `darwin_io` store V17 foreign bodies; no package has a `c_import` row. `darwin_io` has the only `imports` row: `{"abi": "macos-aarch64-c", "library": "System", "linkage": "system_library"}`, with `import_hash` `4871ea7f8c1947fcce8a5c9845f3cbaf84aeb7a9dbab0d2ce74eff310201f5ad`.
- **Functions without a binding.** 14 `functions` rows are selected by no `bindings` row: 3 in `syscalls` (raw wrappers such as `{ builtin::syscall(58) }`), 8 in `libm` and 3 in `libc` (bodies that call `total_scalar(...)`). `libm` has 157 bindings for 134 functions because 4 interfaces carry a portable and a Linux x86-64 binding.
- **Direct pins.** Bodies contain 376 pins in the plain `call("<ImplHash>", …)` form: `libm` 9, `libc` 5, `bootstrap_rust_compiller` 129, `bootstrap_spg_framing` 233. A further 173 escaped pins occur inside byte-string literals of `bootstrap_rust_compiller` (section 5, point 5). No shipped package pins an implementation owned by another package.
- **Body size.** The stored source text totals 761,472 bytes. The largest single body is 124,703 bytes (`bootstrap_rust_compiller`), then 33,157 (`bootstrap_spg_framing`), 23,350 (`libm`) and 4,653 (`stdlib`).
- **Rule kinds and contracts.** `ensures` 586, `syscall_boundary` 358, `requires` 23, `foreign_abi` 5, `foreign_effect` 4, `error_guard` 3, `error_declaration` 3. The `process_case` rules (55) and most `error_guard` and `error_declaration` rules (5 each) belong to the examples. Every contract row of the 22 package directories has kind `function`; no row has a review record, and the 40 stored request texts split into 35 for the shipped packages and 5 for the examples. The 17 `exports` rows of `libc` all declare `linux-x86_64-sysv`.
- **Construct families in stored text** (keyword scan, indicative only). `bootstrap_rust_compiller`: `while` in 23 functions, `match` in 18, `loop {` in 7, `Vec<` in 6. `bootstrap_spg_framing`: `while` in 38, `match` in 20, `loop {` in 19, `Vec<` in 4. `stdlib`: `match` in 26, `unsafe {` blocks in 18, `while` in 9. `libc`: `unsafe {` blocks in 19, `match` in 2. The fixture `bootstrap_lowering`: `while` in 33, `match` in 19, `loop {` in 2, `for (` in 2, `extern` and `static` in 3. The bodies of `builtin`, `syscalls`, `linux_net` and `bootstrap_scalar_stdio` match none of these keywords. No stored body contains `asm!` or a SIMD vector type spelling.

Figure 2 in section 4.2 shows the dependency order of these packages.

### 3.4 Examples and checked-in fixtures

Ten directories under `draft/examples`, all V15, edition `2.5.8.1.1`, each with one interface and one binding, no structure and no export. The eleventh task, `0011-atomic-publication`, has no directory there; its checked-in SPG publication is a test fixture.

Table 4. Examples and fixtures (measured).

| Package | Label | `dependencies` (package → label) | Functions | Contracts | Rules | Obligations | Runs |
|---|---|---|---|---|---|---|---|
| `examples/0001-hello-world` | 1 | `builtin`, `stdlib` | 1 | 2 | 5 | 2 | 0 |
| `examples/0002-echo` | 1 | `builtin`, `stdlib` | 1 | 2 | 9 | 4 | 0 |
| `examples/0003-calculator` | 1 | `builtin`, `stdlib` | 5 | 6 | 41 | 25 | 0 |
| `examples/0004-syscall-echo` | 6 | `builtin`, `libc` `57`, `syscalls` `39` | 1 | 1 | 0 | 3 | 0 |
| `examples/0005-syscall-copy` | 6 | `builtin`, `libc` `57`, `stdlib`, `syscalls` `39` | 1 | 1 | 0 | 6 | 0 |
| `examples/0006-syscall-pipe-poll` | 1 | `syscalls` `39` | 1 | 1 | 0 | 6 | 1 |
| `examples/0007-syscall-child` | 1 | `builtin`, `syscalls` `39` | 1 | 1 | 0 | 6 | 1 |
| `examples/0008-syscall-tcp-echo` | 1 | `builtin`, `linux_net` `0.1.2`, `syscalls` `39` | 1 | 1 | 0 | 12 | 3 |
| `examples/0009-syscall-hello-world` | 1 | `builtin`, `syscalls` `39` | 1 | 1 | 0 | 2 | 1 |
| `examples/0010-balance-transfer` | 1 | `builtin`, `stdlib` | 5 | 6 | 22 | 18 | 0 |
| `fixtures/0011-atomic-publication` | 1 | `builtin` `1.2` | 1 | 1 | 1 | 6 | 4 |
| `fixtures/bootstrap_lowering` | 1 | `bootstrap_rust_compiller` `24`, `bootstrap_spg_framing` `1`, `stdlib` `0.9.42` | 51 | 1 | 0 | 205 | 77 |

`fixtures/` is `draft/build/server/tests/fixtures/`. The runs of the examples and fixtures are: 0006 ASSUMED 1; 0007 ASSUMED 1; 0008 VERIFIED 2 and ASSUMED 1; 0009 ASSUMED 1; 0011 PROVED_UNDER_ASSUMPTION 4; `bootstrap_lowering` VERIFIED 36 and PROVED_UNDER_ASSUMPTION 41.

Two properties of the fixtures matter for migration. `0011-atomic-publication` pins `builtin` at label `1.2`, a hosted-thread publication that exists only in the native test suite; the shipped `builtin` is `0.4.32`. `bootstrap_lowering` carries 201 plain pins and 5 escaped pins, and 6 of them name implementations owned by `bootstrap_rust_compiller` and `bootstrap_spg_framing`: it is the only checked-in package with cross-package direct pins.

### 3.5 Server state and state formats

**Records** (`server/lib.rs`). The catalog has no format number stored in it.

| Record | Fields | Defined at |
|---|---|---|
| `State` | `sequence`; `snapshots`, a map from Snapshot ID to `Program`; `workspaces`, a map from workspace id to `Workspace` | `server/lib.rs:266-271` |
| `Program` | `name`, `selection`, `manifest`, `tables`, and `unified`, which is omitted while false | `server/lib.rs:160-174` |
| `Selection` | `binding_version` (the label, serialized as `version`), `entry_point`, and `publication_projection`, an experimental opt-in omitted while false | `server/changes.rs:18-32` |
| `Workspace` | `base_snapshot`, `revision`, `committed`, `program`, `requests` (request id to `Receipt`), `reports` (revision to report) | `server/lib.rs:218-226` |
| `Receipt` | `digest`, `principal_uid`, `operations`, `result` | `server/lib.rs:258-264` |
| `PackageMetadata` (`package.json`) | `name`, `selection`, `snapshot_id` | `server/lib.rs:273-279` |
| `PendingCommit` | `state`, `snapshot_id` | `server/lib.rs:281-285` |

The package name is not a manifest member: it reaches a snapshot only through `package.json`. Empty `constants` and `exports` tables are omitted when a program is serialized and added back empty when it is deserialized (`server/lib.rs:176-188`), which is part of the historical Snapshot ID preimage.

**Stores** (`server/state_storage.rs`).

| Store | Location of the catalog | Notes |
|---|---|---|
| memory | process memory | The default of `Server::open` |
| json | `state.json` and `pending.json` | The only store on which `--migrate-vN-copy` is defined (`server/main.rs:87-92`) |
| sqlite | `state.sqlite3`, table `server_state(key IN ('state', 'pending'), payload BLOB)` | `server/state_storage.rs:41-46` |

A directory belongs to exactly one store (`server/state_storage.rs:29-34`). The current state format is 12 ([docs/server.md](../docs/server.md), offline state conversion; [RFC](../RFC.md), "Server state format 12").

**State formats 6 to 11.** `Server::migrate` converts an offline copy from a format that the operator names on the command line, `--migrate-v{6,7,8,9,10,11}-copy` (`server/main.rs:70-75`), to format 12. It requires a private directory, the exclusive directory lock, the JSON store and no pending commit (`server/lib.rs:362-381`). The conversions of `upgrade::migrate` (`server/upgrade.rs:58-204`) are:

| Input format | Conversion | Code (`server/upgrade.rs`, unless a path is given) |
|---|---|---|
| 6 | Binding `platform` becomes `arch` and `os`; `binding_hash` recomputed | `125-127`, `393-441` |
| below 8 | Language `0.1.0` with an empty digest becomes the current edition with the registry digest; signatures are re-hashed from the `linux-x86_64-native-v1` profile | `129-130`, `443-496` |
| 8 to 10 | Registry digest loses its `sha256:` prefix; signature hashes lose theirs | `131-136`, `206-238` |
| below 10 | Empty `arch` and `os` columns are added to function rows | `137-145` |
| below 9 | Contract rows lose `profile` and `typed_signature`; contracts, rules and interfaces are re-hashed | `146-147`, `498-651` |
| 9 | The retired unsigned spelling `UI8` to `UI64` becomes `U8` to `U64` in signatures, bodies and rule predicates; Linux x86-64 scopes are set for the syscall implementations and the raw syscall primitives | `148-152`, `660-713`; `server/upgrade/unsigned.rs:158-190` |
| 10 and below | Implementations are re-hashed and direct pins are rewritten, callees before callers | `161-163`, `240-358`, `360-384` |
| 11 | The `f80_copysign` body is rewritten; obligations and runs are cleared when the dependency pins changed | `154-160` |
| all | Dependency pins that name a snapshot are replaced by the selected label; snapshots are visited in dependency order and a cycle is rejected; run rows are normalized; each snapshot is validated and receives a new Snapshot ID; workspace bases and commits are remapped and their requests and reports are cleared; managed packages are regenerated | `46-56`, `72-86`, `100-109`, `164-167`, `185-200`, `715-784` |

The conversion returns `{"snapshot_ids": {old: new}, "smoke_snapshot_id": …}` (`server/upgrade.rs:203`). It regenerates the packages in a scratch directory and swaps directories by rename, with a rollback of the first rename when the second fails (`server/upgrade.rs:770-783`).

**How an old catalog is recognized.** `open` refuses it with `UnsupportedProfile` at three checks: an unsupported edition, a wrong registry digest, an invalid target scope or a contract row that still carries `profile` or `typed_signature` (`server/lib.rs:3745-3771`); a run row in another record layout (`server/verification_runs.rs:21-40`); or a dependency pin that is not a published `(name, label)` (`server/lib.rs:3779-3795`).

**Content of a state directory outside the catalog.** Managed package copies under `packages/<name>/<label>/` (`server/lib.rs:3108-3114`); `artifacts/` (`server/lib.rs:429`); `pending-package` (`server/lib.rs:3021`); `run-provenance/` (`server/verification_runs.rs:241-243`); `proof-cache/` (`server/lib.rs:2682`, `server/lib.rs:2710`); `certificates/` (`server/proof_certificates.rs:57`, `server/boolean_certificates.rs:156`); `portable-caller-cache/` (`server/provider_admission.rs:234`); `native-libraries/<os>-<arch>/` (`server/c_abi.rs:686`); `lock` (`server/lib.rs:414`). The duplicate index and the resolution receipts are derived memory that is never persisted (`server/lib.rs:327-347`).

### 3.6 Verification evidence and receipts

- **Obligations.** `obligation_hash` is `llmlang-verification-obligation/v1` over the row (`server/obligations.rs:156`, `server/verification_runs.rs:98`). Its context hash is `llmlang-verification-context/v1` over a context that contains either the package's `dependencies` map or, for a resolved binding, the `InterfacePin` with the provider's `version_hash` (`server/obligations.rs:137-148`), or `llmlang-verification-context/v2` over a projection input that contains the manifest, the selection and the call obligations (`server/verification_runs.rs:95-128`). The kinds stored on disk are `call_compatibility`, `body_conformance` and `public_refinement`. Deriving call obligations again removes every run whose obligation no longer exists (`server/obligations.rs:164-177`).
- **Runs.** `run_id` is `llmlang-verification-run/v2` over `obligation_hash`, `status`, `toolchain_digest` and `checked_at` (`server/verification_runs.rs:677-695`). `checked_at` is the wall-clock time of the verification (`server/verification_runs.rs:628-632`). `toolchain_digest` is `llmlang-verification-toolchain/v1` over a record that includes the digest of the server binary (`server/verification_runs.rs:703-716`, `server/verification_runs.rs:718-746`). A run row therefore differs between two builds and between two runs even for one obligation.
- **Certificates.** Two runs of `stdlib` carry a certificate of format `llmlang-bool-enumeration/v1`, with payloads of 66 and 68 bytes. A certificate is stored only when its payload is between 1 and 9,999 bytes (`library/verification_certificate.rs:50-52`). Protobuf field 8 carries it ([RFC](../RFC.md), the `--migrate-v11-copy` paragraph).
- **Local proof receipts.** Kept in the state directory, never in a package: keys `llmlang-canonical-proof-query/v1` and `llmlang-local-verdict/v1`, fingerprint `llmlang-local-run/v1` (`server/proof_receipts.rs:10-20`, `server/verification_runs.rs:241-243`); certificate queries `llmlang-certificate-query/v1` (`server/proof_certificates.rs:86`).
- **Other evidence fixtures.** `draft/build/server/tests/fixtures/adr_052_witnesses.jsonl` (28 lines) holds witnesses of the bounded concurrency model used by `0011-atomic-publication`.
- **Verification tools.** Boogie and Z3 only. The plan record names Boogie 3.5.5 and Z3 4.13.3 for one migration replay ([plan-adr.md](../../plan-adr.md), row 001).

### 3.7 Historical material stored outside packages

- **Identities embedded in server code.** The archived Snapshot IDs of `builtin` `0.3.1` and `0.3.4` (`server/lib.rs:95-98`, `server/lib.rs:191-198`); two archived SIMD implementations with their bodies and signature hashes (`server/lib.rs:99-102`, `server/lib.rs:3676-3694`); and a whitelist of six registered system packages keyed by name, label and Snapshot ID: `builtin` `0.3.1`, `0.3.4`, `0.3.5` and `linux.syscalls` `v6.12-2`, `v6.12-5`, `v6.12-6` (`server/lib.rs:989-997`, `library/language_version.rs:94-105`). None of these snapshots is on disk; they are recoverable from Git history only.
- **Archived function sources for identity replay.** 25 `.llm` files and 8 Rust modules, about 246 KB, are compiled into the server under `server/upgrade/` (`server/upgrade.rs:14-25`).
- **Package publishers.** The Python scripts under `draft/build/server` and its `tests` directory that publish packages; 101 of them call `commit_workspace` or a publisher helper, and the current publishers emit numeric labels (`draft/build/server/tests/binding_publisher_versions.py`).
- **Partial migration primitives.** `migrate_v17_imports` and `migrate_foreign_body` with `MigratedImports { imports, historical_package_pins, legacy_native_keys }` (`library/unified_imports.rs:127-190`, `254-282`); the membership projection (`library/graph_membership.rs:203`, `library/graph_membership.rs:681`; `server/publication.rs:124-186`); the unified Snapshot ID (`library/record.rs:985-1010`).

### 3.8 External proof assistants

No Logos, Lean, Coq or Isabelle receipt, certificate or obligation exists in any package, in the server state or in the server code; a word search for these names under `draft/src`, `draft/packages` and `draft/examples` finds nothing. The Logos and Lean material of the repository is research: the SPG-to-Lean pipeline brief ([RT-32](../../research/formal-verification/RT-32/RT-32-VERIFIED-SPG-TO-LEAN-PIPELINE.md)), which states that Lean is not the runtime or the semantic authority of LLMLang, and the parser-binding prototype under `research/PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding`. The evidence that migration must treat is the Boogie and Z3 evidence of section 3.6.

### 3.9 Representability of shipped function rows

The committed snapshot `draft/build/server/tests/fixtures/package_equivalence_snapshot.json` classifies every function row of the seven published packages and of the ten examples through a fixed decision order, and the test `every_shipped_row_has_an_explicit_equivalence_classification` (`server/float_oracle.rs:4880`) fails on any unclassified or silently reclassified row ([float equivalence oracle](implementation-073-075-float-equivalence-oracle.md), increment 3). The statuses mean: `EQUIVALENT`, the stored body projects through a canonical channel and the historical lowering produces the same AST under the same BodyHash; `NOT_REPRESENTABLE`, a canonical channel or the signature surface does not admit the row yet; `UNSUPPORTED_BY_OLD_FRONTEND`, the old frontend has no form for the stored body; `NATIVE_ROW`, the row is outside the canonical AST families by profile (foreign declarations, C imports, native operations, builtin primitives, unsafe ABI boundaries), and its equivalence evidence is compilation and execution.

Table 5. Classification of 602 shipped function rows (classification).

| Package | Rows | EQUIVALENT | NOT_REPRESENTABLE | UNSUPPORTED_BY_OLD_FRONTEND | NATIVE_ROW |
|---|---|---|---|---|---|
| `builtin` | 4 | 0 | 0 | 0 | 4 |
| `syscalls` | 358 | 0 | 0 | 0 | 358 |
| `darwin_io` | 10 | 0 | 0 | 0 | 10 |
| `libm` | 134 | 30 | 78 | 7 | 19 |
| `linux_net` | 2 | 0 | 2 | 0 | 0 |
| `stdlib` | 53 | 0 | 10 | 0 | 43 |
| `libc` | 23 | 3 | 0 | 8 | 12 |
| Ten examples | 18 | 6 | 2 | 7 | 3 |
| Total | 602 | 39 | 92 | 22 | 449 |

The 92 `NOT_REPRESENTABLE` rows split by recorded reason into: in `libm`, 46 whose own float body uses word ordered comparisons or word subtraction, 26 that call a named float function whose callee body the float fragment does not admit, and 6 with a literal or operator form that the float fragment does not admit (unsuffixed integer literals 2, an `i64` literal 2, bitwise word negation 2); in `stdlib`, 7 generic bodies, one float body with a word comparison, one record surface and one body that the scalar estimator does not admit on zero arguments; in `linux_net`, one record surface and one unresolved exact layout query; in the examples, one unresolved exact scalar call (`0010-balance-transfer`) and one body that the estimator does not admit (`0003-calculator`). The three bootstrap packages and the two fixtures are not part of the snapshot.

## 4. Migration dependency graph

### 4.1 Graph

The diagram is a proposed model of what migration reads, in which order it must act and where it computes a new identity. It specifies no algorithm.

```mermaid
flowchart TD
    subgraph HIST["Historical inputs (immutable)"]
        MAN["manifest.json<br/>profile, language_version, registry digest<br/>dependencies: package name to label"]
        PKG["package.json<br/>name, selection (label, entry point), old Snapshot ID"]
        IMP["imports (V17)<br/>import_hash, provider (abi, library, linkage)"]
        FN["functions<br/>canonical_body: source text, foreign body or c_import"]
        FIX["signatures, contracts, rules, interfaces,<br/>constants, structures"]
        BIND["bindings, exports, structure_bindings<br/>version_hash = hash of the label"]
        VER["versions<br/>version_hash, version, binding_hash"]
        EV["verification_obligations, verification_runs"]
    end
    subgraph EXT["External evidence (not stored in a package)"]
        VM["version_map<br/>(name, label) to provider VersionHash"]
        SL["system_linkages<br/>import_hash to Shared or Static"]
        ABIC["ABI compatibility evidence<br/>for the calling convention"]
    end
    subgraph ONE["Migration of one package, in traversal order"]
        M1["1. dependencies to IMPORTS.native_package<br/>version = provider VersionHash"]
        M2["2. V17 imports to IMPORTS *_library_only"]
        M3["3. foreign body to the foreign envelope<br/>callingConvention = C"]
        M4["4. body to the canonical AST<br/>re-pin direct calls to new ImplHash values"]
        M5["REHASH. BodyHash, then ImplHash v2<br/>(signature, body, contract, arch, os)"]
        M6["5. References: bindings.impl_hash, entry point,<br/>functions storage key, catalog keys"]
        M7["6. Membership to SelectedManifest v1<br/>(bindings, exports, roots, imports as library:type)"]
        M8["REHASH. VersionHash"]
        M9["7. Stamp version_hash into BINDINGS, EXPORTS,<br/>STRUCTURE_BINDINGS; write the VERSIONS row"]
        M10["8. Derive obligations again; drop runs"]
        M11["9. Re-verify; record new runs"]
        M12["REHASH. Snapshot ID<br/>llmlang-spg-snapshot/v1"]
        MAP["10. Mapping from old to new identities"]
    end
    VM -.-> M1
    MAN --> M1
    SL -.-> M2
    IMP --> M2
    ABIC -.-> M3
    IMP --> M3
    FN --> M3
    FN --> M4
    M3 --> M5
    M4 --> M5
    FIX --> M5
    M5 -->|"new callee ImplHash"| M4
    M5 --> M6
    BIND --> M6
    PKG --> M6
    M6 --> M7
    M1 --> M7
    M2 --> M7
    FIX --> M7
    M7 --> M8
    M8 --> M9
    VER -.->|"binding_hash and label are dropped"| M9
    M6 --> M10
    EV -.->|"not carried forward"| M10
    M10 --> M11
    M9 --> M12
    M11 --> M12
    M1 -->|"IMPORTS.version"| M12
    PKG -->|"package name is an input"| M12
    M5 --> MAP
    M8 --> MAP
    M12 --> MAP
    M8 -.->|"provider VersionHash feeds the importer's version_map"| VM
    classDef rehash stroke-dasharray: 6 4,stroke-width: 2px
    class M5,M8,M12 rehash
```

*Figure 1. Migration dependency graph. The left group is historical input, which migration reads and never mutates. The middle group is evidence that no package stores. The right group is the traversal of one package in order. Nodes with a dashed border (prefixed `REHASH`) compute a new identity. An arrow means "is an input of". The arrow from VersionHash back to `version_map` is the only edge that leaves one package and enters another: a provider's new VersionHash becomes the evidence of its importers.*

### 4.2 Traversal order

**Between packages.** Migration visits a provider before its importers, in the topological order of the `dependencies` graphs; a dependency cycle fails closed, as the historical conversion does (`server/upgrade.rs:100-109`). Figure 2 gives the order for the tree.

```mermaid
flowchart LR
    builtin["builtin 0.4.32"]
    linux_net["linux_net 0.1.2"]
    syscalls["syscalls 39"]
    darwin_io["darwin_io 0.3.0 (V17)"]
    libm["libm 0.6.32"]
    stdlib["stdlib 0.9.42"]
    libc["libc 57"]
    brc["bootstrap_rust_compiller 24"]
    bsf["bootstrap_spg_framing 1"]
    bss["bootstrap_scalar_stdio 1"]
    ex["examples 0001 to 0010"]
    f0011["fixture 0011-atomic-publication"]
    fbl["fixture bootstrap_lowering"]
    builtin --> syscalls
    builtin -.->|"listed by packages/README.md only; the manifest declares no dependency"| darwin_io
    builtin --> libm
    builtin --> stdlib
    darwin_io --> stdlib
    syscalls --> stdlib
    builtin --> libc
    stdlib --> libc
    syscalls --> libc
    builtin --> brc
    stdlib --> brc
    builtin --> bsf
    stdlib --> bsf
    builtin --> bss
    stdlib --> bss
    syscalls --> bss
    linux_net --> ex
    libc --> ex
    syscalls --> ex
    stdlib --> ex
    builtin --> ex
    brc --> fbl
    bsf --> fbl
    stdlib --> fbl
    f0011 -.->|"pins builtin label 1.2, which only the native test suite publishes"| builtin
```

*Figure 2. Migration order of the shipped packages, the examples and the fixtures. An arrow points from a dependency to its dependent, so the migration order reads from left to right. `builtin` comes first; `syscalls`, `darwin_io`, `libm` and the independent `linux_net` follow; then `stdlib`; then `libc`, the three bootstrap packages and the examples; `bootstrap_lowering` comes last because it depends on, and pins implementations of, two other packages. The two dashed edges are dependencies that a manifest does not declare: the README entry for `darwin_io` and the test-only `builtin` `1.2` of `0011-atomic-publication`.*

**Within a package.** The numbered steps of Figure 1, with the plan item that owns each:

| Step | Plan item | Reads | Produces |
|---|---|---|---|
| 1. `dependencies` to `IMPORTS.native_package` | 109 | The manifest's `dependencies`; `version_map` | One import row per dependency, with the provider's VersionHash as `version` |
| 2. V17 `imports` to the native-library types | 110 | `import_hash` and `provider`; linkage evidence | One `shared_library_only` or `static_library_only` row per library, and the old `import_hash` to key map |
| 3. Foreign bodies | 111 | The V17 foreign body; the provider; ABI evidence | The foreign envelope with `callingConvention` |
| 4. Bodies | 112 | The stored source text; the resolved catalog; the new `ImplHash` of every pinned callee | The canonical AST with re-pinned direct calls; target scopes preserved |
| Identity | 112 | The AST envelope; the signature hash; the provided contract hash; the scope | `BodyHash`, then `ImplHash` |
| 5. References | 113 | The old-to-new `ImplHash` map | `bindings.impl_hash`, the entry point, the storage keys of `functions`, and every row that names an implementation |
| 6. Membership | 114 | The unversioned binding tuples, exports, structure bindings, constants and roots | The SelectedManifest v1 projection |
| VersionHash | 115 | The SelectedManifest | `VersionHash` |
| 7. Stamping | 115 | `VersionHash` | `BINDINGS`, `EXPORTS` and `STRUCTURE_BINDINGS` rows keyed by the new hash; the `VERSIONS` row |
| 8. Evidence | 117 | The migrated graph | Obligations derived again; runs dropped |
| 9. Re-verification | 118 | The migrated graph and the resolved dependencies | New obligations and runs |
| Snapshot ID | 115 | All seventeen tables, the package name and the manifest | The unified Snapshot ID |
| 10. Mapping | 116 | Every identity produced above | The old-to-new mapping |

Three orderings are forced by the data. Steps 1 to 3 precede step 4 because a foreign body needs its `IMPORTS` rows and a package call needs its declared slot. Step 4 and the identity step iterate in the order of direct pins, a callee before its callers, because a pin is part of the caller's body. Step 9 precedes the Snapshot ID because run rows are part of its preimage, and the Snapshot ID is computed once, over the final tables.

### 4.3 Identity recomputation and cascades

| Identity | Historical | Unified | What changes with it |
|---|---|---|---|
| FunctionSignatureHash, ContractHash, RuleHash, InterfaceHash, ConstantHash | `llmlang-function-signature/v2`, `llmlang-server-contract-v3`, `llmlang-server-rule-v1`, `llmlang-server-interface-v1`, `llmlang-constant/v1` | The same formulas (unified profile, section 3) | Nothing: the rows are carried as they are |
| BodyHash | None; the source text is part of the ImplHash | `llmlang-semantic-ast/v1` over the AST envelope | Every function receives one |
| ImplHash | `llmlang-server-implementation-v1` or `llmlang-native-source-impl/v2` | `llmlang-implementation/v2` | The storage key of `functions`; `bindings.impl_hash`; the entry point; direct pins inside callers; `caller_impl_hash`, `callee_impl_hash` and `struct_impl_hash` of obligations; the in-memory duplicate index |
| `import_hash` | `llmlang-c-import-provider/v1` | The key `library:type` | The foreign bodies that name it (step 3) |
| `version_hash` | `llmlang-server-version-v1` over the label | VersionHash | The storage keys of `bindings`, `exports` and `structure_bindings`; the `versions` row |
| `binding_hash` | `llmlang-server-bindings-v3` to `-v6` | None | Dropped |
| Snapshot ID | `llmlang-server-snapshot/v1` over `Program` | `llmlang-spg-snapshot/v1` | The catalog key; `package.json`; `workspace.base_snapshot` and `committed`; every dependency pin of a state |

A cascade is complete when no stored value still names a historical identity. The cascade of ImplHash is the longest one: it reaches the pins in the bodies of callers, so each caller is re-hashed after its callees, and it reaches the obligations and runs, which is why evidence is handled by its own step. The cascade of VersionHash is short: it reaches only the three stamped tables and the `versions` row. The cascade of the Snapshot ID reaches only the catalog and the state records.

### 4.4 Properties of the graph

1. **No cycle through VersionHash.** Imports enter the SelectedManifest as `library:type` without versions (unified profile, section 5.6; rule U-IMP-6). A provider's VersionHash therefore does not depend on its importers, and an importer's VersionHash does not depend on the version selected for a provider.
2. **The Snapshot ID is a sink.** It depends on `IMPORTS.version` (the provider's VersionHash) and on the verification tables, and nothing inside the same snapshot depends on it (unified profile, section 3.1). Evidence that depends on the final Snapshot ID cannot be stored in the snapshot it identifies.
3. **Direct pins form the only identity cycle risk.** A pin is part of the caller's body bytes, so the caller's BodyHash depends on the callee's ImplHash. A cycle of pins has no solution and fails closed (`server/upgrade.rs:264-272`); a pin to the caller's own implementation is impossible by construction. Cross-package pins exist (`bootstrap_lowering`), so a provider must be hashed completely before its importers.
4. **Everything that depends on a label is left behind.** The native ImplHash (through the provider's `version_hash`), the `call_compatibility` context (through `dependencies`), the historical `version_hash`, `binding_hash` and Snapshot ID.
5. **Everything that does not depend on a label is carried.** Signatures, contracts, rules, interfaces, constants and the exact structure family keep their identities: the unified design adopts the signature and provided-contract formulas unchanged (unified profile, section 3), and no binding version label enters the signature, contract, rule or interface formulas (`library/signature.rs:835-846`, `server/changes.rs:390-442`).

### 4.5 Content of the old-to-new mapping

Plan item 116 requires that every migrated object be traceable to its historical source. The graph determines what the mapping must hold, per package: `(package name, old label, old Snapshot ID)` to `(VersionHash, new Snapshot ID)`; old `ImplHash` to new `ImplHash` and to `BodyHash`; `(dependency name, label)` to the provider's VersionHash; legacy `import_hash` to `library:type`; each direct pin's old and new callee; identities that collapse, when several historical rows receive one new identity; and the provenance of each external evidence input of steps 1 to 3. What already exists is `MigratedImports { historical_package_pins, legacy_native_keys }` (`library/unified_imports.rs:130-134`) and the `snapshot_ids` map of the offline conversion (`server/upgrade.rs:203`). Where the historical source text is kept is an **open owner decision** (section 5, point 7).

## 5. Points that need a decision before migration

Thirteen points where the stored historical data is not sufficient. None is decided here.

| No. | Point | What the baseline shows | Decision needed |
|---|---|---|---|
| 1 | Coverage of the canonical AST | Of 602 classified rows, 39 are `EQUIVALENT`, 92 `NOT_REPRESENTABLE`, 22 `UNSUPPORTED_BY_OLD_FRONTEND` and 449 `NATIVE_ROW` (Table 5). `syscalls`, `builtin` and `darwin_io` are outside the AST families by profile; `libm`, `stdlib` and `linux_net` have rows that the canonical projection rejects; `libc` and the examples have rows that the old frontend does not lower; the three bootstrap packages and the two fixtures are not classified. | **open owner decision**: gates AG-2 and AG-3 and boundaries O-1, O-2 and O-4 of the unified profile. Item 112 is implementable per family only. |
| 2 | Legacy structure family | `stdlib` and `linux_net` store V15 structure rows (6 structures, 5 types, 6 bindings) and no layout row. The exact family derives its type hash from a layout hash over a target ABI profile (`library/structure_layout.rs:212-215`, `247-249`), and the membership projection refuses a legacy structure binding (`server/publication.rs:141-152`, test `server/publication.rs:756-795`). | **open owner decision**: boundary O-3. Items 114 and 115 are blocked for `stdlib` and `linux_net`, and through the dependency order for `libc`. |
| 3 | Linkage evidence for `system_library` | `migrate_v17_imports` requires a caller-supplied `system_linkages` map and fails closed without it (`library/unified_imports.rs:168-169`). The single import of `darwin_io` is `System` on `macos-aarch64-c` with `system_library` linkage, the only ABI that admits system libraries (`library/c_abi.rs:139-142`); the package stores no proof that the library is a shared one. | **open owner decision**: the format and the provenance of the "verifiable evidence from the target SDK or provider" that item 110 requires. |
| 4 | Calling convention | `migrate_foreign_body` writes `callingConvention = "C"` unconditionally after checking that the provider's ABI equals the function's target (`library/unified_imports.rs:267-269`, `277-279`); `C` is the only admitted value (`library/unified_imports.rs:212-228`). Compatibility of `macos-aarch64-c` with the C convention is asserted, not proved. | **open owner decision**: item 111 and boundary O-4. |
| 5 | Identities inside string literals | `bootstrap_rust_compiller` stores 173 escaped `call("<ImplHash>", "<ContractHash>")` fragments inside byte-string literals, source text that the compiler emits as LLMLang output. They are data whose meaning is an identity. Rewriting them changes the compiler's output and its BodyHash; leaving them makes the compiler emit historical pins. | **open owner decision**: no boundary covers it. Item 108 needs a rule, and items 123–127 a regeneration step. |
| 6 | Cross-package direct pins | `bootstrap_lowering` pins 6 implementations owned by `bootstrap_rust_compiller` and `bootstrap_spg_framing`. A cycle of direct pins has no solution; the historical conversion fails closed on it (`server/upgrade.rs:264-272`). | **open owner decision**: the cycle handling of item 108. The hash-relevant dependency edges and cycles of LL-005 remain open in research ([Scenario 91](../../research/semantic-representation/RT-05/RESEARCH-SCENARIO-91-VERSIONED-CONTENT-ADDRESSES-AND-DIGEST-MIGRATION.md), section 5). |
| 7 | Parameter and local names; the source archive | FunctionSignatureHash covers the signature text with its parameter names (`library/signature.rs:835-846`), and the AST design keeps the signature text unchanged. Local names, comments and formatting leave identity. The unified FUNCTIONS row stores no source text (rule U-FN-6), and the readable view required by the contribution rules is the `canonicalBody` of `functions.json` ([CONTRIBUTING.md](../../CONTRIBUTING.md), package source storage). | **open owner decision**: where the historical source text is archived (the replay metadata of item 116), and whether parameter names stay reachable only through `function_signature_content`. |
| 8 | Evidence depends on labels, time and the server binary | The obligation context contains `dependencies` or the provider's `version_hash` (`server/obligations.rs:137-148`); the run identity contains `checked_at` and a toolchain digest that includes the server binary (`server/verification_runs.rs:628-634`, `server/verification_runs.rs:703-746`). No historical obligation or run can apply to a migrated identity, and no run is reproducible between environments. | **open owner decision**: boundary O-11 (verification context preimage). Item 117 invalidates; what item 118 can reuse is undecided. |
| 9 | Label space | Labels are package-scoped and not unique (`1`, `6`, `24`, `39`, `57`, `0.3.0`). `0011-atomic-publication` pins `builtin` `1.2`, which only a test publishes. The whitelist of registered system packages is keyed by labels (`library/language_version.rs:94-105`). A label stays unique across profiles in one catalog (`server/lib.rs:3126-3130`), so a migrated package that keeps its label collides with the historical snapshot of the same name. | **open owner decision**: boundary O-10, and whether a migrated package keeps a label at all. |
| 10 | Package name outside the manifest | The unified Snapshot ID and `static_variable_hash` require the owning package name as an input (`library/record.rs:985-990`, `library/semantic_identity.rs:49-56`), which reaches a snapshot only through `package.json`. | **open owner decision**: boundaries O-6 (U-SV-5) and O-7. A package directory without `package.json` cannot be migrated. |
| 11 | Record size limit | A record is at most 1 MiB; the largest stored body is 124,703 bytes of source text, and its AST envelope may exceed the limit. | **open owner decision**: boundary O-9. |
| 12 | Collapsing identities | Normalization removes trivia and local names from identity, so several historical `ImplHash` values may receive one new one; several bindings may then select one implementation. The historical conversion rejects conflicting rows under one identity (`server/upgrade.rs:324-328`). | **open owner decision**: the merge rule of item 108 and how the mapping records a many-to-one correspondence. |
| 13 | Manifest and README disagree | The manifest of `darwin_io` declares no dependency; `packages/README.md` lists `builtin` `0.4.32`. | **open owner decision**: whether `darwin_io` depends on `builtin`; the import table of the migrated package follows the answer. |

## 6. Numbers

Table 6. Counts at the baseline (measured).

| Set | Directories | Functions | Signatures | Contracts | Rules | Interfaces | Bindings | Structures | Obligations | Runs |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Shipped packages | 10 | 676 | 624 | 461 | 982 | 596 | 608 | 6 (5 types, 6 bindings) | 1573 | 2188 |
| Examples | 10 | 18 | 14 | 22 | 77 | 10 | 10 | 0 | 84 | 6 |
| Checked-in fixtures | 2 | 52 | 30 | 2 | 1 | 14 | 14 | 0 | 211 | 81 |
| Total | 22 | 746 | 668 | 485 | 1060 | 620 | 632 | 6 (5 types, 6 bindings) | 1868 | 2275 |

- Runs by status over all 2275: VERIFIED 1351, ASSUMED 563, PROVED_UNDER_ASSUMPTION 97, UNKNOWN 177. Certificates: 2. Distinct toolchain digests: 11.
- Constants 10, exports 17, imports 1, `versions` rows 22, layout rows 0. Functions without a binding: 14.
- Direct pins in stored text: 577 in plain form and 178 in escaped form; 6 of them cross a package boundary.
- Source text stored in `functions`: 761,472 bytes.
- Equivalence classification: 602 rows; 39, 92, 22 and 449 by status.
- Domain tags in `draft/src`: 98, grouped as in section 3.2.
- Archived sources compiled into the server: 25 `.llm` files and 8 Rust modules, about 246 KB.

## 7. Migration risks

The ten main risks, as input to the deterministic algorithm of item 108.

| No. | Risk | Evidence | Consequence for item 108 |
|---|---|---|---|
| 1 | Incomplete AST coverage | 563 of 602 classified rows are not `EQUIVALENT` (Table 5) | The algorithm refuses per package and fails closed; it never migrates a package partially |
| 2 | Hashing order | A direct pin is part of the caller's body; 577 plain pins are stored over the 22 package directories, and 6 of them cross a package boundary | A strict topology within and across packages, callees first; a cycle is rejected |
| 3 | Hidden dependence of the projection on the catalog or the host | The historical identity resolves calls for `LINUX_X86_64` through pins that carry `version_hash` (`server/native.rs:1934-1939`) | The projection must depend on neither the target of the host nor the version of a provider; otherwise item 120 cannot pass |
| 4 | Collapsing identities | Point 12 of section 5 | An explicit many-to-one mapping and a merge rule for bindings |
| 5 | Non-deterministic evidence | `checked_at` and the server binary digest are hashed into a run (point 8) | The determinism test of item 120 compares the tables without `verification_*` |
| 6 | Legacy structures | Point 2 of section 5 | Items 114 and 115 cannot complete for `stdlib`, `linux_net` and `libc` before the decision |
| 7 | External evidence | `version_map`, `system_linkages` and ABI evidence are the only inputs that no package stores (Figure 1) | Their provenance is recorded in the mapping, or the migration is not reproducible |
| 8 | Label space | Point 9 of section 5 | The rule that maps a label to a VersionHash is explicit, and the label of a migrated package is decided |
| 9 | Atomicity across a catalog | The historical conversion swaps one directory (`server/upgrade.rs:770-783`); a migration touches the state, every managed package and the mapping | Item 119 covers the whole catalog, with a rollback that leaves no partially published package |
| 10 | Loss of source text and of embedded identities | Points 5 and 7 of section 5 | Without a decision, the migrated packages lose their readable source, or the bootstrap compiler changes its output |

## 8. Breakdown of plan items 112–120

| Item | Work | Existing material to reuse | Order and blocking decisions |
|---|---|---|---|
| 112 | Bodies to the canonical AST; BodyHash and ImplHash recomputed; target scopes preserved | `body_hash`, `implementation_hash`, `SemanticFunction::new` (`library/semantic_identity.rs:25-130`); the source adapters `server/callable_source.rs` and `server/scalar_source.rs`; the pin rewrite and the cycle check of `server/upgrade.rs:264-285`, `server/upgrade.rs:360-384` | Per family; first the 39 `EQUIVALENT` rows and the 10 foreign rows. Blocked by point 1 |
| 113 | References to migrated identities | The precedents of `server/upgrade.rs:340-352`; the obligation replacement of `server/obligations.rs:164-177`; the graph validator `server/graph_validation.rs` as the final check | In one pass with item 112 |
| 114 | `BINDINGS`, `EXPORTS`, static variables, roots and membership | `publication_selection` (`server/publication.rs:124-186`); `selected_manifest_from_graph` and `validate_membership_closure` (`library/graph_membership.rs:203`, `library/graph_membership.rs:681`) | After item 113. Blocked by point 2 for packages with legacy structures; must close over the 14 unbound implementations |
| 115 | Labels to VersionHash; Snapshot ID; exact versions of imports | `SelectedManifest::version_hash` (`library/selected_manifest.rs:18`); `unified_snapshot_id` (`library/record.rs:985-1010`) | After item 114 and after the providers; needs the package name of `package.json` |
| 116 | The complete old-to-new mapping | `MigratedImports` (`library/unified_imports.rs:130-134`); `snapshot_ids` (`server/upgrade.rs:203`) | Accumulated from item 109; finalized after item 115; content in section 4.5 |
| 117 | Invalidation of certificates and receipts | The clearing of `server/upgrade.rs:196-198`, `server/upgrade.rs:353-356`, `server/upgrade.rs:605-607` | Inside the pass of items 112 to 114; the historical copy stays immutable |
| 118 | Full re-verification | `verification_runs::record` (`server/verification_runs.rs:569-582`) | After the staging of item 119 and before the final Snapshot ID |
| 119 | Atomic migration with rollback | The scratch-directory swap of `server/upgrade.rs:715-784`; the publication gate (`server/lib.rs:326`, `server/lib.rs:3210-3211`) | Extended from one directory to the whole catalog and the mapping |
| 120 | Determinism tests | The end-to-end tests of the offline conversion and of the MCP upgrade, `draft/build/server/tests/mcp_offline_migration_e2e.py` and `draft/build/server/tests/mcp_upgrade_e2e.py`, as precedents | Last; compares ASTs, hashes, the mapping, the SelectedManifest and the canonical dumps without `verification_runs` |

The implementable order is: the mapping skeleton of item 116; items 112 and 113; item 117; item 114; item 115; the staging of item 119; item 118; the publication of item 119; item 120. The critical path runs through the owner decisions on AST coverage and the structure family (points 1 and 2) and through the external evidence of items 109 to 111 (points 3 and 4).

Two bounded experimental observations of research support the order of items 117 to 119 without deciding them: a rewrite of embedded references changes the exact subjects that retained evidence names, and applying old evidence to rewritten subjects needs new verification or a checked correspondence rule ([digest migration and collision](../../research/semantic-representation/RT-05/RT-05-DIGEST-MIGRATION-AND-COLLISION-2026-11-25.md)); a staged closure is validated and selected atomically while the old selection stays readable ([durable digest migration](../../research/semantic-representation/RT-05/RT-05-DURABLE-DIGEST-MIGRATION-2026-11-25.md)). Both use an eight-object fixture and are not a production decision.

## 9. Inputs to plan items 107–120

| Item | Supplied here | Left to the item |
|---|---|---|
| 107 | The registry of section 3, the graph of section 4, the thirteen points of section 5, the counts of section 6 | The status decision of the plan |
| 108 | The traversal order, the recomputation table, the ten risks and the decision points | The algorithm: traversal, reference conversion, identity computation, cycle handling and rejection on ambiguity |
| 109, 110 | The dependency pins of Tables 1 and 4, the import row of `darwin_io`, the label-space point | The complete migrator, the snapshot mapping and the linkage evidence |
| 111 | The ten foreign bodies and their provider | The ABI compatibility evidence |
| 112, 113 | The classification of Table 5, the stored pins, the reference cascade of section 4.3 | The projection, the hashing order and the reference update |
| 114, 115 | The binding, export and structure counts, the membership and Snapshot ID inputs | The membership, VersionHash and Snapshot ID computation |
| 116 | The mapping content of section 4.5 | The implementation |
| 117–120 | The evidence model of section 3.6, the atomicity precedent, the determinism boundary | Invalidation, re-verification, rollback and the tests |

Against the acceptance criterion of item 107, the registry accounts for every category named by the task (profiles, packages, objects, versions, references, receipts and verification evidence) that the tree holds at the baseline: 22 package directories, the server state formats, the state directory, the evidence and receipts, and the identities embedded in code. Three things cannot be accounted for from the tree and are stated as limits: the state directories of deployments, which exist outside the repository; the superseded snapshots that remain only in Git history, such as the six whitelisted system packages; and an equivalence classification of the three bootstrap packages and the two fixtures.

## 10. Validation performed and not performed

Performed:

- Read at `15f78aea`: plan rows 107–128, the unified profile design (sections 3, 5, 8 and 9), the AST design, the float equivalence design (the classification semantics), the cited code windows, the research index and the cited research documents.
- Counts: the entries of each `<table>.index.json` compared with the records of the `<table>.json` dump of the same package, over 22 package directories, with zero mismatches.
- The two Mermaid diagrams parsed with Mermaid 12.4.1 through `mermaid.parse` (diagram type `flowchart-v2`) in Node 24.15.0, with DOMPurify replaced by a stand-in module. A deliberately broken diagram failed the same check, and the six diagrams of the two companion designs parsed.
- Every relative link of this document resolves to a file of the tree at the baseline.

Not performed:

- No rendering: the environment has no headless browser, and rendering on GitHub was not checked.
- No build and no test: the code statements were established by reading.
- The keyword scans of stored bodies are text scans, not a semantic classification.
- No equivalence classification exists for the three bootstrap packages and the two fixtures.
- The counts hold at the baseline and change with any re-publication of a package.

## Sources

- [Plan rows 107–128](../../plan-adr.md)
- [ADR-073 — Unified imports, target-reachable package dependencies and foreign calling conventions](073-unified-imports-and-foreign-calling-conventions.md)
- [ADR-074 — Canonical AST body identity and advisory duplicate discovery](074-bodyhash-and-duplicate-discovery.md)
- [ADR-075 — Content-addressed binding versions](075-content-addressed-binding-versions.md)
- [ADR-020 — Immutable objects and ImplHash calls](020-immutable-objects-and-implhash-calls.md)
- [ADR-050 — Function target scopes](050-function-target-scopes.md)
- [ADR-061 — Select package dependencies by exact binding version](061-exact-package-dependency-versions.md)
- [ADR-069 — Package verification run history](069-package-verification-run-history.md)
- [Canonical AST design](implementation-073-075-ast.md)
- [Unified profile design](implementation-073-075-unified-profile.md)
- [Float equivalence oracle design](implementation-073-075-float-equivalence-oracle.md)
- [Library: records and wire profiles](../src/library/record.rs), [persistence](../src/library/spg.rs), [language versions](../src/library/language_version.rs), [unified imports](../src/library/unified_imports.rs), [C ABI](../src/library/c_abi.rs), [signatures](../src/library/signature.rs), [semantic identity](../src/library/semantic_identity.rs)
- [Server: catalog](../src/server/lib.rs), [changes and identities](../src/server/changes.rs), [offline conversion](../src/server/upgrade.rs), [state storage](../src/server/state_storage.rs), [verification runs](../src/server/verification_runs.rs), [obligations](../src/server/obligations.rs), [proof receipts](../src/server/proof_receipts.rs), [native compilation](../src/server/native.rs), [publication](../src/server/publication.rs)
- [Server guide, offline state conversion](../docs/server.md); [architecture RFC](../RFC.md)
- [Package catalog](../packages/README.md); [examples](../examples/README.md); [equivalence snapshot](../build/server/tests/fixtures/package_equivalence_snapshot.json)
- Research, not decisions: [RT-21 self-development and bootstrap roadmap](../../research/toolchain-and-collaboration/RT-21/RT-21-LLMLANG-SELF-DEVELOPMENT-AND-BOOTSTRAP-ROADMAP.md), [Scenario 91 versioned content addresses and digest migration](../../research/semantic-representation/RT-05/RESEARCH-SCENARIO-91-VERSIONED-CONTENT-ADDRESSES-AND-DIGEST-MIGRATION.md), [digest migration and collision](../../research/semantic-representation/RT-05/RT-05-DIGEST-MIGRATION-AND-COLLISION-2026-11-25.md), [durable digest migration](../../research/semantic-representation/RT-05/RT-05-DURABLE-DIGEST-MIGRATION-2026-11-25.md), [RT-32 SPG-to-Lean pipeline](../../research/formal-verification/RT-32/RT-32-VERIFIED-SPG-TO-LEAN-PIPELINE.md)
