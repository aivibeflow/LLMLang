# ADR-073/074/075 implementation — independent semantic audit · 15 December 2026

**Plan item:** [141](../plan-adr.md) — "Conduct an independent semantic audit of the ADR-073/074/075 implementation. Use a separate auditing agent. Map every normative requirement and acceptance criterion to specific production code and a test."

**Audited revision (pinned):** `implement/adr-073-075-audit-sem` @ [`9e34bcd4a0d81f0b3a10288c24fe7ed1f6df604b`](https://github.com/aivibeflow/LLMLang/commit/9e34bcd4a0d81f0b3a10288c24fe7ed1f6df604b). Every file:line below refers to that revision. The auditor was read-only on code; the only repository changes are this document and the status cell of plan item 141.

**Verdict.** The identity layer is right: every formula the profile defines (BodyHash, ImplHash, VersionHash, storage Content Hash, `static_variable_hash`, the proposed Snapshot ID, the profile dispatch) matches its specification, is recomputed from carried bytes on every read path, and reproduces the worked vectors of the specification independently. The profile is not yet a faithful implementation of its specification at the admission and publication layers, and one whole schema element of the accepted ADR-073 is missing. Nine P1 findings (semantic divergences or holes), twenty-four P2 findings and thirteen remarks are recorded in section 7; none requires an immediate fix for data safety or identity corruption (section 7.0). The dominant P1 themes are: (1) the unified `INTERFACES` schema of ADR-073 is not implemented, so the profile is being published with the historical three-column interface rows and the historical `llmlang-server-interface-v1` identity; (2) the ADR-075 membership rules (stamped-table equality, local membership, request texts, one version row) are not part of library graph admission — the server covers them by re-stamp reconstruction and at import, and the explicit closure gate at verify/commit is opt-in with no authoring surface; (3) the binding-scope rule U-BND-3 is dead code for unified rows and the `interface_call` node's references are silently dropped; (4) the primitive-call family admitted by the owner decision of 2026-12-15 and the static-variable publication path are unimplemented, so `builtin` cannot be re-published and the shipped system packages cannot enter the profile; (5) the amended "one active version per package" rule and the mandatory dependency-upgrade gate of ADR-073 are not implemented — the catalog retains every snapshot and a changed pin is a diagnostic.

## 1. Scope and evidence

| Item | Value |
| --- | --- |
| Normative inputs | [ADR-073](../draft/adr/073-unified-imports-and-foreign-calling-conventions.md), [ADR-074](../draft/adr/074-bodyhash-and-duplicate-discovery.md), [ADR-075](../draft/adr/075-content-addressed-binding-versions.md) (accepted); [ADR-076](../draft/adr/076-target-profile-capability-bitset.md), [ADR-079](../draft/adr/079-release-only-package-migration.md) (accepted, context) |
| Implementation specifications | [unified SPG profile](../draft/adr/implementation-073-075-unified-profile.md) (rule families I, C, T, U-IMP, U-FN, U-VER, U-BND, U-SB, U-EXP, U-SV, PC, V, W, A, R; boundaries O; gates AG) and [deterministic migration](../draft/adr/implementation-073-075-migration-algorithm.md) (rule families EV, SC, OR, PF, MF, IM, FG, BD, ID, TB, SB, MS, VF, RF, MG, DT, AT, MP, INV) |
| Plan | [plan-adr.md](../plan-adr.md), items 023–140 (status and evidence columns read; **not** relied on — every claim below was re-derived from code) |
| Code read | Library: `canonical_ast.rs` (targeted), `semantic_identity.rs`, `unified_imports.rs`, `selected_manifest.rs`, `record.rs`, `spg.rs`, `graph.rs`, `graph_membership.rs`, `language_version.rs`, `c_abi.rs`, `native_candidates.rs`, `abi_contract.rs`, `spg.proto`. Server: `lib.rs`, `changes.rs`, `publication.rs`, `graph_validation.rs`, `obligations.rs`, `unified_source.rs`, `unified_native.rs`, `bootstrap.rs`, `primitive_contracts.rs` (+ `primitive_contracts.json`), `builtin.rs` (module `errno`), `main.rs` (targeted), `migration.rs` and `migration/tests.rs`. Tests: inline `#[cfg(test)]` modules and `draft/build/library/tests/*.rs` |
| Normative statements mapped | 295: 280 numbered rules (112 profile rules, 168 migration rules) plus 15 requirements the specifications restate from the ADRs or add as revision blocks without a rule identifier; the 12 open boundaries and 9 acceptance gates are tracked separately (section 6.10, section 11) |
| Executed evidence | Library suite `cargo test --locked --manifest-path draft/build/library/Cargo.toml -- --include-ignored` at the pinned revision: 297 passed, 0 failed (226 unit, 22 graph, 11 persistence, 34 `unified_profile`, 4 `utf8_constants`). Independent Python recomputation of every vector of specification section 12 and of the four PrimitiveContractHash values of section 5.11 (section 3.3) |
| Not executed | Server suite (slow; the migration and server findings were established by reading and cross-checked against the named tests), Z3 channels, MCP end-to-end, cross-target builds |

This audit is an independent review artifact in the sense of the [architecture review](2026-12-14-architecture.md); it adopts no semantics and changes no decision.

## 2. Methodology

1. **Rule extraction.** Every numbered rule of both implementation specifications was listed with its normative text. Requirements that the specifications restate from the ADRs without an identifier (one active version per package, the dependency-upgrade gate, duplicate discovery, publication storage) were assigned audit identifiers `A073-*`, `A074-*`, `A075-*`.
2. **Code verification.** For each rule the implementation site was located and read; the verdict records what the code does, not what the plan's evidence column says. Where a comment and the code disagreed, the code was followed (the three contradictory placement comments are one finding, P2-3).
3. **Test verification.** Each mapped test name was confirmed to exist at the cited line; the library tests were executed (section 1). A rule with no test that exercises the rule's negative case is marked `P2` even when the implementation is correct.
4. **Independent recomputation.** Every hash vector the specifications print was recomputed with a standalone Python SHA-256/canonical-JSON script written for this audit (not committed; the recipes are the `canonical` and `identity` helpers printed in specification section 2.3) from the inputs the code reads (`primitive_contracts.json`, the registry component list).
5. **Fail-closed analysis.** Each layer of the read and write paths (record codec, local-row check, graph admission, server import, verify, commit) was enumerated against the rule families to find rules that no layer enforces on some path ("quiet paths", section 5).
6. **Classification.** P1: a normative rule is violated, dead or unreachable on a production path, so a package can be admitted or published that the specification rejects, or a specified identity/schema does not exist. P2: the rule holds but a test, a diagnostic or the specification text is inaccurate or incomplete. Remark: an observation with no rule violation.
7. **Delegation and verification.** Four focused read-only passes (canonical AST and the primitive family; library graph admission and membership; server publication and resolution; migration) produced file:line maps that were then spot-checked by the auditor; every P1 in section 7 was re-read in the source by the auditor before being recorded.

## 3. Identity semantics — formulas and domains against the specification

### 3.1 Formulas

| Identity | Specification | Implementation | Verdict |
| --- | --- | --- | --- |
| BodyHash | `SHA-256("llmlang-semantic-ast/v1" ‖ 0x00 ‖ encode_body(ast))` — spec §3 table, U-FN-2 | `semantic_identity.rs:25-28` `body_hash` → `identity_bytes("llmlang-semantic-ast/v1", encode_body(ast))`; `encode_body` `canonical_ast.rs:21-36` emits canonical JSON of the strictly validated envelope and rejects any non-canonical input | Correct. Vector `2c0a7ef6…` reproduced (section 3.3) |
| ImplHash | `SHA-256("llmlang-implementation/v2" ‖ 0x00 ‖ CanonicalJSON({function_signature_hash, body_hash, provided_contract_hash[, arch, os]}))`; restricted form adds both scope fields together; neither enters BodyHash — U-FN-3, ADR-050 | `semantic_identity.rs:30-47`: the three hashes are checked as digests, `valid_binding_target(arch, os)` is enforced (U-FN-4), `arch`/`os` members are added only when either is nonempty | Correct. Vectors `c1565afc…` (portable) and `881cd6a4…` (x86_64/linux) reproduced; the four scope vectors of `canonical_scalar_and_target_scope_vectors` (`semantic_identity.rs:595-627`) cover arch-only and os-only scopes |
| Storage Content Hash | `SHA-256("llmlang-spg-content/v1" ‖ 0x00 ‖ CanonicalJSON({"key", "content"}))` — T-5 | `record.rs:951-955` `digest`; recomputed on every frame read (`spg.rs:840`, `:847`) and on the cache path (`spg.rs:765`) | Correct. Vector `b5660813…` reproduced |
| VersionHash | `SHA-256("llmlang-selected-publication/v1" ‖ 0x00 ‖ canonical SelectedManifest v1 projection)` — U-VER-2 | `selected_manifest.rs:18-25`, `:230-232`; the wire carries the exact preimage bytes (`record.rs:220-223`) and every reader re-hashes them (`record.rs:237-239`, `spg.rs:623-627`) | Correct. Vector `ed246d94…` reproduced (1486-byte projection) |
| `static_variable_hash` | `SHA-256("llmlang-static-variable-v1" ‖ 0x00 ‖ CanonicalJSON({name, struct_impl_hash, canonical_initializer, package, language_version, language_component_registry_digest}))` — U-SV-2 | `semantic_identity.rs:57-80`: the exact six members; package, name and initializer required; bound at admission with the explicit package name (`graph.rs:1153-1179`) | Correct framing. **Not reachable from the production stamp** (finding P1-6) |
| Snapshot ID | `SHA-256("llmlang-spg-snapshot/v1" ‖ 0x00 ‖ CanonicalJSON({package, profile, language_version, language_component_registry_digest, tables}))` over the closed 17-table set in storage-key order — §3.1 (proposed framing, gate AG-1) | `record.rs:985-1010` `unified_snapshot_id`: iterates `WireProfile::Unified.tables()` (17 tables, `record.rs:1323-1330`), `profile` and `language_version` both take the manifest's `language_version`, records as `{key, content_hash}` | Correct against the proposed framing. Pinned vector `6e149f11…` (`unified_profile.rs:2179`) |
| PrimitiveContractHash | `SHA-256("llmlang-primitive-contract/v1" ‖ 0x00 ‖ CanonicalJSON({schema, primitive, entry}))` — §5.11 (proposed) | **Not computed anywhere in Rust** (searched `draft/src` for `llmlang-primitive-contract/`: only the registry schema tag `llmlang-primitive-contracts/v1` at `primitive_contracts.rs:115`) | **Gap** — finding P1-5 |
| `pinned_selection_hash` | `llmlang-pinned-selection/v1`, a projection identity that is not a Snapshot ID — §3 table | `selected_manifest.rs:236-242`; `unified_snapshot_id` is a separate function | Correct |
| Interface identity (unified) | `llmlang-server-interface-v2` over `{name, public_contract_hash, function_signature_hash}` — ADR-073, spec §4.7, V-12 | `changes.rs:570-575` `interface_identity` uses `llmlang-server-interface-v1` over `{name, public_contract_hash}` for every profile; the only other recomputation is the catalog helper `canonical_ast.rs:7161` (also v1) | **Divergence** — finding P1-1 |
| Historical identities | "stay in force for historical profiles and are not used by the unified profile" — §3 | `llmlang-server-implementation-v1` (`changes.rs:553`), `-version-v1` (`:578`), `-bindings-v3..v6` (`:594-602`), `-interface-v1` (`:572`) are selected by profile branches; the unified FUNCTIONS/VERSIONS rows never reach them (`record.rs:1346-1352`, `:1447-1453`) | Correct for implementation and version; the interface identity is the exception above |

### 3.2 Identity flow as implemented

```mermaid
flowchart TD
    SRC["Braced source<br/>changes.rs put_unified_function"] --> AST["Canonical AST envelope v1<br/>canonical_ast.rs encode_body"]
    AST --> BH["BodyHash<br/>llmlang-semantic-ast/v1<br/>semantic_identity.rs:25"]
    BH --> IMPL["ImplHash<br/>llmlang-implementation/v2<br/>semantic_identity.rs:30"]
    SIG["FunctionSignatureHash<br/>historical formula"] --> IMPL
    PC["ProvidedContractHash<br/>historical formula"] --> IMPL
    SCOPE["arch, os"] --> IMPL
    IMPL --> SEL["SelectedManifest v1<br/>graph_membership.rs selected_manifest_from_graph"]
    IF["InterfaceHash<br/>llmlang-server-interface-v1<br/>changes.rs:570 — SPEC SAYS v2"] --> SEL
    SEL --> VH["VersionHash<br/>llmlang-selected-publication/v1"]
    VH --> STAMP["VERSIONS row + stamp<br/>changes.rs stamp_unified_selection"]
    STAMP --> SID["Snapshot ID<br/>llmlang-spg-snapshot/v1<br/>record.rs:985"]
    RUNS["verification runs"] --> SID
    IMPL -. "unreachable: primitive family" .-> PCX["primitive_call<br/>no PrimitiveContractHash<br/>graph.rs:1581 fails closed"]
    SV["static_variable_hash<br/>llmlang-static-variable-v1"] -. "unreachable from stamp<br/>changes.rs:1055 from_package" .-> SEL
```

*Figure 1. Identity flow at the pinned revision. Solid arrows are implemented paths verified by reading and by the vectors of section 3.3; dashed arrows are specified paths that no production route reaches at this revision (findings P1-5 and P1-6). The interface node is drawn with the domain the code computes, which differs from the specification.*

### 3.3 Independent recomputation of the specification vectors

All values were recomputed with a standalone Python script using the specification's own `canonical`/`identity` recipes; the inputs are the specification text and `draft/src/server/primitive_contracts.json`.

| Vector (specification section) | Specification value | Recomputed | Code site agreeing |
| --- | --- | --- | --- |
| body_hash of the portable function (§12) | `2c0a7ef6763beb63dfe827c99f26b2b257e5f45a54622321ffd69cca890b1acb` | equal | `record.rs:396` wire bytes |
| impl_hash portable (§12) | `c1565afcaadf2bb3c353cc500849fea78855a68496ae5952b463ab77f68c0bf1` | equal | `record.rs:382-384` |
| impl_hash x86_64/linux (§12) | `881cd6a48fe4cf73f7943d0f1880803bf3b8c1c962413dd84cf6a1bbef701459` | equal | `semantic_identity.rs:619-626` (same recipe, different body) |
| storage Content Hash of the portable row (§12) | `b56608139dea01be156500b98ceb1bfd11a8b1fee6127d038d6c3c0d7970a5a7` | equal | `record.rs:951` |
| body_hash of the foreign declaration (§12) | `d66a25a3d30b7567c4eb5b31b1d5766da2eefa4aa2105406d2720c280f38b0ae` | equal | `record.rs:437-438` |
| storage Content Hash of the import row (§12) | `a4a5faea1b3254df10de946d1a23cd4f470ae4ffc599a52d59ee39a8ae4a4aca` | equal | `record.rs:951` |
| version_hash of the worked selection (§12; the specification notes it was "not re-verified against the Rust primitive") | `ed246d94dbad89d3ad8a6fcb99de4d9082ed37a425865598225770aeb3446030`, 1486 bytes | equal, 1486 bytes | `selected_manifest.rs:230` |
| registry digest (§2.3) | `455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6` | equal | `language_version.rs:115-123`, asserted at `semantic_identity.rs:325-327` |
| PrimitiveContractHash `builtin__syscall` (§12) | `sha256:40df6df1…b3f2` | equal (entry keyed `19658493…`) | no code site — P1-5 |
| PrimitiveContractHash `builtin__trap` (§12) | `sha256:aa2fc70f…c3d4` | equal (entry keyed `39c2bac3…`) | no code site — P1-5 |

Observation on the primitive vectors: the registry file holds **three** registrations of `builtin__syscall` and **three** of `builtin__trap`, keyed by the historical wrapper identities of successive `builtin` publications and differing in `provided_contract_hash`. The specification prints one value per primitive and names the wrapper it read; the recomputation shows the other registrations hash to different references (`441875a2…`, `053b5bd1…`; `d75fc783…`, `47766f4d…`). PC-5 disambiguates them through the row's `provided_contract_hash`, so the design holds, but the specification should say that a primitive has one PrimitiveContractHash **per registration**, not per primitive (remark R-1; the other recomputed values are listed in this paragraph).

## 4. Profile identification, container and record rules

| Rule | Implementation | Tests | Verdict |
| --- | --- | --- | --- |
| I-1 | `WireProfile::identify` `record.rs:1281-1299`; the unified profile has no name string (`record.rs:1341`) | `unified_profile.rs:54` `manifest_members_identify_the_registered_profiles` | Correct |
| I-2 | `UnifiedPackageManifest` `spg.rs:300-306` (exactly three required members); writer sets `profile = language_version` `spg.rs:385-392` | `unified_profile.rs:167`, `:1732` | Correct. Member **order** is not checked on read (remark R-3) |
| I-3 | `read_manifest` `spg.rs:308-328`: `identify` runs on the manifest members before any table is read; `package_profile`'s presence-based inference (`spg.rs:330-342`) is never reached for a unified manifest | `unified_profile.rs:54`, `:239` | Correct |
| I-4 | `check_semantic_record` "versions" arm `spg.rs:628-632` rejects `selected.profile ≠ manifest.language_version`; the stamp sets it from the graph manifest `graph_membership.rs:406` | `unified_profile.rs:1180` (substitution matrix); `graph_membership.rs:1417` | Correct |
| I-5 | `check_manifest` `language_version.rs:125-148`: registry digest equality, edition in `SUPPORTED_LANGUAGE_VERSIONS` and in the caller's list | `unified_profile.rs:54` (unsupported editions), `:239` | Correct |
| I-6 | No code (a governance rule) | — | Untestable by code; the finding of section 7 shows its relevance: the unified `interfaces` shape will need the I-6 route (P1-1) |
| C-1, C-2 | Edition-keyed helpers unchanged (`language_version.rs:30-91`); `check_semantic_record` keeps `resolve_function_signature` and `constant::supports` for unified packages (`spg.rs:651-664`) | historical suites | Correct |
| C-3 | Not enforceable from the edition string (O-2); no edition gating of AST families exists | — | Open boundary, documented (section 6.10) |
| C-4 | Resolver edition/registry recheck after selection — section 6.8 (A-7) | `lib.rs:5385` | Correct (strict equality; the label-keyed system-package exception has no content-addressed form, O-10) |
| C-5 | `resolve_unified_scope` never takes a historical snapshot as a candidate (`lib.rs:885`) — section 6.8 (A-7) | `lib.rs:5385` | Correct |
| C-6 | "Initially enabled edition `2.5.8.1.1`": the **library** admits a unified manifest on every supported edition (`language_version.rs:139-146`, tested on both editions at `unified_profile.rs:54`); the **server** rejects unified import authoring on the exact-layout edition through the operation whitelist `changes.rs:2160-2166` | — | Enablement is not a single enforced rule (P2-20) |
| R-1 | `read_manifest` `spg.rs:317-325` (strict three-member parse after dispatch); `save` `spg.rs:348-353`; `as_unified_profile` `spg.rs:210-214` | `unified_profile.rs:394` (empty `dependencies` rejected), `:117` | Correct |
| R-2 | Historical readers have no arm for `static_variables`/unified messages (`record.rs:1528` profile-qualified arm) | `record.rs:821-825` | Correct |
| R-3 | `read_frame` `spg.rs:835-843` decodes the bridge tables with the unified codecs only; `validate_function_storage` `record.rs:1346-1352` and `:1447-1453` refuse unified rows under historical profiles | `record.rs:598-611`, `:736-760` | Correct |
| R-4 | `Package.unified_profile` is a private flag set only by `load` and `as_unified_profile` (`spg.rs:184-227`); `record_proto_json` keeps the presence inference for historical packages (`spg.rs:137-144`) | `unified_profile.rs:131` | Correct |
| R-5 | V17 `imports` arm `"imports" / V17` `record.rs:1591-1594` versus `UnifiedImportRecord` `record.rs:53-75`; no conversion | `record.rs:533-611` (pinned historical bytes) | Correct |
| T-1 | `load` directory scan `spg.rs:450-469`; `save` `spg.rs:358-366`; `unified_table_layout` `spg.rs:901-906` | `unified_profile.rs:145`, `:1788` | Correct for `save`/`load`; `load_graph` ignores extra table files (P2-6) |
| T-2 | `TableRecord::key` `record.rs:1379-1412`; `scan` ordering `spg.rs:874-877`; graph key check `graph.rs:675-679` | `unified_profile.rs:1898` | Correct |
| T-3 | `deny_unknown_fields` on every unified row struct (`semantic_identity.rs:86`, `unified_imports.rs:18`, `record.rs:186`, `:277`, `graph.rs:25`); unknown-column check `record.rs:1430-1434` | `unified_profile.rs:524`, `:1180`, `:1258` | Correct |
| T-4 | `record.rs:1438-1443` on the disk paths; the in-memory graph path checks spelling only through re-derivation of the bridge tables | — | Correct on disk; in-memory gap (P2-7) |
| T-5 | `digest` `record.rs:951-955`; header and index comparison `spg.rs:840`, `:847`, `:765` | `unified_profile.rs:1898`, `:1946` | Correct |
| T-6 | Re-encode equality: `record.rs:71-73`, `:150-152`, `:243-245`, `:1489-1491` | `record.rs:333-338`, `:473-479`, `:678-685`, `:838-845` | Correct |
| T-7 | `spg.proto:173-206`: the four unified messages carry singular `optional` fields only | `record.rs:333-335` | Correct |
| T-8 | `check_encoding_version` `canonical_ast.rs:13-18`; envelope version checked by `encode_body` on every path | `semantic_identity.rs:531-534`, `:589-591` | Correct |
| V-1 … V-11 | As above (R-1, T-1…T-8) plus `read_frame` `spg.rs:806-859` (V-3 lengths, V-9 digest) and `scan` `spg.rs:861-883` (V-10) | `unified_profile.rs:2059` `rebuild_index_reproduces_the_index`, `:1946` `cache_hit_path_validates_profile_membership` | Correct |
| V-12 | Record-level rules in `check_semantic_record` `spg.rs:568-648`; graph-level rules — section 5 and section 6 | — | **Partial** — findings P1-1, P1-2, P1-3, P1-5 |
| V-13 | Graph admission `graph.rs:660-701`, `:792-1093` | `tests/graph.rs:1151`, `:1264`, `:1302` | **Partial** — findings P1-2, P1-3, P1-4 |

## 5. Fail-closed completeness — where each rule family is enforced

```mermaid
flowchart LR
    subgraph L["Library: record layer (every path)"]
        R1["identify + check_manifest<br/>I-2, I-3, I-5, R-1"]
        R2["frame, codec, Content Hash<br/>T-1…T-8, V-3…V-11"]
        R3["check_semantic_record<br/>U-IMP-1…5, U-FN-1…4, 6, 10<br/>U-VER-1…4, U-SV-1"]
    end
    subgraph G["Library: graph admission"]
        G1["pins resolve, PK conflicts, U-SV-2/5<br/>U-BND-1/2/4, U-SB, U-EXP-1/2/3"]
        G2["NOT enforced:<br/>U-VER-5, U-VER-6, U-VER-7, U-VER-10<br/>U-BND-3 (dead for unified)<br/>interface_call refs (dropped)"]
    end
    subgraph S["Server"]
        S1["apply: stamp + check_identities<br/>U-VER-5 by reconstruction"]
        S2["verify / commit: check_revision<br/>closure ONLY if publication_projection opt-in"]
        S3["import: check_import<br/>closure unconditional for unified"]
    end
    D["Package directory"] --> R1 --> R2 --> R3 --> G1 --> S3
    W["Workspace apply"] --> S1 --> S2 --> C["commit + publish"]
    G2 -. "quiet on library-only reads" .-> Q["library load / load_graph<br/>admit what the spec rejects"]
    S2 -. "skipped unless flagged" .-> Q2["unflagged unified candidate<br/>verify/commit without closure gate"]
```

*Figure 2. Enforcement layers at the pinned revision. The record layer is complete for the rules the specification assigns to it. Graph admission omits the ADR-075 membership rules and two A-6 obligations (dashed arrows). The server compensates on its own paths — by reconstruction at apply, unconditionally at import, and only on opt-in at verify/commit — so the quiet paths are library-only reads and unflagged candidates.*

Quiet paths found (each is a finding in section 7):

| Path | What is not checked | Finding |
| --- | --- | --- |
| `llmlang_spg::load` / `load_graph` / `Graph::from_named_package` of a unified package with a self-consistent VERSIONS row whose manifest claims stamped tuples or members that no row carries | U-VER-5, U-VER-6, U-VER-7, U-VER-10 | P1-3 |
| `verify_workspace` / `commit_workspace` of a unified candidate without `selection.publication_projection` | closure validation (`publication.rs:623-625` returns early) | P1-3 |
| Graph admission of a unified BINDINGS row whose scope contradicts its implementation | U-BND-3 (`graph.rs:867` matches the historical row variant only) | P1-4 |
| Graph admission of a body carrying `interface_call` | callee and required-contract references are neither pinned nor rejected (`graph.rs:1586`) | P1-2 |
| Graph admission of a body carrying `primitive_call` | fails closed (`graph.rs:1581-1585`) — correct direction, but the admitted family of specification section 5.11 is unreachable | P1-5 |
| Unified candidate with a STATIC_VARIABLES row | stamp fails closed at `Graph::from_package` (`changes.rs:1055` → `graph.rs:604-606` → `:1158-1163`) — fail-closed, but the table is unpublishable and unauthorable | P1-6 |

Rules whose rejection is implemented and tested (verified): substituted hashes and tampered preimages for all four unified tables (`unified_profile.rs:524`, `:1180`; `record.rs:466`, `:673`, `:829`); unknown/duplicate Protobuf fields; noncanonical bytes; unknown or excluded columns; wrong keys; unknown manifest members; empty `dependencies`; extra or missing tables; noncanonical indexes; cache-hit revalidation; second payload under one `impl_hash` (`tests/graph.rs:1437`); foreign declaration referencing `native_package` or an undeclared slot (`unified_profile.rs:709`); unsupported or missing calling convention (`record.rs:447-462`); static variable without its package name (`tests/graph.rs:1154-1157`, `:1235-1237`).

## 6. Traceability — rule → implementation → test → verdict

Legend: **✓** implemented correctly; **D** divergence; **G** gap; **U** untestable by code. Test names are unique identifiers; their file is given once per table header. Library test files: `record.rs`, `semantic_identity.rs`, `selected_manifest.rs`, `unified_imports.rs` (inline modules), `draft/build/library/tests/unified_profile.rs` (**UP**), `draft/build/library/tests/graph.rs` (**TG**), `graph_membership.rs` (**GM**).

### 6.1 IMPORTS (specification §4.2, §5.4)

| Rule | Implementation | Test | Verdict |
| --- | --- | --- | --- |
| U-IMP-1 | One row per `(library, type)`: storage key `Import::key` `unified_imports.rs:82-85`, strictly ascending keys `spg.rs:874-877`; `validate_imports` `unified_imports.rs:107-125` rejects duplicates within a set; exact package name — nonempty and, on the authoring path, package-name shaped (section 6.8) | `unified_imports.rs:469-497` `canonical_table_round_trip`; `record.rs:321` | ✓ |
| U-IMP-2 | `ImportType::parse` `unified_imports.rs:45-54`; the Protobuf codec parses the string and re-encodes (`record.rs:62-75`) | `record.rs:344-347` (unknown kind) | ✓ |
| U-IMP-3 | `validate_imports` `unified_imports.rs:116-121`: `native_package` version must be a Hash; absent admitted only when `published = false`; the shared record check passes `published = true` on save, load and the cache path (`spg.rs:417`, `:839`, `:759`) and `false` for the in-memory workspace graph (`graph.rs:673`, `:698`) | `unified_imports.rs:657-669`; `UP:284`, `:1946`; `lib.rs:5585` `unified_unpinned_slot_pins_before_publication` | ✓ |
| U-IMP-4 | Native-library version optional; `Some("")` rejected `unified_imports.rs:110-112`; not interpreted | `unified_imports.rs:469-479` | ✓ |
| U-IMP-5 | `#[serde(deny_unknown_fields)] Import` `unified_imports.rs:17-25`; the message has three fields only (`spg.proto:173-178`); unknown fields break the re-encode equality | `unified_imports.rs:667` (no `importHash`); `record.rs:333-335` | ✓ |
| U-IMP-6 | Version stripped from the projection `selected_manifest.rs:218-220`; import pins excluded from VersionHash; Snapshot ID covers the stored rows `record.rs:993-999` | `selected_manifest.rs:273-279`; `UP:2653` `unified_import_pin_matrix`; `UP:2179`; `GM:2154` | ✓ |
| U-IMP-7 | No Snapshot ID member (deny_unknown_fields) | `record.rs:333-338` | ✓ |
| U-IMP-8 | No version stamp (deny_unknown_fields); `graph.rs:1247-1250` declares the row reference-free | `record.rs:333-338` | ✓ |

### 6.2 FUNCTIONS (specification §4.3, §5.5)

| Rule | Implementation | Test | Verdict |
| --- | --- | --- | --- |
| U-FN-1 | `encode_body` `canonical_ast.rs:21-36`: local `AstEnvelope` or foreign envelope, strict, canonical-JSON equality | `semantic_identity.rs:525-534`, `:552-592`; `record.rs:371`, `:412` | ✓ |
| U-FN-2 | `body_hash` `semantic_identity.rs:25-28`; recomputed on decode `record.rs:136-148` and at every shared check | `record.rs:399-404`, `:499-521`; `UP:524` | ✓ |
| U-FN-3 | `implementation_hash` `semantic_identity.rs:30-47` | `semantic_identity.rs:595-627`; `record.rs:371` | ✓ |
| U-FN-4 | `valid_binding_target` `spg.rs:104-109` over `BUILD_TARGETS` `spg.rs:86-101` (the fourteen ADR-076 native pairs); both columns required on the wire `record.rs:145-146` | `record.rs:482-497`; `UP:524` | ✓ |
| U-FN-5 | Content-addressed row; conflicting payload under one key fails graph insertion `graph.rs:756-759`; `FunctionIndex::insert` `semantic_identity.rs:217-228` | `TG:1437` `a_second_payload_under_one_impl_hash_fails_admission`; `semantic_identity.rs:386-416` | ✓ |
| U-FN-6 | `#[serde(deny_unknown_fields)] SemanticFunction` `semantic_identity.rs:85-95`; unified row codec refuses `c_import`/source rows `record.rs:111-115`; the compiler reads only the envelope `unified_source.rs:65-73` | `record.rs:598-610`; `UP:559-567` | ✓ |
| U-FN-7 | `BodyIndex`/`FunctionIndex` `semantic_identity.rs:199-306`: derived, never stored, not part of any identity | `semantic_identity.rs:386-416` | ✓ |
| U-FN-8 | Pins `graph.rs:1280-1281` resolve over own plus merged dependency rows (`GraphLoadOptions.dependencies` `graph.rs:356-364`, `:517-521`) | `TG:1151`, `:1302` | ✓ (cross-package direct pins are unpublishable — P2-17) |
| U-FN-9 | Typed validation in `encode_body`/`AstEnvelope::validate`; references resolve at graph admission | `UP:524`; `TG:1302` | ✓ for the admitted families; the family of §5.11 is rejected instead (P1-5) |
| U-FN-10 | `ForeignDeclaration::validate` `unified_imports.rs:213-228`; envelope rejects `native_package`, unsupported or missing convention `unified_imports.rs:230-235`; exact `(library, type)` resolution `graph.rs:1271-1279` | `record.rs:447-462`; `unified_imports.rs:534-563`; `UP:646`, `:709` | ✓ |
| U-FN-11 | Not implemented — `primitive_call` fails graph admission `graph.rs:1581-1585`; no registration re-derivation exists | `TG:1362` (sibling `callback_call` only) | **G** — P1-5 |

### 6.3 Primitive-call family (specification §5.11)

| Rule | Implementation | Test | Verdict |
| --- | --- | --- | --- |
| PC-1 | `PrimitiveCall { reference, operand, result }` `canonical_ast.rs:1588-1594` — **no `arguments` field**; operand/result shapes unchanged from before the amendment | `canonical_ast.rs:10533` (single-operand and parameterless shapes) | **G** — only the pre-amendment shapes exist |
| PC-2 | No operand-parameter derivation from registration facts exists in the library | — | **G** |
| PC-3 | Argument order identity — no `arguments` | — | **G** |
| PC-4 | `check_primitive_reference` `canonical_ast.rs:7042-7047` checks only `sha256:` + 64 hex; no reader registration is consulted; graph admission rejects the node | — | **G** |
| PC-5 | No registration match (primitive, provided contract) | — | **G** |
| PC-6 | No `builtin` owner rule at admission | — | **G** |
| PC-7 | Nothing stores a verification-context digest as `reference`; the ADR-040 `primitive_contract_hash` is computed only in `primitive_contracts.rs` and never written to a body. The explicit PC-7 rejection is unreachable because PC-4 is absent | — | ✓ by construction (no path), **G** as a check |
| PC-8 | Result restricted to `Float(_)`, `Bool`, `Unit` `canonical_ast.rs:4171-4173`; `AbiResult`, `Never`, `CMutPtr<I32>` do not occur in `canonical_ast.rs` | `canonical_ast.rs` float fixtures | **G** — the typed outcomes are absent (the pre-amendment restriction the specification's "Problem" section describes) |
| PC-9, PC-10 | Wrapper shape and exit semantics — not representable | — | **G** |
| PC-11 | Family not admitted for any edition | — | **G** |
| PC-12 | Registration target check at build/verification — no primitive reaches build under the unified profile (`unified_source.rs:219` rejects the node) | — | **G** (unreachable) |
| PrimitiveContractHash | Not computed in Rust; the four section-12 values recompute from the registry (section 3.3) | — | **G** — P1-5 |
| Verification model (Figure 3 of the specification) | `primitive_conformance` boundary exists for the **historical** `builtin` only; no unified wrapper can exist | historical suites | **G** |

### 6.4 VERSIONS (specification §4.4, §5.6)

| Rule | Implementation | Test | Verdict |
| --- | --- | --- | --- |
| U-VER-1 | `SelectedVersionRow` `record.rs:185-190` (two columns, deny_unknown_fields); historical columns have no unified spelling `record.rs:736-745` | `record.rs:673` | ✓ |
| U-VER-2 | Recomputed from the stored bytes on encode `record.rs:216-219` and decode `record.rs:237-239` and at the shared check `spg.rs:623-627` | `record.rs:698-706`; `UP:1180` | ✓ |
| U-VER-3 | `parse_unified_selected_manifest` `record.rs:196-208`: strict typed schema, document equals its own projection, bytes canonical | `record.rs:708-734`; `selected_manifest.rs:420`, `:486` | ✓ |
| U-VER-4 | `spg.rs:628-632` | `UP:1180` | ✓ |
| U-VER-5 | `check_version_stamped_tuples` `graph_membership.rs:515-600` (both directions) plus re-projection equality `:684-690`; **not** in graph admission (`graph.rs:1252-1259` extracts no pins from the version row); server: reconstruction at apply (`changes.rs:2779-2803`), closure validation at import (`publication.rs:646-664`), opt-in at verify/commit (`publication.rs:622-625`) | `GM:1755`, `:2028`, `:2356`; `changes.rs:3360` | **D** — P1-3 |
| U-VER-6 | `check_claimed_member_resolvability` `graph_membership.rs:610-638` + root resolution; same conditional enforcement point | `GM:1811`, `:1551` | **D** — P1-3 |
| U-VER-7 | Contract row texts feed the re-projection `graph_membership.rs:292-295`; conflicting text sets rejected `selected_manifest.rs:128-148`; only inside the closure validation | `GM:1941` | **D** — P1-3 |
| U-VER-8 | No version label, snapshot, import version, review record, obligation or run enters the projection `selected_manifest.rs:212-227` | `selected_manifest.rs:273-279`; `UP:2777` `unified_verification_history_vector`; `UP:2873` `unified_superfluous_rows_vector` | ✓ |
| U-VER-9 | The selection is the caller-supplied union across targets `graph_membership.rs:194-244`; the reverse tuple match forbids narrowing `:564-598` | `GM:1117`, `:2028` | ✓ |
| U-VER-10 | Not enforced in the library: two VERSIONS rows parse and load; `Server::unified_version_hash` `lib.rs:1182-1190` refuses a second row on server paths only | `changes.rs:3514-3518` (writer produces one row) | **G** — P2-1 |

### 6.5 Stamped tables (specification §4.5, §5.7) and static variables (§4.6, §5.8)

| Rule | Implementation | Test | Verdict |
| --- | --- | --- | --- |
| U-BND-1 | `graph.rs:1316-1320` | `TG:1151` | ✓ |
| U-BND-2 | `graph.rs:862-865`; `record.rs:1435-1437` | `UP:1788` (`os: made-up` rejected) | ✓ |
| U-BND-3 | `graph.rs:866-878` — the check is written against `Row::Function`, the **historical** variant; unified rows are `Row::UnifiedFunction` (`graph.rs:38`, `:72`) and skip it; `Operation::Bind` `changes.rs:2521-2533` performs no scope check | historical MCP e2e only | **D** — P1-4 |
| U-BND-4 | `Row::Binding` `graph.rs:107` (five fields, deny_unknown_fields) | `UP:1732` | ✓ |
| U-SB-1 | `TargetAbiProfile::binding_key`; `record.rs:1391-1403`; `graph.rs:1221-1224` | `UP:1703-1716`; `TG:50`, `:81` | ✓ |
| U-SB-2 | `TargetAbiProfile::validate`; `selected_manifest.rs:178-184` | `selected_manifest.rs:366-387` | ✓ |
| U-SB-3 | `graph.rs:1351-1354` → `admit_exact_structure_rows` | `TG:80-96`; `GM:2187` | ✓ |
| U-EXP-1 | `graph.rs:1242-1245` | `GM:1309` | ✓ |
| U-EXP-2 | `CExport::from_value` `c_abi.rs:543-553` → `validate_declaration` `:555-578` (ABI `linux-x86_64-sysv`, `llmlang_c_` prefix) | `selected_manifest.rs:301-302` | ✓ |
| U-EXP-3 | Both-direction tuple match `graph_membership.rs:543-598`; projection `selected_manifest.rs:185-189` | `GM:1775`; `selected_manifest.rs:283-300` | ✓ |
| U-SV-1 | `validate_unified_static_variable` `record.rs:290-313`; name uniqueness only in `check_local_rows` `spg.rs:695-704` | `record.rs:777`, `:829`; `UP:1258` | ✓ (uniqueness scope — P2-5) |
| U-SV-2 | `static_variable_hash` `semantic_identity.rs:57-80`; bound at `graph.rs:1153-1179` | `semantic_identity.rs:319-383`; `TG:1250` | ✓ framing |
| U-SV-3 | No version stamp on the row; the manifest list is the selection `graph_membership.rs:236-241`, `:429`; **the production stamp never seeds the list** (`changes.rs:1019-1046`) and fails closed when a row exists (`:1055`) | `UP:2507` (library vector only) | **D** — P1-6 |
| U-SV-4 | Initializer change moves the hash and VersionHash in the library projection | `UP:2507`; `semantic_identity.rs:345` | ✓ in the library; unreachable in production (P1-6) |
| U-SV-5 | `Graph::from_named_package` `graph.rs:613`; `None` fails closed `graph.rs:1158-1163`; no directory-derived name in any caller | `TG:1154-1157`, `:1235-1237` | ✓ |
| U-SV-6 | Storage key = semantic hash `record.rs:293-297`; Content Hash separate `record.rs:951`; recompute at admission | `UP:1307-1317` | ✓ |

### 6.6 Relationships and cross-table invariants (specification §4.8)

| Source → target | Implementation | Verdict |
| --- | --- | --- |
| FUNCTIONS → FUNCTION_SIGNATURES, CONTRACTS | `graph.rs:1280-1281`; kind check `:1026-1037` | ✓ |
| Foreign body → IMPORTS native-library row | `graph.rs:1271-1279`; `native_package` rejected at encode | ✓ |
| Direct call → FUNCTIONS + CONTRACTS | `graph.rs:1528-1538` for `direct_call`, `method_call`, `float_direct_call` | **D** — `interface_call` dropped (P1-2) |
| Package call → IMPORTS `native_package` + INTERFACES + CONTRACTS + FUNCTION_SIGNATURES | `graph.rs:1539-1570` (four pins and the declared-slot check); the §4.7 prototype comparison cannot exist | **D** — prototype match absent (P1-1) |
| `primitive_call` reference → reader registration | `graph.rs:1581-1585` fails closed | **D** — admitted family rejected (P1-5) |
| Record types, literals, field access, receiver calls, layout queries, constants | `graph.rs:1571-1580`, `:1589-1594`, `:1617-1633` | ✓ for the admitted node shapes |
| BINDINGS, STRUCTURE_BINDINGS, EXPORTS, STATIC_VARIABLES foreign keys | `graph.rs:1316-1320`, `:1351-1354`, `:1242-1245`, `:1260-1265` | ✓ |
| VERSIONS → every selected hash and key | no pins from the version row `graph.rs:1252-1259`; closure validation only | **D** (P1-3) |
| INTERFACES → CONTRACTS + FUNCTION_SIGNATURES | `graph.rs:1241` (public contract only) | **D** — no signature column (P1-1) |
| Native artifact candidates, linkage matrix, deterministic choice | `unified_imports.rs:58-67` `select_linkage`; `native_candidates.rs:167-223` eligibility, `:298-319` slot resolution, `:367-381` `select_artifact`, `:395-404` `resolve_artifact` (no fallback after selection); `abi_contract.rs:262-315` Function ABI Contract as a pure function of the target | ✓ — `native_candidates.rs:487-831`; `UP:776`, `:865`, `:986`; `abi_contract.rs:1128-1756` |

### 6.7 Migration algorithm (specification: `implementation-073-075-migration-algorithm.md`)

Code: `draft/src/server/migration.rs` (**M**), tests: `draft/src/server/migration/tests.rs` (**T**). Every rule is listed; the compact refusal table follows.

| Rule | Implementation | Test | Verdict |
| --- | --- | --- | --- |
| INV-1 | `build_staging` **M:1848-1851** copies through `upgrade::copy_package_entry` (symlinks preserved); digests compared **M:1927-2032**; historical state rows byte-compared **M:1986-2003** | **T:258**, **T:582**, **T:2696** | ✓ |
| INV-2 | Closed transformation set **M:717-1160**; witnesses only from the evidence document (**M:63-74**) | refusal tests | ✓ |
| INV-3 | Refusal aborts before staging exists **M:534-546**; staging removed on later errors **M:588-602** | `assert_nothing_written` **T:203-209** | ✓ (test coverage — P2-18) |
| INV-4, DT-1, DT-4 | Deterministic pipeline | **T:582**, **T:1339** | ✓ |
| OR-1 | `scope_closure` **M:623-683** (RF-09 **M:673**, RF-10 **M:633**) | implicit | ✓ |
| OR-2, OR-4 | Ready set takes the smallest Snapshot ID **M:517-533**; providers finalize before importers **M:557-573** | **T:258**, **T:1610** | ✓ |
| OR-3 | `dependency_cycle_chain` **M:689-712** | **T:605** (exact chain) | ✓ |
| OR-5 | The fixed table sequence of the specification is not followed literally; outputs are order-independent | — | D (letter of the rule) — remark R-8 |
| OR-6, OR-8 | `BTreeMap` accumulators everywhere | **T:582** | ✓ |
| OR-7 | Ready-when-callees-converted **M:1229-1254**; `function_cycle_chain` **M:1797-1820** | **T:1663**, **T:1557** | ✓ |
| PF-1 … PF-6 | **M:732-782**; PF-3 against `UNIFIED_EDITIONS = ["2.5.8.1.1"]` (**M:54**); PF-5 `check_literal_registry` **M:363-405** | **T:2593** (PF-3) | ✓ (PF-5 registry narrower than D-5 — P2-16; no dedicated tests for PF-1, 2, 4, 5, 6) |
| MF-1 … MF-4 | Manifest copied, `dependencies` cleared, `as_unified_profile` **M:843-845**; writer emits `profile = language_version` (`spg.rs:385-392`) | **T:286-287** | ✓ |
| IM-1 … IM-10 | `migrate_v17_imports` `unified_imports.rs:141-190`; cross-edition refusal **M:819-835**; materialization `changes.rs:1589-1611` | `unified_imports.rs:500-531`; **T:795**, **T:848**, **T:867**, **T:915**, **T:939**, **T:966**, **T:1695**, **T:2217** | ✓ (IM-7/MG-4 collapse untested) |
| FG-1, FG-2, FG-3, FG-5, FG-6 | Classification **M:1199-1206**; `migrate_foreign_body` `unified_imports.rs:255-282`; envelope and identity **M:1717-1730** | `unified_imports.rs:534-563`; **T:1746**, **T:1875**, **T:2263** | ✓ |
| FG-4 | Proof `prove_foreign_abi_compatibility` `unified_imports.rs:302-325` called at **M:1705-1716** **before** the row is built; `abi_proofs` records validated but **not consumed** (**M:56-74**); a declaration converts with no evidence document (**T:1844-1870** passes `None`) | **T:1844**, **T:2031** | **D** — P2-13 |
| BD-1 | Stored identity re-derived **M:1419-1426** | **T:1392** | ✓ |
| BD-2, BD-3 | Shape-only classification **M:1195-1207**; production projection **M:1450-1577** | **T:1173**, **T:1339** | ✓ |
| BD-4 | Local pin rewrite **M:1438-1449**; cross-package pins mapped, then refused at the own-view gate **M:878-894** | **T:1557**, **T:1610**, **T:1365** | **D** — P2-17 |
| BD-5, BD-6, BD-7, BD-8 | Fail-closed constructs **M:1287-1352**; scope copied; signature/contract must resolve **M:1396-1418**; `SemanticFunction::new` **M:1586-1623** | **T:1091**, **T:1058**, **T:1423**, **T:1485** | ✓ |
| BD-9 | **Not implemented**: no primitive family in the admitted list **M:1320-1338**; shipped `builtin` refuses RF-32 | **T:2696** `the_shipped_builtin_refuses_at_its_primitive_surface` | **G** — P1-5 |
| ID-1 … ID-8 | `SemanticFunction::new` **M:1598-1606**; mapping **M:901-925**; RF-42 scan **M:983-993** with `retained_impl_reference` **M:1354-1365**; obligations cleared **M:976-978** and re-derived **M:1017** | **T:1204**, **T:1239**, **T:1258**, **T:1300**, **T:1518** | ✓ (ID-5 foreign-path diagnostic differs — P2-14) |
| TB-1 … TB-4 | Identity re-derivation via `check_identities` and graph admission; `ensure_exact_structure_family` **M:410-424** | **T:2321**, **T:1218-1237** | ✓ (coverage — P2-15) |
| SB-1 … SB-5 | Mapped bindings **M:906-925**; `stamp_unified_selection` **M:962**; label-less selection with `publication_projection: true` **M:951-955** | **T:2427**, **T:2448** | ✓ |
| MS-1, MS-2, MS-3, MS-5, MS-6, MS-7 | Roots = historical selection (`changes.rs:1019-1046`); own view via `Graph::from_named_package` **M:1006-1009**; `validate_membership_closure` **M:1001-1012**; `check_version_hash_integrity` **M:1060** | **T:2410**, **T:2514**, **T:1274-1299** | ✓ |
| MS-4 | **No production comparison**; the RF-44 diagnostic does not exist (searched `draft/src`); the comparison lives only in tests **T:2410-2505** | — | **G** — P2-11 |
| VF-1, VF-2, VF-3 | Clear **M:976-978**; derive **M:1017**; S₀ **M:1029** | **T:1300**, **T:348-351** | ✓ |
| VF-4 | No verifier runs; **every** derived obligation is refused with a hard-coded `UNVERIFIED` (**M:1018-1028**); the `ASSUMED` primitive boundary is not admitted | **T:1557** (refusal shape) | **D** — P1-7 |
| VF-5 | Same gate sequence as `import_snapshot` **M:1057-1062** | **T:258**, **T:1173** | ✓ |
| MG-1, MG-3 … MG-7 | Collapse with per-identity records **M:1608-1621**; distinct outputs of one package refuse **M:547-556**; identical outputs coalesce **M:1866-1877** | **T:1518**, **T:521**, **T:408** | ✓ (MG-5 body text superseded — P2-19) |
| MG-2 (RF-40) | Not implemented (no grouping-conflict check) | — | **G** — P2-12 |
| DT-2, DT-3, DT-5, DT-6 | S₀ anchor; RF-46 comparison **M:1035-1051** | **T:348-351**, **T:562** (agreement only) | ✓ |
| AT-1 … AT-11 | Staging **M:1822-1911**, `verify_staging` **M:1913-2010**, journal **M:2105-2112**, swap **M:2113-2152**, `replay_journal` **M:2160-2185**; replay runs before the directory lock (`lib.rs:418` vs `:457-464`) | **T:673**, **T:722** | ✓ (AT-11 letter — remark R-7) |
| MP-1 … MP-6 | Mapping record **M:1128-1150**; all specified members present, none extra; `StoredMapping::load` verifies against the catalog **M:338-347** | **T:1302**, **T:1763**, **T:809**, **T:562** | ✓ |
| EV-1 … EV-6 | `Evidence::validate` **M:80-168**, `check_scope` **M:176-219** | **T:867**, **T:1776** | ✓ (EV-1, 3, 4 untested; `abi_proofs` unconsumed) |
| SC-1 … SC-4 | Scope and closure **M:477-683** | **T:761** | ✓ (SC-4 untested by design) |
| Revision block (a): one unified output per package; replace previous unified publication | First half implemented **M:507-556**; **replacement and removal of a previous unified publication are not implemented** — the run is additive (`fs::remove*` in **M** touches only staging, `packages.previous` and the journal) | **T:521** | **D** — folded into P1-8 |
| Revision block (b): unify interface signatures, write `function_signature_hash`, recompute `InterfaceHash` | **Not implemented**: `interfaces` is carried as an unchanged table **M:1065-1077**; `check_identities` re-derives the v1 identity (`changes.rs:2753-2760`) | — | **G** — P1-1 |

Refusals RF-01 … RF-52 (code string versus the specification's diagnostic):

| Status | Codes |
| --- | --- |
| Implemented, exact diagnostic, dedicated test | RF-01, 02, 04, 06, 08, 13, 17, 18, 20, 21, 22, 24, 26, 32, 33, 34, 35, 36 (local path), 39 |
| Implemented, exact diagnostic, **no dedicated test** | RF-03 (lock variant), 05, 07, 09, 10, 11, 12, 14, 15, 16, 19, 23, 27, 28, 29, 31, 37, 41, 42 (refusal path), 43, 45, 46 (disagreement path), 47, 50, 51, 52 |
| Implemented with a different diagnostic shape | RF-25 (`invalid rule/contract/interface identity {key}`, `invalid identities in {table}` — `changes.rs:2731`, `:2750`, `:2758`, `:2800`), RF-30 (exact text plus a `({error})` suffix — **M:1714**), RF-36 and RF-38 on the foreign path (**M:1695**, **M:1745-1748**) |
| **Not implemented** | RF-40 (MG-2), RF-44 (MS-4), RF-49 (no verifier) |
| Implemented with different semantics | RF-48: refuses every obligation as `UNVERIFIED`, never records a run (**M:1026**) |

### 6.8 Server write path (specification §6 W-1…W-9) and read path (§7 A-1…A-8)

Code: `draft/src/server/changes.rs` (**CH**), `draft/src/server/publication.rs` (**PUB**), `draft/src/server/lib.rs` (**L**), `draft/src/server/graph_validation.rs` (**GV**). Server tests are inline in `lib.rs` (**L**, test names) unless noted.

| Rule | Implementation | Test | Verdict |
| --- | --- | --- | --- |
| W-1 | `put_unified_function` (authoring through the production projection, identity computed before insertion; idempotent on an exact `impl_hash`, conflicting payload refused) | **L** `body_index_reput_identical_function_is_idempotent` | ✓ |
| W-2 | Historical staging identities unchanged | historical suites | ✓ |
| W-3 | Membership closure `graph_membership.rs:203-433` over the candidate's own view; multi-target union **PUB:124-188** | **GM:933**, **:1117**, **:2356** | ✓ (static variables and contract requests are not seeded by the stamp — P1-6) |
| W-4 | `stamp_unified_selection` **CH:1010-1058**: unversioned tuples, imports as `(library, type)` (`selected_manifest.rs:218-220`), `profile = language_version` (`graph_membership.rs:406`) | **CH** `changes.rs:3395-3520` stamp tests; **L** `unified_publication_computes_identifiers_without_a_manual_binding_version` | ✓ |
| W-5 | `manifest.version_hash()` **CH:1057** computed before any row carries it | **CH:3395-3520** (idempotent re-stamp) | ✓ |
| W-6 | VERSIONS row **CH:1085-1090**, then stamped BINDINGS **CH:1091-1102**, EXPORTS **CH:1061-1069**, STRUCTURE_BINDINGS **CH:1070-1084** | **L** `unified_publish_retains_every_snapshot_of_one_package_version` | ✓ |
| W-7 | IMPORTS rows authored in place (`apply_unified_import` **CH:2187-2192**); no `manifest.dependencies` (`as_unified_profile` refuses it, `spg.rs:210-214`) | **L** `unified_import_slots_author_through_the_change_set` | ✓ |
| W-8 | Obligations derived at apply (`validate_edit` **L:721-732**); runs recorded by the verifier at verify/commit; the stamp is re-derived and compared byte for byte on every validation (`check_identities` **CH:2779-2803**) | **L** `unified_vertical_path_runs_a_minimal_package` (`#[ignore = "requires Z3"]`) | ✓ (closure gate at verify/commit is opt-in — P1-3) |
| W-9 | Snapshot ID over the final tables (`snapshot_id` **L:4101-4106** → `record.rs:985`); atomic install through the pending-package flow; registered under name, VersionHash and Snapshot ID | **L** `unified_snapshot_identity_keys_the_catalog`; `publication.rs:891` `gate_applies_only_to_flagged_candidates_and_rolls_back_atomically` | ✓ (destination is `packages/<name>/<Snapshot ID>` — P1-8) |
| A-1, A-2 | `read_manifest` `spg.rs:308-328` | **UP:54**, **:394** | ✓ |
| A-3, A-4 | `load` `spg.rs:448-521`; `read_frame` `spg.rs:806-859` | **UP:145**, **:2059** | ✓ |
| A-5 | `check_semantic_record` `spg.rs:568-648` (imports, functions, versions, static variables); stamped equality and local membership are **not** in this step | **UP:524**, **:1180**, **:1258** | **D** — P1-3 |
| A-6 | Graph admission `graph.rs:660-701`, `:792-1093`: primary keys, conflicting payloads, reference resolution, contract membership; binding scopes for unified rows, interface prototype and primitive re-derivation are missing | **TG:1151**, **:1264**, **:1302**, **:1437** | **D** — P1-1, P1-2, P1-4, P1-5 |
| A-7 | `resolve_unified_dependencies` / `resolve_unified_scope` **L:804-955**: exact pin equality **L:889**, zero candidates → `MissingDependency` **L:894-905**, edition and registry recheck after selection **L:920-931** (C-4), historical snapshots never candidates **L:885** (C-5), deterministic cycle diagnostic **L:933-938**, no substitution; `import_snapshot` → `check_import` **PUB:646-664** reconstructs and re-projects the claimed manifest unconditionally | **L** `unified_import_slot_resolves_the_published_provider`, `:5385`, `:5456`, `:7282`, `:7331`; **L:6749** replay leg | ✓ for exactness; **D** for "one active version" (P1-8) |
| A-8 | Publication gate lock **L:3375-3376**; `recover` **L:3713**; every refusal leaves the previous snapshot untouched | **L** `unified_publication_fails_closed_on_a_version_hash_collision`; `publication.rs:891` | ✓ |

### 6.9 ADR-level requirements restated by the specifications

| Id | Requirement | Implementation | Verdict |
| --- | --- | --- | --- |
| A073-RES-1 | One active version and one current snapshot per package name on each server (ADR-073, ADR-075; amendments of 2026-12-14) | The catalog keeps **every** snapshot keyed by Snapshot ID (`package_path` **L:3262-3265**, `check_binding_version` **L:3280-3288**); the resolver enumerates all snapshots of the name matching the pin and reports ambiguity for more than one (**L:883-916**); the destination is `packages/<name>/<Snapshot ID>`, not one live directory | **D** — P1-8 |
| A073-RES-2 | Mismatched or missing pin → `MissingDependency`; conflicting pins reported with both paths | **L:894-905** ✓; conflicting pins for one name across two importers are not reported as "both paths" — each importer resolves in its own scope, both snapshots of the package enter the closure (**L:939-944**), and the only later failure is the combined package's generic conflicting-row diagnostic | **D** — P1-8 |
| A073-RES-3 | Never search retained snapshots, implicit latest, or a second active version; receipts cannot restore a superseded snapshot | The receipt leg resolves the recorded Snapshot ID whenever it is still in the catalog (**L:966-1024**); since nothing is ever retired, a superseded snapshot replays | **D** — P1-8 |
| A073-RES-4 | Verify and commit perform the same dependency-upgrade compatibility validation; caller-contract refinement obligations | `changed_package_pins` (`unified_imports.rs:376-391`) is reported as a diagnostic (**L** `unified_verify_detects_added_removed_and_changed_package_pins`); no refinement obligation (RequiredPre ⇒ NewPublicPre, …) is derived anywhere (plan items 070–090 NOT VERIFIED, confirmed by reading `graph_validation.rs` and `obligations.rs`) | **G** — P1-9 |
| A073-RES-5 | Qualified paths preserved; exact package component; ambiguity rejected | `resolve_qualified_interface` `unified_imports.rs:713-741`; `package_call` reference validated at `graph.rs:1544-1553` | ✓ (`unified_imports.rs:751`, `:764`; **L** `unified_qualified_package_call_authors_through_the_change_set`) |
| A073-RES-6 | Linkage matrix, deterministic artifact choice, no fallback after post-selection validation, Function ABI Contract from the target profile | `unified_imports.rs:58-67`; `native_candidates.rs:167-223`, `:298-319`, `:367-404`; `abi_contract.rs:262-315`; production wiring `unified_native.rs:99-178` | ✓ (`native_candidates.rs:487-831`; **UP:776**, `:865`, `:986`; **L** `unified_foreign_declaration_links_a_static_archive_through_the_production_resolver`, `unified_build_receipt_records_the_resolved_native_artifact_reproducibly`) |
| A074-DUP-1 | Derived, rebuildable, transactional index over admitted unified rows | `Server.body_index` rebuilt on open in snapshot-ID order; clone-on-apply; insert on commit/import | **L** `body_index_rebuilds_identically_after_reopen`, `body_index_rebuild_is_independent_of_import_order`, `body_index_staged_change_set_duplicates` | ✓ |
| A074-DUP-2 | Non-blocking `DuplicateFunctionBody` warning with candidates, signatures, contracts, scopes, context; no substitution; exact insertion idempotent | `FunctionIndex::warning` `semantic_identity.rs:243-278`; `staged_duplicate_diagnostics` **L:3465**, `published_candidate_context` **L:3515**; MCP schema `main.rs` `apply_change_set` outputSchema | **L** `body_index_mcp_put_function_duplicate_is_non_blocking`, `body_index_diagnostics_disclose_no_function_bodies`, `body_index_diagnostics_carry_published_context`; `semantic_identity.rs:424`, `:489` | ✓ |
| A074-DUP-3 | Visibility and permission isolation | Single bearer-token view; only names and versions disclosed | **L** `body_index_diagnostics_disclose_no_function_bodies` | ✓ for the current authorization model |
| A075-PUB-1 | VersionHash collision → integrity error; identical reimport idempotent | `check_version_hash_integrity` **L:3317-3340**; identical destination reuse through the Snapshot ID | **L** `unified_publication_fails_closed_on_a_version_hash_collision` | ✓ |
| A075-PUB-2 | Another snapshot at unchanged VersionHash requires explicit replacement; failed attempt leaves the active state unchanged | Replacement is implicit: a changed pin publishes a second snapshot beside the first (**L** `unified_publish_retains_every_snapshot_of_one_package_version`); failures leave the state unchanged ✓ | | **D** — P1-8 |
| A075-PUB-3 | One current snapshot per package materialized in one live directory; superseded contents removed from catalog, caches, staging | Not implemented (retention by Snapshot ID) | plan 064/067/131 evidence says so | **D** — P1-8 |
| A075-PUB-4 | Each build admits at most one snapshot of each package name across its closure; conflicting transitive selections fail | Two snapshots of one package may coexist in one resolved closure (plan 041 evidence; `resolved` set keyed by Snapshot ID **L:939-944**) | | **D** — P1-8 |

### 6.10 Acceptance gates (specification §10) and open boundaries (§9)

| Gate | State at the pinned revision |
| --- | --- |
| AG-1 | Framings implemented as proposed (Snapshot ID, static-variable member names); the owner adoption is a plan record, not code |
| AG-2 | Not met — semantic equivalence is covered on fixtures only (plan 018) |
| AG-3 | **Not met** — the primitive-call family is unimplemented (P1-5); `interface_call` is not extracted (P1-2) |
| AG-4 | **Not met** — U-SV-3 unreachable in production (P1-6); closure validation is not on every publication path (P1-3) |
| AG-5 | Met on fixtures (historical packages resave byte-identically, **UP:1872**; unknown profiles rejected **UP:239**) |
| AG-6 | Partial — record and save/load integration complete; graph admission has the holes of section 5 |
| AG-7 | Function, version, import and Snapshot ID vectors exist and reproduce; no stamped-row vector cross-checked between toolchains; PrimitiveContractHash vectors have no code |
| AG-8 | Not met — O-1 (AST families), O-2 (edition matrix), O-12 (registration as resolver input) are open and now bind (P1-5) |
| AG-9 | Documentation describes the v2 interface schema that the code does not implement (P1-1) |

Open boundaries O-1 … O-12 are stated in the specification and were checked for honesty against the code: each is genuinely open; none is silently claimed as closed in code comments except the three contradictory comments on U-VER-5/U-VER-6 placement (P2-3).

## 7. Findings

### 7.0 Stop condition

The task's stop condition — a finding that requires an immediate fix for data safety or identity corruption — is **not met**. No finding lets a tampered, substituted or non-canonical record pass a read path; every identity recomputes from carried bytes; every hole below is either a rule that no layer checks on some path (a package the specification rejects can be admitted) or a specified capability that does not exist (fail-closed, nothing wrong is written). The findings are therefore recorded here and in plan item 141 for remediation through plan item 143.

### 7.1 P1 — semantic divergence or hole

**P1-1. The unified `INTERFACES` schema of ADR-073 is not implemented.**
*Where:* `record.rs:1534-1538` (the `interfaces` arm of `table_records!` has no `/ Unified` variant and matches any profile), `spg.proto:14-20` (historical three-field `InterfaceRecord`; no `UnifiedInterfaceRecord` anywhere in `draft/`), `graph.rs:84-86` and `:75` (`Row::parse_unified` falls back to the V16 shape), `changes.rs:570-575` (`interface_identity` = `llmlang-server-interface-v1` over `{name, public_contract_hash}` for every profile), `changes.rs:1861-1882` (`PutInterface` writes three columns), `changes.rs:2753-2760` (`check_identities` re-derives v1), `migration.rs:1065-1077` (migration carries the table unchanged).
*Rule:* ADR-073 "Package call references and resolution" (required `function_signature_hash`, domain `llmlang-server-interface-v2`, "every binding of the revision must have the declared prototype", "compare the selected interface's prototype with the exact signature pinned by the caller"); specification §4.1 (`interfaces` → `UnifiedInterfaceRecord`, "New"), §4.7, §4.8 row `INTERFACES → FUNCTION_SIGNATURES`, V-12 ("the interface identity re-derives from its declared prototype, name and public contract"); migration "Revision required" block (b). The RFC (`draft/RFC.md:2005-2015`) documents the v2 schema as if implemented.
*Effect:* A unified package published today stores interface rows that the specification's reader rejects (`function_signature_hash` is an unknown column at `record.rs:1430-1434`). The binding-prototype rule and the package-call prototype comparison cannot be performed: `ast_pins` resolves the caller's `required_interface_hash` to a three-column row (`graph.rs:1560`) and nothing compares it with the pinned `function_signature_hash` (`:1562`). Under I-6, adding the column later is not an additive AST extension and would require a new profile binding — so every unified interface row published before the schema lands becomes a migration obligation. A compensating admission check derives an interface's signature from its bound implementations (`declared_interface_signatures`, `graph_validation.rs:261-289`) and rejects a caller whose pinned signature differs or an interface whose bound implementations disagree; it is not a stored commitment, does not make the row self-verifying, and is exactly the "obtains the interface signature from implementation bindings" substitute that plan item 073 records as insufficient.
*Tests:* none can exist; every unified fixture builds three-column interface rows (`tests/graph.rs:1000-1004`, `graph_membership.rs:2238-2241`, `unified_profile.rs:1591-1599`).
*Proposal:* implement `UnifiedInterfaceRecord` (field 5), the v2 identity, the `/ Unified` codec arm, the binding-prototype check at admission, and the migration step (b) before any unified package is published outside fixtures; until then mark the profile's `interfaces` table as provisional in the RFC. Plan item 073 already records the gap as PARTIAL; this audit raises its priority because the wire shape is being fixed by the fixtures and the vertical tests.

**P1-2. `interface_call` references are silently dropped by reference extraction.**
*Where:* `graph.rs:1586` — `ast_pins` handles `"direct_call" | "method_call" | "float_direct_call"` (`:1528`), fails `"primitive_call" | "callback_call"` (`:1581-1585`) and sends every other `kind`, including `interface_call`, to `_ => {}`. The node is a first-class expression with `reference: DirectCall { impl_hash, required_contract_hash, … }` (`canonical_ast.rs:1672-1679`) and passes record validation (`:2128`, `:4285`).
*Rule:* specification §4.8 ("Direct call → FUNCTIONS by impl_hash, and CONTRACTS by the required contract"), A-6 ("reference resolution of section 4.8"), plan item 035 ("AST traversal omits no semantically significant relationship"), and the module's own fail-closed principle (`graph.rs:1513-1517`).
*Effect:* a unified body carrying `interface_call` is admitted with its callee and required contract neither resolved nor included in the membership closure (`call_references` never sees them), so a dangling callee passes admission and an otherwise-unreached callee is left out of `implementations`. The compile lowering rejects the node (`unified_source.rs:236`), so the effect is confined to admission and membership of imported packages; that is still the under-approximation the comment promises never happens.
*Tests:* none (`callback_references_fail_closed_until_ag3`, `tests/graph.rs:1362`, covers the sibling arm only).
*Proposal:* add `"interface_call"` to the call arm at `graph.rs:1528` (it has the same `reference` shape) and a regression test; or, if the node is not admitted for unified bodies, add it to the fail-closed arm.

**P1-3. The ADR-075 membership rules are not part of library graph admission; the server closure gate is opt-in at verify and commit.**
*Where:* `graph.rs:1252-1259` (the version row contributes no pins; the comment defers U-VER-5/U-VER-6 to "the publication projection"), `spg.rs:604-634` (the `versions` arm checks U-VER-1…4 only), `publication.rs:622-625` (`check_revision` returns `Ok(())` unless `selection.publication_projection` is set), `lib.rs:2946-2950` and `:3103` (the two call sites). The checks exist in `graph_membership.rs:515-692` and run unconditionally only at import (`publication.rs:646-664`).
*Rule:* U-VER-5 ("A reader reconstructs the unversioned projection and rejects any mismatch"), U-VER-6, U-VER-7, A-5, V-12, V-13.
*Effect:* `llmlang_spg::load` / `load_graph` / `Graph::from_named_package` admit a self-consistent VERSIONS row whose manifest claims stamped tuples or members that no row carries. On the server the hole is narrowed by two other mechanisms: `check_identities` re-stamps the candidate and compares the four stamped tables byte for byte on every validation (`changes.rs:2779-2803`, reached from `validate` at `lib.rs:1131`), and `check_import` validates the closure of every imported unified package (`publication.rs:646-664`). What the unflagged candidate skips is only `validate_membership_closure` (orphan detection and the bidirectional stamped-tuple match), which for a stamp-authored candidate is equivalent to the re-stamp comparison. The flag itself has no authoring surface: it is set to `true` only by the migration (`migration.rs:954`) and by tests through direct state mutation (`publication.rs:879-888`), so every authored unified candidate takes the ungated path. The exposed paths are therefore library-only readers; the specification nevertheless places the rules at admission (A-5, A-6, V-12, V-13), and the code's own comments disagree about where they live (`spg.rs:612-614` says graph admission, `graph.rs:1252-1259` says the publication projection, `graph_membership.rs:640-642` says import).
*Tests:* `publication.rs:891` `gate_applies_only_to_flagged_candidates_and_rolls_back_atomically` pins the opt-in as intended behaviour.
*Proposal:* run `validate_membership_closure` inside `Graph::from_unified_package`/`load_graph` (the graph has every input) so that the library reader matches A-5/A-6; make the server gate unconditional for unified candidates; reconcile the three comments.

**P1-4. U-BND-3 is dead code for unified rows.**
*Where:* `graph.rs:866-878` — the binding-versus-implementation scope check is written as `if let Row::Function(function) = &implementation.object().row`; unified FUNCTIONS rows are `Row::UnifiedFunction` (`graph.rs:38`, `:72`), so the arm never runs. `Operation::Bind` (`changes.rs:2521-2533`) performs no scope check either, and `stamp_unified_selection` copies the binding tuple verbatim (`changes.rs:1091-1102`).
*Rule:* U-BND-3 ("A binding preserves every nonempty target field of its implementation and may add a restriction where the implementation leaves a field empty"), A-6 ("binding scopes against implementation scopes"), ADR-074 "A binding may narrow but cannot widen an implementation's scope".
*Reproduction:* unified fixture as `unified_admission::fixture()` (`tests/graph.rs:975`), bound implementation declared `("aarch64", "macos")`, binding `("x86_64", "linux")` — `Graph::from_named_package` succeeds; the same rows under a historical profile fail with "binding scope … must preserve function … scope".
*Tests:* none for the unified profile (the only binding-scope test is the historical MCP end-to-end suite).
*Proposal:* match both row variants at `graph.rs:867` (read `arch`/`os` from `Row::UnifiedFunction` as well) and add the unified mismatch test.

**P1-5. The primitive-call family admitted by the owner decision of 2026-12-15 is unimplemented; `builtin` cannot be re-published.**
*Where:* `Expression::PrimitiveCall { reference, operand, result }` `canonical_ast.rs:1588-1594` — no `arguments`; typing restricts the operand to a float and the result to `Float(_) | Bool | Unit` `:4153-4173`; `AbiResult`, `Never` and `CMutPtr` occur nowhere in `canonical_ast.rs`; `check_primitive_reference` `:7042-7047` checks the `sha256:` spelling only; the domain `llmlang-primitive-contract/v1` occurs in no Rust file; `ast_pins` refuses every `primitive_call` `graph.rs:1581-1585`; the compile lowering refuses it `unified_source.rs:219`; the migration's admitted list has no primitive family `migration.rs:1320-1338` and the shipped `builtin` refuses RF-32 (`migration/tests.rs:2696-2740`).
*Rule:* specification §5.11 (PC-1, PC-2, PC-4, PC-5, PC-6, PC-8, PC-9, PC-10 first sentence, PC-11), U-FN-11, BD-9, the 4.8 primitive-reference row; gate AG-3.
*Effect:* the four `builtin` wrappers have no canonical form, so `builtin` cannot be converted or published under the unified profile; since every system package imports `builtin`, none of the shipped packages can enter the profile. PC-4/PC-6 cannot be evaluated because no node is admitted. The direction is fail-closed (nothing non-conforming is admitted), and the specification's own §13 and plan items 122/123 record the state — the finding is that the amended specification text and the RFC now describe an admitted family that the code rejects wholesale.
*Tests:* `canonical_ast.rs:10533` covers the pre-amendment shapes only.
*Proposal:* implement the family in the order the specification's "Inputs to plan items" paragraph gives (017 vectors → 026/030 validators → 035 extraction → 036 admission → 037/038 lowering → 122/123), and until then keep the specification's status line at "adopted, not implemented".

**P1-6. Static variables cannot be published under the unified profile.**
*Where:* no authoring operation exists for `STATIC_VARIABLES` (`changes.rs`, `main.rs`, `lib.rs` contain no static-variable operation); `stamp_unified_selection` never sets `selection.static_variables` (`changes.rs:1019-1046`) although the projection takes the list only from that field (`graph_membership.rs:236-241`, `:429`); the stamp builds its graph with `Graph::from_package(&view)` (`changes.rs:1055`), which passes no package name (`graph.rs:604-606`), so any `STATIC_VARIABLES` row fails the U-SV-2 binding (`graph.rs:1158-1163`); and the import and build paths admit through `check_graph` → `Graph::from_package(&combined)` without the name (`lib.rs:1169-1174`, called at `:1317`, `:1615`), before the name-bound admission of `publication_view` (`publication.rs:106`) can run.
*Rule:* U-SV-3 ("A static variable enters VersionHash through the static_variables list of the selected manifest"), U-SV-4, U-SV-5 (the explicit admission input must gate the import path), ADR-075 "Include STATIC_VARIABLES via staticVariableHash", W-3 (lifecycle edges).
*Effect:* the table has a codec, record validation, graph identity binding and a diagnostic projection (`publication.rs:1102`, `:1390`), but no production write or read path: a candidate that carries a row cannot be stamped or imported, and a candidate without one has an empty list. U-SV-4 ("a change of the initializer changes VersionHash") is therefore unreachable in production. Fail-closed; nothing wrong is written. Plan item 045 evidence describes the diagnostic path only.
*Proposal:* add the authoring operation, seed `selection.static_variables` from the candidate's rows in `stamp_unified_selection`, and build the stamp graph with `Graph::from_named_package(&view, Some(&program.name))`.

**P1-7. The migration's verification gate (VF-4) refuses every obligation and records no run.**
*Where:* `migration.rs:1018-1028` — after `validate_edit` derives the obligations, the first row of `verification_obligations` produces `mandatory obligation … is UNVERIFIED`; no verifier is invoked; `verification_runs` stays empty.
*Rule:* VF-4 ("Verification runs are recorded by the production recorder. A mandatory obligation that ends in any status other than VERIFIED refuses the package (RF-48); a verifier that cannot run refuses it as well (RF-49) … the `body_conformance` obligation of a converted primitive wrapper … is recorded with that status and publishes"), DT-2, RF-49.
*Effect:* every historical package whose converted bodies derive a `call_compatibility` obligation is unmigratable regardless of provability; the `ASSUMED` primitive boundary of the 2026-12-15 amendment cannot be admitted; RF-49 has no code path. Fail-closed. Plan item 118 is NOT VERIFIED and item 117 evidence acknowledges the gate is "defensive".
*Tests:* `migration/tests.rs:1557` (refusal shape).
*Proposal:* wire the production recorder (the `verify` backend) into S12 and admit `ASSUMED` for registered primitive boundaries; add RF-49.

**P1-8. "One active version per package" (ADR-073/075 amendments of 2026-12-14) is not implemented; the catalog retains every snapshot.**
*Where:* `package_path` `lib.rs:3262-3265` (destination `packages/<name>/<Snapshot ID>`, one directory per snapshot); the catalog is keyed by the Snapshot ID alone (`State.snapshots`, `lib.rs:270-273`), so the registration "under package name, VersionHash and Snapshot ID" of W-9 is a scan, not a key; `check_binding_version` `lib.rs:3280-3288` (several unified snapshots of one package allowed); the resolver enumerates every snapshot of the name whose VersionHash equals the pin and reports ambiguity for more than one (`lib.rs:883-916`); no per-package-name uniqueness across a resolved closure (`resolved` and `dependencies` keyed by Snapshot ID, `lib.rs:819`, `:939-944`; `combined_package` rejects only colliding rows, `lib.rs:1086-1112`); the receipt leg replays any recorded Snapshot ID still in the catalog (`lib.rs:966-1024`); the migration is additive and never removes a previous unified publication (`migration.rs:1848-1851`; `fs::remove*` touches only staging, `packages.previous` and the journal).
*Rule:* ADR-073 "A `native_package` import checks an exact version against the server's only active version of that LLMLang package … Never search retained snapshots … Reject conflicting required versions for one name and report both paths and pins"; ADR-075 "At any instant, an llmlang-server instance has at most one active version and one current immutable snapshot for each exact LLMLang package name … A receipt alone cannot restore a superseded snapshot … Each build admits at most one snapshot of each package name"; plan section 022; migration "Revision required" block (a).
*Effect:* a state that the ADRs define as impossible (two current snapshots of one name, differing only in an import pin) is representable and is produced by an ordinary re-pin (`unified_publish_retains_every_snapshot_of_one_package_version`); resolution then depends on a receipt or fails as "ambiguous", where the ADR requires a single active snapshot and `MissingDependency` on mismatch; a diamond whose two paths pin different versions of one package resolves both snapshots instead of reporting both paths. The 2026-12-14 architecture review (§3.1) records the owner's clarification that makes this normative.
*Tests:* `lib.rs:6277`, `:6654`, `:6749` pin the retention behaviour.
*Proposal:* implement the single-live-publication rule from plan items 064/065/067 (replace on commit/import, discard superseded contents, reject a receipt for a non-current Snapshot ID, report conflicting pins with both paths) and repeat the replacement controls; until then the RFC's "one live publication per package name" statement is not true of the server.

**P1-9. The mandatory dependency-upgrade gate of ADR-073 is a diagnostic.**
*Where:* `verify_revision` `lib.rs:2957-2965` — `changed_package_pins` is computed "diagnostic-only … Never on the wire, never a publication path"; `graph_validation.rs`, `obligations.rs` and `publication.rs` contain no refinement obligation (no occurrence of `RequiredPre`, refinement or upgrade gate); `obligations.rs:150` derives `call_compatibility` only.
*Rule:* ADR-073 "Mandatory verify and workspace.commit dependency-upgrade gate" (same compatibility validation in both operations; caller-contract refinement RequiredPre ⇒ NewPublicPre and RequiredPre ∧ NewPublicPost ⇒ RequiredPost; affected closure across all targets; rejection on missing interface, disproved compatibility or absent proof; structured diagnostics).
*Effect:* a changed `IMPORTS.version` is published with no compatibility validation beyond the ordinary obligations (which derive from direct pins only, `obligations.rs:115-162`; `obligations.rs:26-29` itself defers "ADR-073 provider compatibility" to a later step); a provider whose new public contract keeps the signature identity but weakens a caller's guarantee is not rejected. Verify and commit are symmetric — commit re-runs `verify_revision` in full (`lib.rs:3058-3060`) — and a provider that declares a different signature for a referenced interface is rejected with the caller's pin preserved (`graph_validation.rs:261-289`, test `:2031` on the historical label path); the missing part is the blocking gate and the refinement proofs. Plan items 070–090 are NOT VERIFIED; the audit confirms that none of the gate exists, and that no test exercises a unified-path upgrade with a changed requirement.
*Tests:* `lib.rs:6891` (detection only), `:7015` (fresh resolution); no rejection test on the unified path.
*Proposal:* implement plan items 070–090 as one shared gate called from both `verify_revision` and the commit stage; keep `changed_package_pins` as the trigger.

### 7.2 P2 — inaccuracy or missing test

| Id | What and where | Rule | Proposal |
| --- | --- | --- | --- |
| P2-1 | Two VERSIONS rows are admitted by `load`, `load_graph` and `from_named_package`; only `Server::unified_version_hash` (`lib.rs:1182-1190`) refuses them | U-VER-10 | Reject a second version row in graph admission; add a library test |
| P2-2 | Specification §5.6 lists three root kinds; `SemanticRoot` has five (`selected_manifest.rs:95-105`), matching plan section 020 | §5.6 ("restated for self-containment") | Amend §5.6 and the §12 example |
| P2-3 | Three comments place U-VER-5/U-VER-6 in three different layers (`spg.rs:612-614`, `graph.rs:1252-1259`, `graph_membership.rs:640-642`) | — | Reconcile with P1-3 |
| P2-4 | No test that a `primitive_call` body fails unified graph admission (`graph.rs:1581-1585` is covered through `callback_call` only) | U-FN-11 | Add the test |
| P2-5 | Static-variable name uniqueness runs only in `check_local_rows` (`spg.rs:695-704`), not in graph admission | U-SV-1 | Move the check into `from_unified_package`/`load_graph` |
| P2-6 | `load_graph` does not reject extra `<table>.dump`/`.index.json` files; only `load` scans the directory (`spg.rs:450-469`) | T-1, A-3 | Scan in `load_graph` too |
| P2-7 | Hash-spelling check (`record.rs:1438-1443`) does not run on the in-memory graph path for non-bridge tables (`graph.rs:666-690`) | T-4 | Validate spellings in `Row::parse` |
| P2-8 | No unified binding-scope mismatch test (consequence of P1-4) | U-BND-3 | Add with the P1-4 fix |
| P2-9 | The production Function ABI Contract call always passes an empty layout map (`unified_native.rs:150`); a foreign declaration with an aggregate parameter fails closed instead of being classified through the package's exact layouts | ADR-073 "Function ABI Contract … target-selected layouts" | Derive `SelectedLayout` from the candidate's `structure_layouts` |
| P2-10 | A staged shared-library artifact has no production linking and fails after selection (`unified_native.rs:117-129`), so `shared_library_*` policies are buildable only through system SDK providers | ADR-073 linkage matrix (documented limitation) | Implement staged shared linking or document the restriction in the RFC |
| P2-11 | Migration MS-4/RF-44 has no production comparison; the diagnostic `selected manifest differs` exists nowhere; the guard lives only in `migration/tests.rs:2410-2505` | MS-4, RF-44 | Add the comparison |
| P2-12 | Migration MG-2/RF-40 (two bindings with one key mapping to different implementations) is not implemented | MG-2, RF-40 | Add the grouping check |
| P2-13 | Migration FG-4 gates on a proof computed from the recorded signature (`unified_imports.rs:302-325`, `migration.rs:1705-1716`); `abi_proofs` records are validated but never consumed (`migration.rs:56-74`); a declaration converts with no evidence document (`migration/tests.rs:1844-1870`) while FG-4/D-4 say it must refuse | FG-4, D-4 | Either record the owner decision adopting the computed proof and revise FG-4/D-4, or consume the records |
| P2-14 | Migration diagnostics differ from the specification: RF-25 (`changes.rs:2731`, `:2750`, `:2758`, `:2800`), RF-30 suffix (`migration.rs:1714`), RF-36/RF-38 on the foreign path (`migration.rs:1695`, `:1745-1748`) | MA §6.2 | Align or amend the table |
| P2-15 | Migration TB-1 re-derives signature identities only for signatures referenced by converted rows; structure tables are vacuous at this baseline | TB-1 | Re-derive every row of every unchanged table |
| P2-16 | Migration PF-5 literal registry (`migration.rs:363-405`) omits the D-5 literals of `syscall_contracts.rs` (`TRUSTED_CATALOGS`, `legacy_builtin_implementations`) and `upgrade.rs` (`restore_archived_syscall_copy`) | PF-5, D-5 | Extend the registry |
| P2-17 | A direct-call pin to a provider implementation is unpublishable under the unified profile: the migration refuses it (`migration.rs:878-894`) and the stamp builds the graph over the candidate alone (`changes.rs:1047-1056`), so the pin cannot resolve; the boundary is documented in code but absent from the specification | ADR-020/073 "Direct ImplHash pins remain exact"; U-FN-8; MS-2 | State the boundary in the specification or admit cross-package pins through the merged dependency graph |
| P2-18 | Twenty-eight migration refusals have no dedicated test: RF-03 (lock variant), 05, 07, 09, 10, 11, 12, 14, 15, 16, 19, 23, 25, 28, 29, 31, 37, 41, 42 (refusal path), 43, 45, 46 (disagreement path), 47, 50, 51, 52; plus SC-4, EV-1/3/4, IM-7/MG-4 | INV-3 "Checked by", §12 Increment 1 readiness | Add the tests (plan item 119's negative suite) |
| P2-19 | Migration MG-5 body text ("both remain in the catalog") is superseded by the revision block and by the implemented refusal (`migration.rs:547-556`) | MG-5 | Amend MA §6.3 |
| P2-20 | The library admits a unified manifest on every supported edition (`language_version.rs:139-146`; tested on both editions, `unified_profile.rs:54`) while the server rejects unified import authoring on the exact-layout edition through the operation whitelist (`changes.rs:2160-2166`); enablement (C-6) is not one enforceable rule | C-6 | Define enablement as an explicit edition set shared by library and server |
| P2-21 | Latent PC-7 violation: the only projection that mints `primitive_call` references today copies the ADR-040 verification-context digest (runtime digest, language version and registry digest embedded) into `reference` (`canonical_ast.rs:8718-8757` from `primitive_contracts.rs:254-263`, `:300-318`); today every such node is refused at admission, but admitting the family without changing this projection would store verification-context digests in bodies by construction | PC-7 | Switch the projection to the PrimitiveContractHash when item 122 lands; add a negative PC-7 test |
| P2-22 | `ForeignDeclaration::validate` branches `library.is_empty()` and the invalid symbol (`unified_imports.rs:214`, `:217-222`) have no test | U-FN-10 | Add tests |
| P2-23 | No codec-level test that `AbiResult`, `Never` and `CMutPtr<I32>` fail the body surface in every position (`canonical_ast.rs:439`, `:502-508`); only the migration refusal covers them | PC-9 | Add tests with the family |
| P2-24 | Plan evidence inaccuracies at the pinned revision: item 103 says the MCP schemas "still declare the commit `version` as a string and do not document `version_hash`" — `main.rs:1123-1126` now documents both; specification §12 says the `version_hash` was "not re-verified against the Rust primitive" — this audit reproduced it (section 3.3); specification §13 "Not performed" list predates the implementation it describes | — | Refresh the rows |

### 7.3 Remarks

- R-1. The registry holds three registrations of `builtin__syscall` and three of `builtin__trap`, differing in `provided_contract_hash`; the PrimitiveContractHash is therefore per registration, not per primitive. Specification §12 prints the values bound to the shipped wrapper's registration; the others recompute to `441875a2…`, `053b5bd1…` and `d75fc783…`, `47766f4d…`. PC-5 makes this well-defined; the text should say so.
- R-2. `llmlang_spg::load` runs no graph admission for unified packages (`spg.rs:510-516` runs `Graph::from_package` only for V16); admission is a separate `load_graph` step. Consistent with the layering, but a consumer that stops at `load` skips A-6 entirely.
- R-3. The manifest's member order (`profile`, `language_version`, `language_component_registry_digest`) is written but not checked on read; V-1 constrains the member set, not the order.
- R-4. `check_version_stamped_tuples` matches the claim against the union of all stamped tuples of the package, not of one `version_hash`; equivalent to U-VER-5 only while U-VER-10 holds.
- R-5. The scalar catalog helpers (`canonical_ast.rs:7135-7177`) reconcile interfaces and prototypes more strictly than graph admission, but under the v1 interface domain; reconcile them when P1-1 is addressed.
- R-6. The mapping's `historical_profile` is derived from table presence and edition (`migration.rs:1078-1084`) rather than read from the historical manifest; equivalent for every profile at this baseline.
- R-7. The migration journal is replayed before the exclusive directory lock is taken (`lib.rs:418` versus `:457-464`); AT-11's lock coverage starts at `open_state`.
- R-8. The migration does not follow the fixed table order of OR-5 literally; all outputs are order-independent (OR-8), so behaviour is unaffected.
- R-9. Unified target scopes are enforced through the identity re-derivation (`semantic_identity.rs:34-36`) rather than the graph's scope arm (`graph.rs:857-861`, historical rows only); outcome-equivalent, but a reader of `graph.rs` will not find the unified check there.
- R-10. The historical signature layer parses `CMutPtr<I32>`, `Never` and `AbiResult` (`packages/builtin/function_signatures.json`; `builtin.rs:1823`) while the unified body surface admits none of them; admitting PC-8/PC-9 will need position-sensitive admission, not only new `BodyType` variants.
- R-11. Plan rows 064, 065, 067, 073, 131 (and 122/123 for the primitive family) already record P1-1, P1-5 and P1-8 as PARTIAL with "earlier audit finding"; this audit confirms them against code and adds P1-2, P1-3, P1-4, P1-6, P1-7 and P1-9.
- R-12. Every vector the specifications print reproduces from the inputs the code reads (section 3.3); the vector discipline of item 017 holds for the identities that exist.
- R-13. The verification identities keep two pre-existing framings: the obligation row's `verification_context_hash` is hashed under `llmlang-verification-context/v1` (`obligations.rs:148`) and the run context under `llmlang-verification-context/v2` (`verification_runs.rs:97`); specification §3 names only v2 and O-11 leaves the preimage unaudited. No rule is violated; the table should name both.

## 8. Specification ↔ code discrepancies — both sides

Specification abbreviations: **UP** = `draft/adr/implementation-073-075-unified-profile.md`, **MA** = `draft/adr/implementation-073-075-migration-algorithm.md`, **A073/A075** = the ADR files. Every row was read on both sides at the pinned revision.

| # | Specification side | Code side | Finding |
| --- | --- | --- | --- |
| 1 | UP:257 (`interfaces` → `UnifiedInterfaceRecord`, "New"), UP:423-439 (§4.7), UP:520, UP:547, UP:914 (V-12); A073:83-92; RFC:2005-2015 | `spg.proto:14-20` (no message); `record.rs:1534-1538`; `graph.rs:84-86`, `:75`; `changes.rs:570-575`, `:1861-1882`, `:2753-2760`; `migration.rs:1065-1077` | P1-1 |
| 2 | UP:436-438, UP:539 (package call matched against the interface's prototype) | `graph.rs:1554-1569` (four pins, no prototype comparison — impossible without #1) | P1-1 |
| 3 | UP:682 (§5.6: three root kinds) | `selected_manifest.rs:95-105` (five kinds); `plan-adr.md` section 020 (five) | P2-2 |
| 4 | UP:354-356 (U-VER-5/6/7), UP:993 (A-5), UP:914-915 (V-12/V-13): enforced by the reader at admission | `graph.rs:1252-1259`, `spg.rs:604-634` (absent); `publication.rs:622-625` (opt-in) | P1-3 |
| 5 | UP:359 (U-VER-10) | absent in `draft/src/library`; `lib.rs:1182-1190` | P2-1 |
| 6 | UP:377 (U-BND-3), UP:994 (A-6) | `graph.rs:866-878` (historical row variant only); `changes.rs:2521-2533` | P1-4 |
| 7 | UP:538, UP:549 (every direct-call reference extracted) | `graph.rs:1528` (three call kinds), `:1586` (`interface_call` skipped) | P1-2 |
| 8 | UP:333 (U-FN-11), UP:540, UP:738-896 (§5.11), UP:885 | `canonical_ast.rs:1588-1594`, `:4153-4173`, `:7042-7047`; `graph.rs:1581-1585`; `unified_source.rs:219`; `migration.rs:1320-1338` | P1-5 |
| 9 | UP:414-415 (U-SV-3, U-SV-4), UP:948 (W-3) | `changes.rs:1019-1046` (not seeded), `:1055` (`from_package`); `graph.rs:604-606`, `:1158-1163`; `graph_membership.rs:429` | P1-6 |
| 10 | UP:130 (C-6: enabled edition `2.5.8.1.1`) | `language_version.rs:139-146` (all supported editions); `changes.rs:2160-2166` (server rejects on the exact-layout edition) | P2-20 |
| 11 | UP:1105, UP:1169 (§12 `version_hash` "not re-verified against the Rust primitive") | reproduced by this audit (section 3.3) | P2-24 |
| 12 | UP:1178-1180 (§13 "Not performed": no Rust code for the three messages, the validators, the graph integration) | implemented at the pinned revision (`record.rs:111-154`, `:210-247`, `graph.rs:660-701`) | P2-24 |
| 13 | MA:19-28 (revision block (b): interface signature unification) | `migration.rs:1065-1077` (unchanged table) | P1-1 |
| 14 | MA:14-16 (revision block (a): replace the previous unified publication, remove its record and copies) | `migration.rs:1848-1851` (additive copy; no removal path) | P1-8 |
| 15 | MA:233 (FG-4: gate on an evidence-document ABI proof), MA:657 (D-4: "without an evidence record every foreign function refuses") | `migration.rs:56-74` (`abi_proofs` "not consumed"), `:1705-1716`; `unified_imports.rs:302-325`; `migration/tests.rs:1844-1870` (`evidence: None`) | P2-13 |
| 16 | MA:328 (MS-4), MA:398 (RF-44) | no production code; `migration/tests.rs:2410-2505` only | P2-11 |
| 17 | MA:340 (VF-4), MA:402-403 (RF-48, RF-49) | `migration.rs:1018-1028` | P1-7 |
| 18 | MA:251 (BD-9), MA:386 (RF-32 amendment) | `migration.rs:1320-1338`; `migration/tests.rs:2696-2740` | P1-5 |
| 19 | MA:417 (MG-2), MA:394 (RF-40) | no code | P2-12 |
| 20 | MA:420 (MG-5: two snapshots of one VersionHash "both remain in the catalog") | `migration.rs:547-556` (distinct outputs refuse) | P2-19 |
| 21 | MA:159 (OR-5 fixed table order) | `migration.rs:717-1160` (effective order differs; outputs order-independent) | R-8 |
| 22 | MA:379 (RF-25 diagnostic), MA:390 (RF-36), MA:392 (RF-38) | `changes.rs:2731`, `:2750`, `:2758`, `:2800`; `migration.rs:1695`, `:1745-1748` | P2-14 |
| 23 | MA:246 (BD-4: a pin to "a function of a provider converted earlier in this run" is admitted) | `migration.rs:878-894` (refused at the own-view gate) | P2-17 |
| 24 | A073:60-72 (one active version; never search retained snapshots; report both paths) | `lib.rs:883-916` (enumeration and ambiguity), `:966-1024` (receipt replay), `:3262-3265` | P1-8 |
| 25 | A073:94-118 (mandatory dependency-upgrade gate) | `lib.rs:2957-2965` (diagnostic only); no refinement obligation | P1-9 |
| 26 | A075:87-100 (one current snapshot, one live directory, superseded contents discarded, receipts cannot restore) | `lib.rs:3262-3265`, `:3280-3288`, `:966-1024`; `migration.rs:1848-1851` | P1-8 |
| 27 | UP:1105 (one PrimitiveContractHash per primitive) | `primitive_contracts.json` (three registrations each for `builtin__syscall` and `builtin__trap`) | R-1 |

## 9. Normative statements without implementation or without a test

**Without any implementation (gap):** U-FN-11; PC-1 (`arguments`), PC-2, PC-4, PC-5 (node path), PC-6, PC-8 (typed outcomes), PC-9, PC-10 (first sentence), PC-11; BD-9; MS-4 and RF-44; MG-2 and RF-40; RF-49; migration revision block (b); the ADR-073 dependency-upgrade gate (A073-RES-4).

**Implemented on no production path (unreachable):** U-SV-3 and U-SV-4 (static variables cannot be authored, stamped or imported); PC-7 and PC-12 (no primitive node is admitted); VF-4's `ASSUMED` admission.

**Implemented but enforced on fewer paths than specified (divergence):** U-VER-5, U-VER-6, U-VER-7, U-BND-3, U-SV-3, V-12, V-13, A-5, A-6; FG-4 (different gate); MG-5 (different rule); A073-RES-1…3; A075-PUB-2…4; migration revision block (a).

**Not testable by code:** I-6, C-3, AG-1 (governance rules and open boundaries).

**Implemented with no dedicated test for the rule's negative case:** U-IMP-1 (duplicate within a set is tested only through the storage key), U-FN-8 (missing contract for a unified row), U-FN-10 (`library.is_empty()`, invalid symbol), U-FN-11 (the `primitive_call` admission arm), U-VER-10, U-BND-3 (unified), U-SV-1 (name uniqueness on the graph path), A-3 (extra table file on the `load_graph` path), T-4 (in-memory path); migration PF-1, PF-2, PF-4, PF-5, PF-6; IM-7, MG-4; TB-1; MS-5, MS-7; AT-5 (RF-51), AT-11 (lock variant); DT-6 (disagreement path); EV-1, EV-3, EV-4, EV-6 (value); SC-4; RF-05, 07, 09, 10, 11, 12, 14, 15, 16, 19, 23, 25, 28, 29, 31, 37, 41, 42 (refusal), 43, 45, 46 (disagreement), 47, 50, 51, 52.

## 10. Validation performed and not performed

Performed:

- Both implementation specifications, ADR-073/074/075/076/079, the architecture review of 2026-12-14 and plan items 023–140 were read at `9e34bcd4`; every cited code line was read at that revision.
- Library suite executed at the pinned revision with `--include-ignored`: 297 passed, 0 failed.
- Independent Python recomputation of every vector of UP §12, the registry digest of UP §2.3 and the four PrimitiveContractHash values of UP §5.11/§12 — all equal (section 3.3). The recomputation also established that the registry holds three registrations per `builtin__syscall`/`builtin__trap` wrapper family (R-1).
- Four focused read-only passes (canonical AST and primitive family; graph admission and membership; server publication and resolution; migration) produced file:line maps; every P1 finding was re-read in the source by the auditor before being recorded (P1-1 to P1-9 each cite lines the auditor opened).
- One targeted test was executed by a pass to confirm the pre-amendment primitive shapes (`canonical_ast::float_call_primitive_word_tests::primitive_calls_carry_the_exact_registered_reference`: ok).

Not performed:

- The server suite was not executed (the server findings rest on reading and on the named inline tests; the plan's item 140 evidence reports the suite green at `e37f20d1`, an ancestor of the pinned revision, but that run is not this audit's evidence).
- No Z3 channel, MCP end-to-end run, cross-target build or migration replay was executed.
- The Mermaid diagrams were not rendered; the two figures use the same quoted-label syntax as the specification's diagrams and are illustrative models of the code, not measurements.
- The verification-context preimage (UP §3.3, O-11) and the native lowering internals of `native.rs` were not audited beyond the entry points cited.

## 11. Counters

| Family | Rules | ✓ | D | G | U |
| --- | ---: | ---: | ---: | ---: | ---: |
| Profile identification I, edition C, coexistence R | 17 | 14 | 1 | 0 | 2 |
| Container and record T, V | 21 | 19 | 2 | 0 | 0 |
| IMPORTS U-IMP | 8 | 8 | 0 | 0 | 0 |
| FUNCTIONS U-FN | 11 | 10 | 0 | 1 | 0 |
| Primitive-call family PC | 12 | 0 | 0 | 12 | 0 |
| VERSIONS U-VER | 10 | 6 | 3 | 1 | 0 |
| Stamped tables U-BND, U-SB, U-EXP | 10 | 9 | 1 | 0 | 0 |
| Static variables U-SV | 6 | 5 | 1 | 0 | 0 |
| Write path W, read path A | 17 | 15 | 2 | 0 | 0 |
| **Profile specification total** | **112** | **86** | **10** | **14** | **2** |
| Migration INV, OR, PF, MF, IM, FG, BD, ID, TB, SB, MS, VF, MG, DT, AT, MP, EV, SC | 116 | 109 | 4 | 3 | 0 |
| Migration refusals RF-01…RF-52 | 52 | 44 | 5 | 3 | 0 |
| **Migration specification total** | **168** | **153** | **9** | **6** | **0** |
| **Numbered rules** | **280** | **239** | **19** | **20** | **2** |
| ADR-level requirements and migration revision block (15) | 15 | 5 | 8 | 2 | 0 |
| **All mapped statements** | **295** | **244** | **27** | **22** | **2** |

Open boundaries O-1…O-12 and gates AG-1…AG-9 were tracked separately (section 6.10): three gates not met (AG-2, AG-3, AG-8), two partially met (AG-4, AG-6), one met on fixtures (AG-5), one documentation gate contradicted by the code (AG-9).

Findings: **9 P1**, **24 P2**, **13 remarks**. Plan-evidence claims that the audit found inaccurate at the pinned revision: 3 (P2-24).

## Sources

- [ADR-073 — Unified imports, target-reachable package dependencies and foreign calling conventions](../draft/adr/073-unified-imports-and-foreign-calling-conventions.md)
- [ADR-074 — Canonical AST body identity and advisory duplicate discovery](../draft/adr/074-bodyhash-and-duplicate-discovery.md)
- [ADR-075 — Content-addressed binding versions](../draft/adr/075-content-addressed-binding-versions.md)
- [ADR-076 — Textual target capabilities and feature-restricted contracts](../draft/adr/076-target-profile-capability-bitset.md)
- [ADR-079 — Support package migration only between releases](../draft/adr/079-release-only-package-migration.md)
- [ADR-073/074/075 implementation design — the unified SPG profile](../draft/adr/implementation-073-075-unified-profile.md)
- [ADR-073/074/075 implementation design — deterministic migration](../draft/adr/implementation-073-075-migration-algorithm.md)
- [Implementation plan](../plan-adr.md), item 141 and the evidence of items 023–140
- [Architecture review, 14 December 2026](2026-12-14-architecture.md) — §3.1 (one active version), §3.2 (what an interface identifies)
- Code at `9e34bcd4`: [record.rs](../draft/src/library/record.rs), [spg.rs](../draft/src/library/spg.rs), [graph.rs](../draft/src/library/graph.rs), [graph_membership.rs](../draft/src/library/graph_membership.rs), [semantic_identity.rs](../draft/src/library/semantic_identity.rs), [selected_manifest.rs](../draft/src/library/selected_manifest.rs), [unified_imports.rs](../draft/src/library/unified_imports.rs), [canonical_ast.rs](../draft/src/library/canonical_ast.rs), [language_version.rs](../draft/src/library/language_version.rs), [native_candidates.rs](../draft/src/library/native_candidates.rs), [abi_contract.rs](../draft/src/library/abi_contract.rs), [c_abi.rs](../draft/src/library/c_abi.rs), [spg.proto](../draft/build/library/proto/spg.proto), [server lib.rs](../draft/src/server/lib.rs), [changes.rs](../draft/src/server/changes.rs), [publication.rs](../draft/src/server/publication.rs), [unified_source.rs](../draft/src/server/unified_source.rs), [unified_native.rs](../draft/src/server/unified_native.rs), [migration.rs](../draft/src/server/migration.rs), [migration tests](../draft/src/server/migration/tests.rs), [primitive_contracts.rs](../draft/src/server/primitive_contracts.rs), [primitive_contracts.json](../draft/src/server/primitive_contracts.json), [library tests](../draft/build/library/tests)
