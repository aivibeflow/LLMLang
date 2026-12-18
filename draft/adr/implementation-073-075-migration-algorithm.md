# ADR-073/074/075 implementation design — deterministic migration of the historical profiles to the unified profile

Status: implementation specification candidate for item 108 of the [implementation plan](../../plan-adr.md), not a new accepted ADR. Baseline: 15f78aea (branch `implement/adr-073-075-migration-algo`). Normative decisions: [073](073-unified-imports-and-foreign-calling-conventions.md), [074](074-bodyhash-and-duplicate-discovery.md), [075](075-content-addressed-binding-versions.md), [061](061-exact-package-dependency-versions.md), [069](069-package-verification-run-history.md). Target profile: the [unified profile specification](implementation-073-075-unified-profile.md), cited below as "the profile specification". Precedent: the offline state conversion in [upgrade.rs](../src/server/upgrade.rs). Item 108 depends on the inventory of item 107; `draft/adr/implementation-073-075-migration-inventory.md` is not part of the baseline, so the entity list of section 5 was derived here from the historical readers, the server state layout and the profile specification, and it must be reconciled with that inventory when it lands. Nothing in this document changes code, a schema, a package, a snapshot or a tool. Every rule carries its basis in brackets: `A073`–`A075`, `A061` and `A069` for accepted decisions, `P109`–`P121` for plan items, `U-…`, `C-…`, `I-…`, `R-…`, `O-…` and `AG-…` for rules, open boundaries and gates of the profile specification, `baseline` for existing code reused unchanged, and `proposed` for a rule that is new here and needs adoption. The open owner decisions of section 11 are gates that decide which packages can migrate; none leaves the algorithm incomplete. By the owner decision of 2026-12-15 the profile admits the primitive-call family (profile specification 5.11); BD-9, RF-32, VF-4 and RF-48 carry the corresponding amendment, with the basis `Owner decision, 2026-12-15`.

**Algorithm v3.** The following amendments implement ADR-073 and ADR-075
for the offline conversion tool. The validation notes in section 14 retain
the earlier design baseline. ADR-079 limits migration support to released
endpoints, as detailed in section 1.4.

- Stage at most one unified output per package name across the migration
  dependency closure. Coalesce only outputs with the same canonical
  publication contents. Refuse distinct outputs for the same package and
  report the source selections that led to them. A successful migration
  replaces any previous unified publication in the package's live
  directory and removes its catalog record and any retained copies.
  Keep identity mappings as metadata. Reuse an existing output only when
  its canonical contents and verified inputs agree with the current
  publication. Keep historical IDs only as source provenance. Store
  converted packages, state, mapping and journal as Protobuf.
- Historical interfaces can have target bindings with different
  signatures. For each interface in a selected source publication,
  collect the canonical signature hashes of every bound implementation.
  Proceed only when the set contains exactly one hash. Otherwise report
  the source interface and its binding signatures and refuse conversion.
  Populate `INTERFACES.function_signature_hash`, recompute
  `InterfaceHash` with the unified codec, and rewrite interface
  references through the migration map before hashing dependent content.
  Preserve contract identities and validate contracts against their
  applicable prototypes.

## 1. Problem, objective and scope

### 1.1 Problem

Each historical input uses one of three profiles: `llmlang.spg.tables.v15`, `llmlang.spg.tables.v16` and `llmlang.spg.tables.v17`. The unified profile replaces their function identity, version identity and dependency selection (profile specification section 3): a function is identified by the `ImplHash` of a canonical AST under `llmlang-implementation/v2`, a version by the `VersionHash` of its selected content, and a package dependency by the `VersionHash` of the provider. A historical provider cannot be selected by a unified importer (C-5), and a historical `ImplHash` matches no unified function. Moving the catalog to the unified profile is therefore a re-publication of every package under new identities. Plan item 108 asks for the algorithm that performs it.

### 1.2 Objective

A complete, self-contained specification of a deterministic algorithm: which objects are visited in which order, how each reference is converted, how each identity is recomputed, how cycles are handled and where ambiguity is rejected. Plan items 109 to 121 implement it without design decisions other than those recorded in section 11.

### 1.3 Why it matters

A wrong `ImplHash` or `VersionHash` that reaches the catalog can affect
every importer that pins it. A `(package, VersionHash)` pair commits to
one canonical selection. Changes to excluded fields such as provider
pins or verification runs can preserve that selection. Recheck their
actual values separately and refuse any conversion whose required inputs
cannot be derived from recorded data.

### 1.4 Assumptions

**Support boundary.** Under [ADR-079](079-release-only-package-migration.md), a supported run converts packages
between two explicitly released versions. Identify the source, destination
and exact provider closure before choosing a scope. Restrict the input copy
or name a scope that contains only the intended release inputs. Neither a
successful conversion nor a historical label confers release status.
The command can also exercise fixtures. An earlier development snapshot
creates no obligation to retain a builder or migration path. For a small
development change, agents adapt the current package and revalidate it.

- The migration runs on a private offline copy of a state directory, as the precedent does (`Server::migrate`, [lib.rs](../src/server/lib.rs)).
- Historical snapshots stay in the catalog. Each name has one live unified publication. A successful migration replaces any earlier unified publication of the same name.
- The body projection, the identity primitives, the membership projection and the verification pipeline of the unified profile exist and are deterministic. The migration composes them and defines none of them.
- The formal verification toolchain is available whenever publication is requested.
- A stored mapping of an earlier run is trusted only after its entries have been re-derived and compared (AT-10, RF-46).

### 1.5 Inputs and outputs

| Input | Content | Used for |
|---|---|---|
| State directory | An offline file-store copy with `packages/`, `artifacts/` and either historical `state.json` or current `state.pb` | The catalog and package directories |
| Evidence document | Section 3.1 | `system_library` linkage and `callingConvention` of foreign declarations |
| Stored mapping | `migration-mapping.pb` of an earlier run, when present | Reuse of already migrated snapshots; version provenance |
| Scope | Historical inputs in the prepared copy, or named `(package, label)` pairs | The set of snapshots to convert under section 1.4 |
| Toolchain | The running server build with its verifier | Body projection, identity primitives, verification |

| Output | Content |
|---|---|
| Unified publications | One active catalog entry and one live package directory `packages/<name>/@unified` per converted package name |
| Historical snapshots | The same catalog entries and package directories as before, byte for byte |
| Mapping | `migration-mapping.pb`, section 9 |
| Report | On success: the converted and reused package names and `publications` keyed by the historical source ID. On refusal: the refusal code and diagnostic; nothing is written |

### 1.6 Terminology

- **Catalog** holds historical entries under their original IDs and one current unified publication per exact package name.
- **Snapshot**: one immutable catalog entry (a `Program`) together with its package directory.
- **Historical snapshot**: a snapshot of profile V15, V16 or V17; in code, a program whose `unified` flag is false.
- **Label**: the historical binding version string (`selection.binding_version`). It is also the directory name `packages/<name>/<label>`.
- **Provider, importer**: for one dependency edge, the snapshot that is depended on and the snapshot that depends on it.
- **Migration run**: one execution of the algorithm over one state directory.
- **Verification run**: one recorded verification outcome, a row of `verification_runs`.
- **Evidence document, witness**: section 3. A witness is the external source that vouches for one fact the catalog does not record.
- **Staging**: the scratch tree that becomes the state directory at the swap, section 8.

### 1.7 Out of scope

Regenerating the shipped packages and fixtures (P122); MCP authoring (P101–P106); the exact package resolution policy (P022, P064); the internals of the verification pipeline; the body projection itself (P005–P018); retiring or removing historical snapshots; converting workspaces.

## 2. Invariants

| Rule | Statement | Enforced by | Checked by |
|---|---|---|---|
| INV-1 | Historical snapshots, their package directories and their catalog entries are never written. Every byte the migration produces is written under the staging directory. | S14 writes only to staging; historical package directories are copied, never re-saved (AT-3) | S15 compares the digest of every copied file with its source and re-derives every historical Snapshot ID of the staged state; replay regression (P121) |
| INV-2 | No semantics is guessed. Every transformation is a function of recorded data or of an external witness that is recorded with its provenance. | The closed set of transformations of section 5; the evidence document (3.1); anything that cannot be derived is a refusal of section 6 | Every rule of section 5 names its data source; a missing witness is a refusal (RF-20, RF-30) |
| INV-3 | The algorithm fails closed on ambiguity. A refusal never yields a partially converted package, and one refusal aborts the whole run. | Section 6.1 | Every refusal in section 6.2 has a test that asserts that nothing was written |
| INV-4 | Determinism: equal inputs produce byte-identical outputs, with the single boundary of the verification-run table. | Section 7 | Automated repeat migration in independent environments (P120) |

Historical immutability has two consequences.

- **Coexistence.** After a migration run the catalog holds the historical snapshot and the unified publication of one package side by side. A historical importer keeps resolving its provider by name and label through `dependency` (lib.rs), and a unified importer resolves by `VersionHash` through the unified resolver. The converted publication carries no label (6.5), so it is invisible to historical importers, and a historical snapshot is invisible to unified importers (C-5). Each profile resolves within itself.
- **Old evidence is never re-keyed.** Verification obligations and runs of a historical snapshot certify historical identities and are dropped, never rewritten to new identities (A073, P117; A069 for the run table).

## 3. Inputs, evidence and scope

### 3.1 The evidence document

The algorithm needs two facts that no snapshot records: the linkage of a `system_library` provider and the calling convention of a foreign symbol. Both come from an evidence document supplied with the run. Proposed shape, canonical JSON:

```json
{"abi_proofs":[{"abi":"macos-aarch64-c","calling_convention":"C","source_digest":"<64 hex digits>","witness":"<text>"}],
 "kind":"llmlang-unified-migration-evidence/v1",
 "system_linkages":[{"import_hash":"<64 hex digits>","linkage":"shared","source_digest":"<64 hex digits>","witness":"<text>"}]}
```

| Rule | Statement | Basis |
|---|---|---|
| EV-1 | The document has exactly the three members shown. Records are sorted by their key, keys are unique, and the bytes are canonical JSON. Anything else refuses the run (RF-07). | proposed |
| EV-2 | A `system_linkages` record names an `import_hash`, and its `linkage` is `shared` or `static`. Whether the named import is a `system_library` provider is checked when its package is converted: evidence attached to a `static_archive` provider refuses that package (RF-21). | A073, P110, baseline `migrate_v17_imports` |
| EV-3 | An `abi_proofs` record names one of the registered historical C ABIs, `linux-x86_64-sysv` or `macos-aarch64-c`, and `calling_convention` is `C`, the only convention the profile admits. | A073, U-FN-10, baseline `c_abi.rs` |
| EV-4 | `witness` is nonempty and `source_digest` is the Hash of the artifact the witness cites, such as an SDK manifest, provider metadata or the historical lowering source. | proposed |
| EV-5 | Every record applies to the scope: a `system_linkages` record names a historical native import of a package in scope, the `import_hash` of a legacy `imports` row or the identity of an inline `c_import` provider, and an `abi_proofs` record names the ABI of a foreign function of a package in scope. A record that matches nothing refuses the run (RF-07), so evidence never stops applying silently. | proposed |
| EV-6 | The digest of the whole document is recorded in the mapping. | proposed |

### 3.2 Scope

| Rule | Statement | Basis |
|---|---|---|
| SC-1 | Without an explicit scope, every historical snapshot of the prepared catalog is in scope. For a supported migration, use a copy limited to the source release inputs. | proposed |
| SC-2 | An explicit scope names `(package, label)` pairs. The scope includes the full historical dependency closure. Apply section 1.4 to that closure as well as the named roots. A name that resolves to no historical snapshot refuses the run (RF-06). | proposed |
| SC-3 | The tool converts only historical inputs. A current unified publication may be reused (AT-10) or replaced (MG-5). An empty closure is a no-op that preserves the state files and any previous mapping. | proposed |
| SC-4 | Preserve uncommitted workspaces, historical workspaces, `sequence` and `artifacts/`. Remove committed workspace copies of superseded unified publications. Receipts cannot restore them. | proposed; differs from the precedent, section 13 |

Scope selection exists so that one package blocked by an open gate of section 11 does not block unrelated packages: the operator migrates the closure of what can migrate and repeats the run when a gate is resolved.

### 3.3 External witnesses and their provenance

| Witness | Used for | Source | Verified by the algorithm | Not verifiable by the algorithm |
|---|---|---|---|---|
| Version mapping, `(package, label)` to `VersionHash` | `version` of a `native_package` row | A provider converted earlier in the same run; or the stored mapping of an earlier run | The `VersionHash` is computed from the provider's own converted tables, or re-derived and compared with the stored entry (RF-46); the provider snapshot is present in the catalog | Nothing: the mapping is produced by the algorithm |
| System linkage | The policy of a `system_library` provider | The evidence document | EV-2; the provider row is canonical and its identity re-derives | The truth of the SDK or provider claim |
| ABI proof | `callingConvention` of a converted foreign function | The evidence document | EV-3; the provider ABI equals the exact target of the function (baseline `migrate_foreign_body`) | That the historical lowering used the convention the proof asserts |

An operator never types a `VersionHash`, a linkage or a convention into the conversion: each value is either computed by the algorithm or vouched for by a witness record that the mapping preserves.

## 4. Traversal order

| Rule | Statement | Basis |
|---|---|---|
| OR-1 | The unit of inter-package order is the snapshot. There is an edge from an importer to each provider named in its `manifest.dependencies`. A `(name, label)` pair resolves to the unique catalog snapshot with that name and label; none found is RF-09, more than one is RF-10. | baseline `legacy_dependency_id`, `dependency` |
| OR-2 | Providers are converted before importers. At each step the ready snapshots are those whose providers are all converted; the one with the smallest historical Snapshot ID in byte order is taken next. | baseline upgrade.rs `migrate` |
| OR-3 | A cycle refuses the run with its chain (RF-08). The chain is deterministic: start at the smallest remaining snapshot and follow, from each snapshot, the dependency with the smallest name whose provider is still remaining, until a snapshot repeats; the chain runs from the first occurrence of the repeated snapshot to its repetition. | baseline, chain added |
| OR-4 | Convert each provider through version stamping, verification and admission before any importer. The importer pins that provider’s `VersionHash` in `IMPORTS.version`. | C-5 |
| OR-5 | Inside a package, tables are processed in this fixed order: manifest; `imports`; `function_signatures`; `constants`; `contracts`; `contract_rules`; `interfaces`; `structures`; `structure_types`; `structure_layouts`; `functions`; `bindings`; `exports`; `structure_bindings`; `static_variables`; `versions`; `verification_obligations`; `verification_runs`. | proposed |
| OR-6 | Rows of a table are processed in ascending storage-key order. The one exception is `functions` (OR-7). | baseline |
| OR-7 | Functions are converted in topological order of their local direct-call pins: a function is ready when every local callee is converted; ties go to the smallest historical key. A cycle, including a function that pins itself, refuses the package with its chain (RF-33), built like the chain of OR-3. | baseline `convert_implementation_ids` |
| OR-8 | Accumulate entries in deterministic order. Preserve actual verification timestamps (DT-2). Use canonical logical projections for hashes and the unified Protobuf codecs for persistent outputs. | baseline, R-STORE-004 |

OR-4 and OR-7 express one fact: a direct call pins the callee by `ImplHash`, and the pin is part of the caller's body, so the caller's `BodyHash` commits to the callee's `ImplHash`. A callee must therefore be final before its caller is hashed. The same fact makes a cycle of direct pins unrepresentable in the unified profile, not merely unmigratable: an identity cannot be an input of its own preimage (P021).

## 5. Transformations by entity

The table summarizes what changes; the subsections give the rules.

| Entity | Historical shape | Unified shape | Identities that change |
|---|---|---|---|
| Package manifest | `manifest.json`, historical profile and `dependencies` | `manifest.pb` with `profile` equal to `language_version` and no dependencies member | none |
| Dependencies and legacy imports | `manifest.dependencies`; V17 `imports` rows `{import_hash, provider}`; V15 inline `c_import` | Flat `IMPORTS` rows keyed by `(library, type)` | `import_hash` disappears |
| Function bodies | Source text, proof IR, or `{"foreign": …}` | Canonical AST envelope v1 | `BodyHash` new, `ImplHash` under `llmlang-implementation/v2` |
| References to implementations | `impl_hash` in pins, `BINDINGS`, entry point | Mapped `ImplHash` values | follows the row |
| Interfaces | Historical name and public contract | Common signature across all bindings, new interface key and remapped references | `InterfaceHash` new |
| Contracts, rules, signatures, constants, structure tables, export declarations | Historical rows | The same rows | none |
| Selection | Label, entry point, `versions` row `{version_hash, version, binding_hash}` | No label; `VERSIONS` row `{version_hash, selected_manifest}`; stamped tables | `VersionHash` new |
| Obligations and runs | Historical evidence | Derived anew; runs start empty | all new |
| Catalog entry | Historical Snapshot ID | Current entry by package name | No additional unified identity |

### 5.1 Preflight: verify before converting

| Rule | Statement | Basis |
|---|---|---|
| PF-1 | The historical Snapshot ID of the program is recomputed with the historical formula and must equal the catalog key (RF-11). | baseline |
| PF-2 | The package directory exists at `packages/<name>/<label>` and its `package.json` agrees with the snapshot in name, selection and Snapshot ID (RF-12). | baseline `regenerate_packages` |
| PF-3 | The `language_version` of the package is enabled for the unified profile (RF-13). At the baseline the enabled edition is `2.5.8.1.1`. | C-6 |
| PF-4 | The snapshot holds exactly one publication: the `versions` table has one row and every `BINDINGS`, `STRUCTURE_BINDINGS` and `EXPORTS` row carries its `version_hash` (RF-14). A snapshot with several publications cannot arise through server admission at the baseline; the algorithm does not invent a rule for it. | baseline `write_selection`, proposed |
| PF-5 | No historical identity of the package is listed in the embedded literal registry of the running toolchain (RF-15). The registry is one table in code that names every literal the toolchain matches identities against; section 11 lists the ones found at the baseline. | proposed, D-5 |
| PF-6 | The package name and the label are safe path components (RF-16). | baseline `safe_name` |

### 5.2 Manifest

| Rule | Statement | Basis |
|---|---|---|
| MF-1 | `language_version` and `language_component_registry_digest` are copied unchanged. | I-5 |
| MF-2 | `profile` is set to the `language_version` value. | I-2 |
| MF-3 | `dependencies` is removed. | R-1 |
| MF-4 | The converted program is registered as unified through the explicit constructor, never by inference from members or tables. | I-3, R-4, baseline `as_unified_profile` |

### 5.3 Dependencies and legacy imports to IMPORTS

**Historical system packages (C-4, C-5, O-10).** ADR-061 permits a
callable-effects consumer to link a registered historical system package
only for the specified edition pair, equal registry digests and the exact
registered package name, binding label and Snapshot ID. The linked view
retains the provider edition for its signature hashes. A matching name
and label alone cannot grant the exception.

A unified consumer requires a unified provider under C-5. A scoped
conversion visits a historical provider first and refuses an edition
without unified adoption at RF-13. If a prior conversion record supplies
a VersionHash for an already unified provider of another edition, RF-18
still applies. That record identifies content but does not authorize a
new cross-edition pairing. D-6 remains open pending adoption of an exact
immutable provider mapping for applicable release endpoints under ADR-079.
Keep a registered historical consumer and provider in their original
profiles for replay. Build active system providers in the unified
consumer's edition with the current toolchain and pin their admitted
VersionHashes. The historical label and Snapshot ID do not select these
active providers. Before enabling a release migration for a registered
cross-edition edge, qualify both release endpoints and the exact provider
mapping. The conformance rehearsal checks that refusal preserves the
historical caller, its exact call obligation and its dependency selection.

| Historical row | Unified row | Rule |
|---|---|---|
| `manifest.dependencies` entry `(name, label)` | `{library: name, type: native_package, version: VersionHash of the provider}` | IM-1, IM-2 |
| V17 `imports` row, linkage `static_archive` | `{library, type: static_library_only}`, no version | IM-4 |
| V17 `imports` row, linkage `system_library`, witness `shared` | `{library, type: shared_library_only}` | IM-5 |
| V17 `imports` row, linkage `system_library`, witness `static` | `{library, type: static_library_only}` | IM-5 |
| V17 `imports` row, linkage `system_library`, no witness | Refusal (RF-20) | IM-5 |
| V15 inline `c_import` without `signature` and `effect` | Materialized into a provider row first, then as above | IM-6 |
| V15 inline `c_import` with `signature` or `effect` | Refusal (RF-22) | IM-6 |

| Rule | Statement | Basis |
|---|---|---|
| IM-1 | `version` is taken from the version mapping of 3.3 and is required (RF-17). A provider of another edition is refused: the exception for registered system packages is keyed by historical labels and has no content-addressed form (RF-18). | P109, O-10, baseline `migrate_v17_imports` |
| IM-2 | `library` is the exact package name, without aliases. Historical names are preserved. | U-IMP-1, P109 |
| IM-3 | The conversion produces only `native_package`, `static_library_only` and `shared_library_only`. No fallback policy is introduced. | A073, P110 |
| IM-4 | A `static_archive` provider becomes `static_library_only`. Linkage evidence attached to it refuses the package (RF-21). | A073, baseline |
| IM-5 | A `system_library` provider becomes the policy its witness states (RF-20 without a witness). | A073, P110 |
| IM-6 | An inline `c_import` is materialized into a provider row only in the form the baseline already converts losslessly (changes.rs `materialize_imports`). An inline signature or effect has no unified projection and is refused. | baseline, A073 |
| IM-7 | Several historical provider rows may resolve to one `(library, type)` key, for example target-specific providers of one library. They become one row; each `import_hash` is recorded in the mapping (MG-4). | baseline |
| IM-8 | Native-library rows carry no `version`, because a historical provider records none. | U-IMP-4 |
| IM-9 | The resulting table passes `validate_imports` as published: every `native_package` row carries a Hash version (RF-23). | U-IMP-3 |
| IM-10 | The legacy `import_hash`, the provider ABI and the linkage are not stored in the unified package. They remain in the historical snapshot and in the mapping. | A073, U-IMP-5 |

### 5.4 Foreign bodies

| Rule | Statement | Basis |
|---|---|---|
| FG-1 | A foreign function is a row whose `canonical_body` is `{"foreign": {"import_hash", "symbol"}}` (V17) or a row that carries `c_import` (V15, after IM-6). A row with both is refused (RF-26). | baseline `migrate_foreign_body` |
| FG-2 | The provider row is validated under the historical rules and its target must equal the exact `(arch, os)` of the function (RF-27, RF-28). | baseline |
| FG-3 | The native mapping must agree with the provider's library and linkage (RF-29). | baseline |
| FG-4 | `callingConvention` is `C` only when the evidence document holds an ABI proof for the provider's ABI and the recorded signature and ABI attributes pass the Function ABI Contract model for that exact target (RF-30). | A073 step 2, P111 |
| FG-5 | Generate the canonical foreign text from the validated declaration in the profile specification (5.5), and the declaration must resolve against the package's own `IMPORTS` rows. | U-FN-10, baseline `ForeignDeclaration::resolve` |
| FG-6 | The stored row carries the canonical foreign declaration text. The restored foreign AST uses the same `BodyHash` and `ImplHash` formulas as a local function. | A074 |

The primitive at the baseline already checks FG-2 and FG-3 and writes `C` unconditionally. This specification adds the gate FG-4; without it the conversion asserts a convention that nothing in the catalog proves.

### 5.5 Function bodies to the canonical AST

| Rule | Statement | Basis |
|---|---|---|
| BD-1 | The stored `impl_hash` is recomputed from the stored row under the historical formula before anything is converted; a mismatch refuses the package (RF-35). | baseline |
| BD-2 | The projection family is selected by the stored body shape alone: source text, or proof IR of its kind. Package name, label and literal identities never select a rewrite. | proposed; differs from the precedent, section 13 |
| BD-3 | The projection is the production projection that authors unified functions (`put_unified_function`, the callable-source adapter, the record and float projections). It is a pure function of the body, the signature, the edition, the exact call catalog and the declared scope. | baseline, P112 |
| BD-4 | Every direct-call pin names a callee that is local and already converted (OR-7), or a function of a provider converted earlier in this run. The callee identity in the node is replaced by the mapped `ImplHash`; the required contract hash is unchanged because contracts keep their identities. An unresolved pin is refused (RF-34). A mapped pin that requires an external implementation is also refused at publication. MS-2 admits the package’s own rows only, so a provider implementation cannot satisfy the local closure. This preserves the exact pin without implicitly importing its implementation. | A020, A074, baseline |
| BD-5 | A construct that the projection does not admit refuses the whole package (RF-32). There is no partial conversion, no opaque fallback node and no lowering bridge. The admitted families are those of the profile specification; the primitive-call family (profile specification 5.11, owner decision of 2026-12-15) is one of them and converts through BD-9. | A074, profile specification 4.9 |
| BD-6 | `arch` and `os` are copied verbatim. A scope is never widened to make two functions collapse. | A074 |
| BD-7 | The signature hash and provided contract hash are kept and must resolve (RF-36), except for the exact historical Linux x86-64 `builtin.syscall` in BD-9. Its active prototype uses seven `USize` parameters and returns `I64`, re-deriving the signature and retained v2 interface. The exact three unbound builtin templates `() -> Usize`, `<T>(value: Sequence<T>) -> Usize` and `<T>(value: MutIterator<T>, other: Predicate<T>) -> Option<Usize>` are restamped to `USize` after checking they have no function row. Record the signature restamps in `row_keys.restamped.function_signatures` and preserve the historical rows in the archive. | U-FN-8 |
| BD-8 | The row is built and validated as a `SemanticFunction`: `body_hash` over the `encode_body` bytes, `impl_hash` under `llmlang-implementation/v2`. An invalid target scope is refused (RF-37). | U-FN-2, U-FN-3, U-FN-4 |
| BD-9 | A historical primitive wrapper — a function of the `builtin` package whose stored body is one tail call to one registered `builtin__` primitive — converts to one `primitive_call` node of the admitted family under the production projection (BD-3): the tail call of a value-producing primitive (`builtin__syscall`, the two errno slots) becomes a `return` of the node, and the trap (`builtin__trap`, declared result `Never`) becomes a `discard` of the node with the node result `Unit`. The `reference` is the PrimitiveContractHash of the registration that matches the primitive and the row's provided contract (profile specification 5.11, PC-5); the arguments are the call's operands in order, so the wrapper's own parameters are read in signature order. The provided contract hash and scope are kept (BD-6 and BD-7). Only the Linux syscall wrapper restamps its signature. The admitted listing is the four registrations of profile specification 5.11: `builtin__syscall` → `I64`, `builtin__trap` → `Never`, `builtin__libc_thread_errno_slot` and `builtin__libc_task_errno_slot` → `CMutPtr<I32>`. A body that references a primitive outside what the family admits — a primitive outside the listing, a reference that re-derives from no registration of the toolchain, or a use outside the wrapper shape (PC-9) — refuses the package (RF-32). | Owner decision, 2026-12-15; profile specification 5.11, U-FN-11; A034, A040 |

### 5.6 Identity re-derivation and its cascade

The diagram is the proposed re-derivation chain of one package. An arrow means "is an input of". The group at the top keeps its historical identity.

```mermaid
flowchart TD
    subgraph kept["Unchanged identities"]
        SIG["FunctionSignatureHash"]
        PC["ProvidedContractHash<br/>CONTRACTS, CONTRACT_RULES"]
        CST["ConstantHash, StructImplHash,<br/>TypeHash, LayoutHash"]
    end
    SRC["Historical FUNCTIONS row<br/>source text, proof IR or foreign body"] --> AST["Canonical AST envelope v1"]
    SIG --> IF["InterfaceHash"]
    PUBLIC["Name and public contract"] --> IF
    SIG --> AST
    CST --> AST
    PIN["Direct-call pins rewritten to<br/>the new callee ImplHash values"] --> AST
    AST --> BH["BodyHash<br/>llmlang-semantic-ast/v1"]
    BH --> IMPL["ImplHash<br/>llmlang-implementation/v2"]
    SIG --> IMPL
    PC --> IMPL
    SCOPE["arch and os<br/>copied verbatim"] --> IMPL
    IMPL --> REF["BINDINGS.impl_hash,<br/>entry point"]
    IMPL --> SEL["SelectedManifest v1"]
    REF --> SEL
    IF --> SEL
    CST --> SEL
    SEL --> VH["VersionHash<br/>llmlang-selected-publication/v1"]
    VH --> STAMP["VERSIONS row, version_hash stamped<br/>into BINDINGS, STRUCTURE_BINDINGS, EXPORTS"]
    IMPL --> OBL["Verification obligations<br/>derived anew"]
    STAMP --> INPUTS["Check version, import pins and derived calls"]
    OBL --> INPUTS
    IMPT["IMPORTS rows<br/>with selected versions"] --> INPUTS
    INPUTS --> RUNS["Verification runs<br/>checked_at, toolchain_digest"]
    RUNS --> ADMIT["Admit staged publication by package name"]
```

*Figure 1. Recompute `InterfaceHash`, `BodyHash`, `ImplHash` and
`VersionHash`. Rewrite direct pins before hashing callers. Compare
the converted selection and obligations before checking the candidate
and installing its actual records.*

| Rule | Statement | Basis |
|---|---|---|
| ID-1 | `ImplHash` equals `implementation_hash(function_signature_hash, body_hash, provided_contract_hash, arch, os)`. | U-FN-3 |
| ID-2 | Callees are hashed before callers and providers before importers. | OR-4, OR-7 |
| ID-3 | Every reference to an old `ImplHash` is replaced through the mapping: pins in bodies, `BINDINGS.impl_hash` and the entry point. Obligations, which also name implementations, are not rewritten but derived anew (VF-2). | P113 |
| ID-4 | After conversion no unified table contains an old `ImplHash` of the same package (RF-42). | P113 |
| ID-5 | Two historical rows that map to one new `ImplHash` must have identical payloads; otherwise the package is refused (RF-38). By construction the payloads are identical, because the payload is a function of the identity inputs; the check is kept as an assertion. | baseline, U-FN-5 |
| ID-6 | `CONTRACTS`, `CONTRACT_RULES`, `FUNCTION_SIGNATURES`, `CONSTANTS`, `STRUCTURES`, `STRUCTURE_TYPES`, `STRUCTURE_LAYOUTS` and export declarations keep their identities and their rows. | profile specification 4.7 |
| ID-7 | `VersionHash` is computed from the re-derived identities before any row carries it. | A075, W-5, W-6 |
| ID-8 | No obligation, run or certificate is re-keyed to a new identity. | P117, A073 |

### 5.7 Interface conversion and tables with unchanged identities

For each historical interface, resolve every bound implementation and
collect its exact `function_signature_hash`. An empty set or a set with
multiple members refuses the package and reports the old interface and
the sorted set of signatures. Recompute the unified interface identity
from the name, public contract and single signature using the codec in
the [profile specification](implementation-073-075-unified-profile.md).
Map each binding and export before deriving membership. Check all
carried signatures, including those unreachable from the selection.

| Rule | Statement | Basis |
|---|---|---|
| TB-1 | Each unchanged table is copied row for row, and each row identity is re-derived and compared (RF-25). The builtin signature exceptions in BD-7 retain their original rows in the historical archive and record the restamped keys in the trace. | baseline `check_identities` |
| TB-2 | Only the exact structure family has a unified representation. A package that owns legacy-family structure rows is refused (RF-24): in edition `2.5.8.1.1` these are `structure_bindings` rows keyed by `name` and `struct_impl_hash` and the legacy `structures` rows. | O-3, baseline `structure_edition` |
| TB-3 | Each export declaration is re-validated under the unified export validation (RF-41). | U-EXP-2 |
| TB-4 | Request texts of contracts are copied exactly; they enter `VersionHash` through `contract_requests` without rewriting. | U-VER-7, A075 |

### 5.8 Stamped tables and the selection

| Rule | Statement | Basis |
|---|---|---|
| SB-1 | A `BINDINGS` row keeps its target scope. Map both `interface_hash` and `impl_hash`, group by the remapped key (MG-2), then stamp `version_hash`. | U-BND-1 |
| SB-2 | An `EXPORTS` row keeps the exact `declaration`. Map `interface_hash` and stamp `version_hash`. | U-EXP-3 |
| SB-3 | A `STRUCTURE_BINDINGS` row is an exact row (TB-2); only `version_hash` changes. | U-SB-3 |
| SB-4 | `STATIC_VARIABLES` is empty. No historical profile has the table, and the migration invents no static variable. | A062, U-SV-3 |
| SB-5 | The converted selection is `binding_version: None`, the mapped `entry_point`, and `publication_projection: true`, so that verify and commit re-check the closure of the converted package. | proposed, P115 |

### 5.9 Membership, SelectedManifest, VersionHash and stamp

| Rule | Statement | Basis |
|---|---|---|
| MS-1 | The roots are exactly the historical publication selection: every `BINDINGS` row with its mapped implementation, every `EXPORTS` row, every exact `STRUCTURE_BINDINGS` row and the mapped entry point. A package without functions selects all its constants. | baseline `publication_selection`, P114 |
| MS-2 | The closure is `selected_manifest_from_graph` over the package's own publication view; no provider row becomes a member. | P019, profile specification 7 |
| MS-3 | Membership is computed after 5.8, so that every structure binding it seeds is an exact row. | O-3 |
| MS-4 | The keyed collections of the manifest must equal the migrated historical selection modulo the mapping and the collapses of 6.3 (RF-44). This holds by construction; the comparison guards the implementation. | P114 |
| MS-5 | `validate_membership_closure` must accept the manifest (RF-43). | P020 |
| MS-6 | `VersionHash` is `SelectedManifest::version_hash`; the `VERSIONS` row is written and `version_hash` is stamped into the three tables. | U-VER-2, W-5, W-6, baseline `stamp_unified_selection` |
| MS-7 | The staged catalog must hold no conflicting canonical version inputs under the same `(package, VersionHash)` (RF-45). | P022, P066, baseline `check_version_hash_integrity` |

### 5.10 Obligations, verification and publication

| Rule | Statement | Basis |
|---|---|---|
| VF-1 | Historical `verification_obligations` and `verification_runs` are dropped. | P117, A073, baseline |
| VF-2 | Obligations are derived again from the converted bodies by the production derivation. | baseline `validate_edit` |
| VF-3 | Before verification, record the sorted keys of derived call obligations as `derived_calls`. Compare the package name, `new_version_hash`, `import_pins` and `derived_calls` against a stored mapping when present. | DT-3 |
| VF-4 | The converted package is formally re-verified against the staged catalog, in which its providers are the unified publications converted earlier in the run. Verification runs are recorded by the production recorder. A mandatory obligation that ends in any status other than `VERIFIED` refuses the package (RF-48); a verifier that cannot run refuses it as well (RF-49). A registered assumption is not a failed mandatory obligation: the `body_conformance` obligation of a converted primitive wrapper (BD-9), whose `primitive_conformance` boundary is `ASSUMED` against the toolchain's registration (profile specification 5.11), is recorded with that status and publishes, exactly as the historical `builtin` package does; an `UNSUPPORTED` boundary is a status other than `VERIFIED` and refuses the package (RF-48). | P118, AG-2; Owner decision, 2026-12-15 |
| VF-5 | Admit the verified package like an import. Check label constraints, `VersionHash`, semantic validity and reconstruction of the selection. | P021 |

## 6. Refusals and ambiguity

### 6.1 Principle

A refusal is package-scoped in its object and run-scoped in its effect. The object is the package: a converted package is either complete or absent, and no row, body or table of a refused package survives anywhere. The effect is the run: any refusal aborts the run, the staging is discarded and the catalog is exactly what it was. A run therefore has two outcomes, a complete conversion of its scope or no change at all. Progress past a blocked package is made through the scope (SC-2), not through a partial result.

### 6.2 Refusal conditions

Codes are stable identifiers for tests and reports. "Effect" is `run` for a refusal that happens before or outside the conversion of a package and `package` for one that refuses a package and thereby the run.

| Code | Step | Condition | Diagnostic | Effect |
|---|---|---|---|---|
| RF-01 | S1 | A pending commit journal exists | `state must be an offline copy with no pending commit` | run |
| RF-02 | S1 | The selected store is not file-backed | `state migration requires the file state store (alias json)` | run |
| RF-03 | S1 | The directory is not private or is locked | `state directory must be private to its owner`, `state directory is already in use` | run |
| RF-04 | S1 | An interrupted run left a journal that cannot be replayed | `migration journal cannot be replayed: {reason}` | run |
| RF-05 | S1 | The state needs an earlier format migration | the message of `check_current_state` or `check_state_layout` | run |
| RF-06 | S2 | A scope name resolves to no historical snapshot | `scope selects {name}@{label}, which is absent or not historical` | run |
| RF-07 | S2 | The evidence document is malformed or noncanonical, or a record names no historical native import of a package in scope | `evidence record {index}: {reason}` | run |
| RF-08 | S3 | The dependency graph has a cycle | `dependency cycle in the old catalog: {s1} requires {s2} requires … {s1}` | run |
| RF-09 | S3 | A dependency names no catalog snapshot | `unavailable {name} at {label}` | run |
| RF-10 | S3 | A dependency name and label match two snapshots | `ambiguous dependency {name}@{label}` | run |
| RF-11 | S4 | The historical Snapshot ID does not re-derive | `snapshot {id} failed its identity check` | package |
| RF-12 | S4 | The package directory is missing or its metadata disagrees with the snapshot | `saved package metadata disagrees with its snapshot` | package |
| RF-13 | S4 | The edition is not enabled for the unified profile | `language version {version} is not enabled for the unified profile` | package |
| RF-14 | S4 | The snapshot does not hold exactly one publication | `snapshot {id} holds {n} publications or rows stamped outside the selected version` | package |
| RF-15 | S4 | A historical identity of the package appears in the embedded literal registry | `package {name} is matched by toolchain literal {kind} {value}` | package |
| RF-16 | S4 | The package name or label is not a safe path component | `package names and binding versions must be safe path components` | package |
| RF-17 | S5 | A dependency has no entry in the version mapping | `missing version migration for {name}@{label}` | package |
| RF-18 | S5 | A provider has another edition | `cross-edition provider {name} at {label}: the system-package exception is keyed by historical labels` | package |
| RF-19 | S5 | A legacy import row is malformed or noncanonical | `legacy import row key mismatch`, `C import provider or identity is not canonical`, `unknown C import ABI` | package |
| RF-20 | S5 | A `system_library` provider has no linkage witness | `missing proven system linkage for {import_hash}` | package |
| RF-21 | S5 | Linkage evidence is attached to a `static_archive` provider | `unexpected system linkage evidence for a static archive` | package |
| RF-22 | S5 | An inline `c_import` carries a signature or an effect | `legacy inline C import carries a signature or an effect` | package |
| RF-23 | S5 | The converted `IMPORTS` table fails validation | the message of `validate_imports` | package |
| RF-24 | S6 | The package owns legacy-family structure rows | `legacy structure family has no exact projection for {table}` | package |
| RF-25 | S6 | An identity of an unchanged table does not re-derive | `invalid {table} identity {key}` for constants and signatures, the shared identity diagnostic for rules, contracts, interfaces or exact structures | package |
| RF-26 | S7 | A row is both a foreign body and an inline import | `ambiguous historical foreign declaration` | package |
| RF-27 | S7 | A foreign body names no provider row | `missing historical provider` | package |
| RF-28 | S7 | The provider ABI differs from the exact target of the function | `historical foreign ABI does not match exact function target` | package |
| RF-29 | S7 | The native mapping disagrees with the provider | `incompatible historical native import mapping` | package |
| RF-30 | S7 | No ABI proof covers the provider ABI | `no ABI proof for {abi}: callingConvention cannot be derived` | package |
| RF-31 | S7 | A row has no body or a body of an unrecognized shape | `missing legacy function body` | package |
| RF-32 | S7 | A construct of the body is not admitted by the projection. The primitive-call family of the profile specification (5.11) is admitted since the owner decision of 2026-12-15 and converts through BD-9; a primitive reference outside its listing keeps this refusal. | `function {old impl} uses {construct}, which the canonical AST does not admit` | package |
| RF-33 | S7 | Local direct-call pins form a cycle | `cycle among legacy exact calls: {a} calls {b} calls … {a}` | package |
| RF-34 | S7 | A pin names no converted callee | `unresolved legacy exact call {hash}` | package |
| RF-35 | S7 | The stored `impl_hash` does not re-derive | `legacy function implementation hash mismatch` | package |
| RF-36 | S7 | The signature or contract of a row resolves to no row | `{column} {hash} resolves to no row` | package |
| RF-37 | S7 | The target scope is not a registered target | `invalid implementation target scope` | package |
| RF-38 | S7 | Two historical rows map to one `ImplHash` with different payloads | `legacy implementations map to conflicting rows` | package |
| RF-39 | S8 | A reference names an identity outside the mapping | `no migration mapping for identity {old}` | package |
| RF-40 | S8 | Two bindings with one `(interface, arch, os)` key map to different implementations | `bindings {key} map to conflicting implementations` | package |
| RF-41 | S8 | An export declaration fails the unified validation | the message of the export validation | package |
| RF-42 | S8 | A unified table still contains an old `ImplHash` of the package | `historical identity {old} is retained in {table}` | package |
| RF-43 | S9 | The membership closure does not validate | `publication closure: {message}` | package |
| RF-44 | S9 | The selected manifest differs from the migrated selection | `selected manifest differs from the historical selection in {collection}` | package |
| RF-45 | S10 | The same package and `VersionHash` have different canonical version inputs | `VersionHash integrity failure: …` | package |
| RF-46 | S11–S13 | The converted selection, derived calls, row keys or remaining mapping fields differ from the stored mapping | `migration is not reproducible for snapshot {old}: {field} differs`, `row keys differ` or `mapping differs` | package |
| RF-47 | S11 | A converted record exceeds the record limit | `record exceeds byte limit` | package |
| RF-48 | S12 | A mandatory obligation ends in a status other than `VERIFIED`. The recorded assumption `ASSUMED` of a registered primitive boundary is not such a status (VF-4). | `mandatory obligation {hash} of {impl} is {status}` | package |
| RF-49 | S12 | The verifier cannot run | the verifier error | package |
| RF-50 | S14 | The live directory is missing for a current publication or cannot be verified against its catalog entry or a coalesced output in this run | `the current publication is missing its live directory` or `package destination already exists` | run |
| RF-51 | S15 | A copied historical file differs from its source, a staged unified package is absent or fails to reload equal, or the staged state or mapping differs | `staged verification failed: {path}: {reason}`, `staged verification failed: missing unified package {name}` or `staged verification failed: migration mapping differs` | run |
| RF-52 | S16 | An I/O error occurs during the swap | the I/O error, after the journal rollback or roll-forward | run |

The diagnostics quoted from the baseline are the exact strings of the existing code; the others are proposed and take the same form, a lowercase statement with the identities involved. Every refusal is deterministic: it depends on the input alone, so two runs on the same input refuse the same package at the same step with the same message.

### 6.3 Many-to-one collapses and the merge rules

Normalization can map several historical identities to one unified identity. Every collapse is keyed by a content-derived identity and is therefore independent of the processing order.

| Rule | Statement | Basis |
|---|---|---|
| MG-1 | Functions: historical rows with one new `ImplHash` become one row. The payload is identical by construction (ID-5). The mapping lists every old identity with the new one. | U-FN-5 |
| MG-2 | Bindings: rows are grouped by `(interface_hash, arch, os)`. A group whose rows map to one new `ImplHash` becomes one row. A group that maps to two different implementations is refused (RF-40). Within one publication the historical key is unique, so this cannot arise at the baseline; the rule is stated for completeness. | U-BND-1 |
| MG-3 | Pins: callers that pinned different old identities which collapsed may themselves collapse. This follows from MG-1 through the identity rules; the migration gives it no special handling. | ID-1 |
| MG-4 | Imports: several `import_hash` values that resolve to one `(library, type)` key become one row (IM-7). | A073 |
| MG-5 | Stage at most one output per package name. Coalesce only equal publication contents and record every source ID. Report both historical sources and refuse distinct outputs even when their VersionHashes agree. Replace the previous live publication only on success. | A075, P022 |
| MG-6 | Nothing merges across scopes: `(arch, os)` is part of `ImplHash`, so two functions with different declared scopes never collapse. | A074, A050 |
| MG-7 | The entry point is one implementation before and after the mapping. | P114 |

### 6.4 The record limit

A record is at most 1 MiB before compression (`MAX_RECORD`, spg.rs). Two converted records can reach it: a `FUNCTIONS` row with generated canonical text and its record fields, and the `VERSIONS` row, whose `selected_manifest` grows with the selection (O-9). A converted record over the limit refuses the package (RF-47). The migration splits nothing, truncates nothing and changes no limit.

### 6.5 The label space, verified at the baseline

The migration carries no label, and a label conflict between profiles is therefore impossible by construction:

- A unified publication needs no label. `Selection.binding_version` is optional for a unified program, and its package directory is `packages/<name>/@unified` (baseline `package_path`).
- A label is unique across profiles. `check_binding_version` rejects a snapshot whose label another snapshot of the same package already carries, unless both are unified, because the historical resolver matches a name and a label only (lib.rs).
- The migration sets `binding_version` to `None` (SB-5) and records the historical label in the mapping only. Had it kept the label, every converted publication would collide with its own historical snapshot, which stays in the catalog.
- The historical labels stay reserved. A later unified publication may use an alias label through `set_version`, but an alias equal to a historical label of the same package is rejected by the same rule. A replacement may reuse its predecessor’s alias.

This settles plan item 115 ("historical labels are preserved in replay metadata") without an owner decision on labels themselves. Releasing historical labels, for example after retiring the historical snapshots, remains an open decision outside this algorithm.

## 7. Determinism

| Rule | Statement | Basis |
|---|---|---|
| DT-1 | The inputs of a run are the bytes of the state directory, the evidence document, the scope, the stored mapping and the toolchain build. Equal inputs produce byte-identical unified tables, identities, package directories and mapping, subject to DT-2. | P120, INV-4 |
| DT-2 | One table is outside byte-identity: `verification_runs`. Its `checked_at` is the wall-clock time of the check, its `toolchain_digest` commits to the server executable and the solver tools, and its `run_id` hashes both (baseline `record_projection`, `run_row`). Neither an independent environment nor a second run can reproduce them, and no value is invented to make them reproducible. | P120, baseline |
| DT-3 | Compare actual inputs and rows. Re-derive the package name, selected version, complete import map and sorted pre-verification call obligations. Keep the exact row mappings from section 9. | VF-3 |
| DT-4 | Across equal inputs compare all sixteen non-run dumps and indexes byte for byte, all version hashes and the complete mapping. Compare `verification_runs` as a sorted multiset of `(obligation_hash, status, certificate)`. | P120 |
| DT-5 | Check each actual run's identity against its stored fields, including its real time and toolchain. The comparison in DT-4 does not authorize substituting a run from another environment. | A069 |
| DT-6 | Reject any mismatch with the stored mapping for the same algorithm and input (RF-46). | P120 |

## 8. Atomicity, interruption and recovery

The precedent converts one state directory by regenerating its whole `packages` tree into a scratch directory, renaming the old tree away, renaming the new tree in place and restoring the old tree on error (upgrade.rs `regenerate_packages`). This specification extends it in two ways: historical package directories are copied instead of regenerated, and the swap of three artifacts is guarded by a journal so that an interruption leaves either the previous generation or the new one.

| Rule | Statement | Basis |
|---|---|---|
| AT-1 | The migration is one transaction over the whole state directory: the package tree, the state file and the mapping file. Nothing is visible before the swap and everything is after it. | P119 |
| AT-2 | Staging is `<root>/migration-staging/`, created with owner-only permissions on the same filesystem as the state directory, so that every swap is a rename. | baseline |
| AT-3 | Every entry of `<root>/packages/` is copied into staging byte for byte, including regular files, directories and symbolic links. A historical package is never re-saved. | baseline `copy_package_entry`, INV-1 |
| AT-4 | Stage each converted package with its Protobuf `manifest.pb`, table dumps, indexes and `package.pb` containing the name and unlabelled selection. Stage binary files only. | A075 |
| AT-5 | Before the swap the staged tree is verified: the digest of every copied file equals its source; every staged unified package reloads through `llmlang_spg::load` to a package equal to the in-memory program; the selected versions, import pins and historical identities re-derive; the staged state holds exactly the historical snapshots of the original state under their original identities and passes the state checks. Any difference aborts before anything is renamed (RF-51). | proposed |
| AT-6 | The journal `migration-journal.pb` is written and synced before the first swap rename. The `llmlang-unified-migration-journal/v3` record names the staging directory, the ordered artifacts `packages`, `state.pb`, `migration-mapping.pb` and their SHA-256 tree digests. | baseline `pending.json` |
| AT-7 | Rename `packages` to `packages.previous`. Install `packages`, `state.pb` and `migration-mapping.pb` from staging in that order. Retire the offline copy’s historical `state.json` if present. Remove backup and staging, sync the directory, remove the journal and sync again. | proposed |
| AT-8 | Validate the journal and its fixed artifact list. If `packages.previous` exists, check every recorded digest before completing any remaining rename. Check installed artifacts in the live directory and remaining artifacts in staging. On a mismatch preserve the journal, staging and previous generation and report RF-04. If the backup is absent, the interruption could precede the first rename or follow removal of the backup after installation. Keep the live generation in either case. Complete cleanup as in AT-7. | proposed |
| AT-9 | A refusal or an error before the journal exists removes the staging and leaves the directory exactly as it was. | P119 |
| AT-10 | Recompute the selection, pins and derived obligations. A disagreement with the stored mapping is RF-46. Verify again against the staged catalog. A prior publication may keep its run records only if the new check independently produces the same obligations, statuses, certificates and toolchain digests and reinstating the current runs reproduces the complete current publication. Preserve the actual time of each retained run. | proposed |
| AT-11 | The exclusive directory lock is held for the whole run, as in the precedent. The daemon refuses to open a directory that still carries a migration journal; re-running the migration command replays it first (RF-04 when that fails). | proposed |

Each digest covers the type tag (`file`, `link` or `directory`) followed
by raw file bytes, the exact symbolic-link target, or the directory's
entries in byte order. Each directory entry contributes its eight-byte
big-endian name length, name bytes and 32-byte child digest. The journal
encodes digests as arrays of byte values. Use these digests only for crash recovery. They protect files during
the swap and never select a package or authorize a build.

The state machine is the journal's view of the directory. Each transition is one rename or one removal; a crash between two transitions leaves the state on the left of that transition.

```mermaid
stateDiagram-v2
    [*] --> Clean
    Clean --> Staged: S14 build the staging tree
    Staged --> Verified: S15 verify the staged tree
    Verified --> Journaled: S16a write and sync the journal
    Journaled --> PackagesSwapped: S16b rename the package tree
    PackagesSwapped --> StateSwapped: S16c rename the state file
    StateSwapped --> MappingSwapped: S16d rename the mapping file
    MappingSwapped --> Clean: S16e remove the previous tree and the journal
    Staged --> Clean: refusal or error, remove the staging
    Verified --> Clean: refusal or error, remove the staging
    Journaled --> Clean: interrupted, roll back
    PackagesSwapped --> Clean: interrupted, roll forward
    StateSwapped --> Clean: interrupted, roll forward
    MappingSwapped --> Clean: interrupted, roll forward
```

*Figure 2. Journal phases of a migration run. `Clean`, `Staged` and `Verified` are the previous generation, with a scratch tree beside it in the latter two. From `Journaled` on, the directory is either rolled back to `Clean` when the package tree was not yet swapped, or rolled forward through the remaining renames when it was. No state mixes the two generations.*

Between S16b and S16d the tree may contain both old and new artifacts. The lock and journal prevent serving the directory before recovery completes. Historical package directories keep their original bytes throughout.

## 9. The mapping

The mapping is the complete old-to-new identity record of plan item 116. It is stored as `<root>/migration-mapping.pb`, a Protobuf object written atomically into staging and swapped with the state (AT-7).

| Member | Content |
|---|---|
| `kind` | `llmlang-unified-migration-mapping/v2` |
| `algorithm` | The algorithm tag `llmlang-unified-migration/v4`. A change to a rule of section 5 that changes the output of an admitted input is a new tag. |
| `evidence_digest` | The Hash of the evidence document (EV-6) |
| `packages` | One record per converted historical snapshot, in conversion order (OR-2): providers before importers, ties by ascending old Snapshot ID in byte order |

| Member of a package record | Content |
|---|---|
| `package`, `language_version`, `historical_profile` | The name, the edition and the historical profile name |
| `old_snapshot_id` | The historical Snapshot ID, the catalog key |
| `old_version_label`, `old_version_hash`, `old_binding_hash` | The label and the two identities of the historical `versions` row |
| `new_version_hash` | The `VersionHash` of the converted selection |
| `import_pins` | Each direct slot key mapped to its selected version or null |
| `derived_calls` | Sorted verification obligation keys before the fresh verifier runs |
| `row_keys` | Preserved keys, restamped old-to-new keys, materialized inline provider keys and discarded evidence keys grouped by table |
| `package_path` | `packages/<name>/@unified` |
| `unchanged_tables` | The nonempty tables copied under unchanged identities (ID-6), in this order: `contracts`, `contract_rules`, `function_signatures`, `constants`, `structures`, `structure_types`, `structure_layouts` |
| `imports` | One record per `manifest.dependencies` entry and one per legacy `import_hash` (IM-7): the dependency records in manifest order (ascending dependency name), then the native records by ascending `import_hash`. Every record is `{old_kind, old_key, new_key, source}`: `old_kind` is `dependency`, `import_hash` or `c_import`; `old_key` is `name@label` for a dependency and the `import_hash` for a native record; `new_key` is `library:type`. A dependency record also carries `version`, the `VersionHash` of the provider, and its `source` is `run` or `stored-mapping` (MP-3). A native record carries no `version` (IM-8); its `source` is the digest of the witness record that proved the linkage, or the digest of the historical provider row for a `static_archive` provider (IM-4) |
| `functions` | One record per historical `FUNCTIONS` row, in conversion order (OR-7): `{old_impl_hash, new_impl_hash, new_body_hash}`. A foreign declaration adds `symbol`, `library`, `type`, `foreign_effect`, `foreign_abi` and `abi_proof` (the evidence record digest) |
| `interfaces` | One record per historical interface with `old_interface_hash`, `new_interface_hash` and `function_signature_hash` |
| `bindings` | One record per historical `BINDINGS` row, in storage-key order: `{old_interface_hash, interface_hash, arch, os, old_impl_hash, new_impl_hash}` |
| `entry_point` | `{old_impl_hash, new_impl_hash}`, or absent when the historical selection had no entry point |

A collapse is listed through separate records, never through a field of one record. Every historical identity keeps its own record, and the records of one collapse share the new identity: two historical function rows that map to one `ImplHash` (MG-1) are two `functions` records with equal `new_impl_hash` and `new_body_hash`, and two historical snapshots that convert to one unified publication (MG-5) are two package records with the same destination, version and import pins after full content comparison. No old identity is dropped; a reader recovers a collapse by grouping the records by the new identity (MP-4). The `BINDINGS` storage key is `version_hash:interface_hash:arch:os` and a converted publication holds one publication (PF-4), so a group of MG-2 is one row and the `old_impl_hash` of its record is the complete group of old identities. The kind of a function is read from its record: one that carries `symbol`, `library` and `type` is foreign, any other is local.

| Rule | Statement | Basis |
|---|---|---|
| MP-1 | Retain historical source identity and record each conversion of interface, implementation, version and row keys. Record the new `BodyHash`, resolved import pins and derived calls. | P116 |
| MP-2 | Traceability. Every converted object is reached from its historical row through `(old_snapshot_id, table, key)`. | P116 |
| MP-3 | Provenance. Every value that came from a witness names the witness record; every version states whether it was computed in the run or taken from the stored mapping. | A073 step 2, A075 |
| MP-4 | Collapses. Every many-to-one collapse of 6.3 is listed with all its old identities. | P116 |
| MP-5 | Compare the complete mapping under DT-4. Fresh run times and run IDs remain in verification records. | P120 |
| MP-6 | A stored mapping is never read as truth. Its entries are used only after the values have been re-derived and compared (AT-10, RF-46). | proposed |

## 10. The algorithm

The flowchart is the proposed control flow of one migration run.

```mermaid
flowchart TD
    IN["Input: offline copy of a state directory,<br/>evidence document, stored mapping, scope"] --> S1["S1 Preconditions<br/>exclusive lock, no pending commit,<br/>journal replay, file store"]
    S1 --> S2["S2 Scope and dependency graph<br/>over historical snapshots"]
    S2 --> S3{"S3 Topological order<br/>providers before importers,<br/>ties by ascending historical ID"}
    S3 -- "cycle" --> X1["RF-08: refuse the run<br/>with the cycle chain"]
    S3 --> S4
    subgraph PKG["S4 to S13: one historical snapshot at a time"]
        S4["S4 Preflight<br/>identity, edition, one publication,<br/>embedded literal pins"] --> S5["S5 IMPORTS<br/>dependencies to native_package,<br/>legacy providers to library policies"]
        S5 --> S6["S6 Unchanged-identity tables<br/>exact structure family only"]
        S6 --> S7["S7 FUNCTIONS<br/>foreign conversion, body projection,<br/>pin rewrite, BodyHash, ImplHash"]
        S7 --> S8["S8 BINDINGS, EXPORTS,<br/>STRUCTURE_BINDINGS, entry point"]
        S8 --> S9["S9 Membership closure<br/>SelectedManifest v1"]
        S9 --> S10["S10 VersionHash,<br/>VERSIONS row, stamp"]
        S10 --> S11["S11 Obligations derived anew,<br/>check version, pins and derived calls"]
        S11 --> S12["S12 Formal re-verification,<br/>verification runs recorded"]
        S12 --> S13["S13 Admission as an imported package"]
    end
    S13 --> Q{"S3: more packages"}
    Q -- "yes" --> S4
    Q -- "no" --> S14["S14 Stage the whole state directory:<br/>packages tree, state file, mapping"]
    S14 --> S15["S15 Verify the staged tree<br/>historical copies bit-exact,<br/>unified packages reload equal"]
    S15 --> S16["S16 Journal, swap, cleanup"]
    S16 --> OUT["Published: one live unified publication per name,<br/>historical snapshots unchanged"]
    PKG -- "any package refusal" --> RB["Refuse the package and abort the run:<br/>staging discarded, nothing written"]
    S14 -- "RF-50" --> RB
    S15 -- "RF-51" --> RB
    S16 -- "RF-52" --> RC["Roll back or roll forward by the journal"]
    X1 --> RD["Report and exit nonzero"]
    RB --> RD
    RC --> RD
```

*Figure 3. Control flow of a migration run. The loop S4 to S13 converts one historical snapshot completely, through admission, before the next one starts. Every refusal before the swap leaves through the same exit: the package is not converted, the run stops and the directory is unchanged. The only exit that can see a partially swapped directory is an I/O error in S16, which the journal resolves (Figure 2).*

The second diagram groups the refusal conditions by what they leave behind.

```mermaid
flowchart LR
    subgraph RUN["Run-level refusals before any package is converted"]
        R1["RF-01 to RF-07<br/>state, journal, scope, evidence"]
        R2["RF-08 to RF-10<br/>cycle, missing or ambiguous provider"]
    end
    subgraph PACK["Package-level refusals: the package is never partially converted"]
        R3["RF-11 to RF-16<br/>preflight"]
        R4["RF-17 to RF-23<br/>IMPORTS"]
        R5["RF-24 to RF-25<br/>unchanged tables"]
        R6["RF-26 to RF-38<br/>FUNCTIONS"]
        R7["RF-39 to RF-42<br/>stamped tables"]
        R8["RF-43 to RF-47<br/>membership and version"]
        R9["RF-48 to RF-49<br/>verification"]
    end
    subgraph PUBL["Publication refusals"]
        R10["RF-50 to RF-51<br/>destination collision, staged verification"]
        R11["RF-52<br/>swap I/O failure"]
    end
    R1 --> A["Nothing was written"]
    R2 --> A
    R3 --> B["Staging discarded,<br/>catalog and packages unchanged"]
    R4 --> B
    R5 --> B
    R6 --> B
    R7 --> B
    R8 --> B
    R9 --> B
    R10 --> B
    R11 --> C["Previous generation restored<br/>or new generation completed,<br/>by the journal"]
    A --> D["Deterministic report,<br/>exit status nonzero"]
    B --> D
    C --> D
```

*Figure 4. Refusal classes and their effect on the state directory. Every class ends in one of three states, none of which contains a partially converted package: the untouched directory, the untouched directory after discarding a scratch tree, or a complete generation selected by the journal.*

The steps in table form:

| Step | Action | Rules |
|---|---|---|
| S1 | Take the exclusive lock of the offline copy; require the file store and no pending commit; replay a migration journal; check the state layout. | RF-01 to RF-05, AT-11 |
| S2 | Load the evidence document; determine the scope and its dependency closure. | SC-1 to SC-3, EV-1 to EV-6 |
| S3 | Order the closure topologically. | OR-1 to OR-4 |
| S4 | Preflight the next snapshot. | PF-1 to PF-6 |
| S5 | Build the manifest and `IMPORTS`. | MF-1 to MF-4, IM-1 to IM-10 |
| S6 | Validate the carried tables and convert interfaces as in section 5.7. | TB-1 to TB-4 |
| S7 | Convert the functions, callees first. | FG-1 to FG-6, BD-1 to BD-9, ID-1 to ID-5 |
| S8 | Map the stamped tables and the selection. | SB-1 to SB-5, ID-3, ID-4, MG-2 |
| S9 | Project the membership and build the `SelectedManifest`. | MS-1 to MS-5 |
| S10 | Compute the `VersionHash`, write the `VERSIONS` row, stamp, check integrity. | MS-6, MS-7, RF-45 |
| S11 | Derive obligations, leave runs empty, record the sorted call keys, check the record limit, compare with the stored mapping. | VF-1 to VF-3, AT-10, RF-46, RF-47 |
| S12 | Re-verify formally and record runs. | VF-4 |
| S13 | Admit the converted package, add it to the staged catalog and the mapping. | VF-5, MP-1 to MP-6 |
| S14 | Build the staging tree. | AT-2 to AT-4, RF-50 |
| S15 | Verify the staged tree. | AT-5, RF-51 |
| S16 | Journal, swap, clean up. | AT-6 to AT-9 |

A compact form of the same algorithm:

```text
migrate_unified(root, evidence, scope):
    S1  lock root; require no pending commit; replay the journal; load the file store
    S2  H := historical snapshots; C := closure(scope, H); check the evidence document
        if C is empty: return without changing the state or mapping
    S3  order := topological order of C; next := copy of the state; map := stored mapping or empty
    for old in order:                                  # S4 to S13
        p := H[old]; preflight(p)
        imports := convert_imports(p, version_map(next, map), evidence)
        tables := checked carried tables and remapped interfaces
        functions := convert functions, callees first
        tables := stamp(tables, membership(tables, imports, p.selection))
        tables := derive obligations(tables)
        calls := sorted keys of derived obligations
        check stored name, VersionHash, import pins and calls when present
        tables := with recorded verify(next, tables)
        reuse current runs only on exact evidence and content agreement
        check complete mapping including row keys when present
        stage verified publication by name in next, rejecting distinct outputs
        record old, identities, import pins, calls and row keys in map
    S14 stage root/migration-staging with the package tree, next and map
    S15 verify the staged tree
    S16 journal; swap; clean up
```

## 11. Open owner decisions

Each row is a gate: without the decision the algorithm refuses the affected packages by the refusal named, and the algorithm itself is complete. D-7 and D-8 are recorded for completeness and refuse nothing.

| No. | Decision | State at the baseline | Refusal |
|---|---|---|---|
| D-1 | **Edition enablement** (C-6, O-2, O-4). Which editions the unified profile is enabled for. | Only `2.5.8.1.1` is enabled. Every V15 package of another edition and every V16 package (`2.5.9.1.1`) is refused. Because a run aborts at the first refusal, an importer of such a provider is not converted in the same run, and without its provider it has no version mapping. | RF-13 for the provider, RF-17 for an importer scoped without it |
| D-2 | **AST coverage and unified lowering** (O-1; P005–P018, P037, P038). Which construct families the canonical AST admits and the unified lowering derives from. | A body that uses a family outside the implemented coverage refuses its package. A body that projects but cannot be lowered or verified fails verification. The primitive-call family is specified by the owner decision of 2026-12-15 (profile specification 5.11, BD-9); its projection is the item 122 integration, and until it lands a primitive wrapper still refuses with RF-32. | RF-32, RF-48 |
| D-3 | **Legacy structure family** (O-3). How a package of an edition without exact structure admission owns structure rows, and how legacy rows project into exact rows. | A package with legacy-family structure rows is refused. Together with D-1 this covers every package that owns structures at the baseline. | RF-24 |
| D-4 | **ABI proof** (A073 step 2, P111). The witness that the historical lowering of an ABI used its C convention, so that `callingConvention: C` is lossless. | The primitive writes `C` unconditionally; this specification gates it. Without an evidence record every foreign function refuses its package. | RF-30 |
| D-5 | **Embedded literal pins**. Whether the toolchain keeps matching historical identities against literals, or is re-pinned through the mapping or keyed by content. | Literals found at the baseline: archived builtin Snapshot IDs and SIMD `ImplHash` values in lib.rs, the `(name, label, Snapshot ID)` table in `dependencies_for_manifest`, `TRUSTED_CATALOGS` and `legacy_builtin_implementations` in `syscall_contracts.rs`, the `(name, label)` whitelist in `supports_legacy_system_dependency`, and the implementation digests in `restore_archived_syscall_copy`. A converted identity matches none of them. | RF-15 |
| D-6 | **Cross-edition system packages** (O-10). The rule that replaces the label-keyed exception of ADR-061 for content-addressed versions. | An importer whose provider has another edition is refused. | RF-18 |
| D-7 | **Historical source text** (U-FN-6). Whether a readable copy of the historical source of a converted function is kept beside the unified package. | The unified row stores generated canonical text with parameter and variable names preserved. The migration does not copy the original formatted source into that row; the historical snapshot keeps it and the mapping points to the row. No transformation depends on the decision. | none |
| D-8 | **Label space** (P109, P115). Whether converted packages keep their historical labels. | Settled by construction in 6.5: no label, the label in the mapping, historical labels stay reserved. The owner may confirm or reopen it. | none |
| D-10 | **Record size** (O-9). Whether the 1 MiB record limit stays. | A converted record over the limit refuses its package. | RF-47 |

At the baseline the combined effect of D-1, D-3 and D-6 is that the first packages able to migrate are those of edition `2.5.8.1.1` that own no structure rows, whose dependency closure stays in enabled editions and that carry no literal-pinned identity. The shipped system packages are outside that set; migrating them is the object of plan item 122 and of the decisions above, not of this algorithm.

## 12. Increments

The algorithm extends the mechanism of the precedent: an offline conversion entry point beside `upgrade::migrate`, reached through one more mode flag, which composes the library primitives and reuses the topological loop, the identity re-derivation loop and the staged swap of upgrade.rs. The primitives of P109 to P111 exist at the baseline as `migrate_v17_imports` and `migrate_foreign_body`; FG-4, the V15 materialization path and their production wiring complete those items.

The mode flag carries no number. The precedent's numbers 6 to 11 are state-format versions, not profile versions, and the unified profile has no number or name (I-1, I-2); `v18` was examined and rejected as a profile name (profile specification 2.6). The offline converter uses `--migrate-unified-copy`.

| Increment | Scope | Plan items | Readiness criteria |
|---|---|---|---|
| 1. Projection and mapping | S1 to S11 as a pure transformation with a report, without the journal because nothing is swapped: scope, order, preflight, `IMPORTS`, foreign conversion with the ABI gate, V15 materialization, body projection, identity re-derivation, stamp, membership, derived calls and the mapping. No publication: the flag writes nothing outside a scratch directory that it removes. | P109 to P116 | Every historical fixture package either converts twice to byte-identical tables, identities and mapping, or is refused with one primary refusal code and a byte-identical diagnostic. The identity re-derivation reproduces the fixed `BodyHash` and `ImplHash` vectors of P017 on the projected fixtures. Every converted object traces to its historical row through the mapping. The digests of all historical fixture files are equal before and after. Every refusal of section 6.2 in range RF-06 to RF-47 has a test asserting that nothing was written. |
| 2. Verification, publication and regression | S12 to S16: formal re-verification, admission as an imported package, staging, staged verification, journal, swap, rollback, roll-forward and idempotent repetition. | P117 to P121 | P117: no historical obligation, run or certificate reaches a converted package, and every status comes from a run of the migration. P118: every mandatory obligation of every published package is `VERIFIED`; a single failure publishes nothing. P119: the process is killed at every phase of Figure 2 and the reopened directory is one complete generation, for every phase. P120: two environments produce equal results under DT-4 for every package. P121: V15, V16 and V17 replay with their original hashes, labels and recorded runs, unchanged by the presence of converted publications. |

Neither increment changes a production path until both are complete: the flag is the only entry point, and a partial subset of the migration is not used to publish, in line with the rule that a partial subset of the profile is not enabled.

## 13. Alternatives considered

| Option | Description | Assessment |
|---|---|---|
| Convert in place | Rewrite each historical snapshot into its unified form and drop the historical one | Rejected. It violates INV-1, breaks historical replay (P121) and makes the conversion irreversible under content addressing. |
| Partial results | Publish the packages that convert and record the refused ones | Rejected. It conflicts with P119 and leaves an operator to reason about a half-migrated closure. The scope (SC-2) gives the same progress with an all-or-nothing run. |
| Carry the historical label | Keep `selection.binding_version` on the converted publication | Rejected. The label would collide with the historical snapshot that stays in the catalog (6.5). |
| Keep uncommitted workspaces out | Refuse a state with uncommitted workspaces, as the precedent does | Not needed. Workspaces are not converted (SC-4), and a converted publication without a label cannot collide with a later historical publication. |
| Literal-keyed body rewrites | Reuse the precedent's rewrites that restore archived bodies by literal implementation identity | Rejected. A rewrite selected by a literal identity is a repair of historical data, not a projection; the profile migration refuses such packages until D-5 is decided (PF-5, BD-2). |
| Regenerate historical packages | Re-save historical packages through the current save path, as the precedent does | Rejected. Only a byte copy proves INV-1; a re-save could change bytes and would have to be justified per package. |
| Copy only converted packages | Add converted package directories in place and swap the state file alone | Rejected. Several directory renames cannot be made atomic with the state rename without a journal over the whole tree, and a complete staged tree is verified once before the swap (AT-5). |
| Reproducible run timestamps | Supply a fixed `checked_at` to reproduce exact run bytes | Rejected. Preserve actual times and use DT-4 for comparisons. |
| Smoke build of one snapshot | Keep the precedent's native smoke build of one executable snapshot | Not retained. Every converted package passes the mandatory verification gate instead; a build of converted packages belongs to the bootstrap regression of P122. |

## 14. Validation history

### Current implementation

The [offline converter](../src/server/migration.rs) and
[server regression suite](../src/server/migration/tests.rs) exercise
interface remapping, evidence consumption, recorded verification,
private staging and replacement. The solver-backed test
`migration_records_a_proved_call_and_refuses_a_counterexample` requires
Boogie and Z3. These tests are conformance exercises under ADR-079.

### Original design baseline

Performed:

- ADR-073, ADR-074, ADR-075, the migration statements of ADR-061 and ADR-069, plan items 107 to 122, the profile specification (sections 2 to 9) and the AST design were read at 15f78aea.
- The cited code was read at 15f78aea: `upgrade.rs` in full, `Server::migrate`, `snapshot_id`, `package_path`, `check_binding_version`, `check_version_hash_integrity`, `import_snapshot`, `recover`, `dependencies_for_manifest`, the archived literals of `lib.rs`, `stamp_unified_selection`, `put_unified_function`, `materialize_imports`, `Selection`, `migrate_v17_imports`, `migrate_foreign_body`, the C import types, `WireProfile`, the withdrawn experimental whole-package digest, the table and record limits, the identity primitives, `SelectedManifest`, `selected_manifest_from_graph`, `publication_selection`, `check_revision`, `check_import`, `record_projection` and `run_row`.
- The label statement of 6.5 was checked against `check_binding_version` and `package_path`; the non-determinism statement of DT-2 against `record_projection`, `run_row` and `toolchain`.
- The four Mermaid diagrams were parsed and rendered to SVG and PNG with Mermaid 12.4.1 through the Mermaid CLI of the local npm cache and a headless Chromium shell. The renders were not inspected visually.
- Section 9 was reconciled with the implemented mapping record at 2567d472 (`migration.rs`: `convert_package`, `convert_functions`, `convert_local_source_body`, `convert_foreign_declaration`, `build_staging`): the member names, the per-record listing of collapses, the two shapes of an import record, the one-record-per-row `bindings` list and the conversion order of `packages`.
- The 2026-12-15 amendment (BD-9, RF-32, VF-4, RF-48, D-2) was written from the code at 0975fccd: the shipped `builtin` bodies and signatures (`packages/builtin/functions.json`, `function_signatures.json`), their four `body_conformance` obligations with `ASSUMED` runs, the RF-32 refusal and its diagnostic in `migration.rs` (`unadmitted`, `convert_local_source_body`) and `migration/tests.rs` (`the_shipped_builtin_refuses_at_its_primitive_surface`), the obligation derivation in `obligations.rs` (`call_compatibility` only), the S12 refusal in `migration.rs`, and the registration and wrapper layers of `primitive_contracts.rs` and `syscall_contracts.rs`. The rule text of BD-9 agrees with profile specification 5.11.

Not performed:

- No code of the algorithm exists; its feasibility was assessed by reading, not by building.
- The inventory of item 107 was not available; the entity list of section 5 was not reconciled with it.
- The mapping format, the evidence document, the journal file names and the flag name are proposals; no owner has reviewed them.
- No rendering on GitHub was checked.
- No historical package was converted; no count of packages blocked by each gate of section 11 was measured. The statement at the end of section 11 follows from the editions and structure families of the baseline, not from a run.
- BD-9 was unimplemented at the baseline. At 0975fccd the conversion still refuses the four `builtin` wrappers with the RF-32 diagnostic, and `migration/tests.rs` (`the_shipped_builtin_refuses_at_its_primitive_surface`) pins that refusal. The rule becomes observable when the item 122 integration lands.

## Sources

- [ADR-073 — Unified imports, target-reachable package dependencies and foreign calling conventions](073-unified-imports-and-foreign-calling-conventions.md)
- [ADR-074 — Canonical AST body identity and advisory duplicate discovery](074-bodyhash-and-duplicate-discovery.md)
- [ADR-075 — Content-addressed binding versions](075-content-addressed-binding-versions.md)
- [ADR-061 — Select package dependencies by exact binding version](061-exact-package-dependency-versions.md)
- [ADR-069 — Package verification run history](069-package-verification-run-history.md)
- [ADR-073/074/075 implementation design — the unified SPG profile](implementation-073-075-unified-profile.md)
- [ADR-073/074/075 implementation design — canonical semantic AST](implementation-073-075-ast.md)
- [RT-27 — SPG repository storage format requirements](../../research/toolchain-and-collaboration/RT-27/RT-27-SPG-REPOSITORY-STORAGE-FORMAT-REQUIREMENTS.md), R-STORE-004
- [Implementation plan](../../plan-adr.md), items 107 to 122
- Code at the baseline: [upgrade.rs](../src/server/upgrade.rs), [server lib.rs](../src/server/lib.rs), [server main.rs](../src/server/main.rs), [changes.rs](../src/server/changes.rs), [publication.rs](../src/server/publication.rs), [verification_runs.rs](../src/server/verification_runs.rs), [syscall_contracts.rs](../src/server/syscall_contracts.rs), [unified_imports.rs](../src/library/unified_imports.rs), [c_abi.rs](../src/library/c_abi.rs), [record.rs](../src/library/record.rs), [spg.rs](../src/library/spg.rs), [language_version.rs](../src/library/language_version.rs), [semantic_identity.rs](../src/library/semantic_identity.rs), [selected_manifest.rs](../src/library/selected_manifest.rs), [graph_membership.rs](../src/library/graph_membership.rs)
