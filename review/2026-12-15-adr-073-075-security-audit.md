# LLMLang security and integrity audit — ADR-073/074/075 implementation · 15 December 2026

**Verdict (plan item 142).** No P1 finding. At [`9e34bcd4`](https://github.com/aivibeflow/LLMLang/commit/9e34bcd4a0d81f0b3a10288c24fe7ed1f6df604b) no caller-reachable path was found that turns package data into code execution on the daemon outside the explicit process-case opt-in, publishes or links unverified or substituted content, or mutates a published object through a tool. Ten P2 findings and thirteen remarks remain open for item 143. The status of item 142 is therefore PARTIAL, not DONE: the acceptance criterion "no significant security or integrity findings remain open" is not met until P2-1 to P2-10 are addressed or explicitly accepted.

This document is an independent review with bounded observations (AGENTS.md: "independent review", "bounded experimental observation"). It does not adopt a language semantics or a research decision. The accepted ADRs govern within their scopes; where the implementation differs from an accepted amendment, the difference is recorded as a finding, not as a decision.

## 1. Scope, revision and evidence

| Field | Value |
| --- | --- |
| Revision under review | `9e34bcd4a0d81f0b3a10288c24fe7ed1f6df604b` (branch `implement/adr-073-075-audit-sec`, pinned before the audit; the report and the plan row are the only changes on top of it) |
| Date | 2026-12-15 (audit started 2026-12-14T22:02Z) |
| Auditor | independent security auditor (row 142); three parallel read-only deep readers (native artifact and process surface, migration integrity, verification admission) whose findings were re-read at the cited lines before being recorded here |
| Decisions used as the normative baseline | [ADR-014](../draft/adr/014-git-semantic-merge.md), [ADR-020](../draft/adr/020-immutable-objects-and-implhash-calls.md), [ADR-073](../draft/adr/073-unified-imports-and-foreign-calling-conventions.md), [ADR-074](../draft/adr/074-bodyhash-and-duplicate-discovery.md), [ADR-075](../draft/adr/075-content-addressed-binding-versions.md) (including the 2026-12-14 amendment), [ADR-079](../draft/adr/079-release-only-package-migration.md), [ADR-031](../draft/adr/031-llmlang-server-mcp-package-authoring.md) (single-principal MVP authorization), the [unified profile specification](../draft/adr/implementation-073-075-unified-profile.md) (fail-closed rules R, I, T, U, V, PC) |
| Threat model reference | [RT-16 threat model](../research/security/RT-16/RT-16-THREAT-MODEL-01.md) (background; the audit derives its own boundary from the code) |

### 1.1 Trust model derived from the code

The audit uses the boundary the implementation actually enforces:

- **Caller-controlled (inside the boundary):** every MCP tool argument (`create_package`, `apply_change_set`, `verify_workspace`, `commit_workspace`, `import_package` including its filesystem path, `build_package`, `inspect_spg`, `find_functions_by_parameter_types`, `resources/read`); the contents of an imported package directory; the migration evidence document and scope list.
- **Single principal:** all callers share one bearer token (ADR-031 MVP). Cross-client isolation is therefore out of scope; "authorization" is checked as *does any surface exceed what the single principal may do*, and *is every disclosure limited to what the tool documents*.
- **Trust root:** the state directory — created `0700`, mode-checked, `flock`-ed ([lib.rs:445–463](../draft/src/server/lib.rs)); its files (`state.json` or `state.sqlite3`, `packages/`, `artifacts/`, `proof-cache/`, `endpoint`, migration journal) are trusted once written.
- **Environment trust:** `PATH`, `LIBRARY_PATH`, `LLMLANG_MCP_TOKEN`, tool variables (`Z3`, `LLMLANG_CERTIFICATE_*`) and the toolchain binaries.

```mermaid
flowchart LR
    subgraph caller["Caller-controlled inputs (single bearer principal)"]
        MCP["MCP tools/call<br/>create · apply · verify · commit · import · build"]
        PKG["import_package path<br/>package directory and package.json"]
        EV["--migration-evidence<br/>--migration-scope"]
    end
    subgraph daemon["llmlang-server daemon (owner UID)"]
        AUTH["HTTP boundary<br/>bearer · Origin reject · inspector cookie"]
        ADMIT["Admission<br/>record codec · identities · graph · publication gate"]
        CATALOG["Catalog (state.json / sqlite)"]
        IDX["BodyHash duplicate index<br/>derived, in memory"]
        VER["Verification<br/>Z3 · Boogie · certificates · proof cache"]
        NAT["Native build<br/>rustc · cc · ar · ld · artifact discovery"]
        PROC["Process cases<br/>run the candidate binary (opt-in)"]
        MIG["Migration<br/>staging · journal · swap · replay"]
    end
    subgraph statedir["State directory (trust root, 0700)"]
        PKGS["packages/name/snapshot-id"]
        ART["artifacts/"]
        PC["proof-cache/"]
        EP["endpoint (raw token, 0600)"]
        J["migration-journal.json<br/>migration-staging/"]
    end
    subgraph env["Environment trust"]
        TOOLS["z3 · Boogie · cvc5 · carcara"]
        LIBS["LIBRARY_PATH · cc -print-file-name · xcrun SDK"]
    end
    MCP --> AUTH --> ADMIT
    PKG --> ADMIT
    EV --> MIG
    ADMIT --> CATALOG
    ADMIT --> IDX
    ADMIT --> VER --> PC
    ADMIT --> NAT --> TOOLS
    NAT --> LIBS
    NAT --> ART
    ADMIT --> PROC
    MIG --> J
    MIG --> CATALOG
    CATALOG --> PKGS
    CATALOG -. "served without re-validation at open (P2-4)" .-> ADMIT
    AUTH -. "publishes token file" .-> EP
```

*Figure 1. Trust boundaries of the audited daemon. Solid arrows are data or control flow that the audit followed; the dotted arrows are the two places where the trust root is relied on without an independent check (P2-4, R3). The diagram is a model derived from reading the code, not a measurement.*

### 1.2 Methodology: what was checked by reading, what by test

| Method | Coverage |
| --- | --- |
| Reading (auditor) | Whole non-test server core: `lib.rs` 78–4281 (tools, authorization, dependency resolution, commit, import, recovery, resources, atomic file helpers), `http.rs`, `main.rs` (adapter, tool list, CLI), `state_storage.rs`, `inspection.rs`, `unified_native.rs`, `primitive_contracts.rs` (first 260 lines), `syscall_contracts.rs` (catalog trust), `process_contract.rs` (execution), `proof_certificates.rs`, `proof_receipts.rs`, `proof_derivations.rs`, `z3_solver.rs` (tool resolution); library: `semantic_identity.rs`, `unified_imports.rs` (1–420), `record.rs` (codec, canonical JSON, snapshot ID, profile dispatch, record validation), `spg.rs` (save, load, frame and index checks, `load_record` cache path), `graph.rs` (admission, references, `ast_pins`), `native_candidates.rs` (eligibility and provider constraints), `c_abi.rs` (provider, symbol and export validators), `selected_manifest.rs` (VersionHash framing), `canonical_ast.rs` (codec entry points and `primitive_call` validation); `changes.rs` (operations, unified import authoring, `apply`, `check_identities`) |
| Reading (delegated, re-verified) | Migration: `migration.rs`, `migration/tests.rs`, `upgrade.rs` (every RF, SC, SB and AT rule mapped to code). Native artifact and process surface: `c_abi.rs`, the compile and emission parts of `native.rs`, `bootstrap.rs`, `native/pinned_heavy_loop.rs`. Verification admission: `publication.rs`, `graph_validation.rs`, `provider_admission.rs`, `verification_runs.rs`, `boogie_verify.rs`, `boogie_process.rs`, `cache_stats.rs`. Every delegated finding recorded below was re-read by the auditor at the cited lines; one delegated claim (no cross-process lock on the state directory) was discarded after re-reading `StateDirectoryLock` (lib.rs:355–363, 457–463) |
| Test (executed at the pinned revision) | See the table below. Tests confirm that the fail-closed behaviours the audit relies on hold at this revision; they do not establish the absence of other paths |
| Not executed | Z3/Boogie-dependent suites (10 tests ignored by their own markers), the Python MCP transport end-to-end suite (`draft/build/server/tests/mcp_transport_e2e.py`, read only), macOS paths, concurrency stress beyond the existing atomic-publication test, fuzzing |

Commands run (Linux x86-64, `rustc 1.95.0`, `cargo 1.95.0`, fresh target directories outside the worktree):

| Command | Result |
| --- | --- |
| `cargo test --locked --manifest-path draft/build/library/Cargo.toml` | 297 passed, 0 failed (226 + 22 + 11 + 34 + 4 test binaries) |
| `cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified body_index imported_ concurrent_ recovers rejects_shared_state historical_publication builtin_access private_pinned forged_layout author_and_publish` | 73 passed, 0 failed, 4 ignored |
| `cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- migration:: verification_runs:: graph_validation:: proof_ provider_admission:: publication::` | 97 passed, 0 failed, 4 ignored |
| `cargo test --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server -- http:: tests::` | 15 passed, 0 failed |

The two server library runs overlap in three tests; 167 distinct server library tests passed and 10 distinct tests were ignored (all marked "requires Z3" or "requires the pinned Boogie and Z3 toolchain").

## 2. Findings

Severity used in this report:

- **P1** — an exploitable break of a stated property reachable from caller-controlled input inside the boundary of section 1.1: package data becomes code execution on the daemon outside the process-case opt-in; unverified or substituted content is published or linked; a published object is mutated through a tool.
- **P2** — a real weakness that is currently mitigated by the trust boundary (owner-only state directory, single principal), a fail-closed gap with availability impact, or a missing defense-in-depth control.
- **Remark** — an observation with no security consequence found.

### 2.1 Summary

| ID | Finding | Area | State |
| --- | --- | --- | --- |
| P2-1 | Migration journal replay runs before the state-directory lock | Migration | Open |
| P2-2 | Migration roll-forward trusts the staging tree without re-verification; the journal carries no staging digest | Migration | Open |
| P2-3 | The ADR-075 amendment "one active version and one current snapshot per package" is not enforced; an admitted import can make an existing provider version ambiguous | Resolution | Open |
| P2-4 | The catalog is not re-validated against its identity keys when the state opens | Immutability | Open |
| P2-5 | `package.json` is read without a size bound at import | Availability | Open |
| P2-6 | The `primitive_call` reference is checked by spelling only; PC-4 to PC-12 are not implemented (fail-closed today by blanket graph rejection) | Identity | Open |
| P2-7 | Process cases execute candidate code with the daemon's privileges and minimal isolation | Execution | Open (documented boundary) |
| P2-8 | No directory `fsync` after atomic renames in publication, state persistence and the migration swap | Durability | Open |
| P2-9 | An identical-content republish or import changes the alias selection of an existing catalog entry in place | Immutability | Open |
| P2-10 | The native-library name is used for filesystem reads and a compiler query before it is validated | Native resolution | Open (contained) |

### 2.2 P2-1 — Migration journal replay runs before the state-directory lock

**Evidence.** `Server::migrate_unified_copy` calls `migration::replay_journal(state_dir)?` at [lib.rs:418](../draft/src/server/lib.rs) and only then `Self::open_state(state_dir, StateStore::Json)?` (line 423), which is where the exclusive directory lock is taken (lines 457–463). The doc comment (lines 385–396) states that the conversion "takes the exclusive directory lock". `replay_journal` ([migration.rs:2160–2185](../draft/src/server/migration.rs)) decides only from the directory content: journal present and `packages.previous` absent → `remove_dir_all(staging)` and remove the journal; `packages.previous` present → roll-forward and `remove_dir_all(packages.previous)`.

**Consequence.** Two concurrent `--migrate-unified-copy` invocations on one directory are not excluded. If the second process replays while the first is between writing the journal (`journal_and_swap`, migration.rs:2105) and renaming `packages` to `packages.previous` (line 2115), the second process deletes the first run's verified staging tree and its journal. The first run continues: the rename succeeds, `swap_staged_tree` skips every missing staged artifact (`if staged_packages.exists()`, lines 2138–2151), and `fs::remove_dir_all(&previous)` (line 2126) deletes the historical package tree. The copy is left without `packages/` and with the old `state.json`; the next `open_state` recreates an empty `packages/` (lib.rs:481). Preconditions are an operator running two migrations on one offline copy, so this is not exploitable by an MCP caller; the result is loss of the published package tree of the copy, which the lock was meant to exclude.

**Recommendation.** Take the directory lock before the replay (share one `lock_state_directory` helper between `migrate_unified_copy` and `open_state`), and keep the AT-11 refusal for the daemon `open` path.

### 2.3 P2-2 — Roll-forward trusts staging without re-verification

**Evidence.** S15 (`verify_staging`, [migration.rs:1914–2011](../draft/src/server/migration.rs)) verifies the staged tree before the journal is written. The journal document holds only `kind`, `staging` and the constant `artifacts` list (lines 2105–2112); no digest binds it to the staged content. On replay with `packages.previous` present, `swap_staged_tree` moves `migration-staging/packages`, `state.json` and the mapping file into the live root (lines 2172–2176) without re-running S15 or any identity re-derivation. The `artifacts` member is not validated on replay (only `kind` and `staging` are compared, lines 2167–2171); this is harmless because every path is a constant.

**Consequence.** Anything that modifies `migration-staging/` between a crash and the replay — another process of the same user, a backup or sync tool, an operator — is rolled forward into the live catalog unverified. The writer of the staging is trusted twice: once at S15 and once at replay. Inside the owner-only directory this is defense-in-depth.

**Recommendation.** Write a digest of the staged tree into the journal after S15 and require it on roll-forward (or simply re-run `verify_staging` before the roll-forward swap); validate `artifacts` against the constant list.

### 2.4 P2-3 — Single-active-snapshot amendment not enforced

**Evidence.** ADR-075, amended 2026-12-14: "At any instant, an `llmlang-server` instance has at most one active version and one current immutable snapshot for each exact LLMLang package name … Activating another snapshot, even at unchanged `VersionHash`, requires explicit replacement." The implementation retains every snapshot: `commit_workspace` and `import_snapshot` insert under the Snapshot ID ([lib.rs:3113–3142, 3371–3420](../draft/src/server/lib.rs)); the only cross-snapshot check is `check_version_hash_integrity` (lines 3317–3340), which compares selected manifests and therefore admits two snapshots of one `(package, VersionHash)` that differ in `IMPORTS.version` or verification history. The test `unified_publish_retains_every_snapshot_of_one_package_version` (line 6277) pins this retention. The resolver `resolve_unified_scope` (lines 883–916) collects every catalog snapshot whose `VersionHash` equals the pin and fails with `ambiguous unified package import` when there is more than one.

**Consequence.** An import — or a publication — of a second snapshot under an existing `(package, VersionHash)` makes every consumer that pins that version fail resolution. The failure is fail-closed (no wrong provider is selected), but an admitted import can deny the dependency graph of unrelated consumers without the explicit replacement step the amendment requires, and the superseded snapshot is not removed from the catalog. No RFC or plan text records this as an accepted deviation.

**Recommendation.** Implement the amendment: when a candidate carries an existing `(package, VersionHash)`, require the expected current Snapshot ID, validate the candidate in place of its predecessor, then atomically replace the catalog entry and remove the superseded package directory; until then, reject such an import with a conflict instead of retaining the pair.

### 2.5 P2-4 — Catalog is not re-validated at open

**Evidence.** `open_state` ([lib.rs:444–506](../draft/src/server/lib.rs)) loads the catalog through `storage.state()`, runs `check_state_layout` and `check_current_state` (table layouts, editions, registry digest, unresolved historical pins) and rebuilds the body index. The body index re-derives `ImplHash` and `BodyHash` of unified function rows (`index_unified_program`, lines 3429–3441), so a tampered unified function row is refused at open. Nothing else is re-derived: the Snapshot ID of each catalog key (`unified_snapshot_id`, [record.rs:985–1010](../draft/src/library/record.rs)), VersionHashes, and the contract, interface, rule, signature and structure identities. `validate` and `check_identities` re-derive identities for the local package only ([lib.rs:1131](../draft/src/server/lib.rs), [changes.rs:2710–2815](../draft/src/server/changes.rs)); dependency rows are merged by key without re-derivation (`combined_package`, lib.rs:1065–1121).

**Consequence.** ADR-020's "a published object retains its content under its identity" is enforced against MCP callers (no tool mutates a snapshot; section 3.2) but not against a modified `state.json` or SQLite payload. The content-addressing property is checked only at admission, and the catalog is served on trust afterwards. Within the documented boundary this is defense-in-depth; it matters for backup restores, hand edits and sync tools.

**Recommendation.** At open and in `recover`, recompute the Snapshot ID of every catalog entry and compare it with the key, re-run `check_version_hash_integrity` over the catalog, and re-run `check_semantic_record` for unified rows; refuse to open with a diagnostic naming the snapshot.

### 2.6 P2-5 — Unbounded read of `package.json`

**Evidence.** `load_snapshot` reads `<path>/package.json` through `read_json` ([lib.rs:3342–3364, 4111–4117](../draft/src/server/lib.rs)): a `BufReader` feeding `serde_json::from_reader` with no byte limit. The SPG loader bounds `manifest.json` and every index at 16 MiB ([spg.rs:129, 927–936](../draft/src/library/spg.rs)) and each record at 1 MiB (line 82). The path of `import_package` is supplied by the caller (lib.rs:571–574).

**Consequence.** A package directory with an enormous or sparse `package.json` (for example a multi-gigabyte string value) is buffered by the parser before any validation runs, exhausting the memory of the single-threaded daemon. Denial of service only; no disclosure.

**Recommendation.** Read `package.json` through a bounded reader (the existing `read_metadata` limit, or 64 KiB) before parsing.

### 2.7 P2-6 — `primitive_call` reference is spelling-checked only

**Evidence.** `check_primitive_reference` accepts `sha256:` followed by 64 hexadecimal digits ([canonical_ast.rs:7042–7047](../draft/src/library/canonical_ast.rs)); `expr_type` admits float, Boolean and unit results (lines 4153–4173). No Rust code computes the `PrimitiveContractHash` of specification section 5.11. Unified graph admission rejects every `primitive_call` and `callback_call` node ([graph.rs:1581–1585](../draft/src/library/graph.rs)), so a unified package that carries the node cannot be validated, built or verified. The owner decision of 2026-12-15 admits the family; the specification rules PC-4 (reference re-derived from the reader's registration), PC-5 (registration matches the row), PC-6 (owner package `builtin`) and PC-8 to PC-12 (typed outcomes, wrapper shape) have no implementation.

**Consequence.** Today the gap is fail-closed. The record codec (`encode_body`) already accepts the node, so any consumer of `llmlang_spg::load` outside the server admits a forged reference into a `BodyHash`. When admission is wired, a reference that is not re-derived against the toolchain's registration becomes an identity-forgery surface: a body could name a primitive contract that no registration backs, and the `ImplHash`, `VersionHash` and Snapshot ID would all commit to it.

**Recommendation.** Implement PC-4 to PC-12 in `check_semantic_record` and graph admission before the family is enabled; add the reference vectors (item 017); add a negative test that a `primitive_call` with an unregistered reference fails `Graph::from_package` with a diagnostic that names PC-4.

### 2.8 P2-7 — Process cases run candidate code with daemon privileges

**Evidence.** `observe` ([process_contract.rs:288–347](../draft/src/server/process_contract.rs)) runs the built artifact with `env_clear()`, a private working directory, controlled standard streams, `RLIMIT_FSIZE` of 1 MiB, `setsid`, a 5-second deadline and `SIGKILL` of the process group. There is no filesystem or network restriction, no separate UID, no `no_new_privs`, seccomp or Landlock rule, and no CPU, address-space or process-count limit. Execution is gated by `run_process_cases: true` ([lib.rs:2979](../draft/src/server/lib.rs)); without the flag the verify result is `PROCESS_CASES_PENDING` with the message "process cases require explicit permission to execute the candidate" (lines 2999–3007).

**Consequence.** The opt-in executes code compiled from the candidate, which can reach implementations of imported providers, as the daemon's user. That code can read `<state-dir>/endpoint` (raw bearer token, [http.rs:173–213](../draft/src/server/http.rs)) and the catalog. Under the single-principal model this is equivalent to the owner running a program. It becomes a privilege boundary as soon as a second principal or an untrusted provider exists, and the tool description does not state the boundary.

**Recommendation.** Document the boundary in the `verify_workspace` tool description; run process cases under a sandbox (Landlock with `no_new_privs` and a seccomp filter, or a user namespace), with CPU, address-space and process-count limits, and make the state directory unreadable to the child (separate UID or an open file descriptor only).

### 2.9 P2-8 — No directory `fsync` after atomic renames

**Evidence.** `write_atomic` ([lib.rs:4130–4147](../draft/src/server/lib.rs)) calls `sync_all` on the temporary file and then renames it without syncing the parent directory; `publish_new` (lines 4149–4172), `Storage::save_state`, `Storage::clear_pending` ([state_storage.rs:61–117](../draft/src/server/state_storage.rs)) and the migration swap ([migration.rs:2099–2152](../draft/src/server/migration.rs)) have the same shape. Process crashes are covered by the commit journal (`recover`, lib.rs:3713–3740) and the migration journal.

**Consequence.** A power loss can persist a later rename while losing an earlier one. Examples: `pending.json` removal durable but the `state.json` rename lost — the catalog lacks the published snapshot while `packages/<id>` exists (a unified republish self-heals through the reuse branch; a historical label fails permanently with "package destination already exists"); in migration, `packages → packages.previous` durable while the journal is lost — `open_state` recreates an empty `packages/` next to the old `state.json`. Durability only; no path to forged content was found.

**Recommendation.** Sync the parent directory after each rename in `write_atomic`, `publish_new` and the migration swap sequence.

### 2.10 P2-9 — Identical-content republish relabels a catalog entry in place

**Evidence.** For unified programs `snapshot_id` hashes the package name, the manifest and the 17 tables ([lib.rs:4101–4109](../draft/src/server/lib.rs), [record.rs:985–1010](../draft/src/library/record.rs)); `selection.binding_version` (the alias label) and `selection.publication_projection` are outside it. In the reuse branch of `commit_workspace` (lib.rs:3154–3170) and in `import_snapshot` (line 3410) the catalog entry under the existing Snapshot ID is replaced by the workspace or imported program, so its `selection` becomes the caller's. The on-disk `package.json`, which stores the previous selection (lib.rs:3183–3190), is not rewritten.

**Consequence.** The `(name, label)` pair that the historical label resolver matches on (`dependency`, lib.rs:734–744) changes for an already-published Snapshot ID without a new identity, and the catalog and `package.json` disagree on the label. `check_binding_version` (lib.rs:3275–3302) keeps labels unique across snapshots, so no redirect of an existing resolution was found; the effect is alias drift and inconsistent metadata on a published entry.

**Recommendation.** Refuse a reuse whose `selection` differs from the catalog entry, or rewrite `package.json` atomically in the reuse branch; including `selection` in the Snapshot ID would need an owner decision.

### 2.11 P2-10 — Native-library name used before validation

**Evidence.** `validate_imports` requires only a nonempty `library` ([unified_imports.rs:107–125](../draft/src/library/unified_imports.rs)); the no-whitespace rule and the `safe_name` check exist only in the authoring operation ([changes.rs:383–391](../draft/src/server/changes.rs)), so a package read from disk may carry a library name with `/`, `..` or any other character. `resolve_foreign_declaration` runs `discover_artifacts(state_root, target, &slot.library)` ([unified_native.rs:107](../draft/src/server/unified_native.rs)) before `eligible_candidates` applies the provider rule. Discovery builds `lib{library}.a` and `lib{library}.so` (lines 197–203), joins them under `native-libraries/<os>-<arch>/`, under every absolute `LIBRARY_PATH` entry and under the SDK directory, passes the first to `cc -print-file-name=…` (lines 227–231) and reads every existing candidate in full to hash it (lines 244–263, 275–283). The staged-provider rule (`[A-Za-z0-9_+.-]`, no separator) and the system rule (`[A-Za-z0-9_]`, macOS only) are applied only to candidates ([native_candidates.rs:227–256](../draft/src/library/native_candidates.rs), [c_abi.rs:144–165](../draft/src/library/c_abi.rs)).

**Consequence.** Contained. A name with separators resolves to an existing file only when a literal `lib…` directory prefix exists under one of the search directories, so reads outside them are practically unreachable; the compiler receives one argv element with a fixed `-print-file-name=` prefix and cannot form another flag; the content that is read is only hashed, and a name that fails the provider rule yields an empty eligible set and `BuildFailed` (unified_native.rs:108–112), so nothing unvalidated is linked or reported. The defect is one of ordering: untrusted package data reaches filesystem reads and a compiler query before its validator runs.

**Recommendation.** Validate the library name with the provider rule at the start of `resolve_foreign_declaration` (or in `validate_imports` for the four native-library types on the read path), before discovery.

### 2.12 Remarks

| ID | Observation | Evidence |
| --- | --- | --- |
| R1 | The proof-receipt and run-provenance integrity digests are unkeyed: `digest([key, proof])` detects corruption, not forgery; a forged `VERIFIED` receipt is excluded only by the `0700` state directory. Certificate replay is sound — every cached certificate is re-checked by `carcara` against the freshly written query. | [proof_receipts.rs:36–41](../draft/src/server/proof_receipts.rs); [proof_certificates.rs:133–138, 159–168](../draft/src/server/proof_certificates.rs); verification_runs.rs:233–243 |
| R2 | Only the state directory itself is mode-checked; ancestors are not. A state directory inside a non-sticky world-writable parent can be swapped by another user. | lib.rs:444–456 |
| R3 | The bearer token has no minimum length or entropy requirement and is stored in clear in `<state-dir>/endpoint` (`0600`, documented). It is removed from the environment before any toolchain subprocess starts. | http.rs:230–241, 173–213 |
| R4 | `inspect_spg` package listing and `import_package.versions` omit label-less unified publications (`binding_version.as_deref()?`), so publications without `set_version` are invisible in listings. | [inspection.rs:55–68](../draft/src/server/inspection.rs); lib.rs:3403–3409 |
| R5 | ADR-073's unified `INTERFACES` identity (`llmlang-server-interface-v2` over name, public contract and function signature hash) is not implemented; interfaces keep the historical identity over name and public contract. Package calls pin the signature separately, so no exploitable ambiguity was found; the specification and the code differ. | [changes.rs:1869–1871, 2753–2760](../draft/src/server/changes.rs) |
| R6 | Idempotency receipts grow without bound per workspace and are keyed by caller-chosen strings; `principal_uid` is recorded but never compared (single principal). | lib.rs:640–648, 693–701 |
| R7 | `import_package` accepts any path readable by the daemon; `io::Error` strings in diagnostics can reveal path existence to the caller. Equal to the principal's own access today. | lib.rs:571–574, 3342–3364 |
| R8 | The stored migration mapping may select among several catalog-valid versions of one provider (verified against the catalog, MP-6), and the `abi_proofs` of the evidence document are validated but not consumed. | migration.rs:338–348, 56–62 |
| R9 | `verify_workspace` and `commit_workspace` accept `run_process_cases`; the process-case stdin, arguments and expected streams come from the contract rule as hex bytes and reach the child only as argv and stdin — no shell is involved. | process_contract.rs:250–258, 304–316 |
| R10 | The identity of a selected native archive is hashed at discovery but not re-verified at staging: `stage_archive` resolves `lib{name}.a` again by name and copies it fresh, so a file replaced between the two steps is linked under the receipted identity. Only a writer of the state root or of a system library directory can trigger it. | unified_native.rs:244–263, 304–322; c_abi.rs:680–725 |
| R11 | The publication closure gate at verify and commit is opt-in (`selection.publication_projection`, publication.rs:622–631) and no change-set operation sets the flag; only migration sets it (migration.rs:954). Closure is nevertheless enforced for every unified candidate through the re-stamp equality of `check_identities`, and for every imported unified package through `check_import` (publication.rs:646–664); the opt-in gate adds no reachability a server-stamped candidate could lack. | publication.rs:607–664; changes.rs:2779–2804 |
| R12 | The verification history indexes `VERIFIED` runs without comparing `toolchain_digest`; reuse is still sound because certificate rows are re-checked against the current query and verdict-only rows need a local receipt whose `proof_key` equals the current query key. An explicit digest comparison would make the invariant local. | verification_runs.rs:183–238 |
| R13 | Process-case extraction `unwrap`s row fields that the record codec already validated; a panic there would be a daemon abort, not a wrong verdict. | process_contract.rs:112–135 |

## 3. Surfaces reviewed and found sound

The list records what was checked and the property that held, so item 143 does not need to re-derive it.

### 3.1 Identity validation

| Surface | Property checked | Evidence |
| --- | --- | --- |
| Domain separation | Every identity hashes `domain ‖ 0x00 ‖ canonical bytes`; no identity concatenates unframed strings. | semantic_identity.rs:8–47; record.rs:951–955, 985–1010; selected_manifest.rs:18–25 |
| Canonical JSON | Object members sorted by byte order, no whitespace, integers only, nesting limit 24; a record number that is not a 64-bit integer is rejected. | record.rs:895–949 |
| BodyHash | Computed only from bytes produced by the strict codec; `encode_body` rejects a noncanonical document and `decode_body` rejects alternate spellings (duplicate keys collapse to a different re-encoding and fail the byte comparison). | canonical_ast.rs:21–45 |
| ImplHash | Re-derived from signature, body, contract and scope in `SemanticFunction::validate`; `from_row` requires the key to equal the derived identity; `deny_unknown_fields`. | semantic_identity.rs:98–129 |
| VersionHash | The VERSIONS record re-hashes the carried manifest bytes, requires the canonical projection under the strict schema and the `profile` equality; `check_identities` re-stamps the selection and compares the four stamped tables byte for byte. | record.rs:196–247; changes.rs:2779–2804 |
| Snapshot ID | Computed over the package name, manifest and the content hashes of all 17 tables; `load_snapshot` and `recover` compare it with `package.json`; catalog keys are server-computed. | record.rs:985–1010; lib.rs:3342–3364, 3713–3740 |
| Storage Content Hash | Recomputed for every frame on read and compared with the header; the index must be canonical and equal the observed dump. | spg.rs:806–859, 960–973 |
| Cache-hit path | `load_record` validates a cached row under the selected profile and recomputes its digest before use; the profile is identified from the manifest members alone before any lookup. | spg.rs:744–781; record.rs:1281–1299 |
| Verification cache | Receipt key covers the exact query, the server binary digest, the toolchain digests, the whole environment and the timeout; in-memory derivations are keyed by a hash over manifest, selection, tables and dependency Snapshot IDs and are bounded. | boogie_verify.rs:28–43; proof_receipts.rs:17–20; lib.rs:1933–1947; proof_derivations.rs:10–55 |
| Profile dispatch | `WireProfile::identify` decides on `profile` and `language_version` only; a unified manifest with a `dependencies` member is rejected. | record.rs:1281–1299; spg.rs:308–328 |
| Syscall catalog trust | Package-defined `syscall_boundary` rules are admitted only when the reconstructed catalog hashes to an allow-listed digest. | syscall_contracts.rs:9–13, 405–433 |
| Verification reuse | Every apply clears the verification tables, so no author-supplied or stale run reaches a candidate; package-carried runs are indexed but reused only after a certificate re-check (`carcara` prints exactly `valid`, or the exhaustive Boolean proof check) or a local provenance receipt whose `proof_key` equals the current query key; a changed body yields new `ImplHash` and obligation keys, which old runs cannot match. | changes.rs:2456–2463; verification_runs.rs:183–238; proof_certificates.rs:159–168; boolean_certificates.rs:129–148 |
| Call membership | A dependency cannot supply content the candidate does not own: every call pin must resolve in the candidate or in a dependency the candidate itself resolved, with contract membership in the owner, identity re-derivation and scope compatibility; contract merges keep the candidate's row. | graph_validation.rs:309–340, 467–505, 535–595; lib.rs:1065–1121 |

### 3.2 Immutable objects and publication

| Surface | Property checked | Evidence |
| --- | --- | --- |
| No tool mutates a snapshot | Workspaces hold a clone; `checked_workspace` rejects committed workspaces; the catalog is only inserted under server-computed keys. | lib.rs:601–625, 587–599 |
| Change sets drop stale evidence | Every apply clears `verification_obligations` and `verification_runs`; `remove_object` is limited to eight authoring tables and cannot touch verification rows. | changes.rs:2456–2463, 78–88, 2370–2403 |
| Publication is atomic and no-replace | Staged save, pending journal, `renameat2(RENAME_NOREPLACE)`, state persist, journal clear; recovery compares the published package with the journal before storing. | lib.rs:3171–3228, 4149–4172, 3713–3740 |
| Collision checks | Binding-version label uniqueness across profiles; VersionHash integrity against every other snapshot of the package; identical republish reuses only when the on-disk package equals the candidate. | lib.rs:3275–3340, 3119–3140 |
| Concurrent publication | `commit` and `import` share one publication mutex for the resolve-to-store section; the directory lock excludes other processes. | lib.rs:3111–3112, 3375–3376, 457–463 |
| Import validation | `import_snapshot` runs `validate`, `publication::check_import`, the label and VersionHash checks before the catalog insert; import never writes into the source directory. | lib.rs:3371–3420 |
| Fail-closed admission | Conflicting payloads under one identity are rejected (`Graph::insert`, `FunctionIndex::insert`, `put_unified_function`); unsupported reference forms are rejected, not erased. | graph.rs:703–765; semantic_identity.rs:217–228; changes.rs:1517–1523; graph.rs:1581–1585 |

### 3.3 Authorization and isolation

| Surface | Property checked | Evidence |
| --- | --- | --- |
| HTTP boundary | `/mcp` rejects browser origins and requires the bearer token in constant-time comparison; the body is capped at 16 MiB; sessions are bounded and expire. | http.rs:305–313, 348, 385–397, 503–517 |
| Inspector cookie | Derived from the token and the port, `HttpOnly; SameSite=Strict; Secure; Path=/spg/api`, cross-site requests refused, accepted only by `/spg/api` for `inspect_spg`. | http.rs:50–75, 436–481 |
| Token handling | Removed from the environment before toolchain subprocesses; endpoint file `0600` in the `0700` directory. | http.rs:230–246, 202–213 |
| State directory | Created `0700`, refused when group or other bits are set, exclusively locked; the daemon refuses a directory of another store. | lib.rs:445–463; state_storage.rs:25–35 |
| Path safety | Package names and labels pass `safe_name` (no separators, no `.`/`..`); unified destinations are keyed by Snapshot ID; artifact names use catalog keys and validated targets only. | lib.rs:4064–4078, 3253–3272, 3620–3642 |
| Body index isolation | The committed index is cloned per apply; staged rows of one workspace never enter another workspace's view or the committed index; the advisory discloses hashes and names only. | lib.rs:3465–3547; semantic_identity.rs:243–278 |
| Resources | `resources/read` resolves documentation from embedded text and objects by catalog keys; no filesystem path is derived from a URI. | main.rs:326–340; lib.rs:3750–3850; documentation.rs |

### 3.4 Duplicate diagnostics

| Property | Evidence |
| --- | --- |
| Advisory is derived from re-derived identities; a body-hash collision with a different canonical body is an error. | semantic_identity.rs:243–278 |
| Compatibility status (`proven`, `incompatible`, `not_checked`) is read from identities only and makes no equivalence claim. | semantic_identity.rs:257–266 |
| Candidate context discloses package name, version label or VersionHash and interface name; never a body or contract content. | lib.rs:3515–3547 |
| Candidate `impl_hash` values in an advisory are produced by the server from indexed rows; a caller cannot inject a candidate because the index only admits rows whose identity re-derives. | lib.rs:3429–3441; semantic_identity.rs:117–124, 217–228 |

### 3.5 Native artifact resolution and external processes

| Property | Evidence |
| --- | --- |
| No shell: every subprocess is `Command::new` with argv arrays (`rustc`, `cc`, `ar`, `ld`, `readelf`, `objcopy`, `otool`, `nm`, `xcrun`, `z3`, `Boogie`, `cvc5`, `carcara`, the built artifact). | repository-wide search for `Command::new` and `std::process` |
| Foreign symbol, export symbol and provider library are validated as identifier-shaped before they reach a path or a command: symbol `[A-Za-z_][A-Za-z0-9_]*`, export `llmlang_c_[A-Za-z0-9_]+`, staged library `[A-Za-z0-9_+.-]` with no separator, system library `[A-Za-z0-9_]`. | unified_imports.rs:213–228; c_abi.rs:144–165, 555–579; native_candidates.rs:227–256 |
| Artifact discovery builds `lib<library>.{a,so,dylib,tbd}` only under the state root, absolute `LIBRARY_PATH` entries and absolute paths printed by `cc -print-file-name`; the library is provider-validated at eligibility, so a name with separators can never become an eligible artifact. | unified_native.rs:190–297; native_candidates.rs:227–256 |
| `LIBRARY_PATH` is removed from the environment of the discovery compiler call; the import `version` of a native-library slot is compared for equality only and never reaches a command. | unified_native.rs:227–231, 235–237; native_candidates.rs:234–237 |
| Selected staged artifacts are magic-checked (`!<arch>`, ELF, Mach-O) before staging; a post-selection failure never falls back to another candidate or linkage. | unified_native.rs:304–358; native_candidates.rs:395–404 |
| Toolchain tools are resolved from the environment or `PATH` and fingerprinted by executable digest; the proof-cache scope includes the whole environment. | z3_solver.rs:45–62, 312–327; boogie_verify.rs:28–43 |
| Solver and prover output is trusted only on an exact verdict, with output caps, deadlines and process-group kill; procedure flags are validated before they reach Boogie. | z3_solver.rs:137–303; boogie_process.rs:73–137 |

Every production `Command::new` and the package data that reaches its arguments:

| Tool | Argument derived from package data | Validation on the way |
| --- | --- | --- |
| `cc -print-file-name=lib{library}.{a,so,dylib}` (unified_native.rs:227; c_abi.rs:697) | the native-library name | none before discovery (P2-10); a single argv element with a fixed prefix |
| `xcrun --show-sdk-path` (unified_native.rs:269) | none | — |
| `ld`, `objcopy`, `readelf`, `ar` (c_abi.rs:597–674) | the foreign symbol, renamed to `llmlang_import_<hash>_<symbol>`; the objcopy mapping file holds identifiers only | identifier rule (unified_imports.rs:217–221) |
| `cc`, `otool`, `nm`, `xcrun clang` probe (c_abi.rs:758–851) | the probe source embeds the symbol; the probed file is `lib{library}.tbd` or `.dylib` | identifier rule; macOS system rule `[A-Za-z0-9_]` |
| `rustc` (native.rs:4729–4851) | none: generated code goes through `quote!`, `-l` names are hash-derived, environment values are `otool` output checked absolute | — |
| `objcopy` (native.rs:4880–4891) | none (server paths) | — |
| `z3`, `Boogie`, `cvc5`, `carcara` | none: assertions, queries and certificates go through stdin or temporary files | — |
| built artifact (process_contract.rs:309) | process-case argv and stdin bytes | hex-decoded bytes, `env_clear`, documented opt-in (P2-7) |

Bootstrap Stage 0 emission ([bootstrap.rs:1–414](../draft/src/server/bootstrap.rs)) runs no subprocess and writes nothing: `emit_rust` returns a string; bundle snapshot paths are checked for relative components, canonicalized and required to stay inside the bundle before `Server::load_snapshot` pins them (lines 186–204). The `rustc` invocations in that file are test-only.

### 3.6 Migration

| Property | Evidence |
| --- | --- |
| The evidence document changes only the linkage of an existing historical native import; it cannot introduce a provider name, library, path or version; references must name objects in scope (EV-5); a `static_archive` provider with evidence refuses (RF-21). | migration.rs:90–219; unified_imports.rs:141–190 |
| The stored mapping is verified against the catalog before use (MP-6); `new_version_hash` is re-derived (RF-46). | migration.rs:304–355, 1035–1051 |
| Replay uses fixed names only — no journal-controlled path; staged entries keep symlink identity; the journal is written and synced before the first swap rename. | migration.rs:2099–2185, 2063–2090 |
| Conversion works on copies; S15 verifies the staged tree (digests, reload equality, Snapshot ID re-derivation, unchanged historical snapshots) before anything is renamed; publication is additive and label-less (SB-5). | migration.rs:786, 1914–2011, 951–955 |
| Scope pairs are used for equality matching only; path-bearing names come from the catalog and pass `safe_name`. | migration.rs:482–493, 779–782 |

## 4. What this audit does not establish

- No claim of completeness: 129 thousand lines were covered by targeted reading of the identity, publication, import, migration, native-resolution and HTTP paths plus delegated deep reads; the lowering and verification back-ends were read only where they consume caller-controlled data or external tool output.
- The ten ignored tests and the Python transport suite were not executed at this revision; the transport assertions (missing bearer → 401, `Origin` → 403, invalid cookie → 401, cookie rejected by `/mcp`) were read, not run.
- macOS paths (`xcrun`, `otool`, `renamex_np`) were read, not exercised.
- Absence of memory-safety defects in the `unsafe` blocks of the native runtime was not assessed; they are outside the ADR-073/074/075 scope.
- The trust model of section 1.1 is the one the code enforces today. A multi-principal or network-exposed deployment changes it: P2-7, R2, R3 and R7 become significant.
- Figure 1 was parsed with Mermaid 12.4.1 (parse only, in Node with the sanitizer stubbed, because no browser binary was available on the auditing host); it was not rendered or visually inspected, and GitHub rendering was not checked.

## 5. Recommended order for item 143

1. P2-1 and P2-2 (migration lock and staging digest): small, local, and they close the only paths found that can destroy or publish unverified content without a tool call.
2. P2-3 (single active snapshot): an accepted amendment is not implemented; decide between implementing replacement and recording an explicit owner deviation in the plan and RFC.
3. P2-4 and P2-8 (catalog re-validation at open, directory fsync): cheap integrity and durability controls on the trust root.
4. P2-5 (bounded `package.json` read), P2-6 (PC-4 to PC-12 before enabling the primitive-call family) and P2-10 (validate the library name before discovery): prerequisites for admitting untrusted packages and the 2026-12-15 family.
5. P2-7, P2-9 and the remarks: document or harden; re-run 140 and 145 on the resulting candidate.

## Sources

- Revision under review: [`9e34bcd4`](https://github.com/aivibeflow/LLMLang/commit/9e34bcd4a0d81f0b3a10288c24fe7ed1f6df604b)
- [Implementation plan](../plan-adr.md), item 142 and its dependencies 140 and 141
- [Unified profile specification](../draft/adr/implementation-073-075-unified-profile.md); [migration algorithm](../draft/adr/implementation-073-075-migration-algorithm.md)
- Server: [lib.rs](../draft/src/server/lib.rs), [http.rs](../draft/src/server/http.rs), [main.rs](../draft/src/server/main.rs), [state_storage.rs](../draft/src/server/state_storage.rs), [changes.rs](../draft/src/server/changes.rs), [migration.rs](../draft/src/server/migration.rs), [unified_native.rs](../draft/src/server/unified_native.rs), [process_contract.rs](../draft/src/server/process_contract.rs), [proof_certificates.rs](../draft/src/server/proof_certificates.rs), [proof_receipts.rs](../draft/src/server/proof_receipts.rs), [syscall_contracts.rs](../draft/src/server/syscall_contracts.rs)
- Library: [record.rs](../draft/src/library/record.rs), [spg.rs](../draft/src/library/spg.rs), [graph.rs](../draft/src/library/graph.rs), [semantic_identity.rs](../draft/src/library/semantic_identity.rs), [unified_imports.rs](../draft/src/library/unified_imports.rs), [native_candidates.rs](../draft/src/library/native_candidates.rs), [c_abi.rs](../draft/src/library/c_abi.rs), [canonical_ast.rs](../draft/src/library/canonical_ast.rs), [selected_manifest.rs](../draft/src/library/selected_manifest.rs)
