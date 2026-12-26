# ADR-073/074/075 Implementation Plan

Use U001–U150 for references from [other plans](PLAN.md#implementation-plans).
Dependencies are explicit, with inclusive ranges. Task order adds no edges.
Scope follows [ADR-073](draft/adr/073-unified-imports-and-foreign-calling-conventions.md),
[ADR-074](draft/adr/074-bodyhash-and-duplicate-discovery.md) and
[ADR-075](draft/adr/075-content-addressed-binding-versions.md). Historical
inputs retain their original identity formulas.

The [2026-12-15 audit](review/2026-12-15-plan-adr-audit.md) checks each
criterion at `933825c`. The table includes the subsequent
[fixes and regression tests](review/2026-12-15-plan-adr-audit.md#implementation-follow-up). See the
[earlier findings](review/2026-12-15-pr-1069-follow-up.md) and
[prior evidence log](https://github.com/aivibeflow/LLMLang/blob/933825c580ed74e9f4f33ac5352d17f0e99549e9/plan-adr.md)
for historical implementation details and measurements.
The [20 December audit addendum](review/2026-12-20-unified-a6bd5162-audit-addendum.md)
traces the changed renderer, validator, receipt and ABI boundaries at
`a6bd5162`.

**DONE** requires evidence for the stated criterion within its profile.
**PARTIAL** identifies a verified subset and the remaining work.
**NOT VERIFIED** means the required result has no qualifying demonstration.
A successful conformance test does not enable production adoption.
Recheck U140 and U145 on every intended final candidate.

Task totals by recorded status — 86 DONE, 63 PARTIAL, 1 NOT VERIFIED.

### Current publication model

The owner withdrew the whole-package identity still present at `fd1a9c81`.
The current criteria below supersede that part of the earlier audit.
U021–022, U063–070, U081–086, U103, U115–116 and U130 retain their numbers,
dependencies and coverage. Check exact inputs directly. The static variable
identity formula remains open. The implementation's existing experimental
formula supports conformance tests only.

The unified [table schema](draft/build/library/proto/spg.proto) and
[storage schema](draft/build/library/proto/storage.proto) encode objects as
Protobuf, including semantic bodies, selected manifests, indexes and
metadata. File and SQLite stores also use Protobuf for state and pending
transactions containing unified data. The logical hash projections, MCP
transport and optional human-readable inspection output have independent
encoding rules. Historical inputs retain their own profile and bytes.

## Critical path to review readiness

The [live named-body check](draft/reports/implementation-073-075-live-named.md)
reconciles U018, U026, U030, U031, U035, U038 and U150 with the
AG-2 and AG-3 requirements. The default daemon can inspect the selected
graph. The [generic sum checks](draft/reports/implementation-073-075-parametric-sums.md)
extend U005, U008–009, U011–012 and U014 with by-value Option and Result
declarations. The [explicit caller checks](draft/reports/implementation-073-075-sum-calls.md)
exercise closed instances, exact import replacement and standalone-call
refusals. Concrete-signature discovery still skips generics. The production
adoption gate and U147 remain open.

The [current readiness evidence ledger](draft/reports/implementation-073-075-readiness.md)
tracks the remaining criteria, the active Linux dependency and consumer
replay, and the distinct historical comparison and named-text evidence.
The [Linux replay](draft/reports/implementation-073-075-readiness.md#current-linux-dependency-and-consumer-replay)
adds two independent current-profile authorings and cold replay of the
shipped greeting against the bootstrap stdlib, including all five
process cases and two stale-pin refusals. It covers 57 named records
across the selected base and consumer. This extends U124, U126, U127,
U149 and U150 within that exact package scope.
The [maintained Linux roster replay](draft/reports/implementation-073-075-readiness.md#maintained-linux-package-roster)
extends the checked consumer evidence to the selected compiler, the
four stdio forwards, the Linux network package and a framing slice.
[Public File.open](draft/reports/implementation-073-075-readiness.md#public-fileopen-boundary-and-current-stdio-consumers)
now passes a focused Linux File/O0 replay with caller-owned stat and
fstat outputs, the greeting and four stdio forwards. The two metadata
premises remain conditional. The combined cold matrix, remaining
package roster and full catalog review are still open.
The [combined Linux replay](draft/reports/implementation-073-075-readiness.md#combined-linux-file-providers-and-consumers)
checks exact provider versions, imports and 91 selected named rows
across nine publications, including the compiler, File and vector
providers, greeting, stdio, framing, network and SIMD stores. The full historical inventory remains separate
from the current named-body evidence.

1. Recheck Required CI against the exact synthetic merge head and its
   `main` parent. Integrate current `main` into the draft branch with a
   normal merge when a fresh candidate needs it. Keep one coherent,
   locally verified change per push. U140, U145 and U147 use the resulting
   candidate and its own CI evidence.
2. Advance U018 and U149 by shared failure class. Compare complete
   canonical bodies and preserve exact contracts, signatures, imports and
   implementation pins. Record measured equivalence and regeneration
   separately from the remaining historical reader refusals and the ten
   declarations. Retain the first unresolved gate and work on an
   independent group when a language or catalog decision is required.
3. Regenerate Linux syscalls, stdlib and active consumers in dependency
   order. Resolve the actual byte-vector, structure, borrow and dependent
   buffer boundaries on selected inputs. Verify buffer extent, access
   and result bounds, then exercise the real I/O path from a clean
   catalog with exact and rejected pins. Reuse accepted rules and keep
   unapproved catalog facts out of publication. U124, U126 and U127
   require the active packages and their receipts.
4. Restore the active compiler from clean Git into cold storage under
   U128. Reproduce in two clean runs the dependency closure, selected
   identities, regenerated pins and outputs, and verify the resulting
   compiler through its normal bootstrap entry points. Complete the
   audits and evidence gates through U147 on the exact candidate.
   The maintainer tracks native Darwin validation separately under the
   [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149).
   Publication and native linkage still apply their full guards.


### PR 1069 evidence by revision

[Required CI 52015628531](https://github.com/aivibeflow/LLMLang/actions/runs/52015628531)
passed on the shared draft at `fd7f66b0`. The isolated
[07157e88 candidate](https://github.com/aivibeflow/LLMLang/commit/07157e88ff2f47460f351bcdc4baf445cdc0e888)
has separate local replay evidence and no matching PR run at this checkpoint.

| Revision | Evidence | Scope |
| --- | --- | --- |
| Shared · Linux descriptors | [Exact replay](tools/bootstrap/check_linux_descriptors.py) retains the [archive receipt](https://github.com/aivibeflow/LLMLang/blob/fd7f66b0282b3f53c840b006ae8bd5002171f9e5/draft/reports/implementation-080-linux-descriptors.json) and [8bec668b origin](draft/reports/implementation-080-linux-descriptors-origin-8bec668b.json). [Fresh qualification](https://github.com/aivibeflow/LLMLang/blob/fd7f66b0282b3f53c840b006ae8bd5002171f9e5/tools/bootstrap/qualify_linux_descriptors.py) writes `$work/qualified.json` after independent File and SQLite authoring and Git restore. | Keep new attempts bound to the measured tools. The [report](https://github.com/aivibeflow/LLMLang/blob/fd7f66b0282b3f53c840b006ae8bd5002171f9e5/draft/reports/implementation-080-linux-descriptors.md) records partial verification and unchecked native builds. Generic `File.read_exact` still lacks caller evidence. |
| Shared · [ADR-062](draft/adr/062-package-private-static-variables.md) | [Unified profile tests](draft/build/library/tests/unified_profile.rs) use `AddressStartup::ExactCalls` for cache reload, the 17-table round trip and same-version republication. `inline_address_initializers_are_refused_before_publication` rejects literals. [Independent vectors](tools/check_unified_vectors.py) reconstruct both constructor and required-contract pins. | These fixtures exercise the [current constructor subset](draft/reports/static-initializer-calls.md). General profile admission remains open. |
| Candidate · provider replacement | `draft/src/server/dependency_upgrade.rs::check_in` uses `Server::replacement_catalog` for incoming and nested proofs. [Repin replay](https://github.com/aivibeflow/LLMLang/blob/07157e88ff2f47460f351bcdc4baf445cdc0e888/draft/build/server/tests/maintained_syscall_repin_e2e.py) checks 11 typed requirements across nine callers in both stores. | A changed capability graph invalidates stale build inputs even with unchanged consumer VersionHash. No qualified release pair was exercised under [ADR-079](#release-and-development-scope). |
| Candidate · hosted Linux x86-64 | [Seed replay](https://github.com/aivibeflow/LLMLang/blob/07157e88ff2f47460f351bcdc4baf445cdc0e888/draft/build/server/tests/current_compiler_rust_seed_e2e.py) covered 35 members. `tools/bootstrap/rust_seed_rebuild.py` records three links and the common emitted source digest in `$work/build/rebuild.json`. | The [bootstrap plan](plan-bootstrap.md) still requires the C11 owned-buffer allocator contract and full compiler source and self-rebuild. Hosted source agreement alone cannot discharge those gates. |

Keep U141 and U142 for independent review of the completed implementation.
Recheck Required CI on the exact integrated head before evaluating U147.

### Canonical function text (150)

The [ADR-074 storage amendment](draft/adr/074-bodyhash-and-duplicate-discovery.md#identity-and-storage)
requires deterministic LLMLang text rendered from the name-preserving AST in the
unified Protobuf FUNCTIONS record. The separate canonical semantic
projection continues to normalize binding references for BodyHash. Existing
proof and native lowering use the reconstructed semantic AST. The nested-AST
wire tests remain baseline evidence. U150 replaces that experimental
encoding for the proposed profile. It also gates the end-to-end cold
restore criteria for both implementation batches.

The [ownership replay](draft/build/server/tests/unified_owned_byte_vec_e2e.py)
restores a consuming `ByteVec` move and the shared-to-owned copy through File
and SQLite at O0 and O3. It checks pointer identity across the move, rejects
reuse of a consumed binding and compares independent ASTs and BodyHashes.
Grouping the shared iterator operand in the checked copy also yields the
existing canonical text with the same local names. Reauthoring either
spelling preserves the previous publication and FUNCTIONS bytes.
The [bounded append replay](draft/build/server/tests/unified_stdlib_bounded_append_e2e.py)
uses the original stdlib contract and tests the preflight, early returns
and contents. Grouping the preflight expression and shared iterator
also replays the existing named text. Reauthoring either spelling keeps
the publication identity and the FUNCTIONS bytes.
The [range replay](draft/build/server/tests/unified_guarded_byte_range_e2e.py)
covers proper prefixes, bounded windows, open suffixes and empty literals.
An explicit `USize` length local and parenthesized window operands restore
the same AST and preserve authored names. The inline reader's existing
canonical spelling can also be produced from an inline authoring form with
explicit return and grouped bounds. The File and SQLite replays derive the
existing publication VersionHash and check 4,129 results per build at O0 and
O3 with the existing verification path. The [scalar replay](draft/build/server/tests/unified_size_spelling_e2e.py)
covers USize literals and casts, typed lets, nested branches, explicit
failure and runtime narrowing. The exact signatures and required call
references remain part of replay context.

The remaining paths that can write the experimental AST are:

| Producer | Remaining coverage | Work item |
| --- | --- | --- |
| [Guarded byte authoring](draft/src/server/changes.rs) | The shipped scans retain their named text. The exact fixed-length and mode-selected loop forms also accept named text for other pure predicates over the read byte, counter and optional mode. Alternate scan scaffolds and checked range spellings outside the shared named-text subset can still write AST. | 2–3. |
| [Owned byte and append authoring](draft/src/server/changes.rs) | Spellings outside the named renderer retain the independently checked AST. The consuming alias chain, copy and shipped append use named text. Copy authoring can recover its original named allocation and traversal after AST validation. Cold replay also covers equivalent tail and explicit returns, parenthesized moves and bare byte bindings in the existing loops. | 1 and 5. |
| [Ordinary scalar authoring](draft/src/server/changes.rs) | The ordinary synchronous IR forms tested here use named text, including scalar `ExitStatus` entries with direct and package calls. The producer retains AST where the exact signature or named replay cannot represent the admitted body. Callable-effect signatures stay outside this text slice. | 3 for ordinary flow. 9 for callable effects. |
| [Offline conversion rehearsal](draft/src/server/migration.rs) | Supported ordinary scalar bodies and local exact calls use the authoring text reader and printer after callee remapping. Cross-package direct pins still fail publication. An original group with one semantic implementation and distinct display names retains the experimental AST within that conversion. Hosted entry signatures outside the named reader still use AST. The four registered builtin wrappers and foreign conversion use text. A demonstrated release pair remains a separate ADR-079 requirement. | U144–U146, cross-cutting. |

The [builtin replay](draft/build/server/tests/unified_named_syscall_e2e.py)
restores the raw I64 syscall, trap and both errno slots from one clean Git
checkout. All four wrappers store their exact named tail and primitive
reference. The reconstruction checks the paired registration and provided
contract, the prototype and the canonical tail. The two errno slots have
the same signature, so substituting the reference for the other slot still
fails the text check. Native O0 and O3 builds preserve the export set,
exercise the public syscall's socket-pair read and write paths and
observe `SIGABRT` in a child process calling the trap. The errno slots
remain source operations instantiated in LLMLang callers. Existing
AST-only rows are reused only if their semantic fields match exactly.
This evidence preserves the separate
ADR-059 approval requirement for dependent read/write consumers.

The [ordinary syscall text decoder](draft/src/library/named_function_text/ordinary_syscall.rs)
reconstructs all seven reviewed Linux wrappers with the exact caller
prototype and `builtin.syscall` reference. `read`, `write`, `open`, `close`,
`lseek`, `fcntl` and `openat` share the [typed ABI projection](draft/src/library/canonical_ast/scoped_syscall.rs).
The seven raw operands retain the exact buffer count and role, C-string
address conversion, or descriptor and signed offset as appropriate. The
normal writer checks reconstruction against the ordinary authoring AST.
The codec re-encodes existing AST rows without changing their bytes.
Exact reauthoring preserves all seven existing AST rows in File and
SQLite. Fresh authoring and clean Git restoration in both backends
preserve all seven semantic identities through the
[Linux I/O regenerator](tools/bootstrap/regenerate_linux_io.py).
The same replay recovers all three package VersionHashes, their imports,
exports and O0/O3 build inputs. Native observations match the previous
fixed-array checkpoint. Only the `syscalls` function dump and index
change for the new text, with a separate regenerated `builtin` obligation
dump and index. The [presentation replacement check](draft/build/server/tests/active_linux_transfer_presentation_e2e.py)
imports the two distinct archives under the same version and pins on
File and SQLite. Implicit replacement conflicts. Passing the current
publication inputs explicitly permits the AST-to-text-to-AST sequence.
The prior workspace stays superseded even after the original presentation
returns. The final display policy and concurrent exact-content comparison
for equivalent versions remain open.

The [guarded framing replay](draft/build/server/tests/unified_guarded_byte_read_e2e.py)
stores both shipped scan bodies with their original parameter and local
names. The named reader restores the exact guards, byte counter, read
order and short-circuit predicates. A changed guard or predicate in the
stored text fails to reconstruct. The File authoring store and cold
SQLite import preserve the existing BodyHashes and execute the 1,813
oracle inputs per build at O0 and O3. Stage 0 checks those same inputs
from the cold package. The replay also builds a fixed-length scan with a
numeric byte threshold and a mode-selected scan with a position-dependent
predicate. It checks their named text and semantic rows after cold import and
exercises length rejection, first-byte rejection and the final iteration.
The [wire tests](draft/src/library/record.rs) reject a changed bound, a changed
predicate under the same identity, an out-of-range byte literal and a second
indexed read in the predicate.

The [storage decoder](draft/src/library/record.rs) preserves existing
AST rows. Saving one of those immutable rows retains its original
encoding. Functions that still fail authoring admission do not have a
storage fallback.

The [offline scalar fixture](draft/src/server/migration/tests.rs)
checks a Protobuf round trip, independent canonical identity preimages,
historical and restored arithmetic results including overflow, and
unchanged source package bytes. The proved subtraction caller checks the
remapped callee, ordered arguments and independently encoded identities
after reload. Reversing its arguments fails verification and leaves the
state and package tree unchanged. This evidence uses fixed fixture inputs
under ADR-079.
Display conflicts across independently published packages remain open.
The offline rehearsal reports within-package name collisions in
`named_text_conflicts`, ordered by historical snapshot, converted ImplHash
and historical ImplHash. Each value is a rendered candidate text. The report
is separate from the durable migration mapping and from FUNCTIONS. The
`identical_converted_payloads_collapse_into_one_implementation` fixture
submits both orders of the same two named bodies, checks the separate
operator control, and prints the sorted report for reproduction.

```sh
cargo test --locked --features unified-conformance --manifest-path draft/build/server/Cargo.toml \
  --lib identical_converted_payloads_collapse_into_one_implementation -- --nocapture
```

The existing [pure MCP entry example](draft/build/server/tests/unified_cycle_e2e.py)
also runs through the [named-text replay](draft/build/server/tests/unified_ordinary_scalar_e2e.py).
Its exact `() -> ExitStatus` signature and local name survive a Git checkout
and File/SQLite import. The independently projected I32 body keeps both
call requirements and their argument order. All four native builds at
O0/O3 exit with status 3.

The [compound replay](draft/build/server/tests/unified_compound_text_e2e.py)
checks a move into a local followed by a read of the exact shipped
`DecimalDigits` field. It also checks closed `Option<Bool>` and
`Result<Bool, I32>` propagation with `?`, exact payload types and named
`Some`/`Ok` construction. The typed projection and named-text replay agree
through MCP authoring, verification, publication, cold Git import and
native File/SQLite O0/O3 execution. The fixtures check empty/error paths,
including unchanged negative and boundary I32 values, and reject changed
payloads, variants and record ownership. Resource-bearing sum propagation
remains open.

The [decimal record replay](draft/build/server/tests/unified_decimal_suffix_e2e.py)
publishes the shipped `stdlib.decimal_digits` with all twenty authored
initializers and its unchanged `record_result` contract. The named reader
reconstructs initializer order and the result TypeHash. Package validation
resolves that type against the exact SysV LayoutHash and the declaration's
complete set of fields. The existing solver verifies the unsigned arithmetic,
narrowing and per-field postconditions. Reordering evaluation changes BodyHash.
Swapping same-typed field values fails the original contract.

The same replay separately checks a plain noncopyable record constructed and
returned through one named binding. The native probe reads the returned fields,
passes the shipped decimal result to the proved suffix writer and tests the
exact named field reader. File and SQLite restore and link both forms from clean
Git at O0/O3. This covers returned plain records with unsigned arithmetic fields
and one local ownership transfer. Nested, resource-bearing and general record
constructors remain open.

#### Named catalog replay (018, 150)

Run these checks from the repository root. The catalog test authenticates
the original inventory and prints separate counts for the named replay.

```sh
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- \
    --nocapture every_shipped_row named_lowering_catalog named_framing_gap archived_identity_named \
    framing_program_binding five_archived_float archived_f16c_preserves archived_rounder_sources \
    archived_round_cast the_shipped_darwin_io named_body_text
python3 -B draft/build/server/tests/framing_identity_reference.py
python3 -B draft/build/server/tests/darwin_variadic_abi_witness.py
python3 -B draft/build/server/tests/sockaddr_projection_reference.py
python3 -B tools/check_unified_coverage.py
```

The [catalog test](draft/src/server/float_oracle.rs) visits all 694 rows.
The [compound printer](draft/src/library/named_function_text/compound.rs)
renders 326 original syntax trees. The [syscall reader](draft/src/server/syscall_projection.rs)
handles the other 358 executable bodies, including five that use `type`
as a parameter. The [syntax check](draft/src/server/named_catalog.rs)
preserves identifiers, expression grouping, literal values and reference
order through a second parse and print. The syscall check compares the
typed adapter, BodyHash and ImplHash after replay.

The [independent lowerings](draft/src/server/native.rs) cover all 322
ordinary executable rows with the original signatures, target scopes and
dependency selections. Each replay starts with empty lowering state and
compares the emitted tree, resolved edges, syscalls, pending dependencies
and runtime requirements. Together with four primitive wrappers and
358 syscall adapters, this accounts for all 684 executable rows.
The [Darwin migration test](draft/src/server/migration/tests.rs) separately
checks ten declaration prototypes and their C ABI against the reopened
records, named text, inspector and recomputed hashes. The two `fcntl`
prototypes share one declaration body, giving nine distinct BodyHashes.
Changing the library name invalidates the named declaration. This check
does not execute a Darwin binary.

Of the 676 historical pairs, 533 reproduce the matched BodyHash from
printed text. These comprise the 358 syscall adapters, 129 rows checked
by the general classifier and 46 with a matching callable projection.
For the remaining 143 pairs, the catalog reruns the specialized
comparisons with the printed lowering inputs. Two socket-address rows
go through the [exact layout readers](draft/src/server/layout_projection.rs).
The other 141 use the native comparison harness. The archived
package and identity checks keep their original bytes. The harness
records which implementations reach the second lowering. Some readers
compare the exact emitted Rust tokens. Only after matching the entire
lowered tree and edges does the harness restore the archived optional
commas and literal escapes on that output. The two runs must reproduce
the same pair map. A missing replay fails the test. These specialized
checks do not extend the general callable parser or proof fragment.
That baseline reproduced the eight missing projections and five
historical refusals separately. The [framing follow-up](#historical-framing-body-correspondence-018-150)
records the three additional matches.

The [framing reference check](draft/src/server/framing_projection.rs)
re-resolves the eight historical gaps from named text and compares all
73 call obligations with the package records. The [identity builder](draft/src/server/framing_structure_shape_archive_comparison.rs)
also compares the emitted native function, original source and reprinted
body under the original three vector references and raw digest pin.
The [independent encoding](draft/build/server/tests/framing_identity_reference.py)
pairs implementation `ac8883388387438586d43ffdf1d6ab50231e77fefd8ca85e1fad7252c553d65c`
with BodyHash `16fba1fe7a9431349118c54c5786eb3bf66cd260363d0f64db1165a118d5ca74`.
The comparison representation must fail storage and both graph readers.
The [server and stage0 replay](draft/build/server/tests/unified_framing_vector_e2e.py)
still refuses raw digest `b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9`
in its unmodified historical spelling and pin set.

The ordinary [byte program test](draft/build/server/tests/unified_byte_program_e2e.py)
uses the active `USize` spelling. It retains the raw digest signature
and empty contract. The [checker](draft/src/library/canonical_ast/byte_program/check.rs)
tracks unsigned ranges, loop strides, immutable length relationships,
buffer roles and direct calls. The original syntax supplies the printed
names. Lexical slots supply the canonical body. Verification, publication,
fresh file and SQLite Git imports and O0/O3 builds reproduce these pairs.

| Active implementation | BodyHash |
| --- | --- |
| `1860f6b1025b983962c2cd3b745da0d0bdd7ced47e9f19ed3254f76c28ec868c` | `5e7b58221b8c51756ada095f0315a4b91274cffa63ee50cd66c441903c9a42d5` |
| `7d816a69d277abd47511c8aa0049d757e293013e51927fe5171fb1b8a71189f8` | `e5b3052a243d48944db55976ab8599b52540b4429bd3a468660432e18d592121` |

The second row calls the first under its new portable pin. Each build
checks 134 complete SHA-256 outputs against Python hashlib, invalid
input and output lengths, unchanged sentinel bytes and a separate
reverse-copy program. These tests do not establish a cryptographic
proof or change the historical comparison inventory.

The [active identity builder](draft/build/server/tests/unified_byte_builder_e2e.py)
uses the new digest pin and the same signature and contract as
`ac8883388387438586d43ffdf1d6ab50231e77fefd8ca85e1fad7252c553d65c`.
It uses Linux x86-64 scope for the three selected generic providers.
Its implementation is `ebd96af206276e6b92ec1bd12fa335fd88fe8f97918aa6f93a0aae4bc4ca0fb2`
and its BodyHash is `e052d307abf25f6659bbf62769fcf6ded12638daefde2d361be8d4967c897b7c`.
The byte program checker validates ownership and nibble indexing.
Dependency verification requires the existing ordered sequence proofs
for clone, append and push. Both stores must recover the same named
records and O0/O3 provider bindings. The native witness checks empty,
binary and split inputs and the over-limit empty-vector return.

The [active record replay](draft/build/server/tests/unified_record_program_e2e.py)
authors four renderers and sixteen dependencies using ordinary MCP edits.
The [inputs](draft/build/server/tests/byte_record_sources.py) retain the
historical function declarations and empty contract on Linux x86-64.
They use explicit window guards, bounded decoder and renderer loops,
active size spelling and freshly computed callee pins. The checker tracks
the lexical slots in each ordering comparison and drops bounds across
writes. Direct calls require exact parameter and result types, provider
contracts and selected bindings for scoped targets. All twenty named
records must survive publication, Git export and fresh SQLite import.
The cold O0 build checks eleven valid cases and eleven changed keys against
both independent JSON and the archived stage0 executable functions.

| Renderer | Active implementation | BodyHash |
| --- | --- | --- |
| Constant | `78c46fc939046be222718353b59b4de0b20bc566ec34f55e49286f1eae421eb6` | `7fe13a8c77e1b2a53ac52878425aee28a9bea098f6516f90ce50e4ef2a07eda3` |
| Rule | `b4c4f6be7da5a6dc53576221937f6081f7bfd5c82af6b7c1ee217de5b63e5a66` | `c8cbae7a79fcd17c4e033337683e5491af93b5a392bd7e8ec76f7c9f7a9d2456` |
| Structure | `2b1ec2d7cb968dab7c3a266b6a0d0c8407ac21fbddd75416de08cce57b4652a8` | `c0fcfb8ce4bf58b122ea6c2fe5b26e55fb48d39f11bf771c0cfe8b6083a6b76f` |
| Declaration | `9211c16bf710ae0d959bc0a784bd1444fdb213ec5065c32f87c2f22aa66becde` | `3860932fe13769c462b80946d5925fde917ad9d3aef624544178b2ead4b44afe` |

The [ordinary admission probes](draft/build/server/tests/unified_archived_body_boundaries_e2e.py)
retain the six negative controls with historical pins and active size
spelling. The launch dispatcher reaches 7 direct and 54 total callees.
The command dispatcher reaches 24 direct and 52 total callees. Both
depend on the file reader `1fad70e0` and stdout writer `0f725211`.

The [scoped File replay](draft/build/server/tests/unified_file_buffer_e2e.py)
takes the server and the current Linux open catalog as arguments. Its
optional `--stage0` argument adds the twenty record programs to the same
workspace. Both I/O helpers require the exact Linux x86-64 open provider.
The reader retains the selected OpenOptions declaration and the read
prefix contract. It retries interrupted reads into the exclusive unused
suffix and distinguishes failure, full buffer and EOF. The writer
propagates acquisition and write failures. Verification replays the
imported C-string helper with its owner's local bindings and pinned abort
edge, then checks both assembled functions and the selected File drop.
The native witness compares binary bytes, guard bytes, EOF and error
statuses and descriptor counts across repeated calls after cold import.

| Active helper | Implementation | BodyHash |
| --- | --- | --- |
| Reader | `55587ba6b58db6d332908f1da4f18f91251d09c562fc2ab1ece18ad2e74375c3` | `cc5337169421b6e16457646ea438c3bdbe2378d58b1f0de59bb39f89a1e87944` |
| Writer | `4b741ecf4fce02339194368fea54515e45b3e0cb342469ad7393e05fbd74e787` | `64c672df44d88490d01f521e3ae9e7ff9ea112cbe3aaf42416ee5ce3539fcb20` |

The [dispatcher inventory](draft/build/server/tests/framing_dispatch_graph.py)
resolves each literal implementation and contract against the archived
functions, then resolves the eight imported interfaces against the
manifest's stdlib version and target. Its 856 call sites match all 233
distinct compatibility obligations. The inventory includes both roots
and the 53 other functions. A historical match says nothing about current
admission.

The [active dependency replay](draft/build/server/tests/unified_framing_dispatch_e2e.py)
takes the unified server, Linux open catalog and stage0 executable. It
uses [active inputs](draft/build/server/tests/framing_dispatch_sources.py)
with explicit bounds on decoded windows and counted loops. Each body
retains the direct calls it needs, with the selected active implementation
and exact contract. The test derives each layer's pins via MCP. The
optional `--output` report can serve as `--prior` to batch a later run.
A batched run checks each implementation returned by the server against
its prior pin. The [native witness](draft/build/server/tests/framing_dispatch_witness.py)
compares nested renderers, field spans, packed indexes, label writes
and overlapping decompression against independently emitted stage0 code.

Two File authoring runs produced the 53-helper version
`75a3dbfe4c9a3d5d88e952d98cb4321da17429308242f683ed218c2d5dce1392`.
The cold SQLite O0 build retained the same inputs and generated-source SHA-256
`f4c9f5095635a3d7927a83a5cffa165a32c833c7a5615992b0edc2cb98fd5c04`.
The active graph has 111 stored compatibility obligations and 83 distinct
generic vector dependencies. Each of the 97 vector sites has a matching
body and public sequence proof. Four other package sites are the File
acquisitions and transfers. All 53 BodyHashes and implementation pins
are recomputed from stored records. Five functions are portable and 48
use Linux x86-64. Five signatures use active USize spelling in place of
historical Usize.

Workspace verification returned `PARTIALLY_VERIFIED` with no failures.
The File buffer checks are conditional. The other 51 helpers have no
behavioral obligations. The cold build reports `unchecked`. Running the
witness checks concrete behavior and does not establish a proof for every
input.

The [exclusive transfer probe](draft/build/server/tests/unified_framing_transfer_e2e.py)
calls the reader and decompressor from a single checked function.
An exclusive argument can be reborrowed for one initializer. It cannot
alias a shared argument, enter a guard or index, or escape in the result.
The caller retains the two direct pins. The reader owns the open and read
bindings. The probe checks truncated input, saturated buffers, missing
files, output sentinels and descriptor counts.

The [checked stream projection](draft/src/library/canonical_ast/dispatch.rs)
and [binding selection](draft/src/server/stream_dispatch.rs) admit both
roots in an active Linux x86-64 graph. The historical command has empty
target fields. Its active counterpart explicitly selects Linux x86-64
because it invokes scoped File providers. The original unscoped proposal
remains refused. The command takes a USize count
and seven ByteSlices and returns I32. Its active input makes the U8
type of `wire_mode` explicit. Named source keeps local identifiers.
The anonymous projection records lexical slots, typed subtrees,
provider requirements and direct pins. Storage and native lowering
replay the named tree against that projection. The command reserves
the 1,052,704-byte compressed buffer and 1,048,576-byte output on the
heap under a four MiB aggregate fixed-buffer limit. Reads borrow the
File and a checked mutable window. The generated program retains
interrupted-read retry, export-specific failures and scope cleanup.
The entry iterates four members and forwards the command status.

| Historical root | Active implementation | Active BodyHash |
| --- | --- | --- |
| Command `4ed2e20c` | `63e2cffd3879c2321aec760c413b42e2beb5ebdb1985236cf6e8de47fb3b3ebf` | `3d7eddb03364ae7861aaa29aa49bb47c8490e0bc3f2ac1d9f64dfffdf781b1c0` |
| Launch `22859e6a` | `123d87d4b78f7ef71dbbe1e1d3e5e6933ac1c00209686ee28f727613e60359ed` | `987ba4c8cc7f4e148f9105080ce0e84041c45a4532be0b7747b92bc4ad1cf708` |

The 55-function publication has VersionHash
`91dceef42881c658133b83646c35a354a0094ea74d5818e18cc1a3239c082b39`.
The File O0 build and cold SQLite rebuild matched all build inputs,
including generated-source SHA-256
`bb04522f4939c651917e401a2f11afd3fb27f3f5ef9d9a2abd0d9a4bb2a83de3`.
All 147 compatibility obligations and 86 distinct generic dependencies
match the active calls. The 109 package sites cover 100 vector requirements
and nine File requirements. The read compatibility runs for the reader
and command are `PROVED_UNDER_ASSUMPTION`. Workspace verification remains
`PARTIALLY_VERIFIED` with 51 functions lacking behavioral obligations.
The ordinary build response labels the artifact `unchecked`.
The [executable controls](draft/build/server/tests/framing_dispatch_roots.py)
compare output and status with a separate stage0 executable. They cover
valid and malformed frames, insufficient capacity, pin mismatches,
restricted descriptor availability and field export from each member.
These active identities leave the eight historical comparison rows open.

For a reproducible bundle, extract the four historical package directories
from the same commit. The replay uses a separate temporary checkout for
cold SQLite import. Use `--helpers-only` for the earlier library witness.

```sh
bundle=$(mktemp -d)
git archive 5b1f6a97edac5af38715d53ee8def26f4e804163 \
  draft/packages/builtin draft/packages/syscalls draft/packages/stdlib \
  draft/packages/bootstrap_scalar | tar -x -C "$bundle" --strip-components=2
python3 -B draft/build/server/tests/unified_framing_dispatch_e2e.py \
  "$server" "$linux_open_catalog" "$stage0" --bundle "$bundle" --output "$report"
```

#### Pre-release framing replacement (018, 147)

The [current framing publication](draft/packages/bootstrap_spg_framing/README.md)
replaces all 55 implementations in one Linux selection. The V15 comparison
fixture still accounts for 55 of 694 historical rows. Its five refused
bodies have distinct corrected implementations. Keep the 679 historical
matches, five refusals and ten declarations separate from the active checks.

| Gate | Focused check and remaining work |
| --- | --- |
| AG-2 | Check all 55 replacements against current contracts and exact local edges. Preserve the five refusal controls. Check unchanged supported programs across the remaining profiles. |
| AG-3 | Keep the default authoring and build gate. This selection covers only admitted Linux framing constructs. Edition-wide family admission remains open. |
| AG-4 | Reconstruct the selected version, bindings and exact provider graph on import. Repeat across other profile selections including same-version dependency changes. |
| AG-5 | No released endpoints exist. Retain codec vectors and unknown-profile refusals. Verify release conversion and rollback when a real pair exists. |
| AG-6 | Exercise File and SQLite import, restart, named text, call obligations, indexes and stale receipts. Extend these controls to the other publications. |
| AG-7 | Recompute all framing source identities from binary records. Independent cross-toolchain vectors for the complete profile remain required. |

The [MCP replay](draft/build/server/tests/current_framing_catalog_e2e.py)
checks this selection only. Conditional File and syscall assumptions,
foreign and hardware evidence and U147 remain open.

#### Historical framing body correspondence (018, 150)

The integrated fifth-stage snapshot had 676 equivalent rows. These three
additional matches bring it to 679 of 694, with 10 declarations and
five historical framing refusals. See the [current framing disposition](#pre-release-framing-replacement-018-147) for their separate correction checks.

On the isolated framing base the previous 671 pairs become 674.
The classifier reports 146 native comparison replays including these
three checked projections. The 528 syscall, classifier and callable
replays are unchanged. Strict completion still fails on five framing
rows and the five old frontend libm refusals on this base. The
[typed comparison](draft/src/server/framing_projection/checked.rs)
rechecks all eight original gaps from the archived Linux lowering, the
published named body and the printed original tree. Each row retains its
signature, scope, implementation identity, empty contract and resolved
obligations. The historical emitted alias `type Usize = usize` supplies
the word type. The syntax visitor translates only type nodes to today's
`USize` spelling. The named printers retain binders and literal payloads.
The three successes must agree on the complete checked AST, decoded
references, wire round trip and BodyHash. The old comparison-only
encodings remain separate and unavailable for storage.

| Original implementation prefix | Edges | Result on the original pins |
| --- | ---: | --- |
| `22859e6a` | 7 | Launch BodyHash `674ba26523d54f3c7ce37299bbdc00363b0e7199c899f14931266160271813b7`. The command dependency remains unresolved for checked execution. |
| `4ed2e20c` | 32 | The options expression uses archived record `febd06e3`. Active File dispatch requires `2a72ee77`. Replacing the record would change the selected type. |
| `ac888338` | 4 | Builder BodyHash `7bf99ccb9e161a771dc74ba061f731f3bdda889d3fb198c7cd3a70912dc9f02f`. The direct transform is `b137446b`, with the original three vector interfaces. |
| `b137446b` | 0 | Digest BodyHash `5e7b58221b8c51756ada095f0315a4b91274cffa63ee50cd66c441903c9a42d5`. The later implementation `1860f6b1` reproduces that body hash. |
| `b2879250` | 8 | Unsupported byte-program syntax. With empty fields, the first call to `01cca030` passes field 1. The callee computes base 8 and reads `fields[8]` without a length precondition. |
| `b8c5dde5` | 6 | Unproved shared window in slot 0 after reading the packed kind. |
| `dcba8f54` | 9 | The loop tests cursor, assigns it from a packed field and increments count. The checked counted-loop rule requires the tested counter to advance. The nondeclaration path also slices before proving the end bound. |
| `fec6b6e4` | 7 | Unsupported byte-program syntax including a sentinel loop with break. The first name window also lacks a contract bound. |

For the two 132-byte record prefixes with valid header and hex fields,
the empty contract of `49990f8e` permits the hypothetical return
`34 | (133 << 8)`. The low tag passes and the slice is `133..133`.
For the structure name on empty input, `10 | (1 << 8)` gives `1..1`.
These are countermodels to inference from the callee contract alone.
The original field reader returns zero at end of input. Inferring a
stronger postcondition would require a separate proof.

The [HTTP check](draft/build/server/tests/unified_historical_framing_e2e.py)
submits all eight unchanged sources against the reviewed vector catalog,
checks the first authoring refusal and unchanged workspace revision, then
authors, verifies, publishes and cold-imports the admitted byte programs
separately. Linux O0 runs compare output with independent witnesses. The
active builder calls `1860f6b1` and has a different BodyHash. None of
these comparisons authorizes archived graph imports, supplies an external
File or syscall proof, or qualifies the native backend.

```sh
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- \
    framing_projection:: archived_identity_named every_shipped_row_has_an_explicit_equivalence_classification
python3 -B draft/build/server/tests/unified_historical_framing_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B tools/check_unified_coverage.py --require-complete
```

The [five-row readiness map](draft/build/server/tests/fixtures/framing_readiness.json)
pairs those remaining historical gaps with existing implementations in
publication `f405fb93` from the [55-function replay](draft/build/server/tests/unified_framing_dispatch_e2e.py)
with `--refusals`. Original source rows have no stored BodyHash. Each
active counterpart passed body conformance, public refinement and call
refinement. The 62 historical calls correspond to 47 active call
obligations and 15 separately checked vector dependencies. Both File
open contracts are empty, but signature and interface hashes differ.
The historical provider cannot satisfy the active requirement.

With a 66-byte zero record, empty fields and false enum flag, the
historical constant renderer reads index 8 through its first span
call. The active guard returns an empty vector for fewer than 24 field
bytes. This witness follows the source directly. The active rule checks
the window end, and both structure readers check cursor bounds in
counted loops. The native controls replay selected-fields and successful
and failed resolution on the active executable. None establishes
historical equality. All five remain open for AG-2 and AG-3.

#### Active framing contracts and verification limits

Pass `--refusals` to the command above to author a new 55-function
edition. The [contract roster](draft/build/server/tests/framing_refusals.py)
indexes the immutable source rows by unique four-digit prefix. The
generated report maps each to its exact predicate, contract hash and
implementation hash in `verified_contracts`. Every supplied pin is
checked against MCP.
The original edition and the historical package files remain unchanged.

These are guarantees on normal returns. Callers may still supply malformed
frames, truncated keys or short buffers. A success precondition would
exclude the very inputs the parser must reject. The contract is therefore
an `ensures` implication. In `reject_unless`, `nI` is argument I's byte
length, `xI` its unsigned value and `bI[J]` byte J. Outside the specified
domain the result must be zero, false or empty without writing a mutable
argument. For example, the block decoder rejects compressed lengths
outside 1 through 1,052,704 or output capacities outside 1 through
1,048,576. The two record renderers require 132 through 8,192 bytes and
the four tag and length bytes at offsets 0, 1, 66 and 67.

The [byte program verifier](draft/src/library/canonical_ast/byte_program/refusal.rs)
rechecks the typed program before deriving its path conditions. An
unmodeled test has a fresh arbitrary value. Reaching an unmodeled effect
or tail on a prohibited input leaves a counterexample possible. The
[loop checks](draft/src/library/canonical_ast/byte_program/refusal/count.rs)
establish two further properties. `cursor_or_zero(128)` bounds a nonzero
cursor by 128 and strictly below input length. `framed_count_or_zero(41)`
rejects missing opening brace, closing brace or final newline and bounds
a nonzero one-based count by one plus the number of complete 41-byte
entries that fit. The count proof checks the initial value, every nested
write and exit, the capacity guard and the final increment.

The [scalar verifier](draft/src/server/sequence_proof/framing.rs) checks
guard exits, the comparator's three allowed results, empty UTF-8 input,
exact path and content-envelope bytes. The digest renderer and shape
renderer return empty or exactly 64 bytes. The active sources short-circuit
empty wire fields, wrong key lengths and invalid shape lengths before
further work. The rules retain the selected vector provider obligations.

The [classification checks](draft/src/server/sequence_proof/framing/classification.rs)
compare the 40-byte header with a little-endian bit-vector specification,
including both nonzero bounds and the packed result. The two scans consume
one byte per iteration. Their accepted prefixes consist of exactly the
lowercase hex class, or the identifier class with its case flag and
first-byte restriction. The final lengths are 64 and 1 through 64.

The [append proofs](draft/src/server/sequence_proof/framing/render.rs)
check the entire decimal or JSON string suffix. Decimal extraction leaves
the quotient after each digit and pushes the saved digits in reverse
order, including a single zero for zero. Signed inputs use ZigZag
decoding. For strings the scanner's false branch returns an empty vector.
On its true branch the proof checks both quotes and the first matching
escape arm for all 256 bytes. This is conditional on the scanner result.
The [literal record proof](draft/src/library/canonical_ast/byte_program/refusal/literal.rs)
checks the complete I32 and U16 literal object. Each of one to five
canonical varint groups contributes seven disjoint low bits. The last
group must terminate and cannot be redundant. The resulting scalar
must fit its tag. The verifier checks the type label, sign, digit positions,
leading zero suppression and JSON delimiters. Invalid encodings return
empty. These proofs concern source operations on normal return.

The [dispatch proof](draft/src/library/canonical_ast/dispatch/assurance.rs)
checks guarded argument slicing, internal command exclusion and the
selected-field key permutation. Given successful validation guards, the
catalog visits all four directories in order. Bundle export visits the
other three in order and processes the selected directory last. Each
regular call advances by one on zero and immediately forwards nonzero
status. The terminal call returns its status directly. File and member
validation can stop the traversal early with 1 or 2. Command returns
are confined to 0, 1 and 2. The direct write match maps success to 0
and failure to 1 for selected fields or 2 otherwise. The scoped writer
maps success to 0 and failure to 2.

File ownership is checked separately. For imported File providers,
[provider replay](draft/src/server/file_buffer.rs) requires a unique
owner and scoped incoming calls. Open and standard descriptor providers
transfer a new File on success. The write loop only borrows its receiver.
Replay checks the stored provider obligations before discharging the
provider-local cleanup question. Caller loan, disposal and assembled
source checks remain required.

The refusal workspace changes a decoder return, applies a wrong length
guarantee and increases the cursor limit. All three must produce
countermodels and prevent commit. Run the same command with
`--semantic-errors` in place of `--refusals` for the disposable semantic
controls. Six variants change closed helper projections and must fail
at authoring. Twenty-seven well-typed variants change the index overflow
threshold, consumed flag, field location, length, JSON separator, SHA-256
rotation, Base64 padding, record escape, output newline, literal tag,
zero printing, continuation bit, write result, member order or child
status test. The recognition controls also change dot handling, hex
digits, type failure, shape termination, enum and rule exits, member and
field limits, clock and mode guards, write reachability and signature
column. Each must produce body and public countermodels and block
commit.

The earlier 51-contract edition had VersionHash
`7e9e249a2ac50a50e49dabb5ac573995b6948a10cfc903097625bd2523a8f4e3`.
The intermediate classification and literal edition had VersionHash
`c47dba8782ecedda00182c17bc9e4e21cc6f63f2b6209bc276de492d8eb19c58`.
Its Linux x86-64 O0 generated-source SHA-256 is
`e04a1ea8341348bbd97b4af2424443e0651dfc0d70d09aab8c5d0720ea758856`.
The preceding transition edition had VersionHash
`07e55d139b9967704b1b204cb4cf4b60ef64ccd1ba3a61f56f3cf87e40103e94`.
Its Linux x86-64 O0 generated-source SHA-256 is
`b211a7516c1de4501b4baa4c6a62584cfdd86eb8435a03ec89a881428dc25156`.
The File build and cold SQLite replay had identical build inputs and
ELF `.text` SHA-256
`b3364ba9c7119eb9367315c05d5e96d5c733a73c507466fbf04db8015d29ec73`.
Their complete files differed at four temporary source paths in
`.rodata`, the GNU build ID and the debug link.
The active recognition edition has VersionHash
`f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`.
Its Linux x86-64 O0 generated-source SHA-256 is
`8278b226b966530446cec224dc4939a9ae2312e229fe69c21c727cbc9fe7bcdc`.
The [pin fixture](draft/build/server/tests/framing_contract_pins.py)
records every implementation in that edition. The 53 body
checks and 53 public refinements include both roots, with 135 local
refinements and six provider sequence checks. Reader `1fad` and writer
`0f72` retain their separate File checks. The report's
`no_behavioral_obligations` list is empty.

The workspace remains `PARTIALLY_VERIFIED`. The trap and syscall
primitives remain `ASSUMED`. The File read provider
`90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e`
and its reader and command call refinements remain
`PROVED_UNDER_ASSUMPTION`. The generated report retains the provider,
primitive contract, caller and query identities. File cleanup is
`CHECKED` and the buffer check is `CHECKED_CONDITIONAL`. The ordinary
`build_package` response sets `verification_status` to `unchecked`
independently of this workspace proof.

The classification and literal edition had 37 refusal-only rules.
The [transition verifier](draft/src/library/canonical_ast/byte_program/refusal/transition.rs)
preserves the old invalid-domain check and adds obligations on the
successful paths of the byte programs. It checks operations, destination
slots, branches and loop bounds against protocol steps and asks the
solver about arbitrary values at each step. A changed write or comparison
can have a countermodel. An unsupported shape cannot discharge a rule.
Contract hashes identify the exact required guarantees at helper calls.
The scalar signature search uses the checked comparator projection and
proves interval progress and preservation of any matching complete row
in a sorted table. A trailing partial row is outside that search.

The [index rule](draft/src/library/canonical_ast/byte_program/refusal/transition/index.rs)
starts with an empty prefix after the opening brace. Every iteration
consumes a quoted 64-digit lowercase key, colon, positive decimal offset
of at least eight, and a comma only when another entry follows. The
decimal step checks the last admissible digit at the unsigned 64-bit
limit. The two nibbles write one key byte, adjacent keys must increase,
and the offset and clear flag complete a 41-byte entry. At the loop
head the written count is the number of complete entries in that prefix.
A new entry must fit and advances the cursor by at least 68 bytes.
A normal success returns that count plus one, including one for an empty
object. A refusal returns zero and can leave a partial table. On the
complete sorted prefix, lookup compares the key and offset and changes
a matching clear flag once. A repeated lookup fails.

The [location rule](draft/src/library/canonical_ast/byte_program/refusal/transition/layout.rs)
checks the tag table, canonical length groups, optional zero locations,
the wrapped predicate adjustment and the two four-byte little-endian
lanes of each emitted location. The [material renderer](draft/src/library/canonical_ast/byte_program/refusal/transition/rows/record.rs)
checks all 14 property orders, omission of field zero when requested,
commas, quoting and escapes, boundary and certificate calls and the
review suffix. The [aggregate rules](draft/src/library/canonical_ast/byte_program/refusal/transition/rows.rs)
check normal successful output against the fields selected by the
decoder. They cover type tokens, variants, constants, structures and
rules. The certificate loop emits four alphabet or padding bytes for
each group of up to three input bytes. The ten bounded schemas retain
their own field and value checks. The digest rule checks padding, word
schedule, compression and byte order. The identity rules check the
material passed to the digest helpers.

The [command rule](draft/src/library/canonical_ast/dispatch/assurance/output.rs)
tracks the producer slots through the two export paths and the stdout
path. Export writes the six length-prefixed function fields followed by
the two signature fields. Resolve uses field two of the binding and
interface locations, with 64 bytes and a line feed for each. These are
the bytes passed to a reached write, conditional on the selected
records. A successful kernel transfer is an external premise.

The [UTF-8 step](draft/src/server/sequence_proof/framing/utf8.rs)
checks the scanner against the one through four byte scalar encodings.
The consumed prefix contains complete scalars. Each step rejects or
advances to the end of one scalar within the remaining slice. The
[printable rules](draft/src/library/canonical_ast/byte_program/refusal/transition/printable.rs)
check the first quote after 1 through 128 ASCII letters, digits, dots,
hyphens or underscores, excluding the entire labels `.` and `..`.
A missing quote or invalid prefix returns zero. The suffix is untouched.
The digest rule checks the domain, NUL-delimited version and material,
then both lowercase digits of each digest byte. The shape rule checks
both JSON envelopes and requires successful type hashing and a key match.
With 6,291,920 bytes of letter A and an empty key the archived helper
returned a 64-byte shape. The shape material fit while the type material
exceeded the digest bound and its empty failure result matched the key.
The active helper rejects that failure before comparing keys.

The [aggregate guards](draft/src/library/canonical_ast/byte_program/refusal/transition/rows/accept.rs)
check the decoder branches before rendering, including nested limits,
delimiters and termination. The [field checks](draft/src/library/canonical_ast/byte_program/refusal/transition/validation.rs)
distinguish digest, text and mode-specific validations over each decoded
span. These are protocol checks on the supported wire forms. They do
not show equivalence with an arbitrary JSON parser.

The [selection rule](draft/src/library/canonical_ast/dispatch/assurance/selection.rs)
traces normal zero exits for resolve with at least three arguments,
selected-fields and internal implementation-fields. Such an exit requires
a successful writer result. The [location check](draft/src/library/canonical_ast/dispatch/assurance/selection/locations.rs)
excludes parser bypass on the function and signature tables. It checks
that the raw bytes, length and locations survive from recognition to
selection. Function selection compares the bound or supplied key,
provided contract and requested signature on export. Signature selection
uses the requested signature key. Refusing guards can still stop a
command. In particular, an open failure can return 2 even for valid
package bytes. The File premises do not supply a stable, complete catalog
stream. Global uniqueness and agreement of every index, interface and
package across reads, unconditional progress and externally visible
writes remain outside this result.

Run `python3 -B tests/framing_recognition_e2e.py target/debug/llmlang-server CATALOG`
from `draft/build/server` with the same Linux provider catalog for the
13-helper native witness. It includes independently computed content
identities, truncated inputs and 196,608 UTF-8 comparisons. The active
command and archived Stage0 agreed on 7,305 selected bytes, 473 builtin
bundle bytes, 130 resolve bytes and empty output on a wrong contract.

The build method in
[draft/src/server/lib.rs](draft/src/server/lib.rs) checks package and
dependency identities and emits an unchecked receipt. No accepted
proof links these source obligations to the generated machine code.
The native comparisons are separate execution evidence.
In the preceding transition run each bundle
member was tested separately with a missing and a corrupted function dump
and package descriptor. Those 16 cases require status 2 and 1 respectively,
empty output and empty diagnostics on both executables. The historical
comparison ledger remains unchanged.

The five archived libm bodies now reach the guarded floating reader.
Their empty contracts still fail the body proof requirement. The two
uppercase signed-cast controls fail named source validation.

The [seven other framing comparisons](draft/src/server/framing_projection/program.rs)
invert the emitted native functions under the historical direct pins,
arity, Linux I/O bindings and portable vector requirements. Each restored
body must agree with the original and printed syntax. The projector
numbers lexical bindings, preserves child order and records typed
signatures and call requirements in a flat postorder tree. Only the
[seven exact structures](draft/src/library/canonical_ast/framing_program_archive.rs)
can be encoded. The separate structural seal covers the full tree.
All three paths must reproduce the following BodyHashes and pass a
canonical byte round trip. Mutated order or references must fail.
All seven are refused by storage and both graph readers.

| Historical implementation | Comparison BodyHash |
| --- | --- |
| `22859e6a9267a081c41faca9d6fa8d8fe66e7e8a5a9770a4d2cbf691f768f47d` | `d9ab20b102826a3fa9aa705c5d6aa95aa27ff3a2f0b8bb2bb6ae75521a6a9b34` |
| `4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc` | `7b1561967bf1eec9be61cb9e3f5afacf943f4e705673690d3e64b66c1af81c7d` |
| `b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9` | `6178c2cd149c28f35d49be87d0b531f1bcf8d325fd455306522a191af1b46451` |
| `b287925062b745c4d4f740d8f0e40c9a8d2299cfa66fd24a1ceb0371e59851d8` | `82c2d274761f068beb51b7d863937c9e10cecdf9bb31664b82fdfc8138a870df` |
| `b8c5dde532656b215296d3a723dc23e79da411f3a7c0120250274e8c43185498` | `185a88364dc4c977582c208889ff3da8443be13acad1f592591dedcf96574717` |
| `dcba8f545356617dc53d8d631976fdd9ccb253e58e0bc81ba1e3c11504fd0e34` | `cc910d8aa579bc28b1e6a58dfa57c4af589db696b1286bdfd7b1a4991e562c74` |
| `fec6b6e4fc4d076f9e72daa5041ebb57e326df4a528ab3c55953ac160fcf7aef` | `ec42f14a2a926ce1d37bfebaddbeeb947c41e7342959fafbbe4e3d8875d48677` |

The [floating readers](draft/src/server/libm_archive_refusals.rs)
replay the following five archived bodies and their printed forms under
the original pins. The [guarded libm report](draft/reports/implementation-073-075-libm-guarded-float.md)
separates canonical equality from verification of the strengthened
ordinary contracts. The three F16C providers still depend on six
external capability and instruction assumptions.

| Historical implementation | Matched operation |
| --- | --- |
| `077ec430c0ec3bed86fe8dff1c5e39a05c96e60ca9c549beacdb29ed3a92ba3a` | F16C square root and conversions |
| `35260d1187a32458e241c7f07d74e0863109d866ccca20150b16a6d079b1d32c` | F16C narrowing |
| `9b5bc77ce34094ae1a9c7aafb0f25e2f6a7e752f9a4594efc68bfb0f9085372a` | F16C widening |
| `cd26e1cc9b30ffa397bc9d3d52a3dadf3e15220ad4ffe93b6bb564dd33e33997` | Guarded F32 to i32 conversion |
| `723a019cef460a156b3175fc26736de9e50e24137dead5b3e9f9fba38fc8557a` | Guarded F64 to i64 conversion |

The strict coverage check still blocks on eight historical framing
rows. Six have active counterparts under updated names or pins. Those
publications leave the historical comparison gate open.

### Implementation batches

Complete batch 1 through authoring, verification, publication, cold restore
and native build. Its two integration witnesses are the actual row projector
and a cold Stage 2 build, and the Linux syscall → stdlib → shipped consumer
chain. Run positive and negative controls and repeat from cold storage. The
five rows below track the gap between component evidence and those witnesses.

| Batch 1 | Component evidence | Remaining integration gate |
| --- | --- | --- |
| 1. Generic bodies, exact calls, `Vector<T>` and `Unit` | Both original vector providers and the complete Linux `747fc026` prefix rewrite pass unified publication, ordered sequence proof and native execution at O0/O3. The [read-only framing publication](#framing-header-and-read-only-catalog-closure-012-128-150) replays the two exact U8 callers with the packed header reader and signature search. The shipped three whole-block SIMD stores retain their exact Unit signatures and contracts. The hosted historical-format launcher reproduces all 34 compiler-owned definitions from Git. The unified projector and its eight direct dependencies publish. | The U8 caller boundary is covered. Other specialization tuples, the full shipped framing closure and the selected unified `run_frame` provider and launcher continuation remain open. |
| 2. Arrays, byte literals, ranges, indexed reads and exclusive writes | Bounded shared slices and open suffixes have a dominating bounds check. The shipped shared `stdlib.first_byte` read and exclusive `stdlib.append_byte` write have separate sequence proofs. The write preserves every other byte and leaves an exhausted buffer unchanged. The unified operand guard proves all four writes through its exclusive byte-slice parameter. The full projector reaches the exact generic append pin and retains its eight call proofs. | The shipped launcher still needs the checked exclusive receive buffer and the exact shared frame windows in its real transfer path. |
| 3. Matches, destructuring, assignment and loops | The canonical while validator can rederive `high - low` for the midpoint update on both continuing edges. Raw measure and nonprogress mutations fail closed. Three historical byte-match subtrees preserve their ordered inclusive intervals and exact fallback. The unified token scanner and operand guard publish their named matches and measured loops. | The two full `bootstrap_spg_framing` searches still require the pinned comparator and the exclusive status write. The real launcher needs the transfer loop and outcome branches across the resource calls. |
| 4. Linux read/write | I64 and the target-scoped raw primitive remain the existing accepted pieces. The shipped consumer and dependent buffer checks have separate historical evidence. | The ordinary unified frontend projects both exact dependent bodies and reaches the ADR-059 catalog gate. The exact re-keyed adapter facts and buffer proof must precede authoritative publication and restore. See [the admission alternatives](#linux-io-admission-decision-and-remaining-criteria-124-126-127). |
| 5. Structures, layout, resources, Option/Result, `?` and exact nonscalar calls | The [shipped decimal composition](#independent-generic-and-record-call-boundaries-012-126-150) connects the exact constructor and writer with a checked record transfer and selected call proofs. A separate noncopyable control returns the literal through a named local. Plain records support named field reads through a moved local and verified Ok/Err moves. Pure Boolean payloads have named Option and Result propagation. The shipped `stdlib.first_byte` and operand guard retain their exact nonscalar obligations through cold restore. File and TransferError have independently checked enum-field layouts. | Nested and general record construction remains open. The File outcome still requires verified resource cleanup and propagation. The shipped read body requires an active exact syscalls pin. |

### Independent generic and record call boundaries (012, 126, 150)

The [decimal replay](draft/build/server/tests/unified_decimal_suffix_e2e.py)
publishes shipped `stdlib.write_decimal` (`7ecf5a08…`) with the
original constructor `9d5c2d55…` and suffix writer `45e131cf…`. Its
source retains `stdlib::write_decimal_digits(dst, stdlib::decimal_digits(value))`.
The named text carries the two resolved implementation and contract
pins and the exact record type shared by the constructor result and
writer argument. Both calls use selected local Linux x86-64 interfaces.
The canonical body retains the nested call, the existing exclusive
destination reborrow and the one by-value record transfer. Native
lowering uses the already admitted provider bodies. The verification
report includes both existing body and public checks and the two
call refinements for the new caller.

The closure publishes VersionHash
`4e00ea336a548f45e6352567acd82f80efd9b8645a967090192711fb7c05a39a`.
Its outer caller uses ImplHash `5805c14d…` and BodyHash
`76ab102b426833051e9af924a64caa2c6b9b7dacb8c5f13e8a38af4d9e6ec480`
with TypeHash `4a325623…` and LayoutHash `ef62982a…`. The closure
restores with File and SQLite at O0 and O3. The independent decimal
oracle checks 64 number and capacity cases
per build, comparing the returned offset and entire destination.
Controls reject a missing exact writer binding, callee substitution
and changed constructor operand. The isolated package contains the
same record layout and original contracts as the two provider checks.

| Family | Shipped boundary and reason |
| --- | --- |
| Non-U8 vector calls | The archived graph has 52 callers of `to_vec` `5e4ebcf6…`, 48 of `extend_from_slice` `72988878…` and 28 of `push_value` `9ec49a7e…`, counted per provider. Their vector paths in the compiler, framing and examples carry bytes. No independent shipped non-U8 caller was identified. The other numeric generic edges in `c67c12d4…` and `83b69bec…` use I64 or U64 operands through iteration and checked arithmetic, with the entry I/O and callback or iterator forms still gated. |
| Option / Result | `92393a11… → b4199476…` is the provider-to-caller route from `first_byte` to the owned C-string result. The exact caller stops at the unsupported `CStringResult` surface before it can check either outcome or the allocation calls. The `0f467c51…` Result-to-Option provider has only `c67c12d4…` as a stored caller, inside the calculator's I/O and higher-order path. |
| Decimal record to owned text | The published `stdlib.to_string` chain joins `12fb5c46… → 7ecf5a08…` and `12fb5c46… → b2328050…` with the exact registered trap. The same cold replay publishes the three shipped borrowed-text bodies and verifies the exact `push_char → push_str` edge. |
| Linux resource chains | The `stdlib.io` Result clients still require verified ordinary read/write calls and cleanup. The owner approved the exact two ADR-059 facts. The real catalog and compiler require the admitted dependency before their top-level entries can publish. |
| Independent bootstrap frontier | The shipped `557e374a… → b87a1e99…` tuple-match closure has a unified publication. Its next actual caller is the `217293a4…` launcher, whose command path needs exact stdlib I/O. The separate exclusive-output path is `64e3911b… → 407de300…`. |

### Guarded source-projector tuple match (018, 128, 150)

The actual `557e374a…` mode-three dispatcher calls the shipped
`b87a1e99…` rewrite and the bounded field reader. The rewrite
evaluates the implementation match once, rejects the wildcard
or failed metadata checks, then binds the shared header slice and
Boolean together. The named text stores the authored names and
the match syntax. The typed hash projection records the ordered
early returns and two immutable bindings, followed by the verified
scan of the two exact windows. It reuses the original U8
`to_vec` and `extend_from_slice` contract requirements. The
dispatcher uses only `to_vec` and its two direct pins.

| Shipped row | Active ImplHash | Active BodyHash |
| --- | --- | --- |
| `b87a1e99…` | `b7f82aa2127d03b92feab8b1a7cc61722d143661ea4512087ff77c181d6d6249` | `8079670481664555236dbcd5acdb944bbc0d4093db7e030cc49257ac67308ed6` |
| `557e374a…` | `e1ed67dce170c2d9e8f763d7f41d719c9adff1f16098b2d6ef8e82bb2e232a6c` | `9210602291e4a1e100a9accc9298b2aa9b4c72fc832c48d029d06779e1899504` |

The [cold replay](draft/build/server/tests/unified_bootstrap_guard_projector_e2e.py)
verifies the original signatures and contracts, exact field reader
`bbfb4499…`, and both active identity formulas. It checks the
archived metadata and body as literal payload bytes, including
the historical spelling inside those literals. It rejects a
mixed tuple type, duplicate binding and archived provider pin.
The closure publishes VersionHash
`a8d9192c3c03869dfa6cbddb86810a0b075c1c8e10332aac59ec1f0ab4ab435a`.
Each clean-Git File and SQLite build at O0 and O3 preserves its
exact build inputs and matches the historical result and the
2,334-byte independent oracle. All four builds refuse ten controls,
including truncation, altered metadata and a wildcard miss. The
historical launcher also returns the expected bytes from its
`project-projector` subcommand at O0 and O3.
U018 retains the existing exact-equality counts. This evidence
establishes behavior and active identity separately from a full
historical canonical projection. The next direct caller
`217293a4…` requires its production I/O and launcher closure, so
the full unified Stage 2 remains open.

The standalone guarded-projector replay now regenerates the link
literal from the two selected unified publications. It preserves the
archived source, tokens, callable contracts and metadata fixture.
The regenerated compiler closure has VersionHash
`0f92281997cc857f5d7cf2903340cb7449197c5ac5b44b3ea718a35f18560d16`.
After cold Git import, the replay uses the restored builtin and stdlib
VersionHashes as the two guard operands and checks the original compiler
build inputs. File and SQLite on O0 and O3 reproduce the 2,334-byte
oracle and exercise twelve refusals per build, including rejection of
the other publication's link metadata by each native form. This
regenerates the tuple-rewrite closure. The command dispatcher uses the
same selection in the separate assembled replay below. The full Stage 2
closure still needs regeneration and replay.

### Independent first-block integration (012, 026, 128, 150)

The [assembled replay](draft/build/server/tests/unified_first_block_e2e.py)
authors the checked compiler and framing components against one
selected unified stdlib publication. The compiler publishes the
row projector, field scanner, guarded dispatcher and the two
project-call arithmetic helpers in one package. The framing package
publishes five read-only helpers, the decimal byte emitter, the UTF-8 scan
and its JSON string renderer. Its call graph does
not import the compiler. The stdlib publication combines the
original vector providers with bounded byte access, the shipped
`result_ok`, the decimal record and writer, and the owned decimal
Text caller with its bounded append. It also includes the checked
owned C-string conversion. The assembled replay completed for File
and SQLite at O0 and O3 with the same selected stdlib VersionHash
`cdfe1dba3d0ba2fa419540a99e0bdcaace5df5bca72748adee2d871d28c3841f`.
It exercises the published `operator` and `binary` helpers. The
[separate call-projector replay](draft/build/server/tests/unified_bootstrap_binary_e2e.py)
also exercises `call_operands`, including its Stage 0 seed.

The assembled replay also accepts the Linux I/O regeneration output
through `--linux-io`. In that mode the vector and text rows extend the
restored Linux stdlib workspace. Both paths use the archived
`stdlib.IoError` declaration and the same `TransferError` record.
The combined compiler guards use the newly published stdlib VersionHash
and the reviewed builtin VersionHash. The cold replay restores
`builtin`, `syscalls`, `stdlib`, the compiler and the framing package
with their exact import pins, then checks that both native optimization
levels retain the original stdio exports and selected provider
bindings. The no-argument `run_frame` implementation remains open.

The combined stdlib publication has VersionHash
`c7c297008525df5dd9bcaa18549fa2e3b7cc8992ad6883f7fd55057684b6de63`.
An isolated cold replay of this publication reproduced the pinned
bindings and passed the stdlib native oracles on File and SQLite at
both O0 and O3.

The combined compiler publication has VersionHash
`b0f1231573e3832ed8d32f67fb9f6f5ab98b00f3df9903505735976082565ba8`.
The authoring process was interrupted after the five publications were
saved. The resumed test recovered the exact archives, recreated the
reference build inputs in a fresh File store, and used those inputs
for the cold native matrix. File and SQLite at O0 and O3 reproduced
the 2,334-byte guarded projection and twelve refusals per build
alongside the vector, value, framing and compiler checks. Both stores
also passed the standalone UTF-8 allocation-transfer check at both
optimization levels.

The assembled replay with regenerated `stderr` and owned `close` restores
stdlib VersionHash `036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28`
and compiler VersionHash
`cdaa867f8a40c6f2deb3a5694cc699e6be7b764bcadfe4f89fc6af04816eb306`
using the six-entry syscalls publication `553f96e3…`. File and SQLite at
O0 and O3 retain the approved stdio exports and bindings, reproduce the
2,334-byte guarded projection and twelve refusals, and run the standalone
UTF-8 transfer checks.

Repeating the assembled replay with the seven-entry syscalls publication
`5740ad6ac92ab064dd72a45b9bd62bd767c55bd82beedb8b32e9c6b8eb421afe`
retains the same stdlib and compiler VersionHashes. Each cold build
authenticates the updated syscalls import and repeats the same File
and SQLite O0/O3 observations and exact current command link checks.

A fresh authoring and cold replay using the Linux recipe with
`--include-file-seek` selected combined stdlib VersionHash
`37c1dfc90da57d8ac60dac2cfbeca207689bd68aa72bcc17ea48820639b3d01f`,
compiler VersionHash
`512e006456f00b46e0e408d54e5dbd47b4c5b31f1219789d1c65d14ae5626625`
and framing VersionHash
`aab26d5b48021f5b6f527a2bcbd2e817d20b7a2ce3bb57255fe133a97d65999c`.
Each File and SQLite O0/O3 build passed the vector, value, framing and
compiler oracles, reproduced the 2,334-byte guarded projection and
twelve refusals, and checked 1,064 standalone UTF-8 allocation transfers.

```sh
python3 -B draft/build/server/tests/unified_first_block_e2e.py \
  /path/to/llmlang-server /path/to/llmlang-stage0 \
  --linux-io /path/to/new-linux-io-output
```

The original `push_value` row `9ec49a7e…` now uses active ImplHash
`eb4f54d3cf9b690ded8d7dd3fb711368d07a0ef2411b1ab89174a8e15497d159`
and BodyHash
`0dbb85e3735d0138fc4f8d1915057156418a8804971949c94dd471a09f9da6f7`.
The exact move-to-tail proof verifies against its original contract.
Native checks cover every U8 value, preserved prefix and an owned
non-copy value that keeps its allocation address. The latter is a
provider control. The shipped framing call `4c2f64de…` uses the
exact U8 instance. Its active ImplHash is
`5b89f660c11eeb2c642e57ec73832ebacfa4642c5fd64a69c31044f5eeb92f3e`
and its BodyHash is
`98f06b03d8e4d363edfffba7b330de1a872dcb4843902f1c5e5328370ed5dc82`.
The first loop takes a U64 remainder by ten, writes one digit, and
divides by ten before testing for completion. Since the unsigned
magnitude is below 10²⁰, the twenty-byte array is sufficient.
The second loop checks for zero before decrementing and visits only
the initialized digits. The native oracle uses independent integer
formatting for both signed and unsigned inputs, including the U64
limits and arbitrary prefix bytes. A separate integer check discharged
25 counterexample queries for magnitude, quotient progression, digit
range, termination and the descending read interval.

The source compiler's `184ee038…` is admitted as
`9e3bda55b8cc4ad06520defef84599816c1bcd51b3622fa97458c59a9a5d57b8`
with BodyHash
`950250e6e50f9b3d74d5bbfd01770cb85dba89a0d529b87d77c385177dab6098`.
It checks three ordered signature cases with the same U8 vector
contracts. Eighteen reference cases exercise the three header
selections, escaped or malformed quotes, exact token substitution
and an unsupported signature. The historical `project-launcher-projector`
subcommand emits the same 3,049 bytes for this archived row at O0
and O3. Historical emission and active native execution provide
different checks. Neither adds an exact historical BodyHash comparison.


The shipped compiler command dispatcher has two exact branches.
The active mappings are recorded separately from the archival input
hashes, which still occur as byte values in the original dispatch
table.

The current command fixture regenerates both branch link guards from
the selected unified builtin and stdlib publications. The full
branch's named source carries the two link identities into its
canonical body. The server checks both branch guards against the
resolved package graph. Authoring with the previous links fails even
when the direct calls already use their new implementations. Cold
native checks use the restored publication identities and exercise
both the full branch and the bounded mode-three branch. The archive
uses its own exact inputs. Both forms reject the other form's link
identities.

The [cold command test](draft/build/server/tests/unified_first_block_e2e.py)
joins the `builtin` and `stdlib` VersionHashes from the compiler's build
receipt, following the compiler's exact stdlib import and that stdlib's
exact builtin import. The command witnesses reject a swapped tuple and
a tuple with the current builtin and archived stdlib identities. The
test also frames the exact active `row_projector` row from the restored
compiler binding. It recomputes the row's body and implementation
identities and exercises both dispatcher modes under the active link
selection. The active row has `x86_64/linux` scope, while the current
legacy fallback requires empty platform fields. Controls vary the
scope, implementation pin or canonical body separately from the
working archival fixture. This records the active-row refusal without
changing the accepted archival output.

An independent scan in the same test identifies the outer opening and
the adjacent top-level mode-four and mode-three statements. The three
byte positions are `(2, 1634, 2188)` in the archival source and
`(1, 1344, 1850)` in the selected active named source. The scan keeps the
earlier platform assignment in the retained prefix and skips a decoy
condition inside a byte literal. The archive offsets remain part of
the archival fixture. The legacy dispatcher refuses the scoped row.

The [row-projector witness](draft/build/server/tests/unified_stdlib_vector_e2e.py)
also invokes mode three directly with the exact archived renderer frame.
The published projector emits the renderer with its historical dependency
tuple. The same call yields empty output with the exact tuple from the
current compiler build receipt. Both checks pass at O0 and O3 using the
combined Linux publication.

The focused vector publication adds a separately scoped test export
with the current dependency pair in the mode-three renderer guard.
The named text, typed body and emitted function carry the same pair.
Ordinary verification checks it against both resolved publications
and refuses a stale, swapped or malformed pair. The original projector
row retains its source bytes and all eight direct call requirements.
The current renderer witness reproduces the full 10,698-byte output at
O0 and O3 with ImplHash `ab76e2f4018f85187874c781be904740f79245169c0ed989e44e08cefd888495`.
The complete vector replay also restores and exercises the active renderer
in File and SQLite at both levels, under compiler VersionHash
`43b5ab5e186a226b0dbc8f42521eb2cc6e222f2fb0fbd44e57e0c0a01b95df7e`.
The scope regression submits the exact current pair with a portable
caller scope and observes a refusal. SPG admission also reserves the
named specialized emitter form for Linux x86-64 scope.

The [full-output command replay](draft/build/server/tests/bootstrap_scoped_command_projector_e2e.py)
publishes `command_dispatch_current` at compiler VersionHash
`b1951e79690584012d1cd914eb5d6c386b85309789a53300bc5feffea9b75f81`.
It authenticates the current Linux projector's complete eight-field
source frame and the exact resolved builtin and stdlib receipt pair.
Admission derives the Rust item through ordinary lowering and native
assembly checks that the selected item still matches. The ordinary
compiler supplies an independent capture of all 5,597 bytes. At O0
and O3, the command returns those bytes, keeps the archived fallback,
and refuses compact mode, malformed frames, portable target fields,
changed source and stale links. Recompiling the emitted item in the
original provider context executes the current mode-three renderer.
Restoring builtin, syscalls, stdlib and the compiler from clean Git
archives into empty File and SQLite catalogs reproduces the exact O0
and O3 build receipts with 27 bindings and generated source digest
`ab80be0a8ac1476de46a9dfd1d4c54174c9f6291a8ddb3a2460881b45ad82fe9`.
Both stores return the same emitted output and execute the relinked
projector in both builds.
The [bounded projection witness](draft/build/server/tests/bootstrap_scoped_bounded_projection.py)
locates the mode-four launcher branch at byte offsets 2,014 through
2,535 of the authenticated native item. It preserves the bytes outside
that branch, inserts the mode limit at offset 266, and gives the
test-only sibling item a separate Rust symbol. The resulting 5,079
bytes have SHA-256
`416d4cf57f667ed299d06103ebb9c88b42b156a5315ba08b583df8c3a3710303`.
The witness replays the author, cold File and cold SQLite captures for
compiler `b1951e79…` with Rust 1.85.1 at O0 and O3. Both modes of
the original item match the respective selected helpers. The bounded
candidate preserves all 10,698 renderer bytes in mode three and returns
empty output in modes four and 255. It also refuses truncated frames,
wrong links and a changed, duplicated or reordered launcher window.

The opt-in `command_dispatch_current_bounded` admits both outputs
through the same eight-field frame and exact selected links. Authoring
and native build independently derive the compact item from the
ordinary full Rust item, checking its two adjacent mode branches and
the selected launcher and renderer. The full-only command keeps its
existing identity and continues to refuse a compact request.

The [published command replay](draft/build/server/tests/bootstrap_scoped_bounded_dispatch_e2e.py)
produced implementation
`b148c4b78f2efb0f5a625d527c7fae38cb23e4777eaa85c61e4f884e2ede8143`
and compiler VersionHash
`4c0c26822fae9c573a77e480faff09f1707517d143ab6bf700a088e68009f288`.
At O0 and O3, cold File and SQLite restore the exact build receipts,
return the full item or 5,127 compact bytes, and relink the compact
item in the ordinary selected context. The published compact bytes
have SHA-256
`5fc00fc1590e57df8922eba76869cd1916890a83497577ec47dd5b4656b62e65`.
They retain the exact mode-three renderer output and refuse the
launcher and out-of-range modes. The replay also rejects a modified
compact literal during authoring, then truncation, link order and
portable scope during execution. The complete unified Stage 2
bootstrap still requires the current validator, renderer and launcher.

The Linux-backed replay also publishes a second `syscalls` version and
restamps the existing `stdlib` import. The `stdlib` and compiler
VersionHashes, selected contract links and generated Rust at O0 remain
equal. Cold File and SQLite reject both original O0 and O3 build
receipts with `MissingDependency` and build successfully with the new
transitive selection.

Save the translation unit and receipts with the full-output test's
`--capture-dir` option, then replay the candidate with the same Rust
toolchain.

```sh
tests=draft/build/server/tests
python3 -B "$tests/bootstrap_scoped_command_projector_e2e.py" /path/to/llmlang-server --capture-dir capture
python3 -B "$tests/bootstrap_scoped_bounded_projection.py" \
  capture/compiled-source.rs capture/selected-projector.json \
  capture/scoped-command-publication.json capture/exact-scoped-receipts.json
python3 -B "$tests/bootstrap_scoped_bounded_dispatch_e2e.py" /path/to/llmlang-server capture
```

The from-empty authoring run encountered an HTTP 500 during the
current renderer publication. The daemon exhausted the 32-bit
`proc_macro2` source-location space on a reused blocking thread. The
renderer revision remained staged and the previous compiler remained
active. Both MCP dispatch and the separate SPG inspection route now
start each blocking request with fresh parser spans. A single-worker
regression checks that source locations accumulate within a request
and restart on the next one, while the diagnostic line, column and
source text remain exact. [HTTP request boundary](draft/src/server/http.rs)

The fixed daemon reopened the saved workspace at revision 1, verified
and published renderer ImplHash
`d67c2e4618338e14a8537bb958aa5cfd7eecf0284df9a37e159dd538fb4c8da9`.
The active compiler VersionHash after publication was
`552bb13ce13fd56bf34734c074db5bc16a01333494f901d3deaffe4d18f7e228`.
Reauthoring the renderer and full-output dispatcher from a copy of that
catalog produced compiler VersionHash
`39b9e634d92f59b1334e8646c9ce6eff9520e63db49ce7a4e4c354f329312829`.
Clean Git restores in empty File and SQLite catalogs matched the O0
and O3 authoring receipts, returned all 5,597 exact Rust bytes and
executed the relinked projector in all four builds.

A rerun from empty storage reached the scoped command publication with
the fixed daemon. The test extractor found both the actual projector
declaration and its copy inside the command's byte literal. The extractor
now scans outside literals and comments and uses the resulting offsets
to recover the original Rust bytes. A captured translation unit with
both occurrences selects the exact 5,597-byte declaration.
With both corrections in place, a second run from empty storage
reauthored the entire three-package closure, published the same exact
`39b9e634…` compiler, and restored its receipts in File and SQLite.
The command returned and relinked the 5,597 bytes in all four cold
builds.

The complete assembled replay at `724165f9` runs the stock vector,
value, framing and compiler oracles in cold File and SQLite stores at
O0 and O3. All four builds reproduce the 2,334-byte guarded projection
and its twelve refusals. The compiler VersionHash is
`fe4d9a5b6002f2c72438790c20ec7824f790fe4653ccce42536fc7932312fa55`.
The standalone UTF-8 witness also checks 1,064 allocation transfers in
each configuration.

The baseline cold replay at `7abeece5` reproduces the same VersionHash,
guarded bytes, refusal counts and allocation transfers in those four
configurations. It also checks the four active-row and mutated-frame
refusals in both command modes. The later receipt and source-window
checks at `e1429ac0` pass the focused O0 and O3 witnesses using the
same published compiler row and the exact historical comparison output.

| Archived row | Active ImplHash | BodyHash |
| --- | --- | --- |
| `bf5eb11b…` | `0ea0704368fa71580dd3fe5792d62f094b1b0342776f96fa4ff1725bbacdf2d8` | `d0f5c271e3345ae80d7a7ea0e9a3df041d7628dc896fe5a7186dc6ce96146f88` |
| `820eee7c…` | `3c519375ee242c34120c6ca96e3cc23fea4739916961f0748b8c5b5b9ad97a7f` | `b37b2d0061e8025cbbbb7e275434aed8c65f3a813a732cf1d8aae23feaf63a97` |
| `8c5b6bfe…` | `321e6ab813fadb641c943e37a633edc4a1bd19e32dba46f89e72d359e09f50a1` | `a4c0725ea736409ff8c243d36379cc5cc9741ca203c87a88a768ae29f3ff5773` |
| `6f7374de…` | `0a1af9f0abc2c63506de867783b5791e9d3c019a86bb0b02fced51e34760546c` | `d92b791dc929a661968994f0e521a834edfbed5004c598c0835ff7d542927d5f` |

The match and tuple assignment preserve the first matching arm and its
typed components. The source scans check token widths before taking
shared views. The framed calls use the checked field reader and
validate both repeated signature fields, platform and complete length
before handing borrowed views to the selected provider. The proof graph
checks exact executable calls independently of archival hashes inside
the matched data. Stored LLMLang retains the names of the original
parameters and locals. BodyHash uses the separate typed projection.
The cold command checks pass in File and SQLite at O0 and O3. The
five archival input rows produce 424, 3,049, 3,851, 9,249 and
91,374 bytes respectively. Each result agrees with the independently
applied byte rewrite and the historical executable. Each build rejects
20 cases with truncated frames or mismatched metadata. This evidence
distinguishes active behavior from historical canonical equality and leaves the U018 counts at 529 of 684 executable bodies,
with 132 open projections and 23 historical proof-reader refusals.

The framing JSON string renderer `8506c451…` selects the exact
read-only UTF-8 scanner `a80b34f9…`. The scanner checks the remaining
window before reading a continuation byte. Its lead ranges exclude
overlong forms, surrogate code points and values above U+10FFFF. The
renderer preserves the caller's byte prefix on success and returns an
empty vector on invalid UTF-8. It borrows the six-byte escape array only
for the exact U8 append call. Named LLMLang text carries the original
bindings and the active scanner pin. BodyHash is computed from the
typed projection.

| Archived row | Active ImplHash | BodyHash |
| --- | --- | --- |
| `a80b34f9…` | `8d4e0032b360c5398f43736f8840d0de6fdb6b3d18ec35d908e33ce4d40e6f73` | `c4f7df033320dbc1af886b7a2299206e2c4e87aba393ec4fa74d38f6ea462895` |
| `8506c451…` | `71dcb4a30ee8f617fac6f5a0f6a35c3e7bd35932f2cd3e10e917e138016a8bce` | `01b8bbd024ffbea25fcd2b4269a638fe474d7b0c6fb5e9712db73aabe2f3446b` |

The independent Python oracle supplies 65,812 strict decoding and
JSON cases, including every one- and two-byte input, boundary code
points, truncated multibyte sequences and mixed text. The native
checks also exercise a binary prefix and compare the emitted bytes.
Authoring refuses altered scan bounds, the archived scanner pin and
an altered JSON control range. The framing publication has eight
function rows at VersionHash
`aab26d5b48021f5b6f527a2bcbd2e817d20b7a2ce3bb57255fe133a97d65999c`.
This evidence leaves the historical canonical equality totals under
U018 at the recorded baseline.

The shipped `stdlib.to_string` (`12fb5c46…`) retains its U64 signature,
empty contract, named locals and both original trap branches. The
Linux x86-64 publication binds the exact checked writer
`5805c14dfdb0cf5972e78f1057432cc9a4a05fdc20babd18d3c9e94f0d2b9b6e`
and bounded append
`c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a`.
Its ImplHash is
`8866d0ad473e612966307d38e27559919f7ab36a45790fa8e8fcd83298b5f0ba`.
Its separate BodyHash is
`99a7082ad1a801bb6c438c42cbd084e7d0c6a92698b797480972027385b0b06b`.
The stdlib closure has 11 function rows at VersionHash
`c425e2cac5f80b0be093808c519c925cf76ea55cb962fe3e5fb5056074e928ed`.
The active identity commits to the typed projection. The
[historical comparison](#decimal-record-and-owned-text-comparison-018)
retains the archived writer, append and trap requirements.

The [first-block replay](draft/build/server/tests/unified_first_block_e2e.py)
takes the writer's suffix from a 20-byte initialized buffer, copies
it into an allocation reserved for its exact length, then moves that
allocation into the existing UTF-8 conversion after the exclusive loan
ends. Both failure sites resolve the same registered trap implementation
`211017b738173b852d702f73b7b2626c5e0acbea3a37d408198be12f49d7f8a2`
and recheck its existing abort premise. Cold Git restores in File and
SQLite at O0 and O3 reproduce the exact build receipts and check 65
decimal observations per build against independent integer formatting.
They include zero, the U64 maximum and the values on either side of
each decimal width transition. The ordinary MCP controls refuse the
historical append pin, a shorter buffer, a different slice or conversion branch, reuse of
the moved owner and a substituted public contract. The separately
run [owned UTF-8 boundary controls](draft/build/server/tests/owned_utf8_target.py)
exercise failed UTF-8, byte and capacity preservation, backing storage
reuse and the live-borrow and moved-owner refusals. The decimal result
exercises only successful UTF-8. The compiler, framing and example
catalogs have no stored caller of `stdlib.to_string`. The exact
`b4199476…` C-string function still refuses at `CStringResult`, whose
historical representation uses the hosted Rust ABI.

The same integration replay publishes the next three shipped bodies on
Linux x86-64. The archived call graph identifies `push_char` as the
local caller of `push_str`. It records no further callers of those
three implementations in the shipped packages and examples.

| Shipped function | Active ImplHash | BodyHash |
| --- | --- | --- |
| `stdlib.to_owned` (`a99aa235…`) | `164e1cee20656cb18e2bb4ecde0544012071f8af313b13fb3a91c352dd7cd8e4` | `336a094279be774e76fd6c27a46eab1ddfb9346b131a2430253cc0bd1be1613e` |
| `stdlib.push_str` (`a7cedd43…`) | `dd703f9854398e1d1d42f7748bd77c3a79d091b1894165c34e7497944c63fd86` | `7bb95a08c6570513f00372421840c0de82c06f822abe36e57faa7476378b9bf1` |
| `stdlib.push_char` (`fa1dcbe1…`) | `a72c8a407ee2166662273d3612f2bf2e6ad010e1d6b1efa3cabba9855c7c5bb3` | `4d83bc96d299d18bc83cfdeda863fe7945042d612fd81bc756e08786a3818988` |

The publication has 14 stdlib function rows at VersionHash
`be1301e4bb4afe997759e3c17fe17ec979af55ff3222b822d351fbb20584733c`.
Each body retains its original signature and contract. The copy and
string append prove the byte count and unchanged prefix using the
exact bounded append. Their two abort sites each select the existing
registered trap. Scalar append makes a complete shared UTF-8 view
of its local four-byte buffer for the exact string append call.
The native execution checks six owned copies, 72 append combinations,
and 60 scalar appends per cold build against independent results.
It covers empty values, multibyte input, capacity growth, reuse of
spare capacity, and a suffix owner that remains usable after the
borrow ends. The negative controls distinguish body and contract
refusals, the archived provider pin, and the native self-alias
diagnostic. The source printer retains the original names and
operations. The canonical projection still determines BodyHash.
These are active publication results and leave U018 counts unchanged.

The assembled replay also runs standalone allocation conversion
through ordinary MCP authoring. It covers direct transfer and named
moves with an exhaustive match that forwards both variants. The
admitted Linux x86-64 signature carries an owned `Allocation<U8>`
to the existing hosted `Result<Text, Allocation<U8>>`. The typed
projection checks one live value at each move. Named source preserves
its local names and match order. The exact compiler artifact uses
the existing conversion, including return of the original allocation
on invalid UTF-8. The three archived callers of the builtin belong
to the shipped text compositions already exercised above. No
archived standalone function uses this entry shape.

| Standalone authoring body | ImplHash | BodyHash |
| --- | --- | --- |
| `convert` | `989f53e2eaab98ac6ab51c02bd4487e6df1a4a40cd717489a039ad79d3422fec` | `ac489b35fe921ccc4d8f01c1909b17541aec45185635157bdfe373429721cc39` |
| `forward` | `be07fd8c39934553fe40556df52a5e787094a35206e674f9d8453a11b6a9b380` | `d4c39d9fb657e75bc83cfdeda863fe7945042d612fd81bc756e08786a3818988` |

The [standalone witness](draft/build/server/tests/unified_utf8_transfer_e2e.py)
publishes two functions at VersionHash
`04d78fa3ecb94aed70eb77b3ec873e2d124441b3b910fe8d6780a061179afd28`.
Each cold configuration checks 1,064 transfers using both functions
and two capacities across 266 inputs. The acceptance oracle uses
strict Python UTF-8 decoding. It compares the actual bytes, capacity
and backing address on both outcomes, and checks that a recovered
owner with spare capacity can still be appended to. The witness
checks the generated-source digest against the build receipt before
running those observations. Authoring refuses a borrowed operand,
a repeated move, a discarded conversion, a changed or duplicate
variant, an incorrect result annotation and a substituted contract.

| First-block item | Confirmed in the assembled replay | Remaining acceptance |
| --- | --- | --- |
| 1. Generics and exact calls | The framing renderer and decimal emitter select the exact U8 vector providers. The shipped `push_char → push_str` edge retains its exact local binding. | The inventory has no independent shipped non-U8 vector witness. Other integer generic callers in the calculator and balance example require I/O or iterator and higher-order forms. |
| 2. Arrays, slices and ownership | The replay checks fixed arrays, borrowed byte ranges, ordered copies and affine allocation-to-UTF-8 transfer with both owned outcomes. | The exclusive-output paths remain outside this delivery. `4ed2e20c… → 5afdaf52… → 01cca030…` requires field bounds produced by `c0c639f3…`. Digest leaf `b137446b…` refuses its named exclusive-output body. `9e616d92…` needs an exclusive status update. General mixed loan and move bodies remain unsupported in standalone UTF-8 authoring. |
| 3. Control flow and destructuring | The pure `6f7374de…` closure exercises the tuple match and destructuring through `820eee7c…` and `8c5b6bfe… → bf5eb11b…`. The decimal framing loops preserve order and termination. | `0fbbeeab…`, `c9fc831d…` and `c1d64056…` still require packed readers. `eb670e00…` and `49990f8e…` need dynamic USize shifts. `55e78dd9…` needs its caller's varint width proof. The stopped `64e3911b… → 407de300…` and `71620684… → 8dc9f7c8…` paths remain open. |
| 4. Linux syscall path | The separate scalar I64 and dependent-buffer checks retain their exact native pins and admissions. The owner approved the exact Linux x86-64 premises recorded in the [transfer review](draft/reports/implementation-073-075-linux-transfer-review.md). | The actual `217293a4… → 55968948…` launcher route calls `4716a498…`, `ec321dcc…`, `b128be45…` and `c3b81edf…` in stdlib I/O. The full unified Stage 2 still needs publication and execution of that selected I/O closure. |
| 5. Aggregate and sum types | The exact decimal layout, ordinary owned Result cases and borrowed text bodies retain their original contracts. Standalone UTF-8 forwards the checked Text or the returned allocation. | The compiler packages have no shipped nested record witness. `b4199476…` reaches the `CStringResult` gate and historical hosted Rust ABI. Resource-bearing File results still need stdlib I/O admission. |

U018 remains at 529 exact body matches, 132 open comparisons and 23
separate refusals from the historical proof reader, across 684
executable rows. The ten ABI declarations have their own inventory
category. The standalone authoring witness does not add a historical
comparison because there is no shipped standalone input of this form.

### Shipped nested-record inventory and project-call helpers

At the `39e8f165` baseline the shipped [compiler](draft/build/server/tests/fixtures/bootstrap_rust_compiller/structures.json),
[scalar stdio](draft/packages/bootstrap_scalar_stdio/structures.json) and
[SPG framing](draft/build/server/tests/fixtures/bootstrap_spg_framing/structures.json) packages
contain zero structure declarations. The five [stdlib declarations](draft/packages/stdlib/structures.json)
contain 25 scalar fields and five exact enum fields. The shipped examples
declare no records. The stock compiler represents its field tables with
arrays and byte slices. This leaves no shipped nested value-record constructor
or projection in the requested inputs. Nested named-text admission remains
open under batch 1 and U150.

On the ordinary `project-call` route, `64e3911b` invokes `a1109f16`
twice. That callee uses `8b99b6db` to select the operator. The
[cold MCP replay](draft/build/server/tests/unified_bootstrap_binary_e2e.py)
now publishes both exact shipped helpers with the current token scanner
and their original empty contracts. The operator preserves the three
ordered attempts from the original offset. The consumer preserves all
eight scans and the shared one-byte view of the selected operator. The
independent canonical encoder reproduces the original comparison hashes
with the archived pins and the following BodyHashes with active pins.

| Shipped helper | Active ImplHash | Active BodyHash |
| --- | --- | --- |
| `8b99b6db` | `7064c024c63163b5c86c10b4eeeccd130bbc810a374f9ec4287faf3ca07351c1` | `9dd87f123c184382278aee5316d5d49f494518d6cc78e72e546a20e9f16ee96b` |
| `a1109f16` | `dc03f74b0334f275a80c039cfebaecfec7732d1545208027f98bbd52c3e15e94` | `efb3050e55fa372f976876ae6f974c4787e7314fadd6e524b29da530c3b7e3aa` |

The saved names and three exact call obligations survive Git and File/SQLite
restore. Trivia-only authoring preserves the Protobuf dump. Native O0/O3
builds reproduce the receipts, exercise every operator byte and suffix,
and reject truncated bodies and changed token boundaries. Authoring rejects
old pins, changed contracts, an incorrect offset type and changed token
roles or order. The component VersionHash is
`0089eb8779b591a90c0ee0f721fe59474ab6903bf87eab0bf7db2c21a5178adf`.

The [call operand writer replay](draft/build/server/tests/unified_bootstrap_binary_e2e.py)
publishes the shipped `407de300…` body with three shared byte slices and
one exclusive destination. It preserves the exact prototype, empty contract,
and ordered scan, quoted-pin and operator calls under regenerated pins.
Named text carries the original bindings. With the archived call pins
restored in the decoded AST, its BodyHash equals the independent U018
historical comparison.

The shape checker retains the dominating length-three guard, the two
counted iterations for slots 0 and 1, and the final write at slot 2.
The three admitted callees read only shared input. Authoring refuses a
changed guard, nonprogressing counter, out-of-range write or substituted
callee. Cold Git, File, SQLite and Stage 0 replay the same named writer.
Native execution at O0 and O3 checks all operand orders and supported
operators, short and oversized destinations, truncated input and changed
quoted pins. The helper publication at
`6348ffffb843da4a6a89413fa161bd8f7c53cd4e8956746894bda3a232bd030e`
selects the writer at
`4c54dcb67c1a3570d9e6ab35594ce17bebc3ad1375221f96d09d12a2054a1f0c`,
with BodyHash
`56a089347fc925cbd944fd09e5c321de7cc004a9e4f37ee38985eb8a44e6e124`.
The normal launcher's `run_frame` provider and a cold unified Stage 2
still require admission.

The [cold compiler replay](draft/build/server/tests/bootstrap_current_cold_boundary_e2e.py)
binds the historical `64e3911b…` projector, field reader, helper
recognizer and operand writer to their exact archival implementations and
contract. Its `project-call` cases restore the hosted launcher with Stage 0
from separate Git bundles at O0 and O3. An independent byte fixture specifies
the output frame for both row orders, every supported helper and caller
operator, and all four ordered operand pairs. The malformed inputs include
each proper prefix of one valid fixture per row order, every length prefix
set to the maximum U32, and changes to the selected windows, signature
fields, scope fields and row classification. Each binary emits the
expected bytes for 72 valid inputs and rejects 1,586 invalid inputs with
empty output. The [recorded comparison](draft/reports/implementation-073-075-cold-call-projection.json)
preserves both runs with the input and tool identities. The test checks
each frame individually before comparing the aggregate digest.

The [complete archived comparison](draft/src/server/bootstrap_call_projector_comparison.rs)
checks the private projector's exact signature, launcher edge, five
callee requirements and retained compatibility obligations. It recovers
the complete stored block from emitted Rust by reversing the generated
call spellings and the byte type alias. Named replay then uses the
archived provider pins, with the size-type spelling normalized in type
positions. Changes to scan stride, selected writer, exclusive output
span or frame bytes are negative controls. The cold replay remains the
separate artifact observation for the archived path.
Both complete projections produce BodyHash
`0fb9e7d0605018a062c2866721f87c40309a10575661cd6441a65c95c444739c`.

A repeat with Stage 0 artifact
`b8c0b0dfc938da1d6b9c2d06a7b6ca04b5d9321c8948d553186fb18caa28cf50`
reproduced the recorded package pins, emitted Rust digests and the
72 accepted and 1,586 rejected cases per build. The exact compiler
self-projection still returned status 1 at O0 and O3. The repeat reused
the existing Stage 0 binary.

The source admits a field only when its end falls within the input. The
field reader's successful branch has at least four bytes past the current
offset and a payload count at most the remaining length after those four
bytes. The hosted slice length is bounded by `isize::MAX`, so the reader's
failure sentinel `length + 1` fits in `Usize` and is rejected by the caller.
Consequently, `offset + 4 <= end <= length` on the target, and each
iteration initializes one pair of bounds before advancing to the next
offset. The byte scan checks `byte < end - (offset + 4)` using the
pre-header offset, so its indexed byte precedes `end`. The loop initializes
indices 0 through 13 before the role tests.
Exactly one row must match the helper grammar. With the helper first, the
writer receives fields `[7, 0, 2]`; with it second, it receives
`[1, 6, 8]`. Each group supplies, in order, the caller body, helper
implementation and helper contract. The output loan covers the fresh
three-byte array, which is distinct from the shared input windows.
Only a successful writer return reaches the frame
reads of slots 0 through 2.

```mermaid
flowchart TD
    Input["Two function rows and one signature row"] --> Bounds["Scan 14 length-prefixed fields"]
    Bounds --> Roles["Check signature and identify one helper"]
    Roles -->|Helper first| First["Read fields 7, 0, 2"]
    Roles -->|Helper second| Second["Read fields 1, 6, 8"]
    First --> Writer["Populate the fresh three-byte operand array"]
    Second --> Writer
    Writer -->|Success| Frame["Append helper and caller records"]
    Bounds -->|Invalid| Reject["Reject input"]
    Roles -->|Invalid| Reject
    Writer -->|Failure| Reject
```

This diagram follows the historical parser's successful routes and
rejection gates. The replay provides bounded native evidence for those
routes. The diagram was reviewed against the source and replay. Its
GitHub rendering was not checked.

The [named unified form](draft/src/library/named_function_text/call_projector.rs)
retains the original field scan, tuple patterns and frame construction.
Its [canonical projection](draft/src/library/canonical_ast/call_projector.rs)
expresses the tuple selection as ordered branches over the two recognized
operator bytes. The three shared views and the exclusive array are
admitted only when the complete projected body matches. The native path
checks the exact bounded field reader, the helper and writer bodies,
and the shared scanner and operator pins across both parsers. The two
vector calls use the selected stdlib interfaces with their sequence
contracts. The enclosing projector keeps its historical empty behavioral
contract, so the verification report has no behavioral obligations for it.
The structural checks and the dependency compatibility results cover the
stated source fragment and providers.

The [unified replay](draft/build/server/tests/unified_bootstrap_binary_e2e.py)
authors the projector with the current pins and refuses changes to the
table width, role mapping, shared windows, loan mode and provider pins.
It publishes and restores the byte-vector stdlib component and compiler
component from Git. The O0 and O3 File/SQLite builds use the same
independent fixture and exact expected bytes as the historical replay.
Every build emits the expected bytes for all 72 valid frames and
returns an empty vector for all 1,586 invalid frames. The component
VersionHash is `1273ec7a9d9e8d4df3b4438a42afbd9c32bd98e1e7d26b0af9b6c23e751d4156`.
It selects projector implementation
`463cd47a290b3f657aa697aee265e5895444e0c08e374afdc8bf074c36e9843f` with BodyHash
`6d07c18378103721e6e3f385b3ce8fa3a2184549e3a07f0d9a6a631dcf07dee9`
and stdlib VersionHash
`250f29316b2519e300fb9b320f58e07f8a999fba4f9766d732bce6e321825549`.
Stage 0 also replays the portable helper publication. The independent
historical AST comparison, the unified launcher's call to this
component and the executable Stage 2 bootstrap remain open.

The clean Git [launcher replay](draft/build/server/tests/bootstrap_project_subcommands_e2e.py)
uses the shipped hosted entry `217293a4…` and its selected bindings.
`project-guard` sends the exact `5209a0ce…` row through `3f6971a5…`
and emits the expected 39-byte LSX program. The
[unified row-projector replay](draft/build/server/tests/unified_stdlib_vector_e2e.py)
restores the 13 named compiler rows and the exact vector imports from Git
and checks the same row and bytes through cold File/SQLite MCP builds.
`project-helper` passes the shipped `40241c20…` offset row through the
launcher and executes its emitted Rust against `4 + 5 × index` on
`0..=255` and `-1` outside it. Both subcommands reject a truncated
row and a wrong contract pin. The hosted outputs agree across O0/O3.
The replay was reproduced from `git archive 0e0ab92cd56aaa2af5719cbb6b38df788bec4613 draft tools`
with locked Rust 1.85.1 and a fresh Cargo target directory. The rebuilt
`llmlang-stage0` passed the same subcommand and input refusal checks.

The [Stage 0 library check](draft/src/server/bootstrap.rs) now uses the
existing exact body and call checks for the four-function project-call
helper component and the separate two-function framing component.
Previously the two cold publications reached Stage 0's scalar fallback
at `7064c024…` and `713442eb…`. The cold MCP replays now also execute
both components as Stage 0 Rust libraries at O0/O3. The scopes, original
contracts, named text and semantic hashes are unchanged.

| Route | Remaining edge and reason |
| --- | --- |
| `project-call` | `217293a4… → 64e3911b… → 407de300…`. The repinned projector and writer replay as a Linux x86-64 native component. The unified launcher still needs to select the exact scoped projector alongside its own I/O providers. |
| Framing catalog | `22859e6a… → 4ed2e20c… → 39f16c96…` reaches the admitted read-only component. The same catalog body reaches `9e616d92…` for the separate status update with exclusive output and also uses file operations. The exact framing closure does not supply a provider for `project-call`. |
| Unified Stage 2 | The no-argument launcher resolves `55968948…` (`run_frame`). Its [cold Linux fixture](#cold-compiler-frame-requirements-128) checks the selected I/O prototypes. The complete call, ownership and rendering proof and the normal launcher build remain open. The two hosted subcommands and the unified projector establish their respective routes through execution. |

The [stdlib byte-sequence replay](draft/build/server/tests/unified_stdlib_byte_sequence_e2e.py)
selects the exact two source bindings from `stdlib@0.9.42`, keeps their
contracts and derives new signature and implementation identities for
`USize`. The two-function publication is
`d00f172936924f724c67c38db150a7d8dff3fe1e78e6a4a240f1290fabacc65a`.
The [Unit store replay](draft/build/server/tests/unified_simd_store_e2e.py)
uses three exact source bindings from libm. Each whole-block store now
writes the canonical assignment and exact prototype. A clean Git import
reconstructs the complete AST and BodyHash with the original exclusive
destination, vector value and `Unit` result. File and SQLite builds at
O0 and O3 check 256 input blocks per store with neighboring canaries.
Wrong operand order, a shared destination and noncanonical stored wording
fail the replay or wire checks.
The [range replay](draft/build/server/tests/unified_guarded_byte_range_e2e.py)
includes empty and nonempty open suffixes at the endpoint and rejects an
unguarded read. Each replay restores a component publication into cold
storage and checks matching O0/O3 receipts. These are isolated component
publications and supply no new entries in the full shipped-body inventory.

The framing binary search `39f16c96` now publishes with its exact
borrowed comparator and `high - low` measure. The separate
[41-byte status updater](#archived-index-status-updater-comparison-018)
has an archived comparison. Publishing the active catalog still requires
verification of the temporary shared window and the exclusive status write.

Offline conversion of the actual historical builtin and foreign
declarations now writes the named Protobuf body for the admitted syscall
tail and foreign forms. The converted builtin retains its selected
VersionHash and exact primitive reference. Its comparison harness resolves
and exercises read/write against that restored provider. The dependent
buffer and adapter publication guards still apply.

Batch 2 follows batch 1. It covers (6) general memory and ownership,
(7) numeric, bit and SIMD families, (8) callbacks, indirect calls and FFI,
and (9) effects, coroutines and lifecycle. Batch 1 uses only the pieces of
these families required by its witnesses. The native Darwin review deferral
above applies to both batches. Publication and linkage continue to check
their normal requirements.


## Release and development scope

Apply [ADR-079](draft/adr/079-release-only-package-migration.md) before choosing migration or build inputs.

| Inputs | Acceptance |
| --- | --- |
| Both versions explicitly released | Identify the source and destination releases. Run the applicable 107–121 migration, verification, rollback and replay cases against the exact release inputs and provider closure. |
| Either version unreleased | No supported migration in either direction. For small format differences, agents regenerate active packages and consumers with the current tools, update exact pins and run 122–128 on the current checkout. Report ambiguous mappings without publishing. |
| Historical development data | Retain immutable evidence and focused codec vectors. No required historical builder, migration path or full replay suite. |

Exercise the current profile even when no release pair exists. Record the
release cases as inapplicable to that run. Do not count a rehearsal as a
successful release migration or skip current package verification. The
replacement controls below run on current inputs in a single profile.

The Dependencies column lists unconditional prerequisites. The current
bootstrap starts at 122 after 023, 039 and 068. For a release transition,
also require 119–121 before using migrated packages in 123–128 and before
accepting the release checks in 136 and 139. These conditional checks
do not block regeneration of current development packages.

| No. | Agent task | Acceptance criteria | Status | Evidence / remaining work | Dependencies | Components / scope |
| --- | --- | --- | --- | --- | --- | --- |
| 001 | **Preparation.** Repository `aivibeflow/LLMLang`, existing PR #1069, branch `implement/adr-073-075`. Read ADR-073, ADR-074, ADR-075 and related decisions. Check how current the branch is relative to main, review the existing implementation and inspect CI results. Make all subsequent changes on this branch. Do not change accepted architecture decisions without approval. Do not merge the PR into main until all stages are complete. | The implementation baseline is confirmed. Existing compilation and test failures have been identified and fixed. | DONE | The branch includes main at be347c58 and all nine workflows passed on 933825c, including Required CI run 49489682284. [2026-12-15-plan-adr-audit.md](review/2026-12-15-plan-adr-audit.md) [ci-required.yml](.github/workflows/ci-required.yml) | — | repository, ADRs, CI, library primitives |
| 002 | Create a repository document with the complete ADR-073/074/075 implementation plan. For each stage, specify its dependencies, acceptance criteria, affected components and status. Update the document after completing each task. | The plan is saved in the repository. Another agent can resume the work without access to the conversation history. | DONE | The plan records scope, prerequisites, acceptance criteria, evidence and status for all 149 tasks. [plan-adr.md](plan-adr.md) [check_plans.py](tools/check_plans.py) | 001 (baseline) | repository, ADRs, CI, library primitives |
| 003 | Audit the existing primitives in `unified_imports.rs`, `semantic_identity.rs`, `selected_manifest.rs`, `record.rs` and the Protobuf schema. Check conformance to the accepted ADRs, identifier correctness, determinism, error handling and test coverage. Fix any gaps you find. | The existing primitives conform to the ADRs. All their unit tests pass. | DONE | Passing library tests cover exact import keys, validated identity inputs, deterministic manifest ordering, conflicting entries and strict Protobuf decoding on the admitted profile. [unified_imports.rs](draft/src/library/unified_imports.rs) [semantic_identity.rs](draft/src/library/semantic_identity.rs) [selected_manifest.rs](draft/src/library/selected_manifest.rs) [record.rs](draft/src/library/record.rs) [spg.proto](draft/build/library/proto/spg.proto) | 001,002 | repository, ADRs, CI, library primitives |
| 004 | Inventory the existing parsers, ASTs, intermediate representations and mechanisms for resolving types, references, local variables and parameters. Identify which components the canonical semantic AST can reuse. Do not duplicate a parser without a demonstrated need. | A map of the existing components is saved, and a reuse approach has been selected. | DONE | The frontend inventory maps parsing, lexical and type resolution, proof IR and native lowering to the source adapters that reuse them. [plan-adr.md](plan-adr.md) [implementation-073-075-ast.md](draft/adr/implementation-073-075-ast.md) | 001,003 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 005 | **ADR-074.** Specify the canonical semantic AST. Define nodes, typing, semantic references, evaluation order, control flow, lexical scope, ownership, effects, constants, foreign declarations and rules for extending the format. Check coverage of every supported LLMLang construct. | The specification covers the existing language semantics. No semantic information is silently lost. | PARTIAL | [Invariant constructors](#unified-invariant-constructors-005-008-009-011-012-014-018) specify ordered field evaluation and the final move for flat records. The design specifies typed families and rejects unsupported forms, but the edition matrix and coverage of effects and concurrency remain incomplete. [implementation-073-075-ast.md](draft/adr/implementation-073-075-ast.md) [implementation-073-075-unified-profile.md](draft/adr/implementation-073-075-unified-profile.md) | 003,004 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 006 | **ADR-073.** Specify the canonical representation of external package and interface references. Keep the exact identities of the required interface and contract, the stable qualified interface name, the exact package slot and the selected implementation distinct. Preserve the semantics of direct ImplHash calls. | Canonical references do not depend on the selected version of an imported package. Direct ImplHash calls remain exact. | DONE | Changing the provider version preserves the exact package slot, qualified interface, signature, contract and caller identity while direct calls retain their implementation hash. [canonical_ast.rs](draft/src/library/canonical_ast.rs) `PackageCall` [graph_validation.rs](draft/src/server/graph_validation.rs) `provider_pin_change_preserves_requirement_and_identity` | 004,005 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 007 | Implement unambiguous resolution of qualified package and interface paths, including dotted package names and nested namespaces. Disallow implicit aliases and ambiguous resolution. | Tests for unique, missing and ambiguous references pass. | DONE | Nested names resolve against declared dotted packages and the tests reject missing slots, implicit aliases and overlapping matches. [unified_imports.rs](draft/src/library/unified_imports.rs) `resolve_qualified_interface` [graph_validation.rs](draft/src/server/graph_validation.rs) `unknown_alias_and_ambiguous_slots_fail` | 006 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 008 | Implement a typed representation of the canonical AST in Rust. Strictly validate node kinds, fields, types and AST encoding versions. Do not accept arbitrary JSON objects as valid ASTs. | Unknown and invalid ASTs are rejected. All supported nodes have defined semantics. | PARTIAL | [Invariant constructors](#unified-invariant-constructors-005-008-009-011-012-014-018) reuse typed binding and literal nodes with strict field and range checks. The typed codec rejects unknown versions, extra fields, invalid bindings and type mismatches, but the typed representation still lacks some supported language forms. [canonical_ast.rs](draft/src/library/canonical_ast.rs) `envelope_rejects_unknown_versions_and_fields` [canonical_ast.rs](draft/src/library/canonical_ast.rs) `callable_fragment_codec_round_trips_and_rejects_mutations` | 005,006 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 009 | Convert the existing frontend AST to the canonical semantic AST. Resolve the identities of types, functions, constants and other semantic objects before computing BodyHash. | The canonical AST is derived automatically from the existing LLMLang source representation. | PARTIAL | [Invariant constructors](#unified-invariant-constructors-005-008-009-011-012-014-018) resolve named fields, scalar copies and the exact Linux layout before staging. The linked bootstrap comparison resolves generic stdlib byte vector calls and [exact direct pins](#direct-calls-with-borrowed-bytes-018), including both shared inputs. Other operands and declarations remain open. [bootstrap_calls.rs](draft/src/server/bootstrap_calls.rs) [callable_source.rs](draft/src/server/callable_source.rs) `project_callable_source` [scalar_source.rs](draft/src/server/scalar_source.rs) [package_equivalence_snapshot.json](draft/build/server/tests/fixtures/package_equivalence_snapshot.json) | 007,008 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 010 | Normalize local variables and parameters using stable binding identifiers independent of user-defined names. Handle nested scopes, shadowing and capture correctly. | Renaming bound variables does not change BodyHash. Semantically distinct bindings are not merged. | DONE | Renaming parameters, locals and captures preserves identity while shadowed references and changes in capture role remain distinguishable. [canonical_ast.rs](draft/src/library/canonical_ast.rs) `renames_and_shadowing_preserve_binding_identity` [callable_source.rs](draft/src/server/callable_source.rs) `closures_project_capture_roles_and_rename_invariantly` | 008,009 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 011 | Eliminate nonsemantic differences such as comments, whitespace, formatting and valid alternate syntax. Do not apply algebraic rewrites that change the language-defined semantics. | Different text representations of the same AST produce the same BodyHash. Distinct algorithms are not conflated without justification. | PARTIAL | [Invariant constructors](#unified-invariant-constructors-005-008-009-011-012-014-018) normalize shorthand, local renaming and equivalent signed literals while preserving field order. Comments, alternate literals and equivalent loop spellings preserve hashes while changing operands or the returned binding changes them, with other source dialects still unverified. [scalar_source.rs](draft/src/server/scalar_source.rs) `body_identity_ignores_scalar_source_spelling` [callable_source.rs](draft/src/server/callable_source.rs) `loop_identity_rules_collapse_spellings_and_desugaring` | 010 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 012 | During AST canonicalization, preserve evaluation order, side effects, ownership, borrowing, control flow, exceptions, cleanup, concurrency and all other semantically significant operations. | Canonicalization does not change observable behavior. Tests cover every currently supported construct. | PARTIAL | [Invariant constructors](#unified-invariant-constructors-005-008-009-011-012-014-018) check the final move and reject a second use before the record can escape. The [framing comparisons](draft/src/server/bootstrap_direct.rs) keep shared inputs and owned results. The [token consumers](draft/src/server/bootstrap_tokens.rs) preserve repeated scans, short-circuit guards and the computed operator byte. Cleanup, ownership and concurrency remain incomplete across lowering paths. [canonical_ast.rs](draft/src/library/canonical_ast.rs) [unified_source.rs](draft/src/server/unified_source.rs) `fail_closed_nodes_reject_the_unified_lowering` | 011 | server/scalar_source.rs, native.rs, native_methods.rs, changes.rs; library/canonical_ast.rs, signature.rs |
| 013 | Integrate ADR-073 foreign declarations into the canonical AST. Include the exact `(library, type)` pair, symbol and callingConvention. Exclude the selected library version, concrete artifact and derived target ABI. | A change to the semantic fields of a foreign declaration changes BodyHash. Changing only the selected import version does not. | DONE | The foreign body binds the exact library, import policy, symbol and C convention, ignores provider version changes and rejects unsupported conventions. [semantic_identity.rs](draft/src/library/semantic_identity.rs) `foreign_body_identity_uses_the_declaration_without_provider_pin` [unified_imports.rs](draft/src/library/unified_imports.rs) `ForeignDeclaration` | 012 | library/canonical_ast.rs, semantic_identity.rs, unified_imports.rs; frontend and identity tests |
| 014 | Implement the final versioned canonical AST codec. Require deterministic representation, domain separation and strict validation of supported encoding versions. | The same AST has an identical representation in every supported environment. | PARTIAL | [Invariant constructors](#unified-invariant-constructors-005-008-009-011-012-014-018) round-trip signed bounds and reject a forged binding or extra field. The versioned codec rejects duplicate keys, alternate encodings and unknown versions, with matching bytes across all supported environments still unconfirmed. [canonical_ast.rs](draft/src/library/canonical_ast.rs) `decode_body` [canonical_ast.rs](draft/src/library/canonical_ast.rs) `body_codec_rejects_alternate_bytes_and_duplicate_keys` | 013 | library/canonical_ast.rs, semantic_identity.rs, unified_imports.rs; frontend and identity tests |
| 015 | Integrate BodyHash with the new typed canonical AST. Prevent valid BodyHash computation for arbitrary, unvalidated objects. | BodyHash is computed only from a valid canonical semantic AST. | DONE | BodyHash requires the validated canonical envelope and rejects arbitrary JSON, source payloads and malformed semantic nodes. [semantic_identity.rs](draft/src/library/semantic_identity.rs) `body_hash` [canonical_ast.rs](draft/src/library/canonical_ast.rs) `encode_body` | 014 | library/canonical_ast.rs, semantic_identity.rs, unified_imports.rs; frontend and identity tests |
| 016 | Integrate the new ImplHash formula using FunctionSignatureHash, BodyHash, ProvidedContractHash and target scope. Preserve the ADR-050 rules for portable, partially restricted and target-specific functions. | Identical bodies with different target scopes have the same BodyHash but different ImplHash values. | DONE | Portable, architecture-only, OS-only and fully restricted scopes share one BodyHash and produce distinct ImplHash values with fixed signature and contract. [semantic_identity.rs](draft/src/library/semantic_identity.rs) `canonical_scalar_and_target_scope_vectors` [graph.rs](draft/build/library/tests/graph.rs) `a_binding_cannot_widen_or_contradict_a_unified_function_scope` | 015 | library/canonical_ast.rs, semantic_identity.rs, unified_imports.rs; frontend and identity tests |
| 017 | Create fixed canonical hash test vectors for ASTs, BodyHash and ImplHash. Cover name normalization, scope, shadowing, capture, semantic references, foreign declarations, ownership and target scopes. | The hash vectors are reproducible across platforms, field orders and Toolchain runs. | DONE | The same 11 persisted records and three capture vectors agree across Rust and two Python versions, reversed field orders and both registered target profiles. Both toolchains ran on Linux. [unified_vectors.rs](draft/build/library/tests/support/unified_vectors.rs) [check_unified_vectors.py](tools/check_unified_vectors.py) | 016 | library/canonical_ast.rs, semantic_identity.rs, unified_imports.rs; frontend and identity tests |
| 018 | Compare supported unchanged programs across frontends and track pre-release corrections separately. | Unchanged programs match without detected semantic change. Every superseded row has a disposition and every replacement passes current identity, graph and contract checks. | PARTIAL | [Pre-release framing replacement](#pre-release-framing-replacement-018-147) separates the active 55 from the historical comparison corpus. [Invariant constructors](#unified-invariant-constructors-005-008-009-011-012-014-018) compare record observations at O0 and O3 and replay signed and unsigned account obligations. The [offset and span projection closure](#offset-and-span-projection-closure-018) compares two additional shipped compiler dependencies by their original call keys. The [read-only signature search and the row projector](#binary-search-interval-and-borrowed-comparator-018) match under their original pins, as do the three [exclusive SIMD stores](#darwin-declarations-and-simd-store-boundary-018-125). The [framing comparison](#exact-length-field-call-and-framing-header-018) also covers the verification-record writer. The [private UTF-8 scanner](#private-framing-utf-8-scanner-018) adds an exact BodyHash comparison and native boundary tests. The [framing decimal emitter](#private-framing-decimal-emitter-018) also matches under the original vector pins. The [framing JSON emitter](#private-framing-json-emitter-018) also matches under its exact scanner and vector pins. The [generic checked arithmetic](#generic-checked-arithmetic-comparison-018) adds three portable stdlib bodies. The [generic vector comparison](#generic-vector-provider-comparison-018) adds the archived clone, append and push providers. The [decimal record and text comparison](#decimal-record-and-owned-text-comparison-018) adds the constructor, nested writer call and owned-text wrapper. The [owned UTF-8 comparison](#owned-utf-8-provider-comparison-018) adds the copy, string append and scalar append. The [dependency manifest comparison](#framing-dependency-manifest-comparison-018) adds the private V15 profile matcher. The [field-type renderer comparison](#archived-field-type-renderer-018) adds the packed-field caller. The [literal renderer comparison](#framing-literal-renderer-comparison-018) adds the signed I32 and unsigned U16 renderer. The [map-entry comparison](#framing-map-entry-comparison-018) adds the string and unsigned value renderer. The [opaque payload comparison](#framing-opaque-payload-comparison-018) adds the format and Base64 renderer. The [enum declaration comparison](#archived-enum-declaration-comparison-018) adds the bounded variant renderer. The [SIMD byte shuffle comparison](#archived-simd-byte-shuffle-comparison-018) adds the SSSE3 dispatcher and scalar fallback. The [SIMD multiply comparison](#archived-simd-multiply-comparison-018) adds both paths of the packed signed multiply. The [SIMD horizontal sum comparison](#archived-simd-horizontal-sum-comparison-018) adds both paths of the binary64 sum. The [archived frame layout comparison](#archived-bootstrap-frame-layout-comparison-018) adds the checked stride outcome and signed byte reads under their original provider pins. The [archived LZ4 block comparison](#archived-lz4-block-comparison-018) adds the raw block decoder. The [archived guard-projector comparison](#archived-guard-projector-comparison-018) adds the guard dispatcher and source rewriter. The [archived command-projector comparison](#archived-command-projector-comparison-018) adds two dispatchers and two rewrite providers. The [archived read emitter](#archived-read-emitter-comparison-018) adds a match with its original byte grammar. The [archived link validator](#archived-link-validator-comparison-018) adds a match with its original token frames and exact scanner calls. The [detached archive rewrite](#detached-bootstrap-source-rewrite-comparison-018) adds a match for a row outside the released entry graph. The [archived schema renderer evidence](#archived-schema-renderer-evidence-018) checks the emitted sources and exact obligations for ten open rows. The [archived manifest-label reader](#archived-manifest-label-reader-comparison-018) adds a match with its original quoted token scanner and exclusive writes. The [archived index status updater](#archived-index-status-updater-comparison-018) matches under its exact comparator and catalog pins and also records a whole-body match for the archive index parser. The [archived pinned scalar renderer](#archived-pinned-scalar-renderer-018) matches under its original validator, emitter and vector pins. The [archived Linux hello-world comparison](#archived-linux-hello-world-entry-comparison-018) matches the entry under its original stdout and writer pins. The [archived Linux write loop comparison](#archived-linux-write_all-comparison-018) matches the stdlib loop and its original writer call. The [archived macOS write loop comparison](#archived-macos-write_all-comparison-018) independently matches the AArch64 loop at its own writer pin. The [archived Linux File transfer comparison](#archived-linux-file-transfer-comparison-018) matches the two data transfers after restamping their reviewed syscall signatures. The [archived Linux standard stream comparison](#archived-linux-standard-stream-comparison-018) matches all three acquisitions and their shared cleanup. The [archived explicit Linux File close comparison](#archived-explicit-linux-file-close-comparison-018) also matches the owned close and its ordered results. The [owned C-string comparison](#archived-owned-c-string-comparison-018-126-150) preserves the first NUL position and both owned outcomes. The [signed diagnostic](#archived-signed-diagnostic-comparison-018) preserves signed decimal formatting and ordered owned-byte construction. The [borrowed iterator comparison](#archived-borrowed-iterator-comparison-018) adds eight exact stdlib bodies. The [archived Linux read loop](#archived-linux-read_exact-comparison-018) adds its exact exclusive suffix and read-prefix requirement. The [bootstrap stdio forwards](#archived-linux-bootstrap-stdio-forwards-018) match four complete wrappers and the [Linux seek comparison](#archived-linux-seek-comparison-018) matches the signed syscall caller. The [Darwin read loop](#archived-darwin-read_exact-comparison-018) matches under its original File and reader pins, and the [Linux File-open comparison](#archived-linux-file-opening-boundary-018-124-126) matches the complete archived acquisition and metadata paths. The [Darwin seek](#archived-darwin-seek-comparison-018) and [Darwin disposal](#archived-darwin-file-disposal-comparison-018) checks match the static target output, and the [project-call comparison](#shipped-nested-record-inventory-and-project-call-helpers) matches the complete archived compiler body. The [Darwin transfer comparison](#archived-darwin-file-transfer-comparison-018) and [explicit close comparison](#archived-explicit-darwin-file-close-comparison-018) add three exact target-resolved archive matches. The [Darwin standard stream comparison](#archived-darwin-standard-stream-comparison-018) matches three additional AArch64 macOS bodies and their owned descriptor paths. The [archived compiler launcher comparison](#archived-linux-compiler-launcher-comparison-018-128-149) matches the complete hosted entry body. The [Darwin File opening comparison](#archived-darwin-file-opening-comparison-018) closes the last missing stdlib comparison. The [archive comparison of the frame validator](#cold-compiler-frame-requirements-128) adds the complete portable validator. The [archive checks of run_frame](#archived-linux-compiler-launcher-comparison-018-128-149) and the [framing collections](#archived-framing-collection-comparison-018) add six complete bodies. The [archived framing stdout adapter](#archived-framing-stdout-adapter-018) matches under its original File resource closure. The [archived framing file reader](#archived-framing-file-reader-018) matches the original borrow and cleanup paths. The [archived errno access](#archived-errno-access-comparison-018) matches the getter, setter and task or thread slot selector. The [archived F80 square-root helpers](#archived-f80-square-root-helpers-018) match both normalized bands. The [archived libc C veneers](#archived-libc-c-veneer-comparison-018) match byte transfers with and without explicit offsets, and descriptor operations including seeking, mode changes, resizing and synchronization. The comparison also covers the exact writable pair in pipe creation and the two pathname operations. The [hosted pthread comparison](#archived-hosted-pthread-comparison-018) covers the last two libc bodies. The [archived process examples](#archived-argument-echo-and-raw-hello-world-018) and the [two CPU-dispatched word operations](#archived-crc-32c-and-extrq-018) contribute four further matches. The [archived syscall echo](#archived-linux-syscall-echo-018) matches the labelled read/write loops and the diagnostic path at their exact original bindings. The [archived syscall copy](#archived-linux-syscall-copy-018) matches ordered acquisition, transfer, and cleanup under its original closure. The [archived calculator](#archived-linux-calculator-018) adds the complete record, parsing, checked arithmetic and display entry under its original pins. The [archived pipe and poll example](#archived-linux-pipe-and-poll-018) matches its descriptor layout, short-circuit readiness checks and ordered cleanup. The [archived child process](#archived-linux-child-process-018) matches its selected fork and exec paths and the parent wait status ordering. The [archived TCP loopback echo](#archived-linux-tcp-loopback-echo-018) matches the selected address layout, transfer suffixes and descriptor release. The [archived balance entry](#archived-hosted-balance-entry-018) matches checked argument parsing, rollback and commit tuples, reconciliation and report output. The [archived record span parser](#archived-record-field-spans-018) matches its ordered schemas, payload checks and partial output under the original UTF-8 scanner pin. The [archived Boolean digest verification caller](#archived-boolean-digest-verification-caller-018) matches its exact output borrow, success guard and complete expected sequence. The [archived hexadecimal key decoder](#archived-hexadecimal-key-decoding-018) matches the nibble order and complete borrowed decoded key under the original comparison pin. The [archived structure shape material builder](#archived-structure-shape-material-018) matches both ordered byte sequences and the exact return gate under its original vector and provider pins. With the [five guarded libm comparisons](draft/reports/implementation-073-075-libm-guarded-float.md), 679 of 684 historical executable bodies have matched BodyHashes. Five historical refusals have separate pre-release replacements. Ten declarations require separate ABI evidence. [simd_projection.rs](draft/src/server/simd_projection.rs) [stdlib_projection.rs](draft/src/server/stdlib_projection.rs) [package_equivalence_snapshot.json](draft/build/server/tests/fixtures/package_equivalence_snapshot.json) | 017 | library/canonical_ast.rs, semantic_identity.rs, unified_imports.rs; frontend and identity tests |
| 019 | **ADR-075.** Inventory every existing SPG object type involved in package publication. Define the complete set of semantic roots and the rules for selected object membership. Account separately for internal functions, structures, constants, static variables, contracts, exports and lifecycle roots. | The membership specification omits no semantically significant objects. | DONE | The [membership inventory](plan-adr.md#publication-membership-inventory-019) covers all 17 tables, five explicit root kinds, callback and lifecycle roles and exclusions. U035, U045 and U057 track implementation gaps. [selected_manifest.rs](draft/src/library/selected_manifest.rs) [graph_membership.rs](draft/src/library/graph_membership.rs) [publication.rs](draft/src/server/publication.rs) | 005,006 | library/selected_manifest.rs, graph.rs, graph_membership.rs; server/publication.rs; catalog/publication design |
| 020 | Specify the canonical representation of SelectedManifest. Define the exact fields and keys for each record type, sorting, identical-duplicate removal, conflict handling and exclusion of derived fields. | SelectedManifest has a strict versioned schema and does not rely on arbitrary JSON objects. | DONE | The typed v1 schema sorts entries, collapses identical duplicates, rejects conflicting keys and excludes provider pins and the enclosing version from the digest. [selected_manifest.rs](draft/src/library/selected_manifest.rs) `SelectedManifest` [graph_membership.rs](draft/src/library/graph_membership.rs) `validate_membership_closure` | 019 | library/selected_manifest.rs, graph_membership.rs, graph.rs; server/publication.rs; catalog/publication design |
| 021 | Specify the inputs of VersionHash, Content Hash, BodyHash, ImplHash, build receipts and verification contexts. Preserve historical formulas. | A table of identity dependencies is saved. Cycles and self-reference are excluded. | DONE | The [identity table](#identity-dependencies-021) separates semantic identities, exact build inputs and the premises of each proof. [Profile](draft/adr/implementation-073-075-unified-profile.md) | 020 | library/selected_manifest.rs, graph.rs; catalog/publication design |
| 022 | Specify exact resolution against the current unified publication and explicit restoration for supported replay. | Check root and provider versions, slot pins and native selections. Reject missing or changed inputs. Restoring the original closure permits replay within the supported profile. | DONE | The [resolution policy](#exact-publication-resolution-022) compares explicit inputs for each reached edge and the root. [publication_storage.rs](draft/src/server/publication_storage.rs) `build_inputs` and [transitive replay](draft/build/server/tests/unified_transitive_e2e.py) | 021 | library/selected_manifest.rs, graph.rs; catalog/publication design |
| 023 | **Joint integration.** Specify one new SPG profile that implements ADR-073, ADR-074 and ADR-075 together. Define its tables, fields, keys, constraints, relationships, codec, profile identification and supported language-version combinations. Do not create three separate interim production profiles. | The complete new profile specification is saved. Historical V15/V16/V17 profiles remain unchanged. | PARTIAL | The joint profile specifies tables, keys, wire formats, version dispatch and historical coexistence with production adoption gated separately. The canonical text codec and framing are pending under U150. [implementation-073-075-unified-profile.md](draft/adr/implementation-073-075-unified-profile.md) [spg.proto](draft/build/library/proto/spg.proto) | 018–022 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 024 | Register the new SPG wire profile among the Toolchain's supported profiles and give it an explicit identity. Do not infer the profile solely from the presence of the IMPORTS table. | The Toolchain distinguishes the new and historical profiles without interpreting the data heuristically. | DONE | Manifest registration selects the reader before row decoding and rejects unknown or inconsistent profiles even when both layouts contain IMPORTS. [record.rs](draft/src/library/record.rs) `WireProfile` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `manifest_members_identify_the_registered_profiles` | 023 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 025 | Update the Protobuf IMPORTS schema for the new profile. Use `library`, `type`, optional `version` and the composite key `(library, type)`. Exclude importHash, ABI and callingConvention from the import record. | All five import types serialize and deserialize. Historical records retain their original encoding. | DONE | All five policies round-trip with the composite library and type key and optional version while historical import and symbol records retain their encoding. [spg.proto](draft/build/library/proto/spg.proto) [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `all_five_import_types_round_trip_through_the_unified_read_path` [persistence.rs](draft/build/library/tests/persistence.rs) `preserves_legacy_imports_and_round_trips_v17_symbol_references` | 024 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 026 | Implement the Protobuf FUNCTIONS schema for the new profile with canonical LLMLang text from the name-preserving AST, BodyHash, ImplHash, FunctionSignatureHash, ProvidedContractHash, arch and os. | New function records have a strict deterministic representation and verifiable identities. | PARTIAL | The named Protobuf record carries canonical text, the exact scalar prototype and typed references for direct and qualified scalar calls. The codec proves byte-identical re-encoding and rejects changed text, altered types and missing metadata. The pure entry replay retains `() -> ExitStatus` while checking the I32 body projection. The decimal record constructor carries the exact result TypeHash in its named context and validates LayoutHash against the selected declaration. The owned Text projections retain exact references in the same Protobuf metadata. The standalone affine transfer reconstructs the typed allocation conversion and both result variants without additional wire fields. The experimental AST records remain readable. [record.rs](draft/src/library/record.rs) `named_ordinary_scalar_wire_replays_the_carried_prototype` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `unified_function_identity_substitution_fails_closed` | 025 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 027 | Implement the Protobuf representation of the new foreign declarations and callingConvention. Reject missing or unsupported calling conventions. | Foreign declarations round-trip without changing semantics. | DONE | The [selected declaration replay](#u027-and-u150-reversible-foreign-declarations) checks the single named Protobuf body for all ten selected foreign declarations and restores both Linux callback routes. Both authoring forms preserve the exact native import pair, symbol and C convention. Missing or unsupported conventions fail. The earlier AST envelope has separate compatibility vectors. [record.rs](draft/src/library/record.rs) `foreign_records_carry_the_envelope_as_their_single_encoding` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `unified_foreign_declaration_resolves_the_exact_pair_through_graph_admission` | 026 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 028 | Implement the VERSIONS Protobuf schema for the new profile with VersionHash and without the historical version and bindingHash fields. Store either SelectedManifest or fully reconstructible membership. | The selected content uniquely determines the publication version. | DONE | Version records retain VersionHash and the typed Protobuf selection, with inconsistent digests and divergent stored membership rejected. [record.rs](draft/src/library/record.rs) `canonical_version_records_round_trip_byte_exact` [graph.rs](draft/build/library/tests/graph.rs) `unified_readers_reject_inconsistent_publication_membership` | 027 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 029 | Update the schemas of related tables, including BINDINGS, STRUCTURE_BINDINGS, EXPORTS, STATIC_VARIABLES and any other objects the new profile requires. Preserve all existing semantic guarantees for these objects. | All new records and foreign keys conform to the shared profile specification. | DONE | Graph admission checks stamped bindings, structure bindings and exports against the selection and tests the provisional static identity against its owner and exact structure revision. The formula remains unapproved. [graph_membership.rs](draft/src/library/graph_membership.rs) `check_version_stamped_tuples` [graph.rs](draft/build/library/tests/graph.rs) `unified_static_variable_identity_binds_the_supplied_package` | 028 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 030 | Strictly validate new-profile records on read and write. Check required fields, permitted types, primary keys, encoding versions, canonical form, hashes and prohibited fields. | Corrupted, tampered and noncanonical records are rejected. | PARTIAL | Storage and graph tests reject malformed keys, stale identities and inconsistent publication records, but validation lacks a complete family-by-edition matrix. [spg.rs](draft/src/library/spg.rs) `check_semantic_record` [graph.rs](draft/src/library/graph.rs) `from_unified_package` | 029 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 031 | Integrate the new profile into SPG `save/load`. Support reading and writing all tables and the manifest, deterministic dumps and atomic publication of the on-disk representation. | The current profile round-trips. Check retained V15/V16/V17 codecs on fixed vectors and applicable release inputs. | PARTIAL | The complete table set round-trips, failed writes leave no directory, and historical V15, V16 and V17 fixtures retain their codec behavior. The scalar, balance-transfer and compound MCP replays restore named bodies from clean Git under File and SQLite and preserve the recorded references and identities. The owned Text compositions and standalone affine UTF-8 transfer replay identical stored rows and native receipts in both stores at O0 and O3. The pure entry exits with status 3 after each cold O0/O3 build. The offline exact-call rehearsal replays the remapped Protobuf body in independent processes. Remaining body forms are tracked under U150. [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `complete_unified_package_round_trips_through_every_table` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `historical_packages_resave_byte_identical` [graph.rs](draft/build/library/tests/graph.rs) `exact_layout_archive_selects_the_adopting_graph` | 030 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 032 | Remove manifest.dependencies only from the new profile. Keep historical manifests in their original format. Do not allow two sources of truth for a new-profile package's dependencies. | The new profile uses only IMPORTS for dependencies. Supported historical manifests retain their original encoding. | DONE | Unified manifests reject even an empty dependencies member and preserve IMPORTS as the sole dependency source while historical readers retain the original field. [spg.rs](draft/src/library/spg.rs) `read_manifest` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `unified_manifests_reject_the_dependencies_member_even_when_empty` | 031 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 033 | Integrate the new tables and formats with Content Hash, indexes, random record access, rebuild_index, the cache-hit path and Protobuf JSON dumps. | Indexes are deterministic. A cache hit cannot bypass validation that a record belongs to the profile. | DONE | Repeated dumps and rebuilt indexes agree, random reads check content and a cached record still undergoes profile validation. [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `cache_hit_path_validates_profile_membership` [spg.rs](draft/src/library/spg.rs) `rebuild_index` | 032 | library/record.rs, spg.rs, language_version.rs, spg.proto; wire codec and indexes |
| 034 | Integrate the new profile into SPG Graph. Implement the object types, primary keys, relationships and inbound and outbound references for the new IMPORTS, FUNCTIONS, VERSIONS and SelectedManifest. | The graph builds correctly for the new profile and detects invalid references. | DONE | SelectedMember resolves the owner's exact manifest in both directions after typed reference admission. Cache reload, linked provider exclusion, historical rows and invalid references are tested. [graph.rs](draft/src/library/graph.rs) `resolve_publications` [graph.rs](draft/build/library/tests/graph.rs) [unified_profile.rs](draft/build/library/tests/unified_profile.rs) [unified_cycle_e2e.py](draft/build/server/tests/unified_cycle_e2e.py) | 033 | library/graph.rs, canonical_ast.rs; server compiler and verification lowering |
| 035 | Extract semantic dependencies directly from the canonical AST. Include internal calls, external interfaces, types, structures, constants, callbacks, static variables, contracts and proof references. | AST traversal omits no semantically significant relationship. | PARTIAL | [The greeting reaches retained types, enum constants and cleanup](#target-specific-refinement-replay). [Graph tests](draft/build/library/tests/graph.rs) `inline_closure_retains_its_exact_callee_and_requirement` and `unresolved_callback_parameter_fails_closed` exercise nested exact calls, independent pin omissions and unresolved parameter rejection. `proof_only_package_requirement_rejects_mixed_pins` checks the retained proof prototype. [Checked applications](draft/src/library/checked_callback.rs) bind an exact local consumer and an exact local or package target. The [SPG round trip](draft/build/library/tests/graph.rs) checks both nested type pins and both local calls. Bare parameters remain inadmissible. | 034 | library/graph.rs, canonical_ast.rs; server compiler and verification lowering |
| 036 | Integrate BodyHash and ImplHash validation into SPG Graph admission. Reject records with tampered identities and reject collisions. | No function enters the new-profile graph without identity validation. | DONE | Admission rederives both function identities before insertion and rejects modified bodies, relabeled keys and a second payload under the same ImplHash. [graph.rs](draft/src/library/graph.rs) `from_unified_package` [graph.rs](draft/build/library/tests/graph.rs) `tampered_unified_function_identity_fails_graph_admission` [graph.rs](draft/build/library/tests/graph.rs) `a_second_payload_under_one_impl_hash_fails_admission` | 035 | library/graph.rs, canonical_ast.rs; server compiler and verification lowering |
| 037 | Integrate the canonical AST into the existing compilers and backend lowering. Reuse existing mechanisms without semantic loss. Do not accept unvalidated source text as an alternative source of truth. | A minimal new-profile program goes from AST to an executable result. | DONE | The compiler lowers a validated canonical scalar program through the existing backend and the executable returns 3 without an alternate source body. [unified_source.rs](draft/src/server/unified_source.rs) `scalar_ir` [lib.rs](draft/src/server/lib.rs) `unified_vertical_path_runs_a_minimal_package` | 036 | library/graph.rs, canonical_ast.rs; server compiler and verification lowering |
| 038 | Integrate the canonical AST into proof-obligation generation and formal verification. Ensure that the verified AST is the one compiled. | The verifier and compiler use the same semantic representation. | PARTIAL | The [checked application](draft/src/server/publication/callback_tests.rs) uses canonical proof projection with a retained contract. Its native ABI remains open. The scalar verifier and compiler share AST lowering, but the scalar signature gate still rejects all 359 system-call adapter sites. [unified_source.rs](draft/src/server/unified_source.rs) `scalar_ir` [lib.rs](draft/src/server/lib.rs) `unified_verification_derives_obligations_from_the_canonical_ast` [2026-12-15-pr-1069-follow-up.md](review/2026-12-15-pr-1069-follow-up.md) | 037 | library/graph.rs, canonical_ast.rs; server compiler and verification lowering |
| 039 | Run a vertical integration test on a simple new-profile package with no external dependencies: AST creation, identity computation, SPG save/load, Graph, compilation and verification. | The complete minimal path works without substituting isolated test stubs for production components. | DONE | The minimal package passes verification, commit, SPG reload, graph admission and fresh import with the same selected inputs, then compiles and returns 3. [lib.rs](draft/src/server/lib.rs) `unified_vertical_path_runs_a_minimal_package` [lib.rs](draft/src/server/lib.rs) `unified_mcp_cycle_covers_the_full_vertical_path` | 023–038 | library/graph.rs, canonical_ast.rs; server compiler and verification lowering |
| 040 | **ADR-073.** Implement the production resolver for exact package slots from IMPORTS. Check edition compatibility, package availability and authorization. Do not substitute a different version for a missing selected version. | Available exact dependencies resolve. Missing, ambiguous and incompatible dependencies are rejected. | DONE | The resolver checks the active catalog in the admitted authorization scope and rejects missing pins, ambiguous unpinned providers and incompatible editions. [unified_resolution.rs](draft/src/server/unified_resolution.rs) `select` [lib.rs](draft/src/server/lib.rs) `unified_import_slots_fail_closed_on_missing_ambiguous_and_incompatible_providers` | 023–039 | library/unified_imports.rs, graph.rs; server/native.rs, catalog and dependency traversal |
| 041 | Keep each package's dependencies separate when building the linked graph. Resolve imports in the calling package's own context. Do not accidentally use imports with the same names from another package. | Package scopes remain isolated during transitive resolution. | DONE | The linked graph shares structural keys. Traversal retains every reached owner, resolves each version locally and rejects incompatible selections. A client pin cannot displace the vendor slot. [publication.rs](draft/src/server/publication.rs) `visit_implementation` [lib.rs](draft/src/server/lib.rs) `unified_transitive_foreign_import_uses_the_declaring_packages_slot` | 040 | library/unified_imports.rs, graph.rs; server/native.rs, catalog and dependency traversal |
| 042 | Integrate existing BINDINGS and STRUCTURE_BINDINGS selection with the new dependency resolver. Select target-specific implementations before traversing their dependencies. | Dependencies of unselected target bindings do not enter the required build closure. | PARTIAL | [The selected File layout and both scalar platform branches replay on Linux](#target-specific-refinement-replay). [Semantic traversal](draft/src/server/publication/semantic.rs) selects exact owner structure bindings by version, declaration and ABI, and checks nested layout consistency. [Lifecycle tests](draft/src/server/publication.rs) mutate version, type and layout independently. [Callback selection](draft/src/server/publication/callback_tests.rs) checks the exact package version, retained prototype and selected implementation. Broader provider ABI coverage remains open. | 041 | library/unified_imports.rs, graph.rs; server/native.rs, catalog and dependency traversal |
| 043 | Compute the target-reachable dependency closure from entry points, exports and other required build roots. Traverse transitive dependencies to a fixed point. | A build requires only dependencies reachable for the selected target. | PARTIAL | [Each scalar target reaches only its own relay and static provider](#target-specific-refinement-replay). [Target traversal](draft/src/server/publication.rs) visits entry, selected interfaces, explicit verification roots, reached owner statics and cleanup providers. `unified_linux_build_ignores_an_unavailable_macos_only_dependency` checks pruning. [Two-target callback selection](draft/src/server/publication/callback_tests.rs) checks platform pruning for closed unary applications. General indirect calls remain open. | 042 | library/unified_imports.rs, graph.rs; server/native.rs, catalog and dependency traversal |
| 044 | Extend dependency closure to types, layouts, contracts, constants, callbacks, indirect call targets and proof dependencies. Handle unknown indirect call targets conservatively. | Semantically required dependencies that do not execute directly are retained. | PARTIAL | [The greeting distinguishes retained disposal from emitted close](#target-specific-refinement-replay). [Semantic traversal](draft/src/server/publication/semantic.rs) follows signature, layout, constant and contract edges and owning rules. [Proof cycle mutations](draft/src/server/publication.rs) check missing callees and required contracts. [Checked signature operands](draft/src/library/checked_callback.rs) retain the nested signature and required function contract. [MCP refinement tests](draft/src/server/publication/callback_tests.rs) prove weaker premises and stronger guarantees and reject a false guarantee, stronger premise, unguarded caller and unregistered target. General higher-order targets and full feature checks remain open. | 043 | library/unified_imports.rs, graph.rs; server/native.rs, catalog and dependency traversal |
| 045 | Include static initializers, destructors, cleanup and other lifecycle dependencies in dependency closure. | Dependencies needed only during initialization or shutdown resolve correctly. | PARTIAL | [A cold greeting build requires its exact destructor and transitive close provider](#target-specific-refinement-replay). [Cleanup test](draft/src/server/publication/cleanup_tests.rs) checks MCP refusal of a scalar syscall substitute and separately walks an in-memory structure binding through its associated operation to the exact package. [Static tests](draft/src/server/publication.rs) cover nested closed literals. [Emitted record tests](draft/src/server/native_record/ordinary_cleanup_tests.rs) exercise complete and partial owners with instrumented cleanup bodies. [Native startup](draft/src/server/native_static.rs) builds and runs an MCP-authored Linux package diamond with typed static slots. Separate probes check nested values at startup and an initialized, mutable image without startup. An MCP-built hosted export executes. Production direct-entry profiles and independent shutdown hooks remain open. | 044 | library/unified_imports.rs, graph.rs; server/native.rs, catalog and dependency traversal |
| 046 | Diagnose package and lifecycle dependency cycles according to the existing graph rules. Ensure traversal terminates and initialization order is deterministic. | Permitted cycles are handled correctly. Forbidden cycles are rejected with diagnostics. | PARTIAL | [Target graph](draft/src/server/publication/semantic.rs) orders reached static declarations by dependency then owner and hash. [Tests](draft/src/server/publication.rs) cover a finite proof cycle, stale self-call and rejected self-reading initializer. [Resolver tests](draft/src/server/lib.rs) retain package cycle and competing pin diagnostics. The current closed initializer subset cannot call another initializer. The [native order test](draft/src/server/native_static.rs) checks dependency-first stores before the runtime or hosted main. [Schedule mutations](draft/src/server/publication.rs) reject reordered or missing slots and a dependency cycle. Other target execution remains open. | 045 | library/unified_imports.rs, graph.rs; server/native.rs, catalog and dependency traversal |
| 047 | Resolve each foreign declaration by the exact `(library, type)` pair in the calling package's context. Disallow references from foreign declarations to native_package. | Native imports resolve without importHash or ambiguous policy substitution. | DONE | Lowering consumes the exact pair from the selected owner. Another package, a different policy and native_package all fail the control. [unified_native.rs](draft/src/server/unified_native.rs) `foreign_resolution_cannot_borrow_a_different_packages_import_or_policy` [native.rs](draft/src/server/native.rs) | 046 | library/unified_imports.rs, graph.rs; server/native.rs, catalog and dependency traversal |
| 048 | Implement a model for candidate native artifacts. Account for target compatibility, library version, ABI constraints, provider constraints, provenance and artifact identity. | Ineligible artifacts are excluded before linkage selection. | DONE | The candidate model filters reported artifacts by target ABI, slot, version and provider constraints before ranking and preserves provenance and identity. [native_candidates.rs](draft/src/library/native_candidates.rs) `eligible_candidates` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `unified_native_candidates_exclude_ineligible_artifacts_before_linkage_selection` | 047 | server/native.rs, c_abi.rs; library/c_abi.rs, structure_layout.rs; build receipts |
| 049 | Integrate the five IMPORTS types into the production linkage resolution. For `*_first`, allow fallback only when no suitable candidate of the preferred type exists. | All linkage-matrix combinations are covered by production tests. | DONE | The public resolver tests all five slot types and linkage availability combinations, with fallback only for an empty preferred set. [native_candidates.rs](draft/src/library/native_candidates.rs) `resolve_import_slot` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `unified_linkage_matrix_resolves_every_combination_through_the_production_chain` | 048 | server/native.rs, c_abi.rs; library/c_abi.rs, structure_layout.rs; build receipts |
| 050 | Implement the deterministic choice of a concrete artifact among the eligible candidates of one linkage type. Do not perform fallback after a verification failure or mandatory post-selection validation. | The choice is reproducible. A failed validation of the selected artifact blocks the build. | DONE | The selected digest now controls staging even when a different same-name archive appears first. Post-selection changes fail without fallback. File tests cover SDK selection on Linux. Native macOS execution remains under U055. [lib.rs](draft/src/server/lib.rs) `unified_archive_staging_honors_the_selected_identity` [c_abi.rs](draft/src/server/c_abi.rs) `unified_darwin_probe_uses_only_the_selected_sdk_file` | 049 | server/native.rs, c_abi.rs; library/c_abi.rs, structure_layout.rs; build receipts |
| 051 | Use callingConvention when computing the Function ABI Contract from the full target ABI profile, signature, selected layouts, alignment, data model and ABI attributes. Do not use the host ABI for cross-builds. | The ABI is derived from the target platform. Unsupported combinations are rejected. | DONE | Target profile tests cover calling conventions, aggregate alignment and register rules, and a macOS declaration rejects a Linux layout during graph and build checks. [abi_contract.rs](draft/src/library/abi_contract.rs) `function_abi_contract` [unified_native.rs](draft/src/server/unified_native.rs) `ruled_macos_aggregate_refuses_a_linux_layout_in_graph_and_build` | 050 | server/native.rs, c_abi.rs; library/c_abi.rs, structure_layout.rs; build receipts |
| 052 | Support callingConvention for function pointers and callbacks crossing the native boundary. Preserve compatibility of types, layouts and argument-passing rules. | ABI-incompatible function pointers and callbacks are rejected. | PARTIAL | The model rejects function pointer and callback convention and layout mismatches, with no end-to-end unified callback lowering test. [abi_contract.rs](draft/src/library/abi_contract.rs) `check_callback_boundary` [abi_contract.rs](draft/src/library/abi_contract.rs) `callbacks_reject_convention_mismatch_and_incompatible_contracts` | 051 | server/native.rs, c_abi.rs; library/c_abi.rs, structure_layout.rs; build receipts |
| 053 | Update the native lowering, the linker and the cross-compilation pipeline for the new imports and the computed ABI. | Real static and shared libraries link through the new production resolver. | DONE | The Linux x86-64 GNU builds call a real archive and a relocatable shared provider. Bad exports and unresolved references stop the build even with a usable archive. U055 tracks native macOS execution. [lib.rs](draft/src/server/lib.rs) `unified_shared_provider_is_bound_to_the_checked_companion_without_archive_fallback` [c_abi.rs](draft/src/server/c_abi.rs) | 052 | server/native.rs, c_abi.rs; library/c_abi.rs, structure_layout.rs; build receipts |
| 054 | Integrate the exact resolved native artifacts, the actual linkage, the ABI, the symbol, the provenance and the assumptions into the build receipts and the verification context. | Native dependency resolution is fully reproducible from the saved context. | DONE | The scoped verifier and its proof cache bind the hash of the resolved rows, including owners, ABI, artifact, symbol and assumed contract. Replay rejects changed inputs and preserves the prior output. [lib.rs](draft/src/server/lib.rs) `unified_build_receipt_records_the_resolved_native_artifact_reproducibly` [unified_native.rs](draft/src/server/unified_native.rs) | 053 | server/native.rs, c_abi.rs; library/c_abi.rs, structure_layout.rs; build receipts |
| 055 | Create the vertical test of two target bindings of one package with different external dependencies. Exercise Linux x86_64 and macOS aarch64. Use the production resolver, not just the individual selection functions. | The Linux build does not require the macOS backend and vice versa. A missing own required dependency raises an error. | PARTIAL | [One interface selects distinct two-hop Linux and Darwin paths](#target-specific-refinement-replay). Linux builds with its own archive and rejects its absence, with the reciprocal macOS run deferred under the [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149). [lib.rs](draft/src/server/lib.rs) `unified_two_target_vertical_resolves_only_its_own_target_dependencies` | 054 | server/native.rs, c_abi.rs; library/c_abi.rs, structure_layout.rs; build receipts |
| 056 | **ADR-075.** Implement strictly typed SelectedManifest according to the approved specification. Replace arbitrary JSON fields with typed records or validated schemas. | Every SelectedManifest field has defined constraints and a canonical representation. | DONE | Typed collection tests cover allowed fields, canonical ordering, duplicate keys, conflicting rows and strict wire decoding. [selected_manifest.rs](draft/src/library/selected_manifest.rs) `projection` [selected_manifest.rs](draft/src/library/selected_manifest.rs) `typed_collections_reject_unknown_fields_on_the_wire` | 019–023,034 | library/selected_manifest.rs, record.rs; server/changes.rs, lib.rs; catalog and publication tests |
| 057 | Build SelectedManifest automatically from the selected SPG publication. Use the entire publication across all supported targets, rather than a single build's closure. | SelectedManifest contains all selected semantic objects and no unrelated historical objects. | PARTIAL | [The two-target manifest retains both bindings and both declared imports](#target-specific-refinement-replay). [Publication](draft/src/server/publication.rs) retains every declared target binding and explicit static. [Lifecycle validation](draft/src/server/publication/semantic.rs) checks associated cleanup for each bound record ABI. [Membership tests](draft/src/library/graph_membership.rs) cover target union and history exclusion. [Callback tests](draft/src/server/publication/callback_tests.rs) compare both local target implementations in the manifest with each selected closure. Independent lifecycle roles and general callback selection remain open. | 034,035,056 | library/selected_manifest.rs, graph_membership.rs, record.rs; server/publication.rs; catalog and publication tests |
| 058 | Validate membership completeness, resolution of every reference and each object's membership in the selected publication. Include semantic roots, lifecycle roots and internal dependencies. | Incomplete or inconsistent SelectedManifest values are rejected. | DONE | Reprojection rejects missing reached objects, orphan members and inconsistent binding tuples during admission and import on the supported profile. [graph_membership.rs](draft/src/library/graph_membership.rs) `validate_membership_closure` [graph.rs](draft/src/library/graph.rs) `check_stored_publication` [publication.rs](draft/src/server/publication.rs) `check_import` | 057 | library/selected_manifest.rs, graph_membership.rs, record.rs; server/publication.rs; catalog and publication tests |
| 059 | Integrate VersionHash with the final SelectedManifest. Include implementations, interfaces, bindings, structure bindings, imports without version, exports, constants, structures, static variables, contract userRequestTexts and additional semantic roots. | VersionHash follows the complete ADR-075 formula. | DONE | An independent digest vector checks the canonical projection over selected collections, roots and versionless import slots. [graph_membership.rs](draft/src/library/graph_membership.rs) `version_hash_matches_the_independent_canonical_formula` [selected_manifest.rs](draft/src/library/selected_manifest.rs) `projection` | 058 | library/selected_manifest.rs, graph_membership.rs, record.rs; server/publication.rs, changes.rs; catalog and publication tests |
| 060 | Check canonicalization of contract userRequestTexts against the existing collection rules. Preserve the exact requirement text. Exclude review records, verification runs and other nonsemantic history. | Changing requirements changes VersionHash but does not by itself change the behavioral ContractHash. | DONE | Changing exact request text moves VersionHash alone, while review records, obligations and verification runs leave it unchanged. [changes.rs](draft/src/server/changes.rs) `unified_stamp_moves_the_version_hash_only_for_request_texts` [graph_membership.rs](draft/src/library/graph_membership.rs) `selected_contracts_move_the_version_hash_while_obligations_and_runs_do_not` | 059 | library/selected_manifest.rs, graph_membership.rs, record.rs; server/publication.rs, changes.rs; catalog and publication tests |
| 061 | Compute VersionHash before filling the foreign keys that refer to it. Then add VersionHash automatically to BINDINGS, STRUCTURE_BINDINGS, EXPORTS and related records. | There is no self-reference or iterative hashing. | DONE | The production stamp computes VersionHash before filling binding, structure binding and export rows and repeats idempotently. [changes.rs](draft/src/server/changes.rs) `unified_stamp_populates_foreign_keys_without_self_reference` | 060 | library/selected_manifest.rs, record.rs; server/changes.rs, lib.rs; catalog and publication tests |
| 062 | Reconstruct SelectedManifest and recompute VersionHash when importing and reading a published package. | Tampered VersionHash values and mismatched content are rejected. | DONE | Published reads and import reconstruct the selected content and reject substituted identities and inconsistent stored rows. [publication.rs](draft/src/server/publication.rs) `check_import` [graph.rs](draft/src/library/graph.rs) `check_stored_publication` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `unified_version_identity_substitution_fails_closed` | 061 | library/selected_manifest.rs, record.rs, graph.rs; server/changes.rs, lib.rs, publication.rs; catalog and publication tests |
| 063 | Address the live publication by package name. Keep exact import versions and their owner separate from VersionHash and from proof history. | A changed import pin changes the recorded inputs while the importing VersionHash remains stable. A history-only change cannot affect semantic identity or build selection. | DONE | [publication_storage.rs](draft/src/server/publication_storage.rs) `publication_inputs` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `unified_import_pin_matrix` `unified_verification_history_vector` [lib.rs](draft/src/server/lib.rs) `unified_catalog_uses_names_and_rejects_historical_selectors` | 062 | library/selected_manifest.rs, record.rs; server/changes.rs, lib.rs; catalog and publication tests |
| 064 | Keep one current unified publication per package across all publication paths. | Commit and import replace the prior publication. Catalog, indexes, caches, closed workspaces, disk storage and restart expose no retired contents. | DONE | Commit and import replacements retire stale contents, invalidate dependent state and leave one live directory across file and SQLite restarts. [live_publication.rs](draft/src/server/live_publication.rs) `activate` [lib.rs](draft/src/server/lib.rs) `unified_publication_replaces_one_live_directory_and_discards_retired_snapshots` | 063 | library/selected_manifest.rs, record.rs; server/changes.rs, lib.rs; catalog and publication tests |
| 065 | Resolve fresh and replayed dependencies against the current unified catalog. | Fresh resolution checks the exact pinned VersionHash. Replay rejects changed import requirements even when a reached provider retains its version. | DONE | [lib.rs](draft/src/server/lib.rs) `unified_build_replays_only_the_exact_active_dependency_receipt` rejects stale, added or forged inputs. `unified_replacement_invalidates_verified_and_replayed_transitive_inputs` checks the transitive case. | 064 | server/lib.rs; catalog and publication tests |
| 066 | Check for VersionHash collisions at publication by comparing the complete canonical selected content. Do not classify changes to excluded fields as VersionHash collisions. | Publishing identical content is idempotent. Different content under the same hash causes an integrity error. | DONE | Replacement compares canonical selected content, accepting equivalent publications and rejecting conflicting content under one VersionHash. [live_publication.rs](draft/src/server/live_publication.rs) `check_replacement` [lib.rs](draft/src/server/lib.rs) `unified_publication_fails_closed_on_a_version_hash_collision` | 065 | library/selected_manifest.rs, record.rs; server/changes.rs, lib.rs; catalog and publication tests |
| 067 | Replace unified publications atomically under concurrent commit and import. | A failed replacement leaves the current publication intact. A successful replacement discards superseded contents, including on recovery. | DONE | Competing commit and import compare the same predecessor. Both stores recover across five process exits per operation and reject a missing live tree. [lib.rs](draft/src/server/lib.rs) `unified_exchange_recovery_distinguishes_exact_pins_at_one_version` covers a pin-only change. [transaction_tests.rs](draft/src/server/transaction_tests.rs) `unified_replacements_recover_after_process_exit` `concurrent_import_and_commit_compare_the_same_predecessor` | 066 | library/selected_manifest.rs, record.rs; server/changes.rs, lib.rs; catalog and publication tests |
| 068 | Derive the unified publication version without requiring a manual binding label. | Publication returns the package name, VersionHash, exact import pins and a stable package location. | DONE | [lib.rs](draft/src/server/lib.rs) `unified_publication_computes_identifiers_without_a_manual_binding_version` and `unified_publication_replaces_one_live_directory_and_discards_retired_snapshots` check unlabelled publication and replacement. | 067 | library/selected_manifest.rs, record.rs; server/changes.rs, lib.rs; catalog and publication tests |
| 069 | Create fixed VersionHash, row content and import pin vectors. Cover record permutations, exports, static initializers, contract requests, changes to IMPORTS.version, extraneous historical objects and verification history. | Tests confirm all stated identity change and stability rules. | DONE | Fixed vectors cover permutations, exports, initializers, import pins, historical objects and verification records. The stamp test isolates request text changes. [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `unified_version_hash_vectors_cover_exports_and_permutations` [unified_profile.rs](draft/build/library/tests/unified_profile.rs) `exact_rows_survive_republication_at_the_same_version` [changes.rs](draft/src/server/changes.rs) `unified_stamp_moves_the_version_hash_only_for_request_texts` | 068 | library/selected_manifest.rs, record.rs; server/changes.rs, lib.rs; catalog and publication tests |
| 070 | **ADR-073.** Compare the previous and candidate workspaces to detect changed package import pins. Integrate the existing changed_package_pins primitives into the production workspace. | All added, removed and changed package pins are detected automatically. Include same-VersionHash transitive replacement under [the shared controls](#replacement-controls). | DONE | Verify reports added, removed and changed pins. The resolver checks affected importers before switching a pin under a stable VersionHash. [unified_resolution.rs](draft/src/server/unified_resolution.rs) `check_replacement_paths` and [conflicting paths](draft/build/server/tests/unified_transitive_e2e.py) [lib.rs](draft/src/server/lib.rs) `unified_verify_detects_added_removed_and_changed_package_pins` [lib.rs](draft/src/server/lib.rs) `unified_replacement_invalidates_verified_and_replayed_transitive_inputs` | 040,062–068 | server/lib.rs verify/commit diagnostics; library/unified_imports.rs existing primitive |
| 071 | Resolve the new provider interface by stable qualified name when IMPORTS.version changes. Preserve the calling code's exact original required interface and contract identities. | Compatible interface revisions resolve without changing the caller's ImplHash. | DONE | Qualified lookup selects the revised interface while the compatible upgrade retains the caller implementation and its original interface and contract pins. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `compatible_upgrade_preserves_caller_and_incompatible_repin_rolls_back` [publication.rs](draft/src/server/publication.rs) `visit_implementation` | 070 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 072 | Preserve the exactness of direct ImplHash calls when updating dependencies. Do not replace a direct call with an implementation found by name. | An unavailable direct ImplHash is an error. | DONE | Replacing a provider and repinning the slot preserves the entire local function table, direct callee and retained interface. Absent and provider-only direct hashes fail atomically. Historical cross-package conversion remains outside this surface. [graph_validation.rs](draft/src/server/graph_validation.rs) `unified_provider_replacement_never_substitutes_a_direct_pin` | 071 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 073 | Compare the fixed caller signature with the selected interface prototype at dependency load. | INTERFACES stores a required function_signature_hash and hashes it into InterfaceHash. Bindings match it exactly. Loading rejects a mismatch even when the public contract is unchanged. | DONE | Dependency loading rejects swapped prototype pins even under a shared contract and leaves the prior workspace pin intact. [graph_validation.rs](draft/src/server/graph_validation.rs) `dependency_declared_signature_mismatch_rejects_and_upgrade_keeps_pin` [graph_validation.rs](draft/src/server/graph_validation.rs) `unified_shared_contract_distinct_signatures_resolve_and_reject_swapped_pins` | 072 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 074 | Check type, structure layout and ABI compatibility when the provider version changes. Account for target-specific selections. | A layout or ABI incompatibility blocks the dependency update. | PARTIAL | Target checks compare supported signatures and reject unsupported aggregates. [Checked callbacks](draft/src/server/dependency_upgrade/callbacks.rs) follow exact helper pins and platform scopes. Cross-version aggregate layout and ABI compatibility remain unproved. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `check_owner` [structure_layout.rs](draft/src/library/structure_layout.rs) | 073 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 075 | Check compatibility of effects, ownership, borrowing, resource obligations and all other applicable contract properties. | Weakened required guarantees and newly introduced prohibited effects are rejected. | PARTIAL | The gate admits scalar preconditions, postconditions and error guards. [Selected scalar effects](#selected-scalar-effects-and-conditional-memory-frames) and [conditional Linux byte-transfer loans and frames](#lifecycle-checks-on-dependency-replacement) are checked. General effect and ownership refinement remains open. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `scalar_contract` | 074 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 076 | Generate caller-specific contract refinement obligations. Prove that RequiredPre implies NewPublicPre and that RequiredPre together with NewPublicPost implies RequiredPost, accounting for states, outcomes and effects. | Formal verification detects strengthened preconditions and weakened required postconditions. | PARTIAL | Solver cases reject stronger preconditions, weaker postconditions and new error outcomes. [Checked applications](draft/src/server/publication/callback_tests.rs) reuse the scalar implication query. General state and effect obligations remain open. [boogie_lower.rs](draft/src/server/boogie_lower.rs) `dependency_refinement` [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `refinement_quantifies_inputs_and_normal_and_error_outcomes` | 075 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 077 | Separately check the selected implementation's conformance to its own provided contract and refinement of the new public interface contract. | Formal compatibility between the new interface and the old requirement is insufficient on its own. The implementation is also proved correct. | PARTIAL | Admission independently requires provider evidence and public contract refinement. The [callback gate](draft/src/server/dependency_upgrade/callbacks.rs) also proves the wrapper against its retained requirement. Non-scalar provider proofs remain unsupported. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `prove_provider` [provider_admission.rs](draft/src/server/provider_admission.rs) `verified_exact_provider` | 076 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 078 | Integrate the new obligations with existing Lean, SMT and other applicable verification backends. Do not accept a missing proof, unsupported case or inconclusive result as success. | Every mandatory refinement obligation is either proved or blocks the update. | PARTIAL | The scalar gate and callback implication checks require conclusive Boogie and Z3 evidence for different contract IR. Lean and other applicable proof families remain unintegrated. [boogie_verify.rs](draft/src/server/boogie_verify.rs) `dependency_refinement` [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `prove` | 077 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 079 | Compute the transitive affected closure when package pins change. Include internal callers, callbacks, types, layouts, contracts, lifecycle and proof dependencies. | No affected guarantee goes unchecked. | PARTIAL | [Incoming Linux effect limits follow the proposed leaf](#target-specific-refinement-replay). The gate visits affected providers and incoming call sites on same-version replacement. Checked forwarding edges use semantic call references. The [lifecycle walk](#lifecycle-checks-on-dependency-replacement) covers selected static storage and retained cleanup. General callback, layout, lifecycle and proof dependencies still lack full coverage. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `check` [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `sites` | 078 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 080 | Validate dependency updates across all supported target bindings of the importing package. Do not limit validation to the current host or build target. | An incompatibility on any supported platform blocks the full workspace update. | PARTIAL | [An I64 change succeeds on the unrestricted Darwin tree and fails on the restricted Linux tree](#target-specific-refinement-replay). Validation catches a missing macOS binding on Linux and a transitive callback helper outside its platform. The [portable storage replay](#lifecycle-checks-on-dependency-replacement) checks 14 targets. Target coverage remains limited to admitted call families. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `caller_targets` [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `missing_non_host_binding_and_unproved_body_each_block_publication` | 079 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 081 | Separate the premises of contract-only proofs from provider conformance, binding and closed verification. For concrete checks bind provider version, pins, interface, contracts, ImplHash, target and assumptions. | A compatible implementation change preserves a proof using only the same retained caller requirement. The replacement still requires its own body and binding checks. | PARTIAL | [The scalar build replays changed public refinements over selected dependencies](#target-specific-refinement-replay). [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `compatible_body_replacement_reuses_only_the_contract_based_caller_proof` and [verification_runs.rs](draft/src/server/verification_runs.rs) cover scalar queries. The [storage replay](#lifecycle-checks-on-dependency-replacement) compares warm and cold selections. The [v3 context](#selected-scalar-effects-and-conditional-memory-frames) also records the applied assumptions and source or transfer evidence. Other backends and general assumption reuse remain open. | 080 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 082 | Check whether existing verification certificates and receipts still apply after a dependency changes. Reuse proofs only after establishing applicability to the exact new context. | Stale or inapplicable proofs are not accepted automatically. | PARTIAL | [Missing, changed or stale refinement receipts fail replay](#target-specific-refinement-replay). Build rejects stale dependency receipts and rechecks provider evidence on caller cache hits. The exact callback repin checks changed provider inputs. Restoring a scalar provider restores its source feature set and proof context. Cross-backend applicability remains incomplete. [lib.rs](draft/src/server/lib.rs) `unified_build_replays_only_the_exact_active_dependency_receipt` [provider_admission.rs](draft/src/server/provider_admission.rs) `portable_caller_admission_rechecks_changed_provider_on_caller_cache_hit` | 081 | server/changes.rs, obligations, verification, native resolver and receipt context |
| 083 | Implement one production dependency compatibility gate shared by `verify` and `workspace.commit`. Do not maintain two implementations of the compatibility rules that can diverge. | Both APIs use the same obligations, checks and acceptance criteria. | DONE | Verify and commit check the same semantic inputs. Recording evidence leaves those inputs unchanged. [lib.rs](draft/src/server/lib.rs) `verify_revision` [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `check` | 082 | server/lib.rs, workspace verification/commit, diagnostics and transactional tests |
| 084 | Integrate the dependency compatibility gate into `verify`. Return results, proofs and actionable diagnostics without publishing the candidate workspace. | Verify checks the new context without changing the committed publication. | DONE | Preview reports candidate identity, per-site checks, proofs and failures while keeping the active provider unchanged. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `rechecking_provider_runs_preserves_its_inputs_and_validates_incoming_calls` [lib.rs](draft/src/server/lib.rs) `verify_revision` | 083 | server/lib.rs, workspace verification/commit, diagnostics and transactional tests |
| 085 | Integrate the dependency compatibility gate into `workspace.commit` as a mandatory blocking step before saving and publishing the committed publication. | Any incompatibility or missing mandatory proof blocks the commit. | DONE | Commit reruns the gate before persistence and blocks publication on a missing target binding or unproved body. [lib.rs](draft/src/server/lib.rs) `commit` [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `missing_non_host_binding_and_unproved_body_each_block_publication` | 084 | server/lib.rs, workspace verification/commit, diagnostics and transactional tests |
| 086 | Guard against changes to the candidate workspace, resolved dependencies or verification context between a successful verify and commit. Recheck the context or use evidence shown to apply. | A stale successful verify cannot authorize a changed candidate. | DONE | Revision, active base and exact version and pin checks prevent a successful preview from authorizing a stale transitive dependency at the same VersionHash. [lib.rs](draft/src/server/lib.rs) `unified_replacement_invalidates_verified_and_replayed_transitive_inputs` [live_publication.rs](draft/src/server/live_publication.rs) `check_workspace_base` | 085 | server/lib.rs, workspace verification/commit, diagnostics and transactional tests |
| 087 | Roll back atomically when the dependency compatibility gate fails. Retain the candidate workspace for correction and leave the previous committed publication unchanged. | An unsuccessful commit publishes no partial changes. | DONE | A weakened guarantee fails both APIs, preserves the committed catalog and exact rows, and leaves the candidate editable. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `compatible_upgrade_preserves_caller_and_incompatible_repin_rolls_back` | 086 | server/lib.rs, workspace verification/commit, diagnostics and transactional tests |
| 088 | Provide structured diagnostics for dependency upgrades. Include the package slot, old and new versions, caller, call site, target, required and candidate contract identities, and undischarged obligations. | The agent has enough information to fix the error independently. | DONE | Early graph errors, verification and commit identify the owner, slot, prior selection when known, candidate, site, target, contracts and failed obligation. A missing prior selection stays null. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `retired_provider_reports_the_verified_selection_without_substituting_the_live_one` [graph_validation.rs](draft/src/server/graph_validation.rs) | 087 | server/lib.rs, workspace verification/commit, diagnostics and transactional tests |
| 089 | Add integration tests for a compatible interface revision, a strengthened precondition, a weakened postcondition, an incompatible effect, a missing interface, a missing proof and an incompatibility on a non-host target. | Verify and workspace.commit give consistent results in all scenarios. | DONE | Both entry points check compatible revisions, strengthened requirements, weakened guarantees, effects, missing interfaces, unavailable proofs, counterexamples and non-host targets. [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) `unavailable_caller_precondition_proof_blocks_verify_and_commit` `both_apis_reject_stronger_preconditions_changed_effects_and_missing_interfaces` | 088 | server/lib.rs, workspace verification/commit, diagnostics and transactional tests |
| 090 | Test changing a candidate after verify, changing a selected implementation, reusing applicable proofs and rolling back a failed commit. | Stale receipts and changed contexts cannot bypass the verification gate. | PARTIAL | Tests cover stale transitive inputs, provider rechecks, [same-version rollback](#lifecycle-checks-on-dependency-replacement) and [feature recovery](#selected-scalar-effects-and-conditional-memory-frames). [Callback repinning](draft/src/server/dependency_upgrade.rs) also checks the new provider context. Positive and negative proof reuse cases across backends remain incomplete. [lib.rs](draft/src/server/lib.rs) `unified_replacement_invalidates_verified_and_replayed_transitive_inputs` [provider_admission.rs](draft/src/server/provider_admission.rs) `portable_caller_admission_rechecks_changed_provider_on_caller_cache_hit` | 089 | server/lib.rs, workspace verification/commit, diagnostics and transactional tests |
| 091 | **ADR-074.** Integrate BodyIndex and FunctionIndex with production SPG and the package catalog. Index only valid FUNCTIONS rows for the new profile. | Build the index from the actual catalog, not manually prepared test data. | DONE | Catalog indexing decodes valid unified function rows, rejects conflicts and excludes historical functions. [lib.rs](draft/src/server/lib.rs) `index_unified_program` [lib.rs](draft/src/server/lib.rs) `body_index_tracks_only_unified_functions` | 030,034–036 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 092 | Rebuild the BodyHash → Set of ImplHash index deterministically after a restart, package import and SPG recovery. | The rebuilt index is identical to the pre-restart index. | DONE | Reopening and reversing import order produce identical indexes. Recovery exercises both sides of the directory exchange with file and SQLite storage. [lib.rs](draft/src/server/lib.rs) `body_index_rebuilds_identically_after_reopen` [lib.rs](draft/src/server/lib.rs) `body_index_rebuild_is_independent_of_import_order` [lib.rs](draft/src/server/lib.rs) `unified_recovery_handles_both_sides_of_the_directory_exchange` | 091 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 093 | Integrate BodyIndex with the workspace and staged ChangeSet. Include functions created earlier in the same ChangeSet. | Detect duplicates within a transaction before commit. | DONE | The server checks proposals in authored order after validation. A same-batch exact duplicate survives normalization as a second proposal while both bindings share a single stored function. [lib.rs](draft/src/server/lib.rs) `staged_duplicate_diagnostics` [lib.rs](draft/src/server/lib.rs) `body_index_exact_proposals_survive_normalization_and_request_replay` | 092 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 094 | Update BodyIndex transactionally on successful ChangeSet, commit, rollback and candidate rejection. | The index contains no nonexistent or rejected functions. | DONE | Rejected changes preserve the prior staged index on retry. Successful publication replaces the live index after persistence and removes retired implementations. [lib.rs](draft/src/server/lib.rs) `body_index_rejected_apply_rolls_back_to_prior_staged_state` [live_publication.rs](draft/src/server/live_publication.rs) `persist_publication` | 093 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 095 | Apply authorization and visibility checks during duplicate discovery. Do not disclose functions, hashes or related metadata unavailable to the user or agent. | Permission-isolation tests confirm that hidden objects are not disclosed. | DONE | In the single-principal service, matching bodies in a separate server or a different unpublished workspace produce no candidate. Published references become visible after commit. This evidence covers only the current authorization model. [lib.rs](draft/src/server/lib.rs) `body_index_staged_candidates_isolated_between_servers` [lib.rs](draft/src/server/lib.rs) `body_index_staged_candidates_isolated_between_workspaces` [unified_duplicates_e2e.py](draft/build/server/tests/unified_duplicates_e2e.py) | 094 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 096 | Integrate idempotent SemanticFunction insertion into production authoring. On an exact ImplHash match, validate immutable content and return the existing identity. | Recreating an identical function does not create a duplicate physical object. | DONE | Reinsertion returns the existing ImplHash and leaves one immutable row while conflicting content under that identity fails. [changes.rs](draft/src/server/changes.rs) `stage_unified_function` [lib.rs](draft/src/server/lib.rs) `body_index_reput_identical_function_is_idempotent` | 095 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 097 | Implement production duplicate diagnostics. Include BodyHash, candidate ImplHash values, signatures, contracts, scopes and accessible package/interface/version context. | The warning provides enough information to decide whether to reuse a function. | DONE | Warnings identify the body, implementation, signature, contract and scope and attach package, interface and version context for published candidates. [lib.rs](draft/src/server/lib.rs) `body_index_diagnostics_carry_published_context` [main.rs](draft/src/server/main.rs) `duplicate_warning_schema` | 096 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 098 | Represent candidate compatibility accurately: proved compatible, found incompatible or not checked. Do not infer compatibility solely from an identical BodyHash. | Diagnostics make no unsupported claims about function equivalence. | DONE | Exact identity proves reuse, signature or contract mismatches preclude direct substitution and a scope difference alone leaves compatibility unchecked. [semantic_identity.rs](draft/src/library/semantic_identity.rs) `duplicate_candidate_compatibility_statuses` | 097 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 099 | Integrate the DuplicateFunctionBody warning into MCP `put_function` and related authoring operations. The warning must be nonblocking, with no mandatory waiver or automatic function substitution. | The agent receives recommendations but can still create an admissible duplicate with a separate ImplHash. | DONE | A fresh exact proposal returns a reuse warning, and a request retry returns its saved result. A distinct implementation with the same body verifies and commits alongside the original. [lib.rs](draft/src/server/lib.rs) `body_index_mcp_put_function_duplicate_is_non_blocking` [unified_duplicates_e2e.py](draft/build/server/tests/unified_duplicates_e2e.py) | 098 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 100 | Add integration tests for duplicate discovery across staged functions, distinct target scopes, different contracts, exact duplicates, rollback, persistence/reload and permission isolation. | The full production duplicate-discovery path conforms to ADR-074. | DONE | HTTP and server integration tests cover staged and exact matches, scope and contract variants, rollback, persistence, reload and isolation under the single-principal profile. [unified_duplicates_e2e.py](draft/build/server/tests/unified_duplicates_e2e.py) [lib.rs](draft/src/server/lib.rs) `body_index_rejected_apply_rolls_back_to_prior_staged_state` | 099 | library/semantic_identity.rs; server catalog, changes, MCP diagnostics and authorization |
| 101 | **MCP.** Implement IMPORTS authoring operations for the new profile: create, edit and delete records, change the exact version and select the linkage policy. Integrate expected-revision and ChangeSet validation. | Imports are managed through MCP without directly editing internal files. | DONE | Revision-checked change sets author all five import types, replace exact pins and remove specific rows atomically. [changes.rs](draft/src/server/changes.rs) `unified_import_rows_author_all_five_types` [changes.rs](draft/src/server/changes.rs) `unified_import_change_sets_stay_atomic` [lib.rs](draft/src/server/lib.rs) `unified_import_slots_author_through_the_change_set` | 030,083–099 | server/main.rs, changes.rs, lib.rs; MCP schemas, prompts and tests |
| 102 | Update MCP authoring for package and interface references and foreign declarations. Use the new canonical references and callingConvention. | MCP can author programs using all the new import types. | PARTIAL | Qualified scalar package calls and C foreign declarations round trip through authoring but general non-scalar imported calls lack proof lowering. [changes.rs](draft/src/server/changes.rs) `put_unified_function` [lib.rs](draft/src/server/lib.rs) `unified_foreign_declaration_authors_through_the_change_set` | 101 | server/main.rs, changes.rs, lib.rs; MCP schemas, prompts and tests |
| 103 | Publish unified packages through MCP by name without requiring a manual binding label. Return the computed version and selected import pins. | Open, inspect, discover and build select the current unified package by name. Replacements validate explicit expected inputs. | DONE | The [HTTP cycle](draft/build/server/tests/unified_cycle_e2e.py) and [schema checks](draft/build/server/tests/unified_mcp_schema_e2e.py) exercise both file and SQLite stores. [main.rs](draft/src/server/main.rs) | 102 | server/main.rs, changes.rs, lib.rs; MCP schemas, prompts and tests |
| 104 | Update MCP responses for verify, workspace.commit, dependency compatibility and duplicate diagnostics. Preserve machine-readable error codes and structured proof obligations. | The agent can process results automatically and fix the identified problems. | DONE | The HTTP client checks advertised input, result and tool error schemas, failed proof obligations, duplicate candidates, unlabelled catalog entries and replay. [mcp_schema.rs](draft/src/server/mcp_schema.rs) [unified_mcp_schema_e2e.py](draft/build/server/tests/unified_mcp_schema_e2e.py) [unified_duplicates_e2e.py](draft/build/server/tests/unified_duplicates_e2e.py) | 103 | server/main.rs, changes.rs, lib.rs; MCP schemas, prompts and tests |
| 105 | Update MCP schemas, Prompts, agent instructions, help and examples. Explain the new imports, hashes, dependency upgrades, publication and function reuse recommendations. | An agent can use the new capabilities without additional verbal instructions. | DONE | Clients can discover publication, upgrade and reuse prompts. The guide includes an executable provider and caller example, exact imports and native replay. [prompts.rs](draft/src/server/prompts.rs) [server.md](draft/docs/server.md#publish-and-call-a-provider-over-mcp) [documentation.rs](draft/src/server/documentation.rs) | 104 | server/main.rs, changes.rs, lib.rs; MCP schemas, prompts and tests |
| 106 | Add an end-to-end MCP test of the full cycle: create a workspace, declare imports, create functions, detect duplicates, verify, commit, publish, reimport and build. | The entire cycle runs through the production MCP API. | DONE | An HTTP client uses the conformance binary to publish a provider, pin the consumer, check duplicates and verify, commit, import and build in a fresh daemon. The executable returns 3. [unified_cycle_e2e.py](draft/build/server/tests/unified_cycle_e2e.py) [lib.rs](draft/src/server/lib.rs) `unified_mcp_cycle_covers_the_full_vertical_path` | 105 | server/main.rs, changes.rs, lib.rs; MCP schemas, prompts and tests |
| 107 | **Migration.** Identify both release endpoints and inventory their profiles, packages, objects, versions, references, receipts and verification evidence. Define the complete migration dependency graph. | The release inputs and closure are accounted for. A development snapshot alone does not qualify as a release. | PARTIAL | The inventory covers the historical development tree and its dependencies but identifies no pair of explicit releases eligible under ADR-079. [implementation-073-075-migration-inventory.md](draft/adr/implementation-073-075-migration-inventory.md) [079-release-only-package-migration.md](draft/adr/079-release-only-package-migration.md) | 023,039,068 | historical SPG readers, migration, mapping, verification, replay tests |
| 108 | Specify deterministic migration into the current-only unified catalog, including reference conversion, identity re-derivation and refusal on ambiguity. | For release migration choose at most one unified output per package. Derive and map interface prototypes before updating their references. Refuse ambiguous inputs before writing. | DONE | The revised algorithm permits one result per package and derives a common interface prototype before remapping references, rejecting inconsistent target bindings. [implementation-073-075-migration-algorithm.md](draft/adr/implementation-073-075-migration-algorithm.md) [migration.rs](draft/src/server/migration.rs) `convert_interfaces` [tests.rs](draft/src/server/migration/tests.rs) `historical_interfaces_require_one_prototype_across_targets` | 107 | historical SPG readers, migration, mapping, verification, replay tests |
| 109 | Implement a complete migrator from manifest.dependencies to IMPORTS.native_package using an exact old-to-new version mapping. Preserve historical package names, labels and snapshot identities. | Old dependency labels are neither interpreted as new hashes nor replaced with approximate version matches. | PARTIAL | Provider-first conversion replaces labels with exact pins and preserves the historical chain in rehearsal while a cross-edition provider lacks a qualified mapping. [tests.rs](draft/src/server/migration/tests.rs) `migrates_the_dependency_chain_and_preserves_historical_identities` [tests.rs](draft/src/server/migration/tests.rs) `a_cross_edition_stored_provider_refuses` | 108 | historical SPG readers, migration, mapping, verification, replay tests |
| 110 | Integrate migration of historical V15/V17 native imports. Map confirmed static/shared linkage to the corresponding `*_only` policy. For ambiguous system_library imports, require verifiable evidence from the target SDK or provider. | Migration does not introduce fallback or change the original linkage policy. | PARTIAL | V15 and V17 rehearsals select a single linkage policy and reject missing evidence but only validate supplied witness fields without independently checking their source. [migration.rs](draft/src/server/migration.rs) `evidence_record` [tests.rs](draft/src/server/migration/tests.rs) `linkage_witness_selects_the_stated_policy_without_fallback` [tests.rs](draft/src/server/migration/tests.rs) `v15_inline_c_import_maps_the_witness_policy_and_converts_its_recorded_abi` | 109 | historical SPG readers, migration, mapping, verification, replay tests |
| 111 | Integrate foreign declaration migration into the new AST. Convert callingConvention only when compatibility with the historical ABI has been proved. | Ambiguous and potentially incompatible conversions are rejected. | DONE | The rehearsal derives the convention from recorded ABI compatibility, builds a converted foreign call and rejects signatures without a C representation. [unified_imports.rs](draft/src/library/unified_imports.rs) `prove_foreign_abi_compatibility` [tests.rs](draft/src/server/migration/tests.rs) `a_migrated_foreign_declaration_builds_through_the_production_resolver` [tests.rs](draft/src/server/migration/tests.rs) `a_signature_without_a_c_abi_representation_refuses_the_conversion` | 110 | historical SPG readers, migration, mapping, verification, replay tests |
| 112 | Migrate historical function bodies to the canonical semantic AST. Recompute BodyHash and ImplHash according to the new specification. Preserve target scopes. | Each migrated function has a verifiable correspondence to its original. | PARTIAL | Converted scalar bodies retain scopes and map old implementations to new ImplHash and BodyHash values while unsupported constructs refuse the package. [tests.rs](draft/src/server/migration/tests.rs) `migrates_local_source_bodies_into_the_canonical_ast` [tests.rs](draft/src/server/migration/tests.rs) `a_body_outside_the_projection_refuses_with_its_construct` | 111 | historical SPG readers, migration, mapping, verification, replay tests |
| 113 | Update every reference to migrated ImplHash values, interfaces, contracts, structures and other changed semantic identities. Recompute transitive identity dependencies. | The migrated graph has no references to missing objects or inadvertently retained historical identities. | PARTIAL | Local call pins, bindings and entry points are remapped but a remapped cross-package direct pin still fails the owner-only closure check. [migration.rs](draft/src/server/migration.rs) `check_mapped_references` [tests.rs](draft/src/server/migration/tests.rs) `a_cross_package_pin_maps_to_the_converted_provider` | 112 | historical SPG readers, migration, mapping, verification, replay tests |
| 114 | Migrate BINDINGS, STRUCTURE_BINDINGS, EXPORTS, static variables, semantic roots and membership. | The new SelectedManifest fully matches the historical publication selection. | PARTIAL | The mapped selection matches the stamped manifest for the rehearsal fixtures but the exact-layout structure case stops at preflight. [migration.rs](draft/src/server/migration.rs) `check_mapped_selection` [tests.rs](draft/src/server/migration/tests.rs) `migrated_publication_projection_matches_the_stamped_manifest` [tests.rs](draft/src/server/migration/tests.rs) `an_exact_layouts_structure_package_refuses_at_the_preflight` | 113 | historical SPG readers, migration, mapping, verification, replay tests |
| 115 | Map historical labels to VersionHash and regenerate exact imported versions. Record the source identity and the converted package name, version and imports. | New versions are content-addressed. Historical labels are preserved in replay metadata. | DONE | [Migration tests](draft/src/server/migration/tests.rs) `two_labels_of_one_content_collapse_into_one_version_hash` `matching_version_does_not_coalesce_different_unselected_rows` `failed_reproducibility_and_destination_checks_leave_the_catalog_intact`. | 114 | historical SPG readers, migration, mapping, verification, replay tests |
| 116 | Implement a complete mapping between old and new identities. Include the package, historical source and converted import pins, old binding version, VersionHash, ImplHash, BodyHash and any other changed identities. | Every migrated object can be traced to its historical source. | DONE | Admitted inputs now retain source and destination storage keys for preserved and restamped rows, individual collapsed sources and explicit dispositions for discarded history. [migration.rs](draft/src/server/migration.rs) `restamped_keys` [tests.rs](draft/src/server/migration/tests.rs) `mapping_traces_preserved_and_restamped_rows_by_their_storage_keys` | 115 | historical SPG readers, migration, mapping, verification, replay tests |
| 117 | Invalidate verification certificates and receipts that no longer apply after migration. Do not carry forward a successful proof status without establishing applicability. | Migrated objects do not receive unsupported correctness evidence. | DONE | The converter replaces historical runs and obligations. A solver-backed test retires an iterator certificate, rechecks a valid scalar and rejects changed code with the same prior proof history before publication. [migration.rs](draft/src/server/migration.rs) `reverify` [tests.rs](draft/src/server/migration/tests.rs) `migration_records_a_proved_call_and_refuses_a_counterexample` | 116 | historical SPG readers, migration, mapping, verification, replay tests |
| 118 | Integrate full formal reverification of migrated objects and resolved dependencies. | All mandatory proofs for the new profile are obtained before publication. | PARTIAL | The rehearsal records proved calls and stops on a counterexample or missing verifier but has no qualified release dependency closure. [migration.rs](draft/src/server/migration.rs) `reverify` [tests.rs](draft/src/server/migration/tests.rs) `migration_records_a_proved_call_and_refuses_a_counterexample` [tests.rs](draft/src/server/migration/tests.rs) `unavailable_verifier_aborts_the_whole_run` | 117 | historical SPG readers, migration, mapping, verification, replay tests |
| 119 | Implement atomic migration with rollback. On any failure, leave the original snapshots and catalog unchanged. | A failed migration leaves no partially published packages. | DONE | Real process interruption covers ten swap and cleanup boundaries. Recovery checks the installed prefix and staged suffix before completing a journalled installation. [tests.rs](draft/src/server/migration/tests.rs) `offline_migration_recovers_every_swap_and_cleanup_boundary` `installed_prefix_must_match_before_replaying_the_staged_suffix` | 118 | historical SPG readers, migration, mapping, verification, replay tests |
| 120 | Automate migration determinism tests. Repeat migration of identical inputs in independent environments. | The runs produce identical ASTs, hashes, mappings, SelectedManifest values and canonical SPG dumps. | DONE | Two separate processes with isolated state and caches agree under DT-1 through DT-5. They compare 16 deterministic dumps, indexes, mappings, manifests and proof outcomes and rederive the run-dependent final IDs. [tests.rs](draft/src/server/migration/tests.rs) `verified_migrations_in_separate_processes_preserve_deterministic_outputs` [migration algorithm](draft/adr/implementation-073-075-migration-algorithm.md) | 119 | historical SPG readers, migration, mapping, verification, replay tests |
| 121 | For supported release inputs test original hashes, recorded pins, builds and applicability of historical proofs. Keep this release replay separate from the codec vectors in 031. | Release cases cover replay and failed restoration. No prior development build is required to exercise a codec vector. | PARTIAL | The historical fixture checks 113 signatures and reopens a callable-effects consumer with the original snapshot and call obligation after refusal. Release build and proof replay require a qualifying release pair and provider mapping. [tests.rs](draft/src/server/migration/tests.rs) `registered_system_signatures_replay_only_in_the_historical_profile` [079-release-only-package-migration.md](draft/adr/079-release-only-package-migration.md) | 120 | historical SPG readers, migration, mapping, verification, replay tests |
| 122 | Update the bootstrap Toolchain: readers, builders, package generation, publication, resolver, compiler and verification pipeline. Enable new-profile package creation without manual intervention. | Bootstrap reproducibly creates and verifies the new SPG profile. | PARTIAL | The conformance daemon publishes and reimports a scalar program with repeatable Stage 0 emission. The ordinary daemon and full toolchain closure remain outside this path. [unified_profile_gate.py](tools/bootstrap/unified_profile_gate.py) [lib.rs](draft/src/server/lib.rs) `unified_vertical_path_runs_a_minimal_package` | 023,039,068 | bootstrap, shipped packages builtin/syscalls/darwin_io/stdlib, fixtures |
| 123 | Update builtin for the new profile with new identities and content-addressed publication. Use the supported migrator for release transitions. Agents regenerate development packages with the current tools. | The new-profile builtin builds, verifies and publishes. | PARTIAL | The registered wrappers lower and publish in the fixture with recorded primitive assumptions. The active builtin package still has its V15 manifest. [lib.rs](draft/src/server/lib.rs) `unified_builtin_wrappers_author_verify_publish_and_lower_without_scalar_substitution` [manifest.json](draft/packages/builtin/manifest.json) | 122 | bootstrap, shipped packages builtin/syscalls/darwin_io/stdlib, fixtures |
| 124 | Migrate the syscalls package and required Linux-specific dependencies. Use the new IMPORTS and exact VersionHash values. | The new-profile Linux backend builds and verifies. | PARTIAL | All 358 projections and 359 obligations agree offline and 355 ordinary wrappers compile. The owner approved exact facts for read, write, open, openat, close and the reviewed fcntl command groups. The [typed ABI projection](draft/reports/implementation-073-075-linux-transfer-review.md#correspondence) checks the read/write source operands against the comparison codec and selected builtin. The cold Linux probe publishes and builds the six ordinary wrappers using the exact builtin. Behavioral caller proofs and regeneration of the full active syscalls package remain open. [closure.rs](draft/src/server/syscall_projection/closure.rs) [check_syscall_projections.py](tools/check_syscall_projections.py) | 123 | bootstrap, shipped packages builtin/syscalls/darwin_io/stdlib, fixtures |
| 125 | Migrate the darwin_io package and required macOS-specific dependencies. Use foreign declarations with callingConvention and the new native resolver. | The new-profile macOS backend builds and verifies. | PARTIAL | All ten [Darwin declaration checks](#darwin-declarations-and-simd-store-boundary-018-125) preserve their signatures and resolve to the exact System slot. All ten ABI model results agree with the reference under Darwin formula 2. The [separate unified System smoke](#unified-system-smoke-and-clean-git-stage-0-125-128) records the native work deferred under the [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149). [tests.rs](draft/src/server/migration/tests.rs) `the_shipped_darwin_io_converts_with_its_foreign_contract_rules` [manifest.json](draft/packages/darwin_io/manifest.json) | 124 | bootstrap, shipped packages builtin/syscalls/darwin_io/stdlib, fixtures |
| 126 | Migrate stdlib to the new profile. Preserve separate Linux and macOS target bindings. Remove manifest.dependencies from the new stdlib and use IMPORTS. | stdlib has a content-addressed version and correct target-reachable dependencies. | PARTIAL | A [regenerated public stdlib leaf](#active-stdlib-digit-leaf-on-linux-126) builds through an exact unified package pin and agrees with the shipped Linux implementation on every byte. The [Linux stdio fixture](#regeneration-of-the-reviewed-linux-package-closure) publishes stdin, stdout, File cleanup and File read/write, then builds them from a cold exact-pin restore. The [write_all publication](#linux-read-and-write-dependency-boundary-126-127) replays the exact local writer and the loop obligation and exercises the restored Linux export. The [framing vector callers](#exact-u8-vector-calls-in-framing-012-126-150) select the original generic stdlib declarations with verified U8 call sites. The full active stdlib and its target-specific dependency closures still require regeneration. The publication guard remains in force under the [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149). [manifest.json](draft/packages/stdlib/manifest.json) | 125 | bootstrap, shipped packages builtin/syscalls/darwin_io/stdlib, fixtures |
| 127 | Migrate the remaining active packages, fixtures, examples and programs in dependency-graph order. Leave historical archive packages unchanged. | All supported active packages are compatible with the new profile. | PARTIAL | The [Linux socket address regeneration](#socket-address-construction-and-byte-comparisons-018) publishes both `linux_net` exports and captures the unified archive after verifying both cold stores at O0 and O3. The [bootstrap scalar stdio replay](#full-linux-bootstrap-scalar-stdio-publication-127) regenerates all four exports against the exact selected stdlib and checks both cold stores at O0 and O3. The [shipped Linux hello-world entry](#linux-read-and-write-dependency-boundary-126-127) publishes through the unified Linux fixture with its original process cases and exact cold build receipts. The [balance-transfer replay](#balance-transfer-provider-replacement-127-130) covers two private helpers and their exact contracts. Active dependencies and examples still require their complete regeneration. [package_equivalence_snapshot.json](draft/build/server/tests/fixtures/package_equivalence_snapshot.json) [check_unified_coverage.py](tools/check_unified_coverage.py) | 126 | bootstrap, shipped packages builtin/syscalls/darwin_io/stdlib, fixtures |
| 128 | Run a complete bootstrap from a clean environment, restoring SPG from Git without a prepopulated external KV store or stale cache. | All required data is restored from the repository. Bootstrap is reproducible. | DONE | A [clean Git Stage 0 run](#unified-system-smoke-and-clean-git-stage-0-125-128) built the current kernels and reproduced the scalar conformance publication in new stores. The [active scalar consumer receipt](#active-stdlib-digit-leaf-on-linux-126) also replays across empty file and SQLite catalogs. The [Linux I/O Git replay](#linux-hello-world-git-replay-127-128-139) restores four regenerated publications in cold File and SQLite catalogs. The [stock Linux launcher replay](draft/reports/implementation-073-075-renderer-append-reservation.md#caller-owned-helper-and-ordinary-linux-launcher) restores the exact ordinary compiler entry, helper and pins in both stores. The [current unified self-build checkpoint](draft/reports/implementation-073-075-current-unified-bootstrap.md) records the standalone seed profile and the exact stock compiler package and row refusals. The [checked seed and command receive increment](draft/reports/implementation-073-075-current-unified-bootstrap.md#checked-standalone-seed-and-large-command-receive) adds a pinned standalone seed path, current scalar own-source emission, and a checked window for the large command row. The [owned Linux row replay](draft/reports/implementation-073-075-current-unified-bootstrap.md#source-derived-linux-row-emission) checks source-derived Rust emission for the selected Linux row projector and large command rewriter. The [shared source-token pass](draft/reports/implementation-073-075-current-unified-bootstrap.md#shared-source-token-lowering) covers the selected named-body roster from the actual launcher. The [checked compiler package entry](draft/reports/implementation-073-075-current-unified-bootstrap.md#checked-compiler-package-entry) admits the exact current bundle and selected named callable records. The [compiler-owned callable emitter](draft/reports/implementation-073-075-current-unified-bootstrap.md#compiler-owned-callable-body-emission) lowers the checked I32 guard/return and byte owner transfer slices. The remaining callable shapes, ordinary package compilation and the unified self-build remain open. [bootstrap_spg_framing_e2e.py](draft/build/server/tests/bootstrap_spg_framing_e2e.py) [bootstrap_lowering_e2e.py](draft/build/server/tests/bootstrap_lowering_e2e.py) | 127 | bootstrap, shipped packages builtin/syscalls/darwin_io/stdlib, fixtures The [shared typed callable block](draft/reports/implementation-073-075-current-unified-bootstrap.md#shared-typed-expressions-in-the-callable-compiler) extends ordinary owned-source emission to signed arithmetic and checked borrowed byte operations. Exact calls, full package emission and Stage 2 remain open. The [control-flow, exact-call and package block](draft/reports/implementation-073-075-current-unified-bootstrap.md#shared-control-flow-provider-tickets-and-whole-package-admission) checks 14 of 35 selected bodies through the named compiler and verifies batch output atomicity. The remaining owned bodies, total-vector ABI and launcher linkage still gate Stage 2. The [checked vector body block](draft/reports/implementation-073-075-current-unified-bootstrap.md#checked-vector-bodies-and-the-remaining-launcher-boundary) links 30 of the 35 selected members, preserving checked provider tickets and returning vector allocation failures. The [reserved allocation owner block](draft/reports/implementation-073-075-current-unified-bootstrap.md#reserved-allocation-owners-in-callable-rust) links 32 of 35 selected members and exercises the exact renderer and caller-owned projector at O0/O3. The [complete hosted Linux self-build](draft/reports/implementation-073-075-current-unified-bootstrap.md#complete-hosted-package-generation-and-stage-2) emits and links all 35 owned definitions. Two independent clean Git archives replayed from empty File and SQLite catalogs with identical owned Rust and passing Stage 1 and Stage 2 acceptance at O0 and O3. |
| 129 | **Integration testing.** Add an end-to-end Linux/macOS test for one stdlib consumer. Check open, read, write, close, cleanup and error handling. Remove the other platform's backend from each test environment. | Each target build runs without dependencies from the other platform. | PARTIAL | Linux omits the unavailable macOS slot. A [Rust consumer of the cold Linux stdio library](#regeneration-of-the-reviewed-linux-package-closure) checks acquisition and cleanup of a real descriptor. The full LLMLang file lifecycle remains open. The reciprocal native run follows the [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149). [lib.rs](draft/src/server/lib.rs) `unified_linux_build_ignores_an_unavailable_macos_only_dependency` | 055,106,128 | integration, adversarial, performance and historical regression tests |
| 130 | Test compatible and incompatible dependency updates end to end. Check the caller ImplHash, importing VersionHash, exact build inputs, caller proof and provider evidence independently. | Compatible updates are accepted and incompatible ones are blocked. Identities change exactly as specified by the ADRs. | PARTIAL | [The scalar caller keeps its modular query while the selected proof receipt changes](#target-specific-refinement-replay). The [lifecycle replay](#lifecycle-checks-on-dependency-replacement) tests a transitive scalar upgrade and effect refusal. The [callback repin test](draft/src/server/dependency_upgrade.rs) checks changed public contracts with a stable caller. The [HTTP replacement test](draft/build/server/tests/unified_rebind.py) and [scalar gate](draft/src/server/dependency_upgrade.rs) check reuse and rollback. The [balance-transfer replay](#balance-transfer-provider-replacement-127-130) checks a shipped caller and its dependent provider. The [ByteSlice/Option probe](#exact-f80-call-with-distinct-contracts-018-130) stops at authoring the provider and at the unavailable unified import. General non-scalar replacement remains open. | 129 | integration, adversarial, performance and historical regression tests |
| 131 | Cover identical publication, replacement at the same or a new VersionHash, stale replay and concurrent publication end to end. | Successful replacement leaves only the current contents. Failure and recovery preserve a consistent catalog and live path. | DONE | Tests confirm exact reuse, competing writes, replacement at equal and changed versions, stale replay refusal, state-write rollback and recovery across directory exchange. [lib.rs](draft/src/server/lib.rs) `concurrent_unified_publications_are_atomic` [lib.rs](draft/src/server/lib.rs) `unified_recovery_handles_both_sides_of_the_directory_exchange` | 130 | integration, adversarial, performance and historical regression tests |
| 132 | Add end-to-end MCP tests for AST identity and duplicate discovery across different syntax, local names, contracts, target scopes and visibility. | Every ADR-074 scenario works through the production API. | PARTIAL | HTTP tests cover renaming, visibility, rollback, false contracts, partial and exact scopes, direct-call restrictions and separate verified Linux and macOS caller obligations. [Local reuse and independent display conflicts](draft/reports/implementation-074-workspace-reuse.md) cover retained names and exact diagnostics after cold import. Full target-dependent proof reuse across the supported matrix remains open. [unified_duplicates_e2e.py](draft/build/server/tests/unified_duplicates_e2e.py) [lib.rs](draft/src/server/lib.rs) `body_index_staged_change_set_duplicates` | 131 | integration, adversarial, performance and historical regression tests |
| 133 | Validate the full native dependency lifecycle: static/shared policies, provider selection, cross-target ABI, callbacks, receipts, missing artifacts and no fallback after verification fails. | Integration tests confirm every ADR-073 scenario involving native libraries. | PARTIAL | Real static and shared Linux calls, selection, receipts, missing symbols, unresolved linkage and no fallback are covered. [File and SQLite replay](draft/reports/implementation-133-native-lifecycle.md) covers both Linux policies, scalar and checked record callbacks, relay proofs and failed retries. [Staged version and dependency inventory](draft/reports/implementation-133-native-inventory.md) checks exact metadata and the Linux private shared closure. General loader selection, callback and native cross-target coverage remain open. [unified_native.rs](draft/src/server/unified_native.rs) [lib.rs](draft/src/server/lib.rs) [c_abi.rs](draft/src/server/c_abi.rs) | 132 | integration, adversarial, performance and historical regression tests |
| 134 | Test the new profile with adversarial inputs. Cover tampered hashes, corrupted records, invalid keys, unknown AST nodes, missing references, invalid receipts, cache poisoning and attempts to bypass the verification gate. | Invalid data and attempts to bypass mandatory checks are rejected. | PARTIAL | Negative controls cover stored identity substitution, malformed records, catalog collisions and stale receipts. End-to-end evidence is incomplete for native artifact selection and reuse. [unified_profile.rs](draft/build/library/tests/unified_profile.rs) [lib.rs](draft/src/server/lib.rs) `unified_publication_fails_closed_on_a_version_hash_collision` | 133 | integration, adversarial, performance and historical regression tests |
| 135 | Test large SPGs: building and rebuilding BodyIndex, computing VersionHash, dependency closure, migration and publication resolution. Measure time and memory use. | No unjustified full rescans or substantial unexplained scalability regressions. Results are saved. | PARTIAL | The library and migration harnesses cover large chains. Indexed matching of bindings, exports and structure bindings avoids a full graph scan. Five trials per revision check 100, 1,000 and 5,000 interfaces. Small cases cost more. Binary snapshot operations now defer text projection until export. Three trials per size preserved storage checks while sampled timing ranges overlapped. A separate opt-in migration subject adds one shared `result >= -1` rule. A four-body functional smoke case produced real Boogie/Z3 checks and four exact migrated body obligations. The new subject distinguishes stored body obligations from backend refinement outcomes and retains the proof report in both arms. A separately registered matched observation is still required. [Migration subject](draft/build/server/tests/large_spg_migration.rs) [Independent package audit](draft/build/library/tests/large_spg_package_audit.rs) [Binary snapshot measurements](research/semantic-representation/spg-and-identity/ADR-073-075-LARGE-SPG-SCALE-2026-12-15.md#binary-snapshot-text-projection-follow-up) [Wide publications](review/2026-12-15-plan-adr-audit.md#wide-publications) [graph_membership.rs](draft/src/library/graph_membership.rs) [large_spg_scale.rs](draft/build/library/tests/large_spg_scale.rs) `version_record_boundary` [results](review/2026-12-15-plan-adr-audit.md#version-record-boundary) | 134 | integration, adversarial, performance and historical regression tests |
| 136 | Audit compatibility for supported releases and the current Toolchain, MCP, bootstrap, package resolution and verification fixtures. | Applicable release transitions and current regression cases pass independently. | PARTIAL | Current component checks pass but the clean unified bootstrap remains unconfirmed. No identified release pair applies to this development run. [unified_profile_gate.py](tools/bootstrap/unified_profile_gate.py) [079-release-only-package-migration.md](draft/adr/079-release-only-package-migration.md) | 135 | integration, adversarial, performance and historical regression tests |
| 137 | Update the RFC, ARCHITECTURE-DECISIONS, SPG documentation, table descriptions, hash formulas, glossary, publication, dependency resolution, verification and migration documentation. | Documentation matches the implemented semantics. | DONE | The RFC, ADR index, glossary, 17 table descriptions, identity inputs and operator guides separate conformance from adoption. They document owner resolution, scoped verification, recovery and release eligibility. [RFC.md](draft/RFC.md) [ARCHITECTURE-DECISIONS.md](draft/ARCHITECTURE-DECISIONS.md) [GLOSSARY.md](draft/GLOSSARY.md) [library guide](draft/build/library/README.md) [server guide](draft/docs/server.md) [bootstrap guide](tools/bootstrap/README.md) | 129–136 | RFC, ADR index, glossary, migration documentation, Required CI |
| 138 | Document release migration and rollback, and the separate agent procedure for minor format changes. Include prerequisites, commands, identity mapping and tests. | An agent can distinguish a release pair from either mixed direction and two development versions, then update active packages without invoking an old development toolchain. | DONE | The guide separates all four release and development combinations. It documents prerequisites, evidence, replay, identity mapping and rollback. The guide separates ordinary cases from the solver-backed proof and determinism checks. [server.md](draft/docs/server.md) [tests.rs](draft/src/server/migration/tests.rs) `migration_records_a_proved_call_and_refuses_a_counterexample` | 137 | RFC, ADR index, glossary, migration documentation, Required CI |
| 139 | Run current unit, integration, MCP, cross-target, verification and replay controls in Required CI. Include migration and rollback for applicable release cases. | Current packages pass without an old development build. Record release results separately from fixture tests and rehearsals. | PARTIAL | The [server workflow](.github/workflows/llmlang-server.yml) exercises HTTP MCP with the file and SQLite stores, exact build replay and proof reuse. Required CI also covers the migration proof and counterexample. Full adoption still lacks both target lifecycles and clean bootstrap. Solver and process workflows are separate. [ci-required.yml](.github/workflows/ci-required.yml) [llmlang-linux-syscalls.yml](.github/workflows/llmlang-linux-syscalls.yml) | 129–138 | RFC, ADR index, glossary, migration documentation, Required CI |
| 140 | Run the complete mandatory test suite and CI on the current HEAD. Fix all compilation, test and formal verification failures and any detected regressions. Do not weaken tests to make CI pass. | Every mandatory check passes on the current HEAD. | PARTIAL | [Required CI 50591360040](https://github.com/aivibeflow/LLMLang/actions/runs/50591360040) passed for `9978d334` against main `6cde2554`. The exact synthetic merge was `62cf96ef`. [Required CI 50593737723](https://github.com/aivibeflow/LLMLang/actions/runs/50593737723) also passed for `06602bc2` with the same main and synthetic merge `95d28ad7`. [Required CI 50602015812](https://github.com/aivibeflow/LLMLang/actions/runs/50602015812) passed for `e128ecbe` against main `153976c6` and synthetic merge `0df0a4d0`. [Required CI 50615368732](https://github.com/aivibeflow/LLMLang/actions/runs/50615368732) passed for `e0b201b4`. The `61cad84b` local replay passed 625 server tests and 339 library tests, with 24 server tests outside the default selection. [CI 50616147933](https://github.com/aivibeflow/LLMLang/actions/runs/50616147933/job/156184438762) reproduced a layout test failure when the server rejected the test state directory under umask `0022`. At `e436ecd1` the full local Linux test run under that umask passed all 625 selected tests and the exact syscall and transfer-report comparisons. The ABI matrix [passed the three socket layout scenarios](https://github.com/aivibeflow/LLMLang/actions/runs/50617823369/job/156189493423). [Required CI 50617823369](https://github.com/aivibeflow/LLMLang/actions/runs/50617823369) passed for `e436ecd1` against main `153976c6` and synthetic merge `7dda96e5`. [Required CI 50619504058](https://github.com/aivibeflow/LLMLang/actions/runs/50619504058) passed for `c6b37ffb` against the same main and synthetic merge `e488cbd7`. The exact `c6b37ffb` local run passed 628 server tests and 342 library tests. [Required CI 50621118839](https://github.com/aivibeflow/LLMLang/actions/runs/50621118839) passed for `21b1d66c` against that main and synthetic merge `f632a751`. The corresponding local run passed 629 server tests, 343 library tests and the exact Linux syscall report checks. [Required CI 50623026536](https://github.com/aivibeflow/LLMLang/actions/runs/50623026536) passed for `3356e575` against main `153976c6` and synthetic merge `190651ed`. Its local full check had 629 server and 343 library passes. [Required CI 50624905725](https://github.com/aivibeflow/LLMLang/actions/runs/50624905725) passed for `2d4288b4` against main `153976c6` and synthetic merge `72359976`. Its local check passed 629 server and 350 library tests. [Required CI 50626859351](https://github.com/aivibeflow/LLMLang/actions/runs/50626859351) passed for `964fac28` against main `153976c6` and synthetic merge `08961d23`. The local default run passed 630 server tests, and the composed header check passed separately with Z3. At `7f8532e8` the local array and frame changes passed 630 server and 354 library tests, plus the separate Linux layout, returning stdio and cold read checks. [CI 50628452420](https://github.com/aivibeflow/LLMLang/actions/runs/50628452420/job/156221584817) stopped at a stale generated RFC decision index. Commit `0a731af2` regenerated that index and passed [Required CI 50628700486](https://github.com/aivibeflow/LLMLang/actions/runs/50628700486) against main `153976c6` and synthetic merge `aa210a2c`. The ordinary preflight and archived rounder test run passed 632 server tests and left 25 opt-in tests outside the default selection. The strengthened exact-wire replay passed separately. [Required CI 50630268542](https://github.com/aivibeflow/LLMLang/actions/runs/50630268542) passed for `336bd569` against main `153976c6` and synthetic merge `c53fdc2f`. Each final candidate requires its own exact Required CI result. [ci-required.yml](.github/workflows/ci-required.yml) | 139 | RFC, ADR index, glossary, migration documentation, Required CI |
| 141 | Conduct an independent semantic audit of the ADR-073/074/075 implementation. Use a separate auditing agent. Map every normative requirement and acceptance criterion to specific production code and a test. | A complete `ADR requirement → implementation → test → evidence` traceability table is saved. | PARTIAL | The original review maps 295 statements at 9e34bcd4. A [focused source trace](review/2026-12-15-unified-trace-follow-up.md#scoped-bootstrap-dispatcher-and-file-seek-replay) checks the ordinary File seek and compact dispatcher paths. The follow-up rechecks all nine P1 findings and selected changed rules. An independent spot check through `a3d86989` rechecked the renderer link guard, archive-only comparison routes, validator prefix certificate and the File.seek and run_frame preflights. The review at `9978d334` also checked HTTP parser lifetimes and the three newest archive comparison forms. A [scoped review of the Linux layout and private frame comparisons](review/2026-12-15-unified-trace-follow-up.md#linux-socket-layout-and-private-frame-comparisons) checks the ordinary socket path and comparison evidence labels. The full final mapping remains open. [follow-up](review/2026-12-15-unified-trace-follow-up.md) [2026-12-15-adr-073-075-semantic-audit.md](review/2026-12-15-adr-073-075-semantic-audit.md) | 140 | independent audit, traceability, remediation, rebase, final report and review |
| 142 | Conduct an independent security and integrity audit covering identity validation, immutable objects, authorization, duplicate diagnostics, native artifact resolution, concurrent publication and verification admission. | No significant security or integrity findings remain open. | PARTIAL | The independent baseline report and follow-up cover recovery and catalog checks. The [later focused review](review/2026-12-15-unified-trace-follow-up.md#http-parser-lifetime-and-archived-comparison-admission) checks request-local parser state and refusal of archive-only forms. A [focused cleanup and graph recheck](review/2026-12-15-unified-trace-follow-up.md#cleanup-premise-and-archived-graph-recheck) records separate seek and close premises. Final independent confirmation and the documented process isolation boundary remain open. [2026-12-15-adr-073-075-security-audit.md](review/2026-12-15-adr-073-075-security-audit.md) [2026-12-15-pr-1069-follow-up.md](review/2026-12-15-pr-1069-follow-up.md) | 140 | independent audit, traceability, remediation, rebase, final report and review |
| 143 | Address all independent audit findings. Rerun the relevant checks and update the traceability table. Do not mark requirements complete on the strength of library primitives alone. | Every mandatory requirement has a production implementation and confirmed tests. | PARTIAL | The follow-up records corrections to publication and dependency checks. Generic bodies, non-scalar verification and full target coverage remain unresolved. [2026-12-15-pr-1069-follow-up.md](review/2026-12-15-pr-1069-follow-up.md) [dependency_upgrade.rs](draft/src/server/dependency_upgrade.rs) | 141,142 | independent audit, traceability, remediation, rebase, final report and review |
| 144 | Perform the final completeness check for every ADR-073/074/075 item. Check for TODOs, stubs, mandatory capabilities not wired in, incomplete migration paths and verification bypasses within these ADRs' scope. | No mandatory components remain unfinished. Any remaining limitations are documented explicitly and do not conflict with the ADRs. | PARTIAL | The historical classifier matches 679 of 684 executable bodies. Five framing refusals retain separate corrected replacements. The ten declarations remain separate. The [wave 9 named roster](#wave-9-named-recovery-144-150) counts current stored occurrences and distinct implementations independently. [check_unified_coverage.py](tools/check_unified_coverage.py) [package_equivalence_snapshot.json](draft/build/server/tests/fixtures/package_equivalence_snapshot.json) | 143 | independent audit, traceability, remediation, rebase, final report and review |
| 145 | Integrate current main into the PR branch without rewriting published commits. Rerun Required CI on the resulting revision. | The PR is based on current main, has no conflicts and passes every mandatory check on the new HEAD. | PARTIAL | The normal merge `daa814d5` integrated main `aaab501b` and restored Required CI. The candidate at `724165f9` includes main `6cde2554` and passed [Required CI](https://github.com/aivibeflow/LLMLang/actions/runs/50551184720). GitHub generated the conflict-free merge candidate `1c17df76` with those exact parents. The later candidate `9978d334` also passed on a synthetic merge with the then-current main `6cde2554`. Merge `b321bb60` incorporates main `153976c6` and retains the implementation-plan and research checks. The resulting candidate `e128ecbe` passed [Required CI](https://github.com/aivibeflow/LLMLang/actions/runs/50602015812). Recheck ancestry and candidate CI at the final head before acceptance. | 144 | independent audit, traceability, remediation, rebase, final report and review |
| 146 | Prepare the final implementation report. List implemented capabilities, migrated packages, test, formal verification, independent audit and performance test results, and links to evidence. Update the full implementation plan and the PR #1069 description. | Every stage is backed by verifiable results. Documentation status matches the actual state. | PARTIAL | The review and plan identify current results and remaining work. Final publication, proof, target and audit evidence is incomplete. [2026-12-15-pr-1069-follow-up.md](review/2026-12-15-pr-1069-follow-up.md) [plan-adr.md](plan-adr.md) | 145 | independent audit, traceability, remediation, rebase, final report and review |
| 147 | Perform the final readiness check for PR #1069. Mark the PR ready for review only after full implementation of ADR-073/074/075, successful Required CI, updated active packages, applicable release migrations and resolution of blocking findings. Do not merge the PR yourself outside the project's prescribed process. | The PR is ready for review and subsequent merge under repository rules. | NOT VERIFIED | Keep PR 1069 in draft until canonical equivalence, proof coverage, active package regeneration, canonical text restore, clean bootstrap and final audits are complete. Native Darwin validation is separately deferred under the [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149). [plan-adr.md](plan-adr.md) [2026-12-15-pr-1069-follow-up.md](review/2026-12-15-pr-1069-follow-up.md) | 146,150 | independent audit, traceability, remediation, rebase, final report and review |
| 148 | Implement the target ABI word integers `IWord` and `UWord` from ADR-080. | Every supporting ABI profile explicitly defines word width. Target layout and numeric limits agree on 32-bit and 64-bit profiles including cross-builds. Canonical names keep distinct host-independent identities. Target-dependent receipts and proof inputs retain the ABI and resolved width. Unknown targets or widths and implicit conversions fail closed. Tests cover explicit conversions and fixed 64-bit `USize`. | DONE | The [ordinary unified scalar implementation and evidence](draft/reports/implementation-080-word-integers.md) cover named MCP publication, cold Git restore, both ABI layouts, checked casts, target-bound proof and build replay. Linux x86-64 ran natively and Linux i686 under QEMU. The i686 target is scoped to closed scalar word functions. See the [MCP test](draft/build/server/tests/unified_target_word_e2e.py) and [earlier detached comparison](research/compiler-and-translation/RT-09/WORD-LOCAL-I686-01/REPORT.md). | 048,051 | type identity, ABI profiles, layout, code generation, build receipts, verification and conversion tests |
| 149 | Migrate active LLMLang source, publishers, packages, examples and tests to `USize` and any established signed size spelling to `ISize`. | Authoring and rendering use the canonical source spelling. Regenerate changed preimages and the full exact import and publication closure twice from clean inputs. Replay builds, proofs and receipts under new identities, and reject stale pins without fallback. Historical archives retain exact readability, scalar wire `usize` and fixed 64-bit size semantics. `ISize` remains reserved pending its own type design. | PARTIAL | The active Linux raw builtin and its exact comparison closure use the [accepted spelling](draft/adr/080-target-abi-word-integers.md). The source spelling remains in other signatures and some composite canonical descriptors. The [guarded range](#bounded-shared-byte-comparison-in-unified-builds-038-149) and [bounded append](#active-bounded-append-from-stdlib-126-149) have exact cold receipts. Package publishers and examples require dependency-ordered replay with exact edition handling. The full-graph guard still applies under the [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149). | 023 | source parser, signature rendering, identity preimages, exact imports, package publishers and replay |
| 150 | Generate and restore versioned canonical LLMLang text in unified Protobuf FUNCTIONS records, preserving variable and parameter names and including reversible foreign declarations. | Round-trip from clean Git without an AST cache. The reconstructed canonical AST bytes, BodyHash and ImplHash match the authoring path. The same named AST prints byte-identically regardless of input trivia. Local renames appear in text and may preserve BodyHash and ImplHash. Existing rows stay immutable. Display and cross-catalog conflict handling for independently generated same-identity texts remain open. Type, operator, evaluation order and exact reference changes stay distinct. Reject unsupported formats, missing pins and forged identities. Preserve historical bytes. | PARTIAL | The [wave 9 named roster](#wave-9-named-recovery-144-150) covers the remaining 12 product directories. The [printing regression](#wave-9-printing-and-name-preservation-150) checks fresh row generation twice across all 37 product directories. The [accepted amendment](draft/adr/074-bodyhash-and-duplicate-discovery.md) defines storage separately from unchanged identity. The [text codec](draft/src/library/named_function_text.rs) covers the original stdlib byte search and update, the compiler signed-offset reader, the registered Linux raw syscall tail and authored foreign declarations. The [byte-sequence replay](draft/build/server/tests/unified_stdlib_byte_sequence_e2e.py) restores stored text through a clean Git checkout without a canonical AST field on wire. The [guarded-reader replay](draft/build/server/tests/unified_guarded_byte_read_e2e.py) loads the compiler reader through Stage 0. The [builtin wrapper replay](draft/build/server/tests/unified_named_syscall_e2e.py) restores all four exact registrations, checks real Linux read, write, EOF and errno, and observes the trap abort in a child process. The [bootstrap operand guard](draft/build/server/tests/unified_bootstrap_token_e2e.py) restores named text with eleven exact direct-call sites and checks their resolved obligation. The [calculator replay](draft/build/server/tests/unified_ordinary_scalar_e2e.py) stores four shipped checked arithmetic bodies and one named local, checks byte-stable formatting and immutable row reuse after local renames, and compares File/SQLite O0/O3 against the previous profile. The [balance-transfer replay](draft/build/server/tests/unified_balance_rebind_e2e.py) reconstructs the same four ordered arguments for exact direct and qualified package calls, restores both from clean Git under File/SQLite at O0/O3, and preserves the named package requirement while switching compatible providers. The [compound replay](draft/build/server/tests/unified_compound_text_e2e.py) uses one formatter and reader for first_byte, append_byte and the admitted owned Result branch. It checks both Result outcomes and the exact layouts and fields of DecimalDigits and TransferError through cold File and SQLite O0/O3. The same replay covers the shipped generic result_ok and a scalar field read of the exact DecimalDigits layout. It checks both Result outcomes with a non-Copy payload and exact destruction, independently derives the BodyHashes, and runs the two forms from cold File and SQLite at O0/O3. The [decimal writer replay](draft/build/server/tests/unified_decimal_suffix_e2e.py) preserves the shipped exclusive slice, exact DecimalDigits layout, and suffix contract. Publication and native build require the same body proof. Cold File and SQLite at O0/O3 compare the full buffer against independent decimal formatting. The [local byte-copy replay](draft/build/server/tests/unified_owned_byte_vec_e2e.py) stores the checked allocation, traversal and consuming return as named text and verifies exact hashes and independent ownership across cold Git restores. Consuming ByteVec moves, shipped bounded append, guarded window returns and ordinary typed scalar conversions also retain names and reconstruct the previous BodyHashes. Pin-free ordinary scalar offline fixtures use the same named text and retain prior logical identities. The [framing byte-vector callers](#exact-u8-vector-calls-in-framing-012-126-150) restore named locals with the original generic call requirements and reconstruct the ordered U8 AST. The [owned Text replay](#independent-first-block-integration-012-026-128-150) restores the named copy, exclusive append, scalar append and consuming UTF-8 conversion under File and SQLite at O0/O3. The [standalone UTF-8 replay](draft/build/server/tests/unified_utf8_transfer_e2e.py) preserves named owner moves and variant forwarding with the complete Result and no AST cache. The [remaining writers](#canonical-function-text-150) record the authoring and conversion fallbacks. The [labeled replay](#wave-9-labeled-source-replay-144-150) separates unchanged source trials from selected named rows. Active package regeneration and the complete text transition remain open. | 008,014 | body text printer/parser, Protobuf schema, SPG save/load and cold restore, Stage 0, migration and regression tests |

## Frontend inventory (004)

The [initial implementation design](draft/adr/implementation-073-075-ast.md)
maps the existing parser, signature resolution, native bindings and graph seams.
The following inventory distinguishes authored program representations from
narrower backend and proof projections.

| Existing path | Reuse for the canonical AST |
| --- | --- |
| [Structured and braced scalar authoring](draft/src/server/changes.rs), [scalar source](draft/src/server/scalar_source.rs), [scalar frontend](draft/src/server/scalar_frontend.rs) | Reuse the current `syn` parser and normalized scalar operations. Retain the callable form and checked conversion mode before the proof adapters erase source spans or project a total/overflow body into proof-specific control flow. Route structured authoring through its existing local reference resolution. |
| [Signatures](draft/src/library/signature.rs), [edition registry](draft/src/library/language_version.rs) | Refer to exact resolved signature, type and constant identities after local authoring references have been checked. Use the owning package's edition for type and operation admission. Preserve callable effects and ABI-relevant parameter roles. |
| [Native bodies and call catalogs](draft/src/server/native.rs), [method lowering](draft/src/server/native_methods.rs) | Reuse parsed blocks, exact direct pins and receiver resolution. Keep ordered argument evaluation, the receiver binding and effectful calls. Prefer the ADR-073 exact slot/reference path over the historical catalog's flattened spellings in the adopting profile. |
| [Record resolution](draft/src/server/native_record.rs), [constant resolution](draft/src/server/native_constant.rs), [exact layout lowering](draft/src/server/native_exact_body.rs) | Carry exact declaration, type, layout and constant references and ordered field expressions. Canonicalize before Rust emission, layout representation conversions or spelling-only rewriting. |
| [Floating-point job construction](draft/src/server/float_verification.rs), [symbolic body evaluation](draft/src/server/floating_body.rs) | Reuse the resolved operator and primitive identity information. Preserve typed literal bits, conversion semantics, branch order and exact call requirements before constructing verifier-specific symbolic terms. |
| [Resource admission](draft/src/server/native_resource.rs), [cleanup lowering](draft/src/server/native/cleanup_lowering.rs), [concurrency checks](draft/src/server/concurrency_checks.rs) | Preserve explicit ownership and cleanup roles, ordered acquisition and release paths, failure behavior, callback bindings and suspension requirements. Reuse typed analysis facts where source syntax alone cannot recover them. |
| [Contract syntax](draft/src/server/contract_frontend.rs), [graph](draft/src/library/graph.rs), [process cases](draft/src/server/process_contract.rs) | Resolve exact contract dependencies in the graph and retain obligation sites through the relevant IR. Keep contract predicates, verification attempts and process case execution outside executable AST encoding. |

The authoring boundary is `PutFunction` in [changes.rs](draft/src/server/changes.rs).
For the adopting profile, project the resolved body there before computing identity
or inserting a row. Historical authoring continues to use its existing body forms.
Use narrower backend/replay projections to check admitted semantics. Preserve the
typed source-level information those projections intentionally abstract. For example,
the historical scalar replay rejects duplicate active variable names, so a
parser-level shadowing fixture only exercises canonical binding resolution.

## Scalar projection requirements (005)

Contract admission prerequisite: `changes::check_exact_function_contract` reuses existing canonical_rule, rule_identity and contract_identity formulas to validate an exact function contract and its complete rule membership independently of version/binding tables. The owning authorized snapshot is an explicit input obligation. Missing/altered rules and wrong ownership keys fail; request metadata does not change ContractHash. The helper now gates the production `PutContract` authoring path: a previously staged contract must already carry complete identity-consistent membership before metadata merge, staged rows are re-checked after insertion, and a stale row owned by another contract under the contract's key prefix fails the change set atomically. The production graph call site is now wired: the new server graph validator (`graph_validation.rs`) discharges the admission callbacks' obligations for every direct scalar pin at change-set admission by checking contract membership, callee identity re-derivation and caller target coverage against the exact authorized snapshot that owns the callee row, admitting equivalent replicated contract rows from any qualifying owner. Because production FUNCTIONS rows are still historical (`llmlang-server-implementation-v1`, no body_hash or AST envelope), the validator performs the server-side equivalent check for all rows and does not call the library builder; `build_exact_scalar_call_catalog` stays reserved for canonical SemanticFunction rows when they reach production. Regression tests confirmed by Required CI run 48532024866. The builders' mandatory admission callbacks have production-backed implementations in server changes.rs against an explicit authorized snapshot.

Exact package catalog extension: reconstruct retained caller requirements using declared native imports, immutable interface rows and signature rows under their owning manifest. Recompute the existing `llmlang-server-interface-v1` identity via the same content_hash domain and verify name/public contract equality and exact signature content. The historical interface hash does not commit to a signature, so the mandatory callback checks the authorized ownership and exact signature/contract association; this is not yet a production graph validator. The callback now has a production-backed implementation checking authorized interface and signature row ownership plus the exact association through identity-checked implementation rows in the authorized snapshot; this is still not a production graph validator. The conservative builder accepts only the retained public contract and rejects ambiguous source requirements. Provider version pins do not enter the returned catalog. Candidate provider refinement and resolved receipts remain separate. Added regression tests, confirmed by Required CI run 48532024866.

Exact direct catalog extension: the experimental builder reconstructs scalar signatures from immutable signature rows using the owning manifest and existing signature identity validation, recomputes SemanticFunction identity, checks ordinary AST signature consistency and target coverage, and requires a contract admission callback. Only equal required/provided contract hashes are admitted by this conservative path. Nonidentical compatible contracts require verified compatibility evidence and remain a production integration task. Caller authorization and contract graph validation are input obligations, not inferred from hash syntax. The contract admission callback now reuses the production exact function contract check against an explicit authorized snapshot; caller row authorization remains an input obligation. No historical Graph loading or wire profile is changed. Regression tests confirmed by Required CI run 48532024866.

Qualified source extension: reuse the existing syn parser and scalar lowering with an explicit optional requirement resolver. The experimental adapter resolves Rust-style segmented qualified paths (e.g. org::pkg::io::read) to exact dotted package slots and qualified interface requirements; ambiguous slots or multiple requirement revisions fail closed. Historical lowering receives no resolver and remains unchanged. The library resolver additionally accepts mixed dot/double-colon spellings; the braced syn source adapter does not add dotted source grammar. The catalog must contain caller requirements, not selected provider identities. Tests compare BodyHash under two import version pins and reject unknown aliases and wrong argument types; confirmed by Required CI run 48532024866. The production lowering is now connected: put_function resolves qualified paths in callable-effects scalar bodies against the declared manifest slots and the caller's retained exact requirement catalog, keeps the authored spelling as the stored body and identity, and falls back to the unchanged historical lowering whenever the body has no qualified paths or the candidate retains no requirements; provider catalog construction and compatibility validation remain open.

Package call extension: the experimental AST admits a typed package call with exact package slot, qualified interface, required InterfaceHash, RequiredContractHash and FunctionSignatureHash, projected scalar signature, and ordered arguments. The resolved-input projection uses a separate exact requirement catalog; missing requirements, malformed references, extra provider-selection fields and argument mismatches fail closed. No version, snapshot or chosen implementation is accepted in this node. This is not yet a qualified-source adapter or proof of provider compatibility; resolution receipts remain pending. Graph admission is now production: the library graph recognizes package_call references with Interface/RequiredContract/Signature pins and the declared native package slot, the server membership gate re-authorizes each resolved reference, and replay, checked compilation, the scalar proof frontend and Boogie lowering reject the nodes until provider resolution lands (ADR-073 steps 040+). New tests cover required identity changes, forbidden provider fields, graph rejection of dangling references and downstream rejections; Required CI run 48532024866 verified the earlier extension and the new gates are confirmed by Required CI run 48788981640.

Direct call extension: experimental scalar projection accepts the source IR call object only through an explicitly supplied catalog keyed by (ImplHash, required contract hash). The typed node retains exact pins, projected ordinary scalar signature and ordered arguments. Missing pins, extra fields, mismatched argument types/counts and invalid hashes fail closed. Graph admission must reconstruct and check the catalog against exact immutable rows, visibility, contract compatibility, callable form and target scope; the codec alone does not establish those facts. The old no-catalog projection still rejects calls. Package-interface calls and non-scalar effects remain open. New tests confirmed by Required CI run 48532024866.

CI checkpoint: Required CI and all three other workflows succeeded for HEAD 3b32788d1cbca336dc45586039c02776c473098b (Required CI run 48513906765). This confirms the cumulative scalar changes through explicit failure nodes, not the new direct-call extension or production integration.

Explicit failure extension: the experimental AST now preserves the exact closed scalar error label and exit location, rejecting unknown labels, unreachable statements following unconditional exits, and incomplete control-flow paths. This structural admission is not package/contract authorization: production admission must still enforce builtin ownership, declared errors and guards, and total-body proof requirements. Overflow-option rejects explicit failure nodes. Added codec and source/replay fixtures; executed and passed in Required CI run 48532024866.

Callable boundary extension: ordinary is the unique omitted default field in the experimental scalar body encoding; total and overflow_option have explicit discriminators and distinct BodyHashes even when their proof statements match. The source projection derives the form before proof lowering from the owning edition, parsed wrapper and resolved signature. Overflow-option admits only a single integer return composed of literals, parameters and checked +, -, *; proof obligations and native result ABI are still production responsibilities. The earlier conversion fixture now uses the documented uppercase U8 binding type. New tests are confirmed by Required CI run 48532024866; no historical encoding is changed.

Integer conversion extension: the canonical node stores the exact source and target scalar types, policy (`proof`, `runtime`, `disable`) and ordered operand. Projection validates the existing IR diagnostic coordinates but excludes them from BodyHash; retaining a source map for production proof diagnostics remains required. Admission validates types and policy, not the proof of range safety. Regression fixtures compare the existing replay outcomes for signed I64 to U8, including proof failure, arithmetic overflow and modular wrapping. Tests executed and passed in Required CI run 48532024866.

Fixed-width extension: I8/I16/I32/U8/U16/U32/U64 use a typed `integer` node with a canonical decimal string, validated against the declared width. I64 retains its original numeric node; an alternative `integer` node for I64 is rejected. This avoids changing the historical signed-i64 record number restriction and retains exact U64 values. Checked arithmetic requires identical integer types. New boundary and source replay fixtures executed and passed in Required CI run 48532024866; conversion modes, callable forms and production admission remain open.

Incremental implementation: ordinary checked I64 add/subtract/multiply/divide are now typed AST nodes, preserving operator, operand order and nesting. New library admission and server replay comparison fixtures cover signed bounds, overflow and zero division. Tests are added and confirmed by Required CI run 48532024866. Total/overflow-option callable forms, other integer widths, conversions and production admission remain open.

Exact layout query extension: the experimental AST admits a typed exact layout query node carrying the exact record-revision type hash and the query kind. The numeric result is not identity: lowering derives it from the admitted target layout with a platform premise, exactly as the historical scalar proof lowering does today. Projection resolves the authored record pin through an authorized catalog rebuilt from the candidate's structure rows with a mandatory record-admission callback; a missing row, a non-C (variant) declaration, a malformed type hash and an unadmitted revision fail closed, and an unresolvable pin never reaches the node. The query result type is U64. The node is experimental; production graph admission of the new node remains open. New codec, catalog and source fixtures are confirmed by Required CI run 48788981640.

Floating-point body extension: the experimental AST now admits the checked floating-point literal and arithmetic subset of ADR-043/047. A float literal's identity is the canonical bit pattern of its format — U16/U32/U64 bits for F16/F32/F64, the (U16 `sign_exponent`, U64 `significand`) word pair for F80 exactly like the native F80 encoder, and U8 bits for F8E4M3FN/F8E5M2. The decimal spelling rounds once, directly to the destination format with nearest-even, gradual underflow and the format's overflow rule: infinity for F16 and F8E5M2, the canonical NaN for F8E4M3FN (exactly 464 still rounds to 448, larger magnitudes become NaN), and rejection of overflowing F80 source literals. Only decimal-reachable patterns are admitted: a clear sign bit, no NaN payloads except the reachable F8E4M3FN one, and canonical x87 word pairs; distinct decimal spellings of one value collapse to one identity. Same-format `+ - * /`, unary negation and IEEE comparisons are typed nodes that preserve operand order and round per operation; signed zeros compare equal and NaN makes ordered comparisons false at evaluation, not in identity. `&&`, `||` and `not` are separate nodes with fixed short-circuit evaluation order. Guard forms and tail if-expressions desugar into if statements with a return on every exit; no expression-if node exists, so nested value-producing ifs fail closed for a later increment. Observe sites carry diagnostic operator and source coordinates outside identity, like conversion coordinates. Body surfaces extend parameters, results and let types with the six formats additively; scalar wire spellings and historical bodies are unchanged. U128, conversions, bit operations and float calls remain outside this increment. Codec, projection and source fixtures are added and confirmed by Required CI run 48788981640.

Floating-point conversion extension: the experimental AST now admits the conversion and bit-reinterpretation subset of ADR-043/047. The typed `float_cast` node carries the source format, the target format and the ordered operand; the exact source value rounds once, directly in the destination format, with nearest-even rounding, gradual underflow and the destination's overflow rule, so signed zeros keep their sign and every NaN input yields the destination's positive canonical NaN. Bit reinterpretation never rounds: `to_bits`/`from_bits` keep patterns exactly for the F8E4M3FN/F8E5M2 (U8), F16 (U16), F32 (U32) and F64 (U64) word pairs, F80 has no single word and uses its two canonical word operations (`from_words` with the U16 and U64 words in order, `sign_exponent`, `significand`). Word casts keep the low bits when narrowing, extend by the source signedness when widening, and keep every bit at equal width regardless of signedness; a width change with mismatched signedness fails closed. U128 is admitted as a word-only type: it appears as a word_cast source or target, as canonical decimal `u128` literals in bit contexts, and as a parameter or binding type, while arithmetic and comparisons over it fail closed with a dedicated diagnostic. F80-to-integer conversions carry their policy in identity like the integer conversion modes: proof mode relies on the contract's `fits_<kind>` precondition and inserts no runtime check, and checked mode returns the minimal integer-option form — a tag plus one fixed-width integer payload spelled `Option<U64>`-style on the body surface — whose tag the existing `checked_integral_conversion` contract observes; `Some` and `None` are separate typed nodes and option types are rejected as parameters. The projection admits the proof-IR forms `float_cast`, `bitcast`, `f80_words`, `word_cast`, `u128` literals and the `some_integer`/`None` option forms; calls (including the `libm` conversion forms the checked node will project from), word shifts, primitives, discarded expressions, nested expression-ifs and non-U128 integer literals fail closed and remain the next increment. A reference conversion module implements the same rounding, fits/checked and word-cast semantics, and its boundary vectors are cross-checked with an independent Python exact-arithmetic script. Codec, projection and source fixtures are added and confirmed by Required CI run 48788981640.

Sum body-surface extension: the experimental AST closes the sum-type family for this increment (owner decision, 2026-12-11). BodyType gains Option(payload) and Result(ok, err) with strictly recursive annotation-CamelCase wire spellings (`Option<F64>`, `Result<U64, Option<I32>>`), canonical leaves only, the exact `, ` separator, generic and missing payloads rejected, and nesting bounded at eight levels. Historical `Option<U64>` serializations stay byte-identical, and the previously unreachable `Option<Bool>` decoding asymmetry closes without changing any admitted BodyHash. The constructor families stay mutually exclusive: `some` and `none` construct options over non-integer payloads (the `some` payload is its operand's own type and is never stored separately; `none` carries a required payload field like the `option_none` precedent), fixed-width integer payloads keep the unchanged `some_integer`/`option_none` nodes, and `ok`/`err` construct results with their payloads inferred and checked only in a result-typed return or binding context, never carried as a separate node field. Option/Result surfaces are admitted as ordinary-form parameters, let bindings and results; sum constructors fail closed in total/overflow-option forms, sum values stay off every call argument surface (scalar call signatures remain scalar), scalar error labels stay `Fail`/outcome semantics, and U128 remains word-only with no sum constructor. Match/try over sums are the next increment. Codec, identity and source fixtures are added and executed locally; confirmed by Required CI run 48788981640.

Exact record extension: the experimental AST admits the exact record body family for this increment (owner decision, 2026-12-11), closing the Records/layouts row of the table below at the experimental level for construction, field access and receiver calls. BodyType gains Record(type_hash): the exact record-revision type hash, exactly like the exact layout query's reference, with the strict `Record_<hash>` wire spelling admitted on parameters, results and let bindings and validated by digest only — the revision itself is admitted through an authorized structure resolver modeled on `build_exact_layout_query_catalog`, which resolves each authored pin to a C record revision (variant declarations, constant members, missing rows, malformed type hashes, cyclic declarations and ambiguous shared type hashes fail closed) and recurses through inline record members. The record literal node carries the exact revision and its initialized members in authored order: the member names and types come from the revision, the authored order is identity (a permutation changes BodyHash), and missing, extra, duplicate or unknown members fail closed, as do resource-record literals whose only admitted construction is acquisition. The field-access node carries the member identity from the exact revision; access to a member the revision does not declare fails closed. Dot-method calls desugar into a receiver-call node carrying the receiver operand, its typed ownership role (Owned/Shared/Exclusive, the native_methods receiver mode), the exact implementation and required contract of the resolved associated operation, the resolved explicit (non-receiver) parameter types and result, and the ordered arguments — the same exact-pin/catalog shape as the scalar and float call nodes, so no new resolution mechanism is introduced. The ownership role is identity: renaming the receiver local preserves BodyHash while changing the role changes it, and the role is checked against the operation's declared receiver mode with the historical compatibility table (an owned value auto-borrows, a shared or exclusive borrow reborrows, a borrow never passes as an owner), so mode or receiver-revision mismatches fail closed. The receiver-call catalog builder mirrors `build_exact_scalar_call_catalog` over canonical semantic function rows: nonidentical required contracts, record borrows outside the receiver, generic or callable-effect signatures and callees that do not cover the caller target scope fail closed. Record surfaces and record forms stay outside total and overflow-option callable forms, which keep their scalar boundary semantics, and record revisions are not sum payloads. `record_result` postcondition forms remain contract-side and outside the executable AST, per the contracts-outside-AST precedent. Production graph admission of the new nodes, record bodies with float fields, additional statement forms, receiver calls through the exact-layout receiver spelling and record-typed call arguments on the scalar call surfaces remain open. Codec, identity and source fixtures are added and executed locally; confirmed by Required CI run 49182964929.

The canonical scalar projection must preserve distinctions from the current
[language reference](draft/docs/lang.md), [source lowering](draft/src/server/scalar_source.rs)
and [scalar replay](draft/src/server/scalar_replay.rs).

| Current construct | Canonical information to preserve |
| --- | --- |
| Fixed-width integer literal | Exact signed or unsigned type and exact in-range integer. The encoder must carry the full U64 range across consumers. Decimal separators, suffix spelling that resolves to the same type and grouping parentheses have no separate identity. |
| Checked arithmetic | Operator, same-width integer operand types and result type, ordered left and right terms, and the original nesting. Overflow produces the current arithmetic failure. Division preserves division-by-zero and signed division overflow as separate outcomes. |
| Comparison | Exact operator and ordered same-typed operands. Ordering is available for integers and equality for integers or Booleans. The result is Boolean. |
| Integer conversion | Exact source and target types and conversion mode. Proof mode requires the range proof, runtime mode can yield arithmetic overflow and disable mode wraps into the target range. Preserve the conversion order. Carry line and column as diagnostic metadata. |
| Ordinary, total and overflow-option body forms | Preserve the resolved callable/result semantics before using a proof projection. A total body relies on proof before code generation. The supported overflow-option form maps arithmetic overflow to an empty option. The ordinary form preserves its error outcome. |
| Explicit failure | Exact admitted error label and exit location in the ordered operations. Apply the existing owning-package and contract restrictions on explicit errors. |
| Direct and package calls | Exact required contract and reference kind with the ordered arguments. A direct call pins its implementation. A package call pins the required interface and signature independently of the resolved version or import selection. |
| Exact layout query | Keep the exact semantic type/layout reference and query kind. Derive a numeric result from the admitted target layout during lowering. |
| Floating-point literal and arithmetic | The exact format and the canonical bits of each literal (U8/U16/U32/U64 words, the F80 word pair), same-format operations with per-operation nearest-even rounding, ordered operands, IEEE comparison and short-circuit operators, and the guard/tail-if statement-form desugaring. Decimal spellings, diagnostic coordinates and per-site observation details never enter the node. |
| Exact records | The exact record-revision type hash of every record-typed surface, the initialized member set in authored order (a permutation changes identity), the member identity of each field access, and the typed ownership role (Owned/Shared/Exclusive) plus the exact implementation and required contract of each receiver call. Numeric layout results, resource acquisition forms and diagnostic coordinates never enter the node; record_result postconditions stay contract-side. |
| Callable effects/async | The resolved callable kind as an additive body-envelope field: the synchronous default stays omitted, `async` and `suspending` are distinct identity inputs even over equal statement sets, and the `movable_suspending` spelling collapses to Suspending with the movable distinction in the signature identity. The await of one direct computation call keeps its position as identity with the awaited value's type as the node's own type. A callback-parameter call references the parameter binding whose position and Callable spelling the signature identity already commits to; the projected `Callable<input, result>` marker types the call site, the arity is the ordered argument list, and the bound callable is a runtime binding outside identity. Closure captures carry the normalized binding identifier plus the typed ownership role (Shared/Exclusive/Owned); renaming the captured variable preserves BodyHash, a different role changes it, and capture happens by use — an unused capture or an undeclared outer reference fails closed. Fiber entries (Pinned/Movable), unsafe boundaries, thread blocks, offload targets, indirect call targets and generic callable spellings remain outside this increment. |

Keep total-body and overflow-option context before calling helpers that expose
only the projected statements. [Calculator](draft/examples/0003-calculator/functions.json)
provides existing I64 add, subtract, multiply and divide bodies for equivalence
checks once the arithmetic nodes are available. Exercise ordinary values, signed
bounds, division by zero and the signed minimum divided by minus one. The
[balance transfer](draft/examples/0010-balance-transfer/functions.json) fixture
also requires exact U64 literals, subtraction and ordered early exits.

## Unified invariant constructors (005, 008, 009, 011, 012, 014, 018)

The [constructor rules](draft/adr/implementation-073-075-ast.md#flat-record-construction-with-invariants-005-008-009-011-012-014)
reuse version 1 nodes and the existing [named projection](draft/src/library/named_function_text/record_constructor.rs).
A scalar local keeps its binding and type. A final move-only record
binding must feed the return directly. Field order affects BodyHash.
Comments, equivalent integer spellings, local names and field shorthand
do not. The codec controls reject forged bindings, extra fields, numeric
overflow and repeated ownership use.

The [exact layout check](draft/src/server/structural_result.rs) compares
the replayed named body with the declaration and Linux x86-64 layout.
The [state projection](draft/src/server/state_verification.rs) follows
typed scalar copies back to the original input or literal. The existing
solver checks construction without assuming an entry invariant. Where
an unsigned [result mapping](draft/src/server/record_result.rs) also
applies, the planner checks both obligations. The tests independently
falsify each while preserving the other.

The [HTTP MCP test](draft/build/server/tests/unified_invariant_constructor.py)
runs the existing parameterized account cases and their unified forms.
Signed inputs produce a negative-balance counterexample. Unsigned
inputs verify with and without a local copy. The native comparison
checks a noncopyable record at signed extremes, minus one and zero.
Historical and unified libraries run separately at O0 and O3. Their
observed fields agree after unified import into file and SQLite stores.
The shipped decimal regression separately checks the existing unsigned
constructor and wrapper identities.

The seven rows remain partial. This slice covers flat values, static
compatibility and construction invariants on the conformance build.
It establishes no general mutation, nested-state, cleanup, concurrency,
deferred-check, cross-platform or whole-edition equivalence result.
The production adoption gate is unchanged.

Focused validation passed on Linux x86-64 with 58 library tests, 37
graph tests, five server tests and both HTTP MCP scripts below. The
shipped decimal constructor retained BodyHash
`cb2c91b86ad110b2bc2a85660cee613173f6d06b8d5326adc9bc1683bf6a56c5`.

Run these focused checks from `draft/`.

```sh
cargo test --locked --manifest-path build/library/Cargo.toml --lib -- invariant_constructor semantic_identity:: named_function_text:: record::
cargo test --locked --manifest-path build/library/Cargo.toml --test graph
cargo test --locked --manifest-path build/server/Cargo.toml --lib -- --include-ignored verification_runs:: unified_state_write_failure_restores_the_live_package unified_vertical_path_runs_a_minimal_package structural_result:: record_result::
cargo build --locked --manifest-path build/server/Cargo.toml --bin llmlang-server --features unified-conformance
python3 -B build/server/tests/unified_invariant_constructor.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/unified_decimal_suffix_e2e.py build/server/target/debug/llmlang-server
```

## Unified record mutation (005, 008, 009, 011, 012, 014, 018)

The [mutation projection](draft/src/library/named_function_text/record_mutation.rs)
and [admission checks](draft/src/server/record_mutation.rs) extend the
[constructor profile](#unified-invariant-constructors-005-008-009-011-012-014-018).
The [implementation notes](draft/adr/implementation-073-075-ast.md#flat-record-mutation-with-static-contracts-005-008-009-011-012-014-018)
describe the supported fields, borrows, moves and check boundaries.

The [HTTP MCP exercise](draft/build/server/tests/unified_record_mutation.py)
checks replacement, swap, final ownership transfer, Unit completion,
static transitions and unsigned result claims. It rebinds an already
verified provider to an invalid update and checks that verification and
commit refuse the new implementation. It also rejects stale binding and
parent pins, missing layouts and types, implicit parent conversion,
aliases, shared writes and borrowed returns. A write violation followed
by repair fails at the offending step. Separate counterexamples break
the exit invariant, old-state transition and result mapping.

The solver proves the supported source obligations under valid input
states and the signature's access permissions. Separate native tests
observe signed extremes after cold file and SQLite import, and an owned
unsigned update at O0 and O3. Native compile failures check a conflicting
borrow and use after transfer. They establish behavior at the Rust call
boundary only. The earlier 100 focused checks, two new codec tests and
the constructor, mutation and shipped decimal scripts exercise this
conformance slice. The historical decimal BodyHash above is unchanged.

Run the commands above plus the following from `draft/`.

```sh
python3 -B build/server/tests/unified_record_mutation.py build/server/target/debug/llmlang-server
```

All seven rows remain partial. General selected parent composition,
implicit cleanup, caller-side loan analysis, runtime invariants,
concurrent effects and cross-target lowering remain outside this slice.
The production gate and combined matrix remain separate.

A separate selection probe found that a legacy `bind_structure` accepted
in a unified change set did not supply a current selection to the next
change set. Unified publication stamps exact structure types. The tests
above rely on explicit declaration and layout pins and do not claim
general structure binding persistence.

## Unified structure selections, parents and calls (005, 008, 009, 011, 012, 014, 018)

The earlier binding probe is fixed for explicitly targeted Linux
x86-64 declarations with one registered SysV type. The
[selection code](draft/src/server/changes.rs) persists the type in the
versioned structure bindings. Subsequent operations compare the logical
revision through the exact layout. The [implementation notes](draft/adr/implementation-073-075-ast.md#selected-parent-records-and-mutation-calls-005-008-009-011-012-014-018)
give the bounds of this conformance profile.

* [Parent construction and mutation](draft/build/server/tests/unified_parent_record.py)
  exercise bind, stale edit, unbind, named lookup, rebinding, publication,
  file and SQLite recovery. Missing and competing layouts, a changed
  selected parent and reordered initialization are rejected. The native
  checks inspect sizes, offsets and field values. Independent failures
  distinguish two occurrences of the same parent, the root invariant
  and an invalid write through an explicit parent path.
* [Caller ownership](draft/build/server/tests/unified_record_call.py)
  exercises argument permutation, reborrows, an owned return and a
  changed provider. Overlapping loans and use after transfer fail during
  MCP authoring. The solver records the selected call and checks the
  mutation in caller slots. Native runs check behavior after recovery.
* [Parent cleanup](draft/build/server/tests/unified_parent_cleanup.py)
  checks two distinct legacy cleanup providers and refuses missing
  selection and an invariant-breaking cleanup. Native callers check
  ownership transfer, drop requirements and explicit provider effects
  at O0 and O3. An additional O0 consumer LLVM check follows the normal
  drop path in parent declaration order. This is separate from the
  source contract evidence and does not establish optimized binary
  equivalence or an O3 execution trace.

The seven rows remain partial. This does not establish general alias
analysis, arbitrary cleanup effects, partial or fallible initialization,
cross-package forwarding, generic inheritance or concurrency. The
production adoption gate and final combined matrix are unchanged.

On Linux x86-64, 62 library tests, 37 graph tests, seven server tests
and eight HTTP scripts passed. The shipped decimal constructor retained
BodyHash `cb2c91b86ad110b2bc2a85660cee613173f6d06b8d5326adc9bc1683bf6a56c5`.
Run the preceding library, graph, server, build and HTTP checks from
`draft/`, adding `ordinary_cleanup_model_` to the server test filters
and these HTTP MCP scripts and layout controls.

```sh
python3 -B build/server/tests/unified_parent_record.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/unified_record_call.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/unified_parent_cleanup.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/active_linux_net_boundary_e2e.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/active_linux_stat_layout_e2e.py build/server/target/debug/llmlang-server
```

### Direct computation calls and completion views (005, 018)

The unified conformance profile exercises a closed scalar subset of
[ADR-053](draft/adr/053-threads-coroutines-and-local-storage.md) in
edition `2.5.8.1.1`. A synchronous identity and a cold async identity
have different BodyHashes. The [named replay](draft/src/library/named_function_text/computation.rs)
retains source bindings and reconstructs each immediate direct await in
an immutable initializer or a return. The independent callable projection
must produce the same typed AST. An async result cannot pass as a scalar
before polling. This check applies to each occurrence, including two
uses with identical implementation and contract pins.

The [graph check](draft/src/library/graph/scheduling/computations.rs)
walks the exact portable call tree, including arguments and synchronous
helpers. At a poll, the provider runs inline and the caller conservatively
has both coroutine wait and switch effects. Only concrete scalar operations
with classified effects enter this tree. An opaque provider, a different
signature or required contract, or a missing poll fails admission.
The intrinsic exclusion of `thread_block` applies at every coroutine
root. [ADR-070](draft/adr/070-scheduling-effect-contracts.md) public mask
rules still require an adopting profile. The implementation does not
admit new fiber or heavy executor policies.

The [result projection](draft/src/server/unified_computation.rs) supplies
the ordinary verifier with the scalar result and checked error channel
of each inline computation. The native compiler retains the exact
statement position, implementation and contract for each poll and emits
the await before error propagation. The [MCP test](draft/build/server/tests/unified_computation_e2e.py)
initially verified seven bodies and public refinements with inhabited domains,
six distinct call edges and no missing obligations. A wrong result
produced a confirmed source counterexample with argument 1 and return
value 0. Commit failed. Nine authoring controls cover missing or stale
pins, activation kinds, unsupported effects and cold value escape.
The successful VersionHash is
`32e8da5254105b0f4ff0db06725d965637f34c7cf3502bfef58ca1bca142b83d`.
After restart the O0 Linux x86-64 library ran on the local task executor.
The consumer checked repeated awaits, both I64 limits, comparison,
successful increment, overflow propagation, aliased control refusal
and cleanup observed after terminal readiness.

The [completion test](draft/build/server/tests/completion_wait_e2e.py)
uses the existing hosted task ABI separately. Completion views observe
terminal publication without taking the result. The executable checks
pending timeout, untimed readiness, ready fast and forced-yield waits,
a cancelled waiter and the executor's two returned outcomes. The MCP
workspace records nine assumed primitive boundaries. Both stackless and
stackful callers reject a blocking wait directly and through two named
synchronous helpers. Returning a borrowed completion view also fails.
Run both Python tests from `draft/build/server` with the built
`target/debug/llmlang-server` as the positional argument and optionally
`--evidence FILE`.

### Stored computations and hosted activation (005, 018)

The first stored-computation run published VersionHash
`cc2bccd952e0af527bb270f1dcef6cb3679aa66f15c37115e7d2cde9ff7271fc`.
It verifies ten bodies and ten refinements with eleven exact edges,
inhabited domains and no missing obligations. Seventeen authoring
refusals include duplicate consumption, lost futures, scalar use before
activation and stale contracts. Returning zero after a stored poll
violates the identity contract for input one and blocks commit.

An async call returns a cold computation. An immutable inferred local
can hold this value across intervening work. The [ownership check](draft/src/library/canonical_ast/cold.rs)
requires one later poll of each such binding. The graph records the
deferred target and activates it inline at the consuming statement.
The verifier snapshots arguments at construction and imports the
provider result at that poll. The native library returns futures that
the consumer can pass through another function and poll after a yield.
The test checks reverse polling order and overflow during both argument
evaluation and provider execution.

The [hosted activation test](draft/build/server/tests/activation_e2e.py)
uses the established task ABI. Run it with the same arguments as the
completion test. Fresh servers build both committed applications.

* The scoped movable join runs at O0 and O3. Cancelling a waiter leaves
  the child result available. The report records 19 assumed boundaries.
* The O0 fiber application exercises stackful timeout, ready and forced
  waits, cross-executor cancellation, terminal observation and repeated
  result take. Its report is `PARTIALLY_VERIFIED` with 37 assumed boundary
  rows across 35 primitive names. The blocking executor entry points
  remain separate from coroutine wait operations.

The [runtime](draft/src/server/native_local_tasks.rs) consumes the
receipt only after terminal readiness. A transfer publisher can still
hold its sender at that instant. A second take reports an already joined
handle even if the sender remains alive. Focused tests hold cleanup
open, cancel timed observers and check the surviving result.

### Affine transfer and conditional activation (005, 018)

The [computation test](draft/build/server/tests/unified_computation_e2e.py)
now publishes VersionHash
`82e7bd5b8aa1e3407607dc4eac217a18ba9f3ef9135610e45320516fa1e622f7`.
It verifies 16 bodies and 16 refinements with inhabited domains, 19
distinct exact edges and no missing obligations. The 27 refusals include
access after a move, one-sided consumption at a join, dropping a live
future on a returning arm, stale pins in one arm and borrowing a future.
Returning zero on the nonnegative arm after polling the moved future
gives a confirmed counterexample at one and prevents commit.

A local move transfers the original provider and its captured scalar
values. The type checker removes the source binding from the live set.
Both branches start with the same live set. Each returning arm consumes
all its futures. Two continuing arms must agree on the remaining live
bindings. A single continuing arm supplies the state after an early
return. The verifier also compares the surviving capture maps. Named
replay works backwards from polls through moves to the originating
calls. The scheduling walk checks both arms including their conditions.
The native compiler keeps each move and poll inside its original arm.

After a cold restart the O0 Linux consumer checks both paths at the
I64 limits, negative one, zero and one. A pre-cancelled task drops its
captured future and cleanup guard before its peer observes completion.
The [hosted completion test](draft/build/server/tests/completion_wait_e2e.py)
passes a moved producer and an observer borrowing a live control to the
existing `ComputationI64` parameters of the cancellable pair executor.
The nine assumed boundaries remain explicit.

[ADR-053](draft/adr/053-threads-coroutines-and-local-storage.md)
defines the cold return of an async callable. The native witness passes
that value through a synchronous Rust factory and a typed Rust consumer.
The unified edition has no general signature binding a future parameter
to its exact provider, effects, captures and result contract. MCP rejects
both `ComputationI64` and `Computation<I64>` in those parameter and
synchronous factory result positions. The former is a hosted runtime
spelling and the latter encodes an inferred local in the typed AST.
Escaping borrows, loop-carried futures and selection between different
live providers at a join remain unsupported. Task handles and stackful
activation retain their existing hosted scope and executor constraints.
These tests do not prove scheduler progress, runtime memory ordering,
primitive implementations or compiler correspondence. Native builds
remain `unchecked`.

### Executable future signatures and interface declarations (005, 018)

The [signature test](draft/build/server/tests/unified_computation_signatures_e2e.py)
runs against the same conformance binary. Its successful VersionHash is
`36f5904c6154b99c5952a304b9bb2e8372277897ebc4606456d1d368b32ec7e2`.
The provider, guarded caller and forwarding caller all have signature
`async (value: I64) -> I64` with FunctionSignatureHash
`311fcc98b1ff1b28465be73ca804ed18f690af1d4dcf5a5a9ee76bfaab8180e0`.
Only the provider requires a nonnegative argument. The guard proves
that domain before constructing and moving the cold value. Negative
inputs take the other branch. The forwarding caller can therefore
promise identity on all I64 values. Six procedures verify with
inhabited domains and two exact call edges. After restart the test
checks interface, implementation, signature and contract pins and
executes both I64 limits through the native O0 library.

An unguarded poll fails the provider precondition at negative one.
Binding the same forwarding implementation to a public guarantee of
a different result fails at zero. Both have confirmed source witnesses
and both commits fail. Seven incompatible interface bindings fail,
including changes to parameter type, result type and suspension kind.
Four additional controls cover the required contract, argument type,
borrow and use after move.

[ADR-033](draft/adr/033-function-signature-storage.md) preserves
declaration text and its identity. An unbound interface can record
opaque type names. The [executable signature check](draft/src/library/signature.rs)
runs for unified source and recovered function rows. The scratch
declarations remain unbound. In particular, signature equality alone
cannot establish the provider's input domain or result guarantee.

A general future value crossing a signature boundary still needs an
adopted representation for the provider and its contract, capture
ownership and lifetime, and the effects of activation and cleanup.
[ADR-053](draft/adr/053-threads-coroutines-and-local-storage.md)
defines the async call and first poll. It gives no such general value
signature or synchronous factory result rule.
[ADR-052](draft/adr/052-ownership-and-memory-model.md) requires the
loan to remain valid across every supported path, and
[ADR-070](draft/adr/070-scheduling-effect-contracts.md) gives an
unknown invocation no usable bound. The scalar result contract cannot
justify an arbitrary future supplied by another caller. No public
effect mask or runtime trust follows from these checks.

### Hosted callback activation after an affine move (005, 018)

The [hosted resolver](draft/src/server/native/submitted.rs) follows the
selected named async I64 provider through immutable local transfers.
It records a separate instance for each construction, including repeated
calls with identical pins. An executor slot consumes the instance. A
move invalidates the source, and a later use after an `if` needs ownership
on both paths. The resolver checks the literal forwarding callback on
activation against the selected implementation. A prior cancellation
request gives no exemption. [Native lowering](draft/src/server/native.rs)
also checks the selected cleanup chain once exact owners are available.

Run [the submission test](draft/build/server/tests/affine_submission_e2e.py)
from `draft/build/server` with
`PYTHONPATH=.:tests python tests/affine_submission_e2e.py target/debug/llmlang-server --evidence /tmp/submission.json`.
The [scheduling suite](draft/build/server/tests/blocking_offload_target.py)
also exercises a moved callback whose owned local invokes a blocking
cleanup. That refusal occurs at build time. Authoring lacks the final
cleanup owner map.

The ordinary MCP run rejected 25 edits without advancing the workspace,
including a rebinding to a transitive thread join, duplicate moves, a
borrow, a wrapped callback and opaque invocations in both coroutine
kinds. It exercised all nine hosted operations with computation slots.
The Linux x86-64 program ran before and after a file-store restart,
including pre-cancellation of a moved task and normal execution of a
different moved task. The hosted Linux i686 request failed with
`UnsupportedProfile`. Application snapshot
`b9237f9f89e16646a90a832f4bbd799130f452b57e0430ba8b117617717df8b4`
used runtime snapshot
`f9b181725b7357f3c1f4ce07ece43eaddb1b3b4c9755b0314a45002dff2ac3fb`
in this run. The cancellable pair runtime digest was
`sha256:919755daed894f21a4605fb55d06e2de9d6e2ea858b4abad372a342e7a460621`.
All seven assumed primitive boundaries matched after
restart, including the cancellable pair's call compatibility obligation
`0fe1c29f680fbf5191f4272e8b021d75637352ffd018fd0117c0b1c758f7b1b2`
and verification context
`546213c3a68099f0b6c6642b813a04fe4eeb99bf74fea6195d708207524b6d4a`.
The report has no behavioral checks. Native status is `unchecked`.
The hosted foreign cleanup observer still uses the existing assumed
boundary. A named C import cannot prove an activated callback safe.
Indirect callable and C pointer invocations without exclusion evidence
fail on inline coroutine paths. The exact generic forwarding body
defers the callback check to the concrete activation.

This scope uses only existing hosted `ComputationI64` slots. General
capture lifetimes, arbitrary callback expressions, loop ownership,
selection between different surviving providers and complete primitive
effect summaries remain open. The owner decision for an escaping future
is how a signature binds the exact activation provider and its input and
outcome contracts, owns or borrows each capture through settlement and
bounds activation and cancellation cleanup. No general factory signature,
public scheduling mask, new executor policy or platform authority is added.

### Counted async work and selected activation paths (005, 018)

Following the hosted move checkpoint at
`93468afee1e284854d55eb5dd760fc4e56c248b5`, ordinary scalar async bodies
can construct, move and explicitly await a fresh pinned computation on
each trip. The existing `.await` syntax polls a cold computation. It
does not claim a submitted task result or replace ADR-053's explicit
`WaitFor` operation on result sources. The stored typed AST retains
its measured loop. Validation
compares live owners on continuing branches, backedges, break and
continue against the corresponding join or loop entry. An early return
must settle its own outstanding work. A poll in a guard is refused.
The scheduling graph, proof and native projection use the same exact
expansion with fresh bindings per trip. They validate the original
measure and the expanded body. A final break guard still evaluates
even when there is no next trip.

The projection handles one top-level zero-based U32 counter with a
literal exclusive bound in 1..=8, an initial unit increment in the body
and optionally a leading continue guard or a trailing break guard.
This is a projection budget. It never truncates execution. Dynamic or
nested loops, mixed guards, reading a path-dependent counter after
break and transferring different owners around a backedge remain
outside this projection. The hosted submission check conservatively
refuses consuming an outer cold local inside repeated code or capturing
it through a closure. Fresh inner jobs can transfer on separate exiting
and continuing arms. A cold construction does not activate its body.
Polling a pinned or named body and submitting a known named job follow
the selected implementation and its inline callees for thread blocking.
The exact callback forwarder retains its concrete activation check.
Implicit disposal uses the owner map at native build. The scheduling
test follows a private awaited implementation through named discard,
selected disposal and a helper to `builtin::thread_join_i64` and refuses
the build. Earlier authoring lacks that disposal map. Foreign boundaries
retain their existing assumptions. This adds no general future signature,
capture lifetime or cancellation policy. The escaping-provider decision
above remains open.

From `draft/build/server`, build the locked server with
`--features unified-conformance` and run each command against that binary.

```sh
PYTHONPATH=.:tests python tests/unified_affine_loop_e2e.py target/debug/llmlang-server --evidence /tmp/loops.json
PYTHONPATH=.:tests python tests/affine_submission_e2e.py target/debug/llmlang-server --evidence /tmp/submission.json
```

File and SQLite matched after restart on version
`1785e1d534f0b20d7a7338113c3d242ee5576267961fad36a65a02d231bd0096`,
the six implementation rows, full proof report and both build input
sets. Boogie source
`87c6229e6cf4165590e8213059a30da24d221366d33933e222d51de70fad2ab9`
verified six bodies and six refinements with four pinned call edges.
Reducing the bound to one confirmed a source postcondition failure
(input 1, result 0) and blocked commit. Each store refused 14 body
mutations without changing the revision, plus stale version, caller,
provider and target build requests. Linux x86_64 O0 and O3 generated
source SHA-256
`62d864f1ae4a6dc72a7d91725ae7ab26f04da21fc9443eb64d25e3789dc09ae9`
ran with signed extremes, checked overflow, cancellation before polling,
peer completion wait and spent-control rejection. Native observations
are `unchecked`.

The separate hosted submission application
`4bad4b2d71beb9337861ba8c7573709f6e5197dfccc3bef29a5964588c418ca2`
matched on both stores with 28 refusals each and seven assumed primitive
boundaries. Its cancellable pair runtime digest was
`sha256:fc76b9feecc9eff348979e304f8bad14c7cf9f04d3fb4cdf85ea5b797a3b4f03`,
call obligation
`9a404f985125039b8bc8d415b892315e5d3637c31867b9241f48dc0d8c2803a2`
and verification context
`546213c3a68099f0b6c6642b813a04fe4eeb99bf74fea6195d708207524b6d4a`.
This report records assumptions only. Native execution is `unchecked`.

### Dynamic trips and cleanup before publication (005, 018)

The descendant of `b2b1f89ab6f898cfc0bfeae74c8d6c7235f01a09`
checks hosted cold task ownership on dynamic `for`, `while` and nested
loops. Each instance has a fixed selected provider. Every continuing
backedge, including explicit continue, must restore the availability
of every outer instance. Fresh locals belong to one iteration.
Break contributes its remaining owners to the loop exit, alongside
the possible zero-trip path. Return contributes no successor. A later
transfer requires availability on every reaching path, including
match alternatives and failed guards. Dropping unsubmitted cold work
does not invoke its body. Submission tracks both named jobs and concrete
callbacks even in exiting arms. The hosted checker refuses labelled
cold exits, implicit closure captures and replacement of a carried task
with a different instance. It does not infer a general future signature.

The ordinary MCP candidate graph now supplies cleanup owner attribution
before deriving call obligations. Verification and commit replay the same
membership check, independently of the call projection cache. Native
build checks the selected target again. A selected cleanup must satisfy
the existing exact owner, signature and contract rules. The thread-block
walk follows its implementation, nested records and inline helpers.
It includes direct record initializers, exact returned records discarded
or stored after a poll, including block, if and match results, and
by-value record parameters. A use of the
owner alone cannot discharge cleanup. Straight-line return and move
chains can transfer it out. Earlier exits and suspension before transfer
retain the cleanup check because cancellation can destroy the frame.
More complex transfers conservatively require safe disposal. This does
not classify arbitrary aggregate expressions or add public effect masks,
a new result claim, capture policy or scheduler. The hosted runtime and
foreign boundaries retain their existing authority.

The scalar proof projection also accepts nested counted loops and a
dynamic U32 limit immediately guarded by `if limit > K { return value; }`
before zero initialization. The measured AST independently checks the
unit stride and stability of the limit. Trip n executes only under
`limit >= n`, including the zero-trip case. The counter after normal
completion equals the limit. Reading a path-dependent counter after a
break is refused. Limits above eight and more than sixteen total
expanded trips are refused without truncation. General unguarded scalar
loops still need inductive value and error invariants. Hosted range
iteration does not supply a typed scalar iterator proof. The hosted
ownership check does not depend on finite expansion.

Focused reproduction from `draft/build/server` uses the locked
`unified-conformance` server and the following public MCP scripts.

```sh
for case in unified_affine_loop affine_submission affine_cleanup
do
  PYTHONPATH=.:tests python "tests/${case}_e2e.py" target/debug/llmlang-server --evidence "/tmp/${case}.json"
done
```

File and SQLite agreed on the typed version
`117a112a509913c30408614806b7aefd44b1196e0ea57dfe96f34b01e5178991`,
stored rows, proof and O0/O3 build inputs. Boogie source
`2c34c5cbf38e68ef278dbfd280e2b9673c5085f47f87e57d83f988c82e2c1f6d`
verified eight bodies and eight refinements with six pinned edges.
The nested caller was
`24eb330d2e4f1dd237af76c3a4a2a1b5a160de243bfda66a6f09d340e3c65235`.
Changing its exit comparison from greater to greater-or-equal produced
a confirmed source failure at limit 1 and value 1, returning 0. Shortening
the literal loop also returned 0 for value 1. Both failed commit.
Each store rejected twenty invalid bodies and seven stale requests
covering version, caller, provider, target, rustc, capability graph
and generated source. The run used rustc 1.85.1 (4eb161250),
Boogie 3.5.5.0 executable SHA-256
`f12bb65978acce5285020d3bfa1d187a3818a84cdfc76b104d658cbb866ceea9`,
Z3 4.13.3
`1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c`
and generated source
`0e3603407a1bc6ec086a3f458a405e7e163b0b1b31366f44e750bc82665b0fc9`.

The hosted submission application
`20abcd5bce65789b5ecf2a201c1769fbdd634d8895d99933f9acf7bade5fd4ac`
had 38 refusals and seven assumptions per store. Cleanup application
`5f33c464925db02238696b6de5b7d2a8737bead9ef515763e91bac51a55396f6`
had 22 refusals and eleven assumptions, including cancellable pair
call obligation
`f0d6c3f79aa7807175a9c27a832fb330ec4898d29664bd2513f16357d0be61bd`
in context
`8e50366a1dd8735b19cd91bad6ed07d813c88b00452a91529a709992f5461d51`.
Both used cancellable pair runtime digest
`sha256:9544b61ec16ee67c9ba420c8531090ae48799ae0f440a64ad2a143b3f514e9a0`.
The reports record assumptions only. Linux x86_64 O0/O3 executions,
including cancellation during nested work, peer completion observation
and stale requests, are `unchecked`. They do not prove cleanup counts.

### Settling work on loop exits and the induction boundary (005, 018)

The descendant of `26ebddf1ffee63df0540fcd55f2aa30a7037497c`
admits a conditional arm that moves and explicitly polls an already
constructed computation before a break or continue. The other arm can
take the same instance independently. In the exact expansion, the
remainder of the trip follows the non-exiting arm. Only that arm reaches
later trips after a break. Both paths rejoin at the next trip after a
continue. The original live-owner check runs before expansion, including
inner and outer backedges, break, continue and return. The stored AST
keeps the loop and its measure. Previous empty guards keep their
existing projection. Multiple independent conditional exits in one trip
and path-dependent counters after break remain outside this projection.

There is no adopted way to attach an explicit scalar or affine loop
invariant to an ordinary MCP body in this profile. [ADR-018](draft/adr/018-formal-verification-backends.md)
requires declared invariants where relevant and selects native VCG with
direct SMT for that extension. The [function rule schema](draft/src/server/changes.rs)
has no loop rule. [State contracts](draft/src/library/state_contract.rs)
bind invariants to write, operation exit or transaction commit. The
[typed while node](draft/src/library/canonical_ast.rs) binds condition,
body and a termination measure identifying counter, bound and direction.
A measure alone supplies no assertion at a loop head. The private cursor
invariant in [sequence traversal](draft/src/server/sequence_proof.rs)
is specific to its traversal model. It cannot authorize a scalar async
loop. An owner decision is needed on the source and typed binding of
invariants to a loop and its entry state, the allowed frame and affine
facts, and their identity in the body and proof context. An admitted
generator must then cover initialization, every continuing edge,
normal exit, break, return, error and cancellation under exact providers.
Unguarded inner and outer loops still fail closed. There is no general
inductive loop proof or hosted cleanup certificate here.

From `draft/build/server` after building the locked server with
`--features unified-conformance`, run the focused MCP test with

```sh
PYTHONPATH=.:tests python tests/unified_affine_steps_e2e.py target/debug/llmlang-server --evidence /tmp/steps.json
```

The test uses ordinary function preconditions and postconditions over
U32 inputs. Entry returns zero within the limit. Given index below the
limit, step and its exact forwarder return index plus one, strictly
larger and within the limit. At an exit satisfying both bounds, the
result equals the limit. Each property is verified on its full declared
domain. Two **guarded** callers compose the exact providers. One carries
a saved computation across nested loops and consumes it on each return.
The other settles the same local on either a break or the continuing
path. These callers use the preceding finite projection budget.

File and SQLite produced version
`527506c43cd81f4a90fb0aa6f1baddaeffa71a360497c731701d1ed4ba20d302`
with Boogie source
`2e4691c5069ea00556cc4cffb01b9dfd1edf0211912d5bef9f20d29f42fba70b`
and nine pinned call edges. Seven body and seven public refinement
checks verified. All four expected input-domain probes found witnesses.
After restart each store restored all eighteen procedures twice with
the same tool, query, domain and provider evidence. Eleven rejected
changes left the revision unchanged. Five further changes produced
confirmed source violations and failed commit, covering initial value,
lost progress, incorrect exit, continue and break. Linux x86_64 O0/O3
witnesses exercised the composed callers and direct steps at the U32
boundary. An external Rust guard observed one drop on successful return
and one on cancellation with a pending computation before peer completion
observation. Spent controls could not be reused. Native status remains
`unchecked`. The guard is test instrumentation only.

### Scheduling at checked source calls (005, 018, ADR-070)

The [source scheduling check](draft/src/server/native/scheduling.rs)
runs in ordinary workspace verification and again during commit. It
reuses the [typed scalar computation edges](draft/src/library/graph/scheduling/computations.rs)
and the hosted resolver's selected implementations. It propagates
known and unresolved bits to a fixed point across inline calls, polls,
concrete callback activations and selected cleanup. Constructing cold
work does not invoke its provider. A submitted task or offloaded helper
has its own interval. Captures, submission, waiting and result handling
stay with the caller. The hosted projection groups calls by exact
target. Its cold list identifies unpolled targets, not a count of
individual constructions.

The response field `scheduling_projection` reports local and transitive
masks, exact pins, invocation edges and the result of each individual
`forbids` check. Unknown bits cannot establish an exclusion. A canonical
allowed mask uses ordinary set inclusion, without expanding its
complement as another list of exclusions. Every coroutine interval has
the intrinsic thread-block exclusion, including movable and pinned
stackful functions. A synchronous caller may join an OS thread. An
activated opaque callback cannot discharge the exclusion. An unused
generic forwarder retains unresolved evidence until a concrete
activation supplies its exact callback.

The projection context covers target, server digest, dependencies,
resolved providers, contracts, call obligations and effect summaries.
Replaying a changed successful projection requires fresh verification.
The published package and behavioral proof identities are unchanged.
A source summary describes the modeled calls only. Hosted adapters
retain unresolved platform effects. There is no registered independent
OS-yield operation in this set. Worker placement changes count as task
switches. Native execution remains `unchecked`. Named foreign and
hosted boundaries retain their existing assumption gates. No stored
`scheduling_effects` rule is enabled. A language edition and repository
profile must adopt that arm before a user can publish a scheduling bound
or use one in an imported contract.

From `draft/build/server` with the locked unified-conformance binary,
the focused replay commands are

```sh
for case in affine_submission affine_cleanup unified_affine_steps unified_affine_loop
do
    PYTHONPATH=.:tests python "tests/${case}_e2e.py" target/debug/llmlang-server --evidence "/tmp/${case}.json"
done
```

File and SQLite agreed on each of the following source contexts with
the same Linux x86_64 debug server, SHA-256
`7872f155fc2bf226d105338ba0789aa8e0789b93b8d54d4706f22fc1d6e67cda`.
These observations are specific to that executable.

| Fixture | Scheduling context | After compatible provider change |
| --- | --- | --- |
| Selected callback | `921e0c88ffd01c802e020cdb7a34c0af38846a7b2a7b61400b97f9771657355a` | `cbc1302f6a45f0dcb7371e2f4afe2d0b535a28c379598ea45558d565f3ca5678` |
| Implicit cleanup | `3cab23390f3783400b9e2af7e531e8879f3aec7c3a8ae9461065b28a55a41e45` | `14085d3b3e63d44b5cc100377b412f192913eff7c1a1bede6ec6319e6987d1f3` |
| Imported caller | `07931aacd7cd3b1a43b54a48bda7972169f03c2081f3e87e6ee979be3691769f` | Original pinned snapshot |
| Guarded scalar steps | `5091eff9252f6614504a64d096e41231547e40b5f3fa515e1db1f11cc576a210` | Original pinned graph |

Each store reproduced 38 submission and 22 cleanup refusals. The
imported caller published snapshot
`84faf3ab24896ec226c918fec476f56375e033de58f05c6b8246875be7be6337`.
Its synchronous bridge inherited kernel entry and thread blocking.
Calling that bridge from an async body by name or from a suspending
body by direct pin failed with the path through the imported provider
to the thread join. An offloading coroutine inherited task wait and
switch only among known effects. The cleanup loop with a cooperative
yield inherited switch without wait. Replacing its cleanup helper
with a scalar constant removed both unresolved platform bits.
The two hosted fixtures and both guarded scalar fixtures ran after
restart at O0 and O3. The guarded steps retained their fourteen verified
procedures and four input-domain probes under Boogie 3.5.5.0 and
Z3 4.13.3. No hosted or native behavioral certificate was issued.

### Live completion workers and hosted providers (005, 018, ADR-052, ADR-053, ADR-070)

[Completion work](draft/build/server/tests/fixtures/completion_work) is a
current unified SPG publication with no package imports. It reuses the
actual `local_tasks.leaf` and `scoped_movable_join.child` bodies from
[the local executor suite](draft/build/server/tests/local_tasks_target.py).
The other exports check the ordered return decisions of `waits.observe`
and `waits.cancel_waiter` given the observed Booleans, and the affine
transfer and poll of one exact child in `consume`. These two decision
functions take event observations as inputs. No handle is represented
by a scalar. The executor still owns completion views, cancellation
and settlement.

[Ordinary MCP replay](draft/build/server/tests/unified_completion_work_e2e.py)
re-authors VersionHash
`b6dc3f5a547145c20d260246c09a3dfe641d4551a5d9a1c098a4228a06e4878f`.
A final value expression in a scalar async body now reconstructs its
typed return. A negated Boolean guard survives in named text and the
typed AST, then lowers to a single comparison with false before
proof and native generation. Signed I64 literals are range checked,
including negative error results. Both polls of the transferred or
original local resolve to implementation
`f8866d791349f7302472405c04a1148ee270212a4c6d9a8eb61d4bbb5627c48b`
under contract
`be73740db53a1408d44e3ca50ef811ce490082e414070116f573acac176b9308`.
There is one compatibility edge and two alternative activation sites.

File and SQLite independently reproduced all selected definitions and
obligations, restored the Git package into an empty service, reopened
it after restart and reused ten checked procedures. The five body and
five public refinement checks used Boogie 3.5.5.0 and Z3 4.13.3 with
source SHA-256
`ff08f961d3bd65189fad67c4747bf92bd779fc129fe352e5aedf20c247df2a77`.
Inverting the readiness guard produced a confirmed source counterexample
and refused commit. Other controls cover stale child, contract and
build pins, lost and spent work, illegal host types and changed stored
text. Linux x86_64 O0 and O3 ran all 32 observation inputs and eight
cancellation inputs. The native witness used the local executor for
pending timeout, untimed completion, ready fast and forced-yield waits,
two results, duplicate cancellation and spent controls. A Rust guard
counted one destruction before terminal observation on both normal and
cancelled paths. This observation is outside the scalar proof. Native
status remains `unchecked`.

#### Maintained concurrency roots

These are the checked-in example and the principal generated applications
in the native concurrency and MCP scheduling suites at this checkpoint.
Binding numbers below are scoped to the generated v15 `builtin` package.
[The publisher](draft/build/server/atomic_builtins.py) derives them from
the enabled operations. They are independent of the library catalog's
`builtin` binding `0.4.32`.

| Application roots | Selected dependencies |
| --- | --- |
| [Atomic publication 0011](draft/build/server/tests/fixtures/0011-atomic-publication/README.md), [thread_check and thread_summary](draft/build/server/tests/host_threads_target.py), [waits](draft/build/server/tests/completion_wait_e2e.py) | `builtin` 1.2 |
| [atomic_check](draft/build/server/tests/atomic_target.py) | `builtin` 1 |
| [local_tasks](draft/build/server/tests/local_tasks_target.py) | `builtin` 1.15427 and scoped errno 2.5.8.1.1-scoped-errno.3ba5db00a9d31f63 |
| scoped_movable_join and movable_scope_unwind | `builtin` 1.194 and explicit binding 3 respectively |
| [pinned_fiber](draft/build/server/tests/pinned_fiber_target.py) | `builtin` 1.251 and scoped errno 2.5.8.1.1-scoped-errno.f27a178845c47a54 |
| [handoff](draft/build/server/tests/stackless_handoff_target.py) | `builtin` 1.451 and scoped errno 2.5.8.1.1-scoped-errno.cb6fc218717bfc28 |
| [semaphore_case](draft/build/server/tests/local_semaphore_target.py) | `builtin` 1.8258 and [local_semaphore](draft/build/server/local_semaphore_package.py) 1.1.8258 |
| [serialized_executor](draft/build/server/tests/serialized_executor_target.py) | `builtin` 1.2 and `syscalls` 39 |
| [host_blocking, cleanup_effects and task_callback](draft/build/server/tests/blocking_offload_target.py) | `builtin` 1.6 in the scheduling suite. [Extended callback replay](draft/build/server/tests/affine_submission_e2e.py) uses 1.238 and `scheduling_client` pins `task_callback` 1 |
| blocking_offload | `builtin` 1.7 and the existing libc catalog and C archive |
| [Pinned loop controls](draft/build/server/tests/pinned_heavy_loop_target.py) including checked_loop, cancel_parked_loop, ascending_loop and phases | `builtin` 1.10 |
| [task_process](draft/build/server/tests/task_process_cases_target.py) | `builtin` 1.2 and `stdlib` 0.9.42 |

[Task 0012](examples/0012-scheduler-cancellation.md) is a proposed
queue problem. No queue implementation or progress proof is claimed.

The [hosted replay](draft/build/server/tests/completion_wait_e2e.py)
published `waits` snapshot
`479e6580e64edaeab488493cf8b6aee8e6826e9352a81b18bc0b93913ece4177`
and restored it with the original 0011 snapshot
`a7d5c06f78fa38395ca9779847e7a8b9092661fa15183cbfcbc051b5ca0092b5`.
Both require the same generated 1.2 wrappers. The selected functions
dump SHA-256 was
`35076f87c2e193460586a3aa9903c62b9b435d9bbdb092c267eb6407c83b0deb`
and the primitive runtime digest was
`sha256:a5756a08a5b8de3b39d3dbe591e8235cbad05a322119dba3b6982c12c86dbb94`.
Timestamped runtime snapshots differed between stores. Replaying the
Git copies on both stores checked exact identities, nine assumed
completion boundaries, separate submission and activation, and
five hosted refusals including direct and indirect blocking from both
coroutine kinds. Both 0011 bounded checks returned the domain
`[-1, 0, 1, 3]`. Relaxing the flag accesses admitted stale result 2
and prevented publication. The two native builds per store exercised
the worker probe and injected thread startup failure.

That earlier checkpoint also attempted all four original `waits`
bodies and the 0011 probe without unified requirements. Those attempts
remain negative controls. The thirteen Linux operations now have the
separate typed selection below. The v15 runtime and original atomic
publication are unchanged.

### Typed hosted selection for completion and atomic publication

[Stored packages](draft/build/server/tests/fixtures/hosted_typed) use
the unified profile and exact Linux x86-64 bindings. Each consumer
retains only the builtin interfaces it needs. Both select the same
builtin VersionHash.

| Package | VersionHash | Source evidence |
| --- | --- | --- |
| builtin | `5867f173c6ee16a305f895a46d3814f26fc0a9299e9e3f3a75d7510f1cba206c` | 13 registered tails with empty contracts, ASSUMPTIONS_RECORDED |
| waits | `7463df30bdebe269abfa19d0c869d1683db747f70876f0d2b011610c79522d16` | observe, producer, cancel_waiter and main, nine ASSUMED task operations |
| 0011-atomic-publication | `7c378792bc92ecdf3d701d062fe29e7fd11abb2edf852e1da05fd279a5f51c0b` | probe, PARTIALLY_VERIFIED with four ASSUMED operations |

The [typed body reader](draft/src/library/canonical_ast/hosted.rs)
checks binding IDs, shared control and completion borrows, async Unit
and timed Bool polling, control cancellation, cold I64 moves into
the cancellable pair and the nested result matches. Early return and
pair settlement require every previously bound computation to have
transferred. Scope entry and parent callbacks may borrow the local
atomic cells for their respective load and store operations. The
thread-start error arm remains observable. Only the existing provider
operations and operand profiles are covered. Arbitrary captures,
escaping computations, extra schedules and foreign thread authority
remain outside this selection.

Named replay reconstructs the typed body. The compiler and atomic
model use syntax generated from checked nodes. Registration commits
the signature and the operation model. The server compares that model
against the existing provider, checks the exact binding, target and
contract, and records the runtime digest separately. The task driver
has known mask 16 and three submitted workers. Worker masks are 6,
2 and 6 in the order above, with kernel entry and thread switch
unclassified. The task checks do not prove eventual progress or a
specific interleaving. Linux hosted authority is still pending.

[Ordinary MCP checks](draft/build/server/tests/unified_hosted_e2e.py)
compare all eighteen body hashes and stored definitions, restore
independent Git checkouts in File and SQLite, and recheck selected
boundaries on reopen. This checkpoint recorded primitive runtime
`sha256:eed6cea956f188813e521867d5dd5ef90db380af5c9152f258544b909e9eecab`.
Rebinding the local producer changes the submitted implementation
and scheduling context even with an unchanged driver. The tests
reject substituting the other registered timed wait under an
identical signature, a changed stored producer literal, and stale
build versions. Independent runs have distinct run IDs.
The bounded ADR-052 body and public refinement
checks admit exactly `[-1, 0, 1, 3]`. Relaxed flag accesses expose 2
and fail commit. Native execution is **unchecked**. Each store runs
the completion executable, 64 ordinary probe calls and one injected
thread-start failure per optimization level at O0 and O3.

Run the three focused checks from `draft/build/server` with the locked
unified-conformance server.

```sh
PYTHONPATH=.:tests python tests/unified_completion_work_e2e.py target/debug/llmlang-server --evidence /tmp/work.json
PYTHONPATH=.:tests python tests/completion_wait_e2e.py target/debug/llmlang-server --evidence /tmp/waits.json
PYTHONPATH=.:tests python tests/unified_hosted_e2e.py target/debug/llmlang-server --evidence /tmp/hosted.json
```

### Completion contracts on the selected hosted task operations

The [MCP source examples](draft/build/server/tests/unified_completion_contracts_e2e.py)
author two fresh packages against the unchanged builtin selection above.
They store and restore the published SPG through independent Git checkouts.
The original 18 bodies and their roots remain available. The following
VersionHashes identify the examples with result-only postconditions.

| Package | VersionHash | Body, public and call checks per store |
| --- | --- | --- |
| waits | `33d62baf972a44918639eb2c661ec1b2b98d3fb43da03ae713aab33bd516c32a` | 17 |
| wait_results | `a1504fe4c60233daf6cafc30e7096f63d15ec58df905247ce5e3e835674da9df` | 26 |

Both report PARTIALLY_VERIFIED. The [completion checker](draft/src/server/completion.rs)
uses the existing scalar contract language over all normal returns of
the typed task and pair bodies. It admits arbitrary monotone peer progress
between observations. A failed observation can time out without settling
the peer. Terminal publication persists and wins over an expired deadline.
The runtime checks the waiter for cancellation before and after a wait.
Cancellation of that waiter has no normal return value. A request to
cancel another task does not establish terminal publication.

| Ordinary example | Admitted result bound | Interpretation |
| --- | --- | --- |
| require_ready | −1, 0, 1 | No view, observed pending, or observed terminal. A second zero-time wait after terminal cannot time out. |
| require_completed | −1, 1 | No view or a normal continuation after acquisition, including a cancelled peer. |
| require_ok | −1, 0, 1 | Runner unavailable, settled mismatch, or matched both successful values. |
| cancelled | −1, 0 | To match both values each worker would have to observe the other terminal before its own return. |
| unavailable | −1 | Identical controls cannot admit a pair. |
| impossible | −1, 0 | The selected producer can return 19, never the required 18. |

These are source functions. The checker recognizes operations and binding
IDs independently of example names. To rule out cyclic terminal
dependencies it computes a second return bound with terminal observations
excluded and follows each borrowed control through moves into the runner.
The pair runner owns settlement and the two outcomes. Outer None denotes
non-admission. Inner None denotes cancellation. A completion view gives
no right to take a result. No separate task error union, result-taking
WaitFor, group wait or escaping Future is introduced. The selected providers
have no such result or ownership surface. Thread start errors remain on
the separate scoped thread path tested above.

The job binds the worker implementation and interface, provider assumptions,
runtime digest, Linux target and exact call obligations. Reopening both
stores reuses 43 checked receipts per store. Rebinding the producer to
return 18 violates its retained contract. The unchanged impossible driver
then loses its proof. A possible match without a confirmed schedule is
UNSUPPORTED. Concrete discrepancies on fixed source paths are REJECTED.
The negative tests include a valid body whose public contract promises
success on non-admission. Verification and commit both refuse it.

The nine primitive boundaries remain ASSUMED, including cancellation
checkpoints and publication after cleanup. The submitted workers retain
known scheduling masks 2 or 6 and forbid thread blocking. The synchronous
pair driver has mask 16. Kernel entry and thread switch remain unclassified.
There is no progress guarantee or new Linux hosted authority. Native Linux
x86-64 observations are **unchecked**. O0 and O3 run the executable and
four library witnesses in each store. The native cancellation, deadline,
waker, result retention and drop checks exercise the runtime separately.

The focused run used rustc 1.85.1 (4eb161250) and the locked
unified-conformance debug server with local executable SHA-256
`9177a467670fa68cc7d66b927f958a213e08c87ae137564e73edf9dbb46cc0f7`.
This is run evidence only. The cache uses the digest of the executing
server. The proof tests also change the worker and server identities
and replace a well-encoded receipt with an incorrect result bound.

From `draft/build/server` with the same locked build, run

```sh
PYTHONPATH=.:tests python tests/unified_completion_contracts_e2e.py target/debug/llmlang-server --evidence /tmp/completion-contracts.json
```

### Implementation evidence for the nine hosted completion boundaries

The two contracted roots above and their selected builtin remain unchanged.
All nine selected registrations are **ASSUMED**. The package reports remain
PARTIALLY_VERIFIED. No new progress, result-taking or hosted authority is
implied. The [checker](draft/src/server/completion_protocol.rs) examines the
same [embedded module](draft/src/server/native_local_tasks.rs) that
[native lowering](draft/src/server/native.rs) places in the translation unit.
It checks the [provider lowering](draft/src/server/builtin.rs) with distinct
operands in declaration order. It compares the selected Linux target,
implementation, signature, provided contract and registered model, recomputes
the primitive contract identity against the current runtime and language
components, and binds the result to the protocol.

| Selected operation | Source path and remaining assumption |
| --- | --- |
| task_cancel_new | A fresh false request cell and empty OnceCell. Control identity and single attachment depend on Rust storage and local execution. |
| task_cancel | request_admitted_task_cancel → State.request_cancel under the queue mutex. A first request may make a waiter runnable. A request during cleanup can leave the original return intact. |
| task_completion | Clones the attached view. Sharing the view keeps the queue alive without moving an outcome. |
| task_completion_is_ready | Locks queue state and reads Execution::Terminal. The release and acquire argument relies on synchronization by that same mutex. |
| task_completion_wait | wait_for_completion checks waiter cancellation before polling and after dropping the registration. A cancelled continuation depends on the dispatcher honoring pending cancellation. |
| task_completion_wait_for | CompletionWait.poll checks terminal under lock before comparing the monotonic deadline, then registers a waker. Timer delivery and cancellation of registrations remain runtime obligations. |
| task_completion_wait_yield_for | After a ready observation, yields, rechecks readiness and checks cancellation before delivery. No outcome moves to the waiter. |
| task_yield | Marks voluntary yield and self-wakes on the first poll. Dispatch and wake delivery are outside the finite model. |
| task_run_cancellable_pair_i64 | ExecutionGuard and cancellable_pair_on precede drive_pair and drive_pinned_on. Equal or attached controls fail before attachment. The successful runner returns the two stored slots together. |

**Checked source correspondence.** The projection pins 33 function and method
token streams from the immediate runtime module. It reads the Poll::Ready arm,
the two guards in CompletionWait.poll, and the checkpoints around the poll and
detach from the parsed Rust AST. A changed selected body requires review.
The observed order is frame drop, task-local clear, leave active task, context
drop, result store, then Queue.settle. State.cleanup_when_settled can defer
the exit. Queue.settle locks the state and State.commit_dispatch requires
Cleaning for terminal publication, drains the registered waiters and decrements
the outstanding count. Waiters are notified after the locked update. These
helpers are source-pinned. The extraction does not establish semantic
equivalence for Rust evaluation, cleanup, memory ordering or scheduling.

**Finite theorem.** The model begins after admission. Each live slot may
receive a request. A normal return can win before cancellation is observed.
Once cleanup begins, separate value and cancellation tracks advance through
the six ordered operations. Wakeups, observations and requests that cannot
change the outcome leave this projection unchanged. Exhaustive closure
covers 260 pair states and 516 non-stuttering transitions including one
transfer from each of four settled pairs. The [independent Z3 checks](draft/build/server/tests/completion_protocol_checks.py)
read the emitted transitions and guards. Nine negated obligations are UNSAT,
including initialization, step preservation, publication order, outcome
preservation, one-time transfer and checkpoint/readiness/deadline precedence.
Six deliberately changed relations are SAT. The model excludes elapsed-time
guarantees, exceptional exits and foreign operations. Its proof cannot
discharge the runtime assumptions.

**Replay and native observations.** The [MCP test](draft/build/server/tests/unified_completion_contracts_e2e.py)
replaces six receipts in each disposable store after clean Git restoration.
It updates envelope integrity for changed runtime, source, model, binding,
worker body and target values. Verification regenerates the six proofs,
then reuses all 43 on restart. The [native probe](draft/build/server/tests/fixtures/completion_protocol.rs)
cancels a waiter during the forced yield after readiness. The original
results survive and the cancelled frame drops once before publication.
Twelve protocol cases pass per optimization level. Two [injected faults](draft/build/server/tests/completion_protocol_faults.py)
in temporary copies publish before cleanup and check expiry before readiness.
Both are detected at O0 and O3. Linux x86-64 native execution is **unchecked**.

| Local evidence | Identity |
| --- | --- |
| Completion receipt | `llmlang.hosted-completion.v2` |
| Protocol | `llmlang.local-pair-protocol/v1` |
| Selected syntax | `af5481977ee0d272fdcc1ec36fcb1cdd04e611bb6ede4584b94204bc485d0da4` |
| Finite model | `efb55acf30a4e9f717ad9f196429c5ea4c9ae226bf4fc21e0a42bc9053036c47` |
| Runtime bundle | `sha256:eed6cea956f188813e521867d5dd5ef90db380af5c9152f258544b909e9eecab` |
| Locked debug server, rustc 1.85.1 | `sha256:d1f5f684f7725f4d7067701e40ce9b1cd30aef41973162ce0cc475f018951ec1` |
| Independent model checker | Z3 4.13.3 |

Run from `draft/build/server` with the unified-conformance binary and Z3 Python bindings.

```sh
cargo test --locked --features unified-conformance --lib -- completion_protocol completion:: concurrency_checks proof_receipts
PYTHONPATH=.:tests python tests/unified_completion_contracts_e2e.py target/debug/llmlang-server --evidence /tmp/completion-protocol.json
python tests/completion_protocol_faults.py
```

### Local grant settlement and deferred exits (012, 038, 045)

The [follow-up proof](draft/reports/implementation-074-deferred-grant.md)
checks policy-grant consumption on an isolated terminal handoff, including
service overflow, and the distinct path for an ordinary task awaiting a
matching blocking completion. The additional source projection enters the
receipt model. Both stores regenerate receipts with the earlier model hash.
All nine registrations remain **ASSUMED**. No completion of U012, U038 or
U045 follows from these local checks. Scheduling, delivery, synchronization
and actual frame destruction remain open.

The [entry and destruction checks](draft/reports/implementation-074-grant-entry.md)
extend this evidence to a stable queue snapshot, conflict-free reservation,
attachment to the current epoch and reverse task-local cleanup calls.
In the injected destructor panic case, the first panic resumed after
both drops. The slot remained Cleaning and held its grant. Recovery
from unwind and arbitrary destructor behavior remain open.

The [composed lifecycle](draft/reports/implementation-074-lifecycle.md)
checks four two-slot products over 141 ordinary and 79 heavy local
states. Under the stated ownership, non-abort and non-unwinding
premises, a terminal transfer requires completed cleanup and a live
outstanding slot. A saved exit survives deferral and redispatch.
The model gives no guarantee that a task will ever be dispatched.
All nine primitive boundaries remain **ASSUMED**.

The [queue guard checks](draft/reports/implementation-074-synchronization.md)
cover waiter replacement, detach and publication in 12 bounded orders.
They assume Rust guard lifetimes and mutex visibility. Reentrant wake
and drop probes exercise the unlocked callbacks. Actual wake delivery,
scheduler progress and unwind behavior remain open.

## Imported records, projected loans and partial initialization (005, 008, 009, 011, 012, 014, 018)

The [implementation notes](draft/adr/implementation-073-075-ast.md#imported-records-conditional-moves-and-partial-construction-005-008-009-011-012-014-018)
describe the Linux x86-64 conformance subset. All seven rows remain partial.

| Row | Additional evidence | Remaining scope |
| --- | --- | --- |
| U005 | Explicit guard, argument paths and error prefix in the semantic projection | Whole-edition node and effect coverage |
| U008 | Typed package references, disjoint places and ordered initializer checks | General aggregate, effect and control-flow shapes |
| U009 | Ordinary named MCP authoring and recovery of exact provider and parent types | Remaining frontend constructs |
| U011 | Prefix local renaming retains canonical bytes and explicit terminal returns resolve to the same call | Broader syntax normalization |
| U012 | Branch-specific moves and reborrows, simultaneous inherited invariants and error cleanup | General loan lifetimes, nonliteral and resource initialization, concurrency |
| U014 | Canonical replay, wire round trips and rejection of forged paths, guard slots and prefix lengths | Full codec coverage |
| U018 | Native O0 and O3 witnesses and historical decimal regression | Existing corpus counts unchanged |

The [package test](draft/build/server/tests/unified_record_package.py)
changes a provider's return value under the same exact prototype and empty
function contract. The caller's ImplHash and VersionHash remain stable.
The selected mutation and verification context change. The O0 and O3
consumer returns 42 before repinning and 99 after cold SQLite import.
The provider initially lacks a structure selection. Consumer authoring
refuses the unbound type and then rejects the stale provider pin after
the binding changes. Other controls cover missing type rows, incompatible
loan modes, changed contract requirements and reuse after a move.

The [parent test](draft/build/server/tests/unified_projected_parent.py)
exercises both local projected loans and imported parent writes with
file recovery. Reversing disjoint arguments violates the root invariant.
A separate impossible composition needs the root and both parent
occurrences in its conflict set. Ancestor and repeated loans fail at
authoring. Existing tests retain the declaration-order checks.

The [partial construction test](draft/build/server/tests/unified_partial_parent.py)
checks all four prefixes of a three-parent record through HTTP MCP and
cold SQLite recovery. For each O0 constructor it follows conditional
and unconditional jumps to the normal returns in the compiled object
and checks the drop relocations against the independently expected
prefix. Success transfers the whole value. O0 and O3 consumers check
returned errors and complete values. The O0 inspection excludes unwind
edges and makes no claim about optimized drop traces or general backend
correctness. The existing full-owner LLVM test checks normal destruction
in declaration order for edition 2.5.8.1.1.

Focused validation passed on Linux x86-64 with 65 library tests, 37 graph
tests, seven server tests and 11 HTTP scripts. The historical decimal
constructor retained BodyHash
`cb2c91b86ad110b2bc2a85660cee613173f6d06b8d5326adc9bc1683bf6a56c5`.
Production adoption and the combined matrix remain separate.

Run the preceding focused library, graph, server, conformance build and
eight HTTP checks from `draft/`, then add these three HTTP scripts.
The O0 partial cleanup check uses GNU objdump on the generated archive.

```sh
python3 -B build/server/tests/unified_record_package.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/unified_projected_parent.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/unified_partial_parent.py build/server/target/debug/llmlang-server
```

## Nested component loans and callable initialization (005, 008, 009, 011, 012, 014, 018)

The [typed subset and proof boundaries](draft/adr/implementation-073-075-ast.md#nested-component-loans-and-callable-initialization-005-008-009-011-012-014-018)
advance these seven partial rows in the Linux x86-64 conformance build.

| Rows | New evidence | Remaining scope |
| --- | --- | --- |
| U005, U008, U009 | Typed first-parent factory calls, ordered record fields, explicit shared and exclusive paths and a two-arm loan merge | Whole-edition coverage and general control flow |
| U011, U014 | Canonical bytes survive renaming the joined loan. Wire tests reject invalid guard roles, overlapping paths and forged initializer pins | General normalization and codec coverage |
| U012 | Disjoint moves and reborrows, state reads at the point of assignment, exact cleanup on both returns | Escaping loans, resources, arbitrary factory and destructor effects, unwinding and concurrency |
| U018 | Five pre-extension ImplHash controls, the decimal BodyHash and independent execution witnesses | Corpus counts unchanged and no general backend equivalence claim |

[Projected-loan MCP checks](draft/build/server/tests/unified_nested_loans.py)
send a shared source to two disjoint destinations and switch only one
invariant's boundary. An intermediate mismatch rejects the write policy.
The operation-exit variant proves the final equality while another rule
still checks each write. A separate imported mutation chooses either a
shared or exclusive projection at a branch merge. A bounded destination
produces a countermodel for each possible out-of-range source. Aliasing
in either arm, a moved field, a missing initializer and bad paths fail
during authoring.

[Constructor and cleanup MCP checks](draft/build/server/tests/unified_nested_cleanup.py)
use a selected factory, an enclosing cleanup operation, a nested parent
and an owned record field. They reject a missing factory, a stale factory
pin and a cleanup that violates its own invariant. Both new scripts
publish, recover via SQLite and run O0 and O3 native consumers.

The cleanup test first runs the unmodified package. It also captures
the compiler input without changing it and builds a separate instrumented
copy at each optimization level. The copy records factory entry and
each selected cleanup provider's field values before and after its
write. It leaves the constructor control flow and generated Drop glue
unchanged. The resulting traces test actual execution of the instrumented
copy. They do not identify optimized-away calls in the unmodified build.
No foreign library, approval or production tracing hook is added.

| Execution | Events in order at O0 and O3 |
| --- | --- |
| Failure before any parent | None |
| Failure after the nested parent | Factory, branch 2→12, part 1→11 |
| Failure after the parent and own field | Factory, last 3→13, branch 2→12, part 1→11 |
| Successful owner destruction after a move | Whole 4→14, branch 2→12, part 1→11, last 3→13 |

Focused validation passed with 67 library tests, 37 graph tests, seven
server tests and 13 HTTP scripts. Four literal partial constructor pins
and the cross-package copy caller retained their previous identities.
The shipped decimal constructor retained BodyHash
`cb2c91b86ad110b2bc2a85660cee613173f6d06b8d5326adc9bc1683bf6a56c5`.
The production adoption gate and combined release matrix remain separate.

Run the preceding focused checks and these scripts from `draft/`.

```sh
python3 -B build/server/tests/unified_nested_loans.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/unified_nested_cleanup.py build/server/target/debug/llmlang-server
```

## Explicit record arguments and nested failure (005, 008, 009, 011, 012, 014, 018)

All seven rows remain partial. The [implementation boundary](draft/adr/implementation-073-075-ast.md#explicit-record-arguments-and-nested-failure-005-008-009-011-012-014-018)
covers Linux x86-64 in the unified conformance build.

| Row | New evidence | Remaining scope |
| --- | --- | --- |
| U005 | Abstract move slots, exact concrete argument, typed nested failure guard | General generic and effect nodes |
| U008 | Checked unary substitution and bound parent layout, two independent failure prefixes | General calls and control flow |
| U009 | Named explicit calls through ordinary MCP authoring, publication and SQLite recovery | Broader generic syntax and candidate selection |
| U011 | Abstract binder positions and normalized record arguments survive replay | General syntax normalization |
| U012 | Inherited invariant countermodel and inner-before-outer cleanup | Arbitrary lifetime graphs and further factory or resource effects |
| U014 | AST round trips, independent BodyHash checks and forged guard refusal | Full codec coverage |
| U018 | O0 and O3 native witnesses and historical identity controls | Corpus count unchanged and no backend equivalence proof |

[Explicit specialization](draft/build/server/tests/unified_parent_specialization.py)
uses one local provider with two different record types, including a
parent that owns its own parent. Both calls use explicit concrete
arguments and have distinct verification contexts. The verifier rejects
a negative grandparent field. Authoring refuses missing, excess,
unresolved or mismatched types, an operation on an unconstrained binder
and a contract outside the rule-free profile. ADR-054 leaves structure
template declaration and instantiation rules open. The structure operation
rejects undeclared template metadata. No template-level invariant or
specialized structure identity is claimed.

[Nested initialization](draft/build/server/tests/unified_nested_failure.py)
tests both Bool values at both guards after recovery. Inner error 17
takes precedence over outer error 11. Unmodified artifacts return the
expected errors or complete field values. Separate instrumented copies
at both optimization levels observe these cleanup orders after factory
entry.

| Return | Cleanup sequence |
| --- | --- |
| Inner error | Part, prior sibling |
| Outer error after successful inner initialization | Branch, part, prior sibling |
| Complete owner after success | Whole, prior sibling, branch, part |

A wrong guard, missing propagation, swapped prefix locals, mismatched
argument count and stale provider are refused. The generic declaration
remains private in the native artifact. The test checks that its name
is absent from the exported symbols.

Focused validation passed with 68 library tests, 37 graph tests, eight
server tests and 15 HTTP scripts. The historical decimal constructor
retained BodyHash
`cb2c91b86ad110b2bc2a85660cee613173f6d06b8d5326adc9bc1683bf6a56c5`.
The production adoption gate and combined release matrix remain open.

Run the preceding focused checks from `draft/`, adding
`checks_native_builtin_access_at_import_and_build` to the server test
filters, then run these scripts.

```sh
python3 -B build/server/tests/unified_parent_specialization.py build/server/target/debug/llmlang-server
python3 -B build/server/tests/unified_nested_failure.py build/server/target/debug/llmlang-server
```

## Bootstrap byte vector comparison (018)

The private helper `987d54e8780cd92bda863e5242f2c2f41a9ceb6a8b067a516002976794a8dc0c`
is reachable directly from `bootstrap_spg_framing.main`. It borrows
`directory` as a complete byte slice, clones it into an owned vector,
appends the contents of `suffix` under an exclusive borrow of that
vector, then returns the vector. Both ordinary stdlib calls use `T = U8`.

The [historical check](draft/src/server/bootstrap_path.rs) validates
the complete emitted Rust function, two incoming calls and both
outgoing obligations using stdlib 0.9.42 on Linux x86-64. The
[callable reader](draft/src/server/callable_source.rs) starts with the
stored source and the [resolved dependency](draft/src/server/bootstrap_calls.rs).
The two paths independently obtain BodyHash
`348af19351d9cf143732446229531a80728a3571288b8ef7c953972f5f14d534`.
The [typed signature](draft/src/library/canonical_ast/package_call.rs)
records concrete arguments and roles. Each requirement retains the
original generic signature hash. Selected versions and implementations
stay outside caller identity.

The controls reject a partial slice, a missing borrow, an immutable
receiver, a changed binding or contract and an attempted scalar
substitution. Renaming the local preserves BodyHash. Changing which
parameter is cloned changes BodyHash. Unified package admission and
scalar lowering still reject the specialization. This comparison
supplies no new proof about allocator behavior or generic provider
implementations.

### Complete byte strings and repeated appends

The [byte string rule](draft/adr/implementation-073-075-ast.md#byte-vector-calls-in-the-bootstrap-comparison-009-012-018)
accepts a whole U8 literal as a shared input to either call.
`full_literal_inputs_preserve_bytes_and_every_append_site` checks the
empty sequence, all 256 byte values, zeroes, escaped and raw forms,
line continuation and a complete shared view. Controls reject bounded
ranges, mutable views, changed types, invalid lengths and non-byte
literals. Swapping two same-typed inputs, omitting or repeating an
append, or changing one byte changes the caller hash. The historical
comparison rejects each altered emission even when the edge set agrees.

| Reachable private helper in bootstrap_spg_framing | Literal lengths in bytes | BodyHash from both readers |
| --- | --- | --- |
| [Content material](draft/src/server/bootstrap_path.rs) `2746b7f7ab91c46b0a6514a5f98111844ca5bfc2fe04259bfdbf20932e7291bc` | 34, 8, 2 | `8f948f5a36f751ca308de597fe10a099518cd11189ae01645269e1c76eb5a02e` |
| [Historical profile matcher](draft/src/server/bootstrap_profile.rs) `3c7d8a242c587b1f459453af53ba31654cf4b4e4831f6639eb3ea019d4b92f1d` | 96, 320 | `8db1894597ab92c895d80ac4c2d43d615e4a1d151e5f07a905a77d7c57d2568b` |

The content helper is reachable through `4ed2e20c` and appends four
times after cloning the prefix. The entry point calls the profile
matcher directly. It appends twice and reads the cloned vector after
checking the cursor. The comparison keeps the historical profile bytes
intact. Reading a vector parameter or replacing the clone fails.
The [comparison](draft/src/server/framing_projection.rs) checks both
hashes against fixed values independently computed from the two bodies.

At `cd1e5913`, 21 first diagnostics concerned an unnamed `to_vec` input
and one concerned an unnamed `extend_from_slice` input. The first
[full inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
rerun after adding byte strings raised the match count from 507 to
508. The guarded read raised it to 509 at `13f213b6`. Of those
22 rows, 20 still failed at that revision. The full strict gate
reported 175 gaps, including 85 bootstrap bodies.

## Direct calls with borrowed bytes (018)

The [linked reader](draft/src/server/callable_source/borrowed.rs)
resolves the exact implementation in the caller's own package.
The [reference](draft/src/server/bootstrap_direct.rs) independently
checks the entry path, portable target, implementation identity,
signature, contract and incoming and outgoing obligations. The
[typed call](draft/src/library/canonical_ast/direct_call.rs) keeps
both shared roles. Its scalar alternative preserves the old encoding.
The following hashes agree between the historical Rust projection,
the candidate reader and an independent encoding of the five bodies.

| Private caller | Ordered direct calls | BodyHash |
| --- | --- | --- |
| `af32827c` | `6a0fa31e` after cloning the 112-byte prefix and appending the signature | `4623aab417870d894a0707d148c69294ec66a1139d1af5ff4c53031422b11e0a` |
| `78367bcb` | `2746b7f7` produces an owned vector, then `6a0fa31e` borrows it | `53ab3d27bcd8fd412b8b9857aa671f1fb93eed1f511ad1fe5c20f0497362c86b` |
| `80565129` | `5dad9395` scans the quote before the bounded byte comparison | `f1edac8ed5bd1bf12abea6d23a41c6ebf6d4682a9f638f65f410b11735063cfb` |
| `8b99b6db` | Three conditional `5dad9395` sites try plus, minus and multiplication in order | `aa3aa53a9d4c7bd7d56bc90d8f9607c43d3148308adc4a6fb9ec2b0143335c65` |
| `a1109f16` | Three `5dad9395` scans, `8b99b6db`, then five more scans through the final empty token | `2635bdd106da5b73f0c18f7d7dab11e250cebba864e8266460211fec15de59c5` |

Swapping two shared inputs or selecting another same-typed callee
changes BodyHash. The tests reject missing or changed requirements,
wrong roles, a bare owner, partial or mutable views, and incorrect
lengths. The [compiler comparison](draft/src/server/bootstrap_tokens.rs)
checks short-circuit order, cursor updates, boundaries, repeated calls
and the distinction between a computed operator and a constant token.
The scalar converter and unified admission still reject these forms.

At `786f98eb` the inventory gained five matches and reported no
candidate-only hashes. Of 25 previous first failures on non-scalar
signatures, 17 still stopped there. Two more reached conditional byte
views (`407de300`, `dbde2abe`) and one reached integer conversion
(`cf609c00`). The other 686 rows were unchanged. Of the 80 bootstrap gaps
at that revision, 48 belonged to framing, 28 to the Rust compiler and
four to scalar stdio. The strict check rejected 170 unconfirmed bodies.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- direct_call:: package_call::tests
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- --nocapture bootstrap_calls:: bootstrap_path:: bootstrap_profile:: bootstrap_direct:: bootstrap_tokens:: framing_projection:: every_shipped_row_has_an_explicit_equivalence_classification
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

## Conditional byte delimiters (018)

The [linked reader](draft/src/server/callable_source/borrowed.rs) uses the
existing value-position `if` and `temp_let` for a choice between two
whole immutable U8 views. The temporary remains inside the counted loop,
so the current counter chooses each delimiter before the scanner call.
The [independent Rust comparison](draft/src/server/bootstrap_delimiters.rs)
checks both exact portable callers from the existing entry, the stored
contract obligations, the call and cursor order and the result writes.
A distinct encoding of the expected AST gives these same BodyHashes.

| Private caller | Direct call sites in the body | Shared delimiter arms | BodyHash |
| --- | --- | --- | --- |
| `dbde2abe` | 11 scanner sites with one distinct callee | `<`, `{` | `73838ffaa0ee83adb4d4775e273ee5d5b9c840cf88e2de35ed755b62c1035a94` |
| `407de300` | 22 sites for the scanner, quoted-hash matcher and operator reader | `,`, `)` | `1ec27f59f18c0186b85f55ceec5b292e00b95b2b3ed1f39f46f77ce493c2570f` |

Changing bytes, swapping branches, dropping or reordering scans, changing
the counter or moving a result write changes the body or fails comparison.
Partial and mutable views, a different element type, incorrect byte lengths,
a suffixed I64 write index and different exact requirements fail closed.
Equivalent escapes preserve BodyHash. The unified admission controls reject
the literal-view join even in a body without a borrowed direct call.

The historical package was exercised through the MCP authoring and native
Linux x86-64 build path in a temporary workspace. Six observations each for
16 cases checked acceptance and all five result bytes. The cases included
distinct implementation and contract inputs with a swapped-pins rejection,
both delimiter positions, too-short or too-long result slices, repeated
writes to the same result storage, and retained writes on late failure.

The [regenerated inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
at `bdf3665d` changed only these two rows and had no candidate-only hashes.
It confirmed 516 of 684 bodies. The strict gate rejected 168 bodies, including
78 bootstrap bodies (26 compiler, 48 framing, four scalar stdio). Ten
declarations still require separate ABI evidence.

At that revision the two immediate callers `3f6971a5` and `64e3911b` failed on
array repeats with converted initializers. The next scanner consumer
`cf609c00` also requires integer conversions and shifts with checked
bounds and byte-order evidence. The reachable source
emitter `bcf4453a` has conditional byte views alongside larger emission,
vector operations and additional call signatures. These require separate
comparisons.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- delimiter_calls_keep_branch_order_cursor_and_result_writes every_shipped_row_has_an_explicit_equivalence_classification
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

## Generic checked arithmetic comparison (018)

The [portable stdlib comparison](draft/src/server/fixed_integer_comparison.rs)
walks the three published checked arithmetic bindings. Each body has
one type variable, reads a shared `FixedInteger<T>` receiver and takes
the other operand by value. The historical Rust wrapper maps an
arithmetic failure to `None`. The canonical comparison preserves the
receiver role, binary operand order and the same overflow boundary.
The [independent encoder](draft/build/server/tests/fixed_integer_reference.py)
reproduces one BodyHash for each generic body. The earlier
[concrete-specialization witness](draft/build/server/tests/generic_checked_arithmetic.py)
covers the eight fixed-width integer types separately. Generic staging
and publication still require their own admission rules.

```sh
python3 -B draft/build/server/tests/fixed_integer_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/library/Cargo.toml --lib fixed_integer_comparison_round_trips_without_function_admission
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- shipped_generic_integer_comparison_keeps_receiver_and_overflow every_shipped_row_has_an_explicit_equivalence_classification
```

## Generic vector provider comparison (018)

The [historical comparison](draft/src/server/stdlib_vector_comparison.rs)
matches the three portable `stdlib` providers under the original
package versions, generic prototypes and contracts. It checks the
complete emitted Rust and the allocation helper for `to_vec`, including
its one outgoing call obligation to the original `builtin.trap`. The
clone allocates once, clones the shared slice in order, and traps if
inserting an element into its allocation fails. The append reserves
space for the source slice before cloning its elements into the
exclusive destination. The push reserves one slot and moves its value
into the exclusive destination.

The [independent encoder](draft/build/server/tests/stdlib_vector_reference.py)
reproduces the three BodyHashes. The clone retains the exact trap
signature and required contract in its body. Source controls change
the trap invocation, the append reservation count and the push's move
to a clone. The [assembled native witness](draft/build/server/tests/unified_first_block_e2e.py)
separately exercises the active publications. The comparison uses the
archived rows and call obligation, leaving the active witness's exact
publication identities in its replay.

```sh
python3 -B draft/build/server/tests/stdlib_vector_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- shipped_generic_vector_providers_keep_moves_borrows_and_trap every_shipped_row_has_an_explicit_equivalence_classification
```

## Decimal record and owned text comparison (018)

The [historical comparison](draft/src/server/stdlib_decimal_comparison.rs)
checks the portable `stdlib.decimal_digits` and `stdlib.write_decimal`
bindings. The constructor forms twenty U8 ASCII digits in descending
place order from U64 quotients and differences. The wrapper constructs
the record from the input word and passes it by value to the suffix
writer through the original binding, alongside the exclusive destination.
Both original call obligations, the record field order and the
writer's full historical emission are checked together.

The [independent encoder](draft/build/server/tests/stdlib_decimal_reference.py)
reproduces BodyHashes
`aae3ffafa56baa2294aeba1acd30677e9b5d033cb33d5cfcf129e5e1cd4a808e`
for the constructor and
`16339058fc3a644f71d27e3d99088a657fdfb55d8f9ad6ef7134d6671ab33827`
for the wrapper. The wrapper BodyHash binds both archived implementation
and contract pairs and the archived record TypeHash. The unified
edition spells the pointer-width result `USize`. The separate
[decimal replay](draft/build/server/tests/unified_decimal_suffix_e2e.py)
checks the active publication with its own exact layout and provider
identities.

The original `stdlib.to_string` takes the suffix of its twenty-byte
initialized buffer from the archived writer's offset. It allocates
for the suffix, passes the shared slice to the archived bounded append
and transfers the resulting owner to UTF-8 conversion. The emitted
allocation helpers and both failure branches are checked, including
the identical trap dependency at both sites. The comparison checks
three outgoing obligations in addition to the two nested writer calls.
Its independent BodyHash is
`0dbf06e18b98496a17262257c29a088f358bfa612752dc846e7dba46da6428cf`.
Controls change the buffer length, slice direction and owner move.
The [assembled replay](draft/build/server/tests/unified_first_block_e2e.py)
separately checks the active publication and its repinned calls.

```sh
python3 -B draft/build/server/tests/stdlib_decimal_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- shipped_decimal_composition_keeps_archived_record_and_call_order every_shipped_row_has_an_explicit_equivalence_classification
```

## Owned UTF-8 provider comparison (018)

The [historical comparison](draft/src/server/stdlib_owned_text_comparison.rs)
checks portable `stdlib.to_owned`, `stdlib.push_str` and `stdlib.push_char`
under their archived public contracts. The copy borrows the source bytes,
allocates for their length, appends into the allocation and transfers it to
the UTF-8 conversion. The string append borrows only the suffix, takes the
destination's byte owner, reserves room and restores the destination from
the successful conversion. In both bodies, either append failure or failed
UTF-8 conversion reaches the exact archived trap. The scalar append
encodes into a four-byte local array and borrows the occupied UTF-8 region
during the exact `push_str` call.

The comparison checks the complete historical Rust functions, allocation
and text operations and all five archived call obligations. The
[independent encoder](draft/build/server/tests/stdlib_owned_text_reference.py)
reproduces the three canonical bodies using the original provider pins
and trap requirement. Negative controls change the conversion failure,
replace the owner move with a borrow or shrink the scalar buffer.
The [assembled replay](draft/build/server/tests/unified_first_block_e2e.py)
exercises the separately repinned active publication.

```sh
python3 -B draft/build/server/tests/stdlib_owned_text_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- shipped_owned_text_keeps_byte_borrows_moves_and_traps every_shipped_row_has_an_explicit_equivalence_classification
```

## Framing dependency manifest comparison (018)

The [historical comparison](draft/src/server/framing_manifest_comparison.rs)
checks the private V15 dependency manifest matcher `8d269e6f…`, its
exact signature and both stored incoming call obligations. The
emitted function checks the input length before reading the fixed
prefix or borrowing its suffix. It compares the full suffix against
the exact bytes for selectors 0, 4, 1, 2 and 3, then rejects every
other selector. The comparison projects the final literal dispatch
as ordered equality tests with immediate returns. It preserves the
source arm order and requires an unguarded final default.

The [independent encoder](draft/build/server/tests/framing_manifest_reference.py)
reproduces the full canonical body from the literal manifest bytes.
Negative controls change a version byte, a selector, the length
guard and the uniqueness of the selector arms. This comparison
covers only the archived manifest matcher and its selected callers.

## Archived field-type renderer (018)

The [field-type renderer evidence](draft/src/server/framing_type_comparison.rs)
checks the complete historical emission of `445c65fe…`, including its
two incoming and five outgoing obligations, the field descriptor and
hex validator calls, and the three selected stdlib vector operations.
The executable witness passes the original generated Rust field
encodings for the supported scalar types and lowercase constant
references. It also covers truncation, trailing bytes, a wrong tag
and uppercase bytes at every constant-reference position.

The packed-field reader `49990f8e…` returns U64 from a shared byte
slice and a Usize cursor. The canonical comparison accepts that
signature only with its exact historical implementation and contract.
Its shared operand and by-value cursor remain distinct from the
U8-indexed packed-span call. The comparison preserves the U64
shift and masks, slice bounds, tag predicates and ordered writes.
The [independent encoder](draft/build/server/tests/framing_type_reference.py)
reconstructs the body from those operations and the original pins.

The native witness exercises the archived program under Rust at
O0 and O3. The borrowed packed-field call remains comparison-only
at the unified FUNCTIONS admission gate. The tests reject changed
provider and contract pins, argument roles and operand types.
Three other readers advance to a more specific first diagnostic:
`b8c5dde5…` needs the `push_value` requirement, and
`c9fc831d…` and `dcba8f54…` need projection of their borrowed byte
operands. Their equivalence classifications remain open.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib archived_field_type_renders_literals_and_rejects_unknown_fields
```

## Framing literal renderer comparison (018)

The [comparison](draft/src/server/framing_literal_comparison.rs)
checks the complete historical emission of `af528ad2…`, one incoming
and three outgoing obligations, and the exact clone, append and push
requirements. The renderer checks wire tags, continuation bytes and
minimal payload length, and limits decoded values to the relevant
unsigned 32-bit or 16-bit width. It renders signed I32 and unsigned
U16 literals by producing decimal digits and then emitting them in
reverse order.

The [independent encoder](draft/build/server/tests/framing_literal_reference.py)
retains the payload mask and shift count, output borrows and decimal
remainder. The comparison rewrites the compound OR as a local update,
initializes the magnitude from the pure scalar binding before shifting
it for signed values, and expresses the descending loop with its zero
guard before the decrement. It binds the indexed digit before the
push; the digit array and output vector occupy separate locals.

The native witness exercises the historical renderer at O0 and O3 with
independently encoded wire values and decimal output. It checks signed
extremes, one-, two- and three-byte varint boundary values, truncated inputs and
malformed continuation, overlong, width and tag cases.

## Framing map entry comparison (018)

The [archived map-entry comparison](draft/src/server/framing_map_comparison.rs)
checks the complete emitted Rust for `c9fc831d…` and its ten incoming
and six outgoing call obligations. The original field and varint
readers validate a nonempty key and the selected string or unsigned
value. The JSON renderer reads the key's bounded shared window and
the complete prefix. The returned byte vector replaces that same
prefix only after the call has finished borrowing it. The comparison
keeps the string and unsigned branches, the omitted-number zero,
the U32 bound and the unsigned decimal call's false signedness flag.

The [independent encoder](draft/build/server/tests/framing_map_reference.py)
retains the original pins, both kinds of shared byte windows, the
assignment and ordered exits. The canonical comparison only admits
replacement by that exact JSON renderer under its archived contract
with the destination itself as the borrowed prefix. Borrowed direct
calls continue to fail unified FUNCTIONS admission. Negative controls
change the replacement destination's prefix operand, a provider or
contract pin, and the borrow role. Native Rust observations at O0
and O3 exercise both value modes, truncation, invalid text and trailing
fields.

## Archived framing collection comparison (018)

The [comparison](draft/src/server/framing_collection_comparison.rs)
isolates the two private collection renderers for the `kind` and
`trap_implementation_hash` fields and for the `sources` and `text`
fields. It checks the complete original source and emitted Rust under
the two field tables and their exact provider edges. Both renderers
bound the input at 32,768 bytes, require ordered tags and exact field
accounting, and apply the table's required, optional or repeated mode.
The trap implementation field is serialized as text.

The native witness compares complete JSON bytes at O0 and O3, including
empty or repeated collections, omitted fields, a prefix, escaped text
and malformed framing. The comparison has a private-root native
closure, separate from package entry selection and publication.

| Archived implementation | Matched BodyHash |
| --- | --- |
| `877d2650…` | `1beb645bd97487f204ea24f5da449327295100b5e14a3afdccada8bdab5e3c7d` |
| `a81e2688…` | `886ec055cf4e62eb5fc09e9beff4acc9d65946c5b7b1627c39abf72051ba8fc1` |

Three further renderers reuse the ordered scan and delegate only the
specified nested fields to exact archived implementations. The new
chain renders the clause and source fields, then their containing
records. The comparison preserves each nested kind, complete byte window,
return to the same prefix and empty-result propagation. The isolated
native fixture covers the selected 15 reachable functions, including the
previous two renderers, and rejects malformed nested fields and changed
provider pins.

| Archived implementation | Matched BodyHash |
| --- | --- |
| `0fbbeeab…` | `88440dd4594b9138a44621009355ad38bc4422fc3000a569ee07b62bdfc1efff` |
| `6ec7526b…` | `a48f96a7fd862199a919b3da7277c7ffee8f74bf2ad1dbbdfabdd1704f920f24c` |
| `e2c7a5f2…` | `c418053ba504f37320a4c2a8d4f1e04937d55de193da763ebc9aba71555ee2d7` |

The same comparison covers the archive's outcome and recorded syscall
metadata renderers. These two tables delegate the trap, command,
declaration and outcome fields to fixed nested renderers. The native
fixture checks complete JSON at O0 and O3, including the ordered nested
cases and rejection of malformed records or duplicated mode fields.
The combined private closure contains exactly 17 reachable functions.

| Archived implementation | Matched BodyHash |
| --- | --- |
| `511e67e9…` | `bb38e73ad44f34d83d96df2758c6a8e92769732ca0c339da8505892e73c1f8fe` |
| `970249af…` | `0d6b1054d9308ce4fa957fa88677a95d322edcb62074a79c68de0f2522ac0338` |

The wrapper `f899d4d0…` delegates one nested tag-10 field to
`970249af…` and emits that renderer's complete object. The comparison
checks the three branches that suppress wrapping syntax and preserves
the optional prefix. Native controls cover missing, truncated, duplicated
and malformed nested fields. The combined private closure reaches
18 functions. The wrapper's BodyHash is
`e093776a90db5146bd6ee3181e29de415e556e039998b3dc3ef3edee15c6392d`.

The assumption record `8004ea00…` delegates its tag-58 field to that
wrapper. The outer record `f3e694fc…` delegates its tag-50 field to the
assumption record. The isolated native closure reaches 20 functions.
At O0 and O3 the complete JSON matches for both records, including a
legacy implementation member. A malformed entry, a malformed legacy
member and a duplicate outer field each return an empty result.

| Archived implementation | Matched BodyHash |
| --- | --- |
| `8004ea00…` | `896d7e7aadd6c8f8fa5b0bce847a31c696f30cbceec55293816d4d61bd60b7f1` |
| `f3e694fc…` | `00ad4b8f1a9ff0b575f94b8d7246cd93cb72584a3726ea6086c0520e1b8eb1db` |

The [archived table-record renderer](draft/src/server/framing_record_comparison.rs)
`df1b3235…` preserves the complete record grammar, its mode-specific
field order and exact certificate and syscall-boundary delegates. Its
isolated native closure has 23 members. The recovered Rust body and
archived input match BodyHash
`d7d6efe085eeb9c0023ce54b41d25e677b421396b21195c2a30e81ed0a480831`.
At O0 and O3 the witness compares complete JSON, including escaped
bytes, omitted keys and delegated records. Both delegated paths return
an empty result on malformed input. Storage and graph validation
reject the comparison form.

### Archived framing stdout adapter (018)

The [stdout comparison](draft/src/server/framing_stdout_comparison.rs)
checks the complete `0f725211…` source and emitted Rust with the exact
archived `stdout`, `write_all` and private File cleanup closure. Both
paths produce BodyHash
`375bbf8e9d562f310661326f5385a5868b20c108ca9aff5707899ab54ae50a33`.
The isolated Linux fixture invokes the emitted adapter 16 times per
sink and optimization level. O0 and O3 write the complete bytes to a
regular file and return status 2 for `/dev/full` and a read-only
descriptor. All cases preserve the inherited stdout and leave the
descriptor count unchanged. The comparison form remains outside the
active graph.

### Archived framing file reader (018)

The [file reader comparison](draft/src/server/framing_read_file_comparison.rs)
checks the complete archived source and emitted Rust of `1fad70e0…`
under its original `open`, `read` and File cleanup dependencies. The
14-member closure retains the exact call obligations. The two
projections match BodyHash
`b36076e4950843cdeabed1235ac62ebac436d0ccb5906dd2f693fb80c947daee`.
The O0 and O3 witnesses each run 64 cases covering complete and partial
reads, EOF, an empty destination, and rejected paths. The checked
processes preserve the untouched suffix and surrounding bytes, and
leave the descriptor count unchanged. The interrupted-read branch
is checked against the exact source and emitted Rust and exercised by
mutation. The process witness covers non-interrupted local reads.

## Framing opaque payload comparison (018)

The [archive comparison](draft/src/server/framing_payload_comparison.rs)
checks the complete historical emission of `c1d64056…`, its one incoming
and five outgoing call obligations and all three vector requirements.
The packed wire-span reader resolves the distinct format and payload
tags under its original implementation and contract. The format must
be nonempty printable ASCII. The JSON renderer borrows that validated
format and the complete output prefix, and the returned vector replaces
the prefix once the call has returned. The payload is opaque to this
renderer.

The [independent encoder](draft/build/server/tests/framing_payload_reference.py)
keeps the three-byte stride, guarded second and third reads, four
alphabet writes, and separate padding for the last two positions. For
the x86-64 comparison, the byte lanes use U64 bit operations and convert
their bounded results to Usize only at the alphabet lookup. The
original operations on the 64-bit index type and the projected word
operations use the same widths and values. The explicit loop exit keeps
the original guard before the first byte read. Both borrowed calls
remain comparison-only at unified FUNCTIONS admission.

The native witness uses fixed Base64 examples at O0 and O3 and checks
both incomplete groups, escaped format text, truncation, trailing
bytes, and invalid formats and tags.

## Archived SIMD byte shuffle comparison (018)

The [comparison](draft/src/server/simd_dispatch_comparison.rs)
checks the published Linux x86-64 byte shuffle, the SSSE3 guard and the
two retained call obligations for the original U8 block load and
store. The historical emission must preserve both operands of
`pshufb`, the exclusive stores to the two local arrays, and the
scalar fallback's ordered scan. In the canonical projection, an
explicit counter traverses the same half-open range from 0 to 16.
Each iteration reads its selector before writing the same lane.
Bit 7 selects zero and otherwise the low four bits index the
original shared input block.

The native witness exercises all 256 selector values at each of the
sixteen positions at O0 and O3. It runs the unmodified dispatcher and
a copy whose guard enters the archived scalar arm. The observations
cover lane results for the fixed input pattern. The production
admission rules for SIMD stay in force.

## Archived SIMD multiply comparison (018)

The [comparison](draft/src/server/simd_dispatch_comparison.rs)
checks the published Linux x86-64 SSE4.1 guard, the packed
`pmulld` instruction with its two original register operands,
and both exact I32 block load and store requirements. The scalar
path sign-extends the matching lanes of both operands to I64,
multiplies them at that width, and keeps the low 32 bits of each
product in lane order. Every product fits in I64 because signed
I32 operands have magnitude at most 2³¹. The comparison records
both same-signed word casts explicitly.

The native witness compares the original dispatch and a copy
entering the scalar branch against wrapping I32 multiplication.
It checks signed boundary inputs, zeros and distinct lane values
at O0 and O3. The signed source cast reader is available in tests
for this comparison and the unified SIMD admission rules remain
in force.

## Archived SIMD horizontal sum comparison (018)

The [comparison](draft/src/server/simd_horizontal_comparison.rs)
checks the published Linux x86-64 leaf, including the SSE3 guard,
the native `haddpd` branch and the SSE2 branch that unpacks low
and high lanes before `addpd`. The historical check requires both
arithmetic operations to save the caller's SIMD control and status
register (MXCSR), load `0x1f80` for nearest-even rounding and gradual
underflow with masked exceptions, and restore the saved register.
The canonical projection preserves the original lane pairs and
the ordered walk of high words at indices 1 and 3. NaN results
become `0x7ff8000000000000`. The normalization initializes a local
vector and both branches overwrite it before use.

The executable witness checks finite sums, signed zero, subnormal
results, ties, infinities and NaN payloads at O0 and O3. It tests
the original dispatcher and a copy whose guard enters the SSE2
branch. Each observation compares the result bits and the restored
MXCSR under a nondefault caller state. This evidence covers the
archived x86-64 implementation and its tested inputs.

## Archived CRC-32C and EXTRQ (018)

The [CRC-32C comparison](draft/src/server/libm_crc32c_archive.rs)
checks the exact CRC error-detection update, SSE4.2 branch and the
32-step reflected fallback. An independent bytewise recurrence checks
4,191 input pairs per route and optimization level. The
[EXTRQ comparison](draft/src/server/libm_extrq_archive.rs)
checks operand masking, zero-width normalization, length clipping,
two-register assembly and the fallback's dynamic shifts. It checks
every pair of control bytes over six input words with an independent
wide integer oracle, for 393,216 observations per route and optimization
level. The normal native and test-forced baseline routes run at O0 and
O3. Both comparisons check the complete emitted feature runtime and
selected Linux x86-64 entries.

| Archive operation | Matched BodyHash |
| --- | --- |
| `libm.simd_crc32c_u32` | `5c4fbf28748276d0580f1efa32078e405f514bac39ba4ec5a2cd8a0aca114476` |
| `libm.simd_extrq_u64` | `0c18560b7ffed25a87c714e7ee0267137f93fa7cb2652d0ca122bcbaa5b34229` |

## Archived F16C execution paths (018)

The [F16C native comparison](draft/src/server/libm_f16c_archive.rs)
checks the complete archived square-root, narrowing and widening sources
and their emitted Rust. It authenticates the feature check, conversion
templates, baseline calls, the local rounding environment and the original
call obligations. At O0 and O3 the natural and test-forced baseline routes
agree with the independent oracle on all 65,536 binary16 inputs for each
of square root and widening, and on 190,484 chosen F32 inputs for
narrowing. A separate control checks restoration of the caller's MXCSR
for representative finite cases. The [guarded floating comparison](draft/reports/implementation-073-075-libm-guarded-float.md)
now records all three typed bodies and their rounding modes. Hardware
correspondence remains conditional.

The [rounder review](draft/reports/implementation-073-075-libm-rounder-review.md)
records the five earlier reader refusals and the guarded signed
conversion needed for the two archived rounders. An independent
raw-bit oracle checks both whole-source rounder fixtures at O0 and O3.
It covers 7,438 binary32 and 29,290 binary64 inputs per level and
distinguishes six deliberately reversed parity choices. The
[unified family replay](draft/build/server/tests/unified_libm_families_e2e.py)
also checks both rounders through ordinary publication and native emission.

## Archived F80 square-root helpers (018)

Each comparison preserves the complete archived body, all 67 ordered
restoring steps, the final rounding and the exponent band. The two
helpers use their original contract and incoming caller pins. For each
optimization level the ordinary emitted Rust agrees with x87 `fsqrt`
on 894 observations across the two normalized input bands, with integer
overflow checks enabled. Unified U128 arithmetic requires separate
admission. [Archived F80 comparison](draft/src/server/f80_sqrt_archive_comparison.rs)

| Archived implementation | Matched BodyHash |
| --- | --- |
| `46487e67…` | `59f5da838d3e731410b5bee372ec3d575a74963af45e835d47572e02356d1007` |
| `e9a75b32…` | `3bc0301206e44c62b0a217933344511e667b139a7dc39b4a822a554b58aaa9c0` |

## Archived bootstrap frame layout comparison (018)

The [historical comparison](draft/src/server/bootstrap_layout_comparison.rs)
checks the full emitted scan for `5719c493…` and the two original
call obligations. The stride result is matched once. Its success
payload supplies the byte offset and its error arm returns zero.
Both signed byte reads retain the original shared input slice.
One checks the last byte of each five-byte slot and the other
rejects a trailing byte. Counts outside 1 through 256 return zero.

The [independent encoder](draft/build/server/tests/bootstrap_layout_reference.py)
preserves these branches, the unit step and both original call pins
in the canonical body. It agrees with the named frame-layout reader
in archive comparison mode. The active named reader continues to
require the unified pins. Native witnesses at O0 and O3 cover
one-byte-short, exact and one-byte-long inputs for every supported
count, plus counts outside the allowed range.

## Archived LZ4 block comparison (018)

The [comparison](draft/src/server/framing_lz4_comparison.rs)
checks the published raw block decoder, its one direct caller and
every read and write in the native emission. The input is a shared
byte slice and the output is an exclusive byte slice of the requested
decompressed length. The decoder checks both limits, expands literal
and match lengths, reads the little-endian match distance and copies
each match byte from the current output. Reading the current output
allows repeated bytes when a match overlaps the bytes being written.

The [independent encoder](draft/build/server/tests/framing_lz4_reference.py)
retains the variable cursor advance, checked copy loops, and final
literal and exact output-length checks. The canonical projection
computes the two-byte distance in U64 before converting it to the
x86-64 index type. The native witness at O0 and O3 covers literal
and overlapping match copies, length extensions, a distance above
255, and rejection of incomplete blocks or mismatched output lengths.

## Archived guard-projector comparison (018)

The [comparison](draft/src/server/bootstrap_projector_equivalence.rs)
checks the eight-field guard dispatcher and its source rewriter.
The original dispatcher retains the length-field provider, ordered
field checks and the rewriter's five shared operands. Literal
empty platform fields are required on the archived mode-three path.
The rewriter keeps the exact metadata checks, the two ordered byte
windows, the quote and escape handling, and the clone and append
requirements.

The comparison reverses only the native call and slice adapters before
the named parser checks the complete historical functions against the
stored sources. The [independent encoder](draft/build/server/tests/bootstrap_projector_reference.py)
checks the dispatcher's BodyHash using its original provider pins.
The [native witness](draft/build/server/tests/unified_bootstrap_guard_projector_e2e.py)
compares archive and conformance builds against independently rewritten
output bytes at O0 and O3. Each File and SQLite replay checks the same
2,334 expected bytes and ten rejected inputs per optimization level.
Incorrect field sizes, guard windows or provider pins cannot satisfy
the corresponding comparison.

## Archived command-projector comparison (018)

The [comparison](draft/src/server/bootstrap_projector_equivalence.rs)
reconstructs the original call syntax in all four emitted Rust functions
and checks it against the complete archived source. The combined
dispatcher passes the full-mode flag to the multi rewriter on its frame
scan path. For selected implementation rows it delegates to the full
dispatcher, which checks the expected platform before passing only the
body to the leaf rewriter. Both retain their exact length-field reader and
clone requirement. The rewriters retain their ordered tables, quote and
escape handling, cursor ranges and clone and append requirements.

```mermaid
flowchart LR
    Combined["Combined dispatcher"] -->|"Selected implementation route"| Full["Full dispatcher"]
    Combined -->|"Frame body, metadata and full flag"| Multi["Multi rewriter"]
    Full -->|"Validated frame body"| Leaf["Leaf rewriter"]
    Combined --> Field["Length-field reader"]
    Full --> Field
```

The graph shows direct local dependencies and the data sent to each
rewriter. The same field reader is pinned on both scan paths. The
[versioned inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
records the four matches under their archived pins. The
[independent native byte oracle](draft/build/server/tests/unified_first_block_e2e.py)
compares archived and conformance artifacts for five accepted rows at O0
and O3 with File and SQLite. It checks truncated frames, mismatched
implementation and contract values, and incorrect links for each row.
The comparison tests also change routing, a direct pin and rewrite bounds
to check that those changes are rejected.

## Archived read emitter comparison (018)

The [comparison](draft/src/server/bootstrap_projector_equivalence.rs)
checks the complete archived Rust emission and the persisted body for
`085319a7…`. It retains the 41-entry grammar table, the two fallback
positions, the exact scanner pin, the decimal parser's exclusive
four-byte slice and the original clone and append requirements. The
fallback positions must agree. The emitter writes the signed fallback
as four big-endian bytes in the 24-byte LSR frame.

The archive comparison preserves `b"Usize"` as compiler input data.
Only resolved type annotations are translated. The archived
projection checks the entire body before building its typed form.
The authoring grammar continues to require the current `b"USize"`
token and active providers. The [independent LSR byte oracle](draft/build/server/tests/unified_stdlib_vector_e2e.py)
exercises seven signed fallbacks at O0 and O3. It checks each edition's
grammar against the same expected output and refuses the other
edition's spelling.

## Archived link validator comparison (018)

The [comparison](draft/src/server/bootstrap_projector_equivalence.rs)
checks the complete archive emission and stored source for
`460809f3…`. The renderer checks a 512-byte link table in hexadecimal,
then uses four ordered implementation and contract pairs when
rendering the validator source. The source grammar stores its own
`Usize` token. The archived match arm renders it as Rust `usize`.
Exact scanner, quoted-token reader, clone and append requirements
are retained.

The typed checker matches the entire validated body for either fixed
size-token spelling. The authoring grammar continues to require the
current spelling. The [independent native replay](draft/build/server/tests/unified_stdlib_vector_e2e.py)
matches 5,385 output bytes in the historical build at O0 and O3. Each
build refuses the current source spelling, truncated source, a short
link table, a non-hexadecimal link byte and a mismatched hexadecimal
identifier. The source comparison also rejects a changed link window
and replacement of the quoted-token reader.

## Detached bootstrap source rewrite comparison (018)

The [comparison](draft/src/server/bootstrap_projector_equivalence.rs)
checks the immutable row `184ee038…`. That row has no published binding
and no incoming obligations. The comparison adds its exact implementation
as a native lowering root in the test harness. The call graph of the
released entry, including its original roots and obligations, is
preserved. The row resolves only the published clone and append
requirements. The function names and identifiers in the rewrite table
are compiler input data.

The comparison checks every emitted statement and the three signature
selectors, keeping the ordered replacements and the quote and escape
handling. An independent native witness builds the archived projection at
O0 and O3. Per optimization level it checks 12 outputs and seven refusals,
covering empty input, unquoted tokens, quoted and escaped bytes, non-UTF-8
input, unterminated quotes and an unsupported signature. The
[active native replay](draft/build/server/tests/unified_first_block_e2e.py)
checks the separately authored current function against an independent
byte rewrite.

## Archived schema renderer evidence (018)

Ten archived framing functions share a bounded wire scanner and select
fields from row-specific tables. Each field entry has a tag, a value
kind and a cardinality mode. The field names and nested-renderer
targets vary by row. The [emission check](draft/src/server/framing_schema_comparison.rs)
compares every emitted statement against the stored source after
inverting only the historical call adapters and primitive type
spellings. It checks the exact stored incoming and outgoing
obligations and resolves the clone, append and push requirements in
the historical dependency catalog.

```mermaid
flowchart LR
    W["Wire bytes and output prefix"] --> S["Scan fields with the row's ordered table"]
    T["Tag, kind and cardinality table"] --> S
    T --> L["U018 typed column and name lookups"]
    S --> C["U018 typed scan and accounting checks"]
    S --> R["Render values with exact providers"]
    R --> P["U018 typed cardinality and punctuation checks"]
    R --> V["U018 typed scalar and packed-value checks"]
    R --> O["Output bytes or empty rejection"]
```

The diagram shows where the renderer's table influences the native
path. The comparison retains the table order and the separate field
and nested-renderer dependencies. Mutation checks cover a changed
input bound, cardinality and tag-order comparison. A native byte
oracle checks two representative renderers at O0 and O3 with five
expected outputs and sixteen refusals per level. It covers required
strings, optional and repeated fields, empty lists, escaped bytes,
unknown or unordered tags, malformed fields and the input-size limit.

The comparison also isolates the ordered tuple table. It checks the
original loop bound and the positional reads for tag, value kind and
cardinality. Each tuple column projects to a fixed U8 array and a
guarded lookup returning `Option<U8>`. The archived emission and stored
source produce the same typed lookup BodyHash for each of the 30
columns. The canonical evaluator checks 201 results: the three fields
of each of 47 published tuples, plus the first out-of-range index and
`U64::MAX` for each lookup. The comparison rejects a changed field
selection or a changed byte in the table.

The field names share the same guarded position. The comparison
checks that each name is a whole shared literal slice and that the
name and tuple tables have the same length. It projects name length
and byte lookups through an ordered U8 array and an offset table.
Lengths distinguish an empty name from an absent entry. Both lookup
projections agree for each of the ten archived and stored table pairs.
The evaluator checks 699 results over 47 names and 498 name bytes,
including an empty name and out-of-range positions and offsets.
Mutations check name selection and literal identity.

The scan comparison checks the exact wire-field call, the refusal
branches and the state updates in the archived renderer. It supplies
the packed result of that reader to the isolated typed step. A zero
result or a descending tag rejects the step. The step reports no
update when the loop guard stops scanning or the field is rejected.
The complete renderer's exit behavior remains part of its full source
comparison. For a length-delimited
field, the step adds the decoded length to the payload start. For a
varint field, the reader already reports the end. A matching tag
adds the full span from the old cursor, including the field header,
to the accounted byte count. The final check requires the count to
equal the input length within the 32,768-byte cap.

The archived emission and stored source agree on four typed
projections per renderer. The evaluator checks 260 results across
the ten renderers, including equal or descending tags, skipped
fields, reader rejection, mode 5, cursor exhaustion and
length and accounting boundaries. Mutations change the span charged
and the cursor advance to check the source correspondence.

The ten complete renderer bodies remain open for BodyHash comparison.
The [cardinality comparison](draft/src/server/framing_schema_comparison/cardinality.rs)
checks the original first-field and completion branches, including
the renderer's literal bare-output flag and exact name renderer.
Two typed fragments retain the order of commas, names, colons and
container delimiters. The completion fragment also records the
three defaults, an empty array, zero and the string `recorded`.
Each action occupies one nonzero four-bit symbol. An empty trace
means no punctuation, while an absent result represents refusal.
The success of rendering the name is an explicit input to the
partial model.

The two typed BodyHash values agree for each of the ten rows. The
evaluator checks 220 explicitly listed results, including required
field refusal, duplicate names, repeated scalar refusal, repeated
array and object fields, defaults and failed name rendering.
Mutation checks change the required mode and the condition for
repeated values.

The [value comparison](draft/src/server/framing_schema_comparison/values.rs)
checks the original value dispatch, the exact provider calls for
string, varint, decimal and map data, and the renderer-specific
nested calls. One typed fragment selects unsigned decimal, signed
decimal, false or true from the decoded scalar and rejects the
out-of-range U32 and Boolean values. Two further fragments observe
the accumulator and completion flag of one packed-varint byte
transition. A missing byte, exhausted shift width, overlong zero
terminator or out-of-range completed U32 rejects that transition.

The three typed BodyHash values agree for each of the ten renderers.
The evaluator checks 330 results, including the U32 boundary, the
full unsigned input to the signed decimal renderer, Boolean
limits, a continued varint and the first disallowed shift. Mutation
checks change the scalar bound and packed shift limit. The packed
projection receives one byte with its cursor, previously decoded
prefix and shift. The full native correspondence check retains
the loop, byte read and output operations.

The complete projection still needs shared views, composition of
successive wire and packed reads, and the rendering effects of the
exact nested calls.

## Archived manifest-label reader comparison (018)

The [comparison](draft/src/server/framing_labels_comparison.rs)
matches the complete stored and emitted label reader `8656ec60…`.
The call graph retains the framing entry and catalog callers and
both suffix reads through the exact private quoted-length scanner.
The comparison recovers the original call spelling, preserves the
optional expected-identifier check and retains all writes to the
exclusive label buffer. The typed form preserves the immutable
declared-identifier range and both narrowed lengths. The suffix
call belongs to the archived comparison surface.

The reader places the name length at byte 0 and the name at byte 1,
the version length at byte 129 and the version at byte 130, and the
identifier at byte 258. The [native test](draft/src/server/framing_labels_comparison.rs)
checks three successful cases and nine refusals per optimization
level at O0 and O3. The cases include 128-byte names and versions,
reserved names, an absent expected identifier, incorrect identifier
metadata and a truncated frame. Each refusal preserves every output
byte. The source comparison detects a displaced write and rejects a
changed scanner suffix.

## Archived index status updater comparison (018)

The [comparison](draft/src/server/framing_status_comparison.rs)
matches complete stored and emitted bodies for
`9e616d9252f2494f1b2561072b6d384566c9d45d00009c8f4485ffb5883c0eb8`.
The original catalog and byte comparator obligations agree, and both
projections produce BodyHash
`6b45ed751c31525a1047b77499b225e27fec491f1e86559cb41c8631ae9e8498`.

The search keeps the decreasing `high - low` interval and visits
complete 41-byte entries. It temporarily lends the first 32 bytes of
an entry to the exact archived comparator as a shared call argument.
The matching branch reads the next eight bytes as a little-endian
offset and writes one to the last byte only when the offset matches
and the status was zero. The comparison rejects a shortened call
window. Independent native tests at O0 and O3 validate the full
buffer after three updates and nine refusals, including repeat calls,
absent keys, an incorrect offset, a short key and an incomplete
entry. The active catalog publication and its proof remain open.

The adjacent index parser `46bd0af2…` has separate source-to-native
evidence in the same test module. The complete emitted body matches
the stored source after restoring primitive type spellings and
selected call syntax. The comparison checks the single catalog
caller and the exact comparator edge. Changing the minimum offset
from eight to seven breaks the comparison.

The parser assembles entries in order. A return of zero can leave a
completed prefix and some bytes of the current entry in the output.
Callers must use the success result before consuming the entries.
The diagram shows these effects in their source order.

```mermaid
flowchart LR
    H["Check entry header and capacity"] --> K["Write 32 key bytes"]
    K --> C["Check key order and parse offset"]
    C --> W["Write 8 offset bytes and clear status"]
    W -->|"Next entry"| H
    W -->|"Input complete"| A["Return count plus one"]
    H -->|"Rejected"| R["Return zero with prior writes intact"]
    K -->|"Invalid key byte"| R
    C -->|"Rejected"| R
```

The native test exercises an empty input index, two ordered entries
including the largest U64 offset, an exact update of the second status
byte, malformed or out-of-range offsets, duplicate and descending keys,
insufficient capacity and an invalid terminator. It checks every
output byte at O0 and O3, including the partial writes on refusal.
The isolated decimal transition also produces the same canonical
BodyHash from both bodies. Its observation starts with the current
accumulator and a byte already read within the loop bound. It
compares the typed evaluator with checked Rust arithmetic on 2,048
inputs, covering all 256 bytes for each of eight accumulator values.
Those cases include values that end exactly at the U64 limit and
the next digit that would exceed it.

Both complete parser bodies now match the
[closed comparison form](draft/src/library/canonical_ast/framing_index.rs)
with BodyHash
`3fdd080ea88f252d02911a99a2e2473178e7bb33253fa4906f01bc930c4f5297`.
It records the two shared windows of the same exclusive buffer, the
ordered key and offset writes and the return convention, including
prior writes on rejection. The native probe checks all 256 byte values
at three key digit positions and checks the resulting write prefixes.
It also rejects a trailing separator. Both optimization levels pass
the original and expanded observations. The unified reader refuses
this comparison form. Active publication still requires an admitted
body and proofs for both loans, the parsing bounds and loop progress.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib framing_status_comparison::
```

## Archived enum declaration comparison (018)

The [historical comparison](draft/src/server/framing_enum_comparison.rs)
checks all emitted Rust for `4e81c13c…`, its single incoming and five
outgoing obligations, and the exact clone, append and push requirements.
It retains the packed-field reader and the identifier validator. The
validator reads a shared name and takes the mixed-case flag by value
under its exact archived implementation and contract.

The [independent encoder](draft/build/server/tests/framing_enum_reference.py)
keeps the 2048-byte input limit, exact outer and nested field boundaries,
and ordered rendering of one to sixteen variants. The projection tests
the loop guard before each cursor advance. It reads the optional payload
selector once and keeps the original cases for no payload, a one-byte
tag of 5 for I64, or 9 for U64. Native Rust observations at O0 and O3
cover all three outputs, the variant count boundary, malformed names,
tags, lengths and trailing bytes. The borrowed calls remain
comparison-only at unified FUNCTIONS admission.

## Private framing JSON emitter (018)

The [historical comparison](draft/src/server/framing_json_comparison.rs)
matches all of the generated Rust for `8506c451`, including both clones,
the exact UTF-8 check, both delimiters and every escape arm. It checks
all thirteen incoming and four outgoing persisted call obligations.
The three stdlib calls retain the original U8 clone, append and push
requirements. The six-byte Unicode escape uses the high and low
nibbles of the control byte to select lower-case hexadecimal digits.
The vector append borrows that local array only for the call.

The [independent encoder](draft/build/server/tests/framing_json_reference.py)
reproduces BodyHash
`bff621dc07b581c19a80cbccb51346dd4a491e16581fb7d75ccb12b22f44e6e0`.
Negative controls alter a short escape, the control-byte bound, both
nibble operations and the UTF-8 pin, reorder vector requirements and
remove a stored dependency edge. The
[assembled native witness](draft/build/server/tests/unified_first_block_e2e.py)
separately checks the already-published renderer with a JSON reference.
This comparison covers the private renderer and preserves the original
snapshots.

```sh
python3 -B draft/build/server/tests/framing_json_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- shipped_framing_json_keeps_escape_order_and_validation_pin every_shipped_row_has_an_explicit_equivalence_classification
```

## Private framing decimal emitter (018)

The [historical comparison](draft/src/server/framing_decimal_comparison.rs)
matches the complete generated Rust for `4c2f64de`. It checks all
eleven incoming obligations and the two outgoing obligations against
the persisted graph. The clone passes the complete shared prefix and
returns a fresh U8 vector. One site pushes an optional minus sign.
The other pushes the initialized digits in reverse array order. Both
push sites use the exact exclusive vector specialization.

The [independent encoder](draft/build/server/tests/framing_decimal_reference.py)
reproduces the canonical and historical BodyHash
`98f06b03d8e4d363edfffba7b330de1a872dcb4843902f1c5e5328370ed5dc82`.
The comparison uses the original requirement pins and restamps the
type-position size spelling. Negative controls change the shift,
signed carry, decimal divisor and digit address, swap vector requirements
and remove a retained edge. The existing assembled witness separately
covers the active published emitter at O0 and O3.

```sh
python3 -B draft/build/server/tests/framing_decimal_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- shipped_framing_decimal_keeps_order_and_exact_vector_calls every_shipped_row_has_an_explicit_equivalence_classification
```

## Private framing UTF-8 scanner (018)

The legacy framing entry reaches the private scanner `a80b34f9` through
two retained call obligations. The [historical emitter
check](draft/src/server/bootstrap_utf8_comparison.rs) matches the
complete generated Rust and the selected edges. The
[independent encoder](draft/build/server/tests/bootstrap_utf8_reference.py)
normalizes the ordered lead ranges, truncation guard, first
continuation restrictions and unit-step continuation loop. The active
named projection only restamps type-position size spelling. The
historical and candidate BodyHash is
`c4f7df033320dbc1af886b7a2299206e2c4e87aba393ec4fa74d38f6ea462895`.

The native comparison tests the legacy scanner and the checked
`core::str::from_utf8` lowering against the standard UTF-8 predicate.
At each of O0 and O3 it compares the empty input, all 256 single-byte
inputs, all 65,536 two-byte inputs, 64,512 boundary continuation cases
and each of 1,112,064 Unicode scalars with and without its final byte.
The two programs agree in these bounded observations. The two larger
callers retain their existing classifications.

```sh
python3 -B draft/build/server/tests/bootstrap_utf8_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- shipped_utf8_scanner_matches_checked_native_lowering every_shipped_row_has_an_explicit_equivalence_classification
```

## Decimal parser and zero-array initializers (018)

The published Rust compiler entry reaches `cf609c00` through two
incoming obligations. Its two calls to `5dad9395` share one outgoing
obligation with the exact portable implementation and contract.
The [historical emission check](draft/src/server/bootstrap_decimal.rs)
checks the full Rust token sequence. The linked AST and the
[independent encoder](draft/build/server/tests/bootstrap_decimal_reference.py)
agree on BodyHash
`7c117f0321ef54ea22816c577a0d31997939e0f69d8b51d22014c1bd82e02ec4`.

The digit guard precedes checked U8 subtraction and zero extension to
U64. Checked multiply and add run on U64. At each iteration the previous
value is at most 2,147,483,647, so the next accumulator before the bound
check is at most 21,474,836,479. After the suffix check, logical shifts
by 24, 16 and 8 and low-byte casts produce four big-endian bytes in the
exclusive result slice. The remaining low byte is written last. No
write occurs on an invalid length, leading zero, suffix or value.
Changing signedness, shift width, output order or the numeric bound
changes the hash or stops projection. An isolated MCP workspace exercised
the exact historical parser in 32 cases with 192 observations against
a separate Python oracle, including sentinel bytes after rejection.

Six initializers in `3f6971a5`, `557e374a` and `64e3911b` match the
same historical and projected forms for the two sizes. The probes check
each complete zero array and an indexed read. Their independent hashes
are `6ea7e210531abc18f7aa27642497f395a2141af287afa919f6b04db8b83f9124`
for eight elements and
`9c5a5238730af14031bb2c1aeada0d4fb43e9fd7bedbb05c0dedc22e760af2dd`
for fourteen. At `b60340e2` all three bodies stopped at a non-scalar call
signature. The framing helper `29f94a3a` reached U64 left shift and bitwise OR.
The decimal consumer `e9b8e772` still requires an exclusive direct
array borrow. These diagnostics do not establish whole-body equivalence.

The inventory at `b60340e2` changed five of 694 rows and confirmed 517 of
684 executable bodies. It recorded 167 unconfirmed bodies, including 77
bootstrap bodies (25 compiler, 48 framing, four scalar stdio). The ten
declarations still require separate ABI evidence.

```sh
python3 -B draft/build/server/tests/bootstrap_decimal_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- bootstrap_decimal:: every_shipped_row_has_an_explicit_equivalence_classification
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

## Exact length-field call and framing header (018)

The compiler entry reaches `d74cc35d` through five stored obligations.
The three array callers `3f6971a5`, `557e374a` and `64e3911b` each
emit one site with a shared byte slice and a Usize offset passed by
value. The exact contract is
`64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509`.
The [independent encoder](draft/build/server/tests/bootstrap_length_reference.py)
reproduces the isolated call BodyHash
`7f861cc056e508575dcc919f9042f834de9cfb71c958c39063d75045b5177548`.
Changed pins, contract, input order, offset type and incorrect slice
borrows fail the controls. Changing the offset to a valid literal
changes BodyHash. Candidate and published unified admission still reject
the comparison-only call. At this checkpoint, the three callers
stopped at the byte range patterns and the length-field body still
needed USize shifts. See the [subsequent field-reader comparison](#bootstrap-length-field-reader-and-ordered-byte-dispatch-018-128-149-150).

The [historical emission check](draft/src/server/bootstrap_lengths.rs)
compares framing helper `29f94a3a` under its one incoming obligation.
It checks little-endian widening and assembly, both size guards, and
the packed U64 return. The candidate and independent encoder agree
on BodyHash
`09487f7ca1bee673e0825e600d0f1442ed34fab0ef1f36673d50c992410b6ea3`.
Changing a field, byte lane, shift direction or bound changes BodyHash.
Signed, dynamic or out-of-width counts fail closed in this comparison.
At that checkpoint `01cca030` still needed its Usize operations.
`49990f8e` and `55e78dd9` still required separately checked dynamic
shifts and updates.

The [packed span check](draft/src/server/bootstrap_lengths.rs) now
compares `01cca030` through all four stored direct obligations. It
reconstructs the historical emission and independently projects the
authored body. The two four-byte little-endian values each use disjoint
lanes, so their OR chains equal checked Usize addition without overflow.
The comparison preserves the offset multiplication, access order,
lossless U64 conversions and both packed halves. The independent encoder
confirms BodyHash
`2dd9973a064148e8f110bd9473b04721de3e78a963feee1ead27df1a567752bf`.
Controls reject overlapping or repeated lanes and distinguish a change
to the final packing shift. The comparison leaves caller slice bounds
and unified admission open.

The [varint comparison](draft/src/server/bootstrap_lengths.rs) now
covers `55e78dd9` under eleven stored direct obligations. It checks the
old emitter's loop and independently projects the authored body into
an ordered byte read, a seven-bit mask, a dynamic shift by `7 * index`,
a local OR update and a single increment. The shift count widens
losslessly from Usize to U64 after multiplication. The independent
encoder confirms BodyHash
`3b1f315af7d305e2b3051d692b0da3f2c8a2c3265416cca4be5eef1b869cf408`.
Controls cover changed masks, updates, increments and shift strides.
The dynamic shift retains its range obligation and the unified runtime
gate remains open.

The [wire field comparison](draft/src/server/bootstrap_lengths.rs) now
covers `49990f8e` under sixteen stored direct obligations. The historical
emission and authored projection retain the input guards before each
read, the extended tag, all cursor and accumulator updates, the tenth
byte check and the nested terminating branch. The remaining-input check
dominates the length-delimited packed result. The scalar packed result
preserves the cursor and tag. The independent encoder confirms BodyHash
`a3d366d94a29ff6cbbb36f109ae80385585758780f89f2377f4679006e34d2b7`.
The mutation controls distinguish changed cursor, shift and termination
guards, the remaining length comparison and a different wire mask.
The [bounded wire-span reader](draft/src/server/bootstrap_lengths.rs)
compares `eb670e00` under its sole direct obligation. It preserves the
expected-tag check, guarded byte reads, shift positions 0, 7 and 14,
redundant-zero rejection and the final remaining-input check. Its
Usize accumulator uses lossless U64 conversions around the word
operations. Both projections and the independent encoder agree on
BodyHash
`0cc1522ae5faa814d34a73b8bff81a742cc1ddac302a0ca1d79c6233e0aa6a5c`.
The mutation controls distinguish changed tag, input, shift and
remaining-length guards and the packed offset. These comparisons leave
the unified loop and dynamic shift evidence open.

The [quoted length scanner](draft/src/server/bootstrap_lengths.rs)
compares `51a0864a` under its exact direct obligation. The counted
loop retains the slice length as its bound and checks the cap through
an early break before indexing. It preserves rejection of empty,
dot and double-dot names, the ordered byte predicates, the increment
and the quote exit. The independent encoder confirms BodyHash
`b29c8e5e4ac36b511d0d59d5c3a464d1afd37f30d7683373dd966f652844f1dd`.
The mutation controls cover both bounds, a reserved name and the byte
alphabet. Unified proof and admission remain open.

The [field-byte caller comparison](draft/src/server/bootstrap_path.rs)
covers `5afdaf52` under its one incoming and three outgoing obligations.
It retains the exact borrowed `01cca030` call, U64-to-U32 truncation
of the length, lossless widening for indexing and the U8 counter.
The emitted and authored bodies append the four length bytes before
the record payload, using the original stdlib pins and both explicit
bounded views. The independent encoder confirms BodyHash
`8bf276cbf32f5ab687e7ff11664e05ca525b66ae9edbc5eeb61c030b10988a62`.
Mutations distinguish the call operands, bounds and packed start.
Changed direct pins and a Usize operand for the U8 index refuse.
The namespace validator now passes its packed-span call probe and
reaches a later expression check. The range and effect obligations for
unified admission remain open.

The [verification-record comparison](draft/src/server/bootstrap_path.rs)
covers `f6045add`, with one incoming and five outgoing obligations.
It retains the four selected packed fields, both quote and bracket
push sites, and the final exact checker call with key range `2..66`
and the complete assembled byte vector. The independent encoder
confirms BodyHash
`5793a0f82f99ddb46659668a44f216d4022d91fe05f65066ed5308e6b9220860`.
The range and effect proof required for unified admission remains open.

The temporary MCP entry points called the exact historical helpers.
The Python oracle checked 88 header bytes across 11 inputs and 22
length-field cases, including limits, short input, oversized fields,
nonzero cursors and endian order. The inventory at `6af62c9f` changed
four of 694 rows. It confirmed 518 of 684 executable bodies, with
166 gaps including 76 bootstrap bodies (25 compiler, 47 framing, four
scalar stdio). The ten declarations still require separate ABI evidence.

```sh
python3 -B draft/build/server/tests/bootstrap_length_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/library/Cargo.toml --lib -- direct_call::
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- bootstrap_lengths:: shipped_private_validators_agree every_shipped_row_has_an_explicit_equivalence_classification
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

## Byte-range match boundary and framing comparator (018)

The emitted Rust for `3f6971a5`, `557e374a`, and `64e3911b` has
one relevant match each. It tests the byte at the original index,
accepts either inclusive range `b'0'..=b'9'` or `b'a'..=b'f'`,
and otherwise returns the empty vector through the pinned clone.
The [test](draft/src/server/bootstrap_order.rs) checks the exact
scrutinee and both ordered arms, checks the accepted set over all 256
byte values, and checks first-arm priority in a synthetic overlap.
The three exact subtrees now project the original index, the ordered
inclusive ranges, and the empty byte argument to the exact stdlib fallback.
The half-open variant fails closed. Full-body proof and publication for
the three callers remain open.

### Import-free scalar translation evidence (122, 128)

The [conditional semantic preservation check](draft/packages/bootstrap_rust_compiller/README.md#conditional-scalar-semantic-preservation)
relates the typed LLMLang and emitted Rust syntax trees for the admitted
v2 scalar unit. The [receipt](draft/build/server/tests/fixtures/compiler_scalar_semantics.json)
covers 27 leaf shapes and their reversed callers with symbolic operands.
It separates unpublished syntax subjects from verified package evidence.
This leaves the full clean bootstrap gate, production compiler proof
ledger and runtime assumptions unchanged.

The [installed launcher audit](draft/packages/bootstrap_rust_compiller/README.md#installed-scalar-launcher-acceptance-u128-and-u147)
links this scope to both frozen Linux images through archive, callable
AST, repeat link and actual MCP receipt checks. U128 and U147 retain
their independent requirements. Only the selected input carries a
VERIFIED verdict. The conditional source argument leaves executable
simulation, ownership, I/O and termination open.

### Bootstrap length-field reader and ordered byte dispatch (018, 128, 149, 150)

The complete shipped `d74cc35d` body agrees with the independent
BodyHash `04be7ddec148ce3928f8d9b121f36eb0a54b848060818a47c40f9d6de1661fdc`.
The historical linked Rust and the active named-text publication
agree on both guards and the order of the four byte reads. The
active implementation is
`bbfb4499c22449c9ec2f20b8f6e98608aec26163eb2052c6d04403e51f582c74`.
It retains the original empty provided contract. The first guard
proves that the header is in bounds. The second bounds the count by
the remaining length. On the supported target, the maximum valid
slice length also bounds the one-past-end error sentinel.

The [MCP regression](draft/build/server/tests/unified_bootstrap_fields_e2e.py)
publishes from source and restores from clean Git between empty file
and SQLite stores in both directions. O0 and O3 each compare 1,120 field reads against the archived
provider and an independent range check. The same builds check all
256 inputs to a U8 dispatch, including alternatives and overlapping
ranges, and 21 observations of fixed 64-bit USize shifts by 0 or 63.
Literal shifts by 64, old active spelling, changed field guards, an
altered byte read, invalid range endpoints, a stale implementation
pin and a stale package pin fail closed. The solver proves the
standalone dispatch's exact byte classification and rejects a
postcondition that gives the overlap to the later arm. The named
text retains parameter and local names. Its independently encoded
semantic BodyHashes and exact identity preimages agree after restore.
Both clean runs publish VersionHash
`299b0ce0472ee561becbd9c1ce2f358d0c40bed626ccacb72cfcdf1eef9604af`.
Stage 0 restores that same standalone package into byte-identical Rust
and the linked Rust passes the same O0/O3 observations.

The published test package contains the field helper and standalone
controls. The actual row projector still needs the indexed and sliced
loop body, an admitted exact borrowed call to the new field reader,
and regenerated metadata and callees. The shipped compiler's two
cold Stage 1 builds still return status 1 with empty output on the
first exact `3f6971a5` self-projection with current dependencies. No
Stage 2 executable or self-build receipt has been produced. The coverage
probe for the first two callers now reaches the value-producing
`platform_ok` conditional. The third reaches the slice-to-signature
byte-literal comparison at line 39. In total, 524 of 684 executable
rows have matching projections, 137 still lack comparisons and 23
remain historical frontend refusals. The ten ABI declarations remain
separate.

The same framing entry reaches the byte comparator `9923e5d4`
through four obligations. The historical emission, linked AST and
[independent encoder](draft/build/server/tests/bootstrap_order_reference.py)
agree on BodyHash
`0fcb7145e36fcb8dd23b7522fc7da7e2899e579c788e01d196c679e649c3d4ed`.
The projection retains the ordered choice of Usize length, counted
loop, ordered byte reads and exact signed I32 result. Swapping the
read operands or changing either result branch changes the hash.
Swapping the length arms or supplying an invalid signed literal
stops projection. A temporary MCP build compared 3,083 native
results against Python byte ordering, including neighboring byte
values, unsigned high bytes, ties and both directions of prefix
ordering.

The registry at `967bbd1f` confirmed 519 of 684 executable bodies. Its
two changed rows were the comparator and `c9a88278`, whose negative I32
return passed and revealed an unsupported I32-to-Usize cast. The three
range-match diagnostics were unchanged. The strict gate reported 165
unconfirmed bodies, including 75 bootstrap bodies (25 compiler,
46 framing, four scalar stdio), and ten declarations still require
separate ABI evidence.

```sh
python3 -B draft/build/server/tests/bootstrap_order_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- bootstrap_order:: shipped_private_validators_agree every_shipped_row_has_an_explicit_equivalence_classification
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

### Projector windows and current metadata (018, 128, 149, 150)

The [projector comparison](draft/src/server/bootstrap_order.rs) now
projects the actual `platform_ok` branch of `3f6971a5`. It retains the
choice on `source_mode`, reads the same ordered indices 4 and 5 from
the start and end arrays, and checks both platform byte literals in
source order. Changing the short-circuit operator changes BodyHash.
A closed upper range is refused. The probe for the complete row now
reaches the next raw byte-literal comparison against the borrowed
`source_signature` binding at line 52. The other two projector
comparisons reach unsupported borrowed callee signatures. The full
coverage count remains 524 of 684.

The [field-table proof](draft/build/server/tests/bootstrap_u149_repin_e2e.py)
re-derives both exact source identities before checking the header
reads, the successful offset advance, the sentinel on truncation,
the scan index and all eight initialized windows. On the continuing
path the exact length reader gives `offset + 4 <= end <= len(input)`.
Each iteration stores those bounds in the same slot before advancing.
Removing the successful-end condition admits a solver counterexample.
This derives the bounds for the real frame layout separately from
unified admission of the full projector.

The [guarded-range MCP test](draft/build/server/tests/unified_guarded_byte_range_e2e.py)
publishes a bounded comparison with the same inline `b"linux"`
literal and both dominating bounds checks. It preserves the buffer,
start and end names in versioned text. Two clean Git restores between
file and SQLite stores produce the same VersionHash
`a3bc7518f0c3f0edf644c9ebd861eab65119d4ffc1b1815b667d6e14495b3df8`
and independently encoded BodyHash
`d56a02a7c09df5c9aa05427755ecba027020d0d7830d4b12e3b8e5c6c94c6424`.
Both O0 and O3 exercise the checked native code with the same build
inputs and reject an obsolete package pin. Moving the read before its
guards or deleting a bound fails during authoring.

The [metadata regeneration](draft/build/server/tests/bootstrap_u149_repin_e2e.py)
checks the current stdlib selections before restamping the five
metadata carriers and four callers. The regenerated historical-format
compiler retains exact call obligations to the field reader, including
the borrow from the same `input` used for the bounds checks. The test
restores the candidate from Git with Stage 0, exercises the regenerated
row and runs the real row projector on its stored offset helper. It
compares the emitted helper against an independent offset calculation.
The configured, obsolete and wrong-platform inputs remain distinct.
Independent publications can have different historical SnapshotIDs
because the verification runs include time and run IDs. The test
records each exact SnapshotID. The two cold runs produced identical
implementation maps, proof subjects, and Stage 1 and projector Rust.
Both executed all 262 offset-helper cases at the respective optimization
level. The shared emitted helper SHA-256 is
`80247df3122ff5de3e390caeb43a58e923c36ece37558635ce8029ce19b622f7`.

The historical Stage 1 launcher used a 98,305-byte local read window
for `project-launcher-projector`. This window is separate from SPG's
1 MiB record limit. The [v26 cold rehearsal](draft/build/server/tests/bootstrap_full_lowerer.py)
gives the exact regenerated command lowerer `7c388cac…` a fixed
125,129-byte read window. It checks the contract, signature and ordered
dependency pins before reading. The window admits the selected
125,128-byte frame and uses the extra byte to reject overflow. The
source helper checks the whole frame before invoking the scoped lexer.
All other modes retain their existing input caps.

At O0 and O3 the native launcher projects the same Rust definition as
the independent Stage 0 reader, with SHA-256
`5e1c3f0508002448ede29908f109180baf1b6fb5505682b01d1f905cd3c3e2ee`.
Truncation, a mismatched field length, changed body bytes, a byte
beyond the resource boundary, the wrong command and each wrong pin
are refused. The regenerated lowerer can be linked in a second
artifact and still emits the row-projector result. The other modules
in that artifact come from Stage 0. The first observed blocker for
full Stage 2 is the regenerated launcher `006411aa…` itself. Its
5,343-byte frame fits the original window, but it falls outside the
implementation dispatch of the current command lowerer and emits nothing.
The published package is an isolated historical-format rehearsal.

The [closure replay](draft/build/server/tests/bootstrap_dispatch.py)
starts from the current bindings and follows exact local call obligations
in a fresh Git checkout of the historical-format candidate. It
independently observes each full frame and derives its dispatch table
from the observed rows and selected imports. The normal hosted
`project-launcher-projector` entry checks the implementation, contract,
signature, both dependency pins and the complete bounded frame in the
same process. It passes the authenticated source and deterministic
rewrite data to a renderer authored in LLMLang and bound in the same
compiler package. The renderer's body carries neither its own frame nor
its rule table, so the selection does not enter its source identity.

Stage 1 emits the exact `006411aa…` launcher and the renderer itself
through that entry. It emits the two I32 helpers through
`project-helper`. Stage 2 replaces all 34 compiler-owned definitions
from those outputs and reproduces all 34 from the same sources.
Both levels produce the same assembled Rust, SHA-256
`856d43c8993cf354d2e06dabed54a9e3b733dda232b462470c898a475bffadb6`.
Each optimization level checks 22 framed process cases, the local-call
result 17, truncation, altered frames, incorrect pins and removal of
each of the 34 definitions. The stage linker retains the host runtime,
the generated data and the selected dependency definitions. The
Rust-side host entry provides frame I/O and equality checks. The
LLMLang renderer produces the definition in process.

This closes the entry and self-reproduction step for the hosted
historical-format rehearsal. The full unified compiler package and
cold unified bootstrap remain open under U128.

The hosted replay also compares the complete Stage 0 dependency snapshot
list and the exact binding selection between independent restores. It
changes each bundle dependency pin individually, including those reached
through stdlib, and checks the rejection before linking. The receipt keeps
the independently stamped compiler snapshots separate from these stable
inputs and the measured Rust output.
The receipt reports an obligation and status digest alongside the full
proof subject digest. The latter includes the verification toolchain
digest, which pins the server executable bytes. Rebuilds in different
directories can produce different host executable bytes and therefore
different full proof subject identities. Each run keeps its own exact
toolchain and verification-run identities.

Two independent clean Git worktrees and initially empty Cargo target
directories reproduced this hosted rehearsal with Rust 1.85.1, Z3 4.13.3,
and locked offline builds. Both restored the same four dependency
snapshots and three selected bindings, and rejected substitution of
each bundle dependency pin. Across both worktrees at O0 and O3, all
34 compiler-owned definitions and the 22 process cases reproduced.
The 116 obligation and status pairs have digest
`e0e19784f14a458213f871186ab4be29be2a6a434202601c7d1c8826a18302ab`.
The [machine-readable record](draft/reports/implementation-073-075-hosted-bootstrap.json)
includes the exact source trees, tool flags, output digests and
distinct compiler snapshot and verifier identities from both runs.

The exact `source_signature != b"() -> U8"` guard from `3f6971a5` can
now be compared as a typed shared-slice expression. The independent
encoding of that guard gives BodyHash
`cdcc9072d908ce490927d3719ca2343188e531cea5ebea6563a6290adfa0b967`.
The exact shared call to `d5f79482…` returns an owned `Vector<U8>`.
Its standalone call probe gives BodyHash
`3db2e0bd18f5d8b2c4d2e0edc09b37e270865dd3d3c0e3b3167878930fafd523`.
Another known provider yields a different hash. An unresolved pin,
mismatched contract or scalar operand is refused. Unified record
admission still rejects these comparison forms. The link-window check
keeps `implementation` on the left and `&links[..64]` on the right.
The independent encoding gives BodyHash
`2c5457ed95a2afce1c93d082de39c2ca8903dedb6ddbe14cf93beefcbb5f49af`.
Swapping operands or changing the endpoint changes the hash. Ordered
relational comparisons and inclusive endpoint syntax refuse.
The historical native `project-launch` command on the two rebuilt
artifacts emits the same 2,343 bytes through `d5f79482…` and refuses
both truncation and a wrong provider pin.
The linked comparison now retains the exact call to `dbde2abe…` and
the exclusive role of the caller's complete four-byte `operands`
array. The independent call probe has BodyHash
`5cc189dd4b97ac0fe1ab1c6743638d256f9e7013ce49c9961a4d05389f520a52`.
It rejects shifted or short windows, an immutable array and an
overlapping shared view. The two counted loops of the exact callee
cover offsets 0 through 3 once; the short-array and shifted-index
controls give counterexamples to the bounds check. The linked reader
also retains the three complete five-byte frame fragments, including
the four guarded reads and their order. The independent encoding of
the full projector agrees on BodyHash
`ff5fa6cedba43252e8e9256ded1e040798970635391f6559eb2026ef3920a63a`.
The inventory records this as a candidate comparison. Of 684 bodies, 529
have full comparisons, 132 await comparison and 23 have separate
historical reader refusals.

The original scanner `5dad9395…` used by this callee now
publishes through unified MCP with its original Boolean value match
and local names. The exact historical native emission and the
[independent encoder](draft/build/server/tests/bootstrap_token_reference.py)
agree with the active BodyHash
`f3df7643d615f21861c58286608439026da9f776249663bfcfe09af98ca86a63`.
The active ImplHash is
`9cad208e72c24b3c3f4f225d6a89d492cfd88b096e3877885673b70c7bcd1e78`.
The [cold replay](draft/build/server/tests/unified_bootstrap_token_e2e.py)
restores the same named text and exact receipts in independent file
and SQLite stores and compares 32,258 cases per O0/O3 build with a
separate native reference. Z3 checks the cursor, window, two
boundary reads and sentinel, and produces counterexamples with
the count or window bounds removed. Wrong version pins, changed
bounds, changed pattern arms and the false contract refuse.
The same cold test publishes the original counted operand guard
`dbde2abe…` with all eleven sites re-pinned to that scanner. The
independent BodyHash is
`d8e92b09a78e556ab2f9ce0b00d505905b5b5e9331cbd78889e8a492f2fb46d7`
and the new ImplHash is
`66c2af40bde20f3b669ee7c82f11f90f7fabaee2858140f66a64a5607354316b`.
The AST preserves the exclusive result loan and gives the scanner
only shared inputs. Z3 checks the writes extracted from the active
AST, including coverage of all four slots, disjoint loops, and
counterexamples for a shorter or shifted destination. Every cold
O0/O3 artifact exercises all 16 bit patterns, 32 incorrect lengths
and 16 late failures with canaries. The Stage 0 library entry admits
the same exact closed body and scanner obligation from the Git checkout
and emits Rust that passes the same O0/O3 controls. The exact call
obligation survives restore. Bad pins, changed writes, overlapping views and false
contract refinement refuse.

The original decimal reader `cf609c00…` now uses the exact
scanner and publishes with named text. Its active BodyHash is
`9a51ba91dd5e103949fbdb0342bea2abbe0e679976cd37f8830ba92ca5d67460`
and active ImplHash is
`d9fa7126b614d19e3bf11508cafcb56627b77d4baa24424a0c55d046b42c61ca`.
The cold token replay checks 962 cases per artifact with an
independent decoder, four-byte canaries, short buffers, invalid
suffixes, leading zeroes, `I32::MAX`, and the `USize` cursor boundary.
Z3 checks cursor and suffix bounds, accumulator overflow, and the
four destination bytes. Exact call, operand, and write changes refuse.

The projector's original offset emitter `e9b8e772…` now publishes
its complete named body with the active scanner and decimal pins.
The active ImplHash is
`b8d905f95054bcf29a792d9da102d58adc68d169420cb6652079ab3569d4e40b`;
the [independent encoder](draft/build/server/tests/bootstrap_offset_reference.py)
agrees on BodyHash
`8a45544dce49d224e05919c14c77b4923aeb18bb4d195f724b9959dff458fc1c`.
The three exclusive decimal loans refer to separate four-byte arrays.
The successful branch appends bytes in source order and transfers
one owned vector. Both selected stdlib providers pass the exact
specialization and sequence proof checks at all ten call sites.
The [cold MCP test](draft/build/server/tests/unified_stdlib_vector_e2e.py)
restores the same compiler slice and build receipts in both File
and SQLite. It exercises 27 distinct 79-byte offset frames and eight
rejections per O0/O3 build. Wrong decimal pins, shortened loans and
changed byte slots refuse at authoring.

That same test now stores the original `747fc026…` prefix rewrite
as canonical text with its two exact package requirements in
Protobuf and preserves BodyHash `874765e4…` and ImplHash `53603c8b…`.
All four restored functions of this compiler slice (scanner,
decimal reader, offset emitter, prefix rewrite) use named text.
Ordinary scalar authoring, the admitted Unit SIMD store wrappers,
owned ByteVec copy/move and bounded append, and the guarded byte
read branches outside the named reader still emit experimental AST
rows. For example, the native framing hex and identifier controls
`a4a69c6c…` and `d16444f4…` use that branch. Historical hosted
bootstrap publications retain their original profile and storage.

The original read emitter now publishes with its 41 literal views
and the active `USize` token. A table element keeps the shared U8
view and its half-open bounds. Each element's extent is checked
against the actual immutable literal, and the fixed table cannot
be reassigned, mutated slotwise or returned. Canonical identity
keeps the ordered typed views; Protobuf carries the rendered source
with its original local names and exact requirements. The two-stage
word casts use the existing same-width reinterpretation and
same-signedness width change. The independent BodyHash is
`f7f211ad9325dbeec8c4f958fba70a95bb6a92c5660dd859c8e3aa9788839958`.
The cold [vector and compiler replay](draft/build/server/tests/unified_stdlib_vector_e2e.py)
checks seven 24-byte LSR cases and nine native rejections per File and
SQLite O0/O3 artifact, including old `Usize` and mismatched fallback
operands. The archived hosted read case and the active spelling
produce the same `4c5352027000000000700100000063ffffffff4700010200`.
Short or permuted tables, invalid or exclusive windows,
an index change and an incorrect decimal pin refuse at authoring.

The linked providers also share the original quoted-pin reader
`80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465`.
Its active ImplHash is
`eae53721b60e18058289ae7fb3f1688c64593750f5352b76f70faed67d0e752b`
and independent BodyHash is
`22edaed4e9e454800c9609a5919923d498ccf5ac7ed0c0d4857cba591cf12ce3`.
The length guard precedes both indexing at the closing quote and
borrowing the exact 64-byte payload. Cold tests exercise 1,568
cases per artifact and refuse changed ranges and scanner pins. The
portable Stage 0 token package also restores and emits the named
reader, and its generated Rust checks exact, truncated and short-key
cases at both optimization levels.

The eight direct dependencies of the original `3f6971a5` are:

| Original ImplHash | Active ImplHash | Admission evidence or first unresolved surface |
| --- | --- | --- |
| `d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc` | `bbfb4499c22449c9ec2f20b8f6e98608aec26163eb2052c6d04403e51f582c74` | Named field reader. Little-endian length, checked end and short-frame refusal. |
| `d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26` | `6a552ca6326529ed858430b7839e7cf0db2989ddd57dfc3e4a2848538a390221` | Named launcher rewrite. Exact 2,678-byte literal, 13 ordered operand/replacement pairs and a checked borrowed input span. |
| `abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338` | `2e0a55ca3459297643da6f10f0829492e1579b436d9077e7a55ec340cb261efc` | Named renderer rewrite. Exact 11,445-byte literal, four ordered pairs and the original quote/escape branch. |
| `460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db` | `e28257f3eeada1617ddee15adef2759b5f7ae3a7e3cfa300d44d895094132099` | Named link validator. Guarded 512-byte link table, ordered token matching, progress through the terminal token and owned output. |
| `b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06` | `c9ec9c114f15bd126f6f3c26505c4fe2a40e74d66cd80076d24849786930e0cd` | Named link join. Shared destructuring of the 133-slot token table, exact link windows and owned output. |
| `e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de` | `b8d905f95054bcf29a792d9da102d58adc68d169420cb6652079ab3569d4e40b` | Named offset emitter. Exact scanner, decimal reader and both proved vector specializations. |
| `085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6` | `d370426b1d98930bc2d4e84bb99aae5c367c7298674741f313bd4cf1e2a70a49` | Named read emitter. Checked immutable 41-entry token table, USize grammar and exact scanner, decimal and vector references. |
| `dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9` | `66c2af40bde20f3b669ee7c82f11f90f7fabaee2858140f66a64a5607354316b` | Named operand guard. Exact scanner, four-byte exclusive destination and guarded writes. |

The original `3f6971a5` now publishes on Linux x86-64 as
`0f6fef16013b0935e6f0cd3e4f325a41957f0f8c88e83fcc2d909f5376172996`
with BodyHash `ed4ea0ec8a616d94d88901286da65666e4f2cb2bdb5a7f1ed90c364f9dec1e84`
and VersionHash `46b4f33abfcc9dcdd251ca83334cd2934097f4f885a12dc3288ad3200e0608a4`.
Its proof records all eight call-compatibility edges. Six Linux-scoped
emitter calls also carry exact selected binding evidence. The field
reader supplies checked ends for shared windows, the operand guard
borrows a four-byte destination exclusively, and each branch either
returns the emitter's owned vector or transfers the fresh LSX vector.

The [cold MCP replay](draft/build/server/tests/unified_stdlib_vector_e2e.py)
restores all 13 named compiler rows with exact stdlib and builtin
versions from Git in File and SQLite stores. It checks native O0/O3
build receipts, the independent 39-byte LSX, all truncated prefixes,
bad fields and pins, the four rewrite and link-dispatch modes, and
byte-for-byte comparisons against separate references. The rewrite
inputs contain 2,678 and 11,445 bytes, with 2,343 and 10,698 emitted
bytes respectively. The authoring control changes one byte at fixed
length and requires a different identity. Seventeen solver queries
cover verification and counterexamples for the literal tables,
field windows and token loop progress.

The [U018 source rewrite comparison](draft/src/server/bootstrap_rewrite_equivalence.rs)
checks both shipped rewriters as exact callees of `3f6971a5…`. It
recovers the input, output prefix and ordered tables from historical
Rust emission, checks the complete emitted loop and its quote branch,
and resolves the historical vector bindings from their persisted
obligations. The named-source path projects the archived LLMLang with
the current `USize` type token. Byte literals keep their original bytes.
Both paths feed the same canonical encoder and agree on the complete
BodyHash for each row. These match the BodyHashes observed after cold
MCP replay. Renaming the source cursor changes the rendered text and
preserves the semantic projection.

With `--stage0`, the cold MCP replay also builds the two original
functions from the historical compiler's shipped bindings and runs
them beside their unified counterparts at O0/O3. An independent byte
walker checks both exact outputs. Both implementations refuse the empty
input, a truncation, an extra byte and a byte change at every input
position. The archive and active read emitters derived from `085319a7…`
use distinct literal spellings for their input grammar (`Usize` and
`USize`). That row has no full-body equivalence result here. The 23
historical proof-reader refusals retain their separate status.

#### Offset and span projection closure (018)

The shipped row projector `3f6971a5…` directly calls the offset emitter
`e9b8e772…` and the span link emitter `b4baed71…`. The
[comparison](draft/src/server/bootstrap_projector_equivalence.rs) checks
the original contracts, scopes, signatures and complete historical call
keys. It reverses the specific Rust lowering for shared slices,
exclusive vector append and pinned direct calls before independently
projecting the full emitted and archived named bodies. Both comparisons
agree with their original exact references. A separate typed mapping
recomputes the active BodyHashes `8a45544d…` and `a2bcbb51…` for the
published implementations `b8d905f9…` and `c9ec9c11…` with their active
pins. The original-key equality does not assert equality after repinning.

The [cold process replay](draft/build/server/tests/unified_stdlib_vector_e2e.py)
runs the historical and active projector on the archived offset and
span inputs. Its independent oracle checks the complete 79-byte offset
result. For the span input it checks the emitted Rust against historical
emission, links the exact scalar providers and verifies 1,029 executions
per store and optimization level against the expected results. Changed
link keys, a wrong row pin and truncated input refuse. The active
projector restores with File and SQLite and executes at O0 and O3.
The span input remains an archived payload with historical pins.

The three bootstrap packages contain 92 rows. After these two
comparisons, 67 rows remain outside exact U018 equality. The
[coverage inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
records each row. Run `python3 tools/check_unified_coverage.py --bootstrap-gaps`
from the repository root for the first-diagnostic counts and the
candidate-only projections.

| Package | Open | First comparison barriers |
| --- | ---: | --- |
| `bootstrap_rust_compiller` | 17 | Sixteen comparison gaps include four callee signatures, four unsupported expressions, three binding shapes, one loop pattern, one range start, one type annotation, one match form and the candidate-only projector. One historical reader refusal `55968948…` is separate. |
| `bootstrap_spg_framing` | 46 | Fourteen callee signatures, sixteen unsupported expressions, four discarded statements, two operators and two match forms. Eight other stops are a qualified call, a type annotation, a missing provider, a counted loop, a byte pattern, an exclusive view, a mixed-type array and one candidate-only projection. |
| `bootstrap_scalar_stdio` | 4 | Explicit callable safety is the first comparison stop for all four. The exact active `stdlib.io` resource imports and Linux admission remain open downstream. |

The edition-specific read emitter was open at this checkpoint. The
[later exact comparison](#archived-read-emitter-comparison-018) preserves
its archived grammar. A [separate comparison](#archived-link-validator-comparison-018)
checks the link validator with its original token shape and call keys.
The unified compiler self-rebuild remains open.

#### Projector size-spelling boundary (149)

The [typed boundary evidence](draft/src/server/bootstrap_size_boundary.rs)
loads the historical compiler's edition `2.5.8.1.1` and parses its
`Usize` casts before formatting current named source. The visitor
targets unqualified primitive type nodes and leaves value identifiers
and literals alone. ADR-080 retains the canonical `usize` body tag
and defines no signed size primitive. The evidence refuses `Isize`
and `ISize` in this historical primitive conversion.

| Shipped source | Result |
| --- | --- |
| Guarded signed-offset read `c9a88278…` | The cast changes to `USize`. FunctionSignatureHash `28506ea3…` and complete BodyHash `6609de78…` agree across editions. |
| Little-endian field boundary `d74cc35d…` | Four casts and the parameter and result types use `USize`. FunctionSignatureHash changes from `6121931f…` to `e438e13e…`. BodyHash `04be7dde…` is preserved, yielding the existing exact active field implementation `bbfb4499…`. |
| Projector `3f6971a5…` | Four type nodes and eight explicitly resolved direct calls produce the existing active `0f6fef16…` with BodyHash `ed4ea0ec…`. The cold publication checks the staged providers against the typed mapping before building. |
| Read emitter `085319a7…` | Translating its two local annotations preserves the `b"Usize"` grammar token. Current authoring refuses that historical grammar. The [current authored fixture](draft/build/server/tests/fixtures/bootstrap_read_emitter_current.llm) uses `b"USize"` with its exact existing scanner and decimal pins. |

The [process replay](draft/build/server/tests/unified_stdlib_vector_e2e.py)
feeds the real archived signed reader to the historical emitter and
projector, and the typed and formatted current reader to the unified
versions. Each produces the same independently specified 24-byte LSR
frame within its own grammar. Separate grammar inputs cover seven
fallback constants, from `I32::MIN + 1` to `I32::MAX`. The oracle
encodes the signed fallback directly as four big-endian bytes. Both
emitters refuse the other edition's token, lowercase Rust `usize`,
both signed-size spellings and both ABI word spellings. These inputs
exercise the emitters without claiming published identities for the
changed source bodies.

The exact signed-reader row and projector closure restore from clean
Git into File and SQLite and execute at O0 and O3. Wrong metadata
pins and truncated frames refuse. A separate build receipt for the
signed reader confirms 268 native observations per store and
optimization level against the shipped historical reader and fixed
expected results, including all 256 byte values, negative offsets,
the first out-of-range offset and empty input. U018 retains both
reader comparisons already established in the inventory and leaves
the read emitter open at this checkpoint. This is development evidence
under ADR-079. The archive comparison below closes that row.

From the repository root, with the conformance server and Stage 0 built:

```sh
LLMLANG_BOOTSTRAP_SIZE_BOUNDARY_EVIDENCE="$PWD/size-boundary.json" \
  cargo test --locked --features unified-conformance \
  --manifest-path draft/build/server/Cargo.toml --lib shipped_reader_size_spelling_boundary
python3 -B draft/build/server/tests/unified_stdlib_vector_e2e.py \
  draft/build/server/target/debug/llmlang-server \
  --stage0 draft/build/server/target/debug/llmlang-stage0 --size-boundary size-boundary.json
```

The unified Linux x86-64 entry point now supports an ADR-032
`(args: LaunchArgs) -> ExitStatus` dispatch. It evaluates the argument
count once and tests guards in source order. Each whole shared byte
view is behind an exact count check that proves its index is valid.
The ordinary native entry wrapper preserves the order, byte content
and boundaries of Unix user arguments and excludes the executable
name. This checked form requires an empty provided contract and no
external calls. The original signature and the reconstructed typed
body both participate in identity as before.

The [startup dispatch test](draft/build/server/tests/unified_launch_arguments_e2e.py)
uses the exact `let mode: U8 = match …` and metadata guard from the Linux
launcher `006411aad9003952729bc9d717a10e96c6988a4e37dbd81de493d90fd37dc7c4`.
Successful arms bind the same U8 join temporary, consumed by `mode`.
The wildcard returns the I32 error before reaching the binding.
The checker preserves ordered guards, the source names and exact byte
comparisons. It derives a minimum argument count from every arm that
can select the guarded mode. In particular, every read through index
five in the `full_lowerer` guard requires all mode-11 arms to have at
least six arguments. Named text replays the same canonical AST. Both
optimization levels restore the exact native receipts in cold File and
SQLite stores. The test observes the selected mode through the process
exit status and independently changes each preflight input. All 43
cases pass at each optimization level and storage backend. The witness
ImplHash is `bf4f8df9d1b8af772ef5e3996e20eac9c4ce12d7e5c231a1c228e3b1b5b45047`
and its BodyHash is `50c0042e3c52cc837db73b7bd5b8e0ef353704ecc64b5dc13723d3031a56c16b`.

The same startup test accepts the stock mode-zero branch shape with a
separately published unified `run_frame() -> U8` control and checks the
exact implementation, empty contract and native call edge. It observes
the early I32 exit and runs 43 cases at each combination of File/SQLite
and O0/O3. Missing binding, historical pin, wrong provider and wrong
contract are rejected. The historical source has six ordered calls to
the validator and renderer and retains the success/error terminal codes.

Unified Stage 2 remains open. The initial cold restore of the compiler
and stdlib refused stock launcher authoring at the missing exact
unified Linux binding for `bootstrap_rust_compiller.run_frame`. The
historical implementation `55968948…` supplies no fallback. The real
provider and remaining launcher continuation require resource acquisition
and transfer. The argument witness checks four implications for the
exclusive receive buffer and a counterexample for a reported success of
nine on a request of eight, conditional on the transfer bound.

The startup dispatch test takes its argument guards from `006411aa…`, the
historical-format rehearsal launcher. The currently shipped entry binding
selects `217293a4…`. After its mode-zero `run_frame` branch, that source
starts the 98,305-byte command receive continuation. The limited argument
authoring path requires a checked continuation and does not yet publish
that entry. The clean unified Stage 2 route first requires published
validator and renderer providers, then the complete `run_frame` and
selected launcher. Stage 1 must execute on the same complete current
compiler sources and reproduce the Stage 2 output under the normal build
and verification gates. [Selected binding](draft/build/server/tests/fixtures/bootstrap_rust_compiller/bindings.json)
· [Argument authoring](draft/src/server/launch_arguments.rs)

The [current frame preflight](draft/build/server/tests/bootstrap_current_frame_preflight_e2e.py)
loads the actual Linux `main` selected by the checked-in binding,
`217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac`.
After restoring regenerated Linux stdlib
`104fa5d0986ab2da68c9ef3747967657ce9662ca593c9658447d935b7e377551`,
File and SQLite independently refuse the complete launcher at the missing
exact `bootstrap_rust_compiller.run_frame` binding. Before the receive
preflight, the archived direct-call control was refused at
`let mut input` before direct pin validation. Both proposals leave the
workspace revision and raw tables intact. The separately published scalar dispatch control reaches its
exact `run_frame` over the same no-argument branch, returns 42, and rejects
an archived pin, a wrong pin and a wrong contract. Its seven process
cases pass in each cold store at O0 and O3. It supplies no production
frame binding.

The ordinary launcher authoring path now checks the ordered LaunchArgs
arms, mode-zero return, mutable 98,305-byte input allocation, exclusive
suffix, checked cursor updates and shared EOF prefix before asking for
the frame binding. Its five limit certificates are conditional on the
selected read result domain. The preflight replays the selected stdin
acquisition, reader and their exact File and cleanup evidence. The
initial receipt records the unresolved qualified `run_frame` edge and
refuses an explicit archived direct call. The receipt ends at the
shared EOF prefix.
[Launcher receive check](draft/src/server/startup_frame/launcher_receive.rs)

The current launcher and frame replay pins compiler VersionHash
`fe489d9e624bb5c095dab9a6be26e2a88f0d6483ed27d86a71d387ab7950d06f`,
stdlib `036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28`
and validator `5534422d…`. That stdlib already supplies the exact I/O
and append interfaces. The test authors and cold-restores the existing
published validator with its original imports, then proposes the
archived frame with its three validator sites selecting
`bootstrap_rust_compiller.validator`. The direct-hash spelling still
requires a platform binding. The frame diagnostic replays the linked
validator output from the active compiler publication and checks the
workspace row, import pins, Linux binding and qualified export. The
renderer `bcf4453a…` is the first unresolved dispatch provider.
The selected policy permits a preallocated-output premise when the
ordinary caller proves writable capacity before entry. If sufficient
capacity cannot be proved and growth is required, a denied reservation
returns an explicit error without exposing a partial generated product.
The exact caller passes only frame data, a helper flag and an arity. The renderer
allocates its own output, and the paired caller appends to a returned
vector without a spare-capacity fact. The ordinary guarded-source
diagnostic derives the successful-return byte bound separately.
An ordinary Linux fallible reservation and bounded append now
round-trip through File and SQLite. This component returns the
caller's allocation error and preserves the initialized output on an
oversize append.
The reserved renderer now has a separate named, typed body with
one owned destination and 97 checked bounded writes. The source
preflight checks the 164,931-byte single-frame requirement. The new
frame proposal reserves 329,862 bytes for a pair, moves the same owner
through both render calls and forwards a failure before writing.
The independent linked-output checker verifies the ordinary Rust
entry, ordered writes, loop and state transitions, returned owner and
error outcomes against that body and the exact selected append.
Ordinary MCP apply, verify and commit accept the checked renderer.
Cold File and SQLite restore its named record and agree at O0 and
O3 on 644 byte cases, a paired render using the same owner, and a
denied reservation returning before entry. Both cold catalogs
resolve the published validator and reserved renderer in the frame
proposal. The reserved source preflight checks the File receiver
loans through read progress, interruption and EOF. It accounts for
one input cleanup attempt on reservation denial and on either
renderer error before stdout acquires an owner. Normal write exits
release output before input, including errors after a transferred
prefix. Ordinary MCP apply, verify and commit now accept that exact
typed `run_frame` together with its Linux binding. The linked Rust
check follows the actual selected providers, checks the File
destructor and compares the ordered scopes and exits with the stored
named source. Cold File and SQLite restores preserve the named record
and its recomputed hashes. Both build and run the published frame
export at O0 and O3 with exact single and paired output. Injected
reservation denial returns status 2 before stdout acquisition and
emits zero bytes. The stock launcher resolves the Linux frame binding
and reaches the command continuation after the shared EOF prefix. The
ordinary proposal checks ordered command guards, argument windows, the
link loop and lexical File exits. The ordinary bounded proposal owns a
512-byte array and passes only the completed prefix to the selected
named command projectors. It keeps link construction free of heap
allocation. Four already published projector definitions rederive from
their archived source subjects under current ordinary pins. The call
projector and its operand writer publish from the same compiler owner.
The mode-three helper now publishes with a scalar status and an exclusive
borrow of caller-owned output. It preserves the archived prefix rewrite,
validates the frame, reserves scratch storage fallibly, and checks room for
the entire replacement and suffix before the first write. The earlier
structural Result proposal still refuses at the generic payload gate.
Stock Linux main publishes with both named records and their checked
Rust and runs through the ordinary entry point after cold File and
SQLite restoration. Allocation denial in the caller or helper scratch
returns status 2 before stdout acquisition. The clean Stage 2 self-build
remains open under U128.
[Capacity and linked-output checks](draft/reports/implementation-073-075-renderer-append-reservation.md#ordinary-linked-rust-and-named-records)
[Reserved frame File ownership](draft/reports/implementation-073-075-renderer-append-reservation.md#reserved-frame-file-ownership-preflight)
[Ordinary typed frame](draft/reports/implementation-073-075-renderer-append-reservation.md#ordinary-typed-frame-and-checked-rust)
[Stock launcher command continuation](draft/reports/implementation-073-075-renderer-append-reservation.md#stock-launcher-command-continuation)
[Bounded launcher and projector recovery](draft/reports/implementation-073-075-renderer-append-reservation.md#bounded-launcher-and-projector-recovery)
[Caller-owned helper and ordinary Linux launcher](draft/reports/implementation-073-075-renderer-append-reservation.md#caller-owned-helper-and-ordinary-linux-launcher)

Fresh File and SQLite catalogs agree on the launcher receive-provider
query `407f336de0c385a223ec68e5097c545bd962e64558aa3efe4c6d27e5bfb5c650`
and archived-call control query
`68aaca3a0f1f83fcc62a03089b89bbb108351f5f0f137087919420a882269143`.
Nine rejected proposals per catalog preserve the workspace revision and
raw tables. Both catalogs build the published validator at O0 and O3
and obtain the expected seven accepted and eleven rejected frames at
each optimization level. The full launcher and `run_frame` have no
selected export in these builds.
[Cold launcher and frame replay](draft/build/server/tests/bootstrap_current_launcher_receive_e2e.py)

```sh
python3 -B draft/build/server/tests/bootstrap_current_launcher_receive_e2e.py \
  "$daemon" "$first_block"
```

The full `55968948…` frame proposal with its original pins also
replays the four selected stdlib I/O interfaces and their File cleanup
evidence. It refuses ordinary authoring with the archived local
validator `8dc9f7c8…` and renderer `bcf4453a…` unavailable. Transfer,
window bounds and lexical release evidence remain conditional.
The [historical dispatch rehearsal](draft/build/server/tests/unified_launch_arguments_e2e.py)
expects the `006411aa…` source when given a rehearsal archive. Use the
current frame preflight for the shipped package in this checkout.

The [stock frame authoring check](draft/build/server/tests/unified_launch_arguments_e2e.py)
uses the full shipped `55968948…` source with active `USize` spelling.
The receive prefix checks the 1,285-byte buffer, exclusive suffix
loan, positive-progress update, full-capacity exit, EOF with a shared
prefix and the interrupted retry. The paired frame branch checks
the header bytes in order and both subframe bounds before their tag
and arity reads. The output path checks the empty-output rejection,
exclusive stdout loan and both write exit codes. The workspace
requires the exact selected stdlib version and the four declared
interfaces. The receive check relies on a proved bounded transfer for
any eventual publication. It cannot establish that fact or authorize
cleanup on its own. In the cold File and SQLite authoring probes the
stock body stops at `operation requires an exact stdlib version pin`.
Each of the 11 authoring checks per backend leaves the workspace
revision unchanged.

##### Cold compiler frame requirements (128)

The [cold frame fixture](draft/src/server/native/adapter_probe/frame_entry_probe.rs)
restores the standalone Linux stdlib publication with its exact builtin
and syscalls dependencies in File and SQLite stores. It retains the
four public I/O prototypes and their contracts from the same selected
publication. Retained `ReadOutcome` declarations must match the exact
owner's row. Each store rejects a changed declaration and a missing
`write_all` prototype. The fixture updates the source's enum references
to the selected declarations, including the Linux fixture's narrower
`IoError` enum. The resulting frame reaches the evidence requirement
for resource transfer, cleanup and validator/renderer providers.
Rejection leaves the workspace revision and empty entry selection
intact. This is an authoring boundary check for the Linux fixture.
The full active stdlib, the frame's vector append, proof composition and
the no-argument launcher still require end-to-end replay.

Cold authoring in File and SQLite reproduced the same frame diagnostic
after importing the four-export `bootstrap_scalar_stdio` publication
`f70491ea…`. The selection still uses the four direct `stdlib.io`
requirements. The hosted launcher still needs the exact local Linux
`run_frame` binding. The [archived projector](draft/build/server/tests/fixtures/bootstrap_rust_compiller/functions.json)
at `d5f79482…` consumes the companion through four old Rust symbols.
It expects a single I/O result. A current projected caller needs
the active symbols and explicit handling of both result layers.
Authoring the helper with current `USize` spelling reaches the missing
`stdlib.to_vec` prototype in the I/O-only stdlib. A single active stdlib
publication must compose its vector and I/O closures for this path.

The [first-block composition](draft/build/server/tests/unified_first_block_e2e.py)
adds the verified vector providers to the ordinary Linux I/O stdlib.
The resulting 23-function, 22-export publication is
`036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28`.
File and SQLite O0/O3 agree on the selected build. Its native witness
reads binary bytes, clones and appends them, writes the doubled
sequence, and checks the untouched destination suffix. The exact
syscalls pin is unchanged. The added direct builtin pin refreshes
the read body and public proof contexts, while the existing call
compatibility rows stay the same.

The complete first-block component exercise also restores five packages
from clean Git and runs all File and SQLite witnesses at O0 and O3.
The 22-row compiler component is
`cdaa867f8a40c6f2deb3a5694cc699e6be7b764bcadfe4f89fc6af04816eb306`.
The eight-row framing publication is
`aab26d5b48021f5b6f527a2bcbd2e817d20b7a2ce3bb57255fe133a97d65999c`.
Each build observes the 2,334-byte guarded projection and 12 rejection
controls. The 65,812-case UTF-8 and JSON oracle and 1,064 standalone
allocation-transfer checks per store and optimization also pass. The
`--output` option retains the exact Git archive and build receipts. A
separate read rehashed all 180 retained files. This component exercise
leaves the hosted compiler closure and clean Stage 2 acceptance open.
The retained compiler's O0 and O3 builds reach 25 implementations,
including the selected clone, append and trap providers. The four
portable validator providers still need publication in the owner. A
fresh O0 build under the fixed-array server replays the same component
receipt and generated source. This 22-row snapshot predates the four
portable validator leaves and the cold frame prototype replay below.

The [validator provider publication test](draft/build/server/tests/bootstrap_first_block_validator_leaves_e2e.py)
extends that owner to 26 rows. Publication
`2abdc811632d220f4dd66473a6b6aa1803eba10c751bd6c18ee709eba6d59286`
retains the original 22 rows and combined stdlib import. Its four exact
portable capacity, stride, signed reader and layout providers pass
ordinary verification. Cold File and SQLite builds reproduce 29 selected
bindings at O0 and O3. Each checks 36 capacity, 260 stride, 1,280 signed
reader and 773 layout observations. The portable validator probe resolves
all five ordered calls and reaches the mandatory whole-body gate.

The [frame preflight](draft/build/server/tests/bootstrap_current_frame_preflight_e2e.py)
loads both the I/O and append declarations from this same publication.
File and SQLite now agree on append query
`e6b3c6db3e84155e7f189864100e89472c97103f907570062190ba8058f0b413`.
The query binds the paired-frame append site and exact selected proof.
Both stores retain the frame refusal and report the missing local
validator and renderer implementations. The I/O-only fixture still
reports the append prerequisite as unresolved.

The [cold 26-row frame preflight](draft/build/server/tests/bootstrap_first_block_frame_preflight_e2e.py)
restores the expanded compiler owner against the exact combined stdlib.
File and SQLite reproduce all four conditional I/O, ownership, window
and append query identities. The tests check atomic refusals for missing
stdin and write declarations, the archived frame with missing full
validator and renderer providers, and a changed paired-window bound.
The published 26-row selection remains intact after every proposal.

The four-export stdio fixture also republishes against this exact
combined stdlib and replays all four calls at O0 and O3 in both cold
stores. Its exports and VersionHash `f70491ea…` are unchanged. Its
selected stdlib input and affected proof contexts are refreshed.
The fixed-array server build also replays the combined closure and all
four stdio calls at O0 and O3 in File and SQLite. The previous stdio
archive fails the call-obligation check in both stores without mutating
the catalog. Regeneration keeps the four implementation hashes,
VersionHash, imports and exact build inputs. Its derived obligation and
verification-run tables are refreshed.

The [projected host test](draft/build/server/tests/bootstrap_projected_host_stdio_e2e.py)
reconstructs the exact archived `run_frame` and checks all 13 prepared
replacements. The detached adapter uses the four current companion
symbols and propagates each outer `LlmlangError` while preserving the
inner frame statuses. Candidate `eb1dc5543fdc5bae5348eaf99af97abec570d9c08c4d1b8973152ed6473c3d42`
passes binary I/O, scripted error and reverse drop-order checks in cold
File and SQLite stores at O0 and O3. Both stores reject the previous
stdlib input under the same companion VersionHash. Controls change the
same-type acquisitions and independently omit error propagation at each
call. The detached validator and renderer are test callbacks. Ordinary
frame verification and the launcher's outer-error exit status remain open.

The [bounded detached frame composition](draft/reports/implementation-073-075-renderer-append-reservation.md#bounded-detached-frame-composition)
preserves that prepared wrapper and uses the existing callbacks to
connect the exact native validator and renderer comparisons with the
real selected stdio. In a cold File store, O0 and O3 reproduce four
byte-exact successful outputs and four rejections with empty stdout
and no renderer invocation. This comparison observes returning
allocations and leaves Stage 2 publication and proof open.

The [returning stdio check](draft/build/server/tests/bootstrap_projected_host_returning_io.py)
matches the selected build's actual Rust source digest
`b5839f792eb98b0abc75d07e1966813205ead778bc509613f404ab1ccd367914`.
For normal returns under the selected Linux requirements, all four
operations return their inner result in outer `Ok`. The read and write
veneers receive the length of the same supplied slice. On a nonempty
write suffix, a zero raw count becomes inner `WriteZero`. A positive
count is bounded by the request and leaves the updated cursor
representable. Rehashed changes to the source extent, zero handling and
selected writer fail. This result covers those returning provider calls.
The complete frame and process result still require separate evidence.

The authoring refusal now reports replayed evidence for the four
dependencies. It resolves the exact staged stdlib publication, checks
its Linux bindings against the requested interfaces and contracts, and
matches the nominal File used by both acquisitions and both transfers.
The two acquisitions must select descriptors 0 and 1 and agree on
cleanup. The diagnostic carries the selected provider import inputs and
the ownership, read and write proof query identities. Its scope is
conditional provider evidence, with the frame's caller proof still
open. The cold fixture also substitutes the proposed version and a
required interface identity to check that both mismatches reject
provider replay.

The [receive arithmetic check](draft/src/server/startup_frame/receive_proof.rs)
uses the same source prefix that requests the exclusive suffix. At the
loop head, `0 <= used < 1285` makes the suffix nonempty. The selected
reader returns a `Bytes(count)` value only for a strictly positive
successful transfer within the request. A checked sum of integer
inequalities proves `0 <= used + count <= 1285` and that the addition
fits the target's `USize`. Equality takes the source's full-buffer exit.
The other success edge keeps the cursor below capacity, interruption
leaves it unchanged, and EOF exposes only the bounded prefix. The
arithmetic query records the parsed source prefix and the selected
read query identity and result domain. An independent widened check
enumerates every allowed cursor and successful count for the 1,285-byte
buffer and a one-byte overrun at each cursor. The cold fixture also
rejects a changed buffer extent. The check covers cursor and slice
bounds under the selected read premise. Termination and the complete
frame's resource and renderer proof remain open.

The [dispatch checker](draft/src/server/startup_frame/dispatch_calls.rs)
retains the exact proposed validator and renderer pins across both
branches. The two-record path validates the helper and caller in order
before either render. It preserves the helper mode, caller arity,
empty-output guards and final append. The single-record path validates
its whole shared prefix and renders in caller mode. A proposed local
provider must retain the exact unified signature and required contract.
The stock fixture reports both archived pins as missing unified
providers. The cold authorship probes reject a changed validation
condition, renderer mode or append operation. A checked prototype
supplies neither the callee's proof nor the frame's native build.

Two exact private validator dependencies now have named text and retain
their source signatures and empty contracts. The capacity helper
`5209a0ce…` has BodyHash `1ea40dc9…`, and the checked stride helper
`40241c20…` has BodyHash `bd54fe05…`. The test independently encodes
both complete bodies, verifies the arithmetic, checks that a changed
stride has a different identity, and restores and executes both rows at
O0 and O3 from cold File and SQLite stores. The temporary witness makes
the private helpers callable for 295 independent observations per
build. The complete validator, renderer and frame publication remain
separate integration requirements.

The actual `5719c493…` layout loop resolves the re-keyed leaves
`37de9364406ac9ae8346eb35557242d30784be671f5a2d6ece265a380c28f0a3`
(stride) and
`7e78603ed7132d8b439a73660e497eab5f9fbee3197ef57f8c4bdbfd9ff812cd`
(signed byte read). The linked byte projector checks the signed reader's
unified identity and original contract, the shared input binding and the
I32 value operand. The focused projection test extracts the real
`input, last` condition, independently builds its AST and checks its
BodyHash and the refusals for an archival pin, another contract, a
different operand type and an exclusive view. The stock-source probe
also checks three arithmetic implications and two counterexamples.
In particular, `0 <= index < count <= 256` proves that the stride
call reaches its arithmetic return, `offset <= 1279`, `last <= 1283`,
and `end <= 1284`. Losing the count bound or shortening the input
makes the corresponding negative path reachable.

The full `5719c493…` scan now captures the checked stride outcome in
the existing Result match. The ordinary stride declaration still returns
I32. The checked direct-call signature commits to observing its success
or checked error. The Ok arm binds the I32 offset, and the Err arm
returns zero before the reader can run. Native lowering matches the
provider's actual checked result. The stock bounds make the stride
failure unreachable. The native lowering test injects an overflow
result at that branch to check recovery independently of the stock
provider's arithmetic proof.

The stock scan publishes as
`e73407dc02d4c2c0644b34e186a58d2eac39d07c5179fe86afee709efbc6546c`
with independent BodyHash
`246af525d052d995242c13824ce545d272bf0146480b897f4c55a7e720d21ac8`
and VersionHash
`f104b2f2a7b003d43e72b3da656bd37e46fafbbcd178cbea8ea679f4a5d24971`.
MCP verifies the exact named projection and two call-compatibility
edges. The layout proof checks the initial cursor, the continuing
invariant, the checked arithmetic bounds and the final exact length.
Native build requires that proof under the current toolchain. Cold
File and SQLite restores retain the named text and the same O0/O3
build inputs. Each build runs 1,029 independent length/count cases.
Changed pins, altered overflow behavior, removed or changed Err arms,
changed bounds and a false contract fail closed.

The real consumer `8dc9f7c8…` reaches the checked capacity tuple
in the typed projector after projecting the slice length, upper bound
and proof-required `USize` to `I32` conversion on the guarded path.
The separate layout branch projects the shared input and checked
count narrowing to the exact named layout provider. Its resolved
body, signature, target, provided contract and both downstream
pins are checked. The branch rejects the old implementation pin,
a different contract, an exclusive loan and an uncast count.
Its isolated branch projection has BodyHash
`73fe79dd31b0f99c165284e5fac864904802cd22af47930ceeaab119938d702a`
under the independently assembled AST witness.
With all four active provider pins substituted in the archived source,
the comparison projector accepts the complete prefix through the
header and layout rejection checks. The outer loop now projects the
checked record offset. Its successful arm rejects a negative payload
before widening that same `I32` to `USize`, and its error arm exits
without producing an offset. The narrowing of the record index to
`I32` relies on the successful layout and loop bounds. This guarded
join is comparison-only. The projector now also passes that same
offset back to the exact signed reader as `I32`, preserving the shared
byte view. A negative result exits before the opcode binding. The
reader's successful payload is an unsigned byte widened to `I32`, so
the following `I32` to `U8` conversion preserves the byte on the
nonnegative path. Canonical comparison checks the adjacent stride,
reader and guard and rejects a substituted offset or changed guard.
The comparison also projects the four operand reads, the two
prior-kind reads with zero fallback, the guarded opcode dispatch and
the nested callee-arity match. The opcode cases become a flat sequence
of conditional branches. Each tests whether an earlier arm was
selected before evaluating its pattern and guard. A selected branch
performs its original writes and computes the kind before setting the
selection flag. The final rejection runs before the kind is used.
This keeps the full validator projection within the regular stack
budget. The typed body round-trips the full source with the active
pins and agrees with 18 fixed frame outcomes in the test evaluator.
That evaluator supplies independent capacity, layout, stride and read
functions. Eleven isolated dispatch cases also distinguish selected
writes, guarded fallthrough, unknown opcodes, and nested arity
rejection without evaluating an out-of-range operand read.
The complete canonical envelope round-trips with BodyHash
`5fea4848435da4f3cf5837036cba40b307235c3ebc97f40a099eded75e6d8676`.
The exact ordered reference occurrences are both capacity calls,
layout, stride and signed read. The comparison checks the operand
identities, conversion modes and shared-input roles for these sites.
Changing the validated final kind predicate changes BodyHash.

The test-only Rust emitter consumes that typed body and preserves
checked matches, conversions, arithmetic, index bounds and local
writes. At O0 and O3 it agrees with the archived source adapter on the
same 18 frame outcomes and six scripted traces. Both forms use the
same independent capacity, layout, stride and reader fixtures. The
traces compare the result and every ordered provider argument. A
capacity error or failed payload still reaches the second capacity
call. A stride error or negative offset stops before reading and a
negative reader payload stops before the next record. The native
comparison is bounded evidence under the fixture provider semantics.

The [archive comparison](draft/src/server/bootstrap_validator_comparison.rs)
uses the complete stored body and emitted Rust for the portable
`8dc9f7c8…` implementation. It checks four original outgoing and two
incoming obligations. Both capacity sites retain the same archived
requirement. A temporary projection context permits the existing typed
parser to check the original provider bodies. The comparison restores
all four archived pins in the canonical body and records BodyHash
`a6f3d372e5067afc93c5b0a1252b0dfd56a40a5fb2d1c5a160bd8646c17121ae`.
The checks reject substitutions in the source and keep the comparison
form outside active package admission.

Cold File and SQLite O0/O3 verify the exact capacity and layout
providers in VersionHash
`f1d64ee9c70aae07b3f6d6dc8c87f9f655d3cd146f440cd1ef2689ba1fb77eb4`.
Each build replays 1,029 layout cases and 1,289 pairs of capacity
calls, including lengths 0 through 1285 and signed boundary controls. The frame-bound
queries verify the header and four operand offsets after successful
capacity/layout checks, and find counterexamples when the exact
layout or count guard is omitted.

The [prefix certificate](draft/src/server/frame_validator/header_proof.rs)
replays the active validator source, its typed body and the four current
portable providers. It binds certificate query
`eb03c6abfd05a86735903606102694f8525942717947a408fbc279b01e710a3e`
to the extracted length guard, two capacity calls, 11 header reads and
count calculation. The checker verifies all 1,276 consecutive surviving
lengths using quotient bounds and independently generated layout ends.
Exactly 256 lengths pass the layout bound. The test rejects missing or
altered certificate rows, a changed guard, a changed provider, and proof
replay against different source bytes. The evidence covers the prefix
through the layout decision. The whole-body and native correspondence
requirements remain open.

The [ordinary scalar join comparison](draft/src/server/frame_validator/ordinary_join_comparison.rs)
checks the exact no-error capacity and stride providers before changing
their consumer shape. The capacity candidate evaluates both calls in
the original order, then checks each result with its own return guard.
The stride candidate rejects the negative sentinel while the offset is
still signed. Both forms round-trip through named scalar text and the
record codec and pass their O0 and O3 native boundary cases. Reordered
or skipped calls, substituted operands and stale provider identities
fail. Query `b07776cfb717a7957585458285e64d71dd8b27a9d03fa2bab2e443f512d664ea`
applies to these fragments under the exact provider proofs. The complete
candidate below composes those joins with the signed reader comparison.

The [signed reader comparison](draft/src/server/frame_validator/signed_reader_comparison.rs)
passes the guarded I32 stride result to the exact signed reader. A
separate widening is checked against the four operand positions in the
archived body. The test replays the exact layout, stride and reader prerequisites, checks
all 32,896 admitted count and index pairs, and compares the reader at
signed endpoints and the byte boundaries 0, 127, 128 and 255. Controls
refuse a changed call operand, sentinel, window or stride.

The [complete ordinary comparison](draft/src/server/frame_validator/ordinary_body_comparison.rs)
preserves eager capacity calls, guards the same immutable ordinal before
its I32 conversion, and preserves the accepted stride in both forms.
It widens the stride for byte access and forwards the original I32 to
the exact borrowed reader. The exact reader's successful byte domain
supports the U8 conversion after rejecting a negative result. Changing
the ordinal ceiling in the recovered typed body fails canonical validation.

```mermaid
flowchart LR
    A[Guard the immutable ordinal] --> B[Call exact signed stride]
    B --> C[Reject negative stride]
    C --> D[Widen the same stride for byte access]
    C --> E[Pass the original I32 to the exact reader]
    E --> F[Reject negative result and narrow to U8]
```

The comparison binds BodyHash
`8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65`
and typed-emitted Rust digest
`6d3e3b97409678c148cfcf8d27b9e8c91506a63069ed759f6f6f97af9dd4a980`
in query `57ec29668bda783170c0d466bcee1a3b668b63885297b40b8be9b5c4bd314611`.
The original body, two projected source forms and emitted typed body
agree with all 18 independent outcomes at O0 and O3 under the same
four selected providers. The test rejects ordinary persistence of this
candidate. Full per-site proof, publication and compiler bootstrap
remain open.

An [independent structural correspondence check](draft/src/server/frame_validator/ordinary_correspondence.rs)
reconstructs the original checked joins from the ordinary source and
checks the unchanged remainder of the canonical text. It reprojects both
bodies and binds distinct BodyHashes, all five call occurrences and the
exact returning provider facts in query
`2cce7fba1c04033c57ebaa9d2d1707396ce43b2aa9add27a933adee6358439d1`.
The controls reject changed capacity order, a changed reader operand or
identity, and an altered state store outside the replaced blocks. The
correspondence covers the two checked source transformations under the
retained provider facts.

The [ordinary header access check](draft/src/server/frame_validator/ordinary_header_access.rs)
derives the eleven direct shared-input reads before the layout call.
It binds their typed paths to the length guard, the two ordered capacity
calls and both early returns. Query
`168728e26e22df77cfdfa94643353e97c45ec2c9fd31dabff2ca996ec2e4d359`
uses the exact new body, language registry and selected provider facts.
Each offset is independently checked at all 1,276 lengths that reach
the header. Reordered capacity calls, a read before both guards,
changed rejection, an out-of-range offset and changed provider facts
fail the corresponding checks. The layout call is the end of this
header scope.

The [ordinary signed-prefix check](draft/src/server/frame_validator/ordinary_prefix_bounds.rs)
rederives numeric and shared-read bounds from the new typed body and
the same exact provider facts. After successful layout, each ordinal
is in 0 through 255. The checked stride puts the original signed reader
offset in 4 through 1,279 with at least five input bytes remaining.
The selected reader's successful result fits U8. Query
`fdce27bc76afbdf218ea3f8ecd20dc234c05588389f87f41c7f6438ad68baecb`
binds the typed paths, call occurrences and Linux widths. An independent
running-sum replay checks all 32,896 count/ordinal pairs and all 256 byte
results. Changed guards, conversion widths, borrow roles, call pins
and provider facts fail the scoped checks. The result starts at the
returning layout check and ends at opcode narrowing.

The [ordinary record and tail check](draft/src/server/frame_validator/ordinary_record_access.rs)
reuses the earlier arithmetic for the 13 remaining record accesses,
one clearing write and one final read. It classifies the sites on the
ordinary body's own typed paths and checks both strict loop guards and
unit steps. Query
`b21bc488a9293a802b174760c085d947d1882ee206789cc30f67cf861879d9da`
binds the new prefix, loop paths and checked witnesses. The replay
checks all 256 layout extents, including 2,796,160 clearing guard
states. It rejects obsolete paths, an access moved before the signed
read guards, a changed clearing site and an unconditional clearing
loop. Bounds now cover 26 direct indexed sites on this ordinary body
through the separate header and record checks. Opcode state semantics
and ordinary admission still require evidence for the new body.

The same replay independently checks the ordinary body's block-state
initialization, ordered open and close transitions, clearing store and
unit increments. Query
`87f5c1e808a343ad09e298c54df799a8ebc32dd7603294ff82e767ef5e817a84`
binds the state paths to the new prefix and indexed-access queries
under their 256 supported counts. The guards and writes are checked
on the ordinary body, and the old body's facts cannot supply them.
A canonically valid nonzero clearing store is refused. The claim
covers block-state bounds and progress between continuing records.
Opcode outcomes, native runtime effects and complete verification
remain separate.

The [ordinary dispatch correspondence](draft/src/library/canonical_ast/frame_validator/dispatch.rs)
checks the 25 ordered arms against the independent archived rule table
using the new header and record paths. Query
`4d1235cc1b283cdf910451e11110c55aedde9bed980c6ff6dda2a573a4d6626a`
links the exact ordinary body and its block-state query. The replay
checks the typed guards, local updates, selection order and final return.
An altered dispatch guard and cross-use of the old and new subjects
are rejected. The result is structural correspondence under the
checked prefix, bounds and state premises.

The [shared dispatch reader](draft/src/library/canonical_ast/validator_dispatch_source.rs)
and [shared cell reader](draft/src/library/canonical_ast/validator_cells_source.rs)
preserve short-circuit guard order, fixed array width, and matched read
and write indices. The [ordinary named reader](draft/src/library/canonical_ast/ordinary_validator_source.rs)
replays the complete formatted candidate using the actual four resolved
provider declarations and their borrow roles. It produces the same
canonical bytes and typed BodyHash
`8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65`.
The [comparison](draft/src/server/frame_validator/ordinary_named_replay.rs)
rejects a missing signed reader, a changed borrow role, and a changed
narrowing guard. Storage, verification and native admission remain open.

The [named Protobuf comparison](draft/src/server/frame_validator/ordinary_named_record.rs)
independently rebuilds the same body from canonical version-1 LLMLang
text under query
`861f49c1ddb0216c825e20d74417143cb78c9eea40362bbdb456bb310b97e16e`.
It checks the exact owner, Linux target, signature, contract and four
provider declarations. Controls reject incorrect owner or target,
changed pins, mixed AST and text, and unknown wire fields. A separate
control verifies the ordinary package's comparison-only refusal.

The [conditional control replay](draft/src/server/frame_validator/ordinary_control_coverage.rs)
binds the exact named body's seven current checks and the selected
provider rows to query
`d0cbf1b3a15c4794a46f0e09641d8e51446c455d177e25f2a6e0c84a99f04dd1`.
It checks all 13 early false returns, the final Boolean, both loops, and
five ordered direct calls. Changed exits, final values and call pins
refuse. This initial composition assumes the typed providers return
normally under their checked site premises.

The [layout source totality replay](draft/src/server/frame_validator/ordinary_layout_totality.rs)
binds the exact layout, stride and signed-reader bodies to query
`b160f16372a2751020e3b6233f662fb7b1d32da5f27ae01223892170b1b71201`.
The [independent length oracle](draft/src/library/canonical_ast/frame_validator/layout_totality.rs)
checks all 331,788 combinations of 258 count classes and 1,286 byte
length classes. The source returns 1 exactly at length `4 + 5 * count`
for count 1 through 256 and otherwise returns 0. Each continuing step
decreases the ordinal variant and leaves the shared input unchanged.
The control replay includes this source fact under query
`10fd109878b4a9ec6cc9018e3aa414c4bb399cf006c2c2df87889186a6ba8d55`.
The [linked Rust provider comparison](draft/src/server/frame_validator/provider_native_correspondence.rs)
checks the four selected provider bodies and their checked result ABI
under query
`bbc75f8d68a8dc3ff97867640eb18686806fcbbea963f46e7737d42d06068044`.
The comparison rejects altered sentinel, length ceiling, stride
multiplier, reader bound and selected reader at the layout call.
The [Linux assembly comparison](draft/src/server/frame_validator/ordinary_native_assembly.rs)
passes the exact candidate through the ordinary native lowering in a
test context. It uses the real source symbol and checks five calls to
four selected providers and both layout edges. Assembly query
`64108f7d90483f45c51e1dad614ea62c22e4699a13488c58cf076ca993399317`
binds the checked source and ABI. Independent O0 and O3 executable
observations
`88a772ffd360ce40a45f604d9b69ac11b7d6ad7d13352c50b35dc31145adb2db`
and `df6eeba609f057b744755d430f641fcfc02bc27b513fda9906a6df99aa31397a`
bind the fixture input, linker settings and exact Linux ELF artifact.
The ordinary authoring and storage gates still refuse this candidate.

The [blocked verification receipt](draft/src/server/frame_validator/ordinary_verification_receipt.rs)
reopens the exact named record around native assembly and compares the
body, signature, contract, target and provider scope. Receipt
`01d021427cd253770298643c6ea2f587cea6d35483e96fa1edc2dd978d4be2fd`
records `slice_len` at `/body/statements/0/initializer` as the first
unsupported projection in the current Verification IR route. The
authoring route still requires portable scope. Rehashed mismatches in
the receipt do not pass the checked staging and assembly correspondence.

The [shared-slice prefix check](draft/src/server/sequence_proof/validator_length.rs)
projects the first three statements from the same typed body. It models
the length with `seq.len` of the exact shared byte parameter and uses
the Linux `USize` representation limit in query
`c514c3b9fd380c382a3a2f9f257f78827d6ed6e5b448541afc02f11c340b6ab5`.
The solver checks that a length
which passes the early return fits `I32` before the proof conversion.
The typed execution oracle counts the bytes independently on 40 short
inputs. A query against another slice yields a counterexample. The
[header composition](draft/src/server/frame_validator/ordinary_header_access.rs)
links that result to the actual capacity provider's two guarded calls.
Query `dae41532c813a2bced98a84ea8d93c525e607fd119b04a5736303cdcf3ed6413`
checks `9 <= length <= 1284` on fallthrough and all 11 direct reads of
the same slice before the layout check. Substituting `length + 1` or
dropping the lower guard produces a counterexample. These checks emit
no production Verification IR or whole-body proof. The blocked receipt
rekeys to `9899384058fc307bc87c1a8e7e6844435526d1b94ae54eb809255b576a486cdb`
with the composed evidence and reports the same earliest unsupported
production projection.

The [record prefix composition](draft/src/server/frame_validator/ordinary_prefix_bounds.rs)
links the same slice and capacity checks to the checked layout, stride
and reader providers. Query
`59e4557fdd4ee3f8b1aed47534be62e7dcccc794cbe862b9d53624d1f3174931`
checks that successful layout establishes `length = 4 + 5 * count`,
that the ordinal produces the corresponding in-bounds stride, and
that the reader returns the byte at that position. The record checker
reuses the checked count and index binding identities. Changing the
layout extent, using the ordinal as a byte offset, or removing the
layout guard gives a counterexample. The blocked receipt with this
composition is `ca88cd2f167f67895a0eefa4606ac99a611a6358b21d0ed51902e52a79b151d7`.
This evidence does not admit either loop or the complete validator.

The [ordinary authoring preflight](draft/src/server/frame_validator/ordinary_vir_preflight.rs)
now attaches the typed shared-slice prefix to the refusal for the exact
Linux owner, body and four local providers. It reopens the named record
and reports the first residual at `/body/statements/3`, the minimum
capacity call. The ordinary full-body Verification IR still fails at
`slice_len`. Receipt
`602a7da09eb304649b33afb09002debab984189fee277f8bb6d2463b921986d3`
records both boundaries and the exact diagnostic wire digest. It
compares the ordered calls reopened from the ordinary body and all four
provider rows against the diagnostic. The ordinary authoring test verifies that the
refusal leaves all staged tables untouched and that wrong or rekeyed
providers receive no exact diagnostic.

The next structural projection reuses the same ordered capacity checks
as the conditional header proof. It records `(9, narrowed_length)` and
`(narrowed_length, 1284)`, each exact provider reference and the false
return when its own result differs from 1. Changed call order, result
families, bindings and guards refuse this projection. The first
unprojected header read is now at `/body/statements/7`. Blocked receipt
`da1a68ba7ed276b0ec1df3740bc3327eb00010541b142f9e648660e9aaa86a06`
retains the same full-body verification requirement.

Cold MCP authoring with the 26-row portable provider publication
reproduces the Linux ordinary structural prefix in both File and SQLite.
The same exact `8ebbc4d8…` body reaches the residual direct header read.
Wrong guards and targets fall back to refusal. All tested proposals
preserve the staged graph and workspace.

The extended structural projection also records the 11 direct reads of
that shared slice in evaluation order. Each conditional read retains its
short-circuit predecessors. The arity read follows the false edge of
the complete header rejection. It records the checked subtraction and
division used to form the record count, with the first residual at the
layout decision in `/body/statements/15`. The conditional header proof
reuses this projection and retains its earlier query identity. Blocked
receipt `e2e2f07a99a6aa444704607c9398349a543d498602839bdde5b470cdbe5530da`
binds the new structural diagnostic to the same exact named body.
Cold File and SQLite MCP replays report the same 11 ordered offsets and
layout residual under record digest
`e538d5f69793d0e283a3dc3625f1fa288fecf4eea3c8d63a54f5886965da511f`.
Both refuse the proposal with the original workspace and graph intact.

The structural projection now includes the layout decision. It records
the same shared slice, the record count's proof conversion from `USize`
to `I32`, and the early `false` return on a layout result other than `1`.
The existing conditional layout check consumes the same projected call
and preserves its query identity. Blocked receipt
`52e25d21adbdda1b6c8b16657546bb338d0f24f736b9d3f250cc8ed84e930c9e`
records the first fixed-array state declaration at `/body/statements/16`
as the next residual. Whole-body verification and publication remain open.
Cold File and SQLite authoring repeated this layout decision with the
same 26-row owner and the same named record. Changing its expected layout
status, changing the earlier guard, or changing the target refused the
proposal without a layout diagnostic. The original workspace and raw
graph survived all four proposals in each store.

The [typed initial extent obligation](draft/src/library/canonical_ast/frame_validator/vir_prefix/extent.rs)
checks the same immutable shared U8 length on the false edge of
`length > I32::MAX`. The local checker replays the source bindings and
guard polarity, then checks endpoint inclusion independently of solver
search. Under the well-formed 64-bit slice premise, the conversion at
`/body/statements/2/initializer` preserves the value in `[0, 2147483647]`.
The refusal binds the typed obligation to the exact named record,
signature, contract and language registry. The legacy sequence query and
the ordinary whole-body admission gate retain their distinct scopes.
The [entry sequence term](draft/src/library/canonical_ast/verification_ir.rs)
now derives that same length from the validated typed initializer and
its resolved signature. It binds the original shared U8 parameter
ordinal and the destination USize binding on Linux x86-64, then the
local checker replays the term against the source. Tests distinguish
two entry parameters of different lengths and reject a substituted
loan, a changed width or target, mismatching signature, exclusive
loan, reused destination or a suffix. This term preserves the
existing conditional obligation encoding.

The [typed header bounds](draft/src/library/canonical_ast/frame_validator/vir_prefix/header_bounds.rs)
retain all eleven reads in source order. Each obligation keeps the
input binding, exact index, branch polarity and selected capacity
references. After the checked length conversion, both surviving
capacity guards justify the minimum under their exact provider
relation for the same slice. The checker proves
strict in-bounds access at the minimum extent. The existing interval
oracle independently confirms each minimum extent minus index.
The checker rejects omitted, duplicated and reordered reads, an erased
short-circuit predecessor, changed guard polarity, a different provider
contract and a read rebound to another binding. The ordinary Linux
comparison binds these inputs and checked bounds in query
`636f3c36e92467170b493ed87d66eb848c1088687fb135dd7fe8a8a5e863c9ac`.

The [call inventory](draft/src/server/frame_validator/ordinary_call_inventory.rs)
walks the reopened canonical AST and checks all five paths and pins
before the authoring refusal reports them. The isolated receipt then
matches those references to its four selected providers. The dependency
inventory does not need the legacy scalar evaluator, whose full-body
projection still refuses the initial `slice_len`.
Cold File and SQLite replays agree on extent obligation
`515f0e91e4d492a935f698eb78ac28100365fb3ffad03c65ad9917302240a97d`
for the restored 26-row owner. Both retain the atomic refusal and leave
the current workspace and raw graph intact.
Blocked verification receipt
`9d3b9e60bf5ea0201065c537b85f38a2c499c95f28032e086b7a38bf3bca7a07`
binds this local extent obligation to the existing whole-body refusal.

The [ordinary numeric replay](draft/src/server/frame_validator/ordinary_numeric.rs)
classifies all 17 arithmetic sites and nine proof conversions on the
current typed paths. Query
`0f40db45921da8c3784c7eaec8fec2c13c83cd486fdb1692429bc710ad1a4564`
links the checked header, signed prefix and block-state facts to the
existing interval checker. It uses the guarded ordinal for narrowing
and the original signed stride for the reader. The Linux representations
and exact operation inventory are checked. Missing or repeated sites and
reusing the old ten-conversion inventory fail.

The ordinary loop-state comparison connects the two distinct 256-element
arrays, their exact initial values, and both checked increment paths to
the selected layout provider, signed prefix, record and tail bounds,
and block-state checks. The replay binds the exact record and clearing
writes and confirms that both loops appear in the independently walked
control inventory. It rejects a changed initial element, guard, or
increment. Conditional identity
`08950657ffa95cf5e6698a1da0fe55bc7a339fe82eba5f2559e9f0f34a287fa5`
applies to the named Linux subject and its selected providers.

The [loop-open comparison](draft/src/library/canonical_ast/frame_validator/dispatch/loop_open.rs)
joins the exact `w` arm to the closing memo, record store and outer
increment. With a true arm guard and the checked pre-state, the new
block starts at the next record, ends at the checked target and closes
with `e`. It writes zero to the current kind slot and preserves the
other kind slots and the mutable array. The separately executed AST
controls cover both supported endpoints, six declined guards, a
changed effect and a count bound of 257. The linked Linux comparison
binds this conditional step in query
`5bb5a8aa92d787a43fc299b76b7e7889f56e9c283e437ead5a5057195099d2b4`.
The [branch-open comparison](draft/src/library/canonical_ast/frame_validator/dispatch/branch_open.rs)
checks the neighboring `b` arm under its own exact guard. The new
block starts at the next record and closes with `r`. The transition
preserves `saw_exit` and every cell other than the current kind slot
written by the outer body. The typed evaluator exercises successful
opens at counts 4 and 256 and seven declined guards. The replay
rejects a changed closer write and a count bound of 257. Its
conditional query is
`3b57d98e38d178ab6439ea95b0dc226353671cfa086592ca0ec7d3333108061c`.
Ordinary whole-body admission still requires complete VIR and VCG
correspondence over the remaining transitions.

The [ordinary MCP boundary replay](draft/build/server/tests/bootstrap_ordinary_validator_boundary_e2e.py)
reopens the exact Linux named candidate and probes the ordinary
verification path and publication record codec. At `ef95251a…` the
legacy scalar converter refused `slice_len(input)` at
`/body/statements/0/initializer`. The
publication codec separately classifies borrowed direct calls and byte
sequence comparisons as comparison-only. The local entry-length term
and header obligations still apply to their own claims. Whole-body
projection and storage admission require separate evidence.

The ordinary verification route now derives a [whole-body typed VIR](draft/src/library/canonical_ast/verification_ir/frame_validator.rs)
from the exact Linux named record. The original shared U8 entry
parameter supplies the 64-bit length term. The false edge of the length
guard justifies the initial I32 conversion under the existing
well-formed slice premise. Short-circuit operations lower to lazy
selection, including dispatch guards and their ordered reads. All five
calls retain their exact signatures and contracts. The verifier checks
the provider rows before binding them into the VIR identity.
The cold File and SQLite replays agree on VIR digest
`f87bfe8141026a8cc994269227328651f88c7ce78800eb8a733c733cad1c13b8`.

The same projection carries both fixed arrays, local and element
updates, the two strict loop guards and their bound-minus-counter
ranks. It reuses the conditional bounded-state checker and the
independent 25-arm dispatch correspondence. It enumerates the
obligation sites for 23 reads, three writes, 17 checked arithmetic
operations, nine conversions, five calls, four conditions for each
loop, and 14 Boolean exits. This inventory provides inputs for VC
generation. The initial conversion check and the bounded-state result
retain their own premise scopes.

The [ordinary source checker](draft/src/library/canonical_ast/verification_ir/frame_validator/source_check.rs)
uses the same typed VIR on the normal MCP authoring route. It covers
the 64-bit slice extent with four intervals. The over-I32 interval
returns before narrowing. On the other three intervals it checks both
ordered capacity calls against their exact scalar source relation.
Only lengths from 9 through 1284 continue. The checker threads the
same shared loan and its narrowed length to the exact borrowed layout
and signed reader calls. It checks all 256 layout continuations and
32,896 record positions with the current stride and reader rows. The
layout witness independently compares 331,788 length and count
classes against its closed-form result.

The checker evaluates the ordered guards and checks conversions,
arithmetic, reads and local writes on each possible continuation.
Both owned arrays start initialized, and each element update preserves
the element type and length. The record induction widens mutable
scalar state and checks the actual ordered dispatch over that state.
Both loops keep a stable bound and advance one unit on continuing
edges, which decreases their bound-minus-counter rank. The outer
normal exit reaches the final Boolean. The result establishes source
safety and normal Boolean return under the established well-formed
shared U8 slice premise. Widening array contents and merging dispatch
states leaves the exact acceptance relation outside this result.
The [ordinary verification route](draft/src/server/frame_validator/ordinary_vir.rs)
binds its deductions to the exact provider rows and the profile-bound
whole-body VIR identity. At `4ddf793e`, the cold MCP replays agreed
on source-check digest
`7cabf409a426ff38e6f80d6f2d984bc607d0cccc29b830266fd18f4d48bacb38`.

The [ordered correspondence checker](draft/src/library/canonical_ast/verification_ir/frame_validator/correspondence.rs)
now pairs the reopened typed named source with the actual VIR on the
ordinary MCP authoring route. It checks the operands, evaluation order,
branch polarity, loop measures, mutation destinations and return
values. It pairs 178 statements and 1,343 expressions and consumes
all 79 obligation sites and five exact call occurrences in order.
This includes sites inside declined dispatch guards. Named parsing,
canonical typing and the resolved provider source witnesses are
inputs to the check. The checker consumes the producer's outputs
without rerunning the VIR lowerer or its site enumerator. It checks
the capacity results at `/body/statements/3/initializer` and its
successor call. Lengths
0–8 produce `(0, 1)`, lengths 9–1284 produce `(1, 1)`, and lengths
1285 through I32 maximum produce `(1, 0)`. Larger lengths return
before either call. All three rejecting intervals have a checked
false exit. The 256 actual layout continuation pairs must satisfy
`length = 4 + 5 * count` in order. A missing or reordered operation,
wrong provider pin or operand, reversed guard, omitted obligation,
or changed Boolean result fails the checker. Renaming the capacity
binding from `minimum` to `checked_minimum` in a separate ordinary
MCP request kept the same implementation hash. Its named-record
digest changed from `e538d5f6…` to `93da2edd…` and its correspondence
digest changed from `84767d15…` to `136fff71…`. Both named forms
reached the publication refusal.

The [independent frame grammar](draft/src/server/frame_validator/ordinary_acceptance.rs)
uses visible record values and a scoped block model to derive
acceptance for the exact typed source replay with the four checked
providers. The source evaluator agreed on 204 accepted and 872
rejected frames. The corpus exercises every admitted opcode,
short-circuit guard declines, closure and invalidation of local
values, and both final Boolean outcomes. The grammar comparison is
separate from the source check for safety and termination and from
the native O0/O3 comparison.

The [dispatch transition checker](draft/src/library/canonical_ast/frame_validator/dispatch/transition.rs)
checks the exact source together with the previously paired VIR and
pinned providers. The ordinary authoring path binds the loop ordinal
to the stride call, the signed stride to the shared reader and unsigned
offset, and the signed byte to opcode narrowing. The count comes from
the checked layout edge. The checker matches all 25 guards against the
[record grammar](draft/src/library/canonical_ast/frame_validator/dispatch/transition/grammar.rs)
in order. Tests start at the first `p` guard at
`/body/statements/23/body/22/statements/1`. Its input-arity and padding
tests feed the dependent reader-kind choice. Each arm has an empty
decline branch. Once an arm commits a kind, the selector suppresses
later membership and payload reads. The grammar compares each accepted
payload's ordered writes and kind. It also checks the early false
decisions for wide allocation bounds and callee argument kinds.

The common continuation checks the closing memo and closer filter
before dispatch. The guarded clearing loop writes zero on the half-open
interval from entry start to the record ordinal. It preserves all other
cells and the mutable array. The continuation then writes the new kind
at the ordinal and advances the index. The
[Lean laws](draft/build/library/tests/fixtures/frame_dispatch_transition.lean)
check first-match behavior, short-circuit demand, record geometry,
pointwise clearing, the masking of stale writable bits, scope invariant
preservation, both decreasing ranks, and the final kind read for
arbitrary model states. The Rust matcher checks the premises' source
shapes on the named-source route. Its receipt records the law source
digest. Lean 4.36.0 checked the laws independently with the reported
axioms `propext`, `Classical.choice`, and `Quot.sound`. A closed-interval
mutation of the clearing law failed kernel checking. Rust controls
rejected reordered selection, a write on decline, missing selection
commit, a wrong register arity or kind, and changed clearing bounds,
memo or store targets. The authoring route runs the Rust checks
without starting Lean.

```sh
lean draft/build/library/tests/fixtures/frame_dispatch_transition.lean
```

The [entry composition check](draft/src/library/canonical_ast/verification_ir/frame_validator/entry_composition.rs)
establishes the base case at `/body/statements/23`. It ties the
11 ordered header read sites and their checked short-circuit edges to
the original shared loan. It uses the checked layout relation for the
exact `length = 4 + 5 * count` survivor pairs and derives each
`4 + 5 * ordinal` offset from the actual stride result in the source
transfer check. The record prefix must reach dispatch at each of the
32,896 in-range offsets. The verifier checks all 256 zero kind cells
and all 256 false writable cells in the typed initializers before
widening, and pairs the zero ordinal and closed block with the
independent grammar's empty visibility and absent scope.

The [entry composition laws](draft/build/library/tests/fixtures/frame_entry_composition.lean)
check the header against the reference profile table, then relate dense
cells to visible values and the numeric block state to the reference
scope. The successor proof preserves untouched future cells and
visibility after writes and clearing. The induction carries this
relation from entry across arbitrary record lists, including early
rejection and the final integer-kind test with closed scope. The
grammar-action premises in the induction are the opener and loop-exit
guards checked on all 25 source arms by the dispatch matcher. The
ordinary route pins both law sources and checks the exact typed
premises. The optional Lean check supplies the model laws while the
source/VIR pairing and provider checks establish the artifact link.

The independent grammar replay agreed on 6,038 initial and continuing
record snapshots and on 204 accepted and 872 rejected frames. The
snapshots compare visible kinds, writable flags and normalized scope
alongside each final Boolean. Negative controls
reject missing or nonempty initialization, changed count or offset,
reordered reads, and substituted provider pins or contracts. An
initialization mutation also fails kernel checking. The Lean 4.36.0
axiom reports list `propext`, `Classical.choice`, and `Quot.sound`.

```sh
proof_dir="$(mktemp -d)"
lean -o "$proof_dir/frame_dispatch_transition.olean" draft/build/library/tests/fixtures/frame_dispatch_transition.lean
LEAN_PATH="$proof_dir" lean draft/build/library/tests/fixtures/frame_entry_composition.lean
```

The [Rust item checker](draft/src/server/frame_validator/ordinary_rust.rs)
replays the pinned source already paired with the VIR against the
parsed Rust item. It checks the original shared slice and arity,
the ordered arguments and error propagation at five calls to four
exact providers, array initialization and access, short-circuit
guards, two loops, three stores and fourteen Boolean exits. The
candidate lowering evaluates store values before evaluating the
index of the local array, as required by the VIR. The selected arrays
are local bindings and all three index operands are local reads.
The archival comparison retains its original emission.

The proof-only replay at `be9e343d` bound candidate item digest
`d6d4d97fb3b4f29d27ef7d82c3ef35746b5773d0ddf5cf92c12edd086d5b4bb8`
and correspondence digest
`e7ad05bacf014a77ac1f2f271fc9ef9bf146699db9646c96c17a51c75f18c4b3`
to the same named text, source proof and exact provider rows. The
checker traverses 178 source statements and 1,341 expressions. Its
scope is parsed Rust syntax for the pinned body, using the standard
Rust meanings of the checked operators, primitive conversions, slice
access, and `Result` propagation. The corresponding linked test checks
the emitted validator item and the four independently specified
provider bodies from the generated Rust file. Controls change the
borrow role, entry slice, provider pin, propagation, short circuit,
loop, store order or exit result.

The [ordinary linked-output check](draft/src/server/frame_validator/ordinary_output.rs)
runs after native assembly of the exact named Linux row. It checks
the validator and four provider items in the complete Rust input,
including their root-module bindings, the shared entry ABI, the selected
export, the checked result type and the resolved validator and provider
edges. The receipt binds the raw Rust SHA-256, checked item, provider
evidence and canonical named-record digest. The compiler checks the input
bytes against the receipt before writing its Rust source.

The authoring operation stages the exact named Protobuf row on the
normal cloned workspace and resolves the selected Linux closure before
persisting the edit. An edit without selected linked output fails within
that clone. `verify_workspace` and `commit_workspace` replay the ordinary
output check. Import checks the reconstructed publication and its linked
output before activating it. Build checks the actual emitted input again.
The record codec accepts only the exact named validator in this profile.
Owner validation, source replay, provider selection, the existing
verification report and the publication closure still gate admission.

The ordinary MCP test committed VersionHash
`fe489d9e624bb5c095dab9a6be26e2a88f0d6483ed27d86a71d387ab7950d06f`.
Verification, commit, fresh File and SQLite imports and both build
levels reproduced linked receipt
`df67b3cdfc1582ef709135ef38153f7d7fc80e9a6a8f0ec26646b20a1ceb776b`
over generated Rust SHA-256
`9d28fa8f2ea9426e162feb2d525ef300c1661a1d6db5f77155dfe22552368bd0`.
The test recomputed the named Protobuf digest from the committed dump
and compared the restored full row, including source identifiers and
implementation identity. Each catalog called the real package export
for seven accepted and eleven rejected frames at O0 and O3 on Rust 1.85.1.
That replay observes the compiled artifact on those inputs. The
correspondence check is scoped to the Rust translation unit and the
established source and provider semantics.

The negative edits cover a missing provider, a stale reader pin, a
changed ordinal guard, the two portable proposals, and an unselected
validator. Failed edits preserve the workspace revision and raw tables.
The native controls reject changed provider and validator items, a
wrong selected export, and compiler bytes changed after checking.
Both cold catalogs reject a corrupt validator block and preserve the
pre-import catalog. U128 still requires the ordinary `run_frame`
binding and its exact caller and renderer integration. The validator
publication does not rebind the archived callers.

The portable re-pinned body `5fea4848…` still returns the whole-body
verification refusal. The named Linux candidate has ImplHash
`5534422dc4fc447b61e081b87a6bd5ca230683d5b72977663e695602c36a616a`,
BodyHash `8ebbc4d8…`, and the same diagnostic named-record digest
`e538d5f69793d0e283a3dc3625f1fa288fecf4eea3c8d63a54f5886965da511f`.
The [whole-body comparison test](draft/src/server/callable_source.rs)
replayed seven accepted and eleven rejected frames at O0 and O3 under
the exact four providers. The linked assembly digest is
`6f163f4c9d84da4ad7160609f16b975e16d9778efb524460b4e0bc93447173af`.
The blocked receipt
`55baff2862bffba4cafaa41b51305f4a02e30a3bc670dcc0407f154f77134412`
binds the checked Rust item in the MCP refusal to the same item in the
linked test and the isolated named-record round trip. Re-sealing with
stale Rust item or correspondence evidence fails replay. The prior
receipt
`2cbe78dacdea0ecfd77d6ae6a4052b95739b192f1b570a3030d064fa1551cfc7`
binds the entry composition to the same named record and exact
provider rows. Re-sealing it with a stale entry-composition digest
fails replay. The earlier receipt
`2b18caf6ec59517eca8ed79751144b10a935195e40cb89a905c7b7253295d363`
also binds the checked dispatch transitions to the named record and
native comparison subject. A re-sealed receipt with a stale dispatch
transition digest fails replay. The prior receipt
`57e81e80381a89ce6aa300ca88e8e22565526c658dfadb049fd72e237e195f65`
binds ordered correspondence and the profile-bound source deductions
to the unchanged named record, native comparison subject and provider
rows. Re-sealed receipts with stale correspondence or source-check
digests fail replay. The earlier source-check receipt
`22252239c0ab96a5b63d646ac9e3f165c8520bf67ecd1226def081e87f2295bc`
binds the safety and termination deductions to those subjects. The
prior blocked receipt
`a56743da99f0e94e9379e34618781cd4d728dba50c65262db68768dcc735f4af`
binds the whole-body VIR digest to the same named record and native
assembly subject. The earlier blocked receipt
`9d3b9e60bf5ea0201065c537b85f38a2c499c95f28032e086b7a38bf3bca7a07`
records the legacy converter boundary.

In the earlier refusal replay, cold File and SQLite restored the exact
26-row owner `2abdc811…` and agreed on all five proposals. The entry-composition digest was
`daec0964a0aedd5d8b5898504bc0832cf4d49fc766ebc8220114bf3619a627d2`
and its law source digest was
`f8c413c0d0bd861c1b7a67af543296236e29f70b79b91845100af717633a4474`.
The checked dispatch transition digest
was `50967fbb6b7badb75307039f387903b33120bc2c1433a4e1d5436e63e65534a9`
and its law source digest was
`102932534edc16be2ee14ed9a8d0be6088304e079338de1d25f23db0ca26e4ab`.
The exact named source produced ordered correspondence digest
`84767d15afca6ddaba81611a5fa9c0c37c39c777f794b8573cafa3750ef1e423`
and source-check digest
`90dcce2e8a36882d7e1d85ea22729854e176501cc6130ad52cd781d83e9be977`.
The checked portable source still
returns the whole-body refusal. The Linux named proposal includes the
checked source correspondence, source results and Rust candidate
item. At that revision it still required checked ordinary package
linkage and named publication evidence, and the separate record codec
refused the proposal.
The stale signed reader pin, changed ordinal guard and portable submission of the
Linux candidate also refused. Each attempt preserved the workspace
revision and raw tables. Subsequent verification and commit selected
the original 26 rows, and O0/O3 builds retained the original export
closure and generated-source digest.

Use the retained first-block and [validator-provider](draft/build/server/tests/bootstrap_first_block_validator_leaves_e2e.py)
archives to reproduce the ordinary MCP replay.

```sh
python3 -B draft/build/server/tests/bootstrap_ordinary_validator_boundary_e2e.py \
  "$daemon" "$first_block" --leaves "$validator_leaves"
```

For the earlier checked-block body `5fea4848…`, the
[record-access certificate](draft/src/server/frame_validator/header_proof.rs)
binds query
`f0c3c2d6c618ce4eeec42aa2ade899b9ec4bf373803f2dbe82fcaabc6331af87`
to that body's prefix and exact typed loop state. Independent replay
checks all 32,896 admissible record positions and all 256 byte values
for the indexed local reads. It verifies four input operand reads,
seven byte-indexed local reads and two current-record stores. Mutations
change a path, index, extent or witness bound, or remove or repeat a
site. The proof is scoped to those accesses through the loop. Clearing,
final reads, opcode semantics and native correspondence are separate
obligations.

The clearing and final-access certificate adds query
`872cf8e9f2002276d7107716b06edfc58d473f375116336335ea678452df1ff6`.
It keeps the exact prefix and record-access queries and checks the typed
paths for the clearing write and final read. Replay covers 2,796,160
loop-guard states and all 256 final indices when the final read is
reached. The clearing indices are at most 254 and the final indices
are at most 255. Together the three certificates cover all 26 classified
direct indexed sites. Prior-kind semantics, complete loop behavior and
native correspondence still need evidence.

The conditional progress certificate binds the typed source's strict
loop guards, final unit updates and exact return paths to the three
memory queries and the checked state and numeric premises. Query
`4c859456aff2c746e1d954f0d753c01df7695f130eabd2b3d0ff9f36c4ea9890`
checks that `count - index` and `index - cursor` each decrease on the
respective continuing edge. The independent widened-integer replay
covers 32,896 record states and 2,796,160 clearing states. Re-keyed
numeric premises, a removed exit path, a changed increment and an
incomplete witness are rejected. Termination still depends on the
helper and checked-operation premises. The certificate does not
establish opcode semantics or correspondence to native output.

The [prior-kind certificate](draft/src/server/frame_validator/kind_proof.rs)
checks that all seven guarded lookups use positions strictly before
the current record whenever evaluated. Each lookup has 32,640 prior
index pairs and 32,896 non-prior pairs in the model. The mutable lookup
in the `s` arm additionally short-circuits when the observed kind is
zero. Query `6c42607c87cf17ad27dd95fcbc04551aad672562711e21a66f8ca2493453c963`
checks 8,486,912 pointwise slot transitions for retaining an earlier
kind, clearing an interval and installing the selected current kind.
It pins the exact selected byte for the five tested lookup arms and
rejects re-keyed provider or state premises and removed lookup paths.
The interval model uses the existing count, block-state and helper
premises. Other opcode behavior, complete state reachability and
native correspondence still need separate checks.

The [callee-arity check](draft/src/server/frame_validator/call_opcode_proof.rs)
binds query `2c86728e51458f18c196129f789dab786b478e75ab55697881dcf0c9e4fa60b9`
to the exact typed `C` arm and provider identities. The replay derives
one outcome for each of 4,096 classes formed by the four arity groups
and the ten Boolean observations used by the arm. An independent table
checks 3,968 skipped cases, 108 rejections, 20 integer selections and
eight guarded reads of the third operand's prior kind. The checked
model includes combinations that surrounding invariants may exclude.
Re-keyed changes to the arm or provider evidence and omitted witness
rows fail replay. The scope is the selected arm's behavior under the
declared observations.

The [binary-opcode check](draft/src/server/frame_validator/binary_opcode_proof.rs)
replays the typed `+-*` and `<=` arms under the same provider
identities and the existing frame and prior-kind premises. Query
`01f492f3ba6624829b394d6504fd0ce58586eeb828cc5aabd92ec193c1f18dcc`
covers all 256 opcode bytes and 32 combinations of selection, guard
profile, trailing-zero and integer-kind observations. The independent
transition table checks 8,184 unchanged states, six integer selections
and two Boolean selections. Replay rejects a missing case, a changed
result or assignment order, re-keyed provider evidence and a changed
guard. The finite partition also includes observations that surrounding
invariants may exclude.

The [mutable declaration check](draft/src/server/frame_validator/mutable_opcode_proof.rs)
replays the `m | n` arm with exact selected providers and guarded
prior-kind and record index premises. Query
`a75bcdca2417e1d4c7a97c132d82885d9b71d910d525f96e4fb23f7dacee0c04`
compares 12,288 guard observations with an independent table and finds
one selecting combination per opcode. For each selected kind, all 256
indices and two complementary mutable-bit arrays give 1,024 checks of the
complete resulting state. Only the current record becomes mutable.
Changed provider identity, guards, source kind, write index and assignment
order fail replay. The result covers the local arm under its premises.

The [wide-allocation check](draft/src/server/frame_validator/wide_allocation_proof.rs)
binds query `f824de0e3d02caa05a1641c22bf7ad3bd0beabc7a0a096523f5fb5edd545ecd9`
to the exact typed `A` arm and the selected validator providers. It
checks 256 profile bytes, 4,096 guard combinations and all 65,536
operand pairs against independent big-endian decoding. The arm
accepts capacities 1 through 1,285 and rejects larger and zero
capacities. It also proves the archived renderer's high hexadecimal
index is at most five when the renderer reads the same operands from
that validated record. Changed capacity bounds, operand order, guard
and byte selection exercise rejection. The record correspondence and
the rest of both functions remain separate evidence requirements.

The [selected-helper native comparison](draft/src/server/frame_validator/active_native_comparison.rs)
derives the actual Rust and resolved call edges of the four current
helper providers through ordinary native lowering. Query
`072784acc59dacd090422f6bef83c85274c7ef5d058fab7e9de60fded585e162`
binds that output, the complete candidate and separately translated
source items, and their five ordered checked calls. The fixture verifies
the exact provider types and propagation paths, and rejects changed
helper pins, selected output and candidate Rust. At O0 and O3 both
items agree with the frame corpus while invoking the actual selected
providers. The fixture does not publish the validator. Extensional
opcode correctness and ordinary whole-body native admission remain open.

The unified-conformance server's MCP authoring boundary replays the exact portable
`(input: ByteSlice, callee_arity: U8) -> Bool` candidate before refusing
publication for missing whole-body evidence. It reports the canonical
body, language and target identities, the five ordered call sites and
the four resolved provider identities with their body, signature and
contract hashes. Each provider's stored named text must replay against
its semantic body. The layout dependency must in turn resolve the
same stride and signed reader. The two capacity sites remain separate
even when provider obligations share an identity. An altered body,
archived pin, nonempty contract or nonportable target fails before
this unresolved-evidence response. The authoring transaction includes
the contract, function, public interface and binding. Refused
transactions leave the workspace revision and all raw SPG tables
unchanged in the authoring store and in cold File and SQLite stores.
The preflight reports correspondence and dependencies. Whole-body
verification and native admission remain open.

The memory-bound preflight extracts 26 direct access sites from the
exact canonical body. Each site links to its AST path and records its
access role, extent and typed index class. The independent archived
source recount checks 11 header reads, four operand reads, seven
byte-indexed array reads, one final-slot read and three array writes.
The signed byte call remains an indirect provider obligation.

| Direct access | Conditional bounds used by the checker |
| --- | --- |
| Header | The successful capacity checks yield at least nine input bytes. The header uses offsets zero through three. |
| Operands | The layout gives `length = 4 + 5 * count`. The record guard gives `record < count`. With stride `4 + 5 * record`, the last operand is at least one byte before the end. |
| Operand-indexed arrays | Widening an unsigned byte yields `[0, 255]` for each 256-element array. Prior-record validity requires separate evidence. |
| Record and clearing writes | The current index is below `count <= 256`. The inner guard keeps the clearing cursor below the current index. |
| Final slot | `1 <= count <= 256` puts `count - 1` in `[0, 255]`. |

The integer checker records extrema and minimum distance to the extent
for every site under these explicit premises. The report binds the
capacity, layout and stride premises to the ordered provider sites and
the loop premises to the exact AST. The checker relies on exact AST
validation and its integer endpoint calculation. Provider conformance
and proof that the premises hold along reachable paths remain required.
The preflight status does not discharge those premises or authorize
publication. [Typed access extraction](draft/src/library/canonical_ast/frame_validator/memory.rs) ·
[Conditional integer checker](draft/src/server/frame_validator/memory.rs) ·
[Independent source recount](draft/build/server/tests/unified_launch_arguments_e2e.py)

The preflight replays typed facts for the same resolved provider
bodies. Capacity returns `1` exactly when its lower argument is no
greater than its upper argument. For record indices `0..=255`, the
stride check validates the multiplication and addition separately,
giving `0..=1275` and `4..=1279`. The signed reader's negative and
out-of-range branches return `-1` before any indexed access. Its
successful branch reads one unsigned byte from the original shared
input and widens it to `I32` without writing. The layout derivation
checks the recurrence through the last record. It retains the exact
stride and reader identities as premises, whose ranges the checked
leaf bodies supply for this preflight's AST scope.

The same report ties every direct access to its guard in the pinned
validator body. Both capacity outcomes precede header accesses. The
layout rejection precedes the record loop and the final slot read.
Operand accesses follow both the checked stride and the nonnegative
reader branch. The clearing cursor is guarded by the current record.
The report records those eight paths and checks the relevant
dominance regions for all 26 direct accesses. These scoped facts
support the conditional bounds calculation. Whole-body admission also
requires complete safety coverage and checked native correspondence.
[Provider and path checks](draft/src/library/canonical_ast/frame_validator/)

The numeric check visits the 17 arithmetic sites and 10 proof-mode
conversions of the exact typed validator in dependency order. The
report preserves each AST path and typed operand source. Its integer
checker verifies source and result representations, strictly positive
division operands, and the range of each intermediate. For example,
the division by five consumes the checked result of `length - 4`, and
the addition of the second operand consumes the checked result of
`first * 256`. It distinguishes these ranges by the stage that
establishes their premises.

| Operation | Checked range at that stage |
| --- | --- |
| Length narrowed to `I32` before the capacity calls | `0..=2147483647` from the first length guard |
| `length - 4`, then division by five | `5..=1280`, then `1..=256` after the capacity calls |
| Checked stride and the four direct operand offsets | `4..=1279` for stride and at most `1283` for an operand offset |
| Record and clearing increments | At most `256` for the record step, `257` for the opening guard's `index + 2`, and `255` for the clearing step |
| Wide operand multiplication and addition | At most `65280` and `65535` before the source's `1..=1285` guard |
| Signed opcode narrowed to `U8` | `0..=255` after the signed reader and negative-result rejection |
| Last kind index `count - 1` | `0..=255` with the checked count |

The independent source recount checks operation counts, widths,
operand dependencies and intermediate intervals. Controls change the
arithmetic, introduce a zero divisor, exceed the target width or
reference a future site. The arithmetic report is scoped to the
canonical AST and the provider and guard facts carried by the same
preflight. [Typed numeric sites](draft/src/library/canonical_ast/frame_validator/numeric.rs) ·
[Integer interval checker](draft/src/server/frame_validator/numeric.rs)

The state check binds initialization, the closing flag, the two
openers, clearing, and final record writes to exact AST paths. At the
record-loop head, `0 <= start <= index <= count`. An inactive block
has zero end and closer. An active block has `index < end < count`
and an `r` or `e` closer. The closing flag is saved before dispatch
and uses `end == index + 1`. Only inactive blocks can open. Closing
clears earlier slots before the current kind write and resets end and
closer. The diagram shows continuing paths after the guards succeed.

```mermaid
stateDiagram-v2
    [*] --> Inactive: Initialize
    Inactive --> Inactive: Advance without opening
    Inactive --> Branch: Open b with a forward end
    Inactive --> Loop: Open w with a forward end
    Branch --> Branch: Advance before end
    Loop --> Loop: Advance before end
    Branch --> Clearing: Reach r at the end
    Loop --> Clearing: Reach e at the end
    Clearing --> Inactive: Clear prior slots and reset
```

The bounded check covers each allowed record count. `count - index`
decreases on continuing record steps, and `index - cursor` decreases
while clearing. The cursor stays at or below the current index and
the reset precedes the current record write. The check relies on the
layout's count range and makes no claim about the full accepted frame
language or native correspondence. [Typed state checks](draft/src/library/canonical_ast/frame_validator/state.rs) ·
[Independent archived transition controls](draft/build/server/tests/unified_launch_arguments_e2e.py)

Preflight prints the full validator's named syntax, reparses the result,
and compares its entire typed AST to the original projection. It also
checks that formatting is idempotent. The source round trip covers the
eager capacity tuple, guarded opcode matches, ordered alternatives, and
nested block results. The MCP comparison changes whitespace and adds a
comment, then requires the same diagnostic and canonical source in the
author workspace and after provider restoration in File and SQLite.
The rendering preserves named syntax, including integer literal spelling
and explicit grouping. This check establishes correspondence for that
preflight rendering. A
durable body record still needs its own checked reconstruction before
storage or build admission. [Compound formatter](draft/src/library/named_function_text/compound.rs) ·
[Preflight replay](draft/src/server/frame_validator.rs) ·
[MCP controls](draft/build/server/tests/unified_launch_arguments_e2e.py)

The typed dispatch check records how the header selects feature levels
and verifies all 25 ordered opcode rules, the unmatched-opcode
rejection, the current kind write, and the final integer-kind test.
It checks the operand conditions for each rule, including the mutable
target of `s`, the prior kind at the third operand of `d`, `G`, `W` and
`C`, and the zero-, one-, and two-argument cases of `C`. For loops it
checks that `w` clears `saw_exit`, `x` sets it after the exit-target
test, and `e` requires it. The dispatch fact composes with the checked
count, access, arithmetic, and block-state facts under the exact
provider premises. An independent source recount checks the order and
paths and rejects an incomplete report. [Typed dispatch check](draft/src/library/canonical_ast/frame_validator/dispatch.rs) ·
[Independent opcode recount](draft/build/server/tests/unified_launch_arguments_e2e.py)

The comparison projector preserves eager left-to-right
evaluation of both capacity calls. Each checked outcome is observed in
its own Boolean binding before the conjunction decides the original
`(Ok(1), Ok(1))` and fallback arms. The isolated typed projection
replays 112 argument/result traces with an independent scripted
provider, including an error from the first call followed by success
from the second. Active pins, payload, rejection and both operand
positions are checked. The [native witness](draft/build/server/tests/unified_launch_arguments_e2e.py)
extracts this exact source match, checks both selected calls and
substitutes the native capacity symbol through a single tracing
adapter. Each cold File and SQLite build at O0 and O3 tests the
restored provider against the independent interval `9..=1284`. An
additional 112 observations per build script success, failed tests
and provider errors to check both calls' order and arguments
regardless of the first result. A short-circuit conjunction loses the
second call on a first failure, and reversing the tuple operands
changes the trace even when both return success. These are controls
for the source match and its native witness.

The same test pins the archived validator source before checking a
conditional block-state invariant. After the layout and capacity
checks, there are 1 to 256 records. With a block open, its start is at
or before the current record and its end is after that record and
strictly below the record count. The opening arms establish this
invariant, the regular step preserves it, and the closing arm clears
only prior record slots before dropping the active end. Eleven Z3
4.13.3 queries cover initialization, array indices, branch and loop
opening, clearing and progress. Four satisfiable controls remove the
strict end bound, omit the reset or cursor advance, or allow the
outer loop to write at index 256.

A Rust adapter executes the archived validator body against the four
restored helper symbols at VersionHash
`516381c9b26155224fbe24423a7c96cf3c3fe0202df20a20df29bea85705f2ab`.
The test-only package exposes the same stride and signed reader
bodies so the adapter can link them. The adapter
maps scalar aliases and slice length to Rust and requires the two
direct scalar calls to return successfully. Each cold File and SQLite
build at O0 and O3 runs 545 cases covering all complete record counts
and truncated records, branch and loop cleanup, writes through mutable
bindings, and the guarded third operand. Twenty-four cases reuse independent
expectations from the [archived scalar validator](draft/build/server/tests/bootstrap_scalar_own_validator_e2e.py)
and the [C11 comparison](draft/build/server/tests/bootstrap_c11_validator_scope_e2e.py)
for arithmetic, mutation, storage, borrowed reads and local calls with
zero, one or two arguments. The cases also reject
incorrect header arity, unsupported callee arity and a third operand
that refers to the current record. Four further traces per build
record one stride call followed by one signed read per successful
record. The Rust adapter injects a second-record error, a negative
offset, or a negative signed byte before comparing the call prefix on
rejection. Another 265 observations check the restored stride and
signed reader, including all 256 byte values, the last valid byte,
negative and out-of-window offsets, empty input, and the same stride
offset presented to a shorter view. The arithmetic model and Rust
witness are independent of the unified projector and its admission
path. The separate typed native comparison preserves
`ArithmeticOverflow`, `DivisionByZero`, and `InvalidInput` on O0 and O3.
Its scripted providers verify that layout and reader errors propagate,
that capacity and stride errors produce `Ok(false)`, and that both
capacity calls retain their order. Isolated overflow and division by
zero fixtures check the distinction between checked arithmetic errors
with overflow checks enabled. The defensive indexing and narrowing
observations exercise violated provider premises. [Typed comparison emitter](draft/src/server/callable_source/validator_native_comparison.rs) ·
[Native comparison harness](draft/src/server/callable_source/validator_native_harness.rs)

Whole-body proof, durable named-text replay and production native
lowering from the unified AST remain open. This witness adds no equivalent body to
U018.

The exact receiver validates each borrowed frame before calling
renderer `bcf4453a…`. Conditional checks establish the record windows
and the renderer's high hex digit after the validator's wide allocation
guard. A 14-byte frame carrying capacity 4096 gives digit index 16
without that guard. The renderer exposes an empty contract, so that
caller-side evidence is insufficient for independent admission.

The typed source comparison now preserves the shared literal choices
for `indentation`, `inner` and `outer` in the exact archived renderer.
Each branch records its byte contents and length in the same
temporary, and the condition reads the existing Boolean binding.
A closed Linux x86-64 witness selects one complete immutable literal
view, then calls the exact `stdlib.to_vec` requirement once and
returns the new owned vector. Its named text replays the same
ordered branches and call reference. This covers the static literal
selection used in the renderer.

The [cold replay](draft/build/server/tests/unified_framing_vector_e2e.py)
published witness VersionHash
`022779f4ef3103c128f22f4456a6492f589886cdacf97aeeb56c20ab77142535`
with clone implementation
`2586a4057dfe353139650e34f95ac01cb28ed18d4efc279fd853a9e82444f628`.
File and SQLite at O0 and O3 each compare six outcomes across two
archived choices and a binary/empty choice. Each case also mutates
the returned vector and checks that a subsequent call still returns
the original bytes. Missing requirements, wrong scope, mutable or
partial views, changed conditions and unsupported contracts fail
closed. The witness adds no equivalent body to U018.

The comparison projector also lowers the archived header's six
ordered tuple patterns to Boolean and byte equality branches.
The reads override selects its literal directly. Only the other
branch captures `helper` and then reads `input[3]` once before
testing the saved values. The source is restored through a named
syntax round trip. An independent AST evaluator compares the seven
literal outcomes over both Boolean values and all 256 arities
(1,024 cases), including an empty buffer on the override path.
Changed tuple patterns, added guards and partial or mutable views
are refused. The header projection remains comparison-only.
Full renderer admission still needs checked frame bounds, record
rendering, named replay and a caller contract.
The inventory also reaches the suffix view in framing's
`b2879250…`, whose shared literal choice now projects.

The renderer's hexadecimal digit expressions retain remainder in
the AST with the original `U8` or `USize` width. A positive
same-width literal divisor keeps this comparison fragment defined.
For the byte form, widening to the array index type stays after the
remainder. The fixture checks all 256 byte inputs against the exact
hexadecimal alphabet and checks six `USize` values including the
largest Linux x86-64 value. It rejects zero, runtime and wrong-width
divisors and signed inputs. Changing 16 to 15 changes BodyHash.
Unified FUNCTIONS refuse the new forms at both staging and
publication. The existing `U64` decimal emitter retains its
previous guard and admission.
The comparison also projects `&left` and the other named fixed byte
arrays passed to `stdlib.extend_from_slice` in `bcf4453a…`.
It retains the array binding as the origin, derives the whole range
from the array's type, and keeps the exclusive vector destination
first. The two- and three-byte cases match an explicit range over the
same array. A shorter range has a different BodyHash. Mutable views,
bare arrays and non-byte arrays are refused. The specialized call
continues to require the existing exact named path for publication.
The comparison now projects the guarded opcode match that selects
the result annotation. It reads a plain immutable byte binding,
tests each arm's byte patterns in source order, and evaluates the
guard only after a matching pattern. A false guard proceeds to the
next arm. Each branch selects a complete shared byte literal and
the final unguarded wildcard covers all remaining values. The
independent evaluator compares all 256 opcodes with both guard
inputs varied across their relevant cases (1,024 observations).
An overlapping arm observes guard fallthrough, and an empty-input
control checks that a nonmatching arm skips its guard. This is a
typed comparison fragment.

The renderer's operator choice preserves the byte comparison and
both shared literals. The allocation length choice preserves its
byte comparison, lossless byte-to-`USize` conversions, and the
checked arithmetic in each branch. The comparison tests all 256
operator bytes and 50 length cases, including the maximum wide
value and both sides of the narrow/wide selection. A division
with zero divisor in the unselected branch checks lazy evaluation.
The wider arithmetic range still requires the separate validator
premise before use as a hexadecimal index.
The operator match also preserves the wildcard's early return
through the exact empty-vector clone requirement. Its literal
arms stay ordered and the final miss returns before a shared view
is bound or used. The comparison checks the three operator strings
and the fallback over all 256 byte values. It checks both clone
references in the projected body and observes their input bytes
with the independent interpreter.
The final append materializes the inline three-byte array once
as a fresh local, in source element order. It passes the exact
shared range `0..3` to the existing provider. The fixture compares
its AST with an explicit local and rejects mutable, non-byte and
wrong-provider variants. The archived five-byte inline form
keeps its existing AST.
The frame arithmetic independently checks the outer cursor
invariant `offset = 4 + 5 * index` under a validated record count.
Initialization, the checked update and the final hexadecimal
indices are separate Z3 queries. A unit-step mutation produces a
counterexample to the cursor relation. These are conditional
arithmetic results and do not admit the renderer under its empty
contract.
For comparison, the outer `offset < length` loop derives a separate
positive-stride measure and retains the checked `offset += 5`
and `index += 1` assignments. The measure requires a strict
counter comparison, an invariant bound, exactly one top-level
positive literal stride, and no continuing path that bypasses
the update. The inner byte loop retains its unit-step measure.
Unified publication refuses the comparison stride.
The complete archived source projection and the [independent typed reference](draft/src/server/bootstrap_renderer_reference.rs)
produce the same
BodyHash `719388ae866ca3ad6b6f1762fa4d3eb865b6c4d0b87b4a3bbeac0b1bc9d77953`.
The reference assembles the header, loop bindings, ordered opcode
dispatch, append operands, and final fragment using authored AST
constructors. It shares canonical normalization and exact archived
provider identities with the candidate. It derives the body
independently of the callable-source projector.

The [archived native correspondence test](draft/src/server/bootstrap_direct.rs)
checks the complete emitted renderer against stored source after
inverting the supported vector and slice-length call wrappers. It
checks the archived signature and the two exact callers and vector
requirements. Changed stride, shortened clone view and missing
caller or append edges are negative controls. The inventory
requires this source-to-emission check before the full BodyHash match.

The [remainder-site comparison](draft/src/server/bootstrap_direct/renderer_remainder.rs)
uses that same typed body and actual emitted Rust. It checks three
`U8` and nine `USize` remainder indices into the immutable
16-byte hexadecimal alphabet. Each `U8` site widens after the
remainder. The exact emitted subexpressions at O0 and O3 each pass
12,288 digit observations against an independent low-nibble oracle.
Controls change the divisor, width, cast order or literal suffix.
The unified archive gate continues to refuse these comparison
remainders. High digits, source bounds and whole-renderer admission
remain separate proof requirements.

The [current renderer identity check](draft/src/server/startup_frame/renderer_identity.rs)
replays the exact archived source with canonical `USize` spelling.
The archive projector reproduces the original typed body and matches
three clone and 96 append occurrences against the retained typed
requirements. The same source still fails the ordinary counted-loop
rule, and unified storage refuses the comparison remainder.

The opt-in test restores the real compiler and stdlib VersionHash
`c7c297008525df5dd9bcaa18549fa2e3b7cc8992ad6883f7fd55057684b6de63`
and checks `to_vec` binding `2586a405…` and `extend_from_slice`
binding `9293088e…` with the existing sequence verifier. Both
provider body conformance and public refinement must
verify for the same selected package inputs. A stale publication,
missing interface and changed source each fail exact replay. The
result covers provider identity and ordered vector operations. The
same test passes on the separate builtin, stdlib and compiler
publications. The renderer still needs durable named text and its
own frame-safety evidence before publication.

The [counted renderer comparison](draft/src/server/startup_frame/renderer_counted_comparison.rs)
rewrites the exact archived outer loop to count complete records with
a unit step and derive `offset = 4 + 5 * index`. The inner byte loop
retains its existing measure. The candidate BodyHash is
`6d4d8767559e548d6ee85ef794df3f785b3b72d87d339bd3bf295bb2e6bceda2`.
The geometry test checks all 32,896 count and index pairs, each
five-byte record window, the exit offset and the final index's high
hexadecimal digit.

The test uses the selected archived validator to partition the input
corpus and compares the typed archive and candidate with independent
output for every admitted frame. The validator rejects all 595 original
renderer rows, admits eight of 563 wide-profile variants with
independently confirmed reference bytes, and admits seven of 19
validator controls. All 15 admitted frames agree on output. The 1,162
rejected observations remain outside the interpretation comparison.

The second test candidate removes the twelve remainders using
`x - (x / 16) * 16` on the already checked pure operands. It preserves
the three U8 conversions after digit selection, the nine USize index
expressions and all 99 exact vector-provider sites. The U8 oracle is
exhaustive, and the unsigned 64-bit check uses the quotient and digit
decomposition with endpoint controls. The typed candidate BodyHash is
`977b3a5da5d89a6bdca1a5703bde71caa073bea11b4f47a48b3bb907b2e4fb0d`.
Both native variants at O0 and O3 agree with the independent output on
the same fifteen frames admitted by the archived validator. The proof
scope remains the validated inputs and exact vector-provider behavior.
The library continues to refuse raw remainder admission, and the
candidate requires a durable named form and a whole-body safety proof
before active publication.

The [guarded renderer comparison](draft/src/server/startup_frame/renderer_guarded_comparison.rs)
checks geometry before the first header read. It accepts complete frames
of one through 256 records and returns an empty result when the geometry
fails. The local guards also return an empty result before a wide
allocation digit would exceed the hex table or a parameter byte would
overflow. The test enumerates the ten input sites and twenty-three hex
sites, compares 49 explicit output cases, and runs all 65,536 one-record
opcode and byte combinations with each operand set to that byte, at O0
and O3. Validator-admitted controls retain the reference bytes and the same selected vector requirements.
The checked body has hash
`18400befa664def4887f32158bb9fa020392c85ce1a53b5d4faf75ee945cc291`.
The guards guarantee local bounds for the checked shape. A renderer can
still return bytes for a semantically invalid frame, and the selected
vector provider's allocation and return behavior remain conditional.

The shared named formatter round-trips the guarded source, including
Boolean literal patterns in the header choice. `SemanticFunction` now
reconstructs the full typed tree and the same BodyHash from canonical
`USize` text and the two ordered vector requirements. Changing a retained
requirement rejects reconstruction of the recorded identity. Unified
storage rejects the named comparison and the comparison AST without its
text. The native provider and whole-caller verification remain open.
[Formatter](draft/src/library/named_function_text/compound.rs)
· [Named reconstruction](draft/src/library/named_function_text/byte_renderer.rs)

The [typed Rust comparison](draft/src/server/startup_frame/renderer_typed_native.rs)
emits the guarded renderer from that reconstructed tree with the Linux
x86-64 checked arithmetic and slice operations. It checks all seven
clone and 96 append sites against the two distinct archive-selected
symbols and their exact signatures. In the same executable, the typed
emission agrees with the guarded archive-derived witness for all 65,536
one-record pairs and with the independent oracle for all 49 explicit
cases at O0 and O3. Changed guards, vector roles and call-site
requirements fail before execution. Provider selection in the ordinary
publication path remains open.

The [active vector safety replay](draft/src/server/startup_frame/renderer_safety_comparison.rs)
checks the guarded body with the selected clone and append implementations
from stdlib `c7c29700…` and their independently replayed body conformance
and public refinements. Query
`a162367ce601542e0ddafcd66a235100259ad865d5ea622db53ac8773af59d9d`
covers 255 sites, including 33 indexed reads, 69 checked arithmetic
operations, 14 lossless conversions and all 103 vector calls. It checks
the two counted loops and the complete views they reach. Weakened
geometry or arithmetic guards and stale, swapped or absent receipts
are rejected. The query checks local safety under the selected vector
premises. Allocation and return effects and ordinary publication
remain separate.

A guarded [source authoring probe](draft/src/server/startup_frame/renderer_source.rs)
replays the same named body and comparison-only storage gate on the
ordinary change-set path. After refusal, the server compares the rejected
candidate's stdlib version and ordered vector requirements with the
current workspace before replaying provider evidence. The shared
primitive checker binds the clone's exact `builtin::trap` assumption.
The append evidence still assumes successful reservation. A change set
that changes the pin cannot receive a replay for the prior selection.

```mermaid
flowchart LR
    Source["Exact guarded source"] --> Gate["Authoring refusal"]
    Gate --> Match["Compare candidate and workspace pins"]
    Match --> Checks["Check selected clone, append and clone trap"]
    Checks --> Report["Conditional local safety and open append effect"]
```

Cold File and SQLite replays on the retained 26-row owner returned
diagnostic `b3b3809494b3dc68904713f364ab31eaebdd6a00dab727fabee71a8fbd72248e`.
Both reached the same 255-site safety check, exact vector bindings and
registered trap. Changing the target or geometry guard refused the
proposal. Changing the stdlib pin within the rejected change set refused
provider replay. Both stores preserved the workspace and published rows
after the refusals and daemon restart.

A second cold replay retains stdlib `c7c29700…` while selecting the
reviewed syscalls dependency `ebe46649…` in place of `553f96e3…`.
Both vector proofs replay under the new provider inputs. The local
guarded paths stay identical and the evidence is rekeyed to
`1ab00b7678429af89cf1bdcf0340e5a4370778f1c103f15d2bed99c9ad0ef13a`.

The [successful length replay](draft/src/server/startup_frame/renderer_successful_length.rs)
checks the typed loop bounds, all 103 vector-call paths and the
selected provider evidence. It sums checked append extents across
both loops and their possible branches. Query
`9e2f6a22bcfa85a4d481c2ca3f1085144a24d6ea2c1931be0fdc817dea573fed`
bounds one successful output at 164,931 bytes, including the initial
clone. Six early returns produce an empty vector. Using the separate
paired append replay, query
`11d6bb06fdff16c9c823df5f0c5ba7b8da97b876d58144e9166bacd66191d0c4`
bounds a successful concatenation at 329,862 bytes. Changed site,
loop and receipt inputs are rejected. Both bounds assume successful
vector allocation and append behavior.

The [detached native preflight](draft/src/server/startup_frame/renderer_joint_preflight.rs)
binds this length replay to the ordinary typed root, the selected clone
and append edges, and the exact registered trap used by the clone. Query
`23f7253e446e9cdc5dfb030870bd261a99eee84326868087bf9d37df1cfb63ac`
retains the ordinary `Result<Vec<u8>, LlmlangError>` ABI and compiles the
assembled Rust at O0 and O3. Negative controls change a selected edge,
obligation or proof input. Publication remains refused because the
append evidence starts after successful reservation and leaves failure
effects open.

With syscalls `ebe46649…`, the same native source and both compilation
levels replay under joint query
`e390862672065e8213ebda907be1228e2870223c560f61e51c987440edac8429`.
The single and paired length inputs rekey to
`71f53f46dfa4997e913c53412240dbc2708c45c701443ef0bd6fb0b8576914db`
and `ba31e5e7779d83c86191dedd7fda1c854ab4aad56d0e41908fe9d744f8feadc2`.
The original bounds and allocation premise stay the same.

The [detached executable control](draft/src/server/startup_frame/renderer_joint_execution.rs)
uses the same ordinary native vector providers and a private Rust caller.
Under query
`2ab6acb2fb9d6d1ee8e8eafd1a4dabdbaeb5ef0ad9a603d4224dbede7d41c3c0`,
both O0 and O3 compare 66,180 complete outputs and 805,504 expected
bytes per build. The independent inputs include 49 explicit guard cases,
595 standalone reference cases, and all 65,536 single-record
opcode/operand pairs. A changed expected byte fails the executable
control. The observed executions cover successful reservations.
Allocation-failure semantics and renderer publication remain open.

The same executable comparison also uses combined stdlib `03601845…`.
A minimal ordinary `bootstrap_rust_compiller` publication
`59907ea38eaf22b3681309eb8e32a34d18f73afaf4452334ac6101a5fd9980e0`
provides the exact typed vector requirements through the verified
`rewrite_prefix` caller. Query
`9723ca5cdc2d10e4d61c31234b9aa6827d47df0e572e90b437955e32280cce5c`
records 66,180 matching results per optimization with that selection.
The fixture publication covers the prefix caller. Its renderer
remains a separate detached executable comparison.

The same comparison replays against the 22-row compiler component
`cdaa867f8a40c6f2deb3a5694cc699e6be7b764bcadfe4f89fc6af04816eb306`
from the full first-block capture. Query
`0857dcb3c54e1e7c821e351d8c139ff2127dfe4942f84c61da2f0754646b970a`
binds that exact owner to the same 66,180 matching results and 805,504
expected bytes per optimization. The observed path returns successfully
with the selected allocation. The `Vec::reserve` failure premise remains
open for publication.

The [denied reservation observation](draft/reports/implementation-073-075-renderer-append-reservation.md)
reuses that exact assembled source and invokes the selected append
provider at `U8` in a separate Linux process. When a test allocator
denies the one watched 32-to-64-byte growth, the child ends with SIGABRT
at O0 and O3. Both a normal append and an empty append return in each
profile. The observation covers the direct provider and that allocator.
The full renderer's failure semantics still require an approved premise.

The [ordinary append publication replay](draft/reports/implementation-073-075-renderer-append-reservation.md#ordinary-append-publication-and-native-replay)
checks the same `9293088e…` implementation and its exact contract through
HTTP MCP in combined stdlib `03601845…`. It adds a cold publication
and native build control for U126 and a named-text immutability control
for U150. The U128 next dependency is a decision on the allocation
outcome at this exact append edge, followed by whole-body renderer
verification and durable admission. The selected validator, frame and
launcher still need their own publications before an ordinary Stage 2
build can run.

The [shared header projection](draft/src/library/canonical_ast/renderer_header.rs)
now handles the ordered Boolean and arity tuple, using the existing
expression typer and complete static byte views. On the branch that uses
the tuple, it captures the helper flag before the arity. The renderer's
archived, counted and guarded tests retain their exact BodyHashes after
the extraction. This supplies a reusable part of the durable reader.

The [shared byte-match projection](draft/src/library/canonical_ast/shared_byte_match.rs)
also serves the existing renderer frontend. It retains the ordered
alternatives, evaluates each guard only after a match, and keeps the empty
return in the miss branch. The same five renderer tests and both focused
match controls pass with the shared projection and unchanged candidate
BodyHashes.

The caller check also covers the detached pinned-renderer rewrite.
All four archived render calls use the same immutable view and
callee arity as their preceding validator calls. The paired path
requires both validation results before either render. Three
mutations change that requirement, the paired caller arity, or
the detached helper mode. Additional conditional Z3 queries check
the narrow allocation hex digit and the byte produced by
`b'0' + first` after the validator's arity guard. Dropping that
guard permits a byte overflow. The queries assume validator success
and do not supply a proof of validator success or a renderer
publication contract.

The [paired append diagnostic](draft/src/server/startup_frame/dispatch_calls.rs)
binds the checked source occurrence to the exact retained
`stdlib.extend_from_slice` requirement and selected Linux publication.
It requires both ordinary sequence proofs for that implementation and
includes the selected call binding, proof and assumptions in its query.
Replay passes with the selected provider in the Linux I/O-backed and
independent pure stdlib publications. A missing retained prototype and
an obsolete selection fail. This evidence covers the selected append
provider. The full caller still needs the ownership and output proof.

The [independent renderer corpus](draft/build/server/tests/bootstrap_renderer_reference.py)
decodes instruction records and constructs output text from opcode,
header, helper arity and block state. It supplies 595 observations
covering every byte opcode inside and outside a block, header and
arity choices, allocation boundaries, and record counts up to 256.
The correspondence test compiles the exact archived emission at O0
and O3 with overflow checks enabled. The candidate interpreter runs
the same cases through the complete typed AST with the two pinned
vector requirements. The observation is the final output bytes,
including empty returns. This bounded comparison supplements the
full BodyHash match. Frame-safety proof and native admission of
the regenerated renderer remain open.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib \
  archived_scalar_renderer_preserves_body_and_exact_calls -- --nocapture
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib \
  archived_renderer_candidate_matches_independent_frame_corpus -- --nocapture
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib \
  startup_frame::renderer_counted_comparison -- --nocapture
LLMLANG_ACTIVE_RENDERER_PACKAGES=/path/to/capture/packages \
  cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib \
    startup_frame::renderer_identity::active_frame_renderer_vector_links_use_verified_current_publications \
    -- --exact --ignored --nocapture
```

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib \
  shipped_renderer_header_keeps_ordered_tuple_observations
```

```sh
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/unified_framing_vector_e2e.py \
  draft/build/server/target/debug/llmlang-server --renderer-choice-only
```

```sh
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/unified_launch_arguments_e2e.py \
  draft/build/server/target/debug/llmlang-server \
  --launcher-package draft/build/server/tests/fixtures/bootstrap_rust_compiller --stock-receive
```

| Historical Linux interface | Implementation under stdlib 0.9.42 |
| --- | --- |
| `stdlib.io.stdin` | `ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1` |
| `stdlib.io.read` | `b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc` |
| `stdlib.io.stdout` | `4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb` |
| `stdlib.io.write_all` | `c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504` |

With the historical stdlib present, MCP still rejects the old exact
VersionHash `252c0f5b…` for a unified import. The projector's active
stdlib `250f2931…` resolves, and its export set lacks all four historical I/O
interfaces.

The [Linux I/O staging test](draft/build/server/tests/active_linux_io_boundary_e2e.py)
retains the exact `FileAccess`, `IoError` and `ReadOutcome` enum identities
and regenerates the Linux `File` declaration as `123cf934…` and
`TransferError` as `35214237…`. The `File` declaration remains move-only
with `dispose` and `linux_file_descriptor`. The four prototypes reach the
workspace with their original public contracts and exact current
signatures. The checked read source reaches the existing exact
`syscalls.read` version-pin requirement. A changed count or suffix
contract fails before that requirement. The two raw adapter candidates
remain comparison evidence for the verified ordinary-call route.

The same test publishes a separate move-only plain record `Result` with
exact declaration and Linux x86-64 layout pins. It restores the named
body and checks both outcome payloads on File/SQLite at O0/O3. Wrong
type, constructor, owner and reused parameter fail closed. The same
authoring tool derives the exact Linux File layout (8 bytes, offsets 0/4)
and TransferError layout (16 bytes, offsets 0/8) from their exact unit
enum fields. An independent calculation checks both LayoutHash and
TypeHash. The TypeHashes are
`570cadae3a9711b4677ca15f34378d01ef68dba2f7cec3e45049b784795c9e57`
and `ca4245abfffea4302f6662b5f128f2a00bc919e41f678732a5cb77ff37917fd6`. Explicit byte-order changes to the enum fields and payload-enum
layouts in this subset are refused. A File move still requires its
verified resource cleanup path. The shipped Linux cleanup
`stdlib.File.dispose` (`c5a8150d…`) calls `resource::release` on its
receiver with the exact `syscalls.close` provider `f110cded…`. The
release check requires the recorded Linux syscall 3, raw primitive pin
and descriptor-closing effect. Historical boundary `83e947b8…` records
these facts under the existing exact identities. The two proposed
read/write catalog entries do not cover this cleanup edge.
[Historical syscall rules](draft/packages/syscalls/contract_rules.json)

The shipped stdio acquisitions both use Linux `syscalls.fcntl`
`c930fee5…` under the historical boundary `afe38c12…`. The first
command is `F_DUPFD_CLOEXEC` (1030), with minimum descriptor 3 and
input descriptor 0 or 1. It acquires a fresh owner. `F_GETFL` (3)
reads the duplicated descriptor's access flags with zero as the third
operand. A negative result or unacceptable mode exits after
acquisition, so the owner must be released on those branches. The
source rejects `O_PATH` and requires the requested access or
read/write access. Cleanup calls `close` once on the taken descriptor
and never retries a descriptor that may already have been released.

For an active provider, compare the new I64 wrapper with the historical
number, operand order, Linux target and exact raw primitive. Verify the
command-specific acquisition and flag outcomes plus the close effect
at the new exact identities. Reuse historical facts as comparison
evidence. The owner approved the independent descriptor catalog with
`fcntl`, `close`, `open` and `openat` and its exact union with the
two transfer entries. Verification of acquisition and cleanup still
requires the actual call sites and selected provider.
[Exact review packet](draft/reports/implementation-073-075-linux-transfer-review.md)

The authoring check now verifies the shipped `stdin` and `stdout`
acquisition shapes and the unconditional `File.dispose` close shape
before resolving the exact syscalls package. It refuses a different
duplication command, stat query, mode mask, close provider or second
release. A Linux host witness independently checks duplication,
`FD_CLOEXEC`, the returned `F_GETFL` mode, and `EBADF` after one close
while the original pipe ends still transfer bytes. This observes the ABI
directly. It supplies no active wrapper admission or receipt.

| Exact identity | `fcntl` | `close` |
| --- | --- | --- |
| Historical ImplHash | `c930fee5b24eff685fac413254799c9a87339c1d349b5158a92ec136194830ed` | `f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd` |
| Historical FunctionSignatureHash | `b0687cd242b7bcad900bea0fa3934460b23e86db3dc90a963f7f7bc2dfe1c8d4` | `07a0a26887555c9a1f9fb3b9e323289603d9967ca8eee4b4720d42cda371b64f` |
| Historical InterfaceHash | `2fd100e287d682ac3cf6124d413a9260f6b60646d1e00a08dee9dee9b75cb8a0` | `26dffaf28d2476bee8eee5fa3f2979d4dba68c69351d9d457b466085dcbeb201` |
| Staged unified I64 FunctionSignatureHash | `d79452bcc02c739b17ea6de435850793746267196333f495129f68a29f2bdec9` | `c5854ed57c954c5a997b5eb6b63af44ce0a7657cbadcd9569b1a2bf15f941b2c` |
| Staged unified InterfaceHash | `f07d74a2b8baa51677a4135b619ad5a0c50ee04c61c18aafb4cdc569f6a5f585` | `41b2b2cb8b0424afe9d48b6c82222d1d8958704f6ae87de9c3885262ceb724c7` |
| Current fixture ImplHash | Derived from the admitted I64 body and exact builtin import | Derived from the admitted I64 body and exact builtin import |

Both prototypes retain the exact ordinary contract
`64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509`.
The distinct historical boundary contracts remain `afe38c12…` for
`fcntl` and `83e947b8…` for `close`.

| File scenario | Required cleanup or ownership result | Evidence |
| --- | --- | --- |
| Duplicate fails | No new owner reaches cleanup | Source matches the acquisition error arm and returns its error |
| Duplicate succeeds and flag lookup fails | Dispose the duplicate once | Source retains the owner at the negative flag return |
| Duplicate succeeds and access is incompatible | Dispose the duplicate once | Source retains the owner at the access rejection |
| Acquisition succeeds in the requested mode | Move the live owner to the caller | Source returns the same owned binding |
| Dispose a live owner | Take the descriptor and issue one close | Checked release shape and Linux descriptor observation |
| Dispose an empty owner | Skip close | Checked release and assembled `Drop` replay |

[Source, prototype and Linux checks](draft/build/server/tests/active_linux_io_boundary_e2e.py)

| Unified prototype | InterfaceHash | FunctionSignatureHash |
| --- | --- | --- |
| `stdlib.io.stdin` | `e8bfb47b0494d2c58c54ae90de625193d03f17fd1f3d29c79f35ab186a17d6ee` | `2d2d20145503bf32f9de402c99a0e1d887fb3662acd1d03f5aade188ed593046` |
| `stdlib.io.read` | `6b0c837ec4153365f82379cde86c322649c3dfe09f0961c212a25e64cdace5c8` | `eec74cdfed96840264c98700426a5ec5862d09074308f59e438b5c76abd0ac7d` |
| `stdlib.io.stdout` | `ea116a2333f25d735a6ad66630855490f9d9b548c77e8f1df3b4f91c5093fb5f` | `2d2d20145503bf32f9de402c99a0e1d887fb3662acd1d03f5aade188ed593046` |
| `stdlib.io.write_all` | `4a2b6245b65d3e47af6882ceadd52f9a1b540a1e4c3e5713ade058dbf5783ccd` | `74e1970aaa67a7dca7c6c971f4b819be5006daa32be49c329395f199ee13c374` |

Without the syscalls pin, authoring the original read, stdin and stdout
bodies reaches the exact version requirement. The prototype fixture
retains all four interface declarations without executable bindings, and
write-all stops at its structural Result form. The [separate exact-pin
publication replay](#regeneration-of-the-reviewed-linux-package-closure) admits
stdin and stdout with the selected cleanup. A fresh verification
replays the historical `read_writes_prefix(dst)` body and refinement
checks under the exact historical Linux read assumption. The write loop
has a separate conditional suffix/progress check and an oversized-count
counterexample. New implementation evidence still needs structural
results, resource cleanup and exact admitted providers. U128/U149/U150
remain open.

The [named-text reuse control](draft/build/server/tests/unified_stdlib_byte_sequence_e2e.py)
independently publishes `capacity` and `limit` in empty catalogs. The
two rows keep the same BodyHash and ImplHash and retain their respective
names. Whitespace reuses the same bytes. A [workspace reproposal](draft/reports/implementation-074-workspace-reuse.md)
reuses the original row after independent replay. An independent import
without current pins still fails with `stale unified publication`. Both
orders preserve the first inspected row. Separate left/right shift bodies with the same
signature have different BodyHashes.

```sh
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/bootstrap_u149_repin_e2e.py \
  draft/build/server/target/debug/llmlang-server \
  --stage0 draft/build/server/target/debug/llmlang-stage0 --full-lowerer --dispatch-closure
```

## Byte-range lowering boundary and guarded index (018)

The [U8 experiment](draft/src/server/bootstrap_order.rs) compares the
historical two-range test with a typed local and an ordered statement
`if`. All 256 inputs select the same result, evaluate the scrutinee
once and take the fallback exactly once on rejection. The historical
emission check also retains the exact pinned empty-vector call. The
earlier overlap and half-open controls still apply. ADR-074 preserves
control flow and exact references. The canonical implementation rules
retain pattern structure and reject unadmitted forms. They do not
specify a BodyHash lowering from these patterns into a binding and
`if`. The experiment supplies behavior evidence for a separate
decision. All three U018 comparison projections still
reject the original statement match, with no whole-body comparison
claimed for any of them.

The neighboring compiler helper `c9a88278` is reached through two
exact obligations. The [historical comparison](draft/src/server/bootstrap_index.rs),
linked callable reader and
[independent encoder](draft/build/server/tests/bootstrap_index_reference.py)
agree on BodyHash
`6609de78e235a0667a5a89e1c925f9085cde802f96c01903c2f07c02912b82e8`.
A negative signed offset returns before the cast, and the remaining
I32 values fit Usize. The proof-mode conversion preserves the exact
value on that path. The second guard rejects an out-of-bounds index
before the load, and an accepted byte widens to I32. Changing the
bounds or read index changes the hash. Removing the negative guard,
changing its tested relation or making the source operand a different
expression fails projection. The two direct callers still need
separate comparison of their sum or tuple processing.

The temporary MCP observer checked 542 results across 271 cases.
It covers every input byte, both I32 endpoints, empty input and
offsets adjacent to the slice boundary. The inventory at `d8a412f7` retained
the 23 historical proof-reader refusals. It confirmed 520 of 684
executable bodies and left 164 open, including 74 bootstrap bodies
(24 compiler, 46 framing, four scalar stdio). Ten declarations still
need separate ABI evidence.

```sh
python3 -B draft/build/server/tests/bootstrap_index_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- bootstrap_index:: bootstrap_order:: every_shipped_row_has_an_explicit_equivalence_classification
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

## Guarded prefix rewrite (018)

The compiler entry reaches `747fc026` through one direct obligation.
Two stored package obligations cover the selected `stdlib.to_vec` and
`stdlib.extend_from_slice` implementations. The
[historical emitter check](draft/src/server/bootstrap_prefix.rs)
confirms all six sites with those exact selections. The historical
projection, callable reader and
[independent encoder](draft/build/server/tests/bootstrap_prefix_reference.py)
agree on the whole-body BodyHash
`874765e44454c4511e4cc4dfcc4caf51add974e4ff66a35830c25eec2bfa7f34`.

The literal is an immutable shared sequence with exact byte length.
A length check prevents a short slice read before the literal prefix
comparison. The bounded view uses zero for its omitted start. The
value on rejection is the cloned empty vector. The success path clones
the new prefix and appends the implementation bytes, underscore,
contract bytes and open-ended input suffix in order. The tests keep
both branch paths and demonstrate that wrong order or byte changes
affect BodyHash. Inclusive, mutable and partial suffix views fail in
this call position. The ordinary literal binding also fails unified
admission when it appears without a specialized package call.

An isolated MCP native build agreed with an independent byte oracle
on 457 observations for 29 cases. It covers matching and short
prefixes, every prefix byte changed in turn, empty pin inputs and
every possible suffix byte.

Six inventory rows changed. Only the prefix rewriter gains a full
comparison. The array of complete views in `085319a7` retains its
missing start-bound diagnostic. `51a0864a` reaches the literal in a
slice comparison, `8656ec60` reaches an
unsupported direct signature, `8d269e6f` reaches a statement match,
`b4baed71` reaches a destructuring iteration pattern, and `bcf4453a`
reaches another unsupported expression. Each requires its own
comparison. The three original byte-range matches and all 23
historical proof-reader refusals retain their classifications.

After the prefix rewrite, the inventory reported 521 of 684 executable bodies, with 163 open,
including 73 bootstrap bodies (23 compiler, 46 framing, four scalar
stdio). Ten declarations still need separate ABI evidence.

```sh
python3 -B draft/build/server/tests/bootstrap_prefix_reference.py
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- bootstrap_prefix:: every_shipped_row_has_an_explicit_equivalence_classification
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

### Archived pinned scalar renderer (018)

The archived compiler entry reaches `71620684…` as a direct call. Its
[comparison](draft/src/server/bootstrap_prefix.rs) checks the original
signature, the exact incoming and outgoing obligations and the entire
emitted Rust function. Two direct callees validate and render the scalar
frame with the original arity value. The selected stdlib providers clone
and extend the owned output vector. The whole-body comparison yields
`241876194b0b0f02d3f2a6ded77a07ab89527edc50f31151cfc09aa5867fd97a`.

The canonical comparison preserves the two early returns, the Boolean
rendering flag, the short-circuit prefix guard and the open-ended suffix
view. It checks that renaming bindings preserves identity and that
changing a callee, arity, flag, guard or range either changes identity
or fails validation. The borrowed direct calls remain subject to the
comparison-only gate. The archived validator and scalar emitter still
require their own complete comparisons.

#### Archived record field spans (018)

The [archive comparison](draft/src/server/framing_spans_comparison.rs)
selects the private record span parser and its original UTF-8 scanner
as a two-body closure. It reconstructs the scanner's stored direct
call obligation and matches the complete parser after recovering the
shared slices, direct scanner call and original numeric aliases from
the ordinary native output. The
[archival canonical projection](draft/src/library/canonical_ast/framing_spans.rs)
and the ordinary Rust body agree at BodyHash
`f3323c7f3bf434ae22c65e14fc89608f2e440968bdb88d7f2b7b14a7495e8da2`.
The current generic callable probe stops at line 18:16 with
`expected an unguarded byte-range Boolean match`. Unified storage and
both graph entry points reject the comparison representation.

```mermaid
flowchart TD
    M["Select field schema and subtype by mode"] --> B["Check input and exclusive output extent"]
    B --> C["Clear optional span slots for structure or certificate"]
    C --> K["Check next field key and minimal bounded length"]
    K -->|"Field present"| V["Check payload form and narrow the nested expression if needed"]
    V --> W["Write little-endian offset and length"]
    W --> K
    K -->|"Schema complete or optional tail absent"| F["Require exact record consumption"]
    K -->|"Malformed field"| R["Return false and retain earlier writes"]
    V -->|"Invalid payload"| R
```

The diagram shows why partial output is observable on late refusal.
The comparison preserves all fourteen selected modes, subtype
selection, the optional structure and certificate tails, three-byte
length decoding, U128 decimal status bounds and the eight-byte
offset/length output slots. The lowercase ASCII identity fields are
treated as data. This closure performs no digest or external I/O.

The native witness independently encodes fields and computes expected
span bytes, then runs the two emitted functions at O0 and O3. It
checks complete schemas, optional omissions, exact and oversized
destinations, invalid UTF-8, malformed lengths and nested fields,
truncation, the exact 1 MiB input limit, U128 overflow, and preservation
of unmodified and previously written output bytes. Negative comparison
controls change the key lengths, output bounds or offsets, and the
retained scanner reference.

#### Archived Boolean digest verification caller (018)

The [archive comparison](draft/src/server/framing_digest_match_archive_comparison.rs)
selects the original private Boolean caller and unchanged SHA-256
provider through its one stored direct call obligation. The complete
ordinary Rust caller and its [archival projection](draft/src/library/canonical_ast/framing_digest_match_archive.rs)
agree at BodyHash
`162c5792ee4a84b465552198eb88bdfeacadbd250bec73f274ab779737af42d7`.
The ordinary callable probe reports that the callee signature is
outside the scalar call surface. The comparison preserves the
zeroed 32-byte destination, shared input, exclusive complete output
borrow, short-circuit on provider failure and equality of the full
expected sequence including its length. Unified storage and both
graph routes reject the comparison representation.

The unchanged ordinary provider gives the standard known answers for
the empty string and `abc` at O0 and O3. The wrapper rejects an
unrelated expected sequence and wrong lengths. An inert provider also
confirms refusal when it reports failure and leaves the zeroed buffer
equal to the expected bytes. Source controls change the destination,
borrowed view, Boolean operator and compared extent. The provider's
own canonical comparison remains open.

#### Archived hexadecimal key decoding (018)

The [archive comparison](draft/src/server/framing_hex_key_archive_comparison.rs)
checks the private hexadecimal decoder and the original direct
comparison call. The emitted closure has three members. Both stored
call obligations are rederived, the existing exact comparison caller
is matched again, and the original SHA-256 provider stays unchanged.
The complete emitted decoder and the
[archival projection](draft/src/library/canonical_ast/framing_hex_key_archive.rs)
agree at BodyHash
`04dae832400417491a3f302a3212ceedffaa81f80071a7ba61ed525716f99f89`.
The ordinary callable probe first stops at line 8:22, the conditional
key nibble initializer. Unified storage and the named and linked graphs
reject the archive-only form.

The decoder assumes that its caller supplied a validated lowercase
64-byte hexadecimal key. It maps each even digit to the high nibble
and each odd digit to the low nibble, then forwards the complete
32-byte result and untouched material to the original comparison.
An ordinary native witness checks every byte value at every output
position against independently formatted input, with 8,192 cases at
each of O0 and O3. The stub records exactly one delegated call and
checks the material, bytes and returned Boolean. The ordinary original
closure separately matches the standard empty and `abc` functional
examples. Mutation controls change the iteration, digit bias, nibble
order, output view or retained call. This comparison records the
caller-side key-validation premise and adds one decoder inventory
match.

#### Archived structure shape material (018)

The [archive comparison](draft/src/server/framing_structure_shape_archive_comparison.rs)
matches the complete ordinary Rust structure material builder with
its [archival projection](draft/src/library/canonical_ast/framing_structure_shape_archive.rs)
at BodyHash
`8c674988bb53b2c25159a03e10f7aae4395e22719bf4dbd83415c72f04cc7510`.
The selected closure contains seven implementations and nine
stored call contexts. The original vector clone, append and push
interfaces remain pinned in both framed byte builders. The ordinary
callable probe first stops at `stdlib.push_value` outside the candidate
package. Unified storage and the named and linked graph checks
reject the archive representation.

The first provider call gets the structure tag and ordered members.
The second gets the first result followed by the same members.
Each call retains its original domain and the shared complete
local byte view. Only equality of the complete type result returns
the first owned result. Independent inert responses verify the exact
byte sequences and both return outcomes for one and two members.
The unmodified ordinary provider also passes fixed functional
fixtures for those member lists at O0 and O3 through its fixed
input and output interface. Mutated domains, member sources,
slices, result tests and provider identity are rejected.

### Socket address construction and byte comparisons (018)

The first diagnostics for 73 open bootstrap bodies contain no failures
at a single-byte comparison literal. The callable reader projects
`b'x'`, `b'\x78'` and `120u8` to the same typed U8 leaf. Controls cover
the byte bounds, a different value, other operand types, overflow and
ordinary character and byte-string spellings.

Nine first failures point to a byte-string literal on the right of a
comparison. Six compare a full sequence with the literal
(`4ed2e20c`, `6f7374de`, `820eee7c`, `abb97c4e`, `b87a1e99`,
`d5f79482`). Three compare a bounded slice with the literal
(`51a0864a`, `c0c639f3`, `df1b3235`). The admitted sequence comparison
requires a bounded slice and a shared U8 sequence binding. An inline
sequence literal has no canonical operand in that comparison form.
The audit retains all nine first failures.

The independently encoded full constructor for
`linux_net.sockaddr_in_loopback` (`e2d87546`) matches
`5d125c77da7dc3a79cd2f81c0d00d200ff2ed7bb14a378e8e5d4f39ecfbf5933`.
The [comparison](draft/src/server/layout_projection.rs) checks the
selected x86-64 Linux function, its exact signature and contract, and
its selected record revision. The body preserves the five fields in
source order and keeps each checked U16 arithmetic operation in the
original port expression. Changes to field order or arithmetic change
the hash. Wrong widths, overflow, duplicate fields and the wrong
record pin are rejected. An MCP native build matched the independent
16-byte result oracle for all 65,536 ports.

The [active Linux selection witness](draft/build/server/tests/active_linux_net_boundary_e2e.py)
stages the same five fields through the unified profile and selects the
local `linux_net.SockaddrIn` layout for Linux x86-64 SysV v1. The derived
layout has size and stride 16 bytes, alignment 4 and field offsets
0, 2, 4, 8 and 12. Authoring rederives the default layout and its type
`d0ac0b047eb59170efe48fc18c089ea4a172cdc18ca91d6b29cb00202e492c9e`.
Wrong owners, fields, byte-order layouts and ABI versions refuse
atomically.

```mermaid
flowchart LR
    D[Local SockaddrIn declaration] --> L[Recompute selected Linux SysV layout]
    L --> V[Verify constructor body and public contract]
    V --> G[Publish and restore from clean Git]
    G --> R[File and SQLite run the O0 and O3 byte oracle]
```

The graph covers the constructor-only publication
`338cbea94723ce4873ce30156e4d32f9a1821276227950baebc3707f649ddd26`.
Both stores verify the constructor body and its public refinement,
restore the same VersionHash, reuse exact build inputs and match the
independent bytes for all 65,536 ports at each optimization level.

The [ordinary size query](draft/src/server/layout_size.rs) selects
the same owning-version TypeHash in the named row, proof and native
emission. It verifies the provided contract and every selected public
refinement. Native assembly checks the exact C record, the geometry
assertions and the call-free `size_of` body under the existing U64
result ABI. Initial import and subsequent builds replay those checks
for the selected closure.

Both stores regenerate and restore the full two-export publication
`e7342b19f2109daf475b70cfa1df718122e7aa7298e2c9f51875179e3d49e091`
from clean Git at O0 and O3. The size result is 16 and the constructor
matches every port. The same run with a rule-free size contract verifies
its explicit proof root and yields
`fa43a969bd5743aca26112b5701f2871d0a9853dd7357d120a9ef9f547243d8e`.
A public size claim of 17 is rejected at verification and commit.
The fixture captures the verified archive, exact build inputs and
layout in `replay.json` when invoked with `--check-constructor --output`.
The ABI CI group runs the equality, rule-free and false-public cases.

The [inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
now records 522 of 684 executable bodies with full comparisons. The
remaining 162 include 139 without a comparison and 23 historical
frontend refusals. All 73 bootstrap gaps and the ten declarations
remain open.

```sh
python3 -B draft/build/server/tests/sockaddr_projection_reference.py --server draft/build/server/target/debug/llmlang-server
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- layout_projection:: scalar_byte_literal_comparisons_keep_the_existing_u8_leaf every_shipped_row_has_an_explicit_equivalence_classification
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
```

### Darwin declarations and SIMD store boundary (018, 125)

All ten declarations in the U018 inventory come from `darwin_io` and
select the same `macos-aarch64-c` `System` import. The offline comparison
uses the real checked-in V17 package and its converted copy. It checks all
ten exact LLMLang signatures, the recorded effects and call options, and
the canonical foreign envelope with the exact `System/shared_library_only`
slot and C calling convention.

| Declared argument rule | Declarations | Independent ABI model comparison |
| --- | --- | --- |
| Default scalar registers or pointer result | `close`, `lseek`, `__error` | Complete |
| Default borrowed slice as pointer and length | `read`, `write` | Complete |
| Explicit pointer-only slots | `stat`, `fstat` | Complete |
| Fixed prefix and empty variadic tail | Two-argument `fcntl` | Complete |
| Fixed prefix and one promoted variadic argument | `open`, three-argument `fcntl` | Fixed prefix and result agree. The model places the anonymous argument in `x2`. |

Apple arm64 puts the anonymous argument on the stack. The comparison
exposes the placement discrepancy without claiming a generated-code
failure. The negative controls reject a wrong target, convention,
unsupported type, unpromoted variadic argument and wrong import key.
Widening the descriptor from I32 to I64 changes its ABI contract.
[Apple arm64 variadic calling convention](https://developer.apple.com/documentation/apple-silicon/addressing-architectural-differences-in-your-macos-code)

The Linux x86-64 run had no Apple Silicon host or macOS SDK. No declaration
was upgraded to SDK-validated, natively built or called on Darwin.
The existing `macos_stdlib_io.py` entry point refused this host before any
SDK work. All ten rows remain declarations. They are outside the 684
executable bodies.

The three `libm.simd_store_*` wrappers share the existing
whole-block write operation on an exclusive destination. The Linux
native MCP SIMD suite built and exercised the actual U8×16, I16×8 and
I32×4 store calls inside consumers. The
[independent comparison](draft/src/server/simd_projection.rs) now checks
these published leaf functions end to end. The historical emitter must
produce the exclusive array borrow, full write and Unit completion. The
unified store projector independently requires the matching
`WriteBlock` and `Vector` prototype and the exact source operands. All
three share the existing `SimdStore` AST operation and have separate
matched BodyHashes in the inventory. Mutations to the borrow mode,
lane count or destination fail the comparison.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- the_shipped_darwin_io_converts_with_its_foreign_contract_rules --nocapture
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server --suite simd
```

### Darwin variadic ABI formula 2 (051, 054, 125)

The preceding audit measured the formula 1 placement before the fix.
[Darwin formula 2](draft/src/library/abi_contract.rs) classifies named
arguments under the ordinary ABI and places each promoted anonymous
argument in an aligned eight-byte stack slot after the fixed spills.
The independent declaration comparison now matches the full modeled
contract for all ten shipped declarations. Linux x86-64 keeps formula 1.

The [freestanding C witness](draft/build/server/tests/fixtures/darwin_variadic_abi.c)
and its [checker](draft/build/server/tests/darwin_variadic_abi_witness.py)
use Clang 19.1.7 to emit assembly for `arm64-apple-darwin`. The anonymous
arguments of `open` and `fcntl` use offset 0. The two-argument `fcntl`
call sends only fixed arguments. The named float uses `s0` while the
promoted double and int use stack offsets 0 and 8. With two packed
four-byte named spills the anonymous slots use offsets 8 and 16. The
Linux x86-64 control puts the optional integer arguments for `open`
and `fcntl` in `edx`. The witness includes no SDK headers, linking or execution.

The [active build regression](draft/src/server/lib.rs) uses a staged archive
header to isolate native resolution before linking. It rejects a saved
formula 1 receipt with `x2` in both the native-only and full build-input
replay checks. The saved receipt remains readable at its original bytes.
No repository workflow provides Apple Silicon execution. The native
macOS SDK build, receipt and observable call still need a native run.

```sh
python3 -B draft/build/server/tests/darwin_variadic_abi_witness.py --clang clang-19
cargo +1.85.1 test --locked --manifest-path draft/build/library/Cargo.toml --lib abi_contract
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- active_darwin_build_rejects_version_one_native_receipts_before_linking the_shipped_darwin_io_converts_with_its_foreign_contract_rules
```

### Darwin native evidence deferred for PR 1069 (055, 125, 126, 129, 147, 149)

The maintainer deferred Apple Silicon SDK, native build, receipt and
runtime confirmation to a separate project check outside the merge gate
for PR #1069. U055, U125 and U129 remain partial. Their completed
evidence covers model and static checks, exact System import and target
selection, and the measured Linux paths. The reciprocal native Darwin
build and lifecycle, SDK receipt and pin controls remain pending.

U126 and U149 still require exact source and dependency regeneration and
the applicable publication checks. Builds resolve target-reachable
dependencies. Publication validates the full declared graph, including
any Darwin linkage required by the current guard. If that guard refuses
a candidate, record the first refusal and the independently verified
Linux and static results. U147 requires all remaining Linux, identity,
publication, regeneration, bootstrap and audit criteria, with Required
CI on the exact candidate against current `main`. This review decision
leaves the existing Darwin linker checks and Required CI configuration
in force.

### Unified System smoke and clean Git Stage 0 (125, 128)

The Apple Silicon [smoke entry point](draft/build/server/tests/macos_stdlib_io.py)
has a separate `--unified-variadic` mode for the conformance daemon.
The mode publishes `darwin_variadic_probe` with exact `System/shared_library_only`
imports and no historical snapshot selector. It compares the receipt with
the SDK provider bytes, including the owner VersionHash, C ABI formula 2,
and the anonymous stack slot for both declarations. It replays the full
receipt and rejects a changed provider pin through both expected receipt
arguments. The native harness checks that `open` creates a file with mode
0640 under umask 027. It then uses `fcntl` to duplicate its descriptor
at or above 73 and writes through the duplicate.

At `b643e174` all checked-in workflows use Ubuntu runners. The local
Linux conformance daemon committed the test publication at VersionHash
`416c729fe652816dec8aa7074a2750646d1d7c182d1438ebea7bb0b3b1ca66e7`.
It reached `System:shared_library_only` resolution for `fcntl` and
reported no eligible artifact candidate on `macos-aarch64-c`. The smoke
entry point refused this host before any SDK work. Positive SDK
resolution, the native receipt replay and its wrong-pin control, and
both observable Darwin calls still require Apple Silicon. The default
entry point continues to exercise the historical stdlib package and
does not establish the conformance receipt.

For the clean-source portion of U128, export
`b643e174326a763a028fba41554201dc8d5a5291` with `git archive`. Build the
ordinary server and Stage 0 with locked Rust 1.85.1 in a new target
directory, preserve the ordinary binary, and build the conformance
server with `--features unified-conformance` from that source. Run
[the publication gate](tools/bootstrap/unified_profile_gate.py) twice
with those three binaries, using a new output directory each time.
The gate creates independent daemon states. It reimports the Protobuf
publication and compiles and runs the scalar oracle. Both runs returned
VersionHash `10ba7905a054a864ab7be33b2c9dca8d62b240c4e8ee310ac077930748321865`
and emitted Rust SHA-256
`3ae19689890b0d8fdf1d5d040870a55e020ba3bc856285b871e0746f90fe4780`.
The ordinary daemon refused candidate authoring and import in both
runs. The [Stage 0 kernel regression](draft/build/server/tests/stage0_kernel_e2e.py)
also passed using the package inputs restored directly from that archive.
These runs establish a clean scalar restore and emission path. U128
still requires a complete unified toolchain closure and bootstrap.

At `6d158e5a87f0afe2f377e43bc9ddb1c9978ebe3f`, a new Git archive and
Cargo target directory built the ordinary Rust server with 1.85.1 and
`--locked`. From that archive, the
[active reader MCP test](draft/build/server/tests/bootstrap_spg_framing_e2e.py)
restored the four dependency packages in fresh state, built the current
`bootstrap_spg_framing` at
`39ec1e499ef8473a71bd147f67005c28cf67d2d61639ab47366250803e4c8c55`,
and passed its typed framing, package and own-snapshot controls. Its
snapshot check rejected the old stdlib dependency pinned against the
current reader and accepted restoration of the original metadata.
At `a0ff58ccbc5a5842293be9aa55409db3b0c5c09a`, Stage 0 built with
locked Rust 1.85.1 from a clean Git archive accepted the active reader
under the hosted profile and refused it under the freestanding profile.
Two hosted emissions had Rust SHA-256
`a1b6e03a4a381c33a9d7f43b51bbce228cecaa837f36ebbd9e9922d3e05ea0ce`.
The linked hosted reader returned 0 for the complete dump and 1 for the
truncated dump, with empty output.
The archived reader
`3125cb91d50793f9b008ee44d4ea0041827615794d0d331d29602dcb80ba3022`
showed the opposite profile behavior with its exact archived system
packages. Pairing that archived reader with the active package
directory failed before emission at `unavailable stdlib at 0.9.41`.

The [freestanding test](draft/build/server/tests/stage0_spg_reader_e2e.py)
now defaults to the archived reader's sibling package directory and
checks that it emits freestanding Rust before exercising the wrong
profile and dependency pin. It passes with the Git inputs in the
[Stage 0 guide](draft/build/server/STAGE0.md#translate-the-archived-freestanding-spg-reader).
Both emissions are identical. The linked Linux executable has no
ELF interpreter or dynamic dependencies and returns 0 for a complete
stdlib function dump and 1 for the truncated dump, with empty output.
The reader checks cover existing inputs. A full unified bootstrap
remains open under U128.

### Archived Linux compiler launcher comparison (018, 128, 149)

The [launcher comparison](draft/src/server/bootstrap_launcher_comparison.rs)
checks the complete Linux x86-64 `main(args: LaunchArgs) -> ExitStatus`
body and its hosted Rust startup adapter. It replays the 13 exact call
obligations for the portable helper bodies, vector providers, Linux
`run_frame`, and Linux standard I/O. The source check preserves argument
mode selection, the input read and append loop, the ordered builtin and
stdlib link bytes, dispatch and projection paths, and the checked output
write. It also checks the wrapper's conversion of raw process arguments
to owned byte vectors and forwarding of the exit code. The comparison
does not create an active launcher publication or a Stage 2 compiler.
The inventory records BodyHash
`35849ba686c6fbe0496a38ec3796fddd0563e41f3f83bc3f466fee70776655b3`
for archived implementation `217293a4…`.

The [run-frame comparison](draft/src/server/bootstrap_run_frame_comparison.rs)
checks the archived Linux callee `55968948…` independently. Its complete
source and Rust emission preserve the standard I/O receive loop, the
frame split and join, the validation order on both frame directions,
the renderer options and the final write. The comparison replays the
seven outgoing obligations and the qualified incoming launcher obligation.
Controls change the frame window, validation order, rendering options
and failure exits. The comparison covers the archive and its exact
provider graph.
The inventory records BodyHash
`764795de75ce70ae0d14472958dc8e045928c4e2d0d6899008bb0167c6b5d20f`
for `55968948…`.

The [current frame preflight](draft/build/server/tests/bootstrap_current_frame_preflight_e2e.py)
authenticates the regenerated builtin, syscalls and stdlib package files,
checks their exact import maps and retains the selected stdlib declarations
before staging the archived source. File and SQLite produce the same
conditional I/O query
`e123075877162584f7e72c02807134f8763115bd074af5a558a6c31b3583080e`
against the syscalls VersionHash `5740ad6a…`. The report checks all four
selected stdlib interfaces and the private File cleanup from both native
receipts. It reports the archived validator and renderer pins as missing
active providers. Both stores preserve the workspace revision, raw SPG
tables and exports through the exact refusal and four source or
declaration controls.

The [frame window checker](draft/src/server/startup_frame/window_proof.rs)
binds the exact matched source and the replayed receive query. It checks
that three bytes suffice for the dispatch tag and five for the encoded
length. Widening both length bytes before arithmetic bounds the computed
split by 65,540. The paired branch checks `split <= used` before it
subtracts. At that branch's continuation each record has at least nine
bytes, so its tag and the helper's arity byte are inside their own views.
The checker tests every encoded length against independent slice lookups
at the branch boundaries. Its result is conditional on the receive bound
and remains a diagnostic for the refused proposal.

```mermaid
flowchart LR
    R[Replayed receive prefix] --> U[Used length at most 1285]
    S[Exact source guards] --> L[Read encoded length after five bytes]
    L --> B[Check split before subtraction]
    U --> B
    B --> V[Two views with at least nine bytes each]
```

The flow shows the source checks and the separate receive premise needed
for the two view bounds. It covers arithmetic and extent. The validator,
renderer, ownership and native caller evidence remain open.

The File and SQLite witness with the regenerated `File.seek` closure
reports the same window query
`236c609dcef71e399e1da1b9dfcc6ebee1ac04f33a83eaf7a5bc630604497038`
and I/O query
`27be75606473178531759fa5971af609edd489b9261e96c47e4eb966108c0e55`.
Both stores reject the whole proposal and five source or declaration
controls without changing their workspace, rows or exports. The extra
control puts an attribute on the matched output initializer.

The [archived File ownership replay](draft/src/server/native_resource/affine/frame_io.rs)
uses the exact Linux frame, closed source matcher and seven stored call
contexts. It checks 15 ordinary return sites with the affine checker.
Interruption and partial progress release the read loan before returning
to the loop head with the same input owner. After acquiring stdout, both
write outcomes end the output loan before releasing output, then input.
The model rejects missing, reordered or duplicate releases and a live
loan at cleanup. Source and callee-identity mutations also fail.

```mermaid
flowchart LR
    S[Acquire input] -->|Failure| N[Return with no File]
    S -->|Success| I[Read with an exclusive input loan]
    I -->|Interruption or progress| I
    I -->|Early return or stdout acquisition fails| C[Attempt input cleanup]
    I -->|Accepted frame and acquired stdout| O[Write with an exclusive output loan]
    O -->|Either write outcome| D[Attempt output cleanup]
    D --> C
```

Query `735e4ae70fa9af65d333b6b20db2c65e731707b9c86c2645a97b4b9bd02ddcc9`
assumes complete initialized lexical sinks, returning calls and consuming
cleanup. The arrows into cleanup follow the end of the corresponding
receiver loans. The replay checks one release attempt per acquired
owner on these exits.

The [cold active preflight](draft/build/server/tests/bootstrap_current_frame_preflight_e2e.py)
replays the same caller path model after selecting all four Linux I/O
bindings from the regenerated closure. Each selected acquisition binds
its descriptor, exact fcntl edge and raw primitive. Both acquisitions
must agree on the full cleanup selection, its exact close edge and its
replayed obligation. The active diagnostic links those receipts to the
complete checked frame source and exact read and write evidence. File
and SQLite agree on query
`a43a73d7163c1fb3a5d57b9bc271514e8c74a50c77274dd16f3277633f65541e`
and preserve the existing I/O and window queries. Six refusal controls
leave the workspace, rows and exports intact, including a mutation
that shadows the input owner with stdout. Releases inside acquisition
failure stay within the acquisition receipt. Caller lexical cleanup
correspondence, outer errors, successful close, termination and the
complete frame's ordinary admission remain open.

A later replay at `61cad84b` retains the same receipt, window query
and six refusal controls. Both stores agree on I/O query
`8dd453d2b2317cb1f0e535a5fb6f88809b62f522041c479981fde2198389e0d0`
and ownership query
`880ac9766195073ff8563ba539f608c53a7e9aa7d514519291f8e65e80c8843a`.
Recomputing the new ownership query with only the earlier I/O digest
also changes its identity from the earlier ownership query. The
earlier replay retained the final digests, so tracing the first changed
acquisition or cleanup input remains open.

The next [cold replay at `21b1d66c`](https://github.com/aivibeflow/LLMLang/commit/21b1d66c99f03d392acbb14f9f429d2dcfbfad6e)
again agrees across File and SQLite with the same window and refusal
controls. I/O query
`cdad1ce72479aadf5693a568c47468a44c4919b9f4a7df04e010a50dba02f7a2`
and ownership query
`c6e3c01874258b10fa71f6b847c93fd51898d0c2102a7c8e5390a8207b8599ea`
use refreshed acquisition and cleanup receipts. The first exposed
change relative to `61cad84b` is the cleanup query. The exact bindings,
read and write queries, lexical paths and stated premises still agree.
An independent hash replay checked the 16 runtime digest inputs and
found a change to [native lowering](draft/src/server/native.rs). The
runtime digest changed from `sha256:72fcb1af…` to `sha256:312c4165…`.
It changed the registered syscall premise from `sha256:313746aa…`
to `sha256:c40a0096…`, with the same primitive selection. The close
evidence carries that premise into the cleanup receipt, which both
acquisition receipts consume. This identifies one changed upstream
input. The older digest-only replay still has an incomplete preimage.

The [command receive comparison](draft/src/server/startup_frame/launcher_receive.rs)
checks the exact archived `217293a4…` prefix after the mode-zero
return. Its 98,305-byte buffer contains each checked mode limit of
98,305, 16,385, 12,289, 8,193 and 1,285 bytes. The receive induction
applies to each positive limit under the exact reader's positive-count
and remaining-length premise. The full limit exits before another
read. EOF returns the initialized prefix to the continuation. The
independent slice oracle exercises the minimum and maximum successful
count at each cursor for every limit. It also rejects a changed limit,
mode-zero branch, suffix start or full-buffer exit. The query is
`890e4aefb6c55dbe6b0a3810565e0b47102a84e90cab3191001c82fb48ed6902`.
Selected active providers and the rest of the launcher still need
their own evidence.

### Current compiler cold self-projection boundary (128, 149)

Stage 0 was built offline from `git archive 74af9266 draft` into an
empty Cargo target directory with locked Rust 1.85.1. The
[cold compiler test](draft/build/server/tests/bootstrap_current_cold_boundary_e2e.py)
restored two separate authenticated bundles from those Git bytes.
Reversing the binding selection order produced the same Rust
translation unit with SHA-256
`c17c045497153c94a63bd86e3123687d35a43034f676a11b161b80303058cb93`.
The Stage 0 CLI rejects a stale implementation selector before emission.
Both resulting Linux binaries, O0 and O3, compile the LS1 value 7,
and the emitted Rust returns `Some(7)`. Both reject a truncated frame.

With the actual builtin and stdlib pins, the same two binaries fail
their first exact `row_projector` self-projection with exit 1 and empty
output. The test supplies the exact source row and signature from Git.
It also extracts the leading link predicate and verifies both restored
snapshots against their package records before invoking the compiler.
The builtin slot matches. The restored stdlib is `eee98608…` and the
archive guard requires `8055227a…`. The guard precedes implementation
dispatch and returns empty output on a mismatch.
The historical pin is an input to a negative metadata diagnostic. It
reaches the old equality guard and emits the previously observed Rust
digest `7411ad28…`. This output is observed only. There is no resulting
Stage 2 compiler or unified bootstrap receipt. The next gate needs the
active byte signatures and regenerated authenticated source templates.

A repeat at `4338f68c` restored `draft/packages` directly from Git and
used the existing Stage 0 executable with SHA-256
`c291e264b14fbfa9fa23190cc01998c6a7224f04df68abe21a15c1d5a106cfe5`.
The two cold bundles reproduced the same translation-unit SHA-256
`c17c045497153c94a63bd86e3123687d35a43034f676a11b161b80303058cb93`
and the same exit 1 at the first exact self-projection. The independent
call projection accepted 72 cases and refused 1,586 in each native
build. This repeat used the existing Stage 0 binary, so it records a
fresh package restore and the current blocker.

The conformance server built offline from the same Git archive also
ran the active scalar `USize` MCP suite twice in distinct empty stores.
Both runs produced VersionHash
`90ed28d4fc21bc7e765452d509f4639ed5f2181de84b14477d488ee7a4c1e01a`,
six identical BodyHash values, the same exact-pin controls and matching
O0/O3 observations. This replay covers the scalar forms, including the
separate U64 control.

```sh
cold_root=$(mktemp -d)
git archive 74af926628c49f284f524249b743d9d42500f6c8 draft | tar -x -C "$cold_root"
CARGO_TARGET_DIR="$cold_root/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo +1.85.1 build --offline --locked \
  --manifest-path "$cold_root/draft/build/server/Cargo.toml" --bin llmlang-stage0
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/bootstrap_current_cold_boundary_e2e.py \
  "$cold_root/target/debug/llmlang-stage0" --packages "$cold_root/draft/packages"
CARGO_TARGET_DIR="$cold_root/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo +1.85.1 build --offline --locked --features unified-conformance \
  --manifest-path "$cold_root/draft/build/server/Cargo.toml" --bin llmlang-server
for pass in 1 2; do
  RUSTUP_TOOLCHAIN=1.85.1 python3 -B "$cold_root/draft/build/server/tests/unified_size_spelling_e2e.py" \
    "$cold_root/target/debug/llmlang-server" > "$cold_root/size-$pass.log"
done
cmp "$cold_root/size-1.log" "$cold_root/size-2.log"
```

### Active stdlib digit leaf on Linux (126)

The [cold-store test](draft/build/server/tests/unified_stdlib_digit_e2e.py)
loads the active V15 `stdlib 0.9.42` through MCP, resolves the
`stdlib.is_ascii_digit` public binding and reads its selected signature,
body and contract. The shipped Linux artifact exposes implementation
`47ab10b8cff94ecf988b54577a39325444b33868d407a5f70ab7ca49c2966e6e`.
The calculator and balance-transfer examples call this interface.

The admitted unified scalar source requires explicit statements and
rejects the original tail expression with `&&`. The leaf regeneration
uses a conditional return and an early false result, preserving the
original short-circuit order and comparison operands. It keeps the
original contract and portable function binding. The leaf itself reaches
no imports. The Linux test consumer declares the exact `stdlib:native_package`
pin and retains the matching prototype before authoring its public call.

The test imports both new Protobuf publications into a cold store,
inspects the canonical package call, and verifies that the call resolves
to the regenerated implementation. The authoring server records the
exact native build receipt before the packages leave its catalog. A
clean server using the other storage backend restores both publications
and requires the original receipt on its first successful build. Both
file-to-SQLite and SQLite-to-file
replay pass. The historical Linux export and the new consumer
each match an independent digit oracle for all 256 byte values. The
active workspace rejects repinning the call to the historical VersionHash.
A build with that expected pin fails too. A store holding the original
V15 stdlib refuses to import the unified consumer without its unified
provider.

The regenerated leaf has VersionHash
`42c26b802228339fb104de1253e1c8f8ec1ee76c227c1b501cf8e46ff8fab0fd`.
The test consumer has VersionHash
`f99006b055eba020609a6ac6b69cb481c9fe88f09602619bb248ef764ce22c13`.
This covers one real public operation in an isolated catalog. U126 still
needs the complete stdlib surface and both platform dependencies. The
existing calculator and balance-transfer publications still use their
historical dependencies under U127.

```sh
cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server --target-dir /tmp/llmlang-stdlib-conformance
for store in file sqlite; do
  RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/unified_stdlib_digit_e2e.py /tmp/llmlang-stdlib-conformance/debug/llmlang-server --state-store "$store"
done
```

### Linux read and write dependency boundary (126, 127)

The clean file-store [MCP test](draft/build/server/tests/active_linux_io_boundary_e2e.py)
restores the checked-in builtin, syscalls, darwin_io and stdlib pins and
then imports the shipped `0001-hello-world`. An empty store refuses the
application with `MissingDependency`. The restored Linux executable calls
`stdlib.io.stdout` and `stdlib.io.write_all`, writes the exact bytes
`Hello, world!\n` and returns 0. Redirecting stdout to `/dev/full` produces
exit 1. The test also checks that the kernel reports `ENOSPC` on that sink.

Unified authoring of the unchanged application entry rejects its
`stdlib.io` calls at retained package requirements. Unified authoring
of the shipped `syscalls.write` signature and body with its exact
builtin import rejects `AbiResult`. Both failures leave the workspace
revision untouched. The ADR-059 comparison still rejects consumer
publication and requires catalog approval.

The [native comparison test](draft/src/server/native/adapter_probe.rs)
restores the converted Protobuf builtin in a separate empty store and
builds it through the active package endpoint at VersionHash
`9f1f194d19b5acc849bc022326bd5ff6210c6e05c0633f99658793235d217264`.
A wrong expected VersionHash fails with `MissingDependency`. The test
links the existing canonical comparison wrappers for Linux `read` and
`write` to that artifact using the selected `builtin.syscall` export.
Substituting the trap implementation fails link validation for both.
The private executable checks write count and exact peer bytes, read
count and exact buffer bytes with untouched canaries, EOF returning
zero, and raw `-EBADF` for each invalid-descriptor operation.

This evidence leaves U126 partial and U127 open. The shipped application
still uses the historical stdlib publication, and the native comparison
wrappers remain private. No U018 body equivalence is added.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- all_shipped_syscall_consumers_agree_with_the_registered_boundaries
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/active_linux_io_boundary_e2e.py /tmp/llmlang-stdlib-conformance/debug/llmlang-server
```

#### Linux I/O admission decision and remaining criteria (124, 126, 127)

The owner selected ordinary LLMLang `I64` for the active unified
Linux x86-64 syscall boundary. The following signatures and identities
record the historical source and the earlier comparison. The raw builtin
implementation is covered separately below. The stdlib public resource
types and approval for operations outside the six scoped Linux I/O entries remain open.

The [dependent-buffer MCP controls](draft/build/server/tests/active_linux_io_boundary_e2e.py)
read the exact bindings and original source of Linux `syscalls.read` and
`syscalls.write` from version 39. Unified authoring stages the
`WriteBuffer<count>` and `ReadBuffer<count>` interface prototypes with
`count: USize` and `I64` result under the original ordinary contract.
Their FunctionSignatureHash values are `68b526b5…` and `ac9e1949…`.
Restamping the spelling alone still stops at the historical result type.
With the active signature, authoring checks the exact tail operation,
ordered operands, buffer access mode and count dependency. The borrow
ends at the single returning tail call. The candidate retains formatted
LLMLang text with the original names and a typed exact builtin
requirement in the experimental Protobuf record. Reading the record
reconstructs the canonical AST and checks BodyHash and ImplHash.
The historical witness comparison independently produces the same
adapter AST for each operation. MCP resolves the raw builtin by exact
VersionHash and checks its selected implementation and registration.
Wrong count, mode, syscall number, operand order, scope and old or
unavailable pins refuse. A scalar provider with the same signature
refuses during primitive resolution. The dedicated adapter representation
still fails graph admission. The released historical package bytes stay intact.

The [Linux I/O review packet](draft/reports/implementation-073-075-linux-transfer-review.md)
records the exact historical rules and paired active identities. Its
reproduction compares the complete canonical bodies and keeps the
assumption about Linux kernel behavior separate from approval of the
new profile. The packet includes the exact two-entry approved
catalog digest and its re-keyed rule and contract rows. The independent
checker rebuilds those identities from the historical catalog and the
verified adapter projection. The owner approved
`0d395dec669cc85e2b8cad35177340c53a4eb21149cffe29924253d5d04b8652` for
the general Linux x86-64 route. The production registry accepts that
exact catalog and rejects a removed rule, a changed primitive pin or a
changed count bound. The separately approved descriptor catalog contains
`open`, `openat`, `close` and the historical `fcntl` command groups. The
verifier also accepts the exact union of these two catalogs. Provider
evidence, caller proof and publication remain separate gates.

The owner selected the general route. Ordinary unified bodies will carry
dependent byte-buffer borrows. At each call derive the extent and access
obligations from the declared prototype and the actual operands. Derive
the result bound and memory frame from the selected operation, exact
provider and admitted assumptions. Use the LLMLang-owned Verification IR
and obligation generation under [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md).
The dedicated read/write adapter remains comparison evidence.

The [prototype checker](draft/src/library/signature.rs) now resolves the
extent to a unique `USize` parameter position and retains the access mode.
The authoring and SPG record paths reject missing or mistyped extents,
nested dependent buffers and escaping results. The exact existing
transfer projection checks forwarding against the same relation. The
first checker tests separate source and destination extents, renamed
parameters, permuted caller and callee slots, incorrect count operands
and access mismatches. It refuses a repeated exclusive loan and permits
repeated forwarding of a shared initialized buffer.

The [ordinary-source checker](draft/src/server/dependent_buffer_source.rs)
derives caller parameter slots and callee loan requirements for direct
qualified tail calls and both arms of a returning Boolean branch. It
resolves the exact retained interface, contract and signature under a
native package version pin. The checker admits only direct parameter
operands, with no local rebinding or mutation in this subset. Authoring
tests cover permuted operands, differing parameter names, wrong count and
access, an invalid operand in an unselected arm, missing pins and stale
prototype rows. For calls that pass these checks, the authoring refusal
includes an unproved source projection. It preserves the Boolean guard,
each arm's exact requirement and declared VersionHash, the argument-slot
map, and the extent and access required by each call after substitution.
A readable extent requires initialized bytes. A writable extent requires
exclusive access. The authoring tests compare the reported slots and
requirements against the declared prototypes. On the MCP authoring path,
each call also reports the exact provider version, scoped interface and
implementation selected by the build's binding selector, or its reason
for refusal. Selection checks the retained prototype and reports the
provider's own contract identity. For a registered transfer it can pair
the exact wrapper and primitive assumption hashes with the caller slots
for the buffer and length. The diagnostic records the selected provider's
declared import pins alongside its VersionHash and identifies when
contract refinement is required. The exact-identity path requires the
retained interface and the selected public and provided contract
identities to match. The resolver uses the selected provider's own
approved catalog and ABI boundary. The default result for an ordinary
unified provider with no registered transfer premise is unavailable.
The tests distinguish a changed requirement with the same prototype,
track both exact import pins across a same-VersionHash republish and
separate a wrong prototype from a stale VersionHash across two arms
without advancing the workspace revision. Proof checking and publication
remain open.

The [Linux syscall resolver](draft/src/server/syscall_contracts.rs) retains
the request-dependent result domain and successful read frame after it
matches the registered wrapper, its provided contract, target and primitive
dependency. The result domain permits errno and bounds success by the
smaller of the request and the registered cap. The frame only covers an
in-bounds destination byte at or beyond the returned count on success.
EOF permits an empty changed prefix. The existing Linux suffix-store
counterexample is reported only when this model admits its short result and
preserves the affected byte. The bounded test compares the shipped read
and write entries with an independent byte-by-byte oracle and checks
missing registry evidence. The typed caller projection substitutes the
count position in the success bound and the buffer and count positions
in the optional read frame. It carries the signed errno interval and
both premise hashes. The substitution control maps each shipped read
and write premise to a permuted caller prototype. It distinguishes EOF,
short success and errno, checks the cap and preserved suffix and rejects
a mismapped extent, wrong access or ambiguous loan. These diagnostics
leave the unified catalog, caller proof and composition gates open.

The selected boundary rederives the wrapper's call obligations using the
provider's dependency closure. It compares the complete outgoing
compatibility rows with the retained provider SPG before attributing any
byte-count premise. The report includes the matched primitive
implementation, required contract, obligation and context identities.
The cold import test pins the historical read and write rows and checks
refusal after removing, adding or changing a stored call obligation.
These rows establish dependency correspondence. The ABI premise remains
conditional.

The source projection now gives each returning call ordered path
conditions and an authored-site digest. It binds the source, caller
package, signature, target, provided contract, declared requirement and
operand mapping. The nested-branch fixture distinguishes repeated call
expressions on different paths and checks reachability for both Boolean
inputs. It retains a contradictory path for static validation and checks
stable attribution when rerun with the same exact inputs. This is
source-level evidence. Verification still needs the equivalent path
conditions derived from the stored resolved SPG.

The [ordinary comparison body](draft/src/library/canonical_ast/dependent_call.rs)
retains positional buffer types and the exact required prototype in
ordinary branch, return and package-call nodes. Its decoder checks both
arms, caller and callee extent types, operand substitution, access and
exclusive aliasing. The authoring diagnostic emits its canonical AST and
BodyHash for the scalar-value subset. An independently encoded vector
checks the round trip. Mutations exercise a wrong extent, access mode,
spelling and condition, and candidate and published FUNCTIONS admission
both refuse this form. The independent prototype check re-resolves the
retained signature rows and rejects a structurally valid substituted
callee prototype. Selected proof evidence and native lowering still
require separate work.

The typed call-site projection derives guards, exact requirements,
operand positions and extent obligations from the decoded comparison
AST. It compares them in order with the source projection before
selecting providers. A bounded branch oracle checks both Boolean inputs
and a contradictory path. Replacing a parameter guard with a literal
changes the decoded conditions even when both required prototypes stay
the same. The derived conditions remain pending proof.

The comparison now attaches a checked Boolean reachability witness to
each decoded call site. A separate checker replays a complete assignment,
a contradictory literal or two guards that disagree on one parameter.
The query identity binds the BodyHash, ordered guards, call ordinal,
caller package, signature, contract and target. The bounded independent
oracle enumerates both Boolean inputs for all guard sequences of length
zero through three. Negative controls cover altered scopes, stale guard
order, incomplete assignments, invalid contradiction indices, unknown
witness fields and excess guards. This check covers the positive
Boolean conjunction. Memory and provider obligations remain open.

The conditional extent checker derives explicit entry loan premises
from the exact caller signature. It checks identity of the callee's
substituted range and access requirement with the indexed entry
premise. The query binds the exact site, callee requirement, guards,
argument map, premise set and selected extent. A separate bounded
memory oracle checks readable and writable capabilities, including
zero length and counterexamples for substituted counts and access.
The entry capabilities remain premises. Actual memory validity,
provider conformance and publication remain open.

When the selected provider has a registered byte-transfer premise, the
diagnostic substitutes it using the typed operands and extents from the
matched canonical site. It records the BodyHash and ordinal. A branch
mismatch or a missing comparison site leaves the selection visible
without attributing the premise. The result domain and frame remain
explicit provider assumptions.

The comparison makes entry loan separation explicit. For each call it
replays the exact extent witnesses and refuses repeated use of a writable
entry loan. Distinct mapped loans inherit disjointness when either is
writable. Shared ranges may overlap. The independent bounded oracle
covers zero-length ranges, overlapping addresses and a nonempty
writable argument passed twice. Entry separation remains a premise.

The conditional result and frame substitution has a separate replay
check. Its positive query binds the decoded call site, exact selected
provider resolution, declared premise and projected conclusion. A
change to an import pin, branch ordinal, byte-count cap, errno interval
or frame operand fails replay. The independent historical read/write
oracle covers short results, EOF, an excessive count and suffix bytes.
Provider conformance remains an open premise.

The authoring comparison also renders the direct-return fragment as
canonical LLMLang text and restores it using the retained exact
package requirements. The round trip preserves the caller parameter
names, both branch bodies, each operand order and BodyHash. Tests
refuse changed count operands, noncanonical whitespace and missing,
reordered or stale requirements. Canonical text comparison leaves
FUNCTIONS admission gated.

The Linux x86-64 [native comparison](draft/src/server/native/adapter_probe/dependent_tail.rs)
emits both arms from the restored dependent call tree, through the
selected offline adapter wrappers and a builtin restored into a cold
catalog. The linked observation compares the transferred bytes, short
read, untouched suffix, EOF and raw errno under Rust optimization
levels 0 and 3. Missing links and a selected prototype with the wrong
buffer access fail before emission. The staged comparison binds both
wrappers to the exact approved unified signature, BodyHash, ImplHash
and cold builtin VersionHash. The native lowering path derives an
ordered typed occurrence per resolved call from those caller and
provider rows. Each occurrence retains the exact requirement,
implementation, Boolean path, ordered operands and substituted loan.
Emission uses those resolved operands and consumes the occurrences in
branch order. The probe checks both arms against their declared source
positions and refuses a provider row with a stale BodyHash before
emitting it. The publication and verification gates still require
admitted providers and proof evidence.

The resolved comparison also replays the same call-entry evidence as
the authoring diagnostic. Independent expected values choose the Boolean
parameter and entry loan for each arm. Replay rejects a changed ordinal,
the opposite branch and missing extent evidence. This checks conditional
path and entry-loan correspondence on the resolved comparison rows.
Memory validity and provider conformance remain premises.

The [approved transfer replay](draft/src/server/syscall_projection/closure.rs)
walks the two active comparison rows against the exact unified builtin
publication. It re-derives their primitive call obligations and uses
the production assumption registry and byte-count model. The bounded
oracle distinguishes errno, EOF, short success, an oversized success
and the preserved read suffix. Removing the primitive obligations
leaves both comparison rows without a model even with the approved
catalog. These conditional models leave the dedicated adapter outside
FUNCTIONS admission.

The native comparison feeds those resolved premises into the same
ordered call occurrences used for emission. Each implication replays
the entry-loan evidence and substitutes the caller's actual count and
destination slots under the selected wrapper and builtin identities.
The fixture checks the eight-byte result range and read suffix against
the expected slots of both branches. Changing the selected wrapper
invalidates the substitution witness. Replay rechecks the wrapper
identity, interface, signature, contract and target against the ABI
premise subject. A changed wrapper, target or loan role fails replay
even after recomputing the witness digest. The substituted outcomes
remain conditional on the provider facts and entry capabilities.

The transfer premise also retains the builtin VersionHash from the
resolved primitive edge. The checker reconstructs the exact obligation
and verification context from that edge before extracting the version.
Substitution then compares it with the selected wrapper's declared
builtin import. Both approved transfers reproduce the cold builtin
version. A changed primitive binding, absent import or substituted
version fails replay, including when the caller's substitution query is
hashed again. Historical evidence without a resolved builtin version
carries no version premise.

The dependent caller's target walk also retains the selected wrapper's
publication, interface and binding scope. Native lowering checks that
binding against the retained requirement and carries it into the
call-compatibility obligation. The comparison selects the two reviewed
wrapper rows through the same target walk against the cold builtin
catalog. Replacing only the wrapper version in the derived edge changes
both the verification context and obligation identities. The two wrapper
bindings are staged only in the isolated comparison.

The [composed transfer comparison](draft/src/server/dependent_buffer_source.rs)
ties call-entry evidence and the conditional outcome and frame implication
to the obligation emitted for that exact call. Replay re-decodes the
caller, re-resolves its prototypes and branch ordinal, derives its entry
loans, and reconstructs the obligation and verification context from the
selected edge. Both branches reproduce the native emission's obligation
keys. Missing loan evidence, a changed binding or verification context,
a different ordinal, and a substituted count or frame fail even when
evidence is hashed again. The ABI facts and caller entry capabilities
remain premises in this comparison.

The ordinary authoring diagnostic now re-decodes the projected caller
and recovers its entry loans from the signature identity. It verifies
the ordered occurrences against the source projection before selecting an
edge. When the exact provider supplies a registered transfer premise,
the diagnostic replays entry evidence and attaches the candidate
ImplHash, obligation hash, verification context and conditional query
hash. The diagnostic and the resolved graph use the same obligation
derivation. The native comparison checks that both paths produce the
same evidence on each branch. It also rejects a substituted binding
scope, provider version or missing entry loan. The authoring tests
reject a substituted prototype identity and reordered reported
occurrences.

The production call-obligation generator derives the comparison
forwarder's package edges through the same target walk and typed
occurrence resolver as native emission. The generator and emitter
produce equal obligations for both resolved comparison branches.
Each dependent binding commits to the selected provider's VersionHash
and declared import pins. A republish can keep the VersionHash and
selected implementation while changing an import pin. A File-backed
publication replay changes one such pin and checks that both the
verification context and obligation identities change. The Linux
comparison also refuses the former transfer evidence after an import
repin and rejects a native edge with missing publication inputs. This
binding scope covers the provider's declared imports. Independent
evidence for a transitive provider still has to carry its own inputs.

The [Linux ABI projection](draft/reports/implementation-073-075-linux-transfer-review.md#correspondence)
derives the ordinary returning call's operand vector from checked source
and typed entry parameters. It reconstructs the comparison body and
binds the diagnostic to the selected builtin publication and
implementation. The native comparison checks the approved identities
and emits the call from the same operand vector. The dedicated adapter
and the conditional result and frame proofs retain their existing
admission boundaries.

The ABI projection encodes an ordinary returning package-call candidate
with explicit native operand roles. The scoped address role links the
buffer binding to the direct count operand. The codec checks the access
mode, operand order, widening and zero padding. The candidate receives
distinct function and primitive-obligation identities, and the native
comparison uses its decoded operands for emission. The codec round trip
and both FUNCTIONS refusals are checked independently. The server
replays the ordinary body to reconstruct the reviewed adapter, then
binds both identities to the exact selected primitive and new
obligation. A stale builtin publication loses the conditional
correspondence even when its implementation hash stays the same.
Publication for the ordinary candidate still requires its own checks.

The graph membership and source verification paths now recover the
ordinary scoped call requirement from its decoded body and resolve the
registered primitive through the normal target walk. The source
validator derives the obligation under the ordinary ImplHash and
compares it against the stored obligation set. A transient comparison
with both ordinary wrappers reproduces the authoring obligation
identities. The validator refuses an empty or incomplete set. This
comparison does not enable publication of the candidate FUNCTIONS rows.

Ordinary `read` and `write` can now be staged through the workspace
authoring API after resolving the exact reviewed builtin publication
and replaying the correspondence. The ordinary bodies and their
resolved primitive obligations survive a cold server reopen. The
workspace codec accepts their scoped call shape. The workspace test
uses the restored exact builtin. Authoring against a different
builtin publication still refuses before any candidate is stored.
The cold replay uses the File store. Recomputing the local workspace
selection ignores verification rows with external endpoints, as the
publication view already does. Source validation still re-derives and
checks those obligations against the linked package graph.
Workspace verification replays the ordinary transfer against the exact
stored primitive obligation and the resolved primitive premise. The
report lists each ordinary implementation under `ordinary_transfers`,
with conditional status, the correspondence identity and the primitive
contract hash. It no longer lists these implementations as having no
behavioral obligations. The dependency gate checks the exact call site,
public contract and selected Linux implementation. It records the
primitive registry assumption and the caller's correspondence query in
the dependency report. The commit gate requires this replay for every
scoped ABI body before publication.

Native lowering can use the stored ordinary bodies and the exact
primitive links from the workspace target walk. The emitter preserves
operand order and checks the requested count against the slice length
before converting its live borrow to a raw address. The cold-workspace
probe compiles the emitted code with optimization levels 0 and 3 and
checks short writes, short reads, the untouched read suffix, EOF and
invalid descriptors. An out-of-bounds count fails before the primitive
call. Removing the selected primitive publication
fingerprint blocks lowering. These bounded observations exercise the
emitter. Behavioral caller proofs remain open.

The published representation keeps the ordinary bodies, pinned import
and call-compatibility obligations. The package codec requires the exact
target and profile and checks that each scoped call has a pinned import
and a single matching obligation. The server resolves the imported
provider and re-derives the entire obligation on import. It also
replays the approved correspondence through the dependency gate. The
cold replay refuses an unavailable builtin and a substituted obligation
context. It imports the exact builtin followed by the published
ordinary transfers and builds the library through `build_package`.

The same ordinary ABI form covers `close` and `fcntl`. It zero-extends
the descriptor and command from U32 and preserves the full U64 argument
to `fcntl`. Correspondence re-derives the comparison body and checks it
against the separately approved descriptor catalog and exact raw builtin
selection. The report carries the descriptor premise with its original
command constraints. The cold publication probe compiles and executes
`F_GETFL` and `close` at O0 and O3, checking the access mode, a single
descriptor release, EOF and EBADF. The host observations cover the
exercised cases.

`open` and `openat` add a scoped CString argument. The Rust emitter
receives a shared `CStr` reference and forms the native address inside
the call. The typed body fixes the string's position, the sign extension
of I32 operands and the zero extension of the U16 mode. The branch's
approved catalog replays the complete ABI comparison and retains the
conditional descriptor, error and file-effect entries. The cold
publication probe exercises relative paths via `open`, a directory
descriptor and `AT_FDCWD` via `openat`, plus ENOENT and EBADF. A
canonical body that substitutes an untyped word for the string address
fails validation.

### Regeneration of the reviewed Linux package closure

The [current-authoring recipe](tools/bootstrap/regenerate_linux_io.py)
recreates the four registered `builtin` wrappers and seven reviewed
`syscalls` interfaces through MCP. It takes the prototype and approval
identities from the [I/O review](draft/reports/implementation-073-075-linux-transfer-review.json)
and the separate [lseek review](draft/reports/implementation-073-075-linux-lseek-review.json).
Each syscall requires a conditional correspondence report.
The same recipe builds the Linux `stdlib` subset used by the compiler's
standard-stream path. It recreates the File and TransferError
declarations, restamps the selected archived stdio bodies and binds
them to the exact regenerated syscall publication. Publication requires
the cleanup, ownership, read, write, write-all and consuming-close
checks. The Linux scope includes `stdin`, `stdout`, `stderr`, `read`,
`write`, `write_all` and explicit owned `close`. The shipped
catalogs and their consumers retain their historical bindings until the
full active dependency closure has been regenerated.

```mermaid
flowchart LR
    Recipe["Current source and exact review packet"] --> File["MCP authoring with File"]
    Recipe --> SQLite["MCP authoring with SQLite"]
    File --> Compare["Compare publication bytes and build inputs"]
    SQLite --> Compare
    Compare --> Git["Restore three archives from clean Git"]
    Git --> Cold["Cold File and SQLite imports"]
    Cold --> Builds["Replay Linux O0 and O3 builds"]
```

The two authoring runs agree on all three VersionHashes and on archive files
outside the verification history tables. The receipt records the
timestamped history checksums for each run. Cold import first rejects
`syscalls` without its builtin and `stdlib` without syscalls. It then
admits all three in dependency order and reproduces their native build
inputs and exports at both optimization levels. The verified File
cleanup remains private. These checks exercise the reviewed closure on
Linux x86-64.

| Publication | VersionHash |
| --- | --- |
| `builtin` | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` |
| `syscalls` | `553f96e3ced20967ef556d81894cfa6b1dfe87ca5e172135ee2ae553d1ce28db` |
| `stdlib` standard streams with shared archived types | `4b69a914afbdd62999f4b282607c4a3f8d673a04ddd8aa97b27522deb4439659` |

Extending this publication with `stderr` and owned `close` yields stdlib
VersionHash `104fa5d0986ab2da68c9ef3747967657ce9662ca593c9658447d935b7e377551`.
File and SQLite cold builds at O0 and O3 replay identical receipts and
check a child process with inherited descriptor 2. The child observes a
separate close-on-exec duplicate, writes the exact message to captured
stderr, consumes the duplicate through `stdlib.io.close` and observes
`EBADF` when querying it afterward. Descriptor 2 remains open with its
original flags. Substituting a read-only descriptor 2 makes acquisition
return an error. The recipe records these observations in `replay.json`
along with the rebuilt package identities and build inputs.

Build the current `llmlang-server` with the `unified-conformance`
feature and use an output directory whose parent already exists.

```sh
python3 -B tools/bootstrap/regenerate_linux_io.py \
  /path/to/llmlang-server /path/to/new-linux-io-output
```

The output contains the three package archives and `replay.json` with
the exact obligation, implementation, tool and build input identities.
The [first two-package replay](draft/reports/implementation-073-075-linux-io-replay.json)
used the daemon built from `2cc4a8a6f54c8d03aa616283be2103c19a6e58d4`.
The [first three-package replay](draft/reports/implementation-073-075-linux-stdio-replay.json)
used the daemon at `54759623` and a narrower fixture declaration of
`stdlib.IoError`. The first-block decimal formatter also uses that name
through `TransferError`, with the full archived variant list. The
combined workspace rejects both declarations under the same name.
The [shared-type replay](draft/reports/implementation-073-075-linux-stdio-shared-types-replay.json)
retains the full archived `FileAccess`, `IoError` and `ReadOutcome` enum
identities, including their variant order and payload types. The recipe
recomputes the File and TransferError identities and re-verifies every
affected provider. Both stores replay identical exports and build
inputs for the new stdlib version. The full stdlib and syscalls catalogs
and the production bootstrap closure remain open.

A separate authoring probe retained the regenerated `syscalls` version
and its exact `syscalls.close` interface, recreated the shipped
`stdlib.File` descriptor record, and submitted the
`c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac`
cleanup body. The authoring call reached the unconditional admission
gate in [put_unified_function](draft/src/server/changes.rs) and returned
`File cleanup requires the admitted exact close provider`.

The cleanup diagnostic now replays the exact retained interface and
target binding, the ordinary close body and its stored call obligation
against the linked builtin. It checks the approved status outcome and
conditional descriptor-release effect. A separate query identity links
the proposed cleanup source and signature to those inputs. The cold
probe compares this evidence with the provider's own verification and
checks that a missing publication or a different resource operation
supplies no conditional premise. The workspace revision is preserved on
all refusal paths.

The candidate now goes through the ordinary verification
closure walk as an isolated root. The walk extracts the exact close
reference from the canonical File body, resolves the proposed import
and follows the selected close implementation to the raw builtin.
The diagnostic derives the normal call-compatibility obligation between
File.dispose and that close implementation. Its context includes both
contracts, the Linux target binding and the fingerprint of the selected
publication's version and imports. Renaming the callback parameter
preserves the obligation identity. A stale proposed version produces
no obligation and cannot fall back to the current workspace import.

For the exact rule-free caller and interface contracts, the local
checker covers the vacant entry and both classes of return from an
owned entry: success and errno. An owned descriptor is a nonnegative
I32, so the U32 conversion preserves its value. The owner is consumed
once before the call. On either returned status, the slot remains
vacant and the result is `Ok(Unit)`. A vacant entry has no close call.
The case split assumes a well-formed exclusive slot and considers
returning paths. The query binds the normal obligation, the checked
Rust caller and return-path identities, the reviewed syscall catalog
and the raw primitive contract. The exact Linux kernel and
no-return-interposition premises remain open. The diagnostic labels
this evidence `CHECKED_CONDITIONAL`. A caller contract with rules stays
`UNCHECKED` under this checker, including the negative control with a
false postcondition. Neither case creates a stored verification run.

The exact named, rule-free Linux File cleanup can be staged in a
workspace. The ordinary graph records its declaration and close
requirement, and change-set validation replays the checked binding before
storing its compatibility obligation. Workspace verification replays
the check on the staged row and compares it with that exact stored
obligation. A stale import rejects the change set. A spelling change
with the same implementation identity preserves the stored row and
is rejected as an immutable conflict. Verification reports the
conditional evidence and denies publication while executable cleanup
admission remains open. The unified workspace can select an exact
`stdlib.File` type through `bind_structure_type` for Linux x86-64
System V ABI version 1. The associated `stdlib.File.dispose` binding
then requires that layout's declaration as its exclusive receiver and
the exact public contract. Verification binds the stamped version,
type, layout and interface to its cleanup evidence. Rebinding to a
different File revision under the existing method fails atomically.

The diagnostic also checks the [emitted descriptor helper](draft/src/server/native_record.rs)
against a bounded [affine transition](draft/src/server/native_resource/affine/release.rs).
The exact record must forbid copying and expose its signed descriptor
slot through an exclusive receiver. The checker matches the complete
emitted helper, consumes the abstract owner before the callback on the
owned path, and checks that both entry cases exit without an outstanding
owner. Its scope assumes valid entry states and the semantics of
`core::mem::replace`. The close premise remains conditional and carries
the recorded Linux error qualifications.

```mermaid
stateDiagram-v2
    Owned --> Vacant: Replace descriptor with -1
    Vacant --> Vacant: Skip close on a vacant entry
    note right of Vacant
        A take from Owned calls close once
        after updating the slot.
        The returned status leaves the slot vacant.
    end note
```

The native probe compiles the emitted helper at O0 and O3. It observes
one close on a real socket, checks that a second release skips the
callback, and observes the same vacant state after a simulated failure.
Checker mutations cover the wrong record field, delayed consumption and
a callback on the vacant branch.

The diagnostic also projects a canonical `file_release` body from the
checked source. Its identity carries the exclusive receiver, exact
record revision, descriptor field, exact `syscalls.close` requirement
and discarded status. Renaming the callback parameter preserves
BodyHash and ImplHash. Changing ownership mode, receiver position,
status disposition or the interface fails a codec check. A modified
callback form, including an asynchronous closure, fails source
projection.

The named text codec covers the shipped `fd` slot. It retains the
callback parameter spelling, exact exclusive receiver signature and
single close requirement. Both accepted statement spellings render
with a wildcard discard. The FUNCTIONS row codec reconstructs the
same canonical body from text alone and checks its original BodyHash
and ImplHash. The round trip exercises raw Protobuf rows, and checks
reject a missing reference, a changed operand or a noncanonical
spelling. A source rename changes the retained text with the same
body and implementation identities.

```mermaid
flowchart LR
    Source["Checked File.dispose source"] --> Body["Canonical comparison body and ImplHash"]
    Source --> Text["Canonical named text and exact references"]
    Text --> Body
    Body --> Replay["Conditional diagnostic query"]
    Helper["Checked helper and exact descriptor field"] --> Replay
    Close["Selected close interface and raw syscall premises"] --> Replay
    Body --> Closure["Verification closure from the proposed import"]
    Receiver["Reached exact File pin in its owning stdlib"] --> Cleanup["Selected associated dispose binding"]
    Cleanup --> Closure
    Closure --> Close
    Closure --> Obligation["Exact caller compatibility obligation"]
    Obligation --> Replay
    Obligation --> Cases["Conditional case split for rule-free contracts"]
    Cases --> Replay
    Body --> Rust["Checked Rust comparison"]
    Helper --> Rust
    Close --> Rust
    Rust --> Replay
    Rust --> Native["Assembled owning module and Drop"]
    Close --> Native
    Native --> ArtifactCheck["Check actual helper, Drop, disposer and close return"]
    ArtifactCheck --> Publication["Commit or cold import with checked source and exact obligation"]
    Stored["Named FUNCTIONS row, associated binding, pin and carried obligation"] --> Publication
```

The diagnostic query checks the candidate identity against the same
record and field as the helper and the exact retained close requirement.
The Rust comparison binds the emitted helper and caller to the exact
record, selected close and ownership query. The caller holds an exclusive
borrow and converts the taken nonnegative I32 descriptor to U32 at the
close boundary. The helper takes the slot before calling close, discards
the returned I64 status (including raw errno), and propagates a checked
language error with the slot already vacant. A vacant slot returns
success without calling close. The checker compares both complete
items and rejects a different callee, descriptor operand or checked
error path. The exact kernel and environment premises remain conditional.

The O0 and O3 probe stages the exact File declaration and ABI layout
through the workspace API and compiles the comparison from the layout
selected for the associated method using the ordinary record emitter.
It uses the generated private descriptor slot, the
FileAccess enum, the native acquisition method and the independently
lowered ordinary close export. The layout checks cover offsets 0 and 4,
size 8 and alignment 4, and Rust checks the emitted geometry again during
compilation. The run exercises socket EOF, repeated explicit cleanup,
EBADF and a simulated checked language error on that record.

The diagnostic also independently checks the lowered close body. It
requires one call to the exact raw implementation with Linux syscall
number 3, the forwarded descriptor and five zero words. If the raw call
returns, the wrapper returns its I64 status inside Ok. This local check
covers the Rust result channel and retains the conditional Linux
premises. The probe compares the check identity with the independently
compiled translation unit and rejects a changed native provider or an
extra checked-error branch.

The ordinary native lowerer replays the associated cleanup from its
owning workspace, checks the exact stored obligation and validates the
selected layout and both call edges before emitting Rust Drop. It selects
the checked private slot helper and calls a Unit destructor. The
destructor aborts on an unexpected checked error. After record modules
are assembled, an independent syntax comparison requires the exact
resource owner, the complete Drop and disposer, and the private helper
that clears the field before invoking close. It checks the selected
close body's only return path in the assembled module source and binds
it to the replayed call and raw primitive. If the raw syscall returns,
the wrapper produces the ABI status inside Ok. These source checks
apply to the hosted Linux fragment with a flat, host-order File layout.

The O0 and O3 probe invokes the ordinary native output path on the
cold-imported cleanup publication. A test entry into the generated owning module
constructs the emitted File record. Scope exit with a real socket
produces peer EOF and an invalid descriptor. Automatic cleanup of an
already closed descriptor completes on a returned EBADF. The comparison
also exercises a simulated checked error separately through the helper.
Mutations of the assembled source remove the Drop call, replace the
descriptor operand, suppress the checked error or replace the abort.
The source checker rejects all four before compilation.
The target and verification walks follow a reached File declaration in
the owning stdlib signature or record dependencies to the selected
associated cleanup, including when a package-call edge reaches the
stdlib implementation. The implicit edge resolves `syscalls.close`
from stdlib's own import and retains the exact provider publication.
The archive codec requires the named Linux operation, an associated
`stdlib.File.dispose` binding, an exact `syscalls` import and one
call-compatibility obligation for the retained contract. The local
membership graph excludes obligations with external endpoints. The
archive carries the row, and cold admission re-derives it against the
restored owner and exact provider publications. Commit and cold import
both replay the checked native output before installing the publication.
The probe rejects an unbound draft, an archive without an obligation,
a missing provider and a re-keyed substituted obligation. It builds the
restored library and checks that its emitted
source and selected call edges match the workspace. The kernel premises
remain conditional. A dependent package using ordinary File acquisition
and the complete active stdlib I/O pipeline still require their own run.

The acquisition diagnostic validates the complete shipped `stdin` and
`stdout` bodies after exact record and enum repinning. It retains the
standard descriptor, minimum duplicate descriptor `3`, the flag query on
a shared loan, both errno projections and the access-mode rejection. It
records the exact source projection and identifies the selected ordinary
`fcntl` wrapper and its raw builtin edge. `F_DUPFD_CLOEXEC` and `F_GETFL`
must both belong to the exact approved descriptor catalog. A changed
error variant is rejected before provider selection. This conditional
diagnostic supplies exact inputs for ownership checking and native
lowering. The ownership replay also requires the selected File layout,
the stored cleanup obligation and the checked `File.dispose` binding.
Both operations must resolve the same exact `syscalls` publication and
raw primitive. A missing cleanup obligation prevents ownership evidence
even when the `fcntl` selection remains valid.

```mermaid
flowchart LR
    Source["Named stdio body and exact record and enum pins"] --> Projection["Complete source comparison"]
    Projection --> Duplicate["F_DUPFD_CLOEXEC on standard descriptor"]
    Duplicate -->|errno| Empty["Mapped error and no acquired owner"]
    Duplicate -->|duplicate| Flags["F_GETFL on shared loan"]
    Flags -->|errno or incompatible access| Cleanup["End loan and dispose once before error"]
    Flags -->|accepted flags| Transfer["End loan and transfer the same owner"]
    Pin["Exact syscalls import and raw primitive"] --> Cases["Approved conditional fcntl command cases"]
    Cases --> Duplicate
    Cases --> Flags
    Disposal["Exact File disposal and checked close obligation"] --> Cleanup
```

The diagram describes the exact source exits replayed by the affine
checker under the selected provider premises. A duplication failure has
no owner or disposal. Both errors after acquisition end the shared loan
and consume the duplicate exactly once. Success transfers the same
owner to the caller with no local cleanup. Negative controls reject a
missing or repeated disposal and a disposition while the loan remains
live. The query binds the checked source, both provider selections and
the exit paths. It provides conditional ownership evidence for the
source fragment. Acquisition publication still requires correspondence
with native lowering and a runtime test through the ordinary caller.

The acquisition diagnostic now also emits a checked Rust comparison
item. It binds the exact `fcntl` return body and the ownership query.
Both `fcntl` calls use their selected ordinary wrapper. The duplicate
enters the private File constructor before the shared flag query. The
error paths preserve their exact `IoError` variants and use the checked
File Drop already emitted in the same owning module. The success path
moves the File into `Ok`. An independent syntax comparison rejects a
different descriptor passed to the constructor, a changed flag query,
or a replaced success transfer.

The native probe compiles the comparison item with the cold-imported
File record, its ordinary Drop and the exact emitted `fcntl` wrapper at
O0 and O3. It observes a real duplicate of a standard descriptor and
checks that dropping it closes the duplicate while the original socket
stays valid. A separate fault-injected copy exercises duplication errno,
flag errno, incompatible access and a checked flag error after a real
duplication. These host observations are bounded and distinct from the
conditional kernel evidence. The same checked fragment is available in
the diagnostic and in the ordinary emitter.

The proposal now carries an exact canonical `file_acquisition` body and
the named FUNCTIONS row that reconstructs it. The body pins the owned
File declaration, its access enum, the IoError enum and the exact
`syscalls.fcntl` requirement. It records the fixed duplicate operands,
the flag query on a shared duplicate, the access mode and all four exits.
The fcntl selection query binds the candidate implementation identity.
Named local renames preserve BodyHash while the exact named text
round-trips through the FUNCTIONS codec. The codec rejects modified
commands, exits or nominal pins. This extends the named projection
through the existing storage fields and Protobuf row format.

Ordinary authoring stages the Linux acquisition with a rule-free
function contract and rejects a stronger public binding. The dependency
gate replays the declared `fcntl` site under the precise descriptor
catalog and the checked ownership exits. Publication and cold import
replay its `fcntl` obligation and the matching File cleanup from the
owner's exact dependencies. Native output places the checked acquisition in the
owning record module and rechecks the assembled body, `fcntl` return
path and selected Drop before installing the publication. The archive
requires a Linux binding, the pinned import and one compatibility row.
The cold test rejects a missing provider and a re-keyed obligation with
a substituted context. A Rust consumer linked to the restored library
checks the lifetime of a real socket duplicate through the ordinary
`stdin` binding. The dependent LLMLang launcher with verified ordinary
read/write clients remains a separate acceptance run.

The correspondence query now carries the conditional byte-transfer
model under the ordinary ImplHash. It derives the result domain and
successful-read frame from the approved registry and checks the
buffer role and extent against the ordinary operands. The native test
compares those guarantees with the reviewed adapter's independently
resolved premise to test the ordinary model against actual outcomes.

Authoring and the native comparison derive the same primitive
call-compatibility obligation from the normal target selector and the
builtin publication's import fingerprint. Unified transfer evidence
requires the reviewed provider identities and builtin publication. The
tests regenerate the obligation after changing the builtin version or
its import map and check that review applicability still fails. The
authoring diagnostic reports the candidate obligation and any matching
catalog digest. The obligation is unchecked, and the dedicated adapter
body remains outside admission.

The native comparison now emits the forwarder and its reached wrappers
and builtin through the native package entry point. The test supplies the
two reviewed comparison bodies explicitly and checks the emitted edges
against the call-obligation inputs. A missing builtin publication
fingerprint fails lowering. The generated module is compiled at O0 and
O3 and exercised by the existing socket fixture.

```mermaid
flowchart LR
    Source["Typed caller and ordered operand slots"] --> Entry["Replay entry loans at the decoded occurrence"]
    Provider["Selected provider, binding scope and import pins"] --> Premise["Resolve the approved conditional transfer premise"]
    Review["Reviewed catalog, wrapper and builtin publication inputs"] --> Premise
    Provider --> Edge["Derive exact call-compatibility obligation"]
    Entry --> Evidence["Bind conditional result and frame evidence"]
    Edge --> Evidence
    Premise --> Evidence
    Evidence --> Coverage["Cover every reachable leaf of the decoded body"]
    Entry --> Coverage
    Coverage --> Range["Check declared ABI result intervals"]
    Coverage --> Frame["Check the declared successful-read frame"]
    Evidence --> Replay["Check result and read suffix in native trace"]
    Native["O0 and O3 calls with captured buffer bytes"] --> Replay
```

The diagram shows the inputs to the conditional evidence. The caller
entry capabilities, Linux kernel facts and absence of return
interposition remain premises. A missing approved provider or exact
binding leaves the diagnostic without composed evidence. The positive
replay currently uses isolated comparison rows for the active read and
write implementations. The coverage query retains each ordered leaf's
transfer query identity, or a checked guard contradiction for an
unreachable leaf. It replays entry evidence against the decoded body
and suppresses the whole-body coverage claim when a reachable leaf
lacks evidence. Swapping two checked leaves fails even when both use
the same caller signature. For a signed `abi_result_range` postcondition,
the checker takes the smallest lower and largest upper endpoint over
the reachable branches' errno intervals and success bounds. It uses
the registered success cap for unconstrained counts and does not use
caller preconditions to narrow the bound. A declared range containing
both endpoints follows conditionally from the checked provider premises.
The comparison accepts `[-4095, 2147479552]` and cannot derive a range
that excludes errno or requires a success bound of eight. The diagnostic
binds the check to the exact contract rule and coverage query.
For `read_writes_prefix(dst)`, the checker uses the named writable
destination and the extent index in its exact prototype. Every reachable
leaf must carry a checked successful-read frame for that same range. A
literal branch that always calls `read` passes conditionally. A reachable
`write` branch leaves the clause unproved, and a frame moved to another
buffer fails evidence replay. The checked suffix frame applies to
successful reads only, including the whole destination at EOF. Other
memory effects require their own proofs.
Executable caller admission using the result and frame, and cold
publication of the fully resolved stdlib component remain open. At O0 and O3 the test
captures the raw result and the eight buffer bytes before and after each
call. The server-side test checks the five observations against the
resolved call query hashes and substituted result bounds. For successful
reads it compares the suffix from the returned count, including the full
buffer at EOF. The independent socket fixture checks the transferred
bytes and the expected results. Trace mutations reject swapped sites,
success 9 for count 8, invalid errno, an excessive extent and changed
suffix bytes. A negative read result carries no successful-read frame.
The write trace checks the count result without inferring a memory frame.
These observations apply to the two native test builds.
The diagram was checked against the source. GitHub rendering was not
checked.

The initial `stdlib.io.read` authoring diagnostic replayed the checked
Linux source against an ordinary `syscalls.read` publication. The replay
re-derives the selected wrapper's primitive obligation and compares it
with the only stored row for that wrapper. It substitutes the exclusive
destination and its intrinsic slice length for the reviewed buffer and
count parameters. The read source checks the empty-request and invalid-access
returns before the call, forwards a positive count without another
write, and uses the successful frame for EOF. An errno carries no
successful-read frame. The query binds the exact named source, typed
prototype, contract rule, resolved wrapper and raw primitive. The
executable path also checks canonical body admission and native output.
The cold-provider fixture checks
short read, EOF, oversized success and errno against the projected
domain and rejects a changed count operand and a changed syscalls pin.

The named File read candidate now reconstructs its canonical body in the
FUNCTIONS codec. That body carries the exact File, access, outcome and
error pins, the retained `syscalls.read` requirement, and the ordered
errno groups and fallback. The destination and its length share one
parameter index. The candidate's BodyHash and ImplHash enter the
conditional source query. Named local renames preserve BodyHash. The
wire round trip reconstructs the body from text and rejects disagreement
between that text and a re-keyed errno mapping. Package admission
requires the exact public Linux binding, the pinned syscall import and
the single derived compatibility obligation.

The candidate's Rust comparison checks the complete File read item and
the selected ordinary syscall wrapper. The File read borrows the same
record and exclusive destination, computes the count from that slice,
and preserves the order of the two early exits, the errno mapping, EOF
and the positive byte count. The wrapper check binds its bounds guard,
exclusive pointer, ordered Linux ABI words and returned raw I64 to the
same primitive used by the source query. The native query retains both
checks and the exact definition identities. A changed count, returned
payload, errno variant or wrapper buffer pointer fails replay.

The [native comparison harness](draft/src/server/native/adapter_probe.rs)
compiles the checked File read in the exact File record owner with the
same lowered syscall wrapper at O0 and O3. Socket pairs exercise an
empty request, a write-only File view, nonblocking errno, a six-byte
read into an eight-byte slice and EOF. The fixture compares all eight
bytes after the read and EOF and checks the actual result variants.
These observations apply to the comparison builds. The ordinary
`stdlib.io.read` binding also uses the same checks. Verification replays
the single prefix contract under the approved Linux premise and checks
that the read only borrows its File. Publication
and cold import re-derive the compatibility row, and lowering checks the
assembled read item, its selected syscall wrapper and the associated File
cleanup. The cold fixture rejects missing dependencies and re-keyed
compatibility rows, then links an independent Rust consumer to the
restored package. It checks a short read, suffix preservation, EOF and
cleanup on one acquired descriptor. A dependent LLMLang launcher that
also exercises `write_all` remains open.

The Linux File writer shares the canonical transfer codec and exact
publication checks. Its source borrows the buffer for reading and passes
that buffer's length to the reviewed `syscalls.write`. An empty request
returns zero before the call. A nonempty request maps a raw zero result to
`WriteZero` and a negative result through the authored errno mapping.
Under the registered return domain, a positive result gives progress no
larger than the source slice. This is the local fact the `write_all` loop
needs for its suffix update. Interrupted writes may repeat, so this
conditional fact does not establish loop termination. The cold fixture
checks access refusal for the `stdin` File and a real returned count and
peer bytes for the `stdout` File through the restored `stdlib.io.write`
export. It also refuses a re-keyed writer obligation. The shared codec
derives the prior read identity from its existing canonical fields.

The [named File write loop](draft/src/library/canonical_ast/file_write_all.rs)
preserves the shipped Linux `write_all` guard and shared suffix. It resolves
the source name to the exact local `stdlib.io.write` implementation and
contract, then stores those pins in the named call. The package check
replays the selected writer and its stored call obligation, matches the
nominal File and TransferError declarations and confirms the registered
slice length intrinsic. This avoids extending unqualified source lookup
to archived or restored functions.

```mermaid
flowchart LR
    Pin["Exact local writer and stored obligation"] --> Bound["Successful count ranges from 1 to remaining bytes"]
    Loop["Checked source guard and shared suffix"] --> Bound
    Bound --> Add["Advance within the original slice and U64 range"]
    Loop --> Retry["Interrupted retains count and retries"]
    Loop --> Error["Other errors return the cause and count"]
```

For a slice of length `L` and transferred count `p`, the invariant
starts at `0 <= p <= L`. The guard makes `L - p` positive, so a successful
writer result `c` satisfies `1 <= c <= L - p`. The
[source check](draft/src/server/write_all.rs) verifies integer inequality
certificates for the suffix and for `p + c <= L <= U64::MAX`. The
negated guard and the invariant give `p = L` on normal exit. Both error
branches preserve the count accumulated before the call.
An independent bounded check uses widened arithmetic at small sizes and
near the U64 limit. The cold regression checks source replay against the
restored writer. It rejects a changed slice start and a re-keyed loop
obligation. This establishes conditional source safety. Repeated
interruptions and blocking are outside the progress argument.

The [Rust translation check](draft/src/server/write_all/native_loop.rs)
binds the emitted loop to the source query and the exact checked writer.
The emitted call borrows the same File and the suffix of the original
slice. The Rust loop propagates a Toolchain error through the outer
Result. It returns `InvalidInput` for zero or oversized success counts
before advancing. That guard is unreachable under the approved writer
premise. The independent translation check rejects altered suffix
starts, writer symbols, count guards, retry branches and error counts.

The publisher records one exact local call obligation. Its context
includes the source and Rust query hashes, which bind the checked
TransferError layout and the selected writer's evidence. The target
closure reaches the pinned writer and File cleanup. The emitter rechecks
the actual loop in the same record module as its already checked writer
before building the artifact.

The [cold publication fixture](draft/src/server/native/adapter_probe.rs)
verifies and commits the ordinary Linux binding, restores it in a fresh
catalog with the exact dependency archives and builds it by VersionHash.
The [Rust consumer](draft/src/server/native/adapter_probe/write_all_probe.rs)
links the restored export and observes the exact bytes on a socket and
the `StorageFull` cause with a zero count on `/dev/full`. The same probe
compiles the checked loop separately at O0 and O3 with a scripted writer.
That control checks empty input, short writes, interrupted retries, errors
after partial progress and rejection of impossible success counts. Each
script records the expected suffix for every writer call.

The [named hosted stdio entry](draft/src/library/canonical_ast/stdio_entry.rs)
projects the unchanged Linux hello-world body with its byte literal,
owned File acquisition and exclusive write borrow. The canonical body
retains the two ordered package requirements. The authoring check
matches those retained prototypes with their original nominal File and
error declarations. A workspace may retain those declarations only
when the exact selected stdlib owns identical rows. The check replays
that publication, including the stdout ownership and cleanup evidence and
the write loop's source and Rust queries. Both I/O error branches return
exit status 1. A successful write returns 0, and the Toolchain's outer
error channel remains explicit in the compared Rust item.

~~~mermaid
flowchart LR
    Src["Original LLMLang entry and exact interface requirements"] --> Acquire["Acquire owned stdout File"]
    Acquire -->|I/O error| Failure["Exit 1"]
    Acquire -->|Owned File| Write["Borrow File and write the literal bytes"]
    Write -->|I/O error| Failure
    Write -->|Success| Complete["Exit 0"]
~~~

The diagram shows the domain-result branches. The checked Rust form
supplies the File cleanup through the owned local's scope. The
[comparison fixture](draft/src/server/native/adapter_probe/stdio_entry_probe.rs)
links the ordinary restored stdlib artifact at O0 and O3 and exercises
capture, a full output descriptor and a read-only stdout descriptor.
Its controls change the File borrow, the selected package version and
the emitted exit branch.

The ordinary publisher keeps both package call obligations with the
exact binding, provider inputs, source query and native query. Lowering
checks both selected implementations and compares the assembled hosted
main and wrapper with the checked entry. Selected-output replay rechecks both providers
against their existing obligations. The fixture
requires the five shipped process cases before commit, restores the
published example with its exact dependency archives, and exercises the
restored LLMLang executable independently. It also repeats all five
process cases in a workspace opened from the restored archive. It rejects a re-keyed caller
obligation and a build request with a different stdlib version.
Conditional provider evidence and finite process-case observations
remain separate results.

A provider that returns `9_i64` for an eight-byte request satisfies
the scalar result type and violates the successful transfer bound.
A provider returning 6 may still violate the read contract by writing
byte 6 of an eight-byte buffer. The exact syscall pin, operand mapping and
independent extent and prefix facts all matter. The raw primitive result alone does not establish either property for
a replacement adapter.

The shipped Linux `syscalls.write` signature is
`(fd: U32, buf: ReadBuffer<count>, count: Usize) -> AbiResult`. Its source
passes syscall number 1 to `builtin.syscall`. PC-9 confines the raw Linux
return word to the registered primitive wrapper in `builtin`. The
[section 5.13 comparison](draft/adr/implementation-073-075-unified-profile.md#513-system-call-adapters-in-canonical-comparisons)
already preserves the original signature and contract, the read-only
buffer linked to parameter 2, the three zero words and the ordinary
return. The comparison derives BodyHash
`47f2f4bf4b4f45f33913758e7e2436cfcba118abea5a5e04ea5aebd126139755`
and ImplHash
`974ebf31a32a8dd0ea7f467a92a6f608e1b83db9f7b8e7dcd5bee74f99252b71`.
The body retains the exact `builtin.syscall` interface, signature and
required contract. Resolution selects the converted builtin by the
separate exact package VersionHash.

The shipped syscalls binding version 39 uses trusted historical catalog
`83cc4698bcb6d70cb5e9d2392e4235a07fbb275f1e264e82de9470f0ff0fcb04`.
The trusted historical version 40 catalog is separate from the approved
two-entry unified catalog.
The [comparison report](tools/check_syscall_projections.py) derives
`3bb54600bf133b1388db4adf79ad79f8fbb4240a1bbb82d6be328fda79983da5`
for the 358 re-keyed facts. This digest is unapproved. The FUNCTIONS
validator refuses `syscall_adapter` at storage and graph admission, and
the scalar dependency verifier cannot discharge those signatures.
Publishing the codec's bytes, changing the spelling to `I64`, or
copying the historical registry would leave these obligations open.

The application's import slot is `stdlib:native_package`. Its current
historical binding VersionHash is
`252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1`.
A unified caller requires the current unified stdlib VersionHash and
both retained v2 interface rows. Each v2 identity includes the qualified
name, public contract and exact signature. The pinned V15 source gives
these two distinct platform signatures under each historical name:

| Required name | Linux FunctionSignatureHash | macOS FunctionSignatureHash |
| --- | --- | --- |
| `stdlib.io.stdout` | `44b786f36d8032fd152ca9bb85da8620c77b0d5653af0e6c9bb2765708b8d9d0` | `001e3d6984b705e4fbf8301ece209eaeb3d8b31bd5bfe3acec6853fc3e6c4745` |
| `stdlib.io.write_all` | `e0d017fe3c3759e78280b0c2dbcd34ccbc4b73ff8072975527d17da9325e1ef4` | `e39728ea2f9510b2ebb6ce71a7b4d276203e186441f324dcfc67c54b4a09eddc` |

Both historical names use public contract
`64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509`.
The Linux `stdout` returns an owned file or `IoError`. The Linux
`write_all` exclusively borrows that file, shares a byte slice and
returns Unit or a transfer error. The scalar requirement resolver only
admits scalar prototypes and rejects multiple revisions of a qualified
spelling. A package version by itself supplies neither the retained
interface rows nor a representation of ownership, result alternatives
and target selection. On a fresh workspace, retaining the exact
shipped Linux prototypes with the historical slot fails graph validation
on the missing Structure target
`b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae`
in `stdout`. The published provider's historical pin cannot supply
that structure in the candidate workspace. The shipped Linux path uses
`syscalls.fcntl`
to acquire and check stdout and `syscalls.write` to transfer bytes.
`stdlib.io.write` also needs the signed interpretation of `AbiResult`
for the successful count, errno and a zero-write result.

**Historical alternatives before the owner selected `I64`.**

1. **Retain the original raw syscall APIs.** Approve a reviewed,
   exact ADR-059 consumer catalog against the selected builtin and
   admit the section 5.13 adapter where its signature, word conversions,
   transfer and fact match. Define only the raw-result observations
   required by the live Linux I/O closure, including signed errno and
   count interpretation. Retain the Linux resource and result
   prototypes for a Linux caller. Select an explicit target-specific
   requirement rule or a shared public resource type before exposing the
   same names to a portable caller. This route can host the unchanged
   `syscalls.write` and `fcntl` source. The unchanged hello-world
   test stays blocked until its exact non-scalar requirements, byte
   borrow and error branches can all be admitted.
2. **Expose a new typed I/O API.** Keep raw `AbiResult` confined to
   the implementation boundary and specify a typed count-or-errno
   result and portable owned file in new public interface revisions.
   Review the exact ADR-059 facts and proofs for that boundary too.
   The existing `syscalls.write` source remains outside unified
   authoring. The new I/O test must target the new interface revisions,
   and the unchanged hello-world test remains a historical witness
   until its caller can use the approved public prototypes.

The remaining public I/O path needs provider and dependency verification for the ordinary
`read`/`write` calls while the three dedicated continuations stay
unbound. Then review the exact `fcntl`, resource cleanup and stdlib
requirements reached by hello-world. Acceptance requires a cold
Protobuf restore and build of the unchanged example with exact
VersionHash and retained prototypes. The native run must emit
`Hello, world!\n` and return 0, return 1 on `/dev/full`, and refuse
a changed provider pin or wrong interface/signature before producing an
artifact. The read/write controls must keep the observed count, EOF
and raw errno, and reject a changed buffer extent, syscall operand or
primitive binding. Approval of the candidate digest alone is insufficient.

#### Linux hello-world Git replay (127, 128, 139)

The [Linux stdio conformance test](draft/src/server/native/adapter_probe/stdio_entry_probe.rs)
commits the generated `builtin`, `syscalls`, `stdlib` and
`0001-hello-world` archives to a private Git repository. It imports only
the tree extracted by `git archive` into empty File and SQLite catalogs.
Each catalog rejects the application before its dependencies are
available and then reproduces the exact application publication inputs.

The test records the restored application's O0 and O3 build inputs
before the Git replay and requires them on both cold builds. A changed
generated-source digest is rejected before compilation. Both catalogs
rerun all five archived process cases and both optimization levels
exercise the executable with captured stdout, full stdout and read-only
stdout. The test checks the status and output on the Linux x86-64 host.
The packages cover the reviewed I/O path. The complete unified toolchain
and bootstrap remain separate acceptance criteria.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml   --features unified-conformance --lib all_shipped_syscall_consumers_agree_with_the_registered_boundaries
```

#### Archived Linux hello-world entry comparison (018)

The [archive comparison](draft/src/server/stdio_entry_projection.rs)
lowers the immutable `0001-hello-world` entry for Linux x86-64 using its
original builtin, syscalls, darwin_io and stdlib snapshots. It checks
both regenerated call-compatibility rows against the archive and checks
the selected signatures, interfaces, contracts and implementations for
`stdlib.io.stdout` and `stdlib.io.write_all`. The historical projection
checks the complete emitted entry and its Linux runtime wrapper. It records the
owned File, the exclusive write borrow, the exact byte literal and both
exit paths. A control changes the write failure exit from 1 to 0 and
requires the historical comparison to refuse it.

The named frontend produces the same BodyHash from the archived source
and original interface references. The
[inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
records the match for this single Linux entry. The comparison uses the
original interface identities. The cold unified build described above
rechecks the active stdlib pin and its own caller obligations.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib every_shipped_row_has_an_explicit_equivalence_classification
python3 tools/check_unified_coverage.py --require-complete
```

#### Archived argument echo and raw hello-world (018)

The [argument echo comparison](draft/src/server/argv_echo_archive_comparison.rs)
checks the complete hosted byte-preserving entry and its exact four
stdlib bindings. It also follows the original join and descriptor
cleanup edges. The native witness checks a newline for no arguments,
empty arguments, non-UTF-8 bytes, and the write failure exit at O0 and O3.
The matched BodyHash is
`d135ae1a909681c61c5b9ebe99b1eadecda42c81ea7a522f49e2a9e90a627263`.

The [freestanding hello-world comparison](draft/src/server/raw_hello_archive_comparison.rs)
checks the original `syscalls.write` edge and its raw builtin provider.
Native runs at O0 and O3 confirm the output and failure on an unwritable
descriptor or full sink. Scripted replies separately exercise interrupted
writes, short progress, zero progress and terminal errors, with exact
ordered remaining suffixes. The matched BodyHash is
`0adaa40046d956032a3be2470ae3cd313267c8aaaac974418aa096ee8376a989`.
Both comparisons keep their archived source, emitted behavior and
verification obligations pinned. Unified storage rejects both forms.

#### Archived Linux syscall echo (018)

The [archive comparison](draft/src/server/raw_echo_archive_comparison.rs)
matches the portable stored entry under its original Linux x86-64
`syscalls.read`, `syscalls.write` and `libc.errno_message` bindings. It
checks all ten bodies in the selected closure and compares the stored
call obligations with those rederived by ordinary lowering. The
[canonical comparison](draft/src/library/canonical_ast/raw_echo_archive.rs)
and the complete emitted entry match at BodyHash
`c8f95a13b27c521c5db17cdedce586f5fbceffa0a391cd601b00d0d302bb2627`.
The archive storage guard rejects this comparison shape for unified
authoring.

```mermaid
flowchart TD
    R["Read into the 8192-byte buffer"] -->|"EINTR"| R
    R -->|"EOF"| OK["Return status 0"]
    R -->|"Other negative result"| D["Format negated error"]
    R -->|"Positive count"| W["Write buffer[sent..count]"]
    W -->|"EINTR or positive short progress"| W
    W -->|"Prefix completed"| R
    W -->|"Zero progress"| E["Return status 1"]
    W -->|"Other negative result"| D
    D --> S["Write the diagnostic once to stderr"]
    S --> E
```

The diagram shows where the two loops resume and which paths reach
diagnostic output. The prefix and suffix comparisons use the selected
providers' success bounds. The source borrows the initialized buffer
exclusively for a read, then borrows only the returned prefix for
writing. An interrupted write leaves the suffix unchanged. Short
progress advances it by the returned count. Neither zero progress on
stdout nor a diagnostic write error triggers a retry or a second
diagnostic.

The O0 and O3 scripted runs inject six ordered traces covering repeated
interruption, short progress, the full buffer boundary, a shorter
next read, early exits and ignored diagnostic-write results.
The ordinary Linux executable observes empty input, 20,003 binary
bytes, a write-only stdin reporting `EBADF`, and a full stdout sink
reporting `ENOSPC`. Injected outcomes are bounded caller observations.
The ordinary runs use the original kernel and diagnostic providers.

#### Archived Linux syscall copy (018)

The [archive comparison](draft/src/server/raw_copy_archive_comparison.rs)
matches the original six providers and all fourteen reached bodies.
The complete emitted entry and the
[archival canonical body](draft/src/library/canonical_ast/raw_copy_archive.rs)
agree at BodyHash
`440d6dd342f4e1f2c8bb82d28382059f56b951a6138089ad1e07de6c3be038ce`.
The comparison preserves raw Unix argument bytes, the two owned C
strings, their scoped `openat` borrows, input acquisition before
exclusive destination creation, and the 16,384-byte transfer buffer.
The checked prefix and suffix are scoped to the successful result
bounds of the selected Linux read and write providers.

```mermaid
flowchart TD
    P["Validate arity and convert both paths"] --> I["Open input"]
    I -->|"Input fails"| D["Format negative result"]
    I -->|"Input opens"| O["Create output exclusively"]
    O -->|"Output fails"| CI["Close input and keep open error"]
    CI --> D
    O -->|"Output opens"| T["Read and write the returned prefix"]
    T --> C["Close output, then input"]
    C --> S["Choose transfer error, output close error, or input close result"]
    S -->|"Negative"| D
    D --> W["Write one stderr diagnostic"]
    W --> E["Return status 1"]
    S -->|"Positive"| E
    S -->|"Zero"| Z["Return status 0"]
```

The diagram shows how acquisition and cleanup results reach the final
status. Failed conversion returns status 2 before the first open.
The transfer retries interrupts, writes only the returned prefix, and
handles short progress before another read. After both opens succeed,
the closes run in output-then-input order even when transfer fails.
The signed result selects the diagnostic, whose write result is
discarded. The unified storage and graph gates reject this archival
comparison form.

The ordinary Linux artifact copied 32,777 binary bytes and empty
input, retained non-UTF-8 path bytes, and preserved an existing
destination after `EEXIST`. A file size limit produced a 4,096-byte
prefix and the `EFBIG` diagnostic. Eleven injected traces at O0 and
O3 separately observe conversion and open refusals, interrupt retries,
short and zero progress, close ordering, and error precedence.

#### Archived Linux calculator (018)

The [archive comparison](draft/src/server/calculator_archive_comparison.rs)
replays the shipped calculator for Linux x86-64 under its original
stream, iterator, arithmetic and writing pins. It checks 25 distinct
direct call edges and rederives the stored call obligations for the
34 reached bodies, including the implicit File disposal and close, using
each owning package's manifest. The complete
native entry and the [archival canonical projection](draft/src/library/canonical_ast/calculator_archive.rs)
agree at BodyHash
`d2e616d4a9498c3c163e31522af7ec8a67c8fad4af2de45a7a431e326260d7c8`.
Its comparison decoder accepts this exact shape. The unified storage,
named graph and linked graph checks require explicit rejection of
the comparison representation.

```mermaid
flowchart TD
    I["Acquire stdin and read into 4096-byte buffer"] -->|"Interrupted"| I
    I -->|"First newline or EOF"| T["Close input and require exactly three tokens"]
    I -->|"Other error"| D["Select invalid-input diagnostic"]
    T -->|"Malformed tokens or operand outside I64"| D
    T -->|"Two signed operands and recognized operator"| A["Call the selected checked operation"]
    A -->|"Success"| F["Format signed decimal backward in 21 bytes"]
    A -->|"Failure"| D
    F --> O["Acquire stdout and write all bytes"]
    D --> E["Acquire stderr and write all diagnostic bytes"]
    O -->|"Success"| Z["Return status 0"]
    O -->|"Acquisition or write failure"| X["Return status 1"]
    E --> X
```

The diagram follows the status and stream selection. The first input
initializer borrows a byte slice, which the generic historical proof
fragment cannot lower. The comparison checks that borrow along with the
labelled result block, exact tuple and slice patterns, iterator closures,
checked decimal fold, returned-prefix bounds, operation result handling
and ownership of the acquired File values. The source controls change
the prefix bound, interrupt branch, exact token arity, decimal radix and
write failure. The native control changes the emitted remainder radix.

The independent [CLI corpus](research/language-design/PROTOTYPES/CLI-WORKLOADS-01/run.py)
and [native workload check](draft/build/server/tests/native_build_e2e.py)
observed 27 calculator cases and the failing stdout sink on the
ordinary Linux artifact. The focused Rust test specifies 14 exact
input/status/stdout/stderr cases and `/dev/full` separately at O0 and O3.
Those outcomes passed when the ordinary emitted translation unit was
compiled at both levels with overflow checks enabled. Interrupted
reads and File drop placement are checked by the body comparison.
A Darwin artifact and a general proof for these source forms remain
outside this comparison.

#### Archived Linux pipe and poll (018)

The [archive comparison](draft/src/server/pipe_poll_archive_comparison.rs)
replays the freestanding Linux x86-64 example through its five original
syscall wrappers and the pinned raw builtin. The seven emitted
implementations and all ten stored compatibility contexts agree with
the selected archive graph. The complete native entry and the
[archival canonical projection](draft/src/library/canonical_ast/pipe_poll_archive.rs)
agree at BodyHash
`573a2009436770ee4a58ad8293a6439e9da963d3548b29b434d8a35a90a9ad85`.
The comparison checks the exact `pollfd` C field types and order and
requires the same target. It also checks that lowering hands `pipe2`
the base address of the two-element descriptor array. Unified storage
and both graph entry points reject the comparison representation.

```mermaid
flowchart TD
    P["Acquire two descriptors with O_CLOEXEC"] -->|"Negative result"| E["Return status 1"]
    P -->|"Acquisition succeeds"| T["Require the first poll to time out"]
    T -->|"Pass"| W["Write one byte to the output descriptor"]
    W -->|"Pass"| R["Require one ready descriptor with POLLIN"]
    R -->|"Pass"| B["Read one byte and match x"]
    T -->|"Fail"| C["Close output, then input"]
    W -->|"Fail"| C
    R -->|"Fail"| C
    B --> C
    C -->|"Checks passed and both closes returned zero"| Z["Return status 0"]
    C -->|"Any other result"| E
```

The diagram follows the short-circuit order from acquisition through
cleanup. The historical proof fragment first refuses the mutable
descriptor binding. The array repeat, fixed record and unsafe calls
are also outside that fragment. Source controls change the pair start,
first timeout, returned-event field, short-circuit operator or close
operand. Native controls change the event member and the retained poll
snapshot.

The ordinary native executable returned status 0 with empty output at
O0 and O3. Eleven independently scripted cases at each level exercise
the original emitted entry, including failed acquisition, first-poll
interruption, zero write progress, missing readiness, wrong read
count or byte and both close errors. Mixed returned event bits with
`POLLIN` also pass. The scripts independently check the eight-byte
`pollfd` geometry and successful write/read arguments. These are
bounded caller observations under the archived Linux bindings and
leave broader syscall semantics outside the comparison.

#### Archived Linux child process (018)

The [archive comparison](draft/src/server/child_process_archive_comparison.rs)
replays the shipped child process example for Linux x86-64 under its
original `fork`, `execve`, `exit`, `wait4` and portable `builtin.trap`
pins. It checks seven emitted implementations and all nine stored
compatibility contexts. The native hosted entry and the
[archival canonical projection](draft/src/library/canonical_ast/child_process_archive.rs)
agree at BodyHash
`c167a900d347116bfd2c520632cd0341a3ae092b9140be7e10867ab95de5d1e9`.
Unified storage and both graph entry points reject this comparison
representation.

```mermaid
flowchart TD
    F["Fork"] -->|"Negative"| E["Return status 1"]
    F -->|"Zero"| X["Exec the fixed child command with empty environment"]
    X -->|"Exec returns"| C["Exit child with status 127"]
    C -->|"Exit returns"| T["Trap"]
    F -->|"Positive child PID"| W["Wait for that PID"]
    W -->|"Interrupted"| W
    W -->|"Wrong PID or low seven status bits are nonzero"| E
    W -->|"Expected PID and low seven status bits are zero"| S["Return the next status byte"]
```

The diagram separates child fallback from parent status decoding.
The first source initializer is a C-string literal outside the
historical proof fragment. The comparison preserves the C-string
bytes, sentinel-terminated argv and environment, live shared
operands at exec, exclusive wait status storage, signed EINTR check,
expected-PID guard and status bit extraction. Source controls alter
argument termination, exec operand order, fallback and wait routing.
Native controls alter the status shift and the exact exec snapshot.

The ordinary Linux executable returned status 23 with empty streams
at O0 and O3. Eleven separately scripted cases at each optimization
level exercise the original emitted entry with inert providers. They
cover failed fork, failed exec with terminating exit, the trap if
exit unexpectedly returns, repeated interrupted waits, wrong PID,
wait error, signaled and stopped status, and returned status bytes
0, 255 and 239. The scripted providers never spawn a process or
run a command. The real observation uses only the archived fixed
`/bin/sh -c 'exit 23'` child. General process contracts and broader
platform behavior remain outside this archive comparison.

#### Archived Linux TCP loopback echo (018)

The [archive comparison](draft/src/server/tcp_echo_archive_comparison.rs)
replays the original freestanding Linux x86-64 entry with its nine
syscall wrappers, two `linux_net` providers and the pinned raw builtin.
It confirms all 13 emitted implementations and all 20 stored
compatibility contexts. The [archival canonical projection](draft/src/library/canonical_ast/tcp_echo_archive.rs)
and the complete ordinary Rust caller agree at BodyHash
`38facbfd163cde42d585ec9406d48b4a7f35715a0be5adc3ad1a88d45847f790`.
The check also matches the selected `SockaddrIn` type's fields, size,
alignment and exact emitted size query and loopback constructor.
Unified storage and both graph entry points reject this comparison
representation.

```mermaid
flowchart TD
    L["Open IPv4 loopback listener"] -->|"Failure before acquisition"| E["Return status 1"]
    L --> S["Bind port zero, listen and obtain assigned address"]
    S --> C["Open client, connect and accept server"]
    C --> T["Send and receive 19 bytes client to server"]
    T --> R["Send and receive 19 bytes server to client"]
    R --> O["Write verified response to stdout"]
    S -->|"Setup fails"| D["Close acquired server, client, then listener"]
    C -->|"Setup fails"| D
    T -->|"Transfer fails or bytes differ"| D
    R -->|"Transfer fails or bytes differ"| D
    O --> D
    D --> Z["Return status of transfer and cleanup"]
```

The diagram follows the fixed descriptor and buffer ownership order.
Each transfer tracks a local suffix and repeats the same suffix after
EINTR. Positive results advance the cursor. A zero result, another
error or unequal bytes leaves the exchange before success. The
historical proof fragment first refuses the unsafe socket initializer.
Source controls change the starting port, the accept descriptor,
a transfer direction, suffixes, buffer acceptance or cleanup.
The native and provider controls change a read suffix and the
selected network package snapshot.

The ordinary Linux executable returned status 0, the exact 19-byte
payload and empty stderr at O0 and O3. Thirteen inert scripted traces
at each level check the setup failures, short progress and interrupted
writes and reads, failure or mismatched bytes, stdout handling and
ordered cleanup after a close error. Scripted reads stay within the
requested suffix. These observations cover the fixed loopback fixture
and supply no general socket contract.

#### Archived hosted balance entry (018)

The [archive comparison](draft/src/server/balance_entry_archive_comparison.rs)
matches the only remaining entry of the shipped balance-transfer
example. It compares 17 direct call pins, the 26 emitted implementations
including the implicit File destructor and its close provider, and
all 27 original compatibility contexts. The complete ordinary Linux
x86-64 Rust entry and the
[archival canonical projection](draft/src/library/canonical_ast/balance_entry_archive.rs)
agree at BodyHash
`3e3dae9171809288e56cbaf18dfa7eaf09603a976158b4aa2551e86b6bafa2d8`.
Unified storage and the named and linked graph entry points reject
this comparison representation.

```mermaid
flowchart TD
    P["Parse three raw arguments as checked decimal U64s"] -->|"Malformed or zero amount"| E["Diagnose and return status 2"]
    P -->|"Valid"| G["Prepare one debit and credit entry, check transfer status"]
    G -->|"Insufficient funds or overflow"| B["Original balances and empty journal slice"]
    G -->|"Guard passes"| C["Compute source and destination separately"]
    C --> J["Reconcile both computed balances against the journal entry"]
    J -->|"Reconciled"| A["Computed balances and full one-entry journal slice"]
    G -->|"Unexpected result"| E
    C -->|"Checked result fails"| E
    J -->|"Rejected or checked result fails"| E
    A --> R["Format label, both balances and journal entry count"]
    B --> R
    R --> W["Write the complete report to owned stdout"]
    W -->|"Open or write failure"| S["Return status 2"]
    W -->|"Write succeeds"| Q["Return status 0 for commit or 1 for refusal"]
```

The diagram separates the rollback and commit tuples. The diagnostic
paths use stderr where acquisition succeeds. The historical proof
fragment first refuses the `LaunchArgs` signature. The first body
binding also requires mutable fixed-array and repeat syntax outside
that fragment. The codec keeps the ordered decimal fold, labelled
blocks, borrow scopes, required transfer contracts, exact journal
slice lengths and formatting. Negative controls alter these shapes
and the reconciliation requirement. The [existing scalar comparison](draft/src/server/balance_projection.rs)
continues to check the private guarded caller under its original pin.

The ordinary O0 and O3 artifacts passed the existing
[native CLI check](draft/build/server/tests/native_build_e2e.py) and
84 independent cases each. They cover 75 combinations of U64
boundaries against a wider arithmetic oracle, seven malformed inputs,
a leading-zero case and the failing stdout sink. The inconsistent
transaction paths are checked statically against the emitted body.
The comparison concerns the archive's local journal slice and output.
The selected managed transfer and its proof remain separate.

#### Archived Linux write_all comparison (018)

The [archive comparison](draft/src/server/stdio_entry_projection.rs)
also follows the selected Linux stdlib `write_all` reached from
`hello-world`. It checks the entire emitted Rust function and reproduces
the archived call obligation for the exact `stdlib.io.write` binding.
The independent body projection records the exclusive File borrow, the
shared suffix starting at the number of bytes already written, progress
on success, retry on interruption and the cause and progress returned on
other errors. A control that resets the suffix to start at zero must be
rejected by the named frontend.

Both projections use the archived File, TransferError and IoError
identities and the same historical writer pin. The archived `Usize`
cast targets the same `usize` alias as the current `USize` spelling on
Linux x86-64. The two projections produce a matching BodyHash in the
[inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json).
This result covers the loop and its call site. The writer body and
the active publication with regenerated pins have separate evidence.

#### Archived Linux read_exact comparison (018)

The [archive comparison](draft/src/server/stdio_transfer_projection/read_exact.rs)
matches the complete Linux `read_exact` body against emitted Rust under
its original File, ReadOutcome, IoError and TransferError identities.
The retained call obligation selects `stdlib.io.read` at
`b128be45…` with the read-prefix contract `e32822e5…`. The loop
passes the exclusive suffix starting at the accumulated byte count and
advances by the reported count. EOF or an empty request becomes
`UnexpectedEof` with the accumulated count intact. `Interrupted`
retries, other failures return their cause and accumulated count, and
normal completion returns unit.

Both projections produce BodyHash
`78589a89c79dba1cafe7c1a0dfb2eafa45f9fb2b8778219844bc07b126ce5e3c`.
The [comparison codec](draft/src/library/canonical_ast/file_read_exact.rs)
rejects changed branch ordering, initial progress and provider contract.
The production SPG rejects this comparison form.

The named-source controls change the suffix start, borrow mode, count
update, EOF cause, retry, and retained progress. The existing
[native I/O fixture](draft/build/server/tests/fixtures/stdlib_io.rs)
passed for the archived loop on O0 and O3 and with scripted reads that
exercise interruption and later errors. The comparison covers this archive and its selected caller
obligation. Active publication still requires the regenerated reader
and checked exclusive-suffix loop evidence.

The [ordinary named comparison](draft/src/library/named_function_text/file_read_exact_candidate.rs)
rebuilds the current File and TransferError references and the exact
reader implementation `90fe1916…` from the retained source and contract.
The test recovers the typed tail, preserves EOF and empty request
handling, and rejects a changed suffix, count update, error arm, retry,
contract or archived reader pin. It rejects the comparison at
canonical storage. The current reader proof still needs to be composed
with this loop's suffix, count, error and native lowering checks.

The [cold loop replay](draft/src/server/read_exact_loop_comparison.rs)
reopens the regenerated Linux package and binds its actual local
reader obligation and prefix proof to query
`223567ff92bebe532c33d65aac5802f62732599bbd8d77ccb726b0f4aeae6baf`.
The arithmetic check preserves the prefix boundary while advancing
by a positive count no greater than the remaining suffix. The
independent controls cover interruption, EOF, other errors, ABI
endpoints and impossible counts. Stale reader pins and a removed
compatibility row are rejected. Errno still carries no successful
suffix frame. The [private native comparison](draft/src/server/read_exact_loop_native.rs)
assembles the actual selected provider and the typed loop under query
`c59a0a3e6ef603f326f8e76022b06a39869deecdb9e752b99a459c802d6607d8`.
On Linux x86-64, compiled Rust at O0 and O3 checks complete reads,
partial EOF, a nonblocking error after progress, empty requests and
buffer boundaries. Ordinary caller admission remains open.

The [candidate obligation replay](draft/src/server/read_exact_loop_obligations.rs)
asks the ordinary verifier to recheck the selected reader's provided
and public contracts. It binds the stored reader-wrapper edge to the
named suffix call and private Rust query. It issues comparison query
`1d4487585e605fb1b27a705b1bf2b754a7866727a3ec9be2918d7e4dd9f0aef6`.
Changed source, scope and proof evidence are rejected even when the
mutation supplies a fresh query key. The result retains the conditional
read boundary. Ordinary loop admission remains open.

The [nominal return check](draft/src/server/read_exact_return_layout.rs)
binds the exact active declaration and ABI geometry for each result
type in query
`adbcefc3c741ac33b3722476ab135fc9d970162c0ec9a32429681f447bff63f4`.
`TransferError` occupies 16 bytes with 8-byte alignment and fields at
offsets 0 and 8. `IoError` has 4-byte size and alignment. The
`ReadOutcome` enum has 16-byte size and 8-byte alignment, with the
payload at offset 8. Changed nominal identities, payloads and missing
selected layout refuse.

The [versioned named comparison](draft/src/server/read_exact_named_replay.rs)
replays the complete `read_exact` source, exclusive remaining suffix,
result arms, reader selection and nominal return layout. Query
`36988a6aad02d15047a20387c984d0db7a3ae150a0eb32a51fac464c8ed503a2`
binds the named bytes to the previous conditional loop and exact
provider facts. Changed source, signature, receipt and errno-frame
claims fail after rekeying. The ordinary storage refusal and the
previous loop, Rust and obligation identities hold in the same run.

The [staged call plan](draft/src/server/read_exact_staged_plan.rs)
binds the prospective local call edge to the actual reader's exact
contract and the named suffix loan under cold replay query
`50e95d63637fb99aab99680717c45fda7849311aa7d14d5d939d648ba46a5b73`.
Eleven checked linear obligations
cover cursor initialization, a nonempty suffix, positive progress within
the original extent, and successful completion at the endpoint. The
nominal result closes the loan before a retry or return. The equal cursor
on interruption is a scalar fact. Call loans and typed outcomes leave
the preservation of an earlier prefix on negative raw results open.
This plan has no stored ordinary caller implementation or proof receipt.
The [Linux transfer review](draft/reports/implementation-073-075-linux-transfer-review.md#open-read_exact-prefix-frame-on-returning-errors)
traces the separate per-copy destination bounds and identifies the
missing outside-loan frame for the range of allowed descriptor kinds.
The cold replay with refreshed primitive evidence for fixed-array
declarations verifies the same staged source and loan. Its provider
query is `84ef03db938affeab83f2be36000f891e750281e7294e1e360fe0d76ffba17e5`
and its staged plan is
`834bef5fcb39cec7effa998c8be17bb5e1120ee53902adc8c974f0c2e509aacc`.

The [prefix partition check](draft/src/server/read_exact_prefix_partition.rs)
replays the same selected reader and logical split `[0, p)` and `[p, L)`.
It checks that the halves cover the buffer without overlap, and that
the remaining interval is empty at the endpoint. The cold replay binds
all seven return paths to this geometry under query
`dab39f1a0a6734413c14527b089e3354d0e0d53e9e688006c30656d9fe0fbbd8`.
A rekeyed claim of raw all-return footprint fails. Stability of bytes
outside the loan, the contents after errno, and foreign nonretention
still require independent evidence.

#### Archived Darwin read_exact comparison (018)

The same closed loop comparison resolves the archived AArch64 macOS
`read_exact` caller to `stdlib.io.read` at `c17397ab…`, using the
original read-prefix contract `e32822e5…`. It preserves the Darwin File
identity, the exclusive suffix, the accumulated count and each outcome.
The Linux and Darwin forms reject exchanging the File or reader pin
while keeping the rest of the body. The comparison checks each complete
named and emitted body. The Darwin BodyHash is
`f7983595dc7044749173c30e780eae9a6782b2fe2dde5fd11c894fa1cef674f4`.

This is a static comparison of the selected Darwin lowering on the
build host. The [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149)
tracks the separate native SDK, artifact and execution boundary.

#### Archived Linux bootstrap stdio forwards (018)

The [bootstrap comparison](draft/src/server/bootstrap_stdio_comparison.rs)
uses the original `bootstrap_scalar_stdio` archive and the selected stdlib
snapshot. Each wrapper makes one tail call and returns the provider's full
result. The comparison binds the original provider version, interface,
required contract, signature and implementation.

| Wrapper | Operands in order | Provider result |
| --- | --- | --- |
| `stdin`, `stdout` | None | Owned File or IoError |
| `read` | Exclusive File, exclusive byte slice | ReadOutcome or IoError |
| `write_all` | Exclusive File, shared byte slice | Unit or TransferError |

The `read` wrapper retains the exact read-prefix requirement
`e32822e5…` while providing the historical empty contract. The comparison
reconstructs the four stored call obligations and checks the whole emitted
Rust item for each wrapper. The [comparison codec](draft/src/library/canonical_ast/bootstrap_stdio.rs)
commits to the complete provider identity and ordered borrow roles.
Scripted providers exercise the emitted Rust at O0 and O3. Observations
include exactly one call, an unchanged owner or error, the original slice
address and length, read bytes and write progress. Controls replace the
provider or shorten the read buffer. Active
publication requires the independently checked replacement providers and
regenerated wrapper obligations.

The [ordinary stdio preflight](draft/src/server/bootstrap_stdio_forward.rs)
restores stdlib `104fa5d0…` and retains byte-identical declarations for
the three enums and two records in the caller. The caller keeps its
rule-free contract. The `read` edge still requires the exact read-prefix
contract. Each selected provider supplies its own replayed proof and
ordinary Rust item. The proposed tail preserves the outer
`LlmlangError` result and the inner I/O result. The obligation records
the exact call site, selected provider inputs and proof context.

At [`c6b37ffb`](https://github.com/aivibeflow/LLMLang/blob/c6b37ffba61598a52a04385c27efbd820ba2886d/draft/build/server/tests/bootstrap_current_stdio_preflight_e2e.py),
the cold File and SQLite replay reproduced all four comparison queries.

| Forward | Query |
| --- | --- |
| `stdin` | `312942699e23b7836f21212fafab29bbd0a7775afe43d267485b7c0094049aec` |
| `stdout` | `8e674d774b5596c10d33c33695d0a94bc1ebe46e6eec00d2871f91ff644bc123` |
| `read` | `359c1e2daffe8121be78b20ed999219246f8f9d8fdff7bdd5fc34090ebb5d502` |
| `write_all` | `a0230166c3655ec84408b79d805730a76d7aba2b26e46b0ab7e03606366de3af` |

Changed targets and an altered read operand fail with the caller tables
and revision intact. A focused assembly control rejects a changed
provider receipt, a changed result tail and duplicated or rekeyed
obligations. Those four comparison attempts stopped before caller
publication.

#### Ordinary Linux bootstrap stdin (127)

The ordinary `bootstrap_scalar_stdio.stdin` route keeps canonical
named-text version 1. Both a tail call and an explicit return recover
the same stored row. The [source and ownership check](draft/src/server/bootstrap_stdio_forward.rs)
verifies that the wrapper returns the selected provider's entire nested
result. Only the successful branch returns an owned File. The outer
error and typed I/O error carry no owner, and the wrapper performs no
cleanup on any of the three normal return paths.

Normal verification, commit, first import and build check the exact
obligation, Linux binding, linked Rust and provider-owned cleanup.
The [cold fixture](draft/build/server/tests/bootstrap_current_stdio_preflight_e2e.py)
produces publication
`a970669d8b93d071074f1ac5f452264861cb2deadb374f6bd42276ad90f2b04a`
and implementation
`8b54b85a93923bde13e3e412a9be4c7e3bf5149198ccb45d07c90250bda581a5`
with File and SQLite. O0 and O3 exercise owned acquisition, typed
failure for a write-only input, and cleanup of the duplicate while
descriptor 0 stays open. This publication covers the stdin export.
At `21b1d66c` the stdout, read and write_all attempts stopped at the
comparison boundary.

Both backends reproduce the ownership query
`b61ddfd1a95bada7ed7c4258211788d659a47928217746cfbee81596066917f9`
and assembled-source query
`1bd55e89a36e9d62f19c47d598c0a34b6e41bf7d09f29b1bb32b7334799c88a8`.
The fixture rejects an unbound commit and an attempt to select
`stdin` as the entry point. At first import a missing caller obligation
fails the archive check, and a structurally rekeyed obligation with
changed context fails source replay. Both controls leave the cold
catalog unchanged. Running the fixture with `--output` retains the
verified Git package, both native build inputs and per-backend
archive file digests.

An independent archive check rehashed 36 caller files and 108 files
across the exact stdlib, syscalls and builtin selections. It recovered
the caller BodyHash
`50b5683e012d0992a56e55fa14387d07886a7cc28b14e9e908e726231ab56221`,
the same ImplHash and the same SelectedManifest VersionHash. Five
stored call edges connect six reached bindings. The cleanup is a
separate implicit build root from the provider-owned File declaration.

```mermaid
flowchart LR
    Forward["bootstrap_scalar_stdio.stdin"] --> Acquire["stdlib.io.stdin"]
    Acquire --> Duplicate["syscalls.fcntl"]
    Cleanup["stdlib.File.dispose · selected cleanup root"] --> Close["syscalls.close"]
    Duplicate --> Primitive["builtin.syscall"]
    Close --> Primitive
```

The O0 and O3 build inputs differ only in optimization. Their source
digest agrees. The receipt retains package records and build inputs,
while the generated Rust and native binaries belong to the test run.

#### Ordinary Linux bootstrap stdout (127)

The [cold stdio fixture](draft/build/server/tests/bootstrap_current_stdio_preflight_e2e.py)
publishes both acquisition exports at VersionHash
`9f03ca2ac7d30b030d6649d63bb021a8ee940b3ba9151f17ff3e1bdfc914e68a`.
The stdout implementation is
`b598e3b11ee8e537986fa41b08e6cb320f3618ee7a3b76075c3400ea2e7e2204`.
It selects the exact stdout provider at descriptor 1 with write access
and returns the same nested result and owner. Its ownership query is
`b5a4893136aa7a996cde2f2ae9c05509d708d74c7044aedf187a01adb812c99e`
and assembled-source query is
`4c209e13e5ecf7cfd8fd03b20ec80a5b5eec5dd7752c72eca8d799c48824efe6`.
The stdin implementation retains its identity in the two-export
publication and replays its obligations against the current inputs.
File and SQLite agree at O0 and O3. Actual Linux runs check both modes,
provider-owned cleanup after caller drop, and the original descriptor
remaining open. The cold loader rejects removed or rekeyed obligations
for either export. Read and write_all still stop at preflight in this
two-export fixture.

#### Ordinary Linux bootstrap read (127)

The [borrowed transfer replay](draft/src/server/bootstrap_read_tail.rs)
binds the exact selected read provider, syscall veneer and registered
primitive. The wrapper forwards the exclusive File and complete
exclusive byte slice in order and returns the entire nested result.
The exact dependency contract remains `read_writes_prefix(dst)`.
The public and provided contracts remain rule-free. The conditional
provider evidence retains its successful-prefix frame and its
existing errno scope.

The [cold replay](draft/build/server/tests/bootstrap_current_stdio_preflight_e2e.py)
publishes `stdin`, `stdout` and `read` in File and SQLite at VersionHash
`c1ad70831209366419df97786e32679a2bdcf3e6b0a6ffa7888bfc8133b14f5f`.
The named read implementation is
`255521e443c13f4f3fe22c677e042cc9b1b009621201607c8f3f478fad3a906f`.
Its borrowed query
`3478870b4e38ad31d5ff8863ed86d9cb53a9a91a7014fd88fcbe29d80b7240d6`
and assembled-source query
`bfc462c56694671b7f4bc07cfc3bac94c795dfb550f5400438be039480dee983`
agree across both stores. Native O0 and O3 pipe runs exercise a short
successful read, destination canaries, EOF and unchanged original
descriptor flags. Removed and rekeyed required obligations fail before
a package enters the target catalog. The remaining forward is
`write_all`.

#### Full Linux bootstrap scalar stdio publication (127)

The [write_all tail proof](draft/src/server/bootstrap_write_tail.rs)
checks the unchanged exclusive File and shared complete byte slice,
the exact empty required contract, and the selected write loop,
writer, syscall, primitive and cleanup. The wrapper returns the
entire nested result with the original TransferError and transferred
count on typed failure. File ownership stays with the caller. The
checked write loop retains its conditional returning-path scope
and open termination obligation.

The [full cold replay](draft/build/server/tests/bootstrap_current_stdio_preflight_e2e.py)
regenerates all four exports as publication
`f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7`.
The three existing implementation identities are preserved. The new
`write_all` implementation is
`ee366eca4a3f213d5d96c3b9f70fa59a3f0a2335045ada0793fc56a5f4fadf1e`.
Both stores agree on the borrowed write query
`041e41b0992f5e0d4fb8bfa475da2e37ea1f00a54fbf8974da52989d502147d5`
and assembled-source query
`c98885668c686dee7889c5f6830b59005817e101357c9bfb9eb380610554d55c`.
The native O0 and O3 runs observe exact output bytes, empty writes
and an InvalidAccess result with zero progress on a read-only File.
They preserve the source bytes, leave the descriptor live until
caller cleanup and keep the original standard descriptors open.
The fixture checks removed and rekeyed obligations for every export
before valid first import. Its build receipts track exact interface
bindings. The native assembly check separately verifies the private
writer edge in the selected call graph.

#### Archived Linux seek comparison (018)

The [seek comparison](draft/src/server/stdio_transfer_projection/seek.rs)
checks the complete Linux `stdlib.io.seek` body and its single
`syscalls.lseek` edge under the original File, SeekFrom and IoError
identities. The emitted veneer also preserves the original builtin edge,
the syscall number 8, the descriptor, the signed offset word, the origin
and zero padding. The original source maps `Start`, `Current` and `End`
to origins 0, 1 and 2. An absolute offset greater than `I64::MAX`
returns `InvalidInput` before any call. The signed result is widened to
`U64` only on the nonnegative branch, and negative results use the
archived errno groups and fallback.

The [closed comparison form](draft/src/library/canonical_ast/file_seek.rs)
preserves these branches and their order, with BodyHash
`f5c873ae957c90faa9d5a3bed9842c54bde9c544bfef951a4967e0da9b599951`.
A scripted raw provider runs the emitted caller and veneer at O0 and O3
for 18 cases per build. The cases cover the absolute offset limit,
negative offsets, no call after rejecting an oversized offset, the exact
arguments and padding, the caller's error mappings and its fallback.
The comparison binds the historical edges. The active kernel veneer
uses the separate review described below.

The scoped ABI comparison also derives the exact Linux x86-64 operand
shape for syscall 8 from an ordinary tail call. It checks the descriptor
and origin as zero-extended U32 words, the offset as a full signed I64
word and the three zero fillers. The checked canonical form round-trips
and rejects reordered arguments, narrowed or unsigned offsets, changed
padding and a different builtin reference at the source boundary.
Active publication still requires a reviewed provider entry.

The historical catalog rule `b22cda91…` records the native Linux x86-64
and no-return-interposition premises at kernel revision
`adc218676eef25575469234709c2d87185ca223a`. A successful seek changes
the shared open-file position. Seeking past EOF does not extend the
file by itself. The recorded ABI allows the full signed I64 word
range because descriptor-specific operations can use unsigned positions.
Any stronger nonnegative-result claim requires an explicit scope for
the descriptor and selected operation.

The [separate lseek review packet](draft/reports/implementation-073-075-linux-lseek-review.json)
records the original rule and the exact unified comparison and scoped ABI
identities under the regenerated builtin. The independent
[projection checker](tools/check_syscall_projections.py) reconstructs
the packet with candidate catalog digest
`887fc5befc0070e56980a957a80843bf77676b2c44995979b13f481feb8736fc`.
The packet retains its identity as the input to an explicit registry
decision. The scoped provider check matches both ASTs, the exact builtin
publication and selected implementation, empty provider imports and the
complete compatibility obligation. It accepts the recorded conditional
Linux kernel rule for this wrapper only.

The regenerated `syscalls` VersionHash is
`5740ad6ac92ab064dd72a45b9bd62bd767c55bd82beedb8b32e9c6b8eb421afe`.
File and SQLite at O0 and O3 restore and exercise the exact active
veneer. The Linux witness observes SET, CUR and END results and an
alias sharing the same offset. It seeks beyond EOF and observes the
original file size. Negative positions, `I64::MIN` and an invalid
origin produce `EINVAL` on the test file. An invalid descriptor
produces `EBADF` and a socket produces `ESPIPE`. The stdlib package
keeps its VersionHash while its import record and build receipts bind
the new syscalls publication. The provider result is conditional on its
kernel premise and supplies one input to the File caller check.

The [historical seek preflight](draft/build/server/tests/unified_file_seek_diagnostic_e2e.py)
restores the active packages, stages the retained seek types and interface,
and submits the complete File caller. The [diagnostic](draft/src/server/file_seek_diagnostic.rs)
checks the caller's absolute offset limit, signed origins, unchanged
descriptor and ordered result mapping against the named archive. It also
replays the exact active lseek compatibility obligation, primitive Rust
call and private File cleanup layout. Both cold stores agree on the
conditional provider evidence and the pending caller query
`5927b297d5f6f4b6fcd4b60e1d34643d1ab4909723eb52979c831d27ee1946e0`.
The authoring refusal preserves the workspace and requires checked
correspondence between the caller source, emitted Rust and ownership
on each returning path. A stale import produces a provider refusal
before deriving a caller query.

The [caller comparison](draft/src/server/stdio_transfer_projection/seek/active_caller.rs)
checks the complete archived Rust body against the same preflight body
identity, then relocates the receiver and result ABI in a test harness.
Reversing the relocation recovers the complete original item. The harness
observes an instrumented File receiver and links the exact active lseek
provider. At O0 and O3, 19 scripted cases check the descriptor, member
value, call count, signed result handling and rejection of an oversized
absolute offset. The real Linux cases observe a shared file position
and an unchanged size after seeking beyond EOF. The comparison query is
`2941b52605cb54b6132d7ae18d9092bed45aa860981243489e8e5cde300f4c41`.
This is a test relocation with an instrumented receiver.

The [typed caller comparison](draft/src/library/canonical_ast/file_seek_active.rs)
retains the current exclusive File receiver and the exact ordinary
`syscalls.lseek` package requirement while reproducing the immutable
archive branches. Its current receiver and signature produce BodyHash
`cd4d3aee2b94e83cf0b2bf11a659444e4b7d5fd668b82f0884c0ebac1b8fe16b`.
The compact codec round-trips this body and rejects changed receivers,
nominal types, providers, limits and signed return mappings. The
staging and publication checks retain the explicit caller evidence gate.

The [native File owner comparison](draft/src/server/file_seek_native.rs)
uses the actual compiler-emitted `File` type, descriptor getter and
cleanup with the exact active `syscalls.lseek` wrapper. The typed and
assembled comparison queries are
`d8e6525c0227764fe68b9953a2705c0c85df939bbfa3f68a28bd63ec418aeb52`
and `186b9a5aa6527aaae20cdf29fe7d606bfdebb3bc05e048ae19a8bfec758924c5`.
The real-file O0 and O3 witnesses confirm all three origins, signed
errors, shared file position, unchanged file size beyond EOF and
cleanup of the owned descriptor while stdin remains open. The check
rejects a changed source origin and a substituted emitted receiver.
The fixture also confirms that the SPG refuses an unnamed candidate.

The [named comparison codec](draft/src/library/named_function_text/file_seek.rs)
reconstructs that BodyHash from the canonical function text and exact
File, SeekFrom and IoError prototype. It retains one `syscalls.lseek`
package reference for inspection. Missing or altered references, stale
nominal metadata and a changed error case fail the comparison. Ordinary
calls with a different prototype keep their existing decoding path.
The named round-trip test checks the exact function row and refuses
archive admission without the associated metadata.

The [returning-path check](draft/src/server/file_seek_native/return_proof.rs)
binds query `0b27238fb07c4ce603fa3cf1f383f23fafba40308864bbce640d11b0183ebfc7`
to the complete assembled Rust, the selected layout and cleanup, and
the exact `lseek` wrapper and primitive obligation. It partitions all
`U64` absolute offsets, all `I64` relative offsets, and the signed
return word. An oversized absolute offset returns `InvalidInput`
before a descriptor read or call. Other offsets take the exact call,
retain the descriptor, and distinguish a checked error from the
ordered negative mapping and the nonnegative result. The replay
rejects a changed origin or emitted receiver. It is conditional on
the approved kernel premise for the shared file position and on the
returning-path Rust semantics. Termination and universal native
artifact equivalence remain separate obligations.

The [staged-row replay](draft/src/server/file_seek_native/staged.rs)
round-trips the candidate in a temporary graph and rederives its named
text, typed body, signature, File cleanup and exact `lseek` provider.
It requires the single compatibility obligation under its rederived
key. A changed row, missing signature or source, substituted reference,
and missing, re-keyed, stale or duplicated obligation each fail the
same check. The native witness passes on O0 and O3.

The [authoring preparation](draft/src/server/file_seek_native/authoring.rs)
accepts the ordinary resolved prototype and source and reconstructs the
same named candidate and implementation identity. It uses the local
`syscalls.lseek` interface, exact native import, Linux scope and original
rule-free contracts. The comparison replays selection against the
candidate workspace, so a stale import or an omitted declaration fails
before deriving caller evidence. It also rejects a changed call, owner,
target or contract. The O0 and O3 witness runs with those checks.

The [conditional caller check](draft/src/server/file_seek_native/admission.rs)
replays the same prepared and staged candidates and binds the exact
compatibility row to the Rust `File` getter, destructor, checked
release helper and actual `close` return path. The original query was
`e6afd3ed07ef7dead3c871b8ad8b9dbb62cd117b6eded4d0632d158ad0f61f8e`.
The current query binds the `lseek` and `close` catalogs to the returning
path and owner cleanup respectively, with the separate cleanup
compatibility query. The prepared and staged replays reproduce
`f12ba5959d3731867287369ddc3dd3ce19779b46cb532b21bbb46c492cacf210`.
The witness refuses a substituted provider or call site, a rehashed
layout or cleanup premise mutation and assembled Rust with the destructor
removed.

The [ordinary File.seek replay](draft/build/server/tests/active_linux_file_seek_e2e.py)
authors `stdlib.io.seek` through the normal workspace APIs and requires
the conditional assembled evidence during verification, commit and
import. The edit stage derives cleanup obligations before replaying the
seek caller, then validates both against the installed rows. The
dependency gate matches the exact selected syscall publication and
rechecks the linked caller.

The published implementation is
`a008b64fa34da2986fa08cd7aa32faace544b0f4ac8dc8099f904e627c6f7b08`.
Its original conditional query was
`851de458f5ee64908797066391bd02cec958a58c2a2df6403d7659beb5e40ab5`.
The replay with both explicit premises records
`44158ec0757ad2211c016e45ff90281b3de43bf948f40e23f31059710779674b`
in the verification and dependency-upgrade reports.
Clean Git imports reproduce stdlib VersionHash
`bf5e4bc943b2dd7279a4dd5cb53692ea4c44f3a129e96e04eae39fa7aacb8f23`,
the complete build receipts and generated Rust SHA-256
`1a8d1f61dc29f6e151cff1b789ee810e253c43529f550df5a3d231d926aa96ed`
in File and SQLite at O0 and O3. All four native runs exercise alias
movement, each offset origin, signed errors, a nonseekable socket
and descriptor cleanup. Changed source, stale dependencies and a
missing cold closure fail the same fixture. Its scope is the exact
Linux x86-64 File and lseek publication.

The [Linux I/O regenerator](tools/bootstrap/regenerate_linux_io.py)
can include that caller with `--include-file-seek`. The optional
selection records the same implementation and conditional query,
compares both authoring stores, and replays the regular-file and
socket cases at O0 and O3 in both cold stores. On the same daemon
the builtin and syscall publications, provider evidence and prior
I/O observations match the default selection. The default continues
to produce the baseline archive used as input by the independent
seek fixture.

```sh
python3 -B tools/bootstrap/regenerate_linux_io.py \
  /path/to/llmlang-server /path/to/linux-io-with-seek --include-file-seek
python3 -B draft/build/server/tests/active_linux_file_seek_e2e.py \
  /path/to/llmlang-server /path/to/linux-io-output
LLMLANG_ACTIVE_FILE_SEEK_PACKAGES=/path/to/linux-io-output/packages \
  cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --lib independently_checks_the_active_file_seek_caller_relocation \
  -- --ignored --nocapture
LLMLANG_ACTIVE_FILE_SEEK_PACKAGES=/path/to/linux-io-output/packages \
  cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml \
    --lib file_seek_native::tests::checks_typed_seek_in_the_actual_native_file_owner \
    -- --exact --ignored --nocapture
```

#### Archived Darwin seek comparison (018)

The AArch64 macOS [seek comparison](draft/src/server/stdio_transfer_projection/seek/darwin.rs)
checks the complete emitted Rust against the named caller with its exact
File, SeekFrom and IoError types. It retains the original target bindings
to `System:lseek` and `System:__error` and reproduces both archived call
obligations. The three offset modes keep their signed origins and the
absolute offset check precedes the foreign call. After a negative
return, the caller reads the positive errno value and uses the Darwin
error mapping. Both projections produce BodyHash
`561573bbe9a28493d12c6fbd81e55d450b1d8cf4b53a59d7a14744b6bf5fa054`.
The production SPG rejects the closed comparison form.

#### Archived macOS write_all comparison (018)

The same [comparison](draft/src/server/stdio_entry_projection.rs)
lowers the immutable `hello-world` archive for macOS AArch64 and
compares the complete emitted `write_all` function with the named
projection. The original macOS `stdlib.io.write` implementation and
its contract determine the reproduced call obligation. The macOS File
identity and writer pin contribute to BodyHash for this target. Both
loop and writer must match the selected target. The
suffix-reset control also runs with the macOS writer pin.

This is static source-to-Rust evidence that runs on the Linux test host.
The [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149)
tracks native builds, SDK receipts and runtime checks separately.

#### Archived Linux File transfer comparison (018)

The [Linux File transfer comparison](draft/src/server/stdio_transfer_projection.rs)
lowers the two selected stdlib functions with their archived Linux x86-64
bindings. For each transfer it reproduces the original call obligation,
checks the complete emitted Rust function and checks the emitted syscall
wrapper's exact primitive, syscall number and three trailing zero words.
The historical projection preserves the File and variant identities,
descriptor, access mode, dependent byte count, ordered errno cases and
separate zero-result branches. Changing the selected errno variant must
change BodyHash in the named projection.

The comparison encodes both bodies against the reviewed dependent
`syscalls.read` and `syscalls.write` interface signatures. The old
`Usize` count and `AbiResult` return are checked before deriving the
existing `USize` and `I64` signatures. The original implementation
selection and archived obligation remain part of the historical check.
The [inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
records the matching bodies after that explicit restamp. Provider
proofs, active publication identities and kernel premises retain their
separate evidence.

#### Archived Darwin File transfer comparison (018)

The [Darwin archive comparison](draft/src/server/stdio_transfer_projection/darwin_transfer.rs)
checks the complete AArch64 macOS Rust translation of `stdlib.io.read`
and `stdlib.io.write` against their [named comparison bodies](draft/src/library/canonical_ast/darwin_file_transfer.rs).
Each guards the access mode after checking for an empty request. The
call forwards the same byte slice from offset zero, bounded by the
lesser of its length and `I32::MAX`. The read view is exclusive and
the write view is shared. A negative foreign result selects the
separate `System:__error` call. Zero returns EOF from read or
`WriteZero` from write, and positive counts preserve the transfer
result. The static comparison checks the original two call obligations
per operation and the C adapter's pointer type and forwarded length.

| Archived operation | Matched BodyHash |
| --- | --- |
| `read` | `bf0df722008a75ad79a9d3a034cfb112b8fb75b5253a02e77a9e3e8cc0948229` |
| `write` | `69e99af9b3b8a99dc853907e1b9ec1f4c5c5bd739ac868096e8854cb65f1abd0` |

#### Archived Darwin standard stream comparison (018)

The [comparison](draft/src/server/stdio_transfer_projection/darwin_stdio.rs)
selects the AArch64 macOS `stdin`, `stdout` and `stderr` bodies, including
their original duplicate, flag-query and `__error` call obligations.
The complete emitted Rust duplicates descriptor 0, 1 or 2 with Darwin
`F_DUPFD_CLOEXEC` and a minimum descriptor of 3, then queries `F_GETFL`
on the owned duplicate. It checks read-only or read-write for `stdin`
and write-only or read-write for the other streams. Successful paths
return the owned File. The two exits after acquisition run the checked
Darwin cleanup through Drop. The static adapter check distinguishes
the call with the additional C `I32` argument from the fixed-only call.

The [named comparison](draft/src/library/canonical_ast/darwin_stdio_acquisition.rs)
rejects a changed descriptor, flag mask or dependency pin. The target
emission does not supply an Apple SDK receipt or native I/O evidence.

| Archive stream | Matched BodyHash |
| --- | --- |
| `stdin` | `c59f300c99b4d4c614474b947da9692afc500753ca866cf2f0203d690975053a` |
| `stdout` | `cfa9a962ce8f229c889edabd359b58f1c1bc5b0daf0c46fb413f041377cd24df` |
| `stderr` | `f5abf762596a93ed7406fa72955966b2312453a9bb36fc40449dbb56757087e5` |

#### Archived Linux standard stream comparison (018)

The [acquisition comparison](draft/src/server/stdio_acquisition_projection.rs)
lowers the original Linux `stdin`, `stdout` and `stderr` bindings.
It replays each original `fcntl` call obligation and checks both
emitted call sites, the complete error mapping, the access-mode test
and the successful return of the owned File. The historical projection
records the duplicated standard descriptor, the flag query against
that duplicate and the two error exits after ownership has been acquired.
Changing the flag mask must be rejected by the named frontend.

The comparison also checks the generated File record, the range guard
before creating an owner, the shared descriptor getter, and the
`Drop` call into the archived cleanup implementation. It checks the
cleanup obligation against `syscalls.close` and the emitted release helper
that consumes the descriptor before calling close. A separate named
cleanup comparison checks the exclusive receiver and discarded return
status, and refuses a substituted close operand.

The original `fcntl` and `close` results are checked as `AbiResult`
before both projections use the reviewed Linux `I64` interfaces. The
[inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
records the four matching BodyHash values after that restamp. The
existing Linux kernel premises and active publication checks apply in
their own scopes.

#### Archived Darwin File disposal comparison (018)

The [disposal comparison](draft/src/server/stdio_acquisition_projection.rs)
selects the archived AArch64 macOS associated File binding and
reconstructs its original `darwin_io.close` obligation. It checks the
emitted record layout, take-before-close helper, Drop call, complete
exclusive-receiver function and `System:close` adapter. The named
archive passes the released descriptor directly to that provider and
discards the status. The [comparison body](draft/src/library/canonical_ast/file_release.rs)
retains the exact receiver, descriptor slot, provider, signature and
contract. Both projections produce BodyHash
`5fcc7c8ac03f4fad8ab5cacad8be59d8fabe58d5b6df57c5471153fb5ed1b529`.
The production SPG rejects this comparison kind.

The Darwin disposal and seek comparisons check statically generated
target Rust. The [Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149)
keeps SDK linking and execution separate.

#### Archived explicit Linux File close comparison (018)

The [comparison](draft/src/server/stdio_acquisition_projection.rs)
selects the Linux x86-64 `stdlib.io.close` binding, reproduces its
archived call obligation and checks the complete emitted Rust function
against the recorded close wrapper and File release helper. This form
takes ownership of the File. The helper vacates the descriptor slot
before invoking close. The explicit caller maps negative statuses to
its ordered error variants and returns Unit for a nonnegative status.

The [named projection](draft/src/library/canonical_ast/file_close.rs)
preserves the original File and error identities and uses the reviewed
`syscalls.close` I64 interface after checking the archived AbiResult
prototype. The [inventory](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
records a matching BodyHash after that restamp. The controls change the
descriptor, the errno mapping and the zero-status branch. Each change
is refused. The unified record reader requires the exact named source
for the Linux x86-64 profile.

The [private native comparison](draft/src/server/native/adapter_probe/owned_close_probe.rs)
regenerates the named candidate with the selected File and IoError pins.
It checks the exact close binding and the emitted wrapper against the
return-path identity from restored cleanup verification. In the emitted
File's own Rust module, the private candidate retains the I64 status
through the existing take-before-close helper. The checked-error channel
and the domain result remain distinct. Mutating the emitted descriptor,
zero-status branch or errno mapping fails the independent item check.

The Linux O0/O3 probe observes successful close and EBADF on real
descriptors. Scripted provider results exercise the error mapping and
the checked-error path. Each scripted case replaces the released
descriptor before returning from the provider, so that a second close
during Drop would close the replacement. The probe checks that the
replacement stays open and that a vacant slot makes zero provider calls.
These observations support the source-to-Rust comparison. The
[conditional owned-close check](draft/src/server/native_resource/affine/owned_close.rs)
derives its own call obligation and binds it to the named BodyHash, the
selected File layout and the restored close and raw primitive inputs.
It checks the move into the callee, the consuming transition, and the
vacant slot at Drop across success, the ordered errno groups, and the
fallback error. The check relies on the exact Rust helper and the
recorded Linux close premise. Changes to the retained publication, the
selected File layout, the replayed provider evidence or the emitted
caller are refused.

The ordinary `apply_change_set` route stages the named Linux
`stdlib.io.close` with its exact rule-free contract and one derived call
obligation. The obligation reference projection and target closure walk
independently recover the call. Its implementation, retained contract
and target binding must agree with the selected cleanup. Verification,
publication and cold import replay the persisted obligation and check the
compiled Rust source in the inline module that owns the exact File
resource. The source and ownership claim remains conditional on the
reviewed close premise and the recorded Rust operations.

The controls refuse a changed descriptor, a rehashed interface with a
substituted required contract, a function outside the File owner and
duplicate definitions inside it. Cold import refuses a missing provider
and a rehashed but substituted obligation. The [Git replay and consumer
test](draft/src/server/native/adapter_probe/owned_close_probe.rs) commits
the three generated package archives and restores the tracked bytes in
empty File and SQLite catalogs. Both restores recover the same named
text, canonical AST, BodyHash and ImplHash. Verification reproduces the
same conditional obligation evidence. Both catalogs reject a substituted
source digest and require the original O0 and O3 build receipts. The
consumer calls the published symbol in both builds, observes that the
owned descriptor closes and confirms that the original standard input
descriptor remains open.

#### Archived explicit Darwin File close comparison (018)

The [Darwin close comparison](draft/src/server/stdio_acquisition_projection/darwin_close.rs)
checks the complete archived caller with the exact owning File type.
Its release helper vacates the descriptor before invoking
`System:close` so that destruction sees the consumed slot. The
negative-result branch alone reads `System:__error`, retaining the
Darwin errno groups and fallback. Nonnegative status returns Unit.
The comparison checks both original obligations and the emitted
adapters alongside the caller and ownership scaffolding.
Both projections produce BodyHash
`277a028757244e7265e79656fe8e47beab544b113d7d3fe3c25b669c8f0daba5`.

The [comparison-only codec](draft/src/library/canonical_ast/darwin_file_close.rs)
rejects changes to the source, release and error branches or exact
provider references. As with the Darwin transfers, this comparison
uses static AArch64 target emission. The separate
[Darwin review scope](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149)
tracks native linking and execution.

#### Archived Darwin file opening comparison (018)

The [comparison](draft/src/server/stdio_transfer_projection/darwin_open.rs)
replays the exact AArch64 macOS `stdlib.io.open` binding and its four
archived obligations for `open`, `stat`, `fstat` and `__error`. The
complete source and emitted Rust preserve the bounded NUL-terminated
path copy, open flags and variadic permission argument, and two distinct
initialized 18-word metadata buffers. Each metadata call borrows its
own buffer exclusively and the caller reads the archived mode-bit
expression only on the success path defined for that call. The source
refuses directory mode and preserves the checked cleanup of an acquired
descriptor on error. Positive errno mappings remain in their original
order.

The comparison checks the target's emitted C adapter types and exact
binding scopes. The 18-word buffer and mode-bit expression describe
the archived caller. Physical layout and loaded-provider behavior
require the [native Darwin evidence](#darwin-native-evidence-deferred-for-pr-1069-055-125-126-129-147-149).
The inventory records BodyHash
`a6d773ecea210657e0d1186462c498db03f24eb5d104ee2042ba09ded76f9826`
for archived implementation `cc0f94e2…`.

#### Archived Linux file opening boundary (018, 124, 126)

The archived Linux `stdlib.io.open` reaches the exact C-string
conversion, `openat`, `stat` and `fstat` bindings. The
[native baseline](draft/src/server/stdio_open_probe.rs) compares those
edges with the stored compatibility obligations and checks the emitted
syscall numbers, operand order, padding and signed status returns.
It compares the two metadata call sites in the archived source and
emitted Rust. Each has a local 18-word `U64` array and an exclusive loan
to the wrapper. The source guard admits a mode read after status zero
for `stat` and after excluding a negative status for `fstat`, under the
zero-only success premise. The comparison refuses a shorter array, a
different word width, a shared loan, inverted status checks and a
different mode offset. The provider calls cover three separate
purposes. `openat` acquires the
descriptor, `fstat` checks the type of the acquired object, and `stat`
classifies a path after an `ENXIO` failure.

The O0 and O3 executable probes cover invalid options, embedded NUL,
missing paths, exclusive creation, close-on-exec, truncation and the
non-regular outcomes for a directory and a Unix-domain socket. Repeated
directory rejections leave the process descriptor count unchanged.
The socket exercises the fallback classification without returning a
File. The probe compiles assertions against the installed Linux x86-64
LP64 UAPI headers for syscall numbers 4 and 5 and for `struct stat`:
144 bytes, alignment of 8 bytes, and a 32-bit `st_mode` at byte 24.
The same probe compares the mode written by both metadata calls with
the Rust standard library's metadata result. Guard words bracket the
18-word buffer. The observed ENOENT and EBADF cases leave it unchanged.
After a symlink changes from the regular file to a directory, `stat`
reports the directory, while `fstat` on the held descriptor still reports
the regular file.

The [protected page witness](research/compiler-and-translation/RT-09/RT-09-FIXED-ABI-LOANS.md#protected-page-boundary-witness)
also checks the exact output boundary. The aligned 144-byte region
ends at the protected page and both calls succeed. An aligned address
eight bytes later places the final word in the protected page and both
calls report `-EFAULT`. The caller discards the output on that path.
The archived and restamped native wrappers pass at O0 and O3.

The [unified builtin comparison](draft/src/server/native/adapter_probe.rs)
reuses the same metadata witness for the canonical wrappers linked to the
exact active `builtin.syscall` implementation. Both wrappers pass two
operands and return signed I64, with the canonical zero padding checked
before lowering. The witness runs at O0 and O3 against the comparison
artifacts. It checks the raw return channel, the destination guards, and
which object supplies the mode. Production metadata publication still
requires scoped buffer and kernel premises.

The [private acquisition witness](draft/build/server/tests/active_linux_open_acquisition_e2e.py)
extends the regenerated stdlib with the existing checked CString
conversion and restores the exact builtin, syscalls and stdlib
publications from Git. File and SQLite at O0 and O3 replay all build
receipts. A test C ABI bridge keeps the checked pathname alive through
the approved `openat` and calls the exact `close` export on the returned
descriptor. The witness checks the regular file's identity, close-on-exec
and status flags, and `EBADF` after close. It also checks `ENOENT`,
embedded NUL before the call, a missing graph and a stale stdlib pin.
The tested packages exclude `stat`, `fstat` and the full `File.open`
entry point, which remain separate admission requirements.

The [scoped Linux fstat review](draft/reports/implementation-073-075-linux-fstat-review.md)
records the exact kernel source and raw ABI, the fixed 144-byte writable
output with alignment 8, the mode field available after status zero,
and the copy footprint. Negative returns leave output contents
unspecified. Independent C controls check regular-file, directory and
invalid-descriptor behavior at O0 and O3. The active catalog still
requires a fixed-size operand representation, exact unified wrapper
and approved wrapper digest under ADR-059. The caller must discharge
the live exclusive loan and reach its mode read only after status zero.

The [derived fixed-output comparison](draft/src/library/canonical_ast/fixed_abi_loan/wire.rs)
binds a versioned record to the exact caller occurrence, selected
provider, obligation, raw argument position and resolved target
layout. The decoder derives the Linux register from position. It
rejects a supplied register, a dynamic-count field, an altered layout
or a shared role. The same [geometry check](draft/src/library/canonical_ast/fixed_abi_loan/geometry.rs)
serves the archived caller and lowered address comparison. The archived
opaque `MutPtr<stat>` has no selected layout record, so executable
ordinary fstat admission still requires that derivation under the
current profile.

The [unbound stat declaration replay](draft/build/server/tests/active_linux_stat_layout_e2e.py)
stages all 18 native Linux x86-64 members with the final `I64[3]`
represented as a fixed scalar array. Its exact layout
`68367ac96f43012661292c3326aee71c5bb4b6d3fbec2afdcb09dc17363e2df2`
has size and stride 144, alignment 8, and the array at offset 120. Cold
File and SQLite servers restore the same identity, geometry and typed
Protobuf JSON. Both leave the workspace unchanged when a zero-length
array, native selection or declaration-only publication is attempted.
No wrapper, kernel rule or selected native record follows from that
unbound layout. The [declaration and wire design](draft/adr/068-network-byte-order-in-structure-layouts.md#fixed-scalar-array-members-candidate-increment)
also appears in the RFC.

The [archived fstat preflight](draft/src/library/canonical_ast/fixed_abi_loan/fstat_preflight.rs)
ties this unbound layout to the actual archived call and its two
compatibility rows. It checks the adjacent initialized `[U64; 18]`
allocation, a mutable reborrow at byte zero, and the same entire array
in the cast that supplies raw argument 1 in RSI. The remaining four
raw words are zero and the call has no count operand. Changed rows,
layout pins, count and shifted addresses fail. The complete live-loan
environment and current provider effects remain conditional or missing.
The preflight refuses admission at the missing active provider premise.

The [mode-read guard check](draft/src/library/canonical_ast/fixed_abi_loan/mode_guard.rs)
reuses the complete archived caller comparison. For an unconstrained
signed `I64` result, the archived `status < 0` guard leaves positive
values on the path to `metadata[3]`. A detached control changes only
the guard to `status != 0` and limits that path to zero. It checks word
3 against the exact stat type and the four-byte field at byte 24.
Moving the read before the guard, changing its word or status binding,
or removing the early return fails. Initialization after zero and the
active provider contract remain separate requirements.

The [fixed-output authoring test](draft/build/server/tests/active_linux_fixed_output_refusal_e2e.py)
submits a Linux syscall 5 proposal with a U32 descriptor and a fresh
whole mutable `[U64; 18]` local. The live authoring diagnostic associates
the byte-zero address with RSI and matches the exact unbound 144/8 stat
layout without a count operand. After cold restart, both File and
SQLite preserve the staged graph through that refusal and through
changed loan, target, output extent and descriptor controls. The separate
dynamic buffer checks still reach the exact builtin version requirement.
This diagnostic covers the local lexical proposal and layout. Whole
`File.open` liveness, selected provider premises and native lowering
remain open.

The [typed address plan](draft/src/server/native/fixed_output_address.rs)
retains six raw words for that lexical request. Its test renderer emits
the U32 descriptor conversion, the whole mutable array address via a
byte pointer, and four zero padding words. The independent AST checker
rejects reordered or inserted words, shifted/shared addresses and
mistyped extents and alignment. The shared metadata witness uses the
same renderer for a reborrow of its full mutable array. The existing
two-argument native wrapper supplies syscall number 5 and the four
zero words. Production authoring still refuses the proposal.

The same preflight checks exact `stat` proposals with one typed `CString`
input. The shared path address occupies RDI and the fresh exclusive
output stays in RSI. The [cold refusal test](draft/build/server/tests/active_linux_fixed_output_refusal_e2e.py)
checks that both stores report this separation and leave the workspace
untouched for the exact proposal and for shadowed, swapped, shared and
count-bearing controls. The comparison retains the distinction between
path lookup and the held descriptor. Active provider and whole-caller
obligations remain open.

Rebuilding the server with fixed-array refusal branches in C ABI
lowering changes the runtime-source identity consumed by primitive
reports. The current Linux read replay records primitive assumption
`sha256:64eea8400c47b280754fb21d7da3ee612dac3e58470b14cf2bf8ed52e675131a`.
Fresh Linux I/O regeneration retains the same builtin, syscalls and
stdlib package versions, exact O0/O3 build inputs and File/SQLite
observations. The derived builtin obligation archive rekeys. The
separate File.seek-enabled regeneration also passes both backends and
optimization levels. No new syscall assumption is registered.

The [pathname stat review](draft/reports/implementation-073-075-linux-stat-review.md)
checks the separate fallback after `ENXIO`. Its exact inputs are a
stable owned C string and a disjoint exclusive 144-byte output region.
The lookup uses the bytes through the first NUL and follows the final
symlink in its own pathname lookup. Its result describes that lookup.
The kernel's word-at-a-time reads can span the NUL. Independent O0 and
O3 controls check this logical input boundary, the empty pathname,
the `PATH_MAX` limit and the destination guards. Active approval still
needs the exact pathname wrapper, selected layout and caller evidence.

At the Linux revision recorded in the archived syscall rules,
`newstat` resolves a NUL-terminated pathname and follows its final
symlink. `newfstat` looks up the supplied U32 descriptor. A successful
lookup leads to the same `cp_new_stat` routine. It copies the native
`struct stat` to the writable output and returns zero on a complete
copy. The callers must keep the borrowed input and the 144-byte aligned
exclusive output valid for the call. A failed copy can report EFAULT.
The caller must disregard the output on error, including a possible
partial copy. These facts come from the pinned source and the scoped
host checks. [Path lookup](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/fs.h#L3356-L3362)
· [Descriptor lookup](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L212-L233)
· [Copy and syscall returns](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L435-L520)
· [x86 UAPI layout](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/uapi/asm/stat.h#L81-L112)

The `stdlib.io.open` fallback calls `stat` after ENXIO and only reads the
type mask when the status is zero. It classifies the result of that
subsequent lookup. It calls `fstat` using the acquired descriptor and
reads the same mask after ruling out a negative status. This requires
the zero-only success contract. Rejection after acquisition leaves the
owned descriptor to cleanup. Current publication still needs both
metadata premises tied to the active builtin implementation and
exclusive buffer shape. The owned C-string dependency has the named
comparison and scoped publication path below.

The [fixed exclusive ABI loan candidate](research/compiler-and-translation/RT-09/RT-09-FIXED-ABI-LOANS.md)
models extent and alignment for the whole-array reborrow at an exact
call operand. An independent C-array oracle agreed on all 2,520
bounded geometry cases. The proposal leaves source-to-obligation
extraction, address-preserving lowering and exact provider premises
open for production.

The [typed loan candidate](draft/src/library/canonical_ast/fixed_abi_loan.rs)
checks the existing canonical array declaration and actual archived
metadata adapters against caller-side loan observations. Its archive
test selects the exact builtin and syscall rows, checks the original
call obligations and reconstructs both ABI operand lists from their
signatures and parsed tails. Both output slots require at least
144 bytes at natural alignment 8. Freshness, non-escape and completeness
of the live-loan list still require an active caller derivation.

The [whole-body comparison](draft/src/server/stdio_open_probe/comparison.rs)
requires the original File, OpenOptions and error types, the four
ordered call requirements, the three underlying builtin obligations,
and the complete emitted Rust item. Six mutation controls change the
option guard, flags, syscall operands, metadata guard or returned owner.
The [canonical comparison](draft/src/library/canonical_ast/file_open.rs)
preserves option validation, flag construction, conversion errors,
the `ENXIO` fallback, the two metadata loans and the post-acquisition
cleanup and return paths. Both projections produce BodyHash
`3a29836aef45212c64dcedf8b5d0a873135fd3492f5d340f0454b38ea64aa9c5`.
The comparison scope is the archived caller and
its original provider closure. Unified publication of the active caller
still requires current checked caller and provider evidence.

#### Archived borrowed iterator comparison (018)

The [comparison](draft/src/server/borrowed_iterator_comparison.rs) checks
the archived generic `stdlib.iter`, `stdlib.iter_mut` and `stdlib.next`
bindings against their complete emitted Rust bodies. The shared cursor
returns each element reference in order. The exclusive cursor takes the
remaining-tail state, splits off its first element and restores the
disjoint tail before returning the exclusive reference. The borrowed
`next` performs one pull even when a caller supplies a non-fused
iterator that can return an item after an empty result.

The O0 and O3 probes exercise all slice lengths from 0 through 64,
preserve reference identity and mutate the original allocation through
simultaneously held disjoint exclusive references. Source mutations
check the bounds test, advance step, tail handling and borrowed pull.

The same comparison covers `stdlib.position` and
`stdlib.position_iter`. The slice search lends each inspected element
to its mutable predicate. The iterator search moves each yielded item
and stops at the first absent item. Both return the index of the first
true result and preserve the ordered predicate calls. The O0 and O3
probes cover 511 Boolean reply sequences per search and a non-fused
iterator whose later item remains available after the first gap. Six
source mutations exercise the bounds, selected element, returned index,
iterator input, predicate polarity and increment.

The archived `stdlib.filter` and `stdlib.split` match their complete
emitted bodies under the original prototypes and contracts. Filter
lends each pulled item to its predicate and moves the matching item
to the caller. A filter over a non-fused input can resume after an
empty poll. Split scans a borrowed slice, skips each separator and
returns the final segment, including an empty one, once. The O0 and O3
probes check 511 Boolean reply sequences per adapter, including pull
and predicate order, lazy evaluation and borrowed segment identity.

The archived `stdlib.zip` converts the right input into an iterator
once at construction. Each poll reads the left input first and only
polls the right when a left item is present. An unmatched left item is
dropped. Later polls may resume after a gap in either input. The native
probe checks 1,280 observations per optimization level across 256
input-gap schedules, including conversion order and drop behavior.
Four source mutations exercise the conversion, pull and return order.
The unified package reader refuses all eight comparison bodies.

#### Archived signed diagnostic comparison (018)

The [comparison](draft/src/server/errno_framing_comparison.rs) selects the
archived `libc.errno_message` implementation `03e62404…` and checks its
five stored call obligations against the resolved magnitude, decimal
record, decimal writer, byte append and trap implementations. The
canonical source and independently checked Rust lowering preserve the
sign, decimal suffix, four ordered segments and owned byte result.
Both projections produce BodyHash
`562a1901e08aef1150fe38cda7d01ee61187afcf330f634b788b76165713b1a1`.
The comparison refuses changes to the sign guard, scratch length,
suffix selection, append order and allocation moved into the result.

The native witness compares 8,310 input observations per optimization
level with Rust signed decimal formatting. The inputs include the
signed 64-bit limits, transitions in decimal width and every integer
from −4,095 through 4,095. The unified package reader refuses this
comparison body. Native publication of the diagnostic remains open.

#### Archived errno access comparison (018)

The [errno access comparison](draft/src/server/errno_access_archive_comparison.rs)
matches the complete archived setter and slot selector against the
ordinary Rust output and exact builtin requirements. The selector
uses the current task slot when present and the thread slot otherwise.
The setter writes the signed I32 value to the selected location. The
getter returns the current value from the one selected slot. At
O0 and O3 the shared-context witness switches between two task slots
and returns to the original thread slot. The private and shared
contexts exercise separate worker threads and the signed value limits.
The SPG reader refuses all three comparisons for active storage.

| Archived implementation | Matched BodyHash |
| --- | --- |
| `630c3850…` | `0cbf26d8dffb482167739fccfaa4d122e94844757c42bb4040be496af11d7000` |
| `72b2f60d…` | `1e76fb4e50950837ef39b25d908f73df257774275940c097687bfb203bfa4516` |
| `4226c3a9…` | `fe674962f4165ed4511ed0bdf0d5eddd3fd1066984363c35202786c7fa8de5d3` |

#### Archived libc C veneer comparison (018)

The [comparison](draft/src/server/libc_archive_comparison.rs) checks
the complete archive bodies, selected C exports, syscall operand
order and padding, and stored call obligations through the exact
Linux x86-64 wrappers and errno selector. The byte transfers keep
the buffer and count and return the signed transfer count. The
descriptor veneers return the duplicate descriptor or zero after a
successful close. Each translates a negative raw status into a
selected-slot errno write and returns minus one. Successful calls
preserve the previous errno.

The emitted C ABI witnesses run at O0 and O3. The transfer cases
cover zero-length writes, short reads, EOF, buffer canaries and
`EBADF`. The descriptor cases exercise shared offsets, inode
identity after `dup3`, `FD_CLOEXEC`, `EBADF` after close and
`EINVAL` for `dup3` with equal descriptors. Source and emitted
mutations alter the fd, signed guard, errno conversion or error
result. Unified storage and graph admission refuse both comparison
forms. The observations concern the archived Linux ABI closure.

| Archive operation | Matched BodyHash |
| --- | --- |
| `libc.read` | `192c23e65b21f19f87881d4e7a5807a18dd5f0c8ca1340185c4be41730401cfd` |
| `libc.write` | `4ebf6483be8d0d00f83d3b1cf71c70153b6c5e9ee66618ea6f47aad778c18667` |
| `libc.pread` | `9b9de2df3e27610c7100eded258c1dd39403367de677b9381bafeb1ac6cf737c` |
| `libc.pwrite` | `6ea39d96f814ff3bb5c68717e429d166dd5db1d2bfe0c1e1cdae5e62bc0e8005` |
| `libc.close` | `2bef42fa156ee7c6214a3d26d06c6429a81f9207e7e65a94c76ac9f1c91775c3` |
| `libc.dup` | `a10ec715542d9d40568ade33ed731c69034dcb808ef15fcd946c34736c8102a8` |
| `libc.dup3` | `effcb3df43b76161d77e3ee9de339cb76e073627750b165f8649620eb2cf90d3` |
| `libc.lseek` | `817ffe3c026b831e6aff81580ceba35197bc2bdd46007d554f1c1e83f4fa4f69` |
| `libc.fchmod` | `b43e8edcb7a42bec660503fcd82f8bf19139846af4fdaf6168b94ff1cd9ebe53` |
| `libc.ftruncate` | `99ece7d694fb684b7ed716c1e45164db0958fa94b7fd4411c0fdda74ef7d2a72` |
| `libc.fsync` | `c9a1376ca360b4dd660845c64d6ef8be18111a169f097eb3d49a40df8c188c4c` |
| `libc.pipe2` | `3203d1d6b91d69e5fd3dea1e1c941df95f207178facbc09bfd6cc51c7ed60c0a` |
| `libc.openat` | `f63da184f3892570196dc597b8505d918e464df057760de8f0224f40ae619d08` |
| `libc.truncate` | `8219baed49c201c33ef4a6522ed6b244bf0988c5f0348ea02a15cb5bf4cfc9c0` |

The additional descriptor witnesses check `fchmod` mode narrowing,
the signed 64-bit offset and length words, and the exact errno
provider for each operation. Real O0 and O3 runs use a sparse file
larger than 4 GiB, preserve the open-file position during resizing
and verify mode changes, flush and failure returns. A separate
scripted `lseek` provider checks I64::MIN, −4096, −4095, −1, zero and
I64::MAX and the exact converted operands. Only the Linux errno band
−4095 through −1 writes errno and returns minus one on this veneer.
The scripted signed observations concern the archive's result
mapping. The active caller and its kernel premise have separate
evidence.

The two positioned transfers keep the signed I64 fourth operand,
call the pinned `pread64` or `pwrite64` wrapper, and preserve the
shared file cursor. The archived status conversion uses the exact
errno setter on negative results. The emitted C ABI matches the
independent [read](draft/build/server/tests/fixtures/libc_pread.c)
and [write](draft/build/server/tests/fixtures/libc_pwrite.c)
fixtures at O0 and O3. They check sparse offsets, EOF, canaries,
short transfer, invalid descriptors, a nonseekable stream and
Linux append behavior. The comparison refuses a substituted
offset, wrapper or C ABI type.

The archived `pipe2` veneer passes an exclusive two-element C `I32`
output pair and the original flags to the pinned `syscalls.pipe2`
wrapper. The [independent C fixture](draft/build/server/tests/fixtures/libc_pipe2.c)
checks both live descriptors, flags, the third-word canary, `EINVAL`
and rollback when only one descriptor slot is available, at O0 and O3.
The comparison rejects a changed pair size or output address.

The [pathname comparison](draft/src/server/libc_archive_comparison/pathname.rs)
checks directory-relative selection, the C-string address of each path
and the signed `off_t` resize operand against the archived wrappers and
exact C exports. At O0 and O3 the C fixtures compare file creation,
mode, flags and errors with host libc. Replacing a pathname separates
the object resized by `truncate` from the original still reached by
`ftruncate`. The checks preserve each open-file position and distinguish
the selected errno slot from the host slot.


#### Archived hosted pthread comparison (018)

The [comparison](draft/src/server/libc_pthread_archive_comparison.rs)
requires the exact Linux x86-64 C declarations and the complete stored
obligations for both archived veneers. It also checks the emitted hosted
thread and pthread runtime modules against pinned source digests. Create
validates the arguments, starts the callback, registers the worker and
stores its identifier. Join claims that identifier once, waits for the
worker and optionally stores the returned pointer. The ordinary native
archive runs at O0 and O3. Its C witnesses cover null arguments, unsupported
attributes, absent and previously joined identifiers, null result storage,
and receiving the valid callback's original context pointer. Failed calls
in the witness leave output storage intact.

| Archive operation | Matched BodyHash |
| --- | --- |
| `libc.pthread_create` | `62d4b898d2b371bbc51fe79d286bb2c850fec66f7e39bded123c5e210b058534` |
| `libc.pthread_join` | `76262ae91d2269468eefd212870e2836ed8d18b2845d613779a12f5166f5735b` |

The callback and context must stay valid on the worker through callback
return, and a returned pointer must stay valid wherever the caller uses
it. Those unsafe premises remain at the archived C boundary. The
comparison checks the matched source and hosted runtime under that
scope. It grants neither active callback admission nor a scheduling or
termination guarantee.

#### Archived owned C-string comparison (018, 126, 150)

The [comparison](draft/src/server/c_string_projection.rs) selects the
archived `stdlib.cstring_from_bytes` and matches its stored call
obligations against the independently lowered calls to `first_byte`,
`append_bytes` and `builtin.trap`. The historical projection checks the
complete Rust caller and both C-string result constructors. The
[named projection](draft/src/library/canonical_ast/c_string.rs) checks
the allocation for the input length plus one, the first NUL search, both
append failure branches, and the ownership transfer for each result.
The success branch appends one terminator before moving the allocation.
The error branch moves the unmodified copy and reports the first NUL.

The native comparison checks all 1,365 sequences of lengths zero through
five over `00`, `01`, `80` and `ff` at O0 and O3. An independent
byte scan and byte-by-byte comparison check the result branch, NUL
position and contents. The named projection refuses changes to the
allocation size, scanned byte, terminator and error position. The
unified package reader refuses this comparison body. The finite corpus
does not establish allocation or lifetime properties for arbitrary
inputs.

The [proof input replay](draft/src/server/c_string_proof.rs) independently
extracts the conversion parameters from archived source and from the
canonical comparison body. Both feed the existing sequence query
builder and must reproduce identical queries and exact provider
implementation and rule keys for `owns_c_string(input)`. A rehashed
interface with a substituted append contract fails selection. The
optional Z3 test replays the query and checks counterexamples for a
changed capacity, scan byte, terminator and error position. The queries
remain conditional on the checked providers and the hosted allocation
and Rust C-string operations.

The [unified route](draft/src/server/owned_c_string.rs) admits the exact
Linux x86-64 `stdlib.cstring_from_bytes` contract with its ordinary
binding and retained named source. It threads the resolved
`first_byte` and `append_bytes` implementations and contracts through
verification and native lowering, with the exact package requirement
for `builtin.trap`. Both byte providers must verify for the
`owns_c_string(input)` obligation. The checked result owns the copied
bytes on each branch. Its error carries the first NUL position and its
success contains one terminating NUL. This route adds no kernel
premises.

The [first-block replay](draft/build/server/tests/unified_first_block_e2e.py)
checks the body and public obligations, rejects a changed terminator
and restores the named function from clean Git. Its native witness
checks both outcome branches after dropping the input allocation,
including empty input, non-UTF-8 bytes and multiple NULs. The cold
builds require the original O0 and O3 receipts in File and SQLite.

#### Unified Linux builtin result restamp (123, 124, 126, 127)

The raw unified `builtin.syscall` returns plain `I64` under
`llmlang-linux-syscall-i64/v1`. The first `I64` implementation restamped
the exact archived Linux wrapper signature to
`b4eff94437af0a90fa8d913bdca5eb1e106be96083b7481d7e5e8c58cfa0ab9f`,
and derives its new ImplHash
`08fe555fd9b1f6b36612949173eabac8aff78abe0c2b525ca191d30cdb3799a7`
under builtin VersionHash
`4b12494b9878ad77abb56989314b1537063173777c535650a682b319d376eeb9`.
The archived signature decodes under its original identity. The active
reader rejects its reference and the cold native build rejects the
previous builtin VersionHash. A fresh exact registration supplies the
assumption in verification. Plain scalar calls gain no raw access.

The Linux native comparison links to this exact provider restored in
a clean Protobuf store. A socket pair observes the bytes written, a
six-byte reply to an eight-byte read with two untouched canaries, EOF
and raw `-EBADF`. The dependent byte-count comparison accepts counts
0, 6 and 8 against an eight-byte request and rejects 9; it separately
checks the recorded read and write buffer roles. This checks the
fact and native witness on those inputs. The ordinary
`syscalls.read/write` package and its stdlib consumers still require
admission, migration and an end-to-end build.

The independent projection compares 358 complete adapter bodies and
359 exact obligations. Its re-keyed catalog is
`3efd9baef5d72c4c1587f04bf3dd936474dc15667c85894fe7538ac1402ec1c8`.
It is refused by the active registry. The three dedicated continuation
modes remain separate and unbound.

#### USize spelling for the active raw builtin (149)

The active Linux x86-64 registration admits only the exact authored
`USize` operand prototype. Its seven parameter tags in canonical AST
remain `usize`, so the raw wrapper's BodyHash and primitive registration
are unchanged. The new FunctionSignatureHash is
`5b53e40873ea7f6caa58df1c20539be37d31eae4bd0f3a318416c5ede81de014`,
the ImplHash is
`7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037`,
and the unified builtin VersionHash is
`6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`.
The archive keeps its exact `Usize` signature. Active authoring rejects
`Usize`, `ISize` and `U64` at that registration. Cold rebuild checks the
complete current receipt, rejects a receipt with the superseded version
and refuses both exact earlier provider pins without a fallback.

The comparison regenerates 358 adapter identities and 359 obligations from
the new retained prototype. The candidate consumer VersionHash is
`96cdd8813497281b77be829090a95a3fdbbf13115de40554cc82cdd3c1883b3b`
and its unapproved catalog digest is
`ee7aabb6ed13e278a3ac778a406e1f63f396d1e318c575b7ffa4c6e04241ff3d`.
The scopes, ordinary versus continuation classification and historical
inputs still replay independently.

The checked-in package and example manifests identify 12 publications
with direct spelling occurrences and six more with transitive manifest
dependencies. Their tables include 73 matching signature rows and 92
matching body rows. This inventory includes the frozen inputs used by
migration and comparison. It measures baseline work and does not count
any tracked package dump as regenerated. The remaining work includes
general authored annotations, nested descriptors, publisher and test
inputs, and the exact regenerated closure for stdlib and bootstrap.
The six reviewed ordinary wrappers pass cold publication in the Linux
probe. The full active syscall package and its consumers still require
regeneration.

The [closure rehearsal](review/2026-12-15-u149.md) restores the checked-in
snapshots in exact dependency order and computes the mechanical
signature, implementation, local binding and candidate interface maps
for all 18 affected packages. The 165 source implementation hashes
include the callers whose exact direct pins change. The independent
syscall comparison adds 358 canonical adapter identities and 358 rule
restamps while retaining the original consumer signatures. The builtin
archive now also restamps the three unbound signature templates. A cold
unified restore contains no old size spelling in its signature table,
and the exact Linux build rejects the earlier active pin. The backend
canonical BodyHash and the selected VersionHash remain unchanged by
restamping the unbound templates.

The other 17 scoped migrations refuse. The report retains the actual
first failure for each closure. The blockers include proven Darwin
system linkage, the trusted historical syscall catalog, the unadmitted
`F8E4M3FN` type surface and the legacy structure projection. These
failures leave the historical snapshots and copied package bytes
untouched. The [libm follow-up](review/2026-12-15-u149.md#linux-build-reachability-and-libm-follow-up)
checks the two restamped shuffle bodies against the historical Linux
emitter and records their separate unified authoring refusal.
ADR-073 allows omission of an unreachable backend during a target
build of an admitted package. The offline publication path still
requires the whole declared stdlib closure. U149 remains partial.

The [bootstrap row-projector diagnostic](review/2026-12-15-u149.md#active-bootstrap-row-projector-gate)
inventories 34 spelling-sensitive literals in nine active compiler rows.
With the actual published stdlib pin, the native O0 projector rejects even
the exact original source frame at its metadata guard. Five rows carry
the historical stdlib pin and the measured reverse reference closure
contains nine rows. The [provider comparison](review/2026-12-15-u149.md#stdlib-provider-comparison-and-exact-re-pin)
checks the exact `stdlib.to_vec` and `stdlib.extend_from_slice` selections
for all five rows. The rehearsal regenerates all nine metadata-dependent
rows and the Linux main binding, verifies the historical-format candidate,
and exercises exact and obsolete pins at O0. The retained profile rejects
a source cast restamped to `USize`, and unified authoring rejects the
projector's `ByteVec` result. U149 still needs regeneration and native
acceptance in the active profile.

The [active unified scalar test](review/2026-12-15-u149.md#active-unified-scalar-source-and-linux-execution)
authors `USize` signatures, local annotations, proof-mode casts and
bounded literals through ordinary MCP. It checks independently computed
AST identities, old-spelling refusals and a replayed negative conversion
counterexample. The Linux receipt matches the emitted `u64` source and
the native checks pass at O0 and O3. The actual bootstrap projector and
token scanner still need `ByteVec` and `ByteSlice` admission and exact
regeneration. This leaves the bootstrap publication pending under U149.

The [guarded byte-read MCP test](draft/build/server/tests/unified_guarded_byte_read_e2e.py)
projects the shipped compiler's signed-offset reader `c9a88278` and the
framing scans `a4a69c6c` and `d16444f4`. Their active source uses
`USize` and retains the historical canonical BodyHash in each case.
Verification and native build check the complete AST of the signed
read before lowering. A negative offset returns before conversion.
The surviving offset is below the same slice's length before indexing.
The scan counter starts at zero, increases by one and stays below
the slice length on the read path. The length is at most 64.
The scan preserves the kind, order and short circuit behavior of each
byte predicate. Empty provided contracts are checked by exact identity.
MCP rejects an unsupported provided contract and fails verification if the
interface claims a false postcondition.

The three source rows have two, three and three incoming historical
exact calls respectively. MCP verified and committed an isolated unified
package at VersionHash
`94885765f535d330b0bfe8b70834a411d3afb88e12aded0dfe5699bd7a04eca3`.
The Linux O0 and O3 builds import that publication into an empty catalog
and compare 1,813 cases for both the unified artifact and the original
implementations against independently computed results. The Rust seed
checks the same AST fragment and exact empty public contracts in standalone
library mode. It emits byte-identical Rust twice and the compiled output
passes the same 1,813 cases. This produces 9,065 observations per clean
run across the MCP and Stage 0 checks. Controls refuse old spelling, unsafe bounds or changed index,
wrong step, a historical implementation pin and both a missing
VersionHash and a historical SnapshotId as active build pins.
These bodies already counted under U018. The isolated unified
publication leaves the shipped compiler's caller pins pending.
The complete historical `747fc026` prefix rewrite now passes normal
Linux x86-64 MCP authoring, verification, publication, clean Git
restore and native build. It uses the two exact generic stdlib
requirements at U8. The whole BodyHash remains
`874765e44454c4511e4cc4dfcc4caf51add974e4ff66a35830c25eec2bfa7f34`.
The original early empty return, byte literals, guard order and open
suffix are checked by the full typed body matcher.

The two original generic provider bodies retain names in formatted
Protobuf text. Their original signature and public contract hashes
stay pinned. The append provider consumes neither input owner. It
derives an exact clone trace with an unchanged prefix and the
appended suffix. The clone provider allocates before cloning,
consumes its allocation at the return and keeps the failed push
edge to the exact registered Linux `builtin.trap`. The abort
registration remains a premise in its sequence proof. Both providers
require verified body conformance and public refinement to admit the
prefix rewrite's selected calls. The old released files remain the
source of comparison.

The [normal MCP test](draft/build/server/tests/unified_stdlib_vector_e2e.py)
replays all three publications from clean Git and checks their native
receipts at O0 and O3. It tests arbitrary U8 contents, separate clone
storage, successful append, unchanged prefix and an observable generic
`Clone` in both providers. The prefix rewrite is checked with exact and
short prefixes, all byte values after the prefix and distinct binding
and contract byte inputs.

The [field helper](#bootstrap-length-field-reader-and-ordered-byte-dispatch-018-128-149-150)
now has a complete unified body. The full `3f6971a5` row projector
still needs to select that exact provider through an admitted shared
borrow and verify the loops, array indices, sliced calls and failure
paths together. The [cold compiler rehearsal](#projector-windows-and-current-metadata-018-128-149-150)
records hosted Stage 2 self-reproduction. Unified compiler package closure is still pending.

### Exact U8 vector calls in framing (012, 126, 150)

The [framing replay](draft/build/server/tests/unified_framing_vector_e2e.py)
authors the actual private path builder `987d54e8…` and digest material
builder `2746b7f7…` from the shipped package. The published slice
preserves both signatures and empty contracts. The test exposes the two
private routines as native exports to observe their full byte results.
It also uses the original `to_vec`, `extend_from_slice` and `builtin.trap`
bodies and signatures. The generic provider bodies have separate
conformance and refinement proofs.

Both callers use the same straight-line owner rule. One shared clone
introduces a fresh vector, every append exclusively borrows it and
keeps its shared input separate, and the last expression transfers
the owner. Canonical projection retains the original call requirement
hashes, U8 specialization, borrowed argument roles, byte constants
and append order. The named text retains the source bindings. The
verification report selects the exact two proved providers at all
seven call sites.

The framing slice publishes VersionHash
`a8e1d686664dc7b4cd54a7bf5bb849f744e507075b0d0edc4de58dbf52b61aa9`.
The path builder uses ImplHash `f9af21e2…` and BodyHash `348af193…`.
The digest material builder uses ImplHash `823cc09d…` and BodyHash
`8f948f5a…`. The restored File and SQLite publications recheck those
rows and build receipts at O0 and O3. In each configuration an independent
byte oracle checks the archived native output and the unified native
output on 1,024 cases per caller. It covers empty sequences, every
byte value, and mixed binary data with zeros, quotes and backslashes.
Authoring rejects an old stdlib version, a wrong element annotation,
an exclusive source, a source alias of the destination and a changed
owner return. Both rows already counted under U018. The evidence
covers these two shipped consumers' U8 calls. The full framing
publication, Batch 1 integration and other specialization tuples
remain open.

```sh
python3 -B draft/build/server/tests/unified_framing_vector_e2e.py \
  draft/build/server/target/debug/llmlang-server \
  draft/build/server/target/debug/llmlang-stage0
```

### Framing header and read-only catalog closure (012, 128, 150)

The [framing replay](draft/build/server/tests/unified_framing_vector_e2e.py)
walks the stored exact graph from public `22859e6a…`. It reports
every reachable direct edge, covering all 55 local implementations
and eight external implementation pins. The catalog dispatcher
`4ed2e20c…` has 32 distinct direct targets. Three local bodies contain
file operations, including that dispatcher and its `0f725211…` and
`1fad70e0…` callees.

| Shipped route | Verified boundary or first remaining edge |
| --- | --- |
| Directory path and digest material | Both exact U8 vector callers `987d54e8…` and `2746b7f7…` restore together with the header and search. `22859e6a…` and `4ed2e20c…` own the path call sites. |
| Digest comparison | `78367bcb…` shares the published material builder and still needs `6a0fa31e… → 1d23ce43… → b137446b…`. A dependency-first atomic staging of the complete digest branch refuses at `b137446b…` with unsupported named byte-sequence body. The same leaf alone refuses, and the workspace revision stays fixed. The original bounded SHA body and exclusive output need typed admission. The intermediate hex decoder also needs its caller's 64-byte lowercase key premise. |
| Packed frame lengths | `4ed2e20c… → 29f94a3a…` selects the shipped 40-byte header reader. The exact length guard dominates both little-endian reads. Zero or oversized fields produce zero before packing, and the normal result preserves both U32 fields in their original U64 lanes. |
| Read-only signature lookup | `4ed2e20c… → 39f16c96… → 9923e5d4…` uses the existing verified comparator and search under their current pins. A separate `4ed2e20c… → 9e616d92…` branch needs the exclusive status write. |

The five supported framing rows publish atomically in one isolated
candidate at VersionHash
`5ee3fde5ba73c810d783ade2b60de6d23dcc26472a74e9659cc02bb5597a6197`
with the original signatures and provided contracts. The
two vector callers keep their seven verified selections and the
search uses its exact comparator. Other reachable pure nodes include
wire-field scanning, varint extraction, record rendering and the
generic `push_value` calls. The full public dispatcher remains outside
the verified publication.

Header implementation `e49ff811…` stores named text and reconstructs
the prior canonical BodyHash
`09487f7ca1bee673e0825e600d0f1442ed34fab0ef1f36673d50c992410b6ea3`.
The header already counts under U018.
The independent byte oracle compares the packed result for 98 actual
shipped frames and 105 controls per backend and optimization level.
Controls cover every short header length, one long header and
a matrix of zero, valid and oversized size fields. The suite compares
the archive and unified implementations. It rejects changed static
length, byte order and size checks at authoring, and the obsolete
comparator pin before the clean File and SQLite restores at O0/O3.

### Local owned byte-vector publication (038, 128, 149)

The [local ByteVec test](draft/build/server/tests/unified_owned_byte_vec_e2e.py)
publishes a shared-slice copy and an owned-vector move through unified MCP.
The canonical result is `Vector<U8>`. The copy reserves the exact
length of its shared input, appends each visited byte through an exclusive
borrow of its local allocation, and consumes the allocation at return.
The AST check establishes the loop's reserve and push shape, and the
sequence verifier proves the exact `copies_sequence(bytes)` rule for body
conformance and public refinement. Linux build replay requires that
sequence evidence. The proof and native paths resolve the allocation
operations as intrinsics in the exact call catalog.

The move accepts a single live owned `ByteVec`, follows consuming aliases
and returns the owner once. The native artifact preserves the buffer
address. Incorrect reservations, additional pushes, a borrowed return,
use after move and duplicate ownership refuse. A copy with an empty
provided contract, false contract claims and stale build pins also refuse.

Two clean file and SQLite publications agree on VersionHash
`2cd4f8c450111c14c3b253ec66c7c62ab33662ccc7a59b2a9c9e81007af114e8`
and the independently encoded BodyHash of each body. Restoring to the
opposite empty catalog reproduces the exact native receipts at O0 and O3.
Each restored artifact checks the copy length, contents, separate storage
and ownership transfer on 267 inputs. The test publication contains the
two local functions. The compiler's `747fc026` still needs its exact
specialized imports and verification of the full owned result path.
Unified publication of the complete `3f6971a5` projector and unified Stage 2 are pending.

```sh
cargo +1.85.1 build --locked --features unified-conformance --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
for store in file sqlite; do
  RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/unified_owned_byte_vec_e2e.py draft/build/server/target/debug/llmlang-server --state-store "$store"
done
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/unified_owned_byte_vec_e2e.py draft/build/server/target/debug/llmlang-server --state-store sqlite --grouped-copy
```

### Bounded shared-byte comparison in unified builds (038, 149)

The [range comparison test](draft/build/server/tests/unified_guarded_byte_range_e2e.py)
projects the guard from `747fc026` with its exact `pub fn scalar` literal.
The canonical AST retains the literal's length and bytes, the zero lower
bound, the upper bound derived from that literal, and the short-circuit
length test before the read. The proper-prefix check returns false when
the input length equals the literal length, as in the compiler. A second
form checks explicit `USize` bounds in order. It reads a half-open range
only after proving `start <= end <= length`, including an empty range.

The same structural check gates SPG row admission, verification and
Rust lowering. Its test rehashes typed rows with a missing lower or
upper check and with the read moved before the checks. Both the
candidate and published graph paths refuse these rows. The MCP test also
rejects a false public contract and a wrong VersionHash. Two clean
file and SQLite publications agree on
`2a704d276b667b3135e9ffac1d4a82085f1000d13d1f6f096f2a35f6e94a6cd9`
and all three independently encoded BodyHash values. The cold O0 and O3
builds each check 3,829 outcomes, including every possible replacement
byte at each prefix position, exact-length rejection, embedded zeroes,
empty input, reversed bounds and the maximum `USize` value.

The exception covers the complete reference-free Boolean fragment.
The compiler's vector-producing body still needs its exact specialized
imports and proof of the complete owned path.

### Active bounded append from stdlib (126, 149)

The [bounded append publication](draft/build/server/tests/unified_stdlib_bounded_append_e2e.py)
uses the source and exact public rule of shipped `stdlib.append_bytes`
(`b2328050`). Its canonical AST selects an exclusive
`&mut Allocation<U8>`, a shared `Sequence<U8>`, an exact capacity
preflight and one push per visited byte. The sequence prover retains
the original prefix, proves the exact appended suffix and checks each
length transition against capacity. The native body uses the same
allocation intrinsics and returns before mutation if capacity is
insufficient. Body conformance and public refinement each verify.
An implementation replacing each visited byte with zero gives a
solver countermodel. A nonexclusive owner, a weakened preflight and a
historical binding pin also refuse.

Two clean publications and opposite-store restores agree on VersionHash
`fb55460ee3404deecb1f17dfc2d42ee0695956bd1f82e488738e5396013abd35`
and independently encoded BodyHash
`06e724c4360757768d041dba50ee530a6d77c3cd279865dae9ad3c928b53535f`.
The restored O0 and O3 builds reproduce the exact receipts. A runner
links the checked generated Rust in the same unit to construct the
private allocation and exercises 1,166 cases per build, including full
buffers, observable preservation on refusal and every byte value.

At this bounded append checkpoint, MCP staged the original generic
prototypes and contracts for `stdlib.to_vec` and `stdlib.extend_from_slice`.
Authoring their bodies refused at `Vector<T>` and `Unit`. The later
[framing replay](#exact-u8-vector-calls-in-framing-012-126-150) records
the separate ordered sequence proofs and native lowering for those
original bodies and the exact U8 caller admission.

```sh
for test in unified_guarded_byte_range_e2e unified_stdlib_bounded_append_e2e; do
  for store in file sqlite; do
    RUSTUP_TOOLCHAIN=1.85.1 python3 -B "draft/build/server/tests/$test.py" draft/build/server/target/debug/llmlang-server --state-store "$store"
  done
done
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/unified_stdlib_bounded_append_e2e.py draft/build/server/target/debug/llmlang-server --state-store sqlite --grouped-append
```

### Balance-transfer provider replacement (127, 130)

The [HTTP MCP replay](draft/build/server/tests/unified_balance_rebind_e2e.py)
takes the shipped balance-transfer caller `3f1cb476` and its exact
private callee `4265de94`. It replays their original implementation
identities and both contracts in the historical profile. In an isolated
unified catalog, the caller retains its zero-amount branch and resolves
the other branch through a native-package import of the exact replacement
for the private callee. The callee still requires `amount > 0` and
provides the original conservation and failure guarantees. Removing
the caller's zero-amount branch fails verification.

The compatible replacement preserves the contract and issues a new provider
VersionHash and implementation proof query. The caller retains its
ImplHash, VersionHash and modular proof and records the new exact
native inputs. The former provider pin and build receipt refuse to replay.
A provider body returning zero unconditionally fails verification and
the last proved provider still resolves at its exact active version.

The historical, baseline unified, replaced unified and cold builds
compare 1,024 cases per artifact against an independent unbounded-integer
oracle. The matrix covers zero, exact depletion, insufficient funds,
overflow boundaries and both balance selections. O0 and O3 replacement
receipts replay across fresh file and SQLite stores in both directions.
Both clean runs agree on the publication and proof identities. The public
balance-transfer application's I/O and non-scalar replacement under U130
remain open.

```sh
for store in file sqlite; do
  RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/unified_balance_rebind_e2e.py draft/build/server/target/debug/llmlang-server --state-store "$store"
done
```

### Exact F80 call with distinct contracts (018, 130)

The U130 HTTP MCP probe used the shipped `stdlib.first_byte`
`(bytes: ByteSlice, needle: U8) -> Option<Usize>`. Its historical
provider is stdlib 0.9.42 at binding VersionHash
`252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1`.
The unified consumer failed with `MissingDependency` and no active
unified provider. Authoring the actual function in a clean unified
provider failed on `Option<Usize>`. A byte-length control with scalar
result `Usize` failed on `ByteSlice`. The original workspace revision
survived the rejected function addition. These failures precede a
replacement transaction. There is no observation of a changed native
receipt, caller proof reuse or a new provider proof for that signature.
U130 remains partial.

The independent U018 comparison follows the shipped `libm.abs_f80`
call to `libm.copysign_f80`. The selected provider has a postcondition
on the F80 word pair and no preconditions. The caller retains the empty
public contract and exact implementation from its recorded verified
call-compatibility edge. The stored public and provided hashes differ.
The historical edge is evidence for this comparison. The oracle checks
the selected provider body independently.

The comparison preserves the ordered value and positive-zero
arguments. Both readers and the independent full-body encoding match
`df236b464de6c856e81d6c318164453869124b7968088a8421c261ae39542271`.
The exact provider body agrees under its own provided contract with
the executable body reached through the public requirement. Changing
the call's required contract, removing the verification records, or
introducing a provider precondition blocks the comparison. Keeping
the implementation while substituting its provided contract for the
public requirement fails the caller-edge check.

The bit oracle covered both signs for zero, the smallest F80 subnormal,
a finite word with extra precision, the largest finite F80 word and
infinity. The historical Linux MCP build independently ran both actual
exports on ten signed inputs through the public F64 conversion
boundary. U018 now reports 523 of 684 executable bodies equivalent,
with 138 still lacking a comparison and 23 historical frontend
refusals. The ten ABI declarations remain separate.

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- float_oracle::published_rows_tests
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
```

## Checked integer arithmetic specializations (018)

The exact published `stdlib@0.9.42` binds `checked_add`, `checked_sub`
and `checked_mul` to `6c62e86f…`, `b2e22a1b…` and `c0440759…`. The
[canonical comparison](draft/src/server/stdlib_projection.rs) checks
the complete concrete OverflowOption body at each of eight integer
types for each binding. Each of the 24 bodies agrees with a separately
constructed full AST and BodyHash. Reversing the operand positions
changes the hash. The public and provided contract references still
resolve to the exact selected rows.

The [Linux and Boogie witness](draft/build/server/tests/generic_checked_arithmetic.py)
verifies the 24 specializations against independent bounds and math.
Their body conformance and public refinement checks all pass. The O0
native library built from the real publication agrees with Python
integer arithmetic and representability on 780 inputs across the three
operations. The cases use both extrema, their neighbors, zero and one,
and negative one for signed types. The selected provider remains
`eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f`.

The whole generic declarations still need a canonical representation of
the `FixedInteger<T>` domain and the generic `Option<T>` boundary.
The specialization evidence leaves the three generic U018 inventory
entries open. The unrelated generic iterator rows are outside this
check. The executable inventory remains 523 equivalent of 684, with
138 open comparisons, 23 historical reader refusals and ten separate
ABI declarations.

```sh
cargo +1.85.1 test --locked --features unified-conformance \
  --manifest-path draft/build/server/Cargo.toml --lib shipped_checked_arithmetic_specializations
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/generic_checked_arithmetic.py \
  draft/build/server/target/debug/llmlang-server --provider draft/packages/stdlib \
  --dependency draft/packages/builtin --dependency draft/packages/syscalls \
  --dependency draft/packages/darwin_io --evidence-out /tmp/stdlib-checked-arithmetic.json
```

### Binary-search interval and borrowed comparator (018)

The shipped `9923e5d4…` comparator takes two shared byte slices and returns
signed I32 order. The [cold MCP test](draft/build/server/tests/unified_shared_byte_order_e2e.py)
publishes it and its actual read-only consumer `39f16c96…` with their
original signatures and empty contracts. The canonical comparator keeps
the minimum-length join, ordered unsigned byte comparisons and signed
length fallback. The search retains the shared 64-byte window, exact
comparator call and ordered updates of the decreasing interval.

| Shipped body | Active ImplHash | BodyHash |
| --- | --- | --- |
| `9923e5d4` | `b61ca2e6bb0226e2703e924b3df0352a143035c3cfd9a695e0d4194b1bf1f5f2` | `0fcb7145e36fcb8dd23b7522fc7da7e2899e579c788e01d196c679e649c3d4ed` |
| `39f16c96` | `713442eb0453e7cba0e954f76b7d469fec0343fd5f0e5ad6b6db3568f55008ad` | `2e258ad827be591d184f295a639f489e2b19e165643ed14f9985f378c2962854` |

The package inventory also compares the original `39f16c96…` against
the complete emitted Rust search and retains its original comparator
pin. The matched historical BodyHash is
`b4254ea14594d402eb962a4c89c44b1d289728bd0dd715c192499af85b9bfde5`.
The compiler row projector `3f6971a5…` retains its original eight direct
call pins and two selected stdlib vector bindings. Projecting its
complete emitted body and archived source produces the same BodyHash
`ff5fa6cedba43252e8e9256ded1e040798970635391f6559eb2026ef3920a63a`.
The cold publication evidence below uses the active pins.

The publication is `4afb0bfb591e92b1cbc6a58bd62c2025ad82735778b30b64bb5df8804a086e18`.
File and SQLite restore the named text and the direct-call obligation from
Git. O0/O3 executables check all single-byte pairs, unequal lengths,
incomplete table tails and all 25 shipped compiler signature keys. The
search retains its input order, including the tested unsorted table.
Changed loans, order, offset progression, width and pins refuse. Trivia
leaves the dump unchanged. An independent publication preserves the
renamed local in text and keeps the same semantic identity.

The [interval witness](draft/build/server/tests/bootstrap_interval_measure_reference.py)
checks the 64-byte case with five integer obligations under
`0 ≤ low < high ≤ length / 64`. The midpoint and the shared slice fit
inside a complete record, and both continuing edges decrease
`high - low`. Removing the bound produces a counterexample. The scope of
this publication ends at the read-only search. The higher framing caller
`4ed2e20c…`, the separate 41-byte status-update search `9e616d92…` and
the normal unified compiler launcher remain open.

## Publication membership inventory (019)

The [unified profile](draft/adr/implementation-073-075-unified-profile.md)
has 17 tables. The [server](draft/src/server/publication.rs) collects the
candidate's own publication selection across targets. The
[library](draft/src/library/graph_membership.rs) follows typed dependencies
to a fixed point and checks the result against the stored manifest. The
[graph](draft/src/library/graph.rs) exposes the resulting direct membership
links. Historical labels and binding digests remain inputs only to their
original readers and applicable migrations.

| Current table or input | Admission to the selected manifest |
| --- | --- |
| FUNCTIONS | Start with the entry and all bound implementations. Include internal callees reached through admitted call references with their exact required contracts. For each implementation follow its provided contract, signature and typed body references. A verification obligation alone cannot select a callee. |
| INTERFACES | Include each bound or exported interface and local interface requirements reached through package calls, including the calls in a `syscall_adapter`. Follow the exact public contract and signature. Keep the resolved provider's implementation in its own package. |
| FUNCTION_SIGNATURES | Validate and follow the signature of every selected function and interface, including referenced type revisions. The referring identity already commits to the signature hash. |
| BINDINGS | Include every selected target tuple of interface hash, architecture, OS and implementation hash. Both referenced objects use exact admitted identities. The enclosing version is stamped after hashing. |
| STRUCTURES, STRUCTURE_TYPES and STRUCTURE_LAYOUTS | Include selected exact structure implementation hashes, including internal types and types selected for publication. For exact layouts, follow each selected type hash to its exact layout hash and structure implementation. A selected type or layout used through another semantic reference must have an exact committing path in the manifest, or be recorded as its own typed root. |
| STRUCTURE_BINDINGS | Include the selected structure name, target ABI profile and exact type hash in the adopting profile. Resolve historical profile-specific structure selections before projecting them. |
| CONSTANTS | Include exact constant hashes for explicitly published constants and constants required by selected definitions. A constants-only publication is a valid current root case. |
| CONTRACTS and CONTRACT_RULES | Follow required, provided, public, structure and state contract references. Validate rule membership and behavior against the contract hash. Include the exact canonical request text set per selected contract separately. Review records do not enter the version projection. |
| IMPORTS and historical manifest dependencies | Include all declared new-profile import slots by library and type. Keep selected versions in IMPORTS. Resolve each reference in the declaring package. A provider selection does not add the provider's rows to the caller's local publication membership. |
| EXPORTS | Include each selected native export's exact interface hash and full semantic declaration. Follow its corresponding binding and ABI/type dependencies. |
| VERSIONS | Reconstruct the unversioned manifest first. The resulting digest keys VERSIONS and supplies the foreign key for bindings, structure bindings and exports. Historical version labels and binding digests are migration inputs. |
| VERIFICATION_OBLIGATIONS and VERIFICATION_RUNS | Preserve required verification and evidence independently of the selected manifest. Contract requirements and exact references stay in the committed semantic objects. Proof runs, certificates and review history do not enter VersionHash. |
| STATIC_VARIABLES | Select exact local name and generic ContentHash pairs. Follow nested structure dependencies. Runtime writes stay outside VersionHash. |
| Language profile and entry selection | Use the manifest's language version for `profile`. Record at most one entry as a typed root with an exact selected implementation. An unbound, unreachable function carries no independent root role. |

Primitive calls resolve against the toolchain registry. Follow the
operands and contract references in the admitted definition. Registry
entries and resolved native artifacts are external verification inputs.
They do not create local publication rows. Under
[ADR-075](draft/adr/075-content-addressed-binding-versions.md),
description metadata and caller derivations stay outside VersionHash.
Verbatim user requests remain part of the selected contract records.

### Recovering the selection

1. Recover the five possible [root kinds](draft/src/library/selected_manifest.rs)
   from `roots`. The server supplies the entry when present and selects
   every constant when the functions table is empty. The library can also
   recover independent structure type, structure layout and contract
   request roots. Those three roles have no independent server authoring
   operation yet.
2. Read the selected static hashes and all three stamped tuple collections.
   Check equality against the binding, structure binding and export rows
   in both directions. Include every declared import slot, even if a
   particular build never reaches it.
3. Traverse local semantic edges. Require each reference to resolve under
   its exact identity, visibility rules and profile. When following a contract backwards,
   include only its owning rules. Ignore incoming calls, publication
   navigation links and verification evidence. Never promote a claimed
   implementation, interface or structure to a root to make the check pass.
4. Require the exact canonical projection to match the claim. A missing
   member, a changed request text or a surplus unreachable member fails
   validation. Additional unselected rows require their own integrity checks and
   leave VersionHash unchanged.

### Lifecycle and callback dependencies

| Role | Required membership | Current boundary |
| --- | --- | --- |
| Startup | Select the entry and every declared static. Trace its exact structure and all nested fields needed for initialization. | The [initializer checker](draft/src/library/structure_layout.rs) admits closed literals and rejects unsupported contract and cleanup obligations. Under the December 26 ADR-062 clarification require a verified pure nullary function call, its exact pins and ordinary function-owned evidence. Earlier literal-only results below cover the former profile. |
| Callback or indirect target | Preserve the callable's signature, required contract, captures and referenced objects. Follow statically resolved local targets and their contracts. Keep external targets behind their caller-owned requirements and import slots. A parameter position alone cannot select an implementation. Reject publication when the required local dependencies cannot be determined. | [Graph admission](draft/build/library/tests/graph.rs) retains calls nested in inline closures and rejects unresolved `callback_call` parameters. The [ADR-077](draft/adr/077-checked-callback-contract-syntax.md) two-pin operand is supported for the closed unary subset below. Equality of a projected body in U018 does not admit it for publication. |
| Cleanup, destructor or shutdown | Follow dependencies from each reached owner, including nested resources, through the selected operation, target binding, implementing function and required contract. Include cleanup paths even when ordinary execution never calls them. A local operation name alone cannot identify the implementation. | The [native emitter](draft/src/server/native_record.rs) uses resolved cleanup providers. The [unified graph](draft/src/server/publication/semantic.rs) follows associated operations through exact owner bindings. Independent shutdown hooks remain open under U045 and U057. |
| Independent lifecycle operation | A role outside any selected definition requires an explicit typed root recording the role and exact subject. | The five current tags do not encode a separate shutdown or registration hook. A new role requires a schema extension and admission checks before use. |

The [unary authoring fixture](draft/src/server/publication/callback_tests.rs)
supports a synchronous scalar input and an independently typed result.
The [shape tests](draft/build/library/tests/graph.rs) exercise all 81
pairs of Boolean and fixed-width signed or unsigned integer types.
The consumer invokes `cb(x)`. A wrapper passes a forwarding closure to
an exact consumer. Each reached wrapper contributes one possible target,
so target-specific selection precedes enumeration. The local publication
retains every selected wrapper across targets. An external target contributes
only its caller-owned package requirement to that publication.

[Application::from_body](draft/src/library/checked_callback.rs) decodes
the wrapper's `checked_apply` body. The consumer is a direct call. Read
`requirement` on its second parameter type for the nested signature and
required contract. Resolve a direct target by implementation hash and a
package target through `ClosureMembers.links[(wrapper_impl_hash, PackageCall)]`
in the selected build. The [callback gate](draft/src/server/dependency_upgrade/callbacks.rs)
checks the forwarding wrapper against its retained requirement. The
[dependency verifier](draft/src/server/dependency_upgrade.rs) proves
that the retained precondition implies the selected public precondition,
and that the new outcome under the retained precondition satisfies the
retained guarantee. Equal scalar IR is reflexive. Other cases require
the Boogie refinement query, including error outcomes. Provider body
conformance and refinement to the selected public contract are separate
checks. The graph alone establishes structure and exact references.

`checked_callback_universal_obligations` rejects a stricter premise, a
weaker guarantee, an unguarded invocation and reliance on an unpromised
result. `checked_callback_package_repin_replays_exact_binding` changes
the provider version and public guarantee through MCP, checks a changed
verification context with stable importing VersionHash and rejects the
weaker replacement at verification and commit. Selected scalar helpers
are traversed through exact calls and package pins. The traversal records
recursive edges and 64-bit literals, conversions and signature types. The
`checked_callback_transitive_helper_profile` fixture checks a platform
mismatch and an unsupported contract rule in a reachable child.
State, foreign effects, ownership and other unsupported proof properties
are excluded from this scalar fragment. Captures, unrestricted forwarding
and native callback execution remain open.
The target diagnostic records the minimum lifecycle and callback flags,
including `lang.indirect_call` even if a call could be specialized.
These flags do not constitute a complete ADR-076 capability mapping or
authorization for a machine or an `only_features` restriction.
The [proof projection](draft/src/server/unified_source.rs) requires the
unconstrained consumer to do exactly one forwarding invocation. It preserves
the selected target contract. The reference graph keeps both call edges.
Native callback lowering and execution require separate evidence.

#### Target-specific refinement replay

Run the [HTTP MCP test](draft/build/server/tests/unified_selected_repin_e2e.py)
from `draft/build/server` using the unified conformance server.

```sh
python3 -B tests/unified_selected_repin_e2e.py target/debug/llmlang-server --evidence /tmp/selected.json
```

The selected manifest includes two bindings of one interface and both
declared package slots. Each target reaches its own relay, leaf and closed
literal static. Retiring the Darwin leaf blocks full verification. A Linux
build still runs with identical inputs. Repinning the Darwin relay changes
its initialization graph and leaves the Linux digest unchanged. The same
I64 use violates the Linux implementation's explicit feature limit.
The tests select macOS aarch64 on Linux without executing Darwin code.

The outer Linux client requires a nonnegative result. Its selected
provider guarantees a positive result. Previously the build had no
separate receipt for this implication. The [build check](draft/src/server/dependency_upgrade/selected.rs)
replays the changed scalar requirement and provider conformance, using
only dependencies of the selected provider body. The optional
`build_inputs.refinement_contexts` binds the resulting proofs to the
target, selected graph, caller, requirement and actual binding. Ordinary scalar calls with unchanged
public contracts need no extra implication receipt. For checked package
callbacks the [callback replacement replay](draft/reports/implementation-080-callback-replacement.md)
also binds the selected implementation and retained premises on equal
public contracts. It covers rows 080–082, 090 and 130 for the tested
scalar, unsafe pointer identity and Linux by-value record forms. Publication still
checks all declared pins. The Linux leaf change from 7 to 11 preserves
the router's modular queries and changes the client's proof receipt.
Omitted, corrupted and old receipts fail exact replay.

The second case publishes the shipped greeting with stdlib, syscalls and
builtin. The consumer and stdlib share two exact enum constants and two
structure declarations. The provider supplies the selected File binding,
layout and nominal type. Disposal enters through the retained declaration.
Its body calls close. Removing disposal fails authoring. Retiring the
close provider blocks the executable and repinning to the incomplete
package fails. Cold import reproduces selected inputs and the greeting
checks stdout and failure on a full output device. Process evidence
remains conditional on the registered syscall premise.

The unified edition restricts exact structure binding authoring to
stdlib.File and linux_net.SockaddrIn. General record bindings, arbitrary
indirect targets, cross-backend proof reuse and native Darwin remain
outside this evidence. At that checkpoint static initializer calls were outside the closed
literal profile. The provisional static identity formula is unchanged.

#### Lifecycle checks on dependency replacement

The [target walk](draft/src/server/dependency_upgrade/lifecycle.rs) follows
the same selected bindings and retained cleanup edges as publication. It
plans the closed literal initializers of linked packages. For each selected
target with lifecycle work, `dependency_upgrade.lifecycle_contexts` records
the capability graph digest used by a build. Incoming checks resolve the
proposed package in place of its previous version, including when its own
imports change under the same VersionHash. They check upstream
`only_features` limits before publication and issue no tentative receipt.

Run from `draft/build/server` with the unified conformance server built.

```sh
python3 -B tests/unified_lifecycle_repin_e2e.py target/debug/llmlang-server --evidence /tmp/repin.json
```

The [HTTP replay](draft/build/server/tests/unified_lifecycle_repin_e2e.py)
changes a leaf from 7 to 8 and adds a second static slot. Both callers retain
`result >= 1`, their ImplHash and their modular body and refinement proofs.
The leaf proof query changes. All 28 concrete edge contexts across 14
targets change. An old workspace receipt and old build inputs fail. A fresh
import into a separate server reproduces the warm selection, startup digests
and Linux x86-64 library inputs with fresh caller verification. The selection
comparison excludes predecessor history. The native witness observes 7
before the change and 8 after it and on cold import.

A second replacement introduces a transitive I64 use prohibited by the
outer caller. Verification and commit reject the relay repin. Restoring
the exact previous leaf recovers the old build and a stale second restore
fails. The [cleanup test](draft/src/server/publication/cleanup_tests.rs)
removes a provider from the proposed File cleanup path and checks that
the live graph stays intact.

The File case adds an export to the Linux syscall wrapper package and
repins the unchanged stdlib to the new VersionHash. The File read and write
caller and provider ImplHashes stay fixed. Their concrete verification
contexts and conditional source/native evidence change. The selected
loan access, extent, successful read suffix and reviewed catalog remain
fixed through both edges to the assumed primitive. The native O0 witness
checks stderr bytes, refusal of a read-only descriptor, consuming close
and survival of the original descriptor. Changing the underlying builtin
publication, even by adding an unrelated export, blocks the wrapper
repin at authoring. The approved transfer review requires the exact
builtin VersionHash. These checks establish no general aggregate
replacement rule, Darwin execution or backend proof.

#### Selected scalar effects and conditional memory frames

The [source analysis](draft/src/server/dependency_upgrade/effects.rs)
uses the checked scalar IR, exact provider selection and retained signatures.
It walks local calls and pinned package imports for each selected target.
A checked callback contributes a distinct consumer occurrence for each
wrapper. Two wrappers sharing a consumer can forward different targets.
Sorted breadth-first traversal gives a shortest path to each reported
feature. The evidence covers 64-bit types including intermediates,
recursive edges and checked indirect calls. Unsupported bodies, foreign
operations, unsafe calls, unknown helpers and incompatible scopes fail.
The [scheduling walk](draft/src/library/graph/scheduling.rs) checks
inline boundaries for the five ADR-070 exclusions in that typed source
fragment. It makes no scheduling claim about generated helpers or the
runtime. The [current codec](draft/src/library/record.rs) still rejects a
scheduling clause without an adopting repository profile.

Each passing dependency check binds its selected implementation, target,
contracts, imports, provider inputs, proof and assumptions in the v3
verification context. The scalar query cache remains separate. The
[replacement test](draft/src/server/dependency_upgrade.rs)
`exact_source_features_follow_provider_and_recovery` adds a 64-bit
intermediate behind an unchanged I32 interface. Verification sees the
new requirement and a different concrete context. A false provider then
fails and restoration of the original provider restores the original
context. The compatible replacement test separately checks modular
caller proof reuse.

The [loan check](draft/src/server/dependency_upgrade/loans.rs) reconstructs
the entry loan from the resolved signature of the ordinary Linux wrapper.
It compares buffer and count positions and shared read or exclusive write
access with the [replayed transfer](draft/src/server/dependent_syscall.rs).
A successful read must preserve the suffix beginning at the returned count.
The result range cannot prove this frame. The evidence binds the approved
catalog and correspondence query. The native File route separately checks
the parameter substitution and outcomes under the selected primitive
assumption. Arbitrary aliasing, mutable state, asynchronous loans and
general resource refinement remain outside these checks.

When a caller retains the declaration of an imported resource, the
[semantic traversal](draft/src/server/publication/semantic.rs) resolves
its cleanup in the exact pinned owner. It checks the retained declaration
against that owner and requires one matching ABI layout, receiver,
operation binding and contract. The resulting semantic edge includes
the cleanup's own dependencies in the target walk. It adds no explicit
call to the importer. The [historical vector](draft/src/server/syscall_projection/closure.rs)
has invalid lengths for the unified edition. Its test compares individual
provider requirements separately and requires production admission to
refuse the vector. Comparison-only adapters cannot supply a passing
dependency report. The ordinary wrappers derive their own membership
from the graph before the test validates their call obligations.

The [owned close checker](draft/src/server/native_resource/affine/owned_close.rs)
compares the explicit release requirement with implicit cleanup before
resolving it, then checks both selected bindings. The
[cleanup test](draft/src/server/publication/cleanup_tests.rs) mutates
the owner version, platform and retained declaration independently.
The [Linux replay](draft/src/server/native/adapter_probe.rs) checks the
loan and frame in MCP verification output, exercises explicit and
automatic release, and builds and runs the restored hello-world package.
Its synthetic dependent forwarding case checks the reviewed comparison
separately and requires the ordinary publication graph to reject it.

Focused checks from `draft/` passed with 37 graph, 35 membership, scheduling
and wire tests, 76 server library tests and one MCP schema test. These commands reproduce the scope.

```sh
cargo test --manifest-path build/library/Cargo.toml --test graph
cargo test --manifest-path build/library/Cargo.toml --lib -- graph_membership scheduling:: only_features function_features
cargo test --manifest-path build/server/Cargo.toml --lib -- --include-ignored publication:: tests::publication_projection unified_build_conflicting unified_dependency_cycle unified_transitive_resolution unified_linux_build unified_mcp_cycle unified_import_slot unified_transitive_foreign aggregate_import unified_two_target_vertical checked_callback ordinary_cleanup native_static static_variable dependency_upgrade:: unified_build_replays_only_the_exact_active_dependency_receipt unified_replacement_invalidates_verified_and_replayed_transitive_inputs portable_caller_admission_rechecks_changed_provider_on_caller_cache_hit exact_read_and_write_boundaries all_shipped_syscall_consumers_agree_with_the_registered_boundaries forwarding_reports_provider_pins forwarding_reports_exact_provider ordinary_dependent_calls_check_exact_prototypes unified_vertical_path_runs_a_minimal_package
cargo test --manifest-path build/server/Cargo.toml --bin llmlang-server only_features
cargo check --manifest-path build/server/Cargo.toml --bin llmlang-server
cargo build --locked --manifest-path build/server/Cargo.toml --bin llmlang-server --features unified-conformance
python3 -B build/server/tests/capability_eligibility.py build/server/target/debug/llmlang-server
```

#### ADR-076 callable limits and verification contexts

The [unified rule codec](draft/src/library/record.rs) carries a present
list of [registered names](draft/src/library/capabilities.rs) including
the explicit empty list. [MCP change sets](draft/src/server/changes.rs)
sort authored names before hashing. Duplicate names, duplicate clauses,
unknown spellings, noncanonical stored order and historical encodings
of the rule fail admission. An unattached declaration has no executable
proof. The apply receipt keeps a derived direct summary for each proposed
unified implementation, with a context digest, feature names or null,
status and diagnostics. This projection stays outside function and version
identity. Unsupported bodies have incomplete summaries.

The [verification gate](draft/src/server/dependency_upgrade/effects.rs)
rederives typed source requirements for each restricted implementation,
selected public binding, local requirement and pinned package call.
An applicable allowlist checks the actual reachable set independently
of any other declaration. A shortest path identifies a forbidden feature.
For the synchronous Linux x86-64 scalar fragment, the checker replays
native lowering at that root, checks emitted calls against the exact
source edges, excludes additional runtime requirements and native imports,
and compiles the restricted library using the normal Rust backend.
The context commits to the textual registry, edition, root, contract,
selected providers and links, compiler identity, target and generated
source. The target build rechecks selected limits and records the resulting
contexts for expected-input replay.

The [boundary check](draft/src/server/dependency_upgrade/loans.rs)
resolves the caller, selected public and implementation signatures. It
requires exact callable kind, safety, parameter modes, result and entry
loans before invoking the applicable conformance proof. The separate
conditional transfer check still requires its approved frame and catalog.
No general subtyping rule for aliasing, moves or resource release follows
from equality of the typed boundaries.

The MCP tests under `only_features` cover rule identity and refusal,
an empty public limit with a wider retained requirement, a changed provider
introducing I64 behind an unchanged I32 interface, recovery, unsupported
machine selection and exact build receipt replay. The wire test checks
presence, storage order, historical refusal and round trips.

Unified [publication](draft/src/server/publication_storage.rs) writes
`function_features.pb` inside the staged package. This secondary SPG
index uses the deterministic Protobuf object codec and the existing
metadata size limit. It leaves the closed authoritative table set and
publication identities unchanged. The server reconstructs the index
from canonical data on import, restart, inspection and target build.
Missing indexes on older packages are reconstructible. If present, the
file must be regular and match the derivation byte for byte. The
[inspection query](draft/src/server/inspection.rs) accepts
`table = "function_features"` and an optional
`impl_hash:analysis_context_digest` key. A complete empty set and an
incomplete analysis have different representations.

The [selected graph](draft/src/server/publication.rs) records exact
owners, imports, selected functions and declarations, interface bindings,
proof requirements, lowered links and initialization order. It associates
direct summaries with the selected implementations and includes known
lifecycle requirements. The bound callback consumer contributes
`lang.indirect_call`. Each target's inventory excludes implementations
selected only for another target. The inventory reports known features
even when some classifications remain incomplete. The build receipt
binds the graph digest. Dependency checks bind direct analysis contexts
including specialized callback occurrences.

For a restricted scalar library the checker asks the selected Rust
compiler for its exact target configuration and checks architecture,
OS, byte order and word width. The checked ABI, compiler configuration,
available scalar names and empty hardware grant list enter the proof
context. The Linux x86-64 path was exercised. The macOS AArch64 branch
requires a matching host and remains untested on that host. Ordinary
userspace has no registered approval for raw MMIO, port I/O or interrupt
access. A hardware name in an allowlist cannot supply authorization.

The persistent index test changes a stored feature set and checks refusal
on inspection, build, import and restart. Restoration and import into a
fresh catalog recover identical bytes and publication identity. Separate
tests cover registry order, callback selection, approval refusal and stale
build receipt replay.

The optional [discovery filter](draft/src/server/parameter_discovery.rs)
accepts `runtime_profile = "auto"` with an exact target on a unified scope.
`only_features` is an optional additional upper bound, including the
empty set. Unfiltered discovery retains the original parameter query.
Filtered matches are public scalar bindings only. The checker validates
published indexes against the selected versions, resolves each root and
its package calls, enforces selected limits, checks body and refinement
evidence, and compiles that root. A callback consumer or an incomplete
direct summary cannot qualify. Each result exposes required names and
digests for the selected graph and verification context. Pagination also
binds the scope, filter and ordered results. This path rechecks candidates
on each page. It has no separate eligibility verdict cache.

The [MCP tests](draft/src/server/dependency_upgrade.rs) cover stale
revisions and cursors, profile refusal and a compatible provider upgrade
that changes the required features of both provider and caller. The
[HTTP test](draft/build/server/tests/capability_eligibility.py) checks
published discovery and exact build inputs. It mutates the on-disk
index, checks that a false postcondition disqualifies only its own
binding, and runs the selected executable with exit status 7.
The conformance build enables these unified HTTP cases. The production
server continues to enforce AG-3. The legacy import case omits
the sidecar and checks reconstructed bytes and version. A present stale
index, including a previous classifier context, is rejected.

The zero-argument Linux x86-64 hosted entry path checks the exact
`main` binding, selected initialization order and typed static images.
Its evidence includes `lang.static.package`, I64 and U64 requirements
from the body or initializer as applicable. The verifier projects the
entry body to I32 while retaining the authored ExitStatus identity.
The checker uses the normal native emitter and compiler. It checks
runtime requirements again on the combined emission unit. A different artifact kind, pinned heavy loop
or independent runtime cannot reuse this scalar profile. Known graph
features also include stackless and stackful callable declarations.
Recording such a requirement does not authorize its execution.

ADR-076 still lacks exhaustive operation classification, indirect-call
lowering evidence, recursive stack bounds, hardware grants, and general
state or domain limits. Compiling a selected root does not establish
exhaustive machine or runtime conformance. The independent Linux profile
still uses ordinary freestanding startup. ADR-032 leaves direct-entry
profiles open.

**Open prerequisite for structure and domain limits.** At
`fd7f66b0282b3f53c840b006ae8bd5002171f9e5`, the ordinary
[server](draft/src/server/lib.rs) runs the scalar gate above through
`dependency_upgrade::check_in` and repeats verification in `commit_workspace`.
[MCP `put_contract`](draft/src/server/changes.rs#L2973) authors function
contracts only. The [SPG graph](draft/src/library/graph.rs#L954) rejects
`only_features` on any other contract kind with `only_features requires an
admitted function boundary`.

The read-only review at that revision found no `only_features` clause in
74 tracked `contract_rules.dump` files searched for the literal name or
1,115 rules parsed from 30 tracked `contract_rules.json` files. The
[lifecycle](draft/build/server/tests/unified_lifecycle_repin_e2e.py#L135)
and [provider](draft/build/server/tests/unified_record_target_repin.py#L186)
repin tests construct function restrictions separately. This review read
both tests without running them.

To implement [ADR-076](draft/adr/076-target-profile-capability-bitset.md#the-only_features-contract),
preserve the typed structure or domain constraints through authoring and
resolve each governed operation independently at its declared boundary.
A type reference alone cannot identify which invariants, initialization
or cleanup apply. For acceptance, use maintained operations through MCP
authoring, verification, commit and target build. Show that each complete
closure satisfies every applicable allowlist while an unrelated operation
on the same type stays outside it. Reject a forbidden transitive or
implicit cleanup feature with its path. Fail strict admission for an
applicable rule with an unresolved root, unknown target, incomplete
summary or missing lowering or runtime evidence.

#### Static storage and cleanup

The [static emitter](draft/src/server/native_static.rs) takes the selected
owner order and reuses the admission reader to recover typed literal values.
Ordinary startup writes each private slot once before the runtime hook or
hosted main. An empty selection leaves startup unchanged. The earlier closed
ADR-062 profile had no initializer calls, run-time initialization errors
or automatic shutdown of static resources. Effectful runtime initializers,
independent shutdown registration and static resource cleanup would
require separate language decisions. `native_static_host_entry_image`
builds and calls an MCP-authored Linux C export. A separate test-only
`_entry` reads and mutates the generated literal image across two calls
without startup. ADR-032 leaves direct-entry profiles open. A production
direct-entry build and language expressions for reading or mutating
statics remain unverified.
`native_static_mcp_diamond_once_before_runtime` publishes four packages
and executes the resulting Linux artifact. A separate optimized probe
runs the same generated stores and reads each nested value at the first
runtime hook. It checks a shared provider only once, followed by the
two dependent packages and finally the application.

For the current unified edition the [production record emitter](draft/src/server/native_record.rs)
requires cleanup selection to agree with the declaration. Complete records
run the owner operation before parents and fields in declaration order.
Construction errors unwind the initialized prefix in reverse without
running the incomplete owner. The [execution fixture](draft/src/server/native_record/ordinary_cleanup_tests.rs)
uses instrumented operations at two optimization levels. It does not run
package startup or a separately registered process shutdown hook.

The [profile tests](draft/build/library/tests/unified_profile.rs) exercise
all 17 tables. The [server lifecycle tests](draft/src/server/publication.rs)
check exact nested structure membership and insertion-order independence.


## Selected manifest schema (020)

The experimental v1 projection uses canonical UTF-8 JSON with sorted object keys.
SHA-256 hashes the bytes prefixed by `llmlang-selected-publication/v1` and a NUL
byte. All collections are required and may be empty except where graph admission
requires members. A hash is 64 lowercase hexadecimal SHA-256 digits.

| Field | Type and key |
| --- | --- |
| `profile` | Nonempty string identifying the semantic profile. Production must verify the exact supported profile and edition. |
| `implementations`, `interfaces`, `constants`, `structures`, `static_variables` | Arrays of hashes keyed by the exact hash. |
| `bindings` | Records with `interface_hash: Hash`, `arch: String`, `os: String`, `impl_hash: Hash`. Key is interface hash, architecture and OS. The target scope must match at least one registered target, with an empty string acting as a wildcard. |
| `structure_bindings` | Records with `structure_name: String`, `target_abi_profile: {abi: String, version: u64}`, `type_hash: Hash`. Key is structure name and target ABI profile. Name and ABI are nonempty and contain no colons. ABI profile version is positive. Graph admission checks the selected exact layout and its declared ABI profile. |
| `imports` | Records with `library: String`, `type: ImportType`. Key is the exact pair. The type is one of `native_package`, `shared_library_only`, `shared_library_first`, `static_library_only`, or `static_library_first`. Resolution validates selected version pins separately. |
| `exports` | Records with `interface_hash: Hash` and `declaration: CExport`. Key is interface hash. The current declaration has required ABI and symbol strings and an optional typed C signature. It uses the existing native export validation. |
| `contract_requests` | Records with `contract_hash: Hash` and `user_request_texts: [String]`. Key is contract hash. Preserve each text exactly and encode the sorted set of its occurrences. |
| `roots` | Tagged records `{kind: "entry_point", impl_hash: Hash}`, `{kind: "structure_type", type_hash: Hash}`, `{kind: "structure_layout", layout_hash: Hash}`, `{kind: "constant", constant_hash: Hash}`, or `{kind: "contract_request", contract_hash: Hash}`, keyed by the full record. At most one entry selects a hash in `implementations`. Exact type and layout roots require graph membership. The explicit root roles persist the explicitly selected constants and contract requests: the closure validation recovers the explicit selection from these roots and never promotes a claimed member to a root. |

Order each keyed collection by canonical encoded key and collapse identical
records. Reject conflicting records with the same key. Sort digest sets and
request text sets by exact value. Project bindings, structure bindings and
exports without the enclosing version fields. Strip selected import versions
from the version projection after checking the import rows. Strict field
validation applies to the remaining tuples. Lifecycle dependencies derived
from selected definitions enter through the graph edges in the publication
inventory. Any future independent lifecycle role needs an explicit root schema
and corresponding graph admission.

## Identity dependencies (021)

These boundaries apply to the unified profile. The historical server and SPG hash
formulas remain part of their existing profiles. The table specifies inputs and
exclusions. Final wire framing and admission belong to the profile specification.

| Identity | Committed inputs | Examples of changes outside its preimage |
| --- | --- | --- |
| BodyHash | Canonical typed AST bytes and encoding version, including exact semantic references and ordered operations. A foreign declaration commits to its import slot, symbol and calling convention. | Source trivia, bound spelling, declared function target scope, external provider selection. |
| ImplHash | Exact function signature hash, BodyHash, provided contract hash and declared scope. The portable form omits both scope fields. The restricted form includes both independently. | Binding target changes when the function scope itself stays fixed, native artifact selection, proof runs. |
| Content Hash | Exact logical storage key and canonical row content in the row's storage domain. It checks row integrity independently of the transport codec. | Physical file location and transport compression. |
| VersionHash | The complete unversioned semantic publication selection across targets, including implementation and interface identities, binding tuples, import slot keys, exports, selected constants, structures and statics, request text sets, profile and independent roots. | Import version pins, unselected history, reviews, verification runs and mutable runtime values. |
| Contract-based caller proof | Exact caller body, signature, applicable contracts, retained interface and required contract, target-dependent premises, assumptions, verifier inputs and configuration. | Replacing a provider body when all premises of this proof remain unchanged. |
| Concrete provider or binding proof | Exact selected implementation, provided contract, required public contract, affected dependency facts, target and ABI, assumptions and verifier configuration. | Unused metadata or unrelated verification attempts. |

Compute the body and implementation identities before selecting publication members.
Compute VersionHash before stamping the version foreign keys. Check all affected
obligations on the frozen candidate. An unchanged modular proof alone gives no
authority to publish a replacement. Check direct implementation pins exactly.

```mermaid
flowchart LR
    A["Canonical semantic AST"] --> B["BodyHash"]
    B --> I["ImplHash with signature, contract and scope"]
    I --> M["Unversioned selected manifest"]
    M --> V["VersionHash"]
    V --> F["Stamped rows and explicit import pins"]
    R["Retained requirements and caller premises"] --> C["Modular caller proof"]
    R --> P["Provider and binding checks"]
    F --> P
    D["Target, ABI, tools and assumptions"] --> P
    C --> E["Admission of this candidate"]
    P --> E
    E --> L["Atomic installation at the live package path"]
    F --> T["Exact build inputs"]
```

The caller proof depends on its own premises. A new provider must discharge
the required contract before admission. No stored proof changes the input
of its own obligation.

## Exact publication resolution (022)

Use current same-profile inputs or an applicable release case under the
[support rule](#release-and-development-scope). One package name has one
live directory across all clients and targets. Reject conflicting canonical
selections claiming one VersionHash. Compare the complete stored programs
when deciding idempotence and recovering an interrupted directory exchange.
Preserve open drafts and invalidate their authority to replace a retired base.
The transaction covers one package name. Upgrade a chain provider first.
A caller pinned to a superseded version remains unavailable until its pins
are updated. The current MCP API offers no atomic multi-package operation.

- Resolve each package import against the active provider and check its version,
  profile and visibility. Reject incompatible or conflicting selections.
- Freeze one catalog view for each operation. Validate affected callers across
  supported bindings. A build follows the selected target's reached slots.
- For exact replay compare the root name, version and import map, every reached
  edge's importer, library, selected version and import map, and all selected
  native resolutions. `build_package` returns `build_inputs` with these values,
  selected interface and implementation bindings, language edition and registry,
  effective target and options, compiler version and generated source SHA-256.
  Pass the object back as `expected_build_inputs` to check all fields together.
  Keep the compiler installation, linker and target environment fixed.
  An isolated replay requires restoring the actual inputs, including dependencies.
  Receipt data cannot recover retired package contents.
- An import replacement supplies the expected current version and import map.
  A stale workspace cannot publish even when the new version is unchanged.
  A proof-history change alone does not change a build input.

### Replacement controls

Use the same fixture in 064–067 and 070–073. A imports B at V. B imports
C at X. Change only that pin to Y and preserve B's VersionHash V. Record
both paths, their versions, the changed pin and affected verification inputs.

| Candidate or operation | Required result |
| --- | --- |
| Coherent B and C replacements with compatible signatures and discharged obligations | Validate the affected closure on one frozen view. Switch atomically and issue receipts for the new inputs. |
| A second path still requires C at X | Report both paths and their pins. Preserve the active state. |
| The new provider changes the pinned prototype or leaves a required proof open | Reject publication even if B still matches V. |
| A competing writer changes a verified input before commit | Reject the stale commit. Preserve the winner and discard staged state. |
| Restart after failure or success | Expose exactly the last committed selection. Never restore retired contents from a receipt. |
| Replay on an isolated server | Restore the original closure and compare receipts. Removing any required input must make replay fail. |

Exercise commit and import, including interrupted writes. Check the catalog,
indexes, caches, closed workspaces and live directory after recovery. Keep
unpublished author edits isolated. Record target, profile, revisions,
commands, observed failures and receipts in the corresponding task rows.

## Approved static declaration identity (AG-1, O-6)

The owner approved this rule on 2026-12-25 at 22:58 MSK. Logical identity is the owning package and local name. Encode the T-5 key as the UTF-8 string of CanonicalJSON([package,name]). The logical Protobuf row contains exactly `name`, `struct_impl_hash` and `canonical_initializer`. Its immutable revision is the generic record ContentHash, SHA-256 of ASCII `llmlang-spg-content/v1`, a zero byte and CanonicalJSON({"key":key,"content":row}). The key in that object is a string. The physical dump and index use the canonical JSON string [package,name,ContentHash] to retain revisions. Check the key, row and frame/index digest on read and compare canonical content on reuse. Neither the physical suffix nor any hash of this row enters its own preimage.

Each selected package version chooses one revision per declared local name. SelectedManifest commits to objects with `name` and `content_hash` sorted by name. Reject duplicate names, foreign owners, missing revisions and mismatches. Language version and registry context remain separate manifest and action or proof inputs. Neither they nor VersionHash nor runtime values enter declaration identity. Preserve historical codecs and archives without restamping. Reject obsolete experimental encodings on unified admission.

An initializer change from 0 to 1 changes ContentHash and VersionHash and rebuilds startup initialization while preserving unchanged function ImplHash. Recheck proofs that consume the initial value against the selected ContentHash. Unrelated proofs and proofs using only type or invariant facts may replay when all exact consumed premises and other proof inputs still match. A VersionHash change alone does not invalidate them.

Conformance and adoption review remain open.

### AG-1 / AG-2 focused evidence for ADR-062 private startup

The unified conformance path checks closed record literals, including explicit
parents and repeated nested fields. Each contracted copyable occurrence has
its own root declaration, component path, postorder ordinal, selected revision,
contract, rule and concrete state. Cold admission evaluates the invariant.
Verification checks the corresponding scalar construction obligations. Changing
the leaf initializer from 0 to 1 invalidates all three consuming checks and
preserves the function ImplHash. A locally rechecksummed receipt with the wrong
parent path misses independently and is repaired on verification.

For Linux x86-64, the selected closure derives private natural layouts from
exact pins. The target-specific startup inventory commits to owner publication
inputs, dependency edges, ordered revisions, literals, invariant projections
and layouts. A shared leaf is emitted once. The generated Rust checks each
record's size, alignment and offsets at compile time. Changing the serial
field from U32 to U64 moves its offset from 4 to 8 and the record size from
8 to 16. Repinning the left provider changes startup evidence and generated
source even when the importing VersionHash remains unchanged. The declaration
hash excludes these target facts and mutable runtime contents.

Run from `draft/build/server` with `cargo build --locked --features unified-conformance --bin llmlang-server`
and `PYTHONPATH=.:tests python tests/unified_static_selection_e2e.py target/debug/llmlang-server --evidence /tmp/static-evidence.json`.
The HTTP MCP test compares File and SQLite publication, clean Git import,
daemon restart and exact build replay. It rejects stale edits and build
inputs, mismatched geometry, an absent provider, invalid inner and outer
invariants, malformed literals, duplicate names and missing or damaged
storage, index and selection data. The server tests also exercise omitted
and reordered roots, a self-edge and a two-owner initialization cycle.

| Startup order | Selected VersionHash | Selected counter ContentHash |
| --- | --- | --- |
| static_leaf | `ec608fe2473031dbc7ce68ee32aece96fdacc9caf0a315e60a15c6e0ae710de4` | `6de45c79cb0e58756486d64ee692b787f8af5e615ef94ec1b800f607fd489d68` |
| static_left | `e40a2030c3566db9fb79877ead40e8b6fc63373605bfb415506b4d308b0c18a2` | `b53142b2b2c08b648f418e74f92875719ec32bfc0b582fd660580a669f849d0f` |
| static_right | `e2ee7a52a10fcd750c7c178963332b54805a51b6133e1a0cfaf4e381885f4baf` | `398ca59f3a7d266da5e62a97801b1c6c5af39b0274411f5164bac7e511f85239` |
| static_root | `7b0103d00299f471572134d9c9ab3691d796ad78e77247d78269e5e1455461e1` | `c32002fc0958af4b2d9b8cfa19476f19ccd300e886ced86dade8b39f257de91c` |

Startup digest `5498798069c8bd2b44071f3514fe2d642094bdd47652d457def9803a7de40b1b`.
Generated O0 source SHA-256 `35f915c0c3a4c19a567ff69f12b2510456467ae18022987acf49e9b53847ae01`.
The focused run used rustc 1.85.1 and Z3 4.13.3. Native Linux O0 and O3
executables exit 17. A separate controlled first-hook test checks the actual
emitted private slots at both levels. Native observations remain unchecked.
No source-level static access, mutation, borrowing, synchronization, call or
failure in an initializer, resource shutdown, foreign ABI authority or new
public binding is established. Broader adoption review remains open.

### AG-1 / AG-2 follow-up on relay selection and interrupted startup publication

A package can forward a call without declaring storage. The selected startup
inventory now includes these owners and checks each resolved dependency
receipt against the import pin and the selected provider's complete publication
inputs. Re-derive the edges from these receipts and require exact equality with
the graph used to order startup. Compare each reached owner's complete static
table keys with the traversal result before accepting even an empty schedule.
The schedule tests remove one slot, remove all slots, reorder them and inject
both self and two-package cycles.

The HTTP MCP case in `draft/build/server/tests/unified_static_recovery_e2e.py`
constructs a three-owner chain. The leaf publishes two identical explicit
`Pair` values under separate names. Each pair contains two nested records with
their own parent and field invariants. Its outer rule compares the nested
values and checks the ordering of signed and unsigned 64-bit fields. On both
stores the tests compare independently computed logical ContentHashes with
the selected manifest and check all 14 occurrence-specific construction
results. The warm state count is 19. Editing one initializer drops reuse to
12. Changing only the provider function restores reuse to 19 while changing
the relay's import selection. The relay and root VersionHashes stay fixed.
The test also damages the live provider dump and index separately, checks
verification, commit and build refusal, then restores the files.

For reproduction, build the same locked unified-conformance server as above.
Use the test executable printed by
`cargo test --locked --features unified-conformance --lib --no-run` as
`$UNIT`. Run `PYTHONPATH=.:tests python tests/unified_static_recovery_e2e.py target/debug/llmlang-server "$UNIT" --evidence /tmp/static-recovery.json`
from `draft/build/server`. Only the injected journal and switch exits use the
test executable. Reopen through the ordinary conformance daemon and check
the selected revision, exact two live keys, proof results and journal removal.
Clean Git restore and Linux O0/O3 execution are independent of these injected
exits. Native exit 17 and controlled first-hook reads of I64 minimum and U64
maximum remain unchecked observations.

The supported literal vocabulary stays within ADR-062. Its leaf restriction
excludes even unit enum variants. ADR-068 explicitly excludes fixed scalar
arrays from static initialization despite their staged declaration geometry.
Both refusal paths have MCP controls. No new array notation, enum encoding,
storage access, synchronization, initializer execution or shutdown policy is
assumed.

| HTTP MCP selection | Leaf VersionHash | Startup digest |
| --- | --- | --- |
| Original | `c1e5214968e99919f20ff5be124414b3632e7aed3a0bd9c5a97b3277a9b4c17a` | `ba01162e21704822c041c5700e8a077995274ca6b32901145a6c4004e613d216` |
| Initializer edit | `b0cd51eaa772177025fcb295b454c0431b6e1b73eaef609631b512901241757b` | `ecc3765231a62f07e7eace5734df6a303e4a21bdd26ab0b48e042af99e37e0ef` |
| Provider function edit | `c6928c1ae46724863748efde201b4bd254d2ca97816a0bd77f3c49587430475a` | `9a2a18faa9fb2562a8fddd5128e51f8d1d231ba26d450e08fef351dd25676ca4` |

The counter ContentHash moved from `6dbeb0bf7d9a59b4f383502a15c7d6a70cd8121e0d1239b1f2e92a80d6d20f76`
to `e0def0f4cfb9ac6c1e5a1ddd770a1c5c955e077d7fc9cf2a459bed8f6d1c88dd`.
The spare stayed at `095da8a76e9aeb2b5b9f6949225a6cbd15bd8f3724027f6562b20e249b4de51d`.
The relay stayed at `c53e0aa410d445ce73e87eb50fec32cdfdb20f8868495c7ac672944c2b861c62`
and the root at `acf5f064f77b44789ac2c432b6120ea129ce542d3b79c22c5b0be17e80e251df`.
All eight interruption cases restored the original selection after the journal
write and the edited selection after the switch, according to the exit point.

### U027 and U150 reversible foreign declarations

In the unified conformance profile, `put_function.canonical_body` accepts
the printed declaration as well as the structured ADR-073 object. For
example, `extern "C" from "System" using shared_library_only symbol "write";`
selects exactly the shared-only System import. Both forms resolve the
same package-local pair. Source accepts trivia. Stored text must match
the printer exactly. Only C is supported. The wire schema is unchanged.

The [HTTP MCP test](draft/build/server/tests/unified_foreign_text_e2e.py)
scans the product roots, checks the ten selected V17 `darwin_io` bindings
and authors an independent unified publication using the approved shared
System selection. It retains the ten named signatures, all nine contract
rules, the exact contracts and the aarch64 macOS scopes. It reconstructs
each uncompressed Protobuf record independently. Tag 8 contains version 1
and the UTF-8 text. No second AST is present. The signature pin resolves
to the original named prototype. Semantic projection restores the encoding
version, library, type, symbol and explicit `callingConvention`. The two
`fcntl` rows share a BodyHash and require separate signatures and ImplHashes.
Swapping their bindings fails.

Structured File authoring and named SQLite authoring both produced
VersionHash `a50c47e0ec439cd4316583d61b0d3d7ac473b45a19b1b24be834fc3d32ee722c`
and FUNCTIONS dump SHA-256
`569855527d760f2e28caf4602b00b2cdcc03e88dfe45f26949b319cd1ff56a32`.
Both independent Git restores checked exact dumps and indexes, reconstructed
ASTs, hashes and bindings after restart. Removing signatures, imports or
bindings blocks import. Wire controls reject absent or unknown conventions,
noncanonical text, extra metadata, dual body encodings and forged hash
columns. Historical function record byte vectors remain unchanged.

From `draft/build/server` build the locked `llmlang-server` binary with
`--features unified-conformance`. Run
`PYTHONPATH=.:tests python tests/unified_foreign_text_e2e.py target/debug/llmlang-server --evidence /tmp/foreign-evidence.json`
for the per-row pins and
`PYTHONPATH=.:tests python tests/unified_named_pointer_e2e.py target/debug/llmlang-server`
for the Linux x86-64 archive and shared-library callback signatures.
The latter compares both authoring forms and rejects missing callback pins
before running both clean restores at O0 and O3. Foreign assumptions remain
ASSUMED and native observations unchecked. The Darwin checks are declaration
and storage evidence only. No shipped selection, ABI, ownership policy or
cross-catalog presentation rule changed. Broader U150 remains open.

### U150 selected executable text replay

At `4149f852b97d361f3652579381ea5547b3459604` the six wave 6 unified
publications contain 132 named executable rows. The other 602 labeled rows
retain their separate selections. The active inventory is independent of
the historical equivalence classifications in `tools/check_unified_coverage.py`.

| Publication | Rows | Top-level bodies |
| --- | ---: | --- |
| linux-framing/builtin | 4 | 4 statement bodies |
| linux-framing/syscalls | 9 | 9 statement bodies |
| linux-framing/stdlib | 25 | 7 statement bodies, 18 File, text, C string, decimal and vector bodies |
| bootstrap_scalar_stdio | 4 | 4 stdio forwards |
| bootstrap_spg_framing | 55 | 10 statement bodies, 41 checked byte programs, 2 scoped File buffers, 2 stream dispatches |
| bootstrap_rust_compiller | 35 | 32 statement bodies, run frame, compiler launcher and project helper |

Across these 27 top-level forms, counting each nested node kind once per
body gives overlapping counts of 45 with `if`, 27 with `while`, 18 with
`match`, 9 with `break`, 6 with `continue`, 7 with `integer_conversion`,
2 with `sign_extend_i32`, one with `record_literal` and one with
`field_access`. There is no selected callback body in these six roots.
The separate callback checks above still apply.

The original reauthoring failure was the loop at ImplHash prefix
`2c724c22`. The printer emits the exact writer and required contract in
a direct call. The authoring path previously required the qualified
`stdlib::io::write` spelling. Both spellings now require the existing
same-package Linux writer selection and preserve the exact loop. Storage
still accepts only canonical pinned text. Missing or changed writer and
contract literals fail at the same workspace revision. A missing writer
binding fails even with both correct literals.

The server test removes each subject from FUNCTIONS before replaying its
text with extra trivia. It compares the full freshly staged row, including
semantic AST, signature pin, names, references and identities. The stdlib
wire test exercises all 25 named records, rejects unknown or absent text
versions, forged hash columns and noncanonical trivia, and rejects 22
reference removals across five metadata fields. No shipped rows changed.

From `draft/build/server` use the unified-conformance binary and run

```sh
cargo test --locked --features unified-conformance --lib active_named_reauthor -- --ignored
cargo test --locked --manifest-path ../library/Cargo.toml --lib -- file_write_all named_function_text:: record::unified_function_wire_tests historical_function_records_keep_their_exact_bytes
PYTHONPATH=.:tests python3 -B tests/unified_active_named_e2e.py target/debug/llmlang-server
```

The MCP test checks the VersionHash and each import pin separately,
independently decodes the LZ4 and named Protobuf records, and computes
canonical sorted UTF-8 JSON identity bytes and signature, BodyHash and
ImplHash digests from the restored tables. It compares those identities
against the wire columns and the results of ordinary `put_function`
operations with added comments and whitespace. The two stores also
compare digests of the complete inspected function tables.

The Linux x86-64 framing builds at O0 (File) and O3 (SQLite) both produced
generated-source SHA-256
`8278b226b966530446cec224dc4939a9ae2312e229fe69c21c727cbc9fe7bcdc`.
Each passed 8 valid streams, 20 malformed streams and a failed directory
read. These native observations remain unchecked. This evidence covers
only the selected wave 6 forms. Independent same-identity presentation
conflicts and U150 coverage beyond these forms remain open.

All 132 reauthoring operations matched per store. Both clean restores
produced the following SHA-256 digests of the sorted compact JSON
FUNCTIONS inspector tables. These diagnostic digests are separate from
the language identities.

| Root | Table digest |
| --- | --- |
| builtin | `5b98464aa2801b10804385c9f2281ddde1297ad068d9a4946ab7c984c98886d9` |
| syscalls | `a8914ead5fa5cf68e86b9ca2dc293aa5d675b802fb9c970b2d092cb9b3527139` |
| stdlib | `5203d3452a3ad2ce4a095fcece680c329af82dcafe8c50d99d2533a71bf23497` |
| bootstrap_scalar_stdio | `7b1fdadb19f6d06b0be04253da5be69b595e18d26ff258d0db7cc0fdadb2ef8f` |
| bootstrap_spg_framing | `aa993450c68ff777b915e5d7637091b5983d938322cfa81e237dab511ae1ef86` |
| bootstrap_rust_compiller | `482598e9974222db4beae5dddb15c16e29fc3aac4aaa1002b8e355232208ad55` |

### U150 companion selections from wave 7

The isolated replay combines `1f4e8e6a63d514c577a2bc2a08ff4d2d73b18db9`
and [wave 7](draft/reports/implementation-073-075-integration-wave7.md)
at `8c6308eaa9851a40cb1585e4009c3d8e47af155a`. The two readers coexist.
Named foreign declarations still reject alternate metadata before hosted
operation dispatch. The [inventory](draft/build/server/tests/fixtures/active_named_profiles.json)
pins the 22 additional selections by path, exact VersionHash, dependency
map, stored and bound row counts and SHA-256 of each FUNCTIONS dump.

| Separate catalog | Roots | Named rows | With bindings | Coverage |
| --- | ---: | ---: | ---: | --- |
| Linux core | 2 | 53 | 50 | libc 9, stdlib 44 |
| Numerical | 1 | 121 | 113 | libm including the 8 internal rows |
| Linux examples | 8 | 56 | 55 | stdlib 43, balance and calculator providers 4 each, entries 0001, 0002, 0003, 0009 and 0010 |
| Linux syscall example dependencies | 6 | 24 | 24 | operations 8, entry flow 7, pipe 5, layout 2, arity and bounded libc 1 each |
| Darwin | 2 | 31 | 31 | 21 portable bodies, 10 C declarations |
| Hosted test fixtures | 3 | 18 | 18 | builtin 13, waits 4, atomic publication 1 |

Bound counts are distinct ImplHashes in each publication's binding table,
before target precedence. Private rows, alternatives and repeated hashes
are retained. The two Linux catalogs that depend on framing's builtin
and syscalls import those exact pins without counting them twice.
The 285 added product rows bring the 25 unified product selections to
417 rows. The 18 hosted fixture rows are separate. The 303 additional
records contain 293 executable bodies and 10 declarations, all stored as
named text with no AST arm. There are 239 distinct ImplHashes here,
25 shared with the earlier 132. Across both batches the 435 occurrences
have 346 distinct ImplHashes. The 17 independently labeled selections
retain 602 rows. Historical comparison fixtures, the five unsupported
full syscall example entries and the 13 conditional libm hardware rows
are outside this named replay. No Darwin executable was run.

The three stdlib selections include 14 callable sequence-provider rows
across five distinct implementations. The hosted fixtures exercise
explicit bindings and the existing completion, cancellation and atomic
protocol. The primitive boundaries remain assumed. The waits archive
has no stored runs. Atomic publication retains conditional evidence.
The Darwin declarations have no obligations. Core and example evidence
includes conditional records. All 388 libm obligations have a latest
stored VERIFIED result among 1,144 VERIFIED and 375 UNKNOWN records.
The test checks the recorded publication bytes and outcomes without
retrying numerical verification. Restoration and reauthoring give no
new solver, runtime or hardware authority.

Run from `draft/build/server` with the locked unified-conformance binary.

```sh
cargo test --locked --features unified-conformance --lib named_reauthor -- --ignored
cargo test --locked --manifest-path ../library/Cargo.toml --lib profile_named_wire -- --ignored
PYTHONPATH=.:tests python3 -B tests/unified_profile_named_e2e.py target/debug/llmlang-server
```

The two clean Git restores each reproduced all 303 signature, BodyHash
and ImplHash projections from the named Protobuf records. Reauthoring
through MCP with extra trivia returned the expected identities. Both
stores produced the same SHA-256 of the compact, sorted JSON object
mapping package names to inspected FUNCTIONS tables within each group.
These are test digests only.

| Group | SHA-256 |
| --- | --- |
| darwin | `c373c8656eeb662bf221b1971386d412350e25eff15da5dddfd5610d64a50d88` |
| hosted_typed | `872efc5b05fa420c591ea53d95bdad44fc751374c41ac8adb0d5cc54370c84c6` |
| linux-core | `f5aa9223efbfa84b9eb4c6eb635f0f381b1ce17aa3f7fe9b372a08a4089b5999` |
| linux-examples | `8a62eb89fe062d2a5fb1e7f7d42c5c8efec13d5c94677e193fc37b041b0485d2` |
| linux-syscall-examples | `abbab50a9df417e0ee6cdd11aaf7a6dea5551d5579d7db81de28a45010aac84a` |
| numerical | `4180d9ee958c4a83097c7eb9b77bbd2f4b15ccd5ae2ed547eb070ff4cb6092e7` |

The mutation test rejected 303 unsupported versions, 303 forged ImplHashes,
42 dropped package references, 42 changed required contracts, 75 dropped
scalar references and 14 missing callback signatures. The native Linux
checks ran waits and Hello at O0 on File and O3 on SQLite. All four
observations remain unchecked. This does not decide independent
same-identity text presentation or add new executable forms.

The fresh-row test removed each subject before staging its source with
extra trivia. All 435 rows matched in full, including names and reference
metadata. The initial profile test overflowed the default test thread
stack. The final test uses the MCP worker size of 16 MiB and passes both
batches without an environment override. No further production codec gap
was observed. The same-identity presentation decision remains open.

### U150 reconciliation of all wave 7 selections

The [catalog audit and plan assessment](draft/reports/implementation-074-named-catalog.md)
and [per-selection identities](draft/reports/implementation-074-named-catalog.json)
separate 602 labeled occurrences from 417 unified product occurrences.
The 1,019 rows represent 930 distinct ImplHashes. The 44 shared IDs have
byte-identical named records across their selections. No AST-only
FUNCTIONS record occurs among the 25 unified product selections.

The additional completion_work fixture takes the separate named fixture
count from 18 to 23. All 440 named occurrences across products and
fixtures now have fresh staging and ordinary clean-store replay evidence.
The five labeled syscall entry proposals still fail on both stores.
U005, U008, U009, U011, U012, U014, U026 and U150 remain partial at
language scope. Independent presentation choice remains open.

### U005, U008, U009 and U012 local syscall projection

The [five-proposal replay](draft/reports/implementation-074-syscall-projection.md)
isolates ordered startup guards, signed literal repeats and eight exact
scalar calls with a retained non-scalar requirement. All five complete
application changes still fail before typed body admission on both stores.
The temporary local probes leave the selected products, foreign authority
and independent presentation decision unchanged.

### U005, U008, U009 and U012 syscall source boundaries

The [follow-up replay](draft/reports/implementation-074-syscall-shapes.md)
checks the 8192-byte type before bounded expansion, both ordered pathname
conversions, C-string bytes and the first unqualified unsafe operations.
The existing scalar proof limit and foreign authority gates remain in
force. No complete application acquired a unified typed body.

### U011 and U014 named codec replay across Linux architectures

The [cross-host check](draft/reports/implementation-074-named-cross.md)
and [receipt](draft/reports/implementation-074-named-cross.json) compare
all 440 named occurrences between Linux x86_64 and a Linux AArch64
build under QEMU. All canonical AST bytes and named records agree.
Each host rejected 1,999 wire mutations. Fifteen selected scalar helpers
also passed trivia normalization and strict stored spelling checks.
The 213 unscoped product rows have 169 distinct ImplHashes. These
observations cover the selected codec. Native portability, general
normalization and independent presentation policy remain separate.

### U035 and U009 wave 9 product dependency replay

[Isolated wave 9 evidence](draft/reports/implementation-074-wave9-dependencies.md)
matches 534 stored occurrences across 37 selections on File and SQLite
with the prior graph fix applied. The retained 417 product rows plus
117 additions exclude 23 earlier fixtures. Of 380 imported triples,
227 have stored call obligations and 153 use separate checks. Preserve
the distinction between fresh compatibility, conditional premises,
178 absent historical call runs and pending process cases. This replay
does not expand admission or native authority.

### Wave 9 named recovery (144, 150)

This remediation uses the product files at
`592e70e697c42d737c25815aaab7ce29c4d7c653`.
It is separate from the [independent review](https://github.com/aivibeflow/LLMLang/blob/9723659c0eef16dc0aa71238f55164396c9fe933/review/1069-wave9-semantic-592e70e.md)
of that input. The [catalog checker](tools/check_unified_coverage.py)
counts stored rows once per directory. An ImplHash can occur in several
selections with different dependency pins. The [new test](draft/build/server/tests/unified_wave9_named_e2e.py)
joins the [wave 9 inventory](draft/reports/implementation-073-075-integration-wave9.json)
to the original six bootstrap selections, the earlier profile roster and
the [12 added selections](draft/build/server/tests/fixtures/wave9_named_profiles.json).
It checks the directory set and counts against the compressed records.

| Product selections | Directories | Stored bodies | Foreign declarations | Distinct ImplHashes |
| --- | ---: | ---: | ---: | ---: |
| Earlier named replay, excluding 18 hosted fixture rows | 25 | 407 | 10 | 328 |
| Descriptor providers and consumers plus child and stream frames | 12 | 117 | 0 | 92 |
| Combined | 37 | 524 | 10 | 350 |

Within the 117, 25 occurrences repeat an identity. Of the 92 distinct
identities, 70 also occur in the earlier product set and 22 extend it.
The combined set has 340 distinct executable identities and ten foreign
declarations. Independent labeled packages still contribute 602 rows in
17 directories. The 92 retired implementations (55 framing, four stdio
and 33 compiler) stay excluded. Their active replacements total 94 with
two additional compiler helpers. Historical comparisons remain 679 of
684 executable rows, five framing refusals and ten separate declarations.
The strict historical completeness check still fails on those five.

The added bootstrap group uses its own 25-row stdlib and four stdio
functions. The application graph uses a different 43-row stdlib, five
entries, 14 libc and 14 syscall functions. Both select the same syscall
provider, counted once. The third graph binds the five child and seven
stream helpers to syscall_example_ops. Providers already covered by
earlier replays do not enlarge the roster. Each graph starts cold on
File and SQLite with fresh Git clones. The test checks publication pins,
compares raw tables across daemon restart, independently decodes archived
text, recomputes signature, BodyHash and ImplHash from the inspected
prototype and semantic projection, and resubmits the source with trivia.
The [server test](draft/src/server/changes.rs) also removes each original
row before reauthoring and compares the entire reconstructed row, so
immutable reuse cannot hide a changed spelling or reference. All three
fresh-row suites passed (132 + 303 + 117, including 18 hosted fixtures).

The [wire tests](draft/src/library/record.rs) mutate the decoded
Protobuf envelopes, leaving the package archive seals out of the
negative control. All 117 additional and 303 earlier profile rows reject
unsupported versions, stale BodyHash or ImplHash and trailing whitespace
in stored text. Among the 117, the test removes required references
from 45 package-call rows and changes their required contracts separately.
It also drops scalar references on 14 rows, callback signatures on four,
adapter references on 14 and clone traps on two. These categories overlap.
The initial count check omitted four callable signatures. Direct inspection
of field 7 in CanonicalFunctionText confirmed all four in the application
stdlib. The corrected count passed without changing codec behavior.

File and SQLite agreed after restart. Every import reported unchecked.
These SHA-256 values cover the test's sorted compact JSON of inspected
FUNCTIONS grouped by subject directory. They are test observations only.

| Graph | Rows | SHA-256 |
| --- | ---: | --- |
| bootstrap | 29 | `d312d13cc82f30a9f78a83444fd68321ce75fc1db4d6c5c86336575d7c32c282` |
| applications | 76 | `d9048fda0a48ae2e110fdf7258ce3281f7043b3551a3771cc68c773d86cdb421` |
| frames | 12 | `26e0a61344ca656b909709504cb45b0b31269e1a947c0622afdec1828ef59334` |

Reproduce from the repository root with the normal server prerequisites.

```sh
python3 tools/check_unified_coverage.py
python3 -m unittest discover -s tools -p test_check_unified_coverage.py
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib named_wire -- --include-ignored
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib named_reauthor -- --include-ignored
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 draft/build/server/tests/unified_wave9_named_e2e.py draft/build/server/target/debug/llmlang-server
```

This is selected-profile recovery evidence. No proof is admitted by
reading a VERIFIED field. Foreign assumptions, native execution,
independent presentation conflicts, general frontend support and
production adoption retain their existing gates. No full compiler
matrix or broad solver retry of historical libm runs is part of this check.

### Wave 9 printing and name preservation (150)

The [product corpus test](draft/src/server/named_print_tests.rs) starts
from the 37 [wave 9 selections](draft/reports/implementation-073-075-integration-wave9.json)
at `c7e633f4fafaf1d0dff49b5f40cb55c74e5f086b`. It counts 534 stored
occurrences (524 executable and ten foreign) with 350 distinct ImplHashes.
It includes all 117 additions above and excludes the 18 hosted fixture
rows. Each input keeps its own package context and exact references.
All 534 rows matched on both passes (1,068 fresh insertions). All 25
selected server tests passed, including the earlier reauthoring suites.

For each row, the test reprints the typed signature and compares it to
the stored prototype including parameter names. It changes spacing using
the stored token tree, adds a comment containing operation names, CRLF
and a tab, and checks the resulting token stream. It removes the original
function before authoring, then removes the generated row and feeds the
printer's output back through the same production path. Each pass checks
the complete reconstructed row, including canonical named text, signature,
references, target scope, semantic tree, BodyHash and ImplHash. This
tests the names available in Git. Earlier author inputs that were never
stored cannot be inferred from normalized binding IDs.

The [authoring dispatcher](draft/src/server/changes.rs) previously
selected special handlers by substring. On the input revision, adding
`/* calculator_ops write_all */` to a valid scalar body produced a
numeric entry error. A comment mentioning `total_scalar` produced an
unsupported arithmetic error. The dispatcher now examines identifiers
outside comments and literals and distinguishes the relevant arithmetic
calls and numeric entry paths from local names. The selected handler
still validates the original syntax, typed signature and required pins.

The [MCP regression](draft/build/server/tests/unified_named_print_e2e.py)
compares fresh canonical and reformatted submissions on File and SQLite.
The inner shadowed binding has ID 3 and the outer binding retains ID 2
after the branch. Resubmission can advance the workspace revision while
retaining the same immutable row. Reusing the idempotency key replays
that revision. A changed binding or literal changes the semantic hash.
A parameter rename keeps the body projection but changes the signature
and implementation. The test checks byte literal contents including
comment delimiters, zero and 0xff, and rejects an escaped local,
unsupported hexadecimal syntax, malformed text and wrong operation
forms without advancing the revision.

All four HTTP shadowing runs returned the same FUNCTIONS dump bytes
and the following identities. The separate [foreign replay](draft/build/server/tests/unified_foreign_text_e2e.py)
matched the ten stored declarations and rejected the 15 mutation cases
on each store. The [local identity controls](draft/build/server/tests/unified_local_identity_e2e.py)
kept independently chosen spellings in their own publications.

| Shadowing fixture | SHA-256 |
| --- | --- |
| BodyHash | `c256de0b085e758ec708957a6829a35462659293eb75d5d9238d358aab72e96a` |
| ImplHash | `75af6be80ba9074e075226c6e73951efb1eee64aa036cb6a5107351cd6ef67b7` |
| VersionHash | `19cae9b0cde096b9ce3e0bf9703d47b2aec52ef28b3328932e719b4a02994f62` |

Both strict wire tests from the preceding section passed again for
the 303 and 117 profile occurrences. Their mutation counts remain
separate from the full product printing check.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib named_wire -- --include-ignored
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib 'changes::' -- --include-ignored --test-threads=3
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
for test in unified_named_print_e2e unified_local_identity_e2e unified_foreign_text_e2e
do
    python3 "draft/build/server/tests/$test.py" draft/build/server/target/debug/llmlang-server || exit 1
done
```

The corpus runs through server authoring functions. The HTTP checks
exercise the specific regression, local identity controls and foreign
declarations. No new package format, independent presentation conflict
policy, native Darwin execution, broad solver campaign, general grammar
admission or final candidate signoff follows from this replay.

### Wave 9 labeled source replay (144, 150)

At `d95bcdf89cc236b0d514d6d7930e178df2f278ae`, the 17 independently
selected labeled snapshots contain 602 distinct implementation keys.
Of 580 bound implementations, 570 have executable source and ten are
Darwin foreign objects. Selected callers reach another 19 private bodies.
Three stored syscall tails (58, 15 followed by trap, and 335) have no
selected binding or reachable caller. This gives 589 reachable bodies and
592 stored bodies. The 92 retired rows are outside these counts. Their
94 replacements are already in the separate 534 unified occurrences.

The [roster](draft/build/server/tests/labeled_named_roster.py) reads each
selected version and follows recorded call obligations. It joins the
[historical comparison](draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
by package and old implementation. All 592 executable rows have a
comparison BodyHash. The five refusals among 684 historical executables
are retired framing cases. Historical comparison, labeled source identity
and current dependency-bound identity answer separate questions.

For the current comparison the roster uses selected aliases and compatible
targets, including explicitly scoped versions of old portable functions.
It uses the composed numerical pin map, private calculator operations,
balance helpers and exact private libc prototypes where appropriate.
The generated JSON retains every labeled source or declaration, signature,
contract, scope, aliases, selection, snapshot and dependencies. It lists
every candidate path, import, version, signature, contract, scope, names,
BodyHash and ImplHash. Repeated paths for one old body count once in this table.

| Labeled source | Exact current row | Different implementation | Refused in current context | No selected counterpart | Declaration |
| --- | ---: | ---: | ---: | ---: | ---: |
| Examples including private helpers | 8 | 0 | 5 | 5 | 0 |
| builtin | 4 | 0 | 0 | 0 | 0 |
| darwin_io | 0 | 0 | 0 | 0 | 10 |
| libc | 4 | 0 | 10 | 9 | 0 |
| libm | 65 | 0 | 56 | 13 | 0 |
| linux_net | 0 | 0 | 2 | 0 | 0 |
| stdlib | 27 | 1 | 13 | 12 | 0 |
| syscalls | 14 | 0 | 0 | 344 | 0 |
| Total | 122 | 1 | 86 | 383 | 10 |

The [server test](draft/src/server/named_print_tests.rs) takes unchanged
labeled text into 388 current contexts for 209 bodies. It removes the
selected object from a scratch package before ordinary authoring and
removes the fresh object before reauthoring the print. It compares typed
parameter names and the ordered identifiers in both sources, ignoring
the optional explicit return keyword. Both passes must reproduce the
entire fresh row, including named presentation, AST, references and both
hashes. Of 247 successful trials, 243 reproduce the selected row. Of the
122 corresponding labeled bodies, 81 have at least one exact trial with
unchanged signature text, provided contract and scope. Only 76 of those
also match the historical comparison BodyHash in that context. Even
these counts do not transfer labeled keys, proofs or dependency selections.

The other four successes are `stdlib.is_ascii_digit`. The old `&&`
expression prints with an explicit return and keeps comparison BodyHash
`b1c255874bc482be6b256fd5fa5b574a820b3d525ff30a852665cc116f778df9`.
Its fresh ImplHash is
`ec96f080554cf79a802e6ceff7759ef4ed1b35938747be28be1c40441df0d07a`.
The selected explicit branch remains
`64b31dbe4463940f24626f0867c06699743a7945b1ae5275f55cc05bfe496d01`.
The [MCP replay](draft/build/server/tests/labeled_named_catalog_e2e.py)
authors both in two fresh workspaces per store and compares the complete
rows. It independently imports and reopens all 17 labeled snapshots by
ID on File and SQLite. The raw inspection digest across snapshots is
`8ea54585ebe8c79a5c274150a827e81c64580b61c47e6e41ad42c016d68ca208`.
Imports remain unchecked. The 388 authoring trials run in memory.

#### Refusals and regeneration boundary

The annotated roster pairs every refusal with its input and exact server
diagnostic. The 141 refusals cover 86 old bodies across all matched paths.

* Fifty numerical bodies use symbolic `libm::` calls where the current
  source carries exact pins. Two more reference obsolete pins, two use
  arithmetic on word-only U128 and two cast shuffle indices to `Usize`.
* The thirteen stdlib cases include five legacy size spellings, old
  DecimalDigits and File layouts, writer progress and join ownership.
  Even the two shuffle bodies and `first_byte` with matching comparison
  hashes require the adopted `USize` spelling.
* Ten libc wrappers use earlier errno access, scalar error handling or
  output construction. Two linux_net bodies require the current record
  pin or scalar form. Four example entries change allocation, dispatch,
  borrow or write-loop forms. A balance helper calls an old private pin.

Another 383 bodies lack a selected counterpart. The
[Linux groups](draft/reports/implementation-080-linux-residuals.json)
classify 341 unmatched bound syscall adapters and nine libc wrappers
(four address, three loan and two thread protocol cases). Three detached
tails remain inventory only. Thirteen libm hardware implementations
require separate authority. Eleven [Darwin File cases](draft/build/server/tests/fixtures/darwin_publication.json)
lack provider and lifecycle evidence. Linux `read_exact` has an [assumed kernel frame](draft/adr/059-linux-syscall-result-domains.md) and still needs caller evidence.
The five [complete entries 0004 through 0008](draft/reports/implementation-080-entry-matrix.json)
remain separate from their selected helpers. The ten foreign objects map
to the exact declaration fixture without executable trials.

Use the selected named rows and exact imports for any regeneration.
Retain the independent labeled snapshots and archived fixtures. This
check identified no adopted grammar defect requiring production changes.
It grants no new syntax, selection rule, proof eligibility, native Darwin
execution, edition or release approval. U144 and U150 remain partial.

From the repository root, use a unified-conformance server built as above.
The historical wave 9 annotated JSON digest was
`5829d23196beddc0d38fbdf1effeaad103d5eca49a87616a2d10a747888ec3f2`.
The [wave 11 replay](draft/reports/implementation-073-075-integration-wave11.md)
adds the application position_iter trial. The commands below now check
`06eaf31fc93d6cff1f2db57f9ac5ae555a46ee18d2a0daae6eb426189ff22b16`.

```sh
python3 tools/check_unified_coverage.py
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- named_lowering_catalog every_shipped_row_has_an_explicit_equivalence_classification
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- wave9_labeled_print --nocapture > /tmp/wave9-labeled.log
python3 draft/build/server/tests/labeled_named_roster.py --log /tmp/wave9-labeled.log > /tmp/wave9-labeled.json
python3 draft/build/server/tests/labeled_named_catalog_e2e.py draft/build/server/target/debug/llmlang-server
```

#### Current selections behind the 87 labeled exceptions (144, 150)

The [focused MCP replay](draft/build/server/tests/labeled_selected_closure_e2e.py)
starts with the pinned annotated JSON above. It isolates eight import
graphs and compares raw tables from clean Git restores on File and SQLite.
For all 86 labeled source refusals and the one alternate digit expression,
**zero current bodies are missing or refused**. Both stores accept the
selected named spelling with changed trivia in all 146 occurrences across
20 directories. The independent wire reader checks the signature, named
text, semantic BodyHash and ImplHash against inspected data. The prior
534-row fresh authoring test removes the original object before both
prints, covering these same selected rows without immutable reuse.

The 146 occurrences contain 88 distinct ImplHashes and 88 BodyHashes.
Only `stdlib.join` splits one labeled case into two implementation pins.
Core `7cbabcff…` returns ByteVec. Examples and descriptors `e2af93e4…`
take an additional spare capacity and return a fallible allocation.
Keep both selections. The application stdlib `7bbedcb4…` now includes
position_iter and selects syscalls `e827c23e…`. The descriptor stdlib
`18fbccda…` selects syscalls `d314db…`. The replay keys providers by their selected graph. It never
infers old and current behavioral equivalence from an alias.

The two private numerical implementations `1b230379…` and `d00916d6…`
are reached by bound `libm.sqrt_f80` through exact local calls.
The remaining 144 occurrences have 167 bindings including aliases.
For 103, public and provided contracts are identical. For 60, the
public contract is empty and the provider adds only postconditions.
Four aliases select two nonempty square-root contract pairs. The
[targeted test](draft/src/server/named_print_tests.rs) submits only the
two public refinement jobs with exact package rules to the floating
verifier, without a receipt cache. Both passed with Z3 4.13.3. This checks contract implications
only. Imported publications are unchecked. No stored run verdict
establishes proof eligibility in this replay.

All 270 recorded outgoing call compatibility occurrences (241 distinct
obligation hashes) resolve to the exact provided contract in their graph.
There are 125 local and 145 imported occurrences. No implementation or
callee in these checks uses any of the 87 labeled keys. This checks
recorded obligations without inferring additional calls or asserting
completeness of dependency extraction. The generated report retains the
version and imports, source mapping, target, interface and contract hashes,
and the resolved provider and obligation for each recorded call.

Use the annotated ledger from the preceding section and the same server.

```sh
python3 draft/build/server/tests/labeled_selected_closure_e2e.py draft/build/server/target/debug/llmlang-server /tmp/wave9-labeled.json /tmp/wave9-selected.json
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- wave9_selected_sqrt_refinements --ignored --nocapture
```

The earlier 145-occurrence report had SHA-256
`2be1928cf73e38d6e21ecbcd92c5986c949e8bef2e3a3fc620f2f64e63d02990`.
The current 146-occurrence report includes the additional position_iter
trial and updated obligation identities. Its SHA-256 is
`35d873e287786e3f143217cc6e38e83c56250584d326fc79bf9cdf8debfa5a30`.
No migration, grammar change or owner decision is needed for these 87
exceptions. The 383 bodies outside the selected comparison, ten foreign
declarations and 92 retired rows retain their preceding classifications.

### U035 wave 9 call-run reconciliation

[Current coverage](draft/reports/implementation-074-wave9-call-coverage.md)
checks 178 live edges without historical call runs, representing 130
obligation hashes and 160 current premise combinations. There are 168
empty requirements and ten arithmetic calls covered by six selected
provider body/refinement pairs. Keep all 178 separate call verdicts
absent. Nine process workspaces retain 115 NOT_RUN attempts regardless
of archived passes. Optional process execution remains separate.

### U123–127 Linux copy acquisition and cleanup boundary

Starting at `d51c089701f2ad9e0d5b9ebfbfe02a93bdfc1273`, the
[path preflight](draft/src/server/launch_arguments.rs) checks the ordered
two conversions, both error exits, the acquisition statements, rollback
on failure to open the destination and the two close statements following
the transfer. It requires the retained signatures and public contracts
for openat and close as well as the existing owned CString conversion.
This preflight cannot authorize the intervening loop or publish the entry.

The [MCP check](tools/bootstrap/check_copy_paths.py) restores the current
ordinary Linux graph from clean Git on File and SQLite. It compares the
three selected binding records against the [entry inventory](draft/reports/implementation-080-entry-matrix.json),
checks provided versus public contracts and requires the exact pins in
build inputs. The application stdlib version starts with `7bbedcb4` and
selects syscall version `e827c23e`. The implementations are
`7b18c96d…` for cstring_from_bytes, `16ed5b5b…` for openat and
`7b792bc4…` for close. Both raw syscall contracts are empty. Neither
grants caller ownership, lifetime or transfer evidence.

The [private Linux witness](tools/bootstrap/copy_paths_witness.rs)
links the restored providers. It tracks deallocation of each returned
CString or error vector, checks live addresses at openat and checks
descriptor closure. Seven cases per store and optimization level cover
arity, NUL in either path, missing input, existing destination, success
and a simulated returning transfer error. All 28 passed at O0 and O3.
The witness models the continuation status without copying bytes. Native
builds are unchecked. No complete entry or solver proof follows from
these observations. Paired build inputs matched with local acquisition
report SHA-256 `ff7034112645741b16382d6f1becc728ad4f7290e752f5e2275658d2f883da2c`.

Both Rust path tests passed. Both stores refused all five complete entries,
ten changed path or cleanup statements and three missing requirements
without advancing the rejected workspace revisions. The
[remaining provider requirements](draft/packages/profiles/linux-syscall-examples/README.md#why-the-five-program-packages-remain-labeled)
remain in force. Echo and copy require large initialized buffers beyond
the 256-element scalar limit and all-return transfer evidence. Copy also
needs a typed ownership and cleanup continuation on every path. Pipe
needs a two-slot output contract and pollfd layout and frame. Child needs
C-string argument and environment lifetimes and fork, exec, exit and wait
continuations. TCP needs the socket family contracts, address conversions,
in/out length and descriptor cleanup. No new unsafe operations or
catalog rows were admitted.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- launch_arguments::
python3 -Bu tools/bootstrap/check_copy_paths.py draft/build/server/target/debug/llmlang-server /tmp/wave10-copy-paths
```

### U123–127 Linux transfer bounds and returning cleanup

The [transfer preflight](draft/src/server/bounded_transfer.rs) extends
the acquisition check from `f2a42c40262e54b2c56c114bf890ea1027612c3d`.
For the two existing Linux proposals it checks a fresh zeroed 8192-byte
echo or 16384-byte copy buffer directly from the repeat, without scalar
expansion. The general 256-element scalar limit stays in force.
These checks supersede the first two refusal locations in the
[earlier projection](draft/reports/implementation-074-syscall-shapes.md).
Only the exact transfer fragments are recognized, including the current
`USize` casts. No example or published selection changes.

The selected `e827c23e…` wrappers `syscalls.read` (`ee30be71…`) and
`syscalls.write` (`65e6369c…`) retain empty public and provided contracts.
Their dependent parameters are respectively `WriteBuffer<count>` and
`ReadBuffer<count>`. For each refusal the server reselects the staged
requirements, replays the [ordinary ABI correspondence](draft/src/server/dependent_syscall.rs)
and unique primitive obligation, and checks the emitted wrapper. The
conditional result bound comes from that replay. It gives no successful
read frame on errno. For a positive read, the [linear checker](draft/src/server/write_loop.rs)
uses `0 <= sent < count <= capacity` and `1 <= written <= count - sent`.
The positive update stays inside the read prefix and decreases the
remaining length. With one byte left, writing two exceeds the prefix
and writing zero makes no progress. Both counterexamples are tested.
Retry preserves the offset. Neither repeated EINTR nor the outer stream
has a termination proof.

After successful acquisition all returning copy paths go through
output close then input close. Transfer errors take precedence over
output close errors, then input close errors. Open failure paths keep
their existing rollback. This is a source control-flow check under live
buffer and descriptor premises. Typed pathname lifetimes, descriptor
rights and a complete application frame remain open. No ByteVec,
foreign loan, unsafe admission, verifier or application authority changes.
All five full proposals still fail without a workspace revision change.

The [ordinary MCP replay](tools/bootstrap/check_copy_paths.py) checks
both stores, the five selected build edges, source and query hashes,
the arithmetic premises and refusal controls. Per store there are nine
echo mutations, 21 copy mutations and five missing requirements.
The [private driver](tools/bootstrap/copy_paths_witness.rs) runs the
two extracted loops against selected unchecked Linux providers. It
checks deallocation, closed descriptors and exact output bytes. Its
five echo cases include a real 4096-byte short pipe write followed by
EAGAIN, EOF, multi-read success, EBADF and ENOSPC. Copy adds a 33281-byte
success and a real EISDIR read failure. Five other copy cases inject
retry and a capped write, zero, write and close failures, or close
statuses after real releases. The earlier seven acquisition controls
remain separate. No native outcome promotes a verification status.

Reproduce on Linux x86-64 using a fresh directory and the normal
proof tools on PATH.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- bounded_transfer:: launch_arguments::
python3 -Bu tools/bootstrap/check_copy_paths.py draft/build/server/target/debug/llmlang-server /tmp/wave10-transfer
```

All 76 private cases passed across File and SQLite at O0 and O3.
The [paired receipt](draft/reports/implementation-074-bounded-transfer.json)
is the byte-for-byte `acquisition.json` from this command, SHA-256
`f2a085e108767ef0466475dc2e907914a46e3e9de61c7b849b114d6c73ec05d9`.
It retains build inputs, exact provider calls, assumptions and the
unchecked witness source digests. The next application check needs
the live descriptor and path premises before any entry can be admitted.

### U147 ordinary finite scalar control flow

[Counted scalar evidence](draft/reports/implementation-074-counted-scalars.md)
covers the ordinary synchronous literal-bound unit-step while, including
nested counts, guarded loop exits, early returns and checked direct calls.
Preserve the original measured AST and derive the complete finite expansion
only for proof and native lowering. General iteration and dynamic loop
invariants remain outside this result.

### U147 fixed scalar traversal and bounded control

[Static iteration evidence](draft/reports/implementation-074-static-iteration.md)
covers named fixed-array For, wildcard and binding scopes, mixed nested
branches and exits, checked direct and imported calls, inclusive and
zero-trip While and fixed extent guards. Proof and native paths expand
the validated finite iteration count while the stored AST retains one
source call site. Dynamic invariant and general iterator authority remain
separate. The report supersedes the earlier expansion budgets.

U147 [ordinary fixed value choices](draft/reports/implementation-074-fixed-values.md)
covers scalar and equal-shape array expression joins, checked local
updates and snapshots, and pinned calls through named replay, verification
and Linux observations. General aggregate aliases, statement-bearing
arms and suspension remain outside this projection.

U147 [copyable record values](draft/reports/implementation-074-record-values.md)
adds immutable unsigned record construction, projection and guarded choices
on the exact Linux constructor path. The state proof covers intermediate
literals as well as the return. Whole-result obligations remain separate.
Nested layouts, cleanup owners and arbitrary record inputs are outside this
extension.

U147 [signed and mixed fixed record values](draft/reports/implementation-074-signed-record-values.md)
extends immutable exact-layout choices to fixed signed integers and Bool
under static structure invariants. The unsigned result contract remains
restricted. Existing parent constructors check exact component paths.
Conditional nested record joins remain refused.

U147 [conditional component joins](draft/reports/implementation-074-component-joins.md)
extends complete immutable record returns to guarded parent and embedded
components. Each physical occurrence retains its own exact static invariant
checks. This supersedes the earlier refusal for these parameter-guarded
complete literals only. Calls, ownership transfer and statement arms remain
outside this path.

U147 [whole-value record calls](draft/reports/implementation-074-record-boundary.md)
covers exact direct and selected imported synchronous tails with one
copyable fixed-layout argument and the same result. Flat and composed
state invariants are checked at both boundaries, with provider proof
required separately. The function contract is empty. Signed and nested
field relations, implicit parent conversion and ownership extensions
remain outside this subset.

### U123–127 Linux pipe, child and socket operands

Starting from `5c8d8e4e2ca953580e2c459f3c84ebeb8436fa85`, the
[source preflight](draft/src/server/application_frames.rs) checks the
three concrete proposals on the ordinary Linux x86-64 change path.
The application edit still fails and leaves the revision unchanged.
The diagnostic records the proposed source hash. It issues no body,
implementation, verification run or external call for a full application.
This updates the refusal locations from the [initial shape check](draft/reports/implementation-074-syscall-shapes.md).
The [labeled inventory](draft/reports/implementation-080-entry-matrix.json)
remains historical.

| Proposal | Checked locally | Open at the foreign boundary |
| --- | --- | --- |
| 0006 | Two initialized I32 slots at offsets 0 and 4. C scalar layout gives an 8-byte poll record with offsets 0, 4 and 6. Both polls use one record and the reader. A one-byte write and read use opposite ends. Every normal post-acquisition path closes writer then reader. | A borrow of slot zero does not grant an exclusive write to the second slot. No current pipe2 or poll contract supplies two fresh descriptors, pollfd registration, initialized result fields, release or ownership. |
| 0007 | Decode path and three arguments with the existing C literal reader. Check final nulls independently, 32 and 8 bytes of pointer slots on this target, exec operands, the four-byte status local, retry and wait operands. | No live pointer table or lifetime follows from slot counts. PID range, fresh status, fork, execve, exit and wait4 effects and continuation rules remain open. |
| 0008 | Resolve both exact linux_net requirements at `e7342b19…`. Constructor and size use the same retained type and Linux layout `ac1baf70…`. The initial extent is 16 and the length local occupies four bytes. Both 19-byte arrays match the binary message. Check the null accept pair and conditional server, client, listener close sequence. | The returned address length flows straight to connect. No established extent, address conversion, output frame or selected socket, bind, listen, getsockname, connect or accept provider justifies that use. |

The [paired check](tools/bootstrap/check_application_frames.py) restores
the current profiles from clean Git. It checks both body and public
refinement for the 17 selected pipe, child and stream predicates and
the eight scalar helpers. The 17 predicates still take observations
by value. Their results cannot establish execution of a foreign call.
The network record and size checks remain separate from the native
[header comparison](tools/bootstrap/linux_frame_layout.c). The C probe
forms local argument arrays from MCP-decoded bytes without spawning a
child. Linux O0 and O3 observations are unchecked. No descriptor rights,
process effects, termination, edition, public interface or package
selection changes.

Reproduce with fresh work directories on Linux x86-64.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- application_frames:: bounded_transfer:: launch_arguments::
python3 -Bu tools/bootstrap/check_application_frames.py draft/build/server/target/debug/llmlang-server /tmp/wave10-frames
cmp /tmp/wave10-frames/frames.json draft/reports/implementation-074-application-frames.json
```

The [paired receipt](draft/reports/implementation-074-application-frames.json)
has SHA-256 `9ed92316577e3d9c90c5f8c51c9d9b0bd72149eeedbbf237809e2215bcc7c5cb`.
Per store the replay rejected 24 malformed source variants and checked
one equivalent C escape. All 21 predicate mutations failed verification
and commit. Stale inputs failed for the three frame builds and linux_net.
The separate layout and helper comparisons passed at O0 and O3 on
File and SQLite.

### U123–127 Guarded connect proposal and twelve missing Linux roles

The [selected inventory and paired receipt](draft/reports/implementation-074-connect-guard.json)
extends `a0c1f37c4926c10b11ab34961d4432265eaf2053`. For each role it
retains the labeled binding, signature, public contract, boundary rule,
outcome, possible effects and entry digest separately from the current
selection. The [labeled catalog](draft/packages/syscalls/contract_rules.json)
has 358 recorded outcomes. All twelve rows below have **no current
selected interface, public contract or implementation** in the application
profile. Labeled rules cannot supply an ordinary provider by name.

[ADR-059](draft/adr/059-linux-syscall-result-domains.md) requires an
approved exact wrapper and primitive, contract, target and catalog.
The [registry](draft/src/server/syscall_contracts.rs) covers read, write,
open, openat, close and the approved fcntl groups for the unified I/O
selection. The application profile `e827c23e…` also has the separate
lseek, stat and fstat checks. Its nine interfaces retain empty public
contracts `64c40369…`. The separate [scalar correspondence](draft/src/server/syscall_contracts/scalar.rs)
selection `dcecb500…` covers dup, dup3, fchmod, fsync and ftruncate.
Neither selection grants another role. No contract, interface or provider
was added or repinned.

| Missing role and Linux number | Required review beyond the labeled outcome |
| --- | --- |
| pipe2 293 | Exclusive eight-byte output, success-only initialization and two fresh owned descriptors with rollback |
| poll 7 | Writable pollfd range and count, revents output, timeout, interruption and end of loan |
| fork 57 | Separate parent, child and error continuations, inherited state and positive PID domain |
| execve 59 | Live terminated path and vectors, replacement on success and failure-only return |
| exit 60 | Thread termination, no normal return and permitted child cleanup |
| wait4 61 | Child identity, retry and reap state, initialized status on matching success and nullable usage argument |
| socket 41 | Family, type and flags, protocol, result range and fresh ownership |
| bind 49 | Descriptor authority and initialized compatible address bytes throughout the call |
| listen 50 | Exact scalar adapter, backlog, socket state, control effect and status domain |
| getsockname 51 | Exclusive address and length outputs, capacity, returned size, truncation, initialization and release |
| connect 42 | Valid descriptor, compatible initialized address, input lifetime, status and connection effects |
| accept 43 | Null-pair or paired output rules, new descriptor ownership and failure cleanup |

The [ordinary preflight](draft/src/server/application_frames.rs) now
distinguishes two proposals. The labeled source and its earlier receipt
remain unchanged. The [guarded proposal](tools/bootstrap/check_connect_guard.py)
breaks out of the exchange when getsockname returns any nonzero word
or reports a length other than 16. This occurs before client creation,
leaving only the listener close on that path and a failure result.
Connect receives the constant 16, avoiding a later read of the mutable
length slot. The source bound is recorded only after resolving the exact
constructor and size against the same selected 16-byte SockaddrIn layout.
This check cannot establish that foreign code initialized the address,
respected its capacity, returned a usable port or released a loan.
Both complete entries remain refused without a revision change.

File and SQLite independently checked three **private pure decisions**
over supplied observations. Each had one body and one refinement check.
The extent returns 16 exactly on zero and length 16, otherwise zero.
The cleanup count assumes a live listener and the indicated setup
prefix. It counts intended close sites. The status decision uses the
reported exchange and close results. Neither decision proves acquisition
or execution. Each store rejected eight proof mutations and twelve
source variants. The private functions have no export, so the separate
commit refusal supplies no proof evidence. The [Linux witness](tools/bootstrap/connect_guard_witness.rs)
compares the same scalar expressions with the selected native record
and size at O0 and O3 on both stores. Each run checks 56 guard inputs,
504 cleanup counts and 896 status combinations. These are unchecked
comparisons without any socket operation.

The next decision is whether to approve exact additional wrapper
correspondences and their operation-specific premises. Even listen
needs separate approval despite having scalar arguments. The guarded
proposal alone grants no new syscall, descriptor, foreign memory,
process or termination authority.

Reproduce on Linux x86-64 in a fresh directory. The receipt SHA-256 is
`6a7a54ccb6758b14bf7e8745aebac543a948ed4dccbc45d423bc42ff0ab80d54`.

```sh
python3 -B draft/build/server/tests/syscall_coverage.py
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- application_frames::
python3 -Bu tools/bootstrap/check_connect_guard.py draft/build/server/target/debug/llmlang-server /tmp/wave10-guard
cmp /tmp/wave10-guard/guard.json draft/reports/implementation-074-connect-guard.json
```

### U123–127 Linux application descriptor ownership (D)

The [twelve-role proposal](draft/reports/proposal-059-linux-application-roles.md)
maps the missing 0006–0008 calls at `56619a18cd6f11a6baa47b4ade6094f9f69d0abb`
to Linux v6.12 sources and separates descriptor, memory, continuation
and individual correspondence decisions. On 2026-12-26 at 19:43:49 MSK
the owner accepted D alone at `fd0f47ac90991fc339db5b570c57fe9698af79f7`
(selection `Sentinel_f4cdb63b48648191866e6d64d7abcd66` for
`Sentinel_703e255c2cd081918a7f09bdfa040579`). [ADR-065](draft/adr/065-affine-resource-contracts.md)
now covers fresh affine owners on independently established successful
pipe2, socket and accept, named loans, moves, cleanup and quarantine.
[ADR-059](draft/adr/059-linux-syscall-result-domains.md) keeps each
provider correspondence separate.

The [conditional replay](draft/reports/implementation-074-application-ownership.md)
checks 0006 and 0008 inside their refusal diagnostics. All twelve
providers remain unsupported. No package selection or verification status changes.

### U123–127 Linux application ABI and pipe memory

On 2026-12-26 at 20:11:22 MSK the owner accepted narrow M for pipe2
and poll (option 0, `Sentinel_6156c3486df08191bd11e05612c51955`
for `Sentinel_9a79f3faaa608191bf4d2db2a5c95a4e`). [ADR-052](draft/adr/052-ownership-and-memory-model.md)
defines the two assumed frames and final-return rule. The
[paired replay](draft/reports/implementation-074-application-abi.md)
checks proposed register plans against the selected primitive, whole-pair
caller shape and failure paths. The archived one-element loan remains
insufficient. No process-wide restart exclusion, raw provider contract,
additional M here, P, dup/dup3 replacement or application admission follows.

### U123–127 Private typed pipe comparison

Base `45ff9813ba7be9f33e2f2629e03c65199066619c`. The
[whole-loan comparison](draft/reports/implementation-074-pipe-lowering.md)
checks proposed pipe2 and poll operands with selected read, write, close
and raw primitive emission inside a refused caller. No package selects
these two proposed providers. The [dispatch decision](draft/reports/implementation-074-pipe-dispatch-proposal.md)
was pending at that checkpoint. A closed comparison cannot certify a deployed process.

### U123–127 Conditional kernel decision for 0006

On 2026-12-26 at 21:39:27 MSK the owner selected option 0
«Принять эти два контракта» (`Sentinel_b052530c19308191a3f727448c1f4383`
for `Sentinel_c1b40a8cc4388191b6c91bd47d228b3c`). The
[exact 50287e7c proposal](draft/reports/implementation-074-pipe-dispatch-proposal.md)
is accepted as two [conditional ADR-059 assumptions](draft/adr/059-linux-syscall-result-domains.md#conditional-dispatch-for-0006).
Only the stated noninterposed native Linux v6.12 pipe2 and poll operations
are covered. The private lowering now binds the assumption set to the
whole-pair caller, selected transfer and cleanup edges and exact primitive.
The private root records both missing typed providers. Keep 0006 refused
until exact provider implementations, contract rows, whole-place address
adaptation, protected issuance and cleanup, process restart exclusion
and deployment conditions are checked. No production catalog row exists
to approve by implementation hash. No new pointer syntax or authority
for other calls follows.

The File and SQLite MCP scripts `tools/bootstrap/check_pipe_lowering.py`
and `tools/bootstrap/check_pipe_root.py` take a unified server binary and
separate fresh directories. Preserve the historical pre-decision JSON.
The current conditional lowering query is
`024f79839f0a536c99705c203550fd11bfb91b5d90f46781de68e57bd6f10a09`
and the private root query is
`62cfec1a68fb13a0b7e5e951b49733bbf261fbace4ad95703a6bfbec866034be`.
Neither is a production receipt. Native code remains unchecked.

### U123–127 File transfer progress and pre-transfer interruption

Base `5c8d8e4e2ca953580e2c459f3c84ebeb8436fa85`. The
[paired receipt](draft/reports/implementation-074-transfer-retry.json)
uses Linux examples stdlib
`7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314`,
syscalls `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`
and builtin `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`.
No provider, selection or public contract changed. Read and write follow
the [ADR-060 transfer rules](draft/adr/060-stdlib-io-sync-files.md).
The caller retries a pre-progress interruption. A positive short count
advances the cursor even if the next operation fails.

**Conditional arithmetic.** The [File refusal](draft/src/server/memory_read.rs)
now replays the [same scalar checks](draft/src/server/memory_read/file_progress.rs)
as the private staged comparison on the reconstructed named candidate.
The extra diagnostic is bound to the existing loan-site query and checks
the exact reader, unique −4 mapping, suffix operands and all four branches.
It retains 11 cursor, four half-open partition and six unchanged-cursor
goals. The latter use the checked no-update branch to show that the next
request is nonempty and neither larger nor smaller. They assume valid
typed inputs and a returning reader with isolated caller scalars. They
establish no physical pointer validity or unchanged errno bytes.

The [MCP replay](tools/bootstrap/check_transfer_retry.py) independently
sums the certificate terms. Fresh File and SQLite sessions each reject
six changed read loops, five changed write loops and stale syscall and
builtin imports, with no revision change. Both direct and locally
reborrowed File candidates reach the same refusal. Two ordinary workspace
verifications per store agree on the selected read prefix body and public
refinement under assumption, write_all's six induction checks, and the
conditional openat and close correspondence. Build inputs pin all four
raw bindings. The workspace remains partially verified. The separate
[Z3 arithmetic model](tools/bootstrap/transfer_retry.smt2) covers arbitrary
short progress, retry, completion and error, including reset, skip and
stuttering counterexamples. An initial zero length needs no call. Each
positive return decreases the remaining natural number. Eventual
completion or error would additionally require every attempted call to
return and no infinite run of interruptions at an open cursor. Neither
premise is proved or added. No retry cap applies.

**Unchecked Linux observations.** The [private driver](tools/bootstrap/transfer_retry_witness.rs)
uses the selected File reader with a private caller and separately invokes
the selected write_all itself. Linux x86-64 6.18.64, rustc 1.85.1 and
strace 6.13 gave the following three traces at O0 and O3 on both stores
(12 cases). The host and traced processes cannot establish the proposed
Linux v6.12 ramfs frame.

| Case | Observed calls by offset and length | Outcome |
| --- | --- | --- |
| Pipe reader, real SIGUSR1 while blocked | (0,6) → 2, (2,4) → Interrupted, (2,4) → 2, (4,2) → EOF | Four reported bytes `abcd`. No production read_exact was called. |
| Regular file, size limit 2 | (0,6) → 2, (2,4) → EFBIG | `Other` with transferred 2 and file `ab`. |
| Regular file, second write skipped by strace with EINTR, soft limit raised from 2 to 4 during signal handling | (0,6) → 2, (2,4) → EINTR, (2,4) → 2, (4,2) → EFBIG | `Other` with transferred 4 and file `abcd`. Both short counts and EFBIG came from Linux. |

The harness checks actual descriptor, address and count via procfs for
the blocked reads and raw syscall tracing for writes. It checks explicit
close and that the owned slot is no longer open. Partial writes stay
visible. No atomicity or durability claim follows.

**Updated returning-call boundary.** The December 26 19:49:46 MSK
decision supersedes the earlier outside-loan question for the admitted
synchronous Linux read only. The [tested boundary](draft/reports/implementation-074-synchronous-read.md)
and [typed candidate replay](draft/src/server/memory_read/file_frame.rs)
bind the assumption to the selected provider and check prefix induction
on each returning path. The ramfs and 16 KiB pilot does not restrict this
axiom. The generic File signature still lacks the caller's descriptor
applicability, stable disjoint storage and observation isolation evidence.
There is no admitted File loop body or unconditional termination result.
The archive comparisons above describe their earlier evidence. Raw C
loans, write, openat and descriptor authority remain separate.

The [caller composition replay](draft/reports/implementation-074-read-caller.md)
checks selected open/read/close and cleanup, typed WriteBuffer geometry
and conditional affine reborrows. The [closed caller pilot](draft/reports/implementation-074-lexical-read.md)
now checks the successful open branch, typed initialized local destination
and inline loop on an ordinary failed edit. The pilot needs no new syntax
or policy. Its lexical ownership cannot establish descriptor table and
mode stability through cleanup. The pilot and generic candidate remain
refused without the required entry evidence.

The December 26 20:29:10 MSK [closed process decision and replay](draft/reports/implementation-074-read-interval.md)
adds the narrow ASSUMED external non-interference premise. Exact provider
walks check 13 reachable implementations. The process condition remains
undischarged for the attempted library edit. A different selected entry
sharing the same disposal implementation cannot supply it.

The [private Result replay](draft/reports/implementation-074-scoped-rows.md)
supersedes the [proposed-node experiment](draft/reports/implementation-074-staged-read-entry.md).
An ordinary seven-operation edit now selects main and its scoped helper on
a clone. Both target and entry-only walks reach 15 functions and the exact
retained cleanup. The [private Rust lowering](draft/reports/implementation-074-scoped-lowering.md)
now reconciles the actual emitted closure, ABI, startup and disposal and
checks three exact contract implications. No verification run was issued.
The [private path replay](draft/reports/implementation-074-scoped-path.md)
keeps the selected owned conversion before open and passes the exact six
initialized bytes in a stack-backed shared CStr through acquisition and
fallback. The public implementation and allocation policy are unchanged.
A separate [literal conversion library](draft/reports/implementation-074-literal-c-str.md)
verifies nine borrowed C-string discriminants and refinements through
ordinary MCP and clean Git recovery. It has no process or descriptor.
The [shared ByteSlice check](draft/reports/implementation-074-bounded-c-str.md)
now accepts runtime inputs under the existing length-64 refusal rule.
The stronger terminal and interior byte facts stay internal to the body.
The [finite guard replay](draft/reports/implementation-074-finite-c-str.md)
adds lengths 1, 8 and 16 with the existing range refusal rule. Only the
internal check uses exact NUL placement. These cases impose no general cap.
Freestanding main still performs signal setup and exit, and selected File
acquisition still requires hosted support.
Hosted runtime effects remain unproved, so the environment premise stays
unapplied and both publication and generic File.read_exact remain refused.
A separate smaller owned-buffer Result control passes verification and Git
recovery on both stores.

Reproduce in a fresh directory with Linux procfs, ptrace access to the
test child, strace, Z3 and the normal proof tools. The filtered Rust run
passed 11 tests and left five fixture-dependent tests ignored. It excludes
the separate historical cold-reader test.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- memory_read:: write_all:: --skip ordinary_read_exact_loop_replays_cold_selected_linux_reader
PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_transfer_retry.py draft/build/server/target/debug/llmlang-server /tmp/transfer-retry
python3 tools/bootstrap/read_frame_summary.py /tmp/transfer-retry/retry.json | diff -u draft/reports/implementation-074-conditional-read-frame.json -
```

U147 [public record field mappings](draft/reports/implementation-074-record-relations.md)
adds a nonempty contract case for direct and imported whole-record
tails. The adopted flat unsigned `record_result` fragment requires one
complete mapping, exact contract identity and independent provider
proof. Signed and nested state invariants continue to work separately.
The later [typed-path extension](draft/reports/implementation-074-typed-result-paths.md)
adds signed and nested mappings. Additional requires clauses remain outside this fragment.

U147 [multiple copyable record values](draft/reports/implementation-074-record-multiplicity.md)
covers repeated and different flat record declarations with per-slot
invariants, a distinct public result role and exact direct or imported
bindings. Mixed arguments use the existing unsigned scalar mapping.
Copy-forbidden arguments cannot enter this path. The separate
[typed record route](draft/reports/implementation-074-inherited-relations.md)
relates explicit input fields to result leaves.

U147 [ordered copies of composed children](draft/reports/implementation-074-multiple-parents.md)
extends invariant-only direct and imported calls to multiple selected
copyable children and guarded argument permutations. The diamond check
keeps each base occurrence and declared boundary distinct. Owned parent
conversion and additional result relations remain outside this route.

U147 [explicit parent construction](draft/reports/implementation-074-explicit-parent.md)
supports independent copyable ancestor literals built from qualified
child scalar paths. Whole and nested guarded choices preserve exact
input premises and destination checks. Bare parent extraction and
arbitrary nested calls within projected leaves remain refused.

U147 [pure scalar calls in qualified parent construction](draft/reports/implementation-074-projected-scalar-calls.md)
adds ordered, guarded I64 result places to explicit copyable ancestor
literals. Caller preconditions and destination invariants use the exact
public comparisons. Provider bodies must independently prove those
guarantees. Fallible, effectful and owning calls remain outside this path.

U147 [checked I64 arithmetic providers](draft/reports/implementation-074-projected-arithmetic.md)
extends qualified ancestor construction to finite addition and subtraction
expressions. Public comparisons use the scalar contract frontend. Each
provider must independently exclude intermediate overflow on its entire
declared domain, including inputs the constructor never supplies.

U147 [fixed-width and Boolean constructor calls](draft/reports/implementation-074-projected-group.md)
resolves exact typed direct providers, including checked multiplication,
division and Boolean guards. The selected arm alone incurs its call
preconditions. Remainder by two is expressible through existing arithmetic.
The ordinary scalar reader continues to reject the percent operator.

C08 [immutable record transfers and loan origins](draft/reports/implementation-074-parent-linear.md)
tracks one live whole owner through local moves and early returns. Qualified
scalar reads retain argument slots and physical parent paths through guarded
calls. The exact move sequence and exit origins participate in proof replay.

C08 [qualified updates across record loans](draft/reports/implementation-074-parent-loans.md)
checks writes against the exact physical component and every affected
enclosing invariant. Early and normal returns retain separate evidence
for each changed root, including the unique owner passed back by value.

C05/C08 [current 0010 Linux selection](draft/reports/implementation-074-balance-current.md)
restores the unchanged executable with regenerated call obligations and
checks the full settlement relation against exact helper contracts. A
separate loan fixture covers receipt materialization. Unified managed
transaction admission and rollback remain open.

C05/C08 [guarded publication and status verification](draft/reports/implementation-074-managed-status.md)
covers the ADR-054 guarded I64 admission and exclusive update, with
transaction-commit proofs and an independent scalar preflight. The U64
runtime transfer and mixed receipt remain outside this static profile.
Rollback model checks and native observations carry no publication authority.

C05/C08 [mixed transfer receipts and edition decision](draft/reports/implementation-074-managed-receipt.md)
checks guarded U64 intermediates in immutable receipt construction. The
separate original exact-layout transfer test exercises its local edit
and five reads. Unified runtime admission, public mixed-result relations
and proof of managed atomicity remain open.

C05/C08 [scoped runtime observations](draft/reports/implementation-074-managed-read.md)
replay five logical 0010 reads, a consuming scalar projection and a shared
snapshot on selected Linux layouts. The checks are structural. Static
guarded publication retains its I64 limits. The complete fallible local
transaction and its business guarantees remain separate gates.

U147 [typed integer record results](draft/reports/implementation-074-typed-result-paths.md)
extends the earlier flat unsigned mapping under the 2026-12-26 decision.
Signed leaves and complete explicit physical paths now participate in
separate mapping, checked arithmetic, state and public refinement checks.
The fixture covers repeated parents, embedded values and exact replacement
of a selected provider. The language signature remains logical. This
work grants no transaction or ownership authority.

### 1069 logical managed transfer

The December 26 decision resolves the earlier edition question. Use one logical struct_impl_hash signature model and check selected layouts and Function ABI Contracts separately. Rebuild the managed 0010 graph with current pins and verify status, discard and observations under local exclusion.

The [current 0010 selection](draft/reports/implementation-074-logical-transfer.md)
now covers all three managed exports under one logical signature model.
C05/C08 evidence includes both Account paths and rollback under local
exclusion. Runtime compatibility remains deferred. Guarded public receipt
relations and an integrated managed LLMLang executable remain outside
this checkpoint.

The [0010 writer check](draft/reports/implementation-074-managed-protocol.md)
adds ten conditional state obligations to ordinary verification, with
inverse lowering and exact emitted source checks. Public guarded receipt
cases remain a proposal. Machine exclusion and Rust runtime semantics
remain assumptions and compatibility stays deferred.

[Managed protocol replay](draft/reports/implementation-074-managed-protocol.md#run-reuse-and-compatible-rebind)
now requires an exact local run for every property or fresh verification.
Both stores exercised an equivalent local rebind and a distinct receipt
layout. No public receipt or machine concurrency guarantee follows.

[U147 complete owner inputs](draft/reports/implementation-074-owned-assembly.md)
cover multiple explicit forbidden-copy moves into parent slots and reverse
cleanup of the staged prefix on Result failure. Earlier guards
account separately for unmoved parameters and initialized locals.
ADR-063 now orders completed locals first in reverse initialization
order, then still-owned parameters in reverse signature order. The
four-tag test stages b then a and requires a,b,d,c on error.
Parent extraction and implicit conversion remain refused.

[U147 inherited result relations](draft/reports/implementation-074-inherited-relations.md)
bind each qualified read to its record parameter. Explicit copyable
construction and direct or pinned forwarding now support multiple
by-value records or immutable shared sources under the complete
typed integer mapping. Guarded construction follows ADR-063 separately.

[U147 mixed record inputs](draft/reports/implementation-074-mixed-relations.md)
combine one by-value argument with shared sources. Fresh construction
retains recursive Copy checks. Immutable whole-owner returns can use the
complete typed relation when the move chain reaches the returned slot.
Managed guarded receipt syntax remains outside this work.

[U147 single release transfer](draft/reports/implementation-074-transfer-release.md)
binds one static root cleanup across immutable owner moves and a local
mixed call. The separate fallible consumer checks both exit dispositions.

[U147 repeated diamond cleanup](draft/reports/implementation-074-owned-assembly.md#repeated-diamonds-across-a-guarded-exit)
checks two mixed failure boundaries, preserving the complete release tree
of each staged and outstanding owner across an exact Base.release repin.

For current C03/C05/C08 acceptance and the remaining imported-release
caller case, see [class scope](plan-classes.md#current-c03-c05-and-c08-scope).
The local static release check and the guarded multi-owner destruction
order cover different exits. Neither supplies an imported cleanup proof.
