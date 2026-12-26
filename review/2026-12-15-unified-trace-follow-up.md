# Unified profile semantic audit follow-up · 15 December 2026

The [original audit](2026-12-15-adr-073-075-semantic-audit.md) records
295 statements at `9e34bcd4`. This independent review rechecks its nine
P1 findings and selected changed rules at
[ebb9048](https://github.com/aivibeflow/LLMLang/commit/ebb9048160c32c1f9b05ddfae6be98fa811eca1f),
with emphasis on the [changes since f043e85](https://github.com/aivibeflow/LLMLang/compare/f043e85d9c85e283293c10d748c6253315d49470...ebb9048160c32c1f9b05ddfae6be98fa811eca1f).
The U072 test below accompanies this review. The original
counts remain historical. U141 still requires a complete review of the
final candidate.

**Result.** Each historical P1 finding now has an implementation path and
a tested case. P1-5, P1-6, P1-7 and P1-9 retain important limits beyond
those cases. Production adoption remains blocked. The owner reserved the
two AG-1 formulas for separate discussion.

## Recheck of the original findings

I traced the production entry points and read the named test results from
the locked Linux runs with ignored cases enabled. The [run summary and
reproduction commands](2026-12-15-plan-adr-audit.md#native-resolution-verification-and-recovery)
cover 342 library and 597 server tests. Each named Rust case below passed.
The results establish the particular checks described in the tables.

Rule identifiers refer to the [profile specification](../draft/adr/implementation-073-075-unified-profile.md)
and [migration algorithm](../draft/adr/implementation-073-075-migration-algorithm.md).
The [graph tests](../draft/build/library/tests/graph.rs) exercise library
admission. [Server tests](../draft/src/server/lib.rs) and
[migration tests](../draft/src/server/migration/tests.rs) exercise separate
entry points.

| Historical finding and rule | Current path | Named evidence and boundary |
| --- | --- | --- |
| P1-1 · ADR-073 interface prototype | The [unified record](../draft/src/library/record.rs) carries the signature. [interface_hash](../draft/src/library/semantic_identity.rs) uses the v2 domain. [Graph admission](../draft/src/library/graph.rs) compares binding and package-call prototypes. [convert_interfaces](../draft/src/server/migration.rs) reconciles historical targets. | `unified_interfaces_resolve_their_declared_prototypes_and_enforce_binding_signatures`, `historical_interfaces_require_one_prototype_across_targets`. Distinct prototypes cannot share one revision. |
| P1-2 · §4.8, A-6 | [ast_pins](../draft/src/library/graph.rs) now extracts the implementation and required contract of an `interface_call`. | `interface_calls_admit_exact_edges_and_close_over_both_targets`. Callback references still refuse admission in `callback_references_fail_closed_until_ag3`. |
| P1-3 · U-VER-5 through U-VER-7, U-VER-10, A-5 | [resolve_publications](../draft/src/library/graph.rs) checks stored membership and validates named selections. [check_revision and check_import](../draft/src/server/publication.rs) reconstruct the publication. The linked view relies on the prior per-owner checks. | `unified_readers_reject_inconsistent_publication_membership`, `a_second_self_verifying_version_is_ambiguous`, `imported_unified_selection_reconstruction_rejects_tampering`. Local validation and target-specific traversal have different scopes. |
| P1-4 · U-BND-3, A-6 | [Binding admission](../draft/src/library/graph.rs) reads the scope from either function record variant before matching the target. | `a_binding_cannot_widen_or_contradict_a_unified_function_scope`. Both nonempty restrictions survive binding. |
| P1-5 · PC family, BD-9 | [validate_primitive_wrapper](../draft/src/library/canonical_ast.rs) checks the wrapper form. [project_primitive](../draft/src/server/unified_source.rs) handles registered references. | `unified_builtin_wrappers_author_verify_publish_and_lower_without_scalar_substitution`, `the_shipped_builtin_records_exact_primitive_assumptions`. Registered boundaries remain assumptions. `valid_syscall_adapter_identity_cannot_authorize_a_unified_graph` still rejects the adapter. |
| P1-6 · U-SV-3 through U-SV-5 | [PutStaticVariable and stamp_unified_selection](../draft/src/server/changes.rs) carry the owner and selected static identities into publication. | `static_variable_publication_binds_the_owner_and_moves_only_selection_identities`, `static_variable_initializers_are_closed_typed_literals`. General lifecycle traversal and AG-1 remain open. |
| P1-7 · VF-4, RF-48, RF-49 | [reverify and check_migration_runs](../draft/src/server/migration.rs) use fresh verification and distinguish registered assumptions. | `migration_records_a_proved_call_and_refuses_a_counterexample`, `unavailable_verifier_aborts_the_whole_run`. Evidence covers the supported rehearsal inputs. ADR-079 still requires a designated release pair. |
| P1-8 · ADR-073 and ADR-075 single live publication | [check_replacement and persist_publication](../draft/src/server/live_publication.rs) compare the predecessor and switch generations. The offline converter also replaces the prior live output. | `unified_replacement_invalidates_verified_and_replayed_transitive_inputs`, `unified_build_conflicting_pins_include_the_two_reached_paths`, `a_migration_replaces_only_the_prior_live_publication`. A stale receipt cannot restore a retired provider. |
| P1-9 · ADR-073 mandatory upgrade gate | [verify_revision, commit and import](../draft/src/server/lib.rs) use the [dependency checks](../draft/src/server/dependency_upgrade.rs). `check_owner` resolves requirements and `prove_provider` checks the implementation. | `compatible_upgrade_preserves_caller_and_incompatible_repin_rolls_back`, `same_version_replacement_checks_incoming_calls_against_the_final_snapshot`. Supported scalar obligations run. A wider proof of layout, callback, effect and ownership compatibility remains open. |

## Evidence added since f043e85

| Rule or finding | Implementation and passing case | What the case establishes |
| --- | --- | --- |
| AG-7 · U017 | [Fixed record tests](../draft/build/library/tests/support/unified_vectors.rs), `function_version_and_stamped_frames_match_the_reference`, and the [independent encoder](../tools/check_unified_vectors.py) | Record keys, content hashes and wire digests agree for the supplied function, version and stamped records. Both target profiles were represented on one Linux host. |
| AG-2 and AG-3 · U018 | [SIMD comparison](../draft/src/server/simd_projection.rs), `emitted_simd_leaves_preserve_shapes_instructions_and_operand_slots`, and [historical_join](../draft/src/server/stdlib_projection.rs), `join_requires_the_overflow_checks_abort_and_ordered_borrows` | Two shuffles and `stdlib.join` gained independent comparisons. The [inventory](../draft/build/server/tests/fixtures/package_equivalence_snapshot.json) still has 155 unpaired bodies and 23 unsupported by the old frontend. |
| U-IMP-4, U-FN-10 · U041 and U047 | [visit_implementation](../draft/src/server/publication.rs) and [resolve_scoped_declaration](../draft/src/server/unified_native.rs), `unified_transitive_foreign_import_uses_the_declaring_packages_slot` | A conflicting unused client pin cannot replace the vendor's constraint. The same test explicitly requires the unsupported foreign provider proof to block commit. |
| P2-9 and P2-10 · U053 and U054 | [stage_shared](../draft/src/server/unified_native.rs) and [emit_import](../draft/src/server/c_abi.rs), `aggregate_import_classifies_the_selected_nested_layout_and_emits_it`, `unified_shared_provider_is_bound_to_the_checked_companion_without_archive_fallback` | Exact layout classification and Linux shared execution have separate evidence. A link failure stops selection. Native macOS execution and staged Darwin libraries remain outside this result. |
| ADR-073 verification context · U054 | [verification_context](../draft/src/server/unified_native.rs), [proof_directory](../draft/src/server/lib.rs), `unified_build_receipt_records_the_resolved_native_artifact_reproducibly` | Replay rejects a changed assumption or artifact. The proof directory changes with that context. The receipt binds directly selected inputs and leaves foreign behavior assumed. |
| ADR-075 replacement · U067 | [Transaction tests](../draft/src/server/transaction_tests.rs), `concurrent_import_and_commit_compare_the_same_predecessor`, `unified_replacements_recover_after_process_exit` | Two writers cannot both supersede the same predecessor. Recovery checks both stores at five process exits for each operation. Power loss was outside the test. |
| ADR-073 rejection evidence · U088 and U089 | [validate_call_membership](../draft/src/server/graph_validation.rs) and [upgrade tests](../draft/src/server/dependency_upgrade.rs), `both_apis_reject_stronger_preconditions_changed_effects_and_missing_interfaces`, `unavailable_caller_precondition_proof_blocks_verify_and_commit` | Both APIs report failures. An unsupported proof is distinct from a concrete counterexample. Absence of an earlier selection leaves its identity unknown. |
| MCP · U104 and U105 | [Schemas](../draft/src/server/mcp_schema.rs), [prompts](../draft/src/server/prompts.rs), `initialized_clients_discover_the_same_argument_free_workflows` and the separate [HTTP schema check](../draft/build/server/tests/unified_mcp_schema_e2e.py) | The HTTP run checked real results and errors, unlabelled publications and replay against advertised schemas. Prompt discovery grants no publication rights. |
| MP-2, MP-5, DT-1 through DT-5 · U116 and U120 | [restamped_keys and convert_package](../draft/src/server/migration.rs), `mapping_traces_preserved_and_restamped_rows_by_their_storage_keys`, `verified_migrations_in_separate_processes_preserve_deterministic_outputs` | The mapping identifies original keys. Two isolated processes compare sixteen dumps and indexes, manifests and proof outcomes. Real run timestamps can change the final Snapshot ID. Each ID is independently recomputed. |
| AT-6 through AT-8 · U119 | [replay_journal and swap_staged_tree](../draft/src/server/migration.rs), `offline_migration_recovers_every_swap_and_cleanup_boundary`, `installed_prefix_must_match_before_replaying_the_staged_suffix` | Nine process exits cover installation and cleanup. An inconsistent installed prefix blocks replay before further renames. |

The [revised AT-7 and AT-8 rules](../draft/adr/implementation-073-075-migration-algorithm.md)
and [RFC](../draft/RFC.md#repository-package-format) clarify an ambiguity
in the wording at `ebb9048`.
Before the first rename, cleanup leaves the old generation intact.
During replacement, `packages.previous` exists and replay checks installed
and staged digests before finishing. After retirement, a journal can
still exist while the new generation is already complete. Absence of
`packages.previous` alone cannot distinguish the first and last cases.

## Separate U072 regression

The focused run passed both `unified_direct_and_imported_calls_keep_distinct_pins`
and `unified_provider_replacement_never_substitutes_a_direct_pin` in
[graph_validation.rs](../draft/src/server/graph_validation.rs). Replacing a
provider under the same name and public contract preserved the caller's
function rows, local callee and retained interface. Attempts to author a
direct local call with either the retired hash or the current provider-only
hash failed without changing the workspace revision or tables.

This establishes exact-pin rejection for admitted direct calls. Historical
finding P2-17 remains a separate conversion limit. The [converter](../draft/src/server/migration.rs)
refuses a cross-package direct pin when the owner's publication cannot
resolve that implementation. The regression does not authorize name
substitution or a new migration rule.

## HTTP parser lifetime and archived comparison admission

An independent review through `9978d334` checked the source-location
reset for both HTTP request paths. The reset runs on the blocking worker
before dispatch. The closures and results are sendable, while parsed
syntax and spans live on the worker. The reviewed server, adapter and
thread-local state retain owned data and no spans between calls. The
paths keep the existing service lock, status and header handling. The
single-worker regression confirms source positions restart between
requests and still report the exact diagnostic line, column and text.
This establishes the between-request behavior. Parsing volume inside
one request and process isolation are separate concerns.
[HTTP request boundary](../draft/src/server/http.rs)

The same review checked the archived table-record, stdout and file-reader
comparisons. Their server modules and inventory aggregation are test-only.
The library validates comparison identities and refuses all three forms
during record storage and graph admission. The respective fixtures use
otherwise valid identities and exercise refusal in both named and linked
graphs. These checks cover the selected paths for U141 and U142. The
final full requirement mapping and integrity audit remain open.
[SPG admission](../draft/src/library/spg.rs)

## Ordinary Linux File seek

An independent code review followed the installed caller on
`5b0cbf53` from named authoring and the ordinary `stdlib.io.seek`
binding through generated obligations, selected Rust output,
verification, commit and cold import. The staged derivation uses a
temporary overlay with the rederived cleanup row. Native and import
replay require the exact persisted obligations. The upgrade check
compares the selected `lseek` edge and its publication inputs before
requiring the conditional caller proof on the assembled output.
[Native evidence](../draft/src/server/file_seek_native/admission.rs)
· [Upgrade gate](../draft/src/server/dependency_upgrade.rs)

The review compared all four cold execution receipts and the
ordinary conditional query recorded in the plan. The exact workspace
controls reject changed source and stale dependencies. The native
witness measures descriptor ownership and the shared file offset
under the reviewed Linux x86-64 premise. Full U141 and U142 remain
open. [Replay and identifiers](../plan-adr.md#archived-linux-seek-comparison-018)

## Scoped bootstrap dispatcher and File seek replay

An independent source trace at `7d22235d` followed the two paths through
authoring, saved obligations and native lowering. It reused the recorded
Linux test results.

| Rule | Implementation path | Evidence and scope |
| --- | --- | --- |
| ADR-074 U-FN-1, U-FN-2, U-FN-3 and U-FN-9 and ADR-073 caller-owned pins | File seek reconstructs the named body, record revision and exact caller edge. Staging clears previous verification rows, derives cleanup in a temporary overlay and matches the complete stored call table before verifying or rebuilding. The proof query uses the assembled caller and the exact selected raw `lseek` wrapper, File layout, release path and reviewed kernel rule. [Staging](../draft/src/server/file_seek_native/staged.rs) · [Proof admission](../draft/src/server/file_seek_native/admission.rs) · [Dependency upgrade](../draft/src/server/dependency_upgrade.rs) | The cold witness covers File and SQLite at O0 and O3 and rejects stale selection, changed source and unavailable closure. The compatibility obligation is durable. Detailed proof data for this route are available in the verification report and optional recipe receipt. [Cold witness](../draft/build/server/tests/active_linux_file_seek_e2e.py) · [Verification run assembly](../draft/src/server/verification_runs.rs) |
| ADR-074 body identity and ADR-073 ordered exact imports | The full and compact command bodies retain separate source identities. The scoped projector checks all eight frame fields, ordered builtin and stdlib bindings, and selected renderer and launcher. It authenticates the body and exact output in the final selected native assembly. Compact mode derives its candidate from the checked full body and preserves the mode-three renderer branch. [Canonical body](../draft/src/library/canonical_ast/scoped_command_projector.rs) · [Frame check](../draft/src/server/bootstrap_row_projector.rs) · [Selected native output](../draft/src/server/bootstrap_scoped_command_projector.rs) | The cold witness checks rejected provider swaps and truncated frames, then compiles the exact emitted compact bytes. It starts with retained dependency packages. The complete no-argument `run_frame` and clean unified Stage 2 are still open. [Cold witness](../draft/build/server/tests/bootstrap_scoped_bounded_dispatch_e2e.py) · [Stage 2 requirements](../plan-adr.md#cold-compiler-frame-requirements-128) |

The trace found no feature-specific cold test that changes a transitive
selection under the same VersionHash. The general catalog tests cover
that identity boundary. This trace leaves the final U141 audit open.

## Cleanup premise and archived graph recheck

An independent source review from `258e29df` through `5e631344` found a
reporting gap in the assembled `File.seek` proof. The proof replayed the
independent cleanup query, which uses the approved Linux `close` rule,
while its explicit assumption list contained only the `lseek` catalog.
The current report binds the cleanup compatibility query and the `close`
catalog under the file owner. It retains the `lseek` catalog under the
returning paths. The stale-premise control recomputes the outer query hash
with a different cleanup catalog and fails fresh replay. The ordinary
File and SQLite O0/O3 cold runs pass with the same implementation, stdlib
VersionHash and generated Rust and with both assumptions reported in
dependency-upgrade evidence. [Assembled proof](../draft/src/server/file_seek_native/admission.rs)
· [Cold replay](../draft/build/server/tests/active_linux_file_seek_e2e.py)

Both local and linked graph validation call the shared SPG semantic
record check. The archived libc pthread comparison now exercises these
two graph paths and standalone record storage for each archive body.
The reviewed full and compact dispatch paths authenticate the selected
Rust output after native selection. The compact dispatcher follow-up
changes only the selected `syscalls` version behind the existing
`stdlib` import. Both cold stores reject the previous O0 and O3 receipts
and the fresh O0 build preserves the compiler and `stdlib` VersionHashes,
resolved contract links and generated Rust. The final U142 audit remains
open. [Cold context replay](../draft/build/server/tests/bootstrap_scoped_bounded_dispatch_e2e.py)
· [Graph validation](../draft/src/library/graph.rs)
· [Archive controls](../draft/src/server/libc_pthread_archive_comparison.rs)
· [Dispatcher check](../draft/src/server/bootstrap_scoped_command_projector.rs)

## Shared renderer projections and archived raw echo

An independent source trace followed ADR-074 U-FN-1, U-FN-2 and U-FN-9
from the [typed header](../draft/src/library/canonical_ast/renderer_header.rs),
[ordered byte match](../draft/src/library/canonical_ast/shared_byte_match.rs)
and [vector operand projection](../draft/src/library/canonical_ast/byte_vector_source.rs)
into the [server authoring adapter](../draft/src/server/callable_source.rs).
The header evaluates the helper and arity operands once in source order
on the non-read branch. Match checks each byte pattern before its guard
and preserves the early empty return on a miss. Vector lowering retains
exact interface and signature requirements, argument roles and complete
array views. Focused checks compare normalized bodies and reject changed
patterns, mutability and pins. The full guarded comparison body reproduces
its BodyHash through named rendering and reparsing. Ordinary recovery of
the complete renderer from its persisted publication remains open.

The [raw echo archive comparison](../draft/src/server/raw_echo_archive_comparison.rs)
replays the original source and compiled Linux body under the exact
historical dependencies. The [record guard](../draft/src/library/spg.rs)
refuses this comparison form at storage and before insertion in either
the [local or linked graph](../draft/src/library/graph.rs). The focused
test exercises all three paths. The final U141 and U142 reviews remain open.

## Linux socket layout and private frame comparisons

An independent source review traced the ordinary `linux_net` layout path
and the two comparison fixtures at
[`e436ecd1`](https://github.com/aivibeflow/LLMLang/commit/e436ecd19c6e5cc5af040b66eb6b9516dbcea0c5).
It checked retained test results alongside ADR-082 VER-ARCH-005 through
VER-ARCH-007 and the exact primitive boundary in ADR-040. The review used
existing tests and did not rerun workloads. It covers these three paths
only and leaves U141 and U142 open.

```mermaid
flowchart TD
    Reader["Named source and exact selected identities"]
    Reader --> Socket["SockaddrIn layout and ordinary native route"]
    Reader --> Render["Guarded renderer with vector provider receipts"]
    Reader --> Read["Private read_exact with File.read receipts"]
    Socket --> Replay["Cold File and SQLite build and byte oracle"]
    Render --> Compile["Conditional checks and detached Rust compilation"]
    Read --> Observe["Bounded Linux runs of a detached executable"]
```

The endpoints distinguish ordinary package replay, detached source
compilation and bounded executable observations.

- The layout-size path rederives the same local TypeHash, declaration,
  LayoutHash and Linux SysV ABI version for verification input and
  assembled Rust. It binds the owner VersionHash and rechecks the
  `repr(C)` type, layout assertions and `size_of` call. The constructor
  independently rederives the exact record layout. The cold File and
  SQLite witness checks all 65,536 port values and the size at O0 and
  O3. Separate equality and rule-free packages pass while an incorrect
  public equality fails verification and commit. The inspected route
  has no proof or native admission discrepancy. Its geometry oracle
  supplies no kernel socket-operation observation. [Size checks](../draft/src/server/layout_size.rs)
  · [Constructor checks](../draft/src/server/structural_result.rs)
  · [Cold MCP fixture](../draft/build/server/tests/active_linux_net_boundary_e2e.py)
- The guarded renderer checks 255 local sites and the maximum successful
  lengths of 164,931 and 329,862 bytes. It then compares the exact
  selected provider edges and 7 clone and 96 append call sites in
  assembled Rust. Query
  `23f7253e446e9cdc5dfb030870bd261a99eee84326868087bf9d37df1cfb63ac`
  checks the detached library at O0 and O3. The original assertion
  described the library as the renderer artifact. The assertion now
  identifies the detached library, whose compilation establishes
  source and type consistency. Retention of the private renderer
  function in the object remains unverified. The `Vec::reserve` failure
  policy also remains open. The registered clone trap is reached on a
  post-reservation push error. [Detached comparison](../draft/src/server/startup_frame/renderer_joint_preflight.rs)
  · [Length replay](../draft/src/server/startup_frame/renderer_successful_length.rs)
- The private `read_exact` witness checks the actual selected reader and
  wrapper edges and the Rust result and transfer-error layout. The Linux
  executable observes complete reads, partial EOF, a nonblocking error
  after two bytes, zero-length read and invalid access. Retained O0 and
  O3 query `c59a0a3e6ef603f326f8e76022b06a39869deecdb9e752b99a459c802d6607d8`
  preserves the open errno write frame and general termination. The test
  used the same comparison label on hosts where it assembled the source
  without running the witness. The source-only branch now reports a
  separate status and the output lists which Linux profiles ran.
  [Private native witness](../draft/src/server/read_exact_loop_native.rs)
  · [Conditional loop replay](../draft/src/server/read_exact_loop_comparison.rs)

## Validator, fixed metadata output and the 26-row compiler owner

This independent implementation trace uses the published PR head
[`d16d02d753d4ff0f6bf392808f61236df59bb88f`](https://github.com/aivibeflow/LLMLang/commit/d16d02d753d4ff0f6bf392808f61236df59bb88f).
The question is whether each inspected code and evidence path supports
its claimed identity, verification or publication scope. A changed
call pin receiving the same checked report, a refused proposal changing
the workspace, or an incomplete archive passing strict coverage would
falsify the corresponding claim. The audit reads production paths,
compares retained evidence to their pinned inputs and reruns the existing
fixed-output and archive checks. It does not measure new workloads or
close a research criterion.

```mermaid
flowchart TD
    Named["Exact Linux named validator"] --> Prefix["Typed structural prefix through layout"]
    Named --> Proof["Whole-body reference IR"]
    Prefix --> Refusal["Atomic refusal with a diagnostic"]
    Proof --> Gap["Unsupported slice_len"]
    Catalog["Cold selected 26-row owner"] --> Leaf["Four published portable providers"]
    Leaf --> Witness["Separate layout query and bounded native checks"]
    Fixed["Fresh exclusive 144-byte fstat candidate"] --> Loan["Layout and operand check"]
    Loan --> Missing["Refusal pending the active provider and live caller proof"]
```

The prefix, provider witness and fixed-output diagnostic have different
subjects. In particular, the layout provider's checked query cannot
replace the validator's whole-body route.

| Requirement and path | Production code and evidence checked | Disposition and next discriminating test |
| --- | --- | --- |
| ADR-074 and unified profile U-FN-1, U-FN-2, U-FN-8 and U-FN-9. ADR-082 VER-ARCH-001, 002, 005 and 007. Linux validator identity and verification. | The normal authoring dispatcher checks the prototype before reaching the dedicated authoring refusal. That refusal matches owner, target and provided contract, round-trips the detached named record, resolves four providers against five ordered occurrences, and returns a structural diagnostic. The independent blocked-receipt test reopens the same record, rechecks identities and paths, and tests the production `reference_ir` failure separately. The cold File and SQLite v4 diagnostic records agree on the exact body, the five occurrences, the eleven header reads, the layout decision and the residual at statement 16. [Entry point](../draft/src/server/changes.rs) · [Structural refusal](../draft/src/server/frame_validator/ordinary_vir_preflight.rs) · [Blocked receipt](../draft/src/server/frame_validator/ordinary_verification_receipt.rs) | Structural identity and atomic refusal evidence for this body. The proof route still refuses `slice_len` at statement 0. The archived and ordinary proof comparisons and the conditional loop-state composition leave whole-body VIR, complete obligation generation and ordinary linked publication open. The next test must exercise source-derived sequence VIR through full obligation enumeration and reject a changed call, guard or omitted path. |
| ADR-075 and U-VER-2, U-VER-5, U-VER-6 and AG-4. Retained compiler selection and cold replay. | The maintained authoring driver preserves all 22 previous function rows and adds exactly capacity, stride, signed reader and layout. It asserts exact versions, imports, the two layout edges, the selected build-input receipts and all 29 bindings. Fresh File and SQLite builds exercise O0 and O3. [Authoring and witness](../draft/build/server/tests/bootstrap_first_block_validator_leaves_e2e.py) · [Layout verification job](../draft/src/server/frame_layout.rs) | The 26-row component is useful ordinary selection, persistence and execution evidence. A separate portable validator probe remains refused. The next replay must select the full validator, renderer and frame dispatcher, compare the proof/build selection for those bodies, and execute the clean Stage 2 route. This component does not complete AG-4 across the profile. |
| ADR-073 exact imported provider association, ADR-059 result domains and ADR-082 VER-ARCH-005 and 007. Count-less Linux `fstat`. | The production check constructs the address plan only for the exact fresh mutable U64 array and staged unbound `stat` layout. The existing cold MCP fixture checks the refusal and atomic controls on File and SQLite. The archive guard check confirms that `status < 0` still permits positive I64 results without a provider premise. Its detached nonzero-guard control reaches the mode word only after zero. [Production refusal](../draft/src/server/fixed_output_diagnostic.rs) · [Cold fixture](../draft/build/server/tests/active_linux_fixed_output_refusal_e2e.py) · [Archived guard check](../draft/src/library/canonical_ast/fixed_abi_loan/mode_guard.rs) · [Source kernel scope](../draft/reports/implementation-073-075-linux-fstat-review.md) | The refusal binds geometry and syntax, including RSI and the 144-byte extent. It establishes no live loan, active provider authorization or deployed-kernel effect. The next test must replay the exact active wrapper and caller, tie normal success to the selected provider premise, and reject stale provider selection and the wrong loan. |
| ADR-074 implementation acceptance and AG-2/AG-3. Historical whole-body equivalence. | Independent archive coverage accounting enumerates 694 archive rows. It checks the full key roster, declaration separation, reasons and digest presence against the accepted result classes. The checker controls reject missing and duplicate classifications, malformed digests and candidate-only evidence. [Checker](../tools/check_unified_coverage.py) · [Controls](../tools/test_check_unified_coverage.py) · [Inventory](../draft/build/server/tests/fixtures/package_equivalence_snapshot.json) | Strict mode refuses the 13 unconfirmed bodies. There are 671 reported matched BodyHashes out of 684 executable bodies, eight unrepresented framing bodies and five old-frontend `libm` refusals. The ten declarations are counted separately. Accounting checks the roster and carried status, while the two projections provide the semantic comparison. The next test must supply both complete projections for each remaining body and include a changed-source control. |

### Evidence identities and replay limits

The checked owner is
`2abdc811632d220f4dd66473a6b6aa1803eba10c751bd6c18ee709eba6d59286`
with stdlib
`036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28`.
The reviewer rehashed all 36 retained owner archive files and matched
their receipt. The maintained rerun receipt
`f095c588bc58931f0df1d00384603c593055bdc8097f25eedcfdb406f04da2fe`
matches the initial retained receipt byte for byte and names the
rehashed daemon
`e44893d24e05a035161fb4e97d381e0d72f778b95852971fa0bfed7d9d87f5e0`.
Recounting the test loops yields 36 capacity, 260 stride, 1,280 reader
and 773 layout checks per store and optimization pairing. The four
pairings repeat the same input families. The `checked_frame_layout`
entry records a solver-checked layout-provider result under exact local
references and the Z3 4.13.3 fingerprint. The compact receipt carries
no independently checked solver certificate or compiled artifact bytes.
Its build inputs and bounded observations have their own scope.

The Linux validator refusal receipt
`6eb223d31fc9f99ae265442b21166e8cd269044ab181f05896b2e7082b0f1a76`
names the same owner, the rehashed daemon
`36f5ff61c9c3607d7eb558ec878c2287d33e3c131217e6d10436806f5b7aea40`
and the structural named-record digest
`e538d5f69793d0e283a3dc3625f1fa288fecf4eea3c8d63a54f5886965da511f`.
The receipt and the package-driver portable refusal have distinct
targets and bodies. Neither is a verification status for an admitted
validator. This review joined retained receipts and bytes without
rerunning the four native builds or the Linux validator daemon trial.

From a checkout at the audited revision, the six coverage controls
pass. Strict coverage prints the archive counts and exits 1 with
`AG-2/AG-3 blocked by 13 unconfirmed executable bodies`. A fresh
run of the existing fixed-output fixture against the rehashed diagnostic
daemon `d2f6e2829c4b0d2e2aee9f714783ea5a5b11670b9126d340f9eb07410b6b4dc6`
reproduced the File and SQLite refusals. Use that daemon binary for
historical replay or build the server at the pinned revision to check
current applicability.

```sh
python3 -B -m unittest discover -s tools -p test_check_unified_coverage.py
python3 -B tools/check_unified_coverage.py --require-complete
python3 -B draft/build/server/tests/active_linux_fixed_output_refusal_e2e.py "$server"
```

The scoped trace leaves the full final U141 mapping, the active kernel
caller proof and the clean Stage 2 acceptance test open. Hosted Mermaid
rendering was not checked.

## Canonical text, exact imports and release acceptance

This independent source trace uses the published head
[`9eb85a6383724bba6d75b2835dac22cc80939891`](https://github.com/aivibeflow/LLMLang/commit/9eb85a6383724bba6d75b2835dac22cc80939891).
It compares the normal authoring, verify, commit and import routes with
their existing controls. It does not rerun the native or release fixtures.

```mermaid
flowchart LR
    Source["Normal named authoring"] --> Wire["Named text or remaining AST encoding"]
    Wire --> Restore["Reconstruct exact body and identities"]
    Restore --> Verify["Verify against resolved package inputs"]
    Verify --> Commit["Commit rechecks the revision and selection"]
    Import["Explicit import under publication lock"] --> Manifest["Reconstruct selected manifest and check replacement"]
    Manifest --> Live["One live package directory"]
    Commit --> Live
```

The two publication routes share physical persistence and exact identity
checks. Commit verifies the workspace revision. Import checks recovered
package contents and applicable replacement evidence and reports its own
verification status.

| Requirement | Path and existing test | Remaining evidence |
| --- | --- | --- |
| ADR-074 and U-FN-1 through U-FN-3, U-FN-6 and U-FN-9. U150 named text and independent restore. | The wire writer emits one named text field or one nested AST. The reader restores a logical AST, recomputes the semantic identities and checks byte-identical Protobuf re-encoding. The ordinary scalar fixture checks trivia, immutable local-rename refusal in an existing workspace, and independent catalogs whose display text and dumps differ despite matching BodyHash, ImplHash and VersionHash. Its cold run restores the original spelling on File and the renamed spelling on SQLite at both O0 and O3. The foreign wire tests keep the declaration and convention explicit. [Record codec](../draft/src/library/record.rs) · [Authoring and immutable insert](../draft/src/server/changes.rs) · [Scalar Git replay](../draft/build/server/tests/unified_ordinary_scalar_e2e.py) | The fixture does not cross both text variants with both stores or exercise replacement of one with the other. Those scenarios need an explicit display and cross-catalog conflict policy before they can decide acceptance. Record reconstruction for an admitted family leaves other authoring writers, archive gaps and active package regeneration open. |
| ADR-074 U-FN-6 and U-FN-9. Ordinary Linux scoped syscall writer. | Ordinary authoring stages the admitted dependent read/write and descriptor/seek tails with no named text. It emits a returning `ScopedAbi` package call with seven ordered operands. The existing named adapter codec covers the three source arguments of read/write and restores the old dedicated `syscall_adapter` body. Library admission refuses that body as comparison-only. The ordinary dependent-comparison text accepts binding-only `Dependent` calls and also cannot reconstruct `ScopedAbi`. [Authoring](../draft/src/server/changes.rs) · [Ordinary projection](../draft/src/server/dependent_syscall.rs) · [Named adapter and comparison codecs](../draft/src/library/named_function_text.rs) · [Admission](../draft/src/library/canonical_ast/syscall_adapter.rs) · [Existing identity control](../draft/build/server/tests/active_linux_io_boundary_e2e.py) | A fresh Linux x86-64 read/write writer needs the persisted typed prototype and exact `builtin.syscall` requirement to reconstruct the existing ordinary body. A positive control must match the ordinary AST bytes, BodyHash and ImplHash after cold restore, while changed mode, count position, callee identity and target still fail their existing checks. Test the existing AST-only row's immutable reuse separately. The descriptor/seek roster and the dedicated comparison node do not establish that round trip. |
| ADR-073 U-IMP-6 and U-IMP-7, mandatory upgrade gate, and ADR-075 U-VER-5, U-VER-6 and U-VER-8. Selected imports, stale verification and replay. | Full validation checks declared dependency pins through the current catalog. The build walks target-reached callers, selects slots in each declaring owner and compares the complete build-input receipt. Commit reruns `verify_revision` and its dependency gate. The balance fixture pins a replacement, keeps the consumer's VersionHash, changes its build inputs, refuses the old receipt and checks failed replacement leaves the compatible selection usable. [Full selection](../draft/src/server/unified_resolution.rs) · [Reached selection and publication reconstruction](../draft/src/server/publication.rs) · [Verify and commit](../draft/src/server/lib.rs) · [Cold rebind fixture](../draft/build/server/tests/unified_balance_rebind_e2e.py) | Existing proof reuse is scoped to the unchanged modular caller premises and the newly checked provider. This trace does not establish general cross-backend reuse, all lifecycle roots or active Darwin replay. |
| ADR-075 atomic replacement and U067. Same-version live state. | Import enters the publication lock, rechecks the caller's `expected_current` and reconstructs the incoming manifest before activation. The ordinary optimistic comparison uses VersionHash and declared import pins. The identical-content reuse path compares carried tables. Transaction recovery distinguishes complete stored programs, and workspace drafts remember supersession. [Replacement and persistence](../draft/src/server/live_publication.rs) · [Comparison fields](../draft/src/server/publication_storage.rs) · [Concurrency and recovery tests](../draft/src/server/transaction_tests.rs) | Different carried display or verification-history bytes can share the public comparison tuple. The differing-version and differing-pin race tests do not establish the intended explicit-import contract for distinct stored predecessors sharing that tuple. This is a source and coverage boundary. No stale-overwrite outcome was reproduced. |
| ADR-079 and ADR-073/075 release replay. | `--migrate-unified-copy` verifies historical scope and supplied ABI/linkage evidence, orders providers before consumers, maps identities and reverifies a staged copy before its journaled swap. Its CLI test and the separate-process replay are development evidence. The PR inventory identifies candidate inputs without a designated release pair. The public release listing and remote tags were empty when checked. [CLI](../draft/src/server/main.rs) · [Conversion](../draft/src/server/migration.rs) · [CLI fixture](../draft/build/server/tests/unified_migration_cli.rs) · [Inventory](../draft/adr/implementation-073-075-migration-inventory.md) · [Release-only decision](../draft/adr/079-release-only-package-migration.md) | Map both endpoints to explicit release records and run the supported conversion, exact dependency and ABI checks, current verification and rollback only then. An ordinary exact import or commit within one format needs no release designation. |

[ADR-073](../draft/adr/073-unified-imports-and-foreign-calling-conventions.md#acceptance-tests)
also describes a two-convention acceptance case. Its decision currently
specifies the target's C convention and requires refusal of unsupported
conventions. A second supported convention would require its own
semantics and ABI evidence. The complete final trace must keep that
conditional case separate from the current C and unsupported-convention
tests.

The traced routes leave the final U141 mapping open. Finishing it requires
mapping each still-open normative route to its actual final implementation
and exact evidence, including the remaining named writers, replay input
matrix, target support and applicable release conversion. Mermaid
rendering was not checked.

## Three archived framing call arguments

An independent U018 check at
[`73269cf80794a29bd0b19b5ce92886d35e3b8576`](https://github.com/aivibeflow/LLMLang/commit/73269cf80794a29bd0b19b5ce92886d35e3b8576)
reopens the archived source and exact callee prototypes for three
`expected a complete byte view or Usize input` refusals. Positions
are one-based within the stored canonical bodies. The caller and
callee prefixes below are expanded in the reproduction test. [Archive](../draft/build/server/tests/fixtures/bootstrap_spg_framing/functions.json)
· [Coverage snapshot](../draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
· [Focused checks](../draft/build/library/tests/framing_borrowed_arguments.rs)

| Caller and position | Exact callee and first argument | Second argument |
| --- | --- | --- |
| `b2879250…` at 9:154 | `d16444f4…`, identifier check with `&name[prefix..]` | `stdlib_enum` Bool binding |
| `dcba8f54…` at 17:161 | `fec6b6e4…`, declaration renderer with `&record[start..end]` | `link` shared binding |
| `fec6b6e4…` at 9:154 | `d16444f4…`, first identifier check with `&name[7..]` | Literal `true` |

The callable source fallback refuses each inline range. The separate
canonical checker accepts its typed USize bounds inside a length
expression and rejects a signed I32 start. Each exact direct call
accepts a whole shared binding and independently refuses the inline
range with `invalid direct byte input or borrow`. [Callable source gate](../draft/src/server/callable_source/borrowed.rs)
· [Canonical call gate](../draft/src/library/canonical_ast/direct_call.rs)

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/library/Cargo.toml \
  --test framing_borrowed_arguments
```

The next comparison must extend both pin- and role-specific checks
to the two suffix sites and the bounded declaration window. The
identifier source reader also needs to preserve the exact Bool
binding at `b2879250…`, since its current rule requires a literal.
Keep evaluation inside the original guards and verify the actual byte
ranges and selected providers. The complete historical and ordinary
body projections still need to agree before any inventory row can
change.
