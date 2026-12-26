# Linux bootstrap compiler

Use the unified-conformance server on Linux x86-64. Import the published
[builtin, syscalls and stdlib](../profiles/linux-framing) in that order,
then import this directory. Build by package name with target
`linux-x86_64`, the expected VersionHash and the exact import below.

- VersionHash `6efa9576f5f6ed87c30d1c502cf2dcfdd7236d65b305af57d66b31629b890704`
- `stdlib:native_package` at `8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`

[Framing](../bootstrap_spg_framing/README.md) and
[stdio](../bootstrap_scalar_stdio/README.md) use those same providers.
The compiler selects stdlib directly. Importing the two sibling packages
is unnecessary for this build.

## Rebuild evidence

The [publication record](../../build/server/tests/fixtures/compiler_publication.json)
maps every replacement to the prior ImplHash and records the current
implementation, semantic body, contract and regenerated named text digest.
It includes two additional bindings, `reserve_output` and `convert_reserved_output`. The 33 superseded rows
remain solely in the [v24 comparison fixture](../../build/server/tests/fixtures/bootstrap_rust_compiller/README.md).
The historical kernel, equivalence classifier and stale-link controls
depend on its complete snapshot. Its rewriter is still an input to
authenticated source authoring. Projector literals that recognize old
frames or emit historical Rust are part of that protocol.

The 35 functions have 62 stored obligations and six verification runs.
The package build reports `unchecked`. Frame ownership and transfer
proofs are conditional. Write-loop termination remains unproved. The linked launcher evidence covers
the selected source, provider calls and generated Rust. It does not
establish complete verification of all transitive provider behavior.
The following targeted check uses fresh File state and O0. Pass
`--store sqlite` with another work directory for SQLite. It imports
clean Git copies, rejects stale stdlib selection, checks all 35 bodies
and 49 selected bindings, and compares independent Stage 0 Rust with
the MCP build. It links that Rust, tests exact and incorrect version
requests on both executables, compares their package emissions and
executes a projected capacity helper with malformed input controls.
The process controls also test allocation denial, command projections
and successful single and paired frames. The standalone Stage 0 output
is 814,451 bytes. The two resulting processes each emit the same 631,525
bytes for the compiler package. These are different stages of translation.

```sh
manifest=draft/build/server/Cargo.toml
tests=draft/build/server/tests
cargo build --locked --manifest-path "$manifest" --features unified-conformance --bins
server=draft/build/server/target/debug/llmlang-server
stage0=draft/build/server/target/debug/llmlang-stage0
work=$(mktemp -d)
python3 -B "$tests/current_compiler_catalog_e2e.py" check "$server" "$work/check" --stage0 "$stage0"
```

## Proof coverage of the maintained 35 members

Reuse the File O0 build record above. The [proof check](../../build/server/tests/current_compiler_proofs_e2e.py)
imports the maintained packages into a fresh File store and calls
`verify_workspace` twice. It needs no compiler rebuild. Its `proofs.json`
lists each member's implementation, outgoing calls, obligation IDs, stored
runs and linked evidence where present. The test checks the complete ledger
digest apart from cache statistics, independently reconstructs all obligation
and historical run IDs and compares the selected bindings with the build.

```sh
python3 -B "$tests/current_compiler_proofs_e2e.py" "$server" "$work/check/build.json" "$work/proofs" \
  --owned "$work/check/selfbuild/owned.rs"
```

All 35 provided and exported contracts are the same empty function
contract. The four retained rules are provider requirements. No member
has a public behavioral postcondition or a process-case rule. The package
reports `PARTIALLY_VERIFIED`. There are zero `UNKNOWN` runs, zero pending
process-case obligations and zero ordinary scalar body/refinement checks.
Missing specifications do not yield solver verdicts.

| Members | Evidence and limits |
|---|---|
| `layout` | One `VERIFIED` induction for both outcomes. The result is 1 exactly for counts 1 through 256 and input length 4 + 5 × count. All other cases return 0. |
| `validator` | `CHECKED_LINKED_RUST` for the selected validator and four providers, including capacity comparison and layout. |
| `render_reserved`, `project_helper` | Two linked checks. Renderer capacity and append checks and helper span verification apply to these exact outputs. |
| `run_frame`, `main` | Two linked checks. Frame spans are verified. Ownership, receive progress and transfer outcomes are conditional. Receive retries, write completion and outer error unwind termination remain unproved. |
| `capacity`, `stride`, `signed_read` | Three standalone `VERIFIED` source checks on the exact active implementations. The relations below apply to these bodies only. |
| `reserve_output`, `convert_reserved_output` | No standalone behavioral claims for allocation success, failure or ownership transfer. |
| `field_end`, `scan`, `quoted_pin`, `read_decimal`, `operator`, `binary`, `operand_guard`, `call_operands` | No independent parser specifications for bounds, sentinel outcomes, token recognition or mutation. |
| `authenticated_source`, `command_dispatch`, `command_full`, `command_leaf`, `command_multi`, `emit_join`, `emit_offset`, `emit_read`, `emit_validator`, `guard_dispatch`, `guard_rewrite`, `project_call`, `rewrite_launcher`, `rewrite_prefix`, `rewrite_renderer`, `row_projector` | No standalone behavioral rules for transformation, rejection or output equivalence. |

The last three rows account for all 26 `no_behavioral_obligations` entries.
The 92 linked edges comprise 53 internal and 39 stdlib calls. All internal
edges and nine stdlib edges have stored call-compatibility rows. Of these
62, 59 require an empty contract and have no stored outcome. Two historical
runs each cover the other three edges. `project_helper` to `append_bytes`
is `VERIFIED`. Both `main` and `run_frame` to `io.read` are
`PROVED_UNDER_ASSUMPTION`. The selected `builtin__syscall` boundary is
`ASSUMED`. The remaining 30 linked edges have no such stored row. These
are 16 vector clones, 13 vector extensions and the renderer append checked
in its own capacity evidence.

### Frame helper guarantees

The [local proof jobs](../../src/server/frame_helpers.rs) replay the complete
typed [scalar](../../src/library/canonical_ast/frame_validator/scalar_facts.rs)
and [reader](../../src/library/canonical_ast/frame_validator/reader_facts.rs)
checks before asking Z3 about their branch relations. Exact active
implementation hashes select the jobs, including the ordinary signature,
semantic body, empty contract and portable target. No names or historical
variants grant proof reuse.

* `capacity` returns 1 iff the first signed argument is at most the second,
  including equality and negative values. Otherwise it returns 0.
* `stride` returns −1 outside 0 through 255. Within that interval the checked
  product is in 0 through 1275 and the result is 4 + 5 × index.
* `signed_read` returns −1 without a read for negative offsets and offsets
  at or beyond the slice length. Otherwise it reads the exact indexed byte
  once and widens it to I32. Neither path writes the shared input.

The [layout induction](../../src/server/frame_layout.rs) checks the initial
end, bounds, progress, early rejection of short inputs and final lookahead.
[Result assembly](../../src/server/sequence_proof.rs) requires matching
verified leaf evidence even on a cached induction. The two layout edges
and four validator edges retain their original empty requirements. These
local queries do not create new exported rules or portable history rows.
The validator keeps its separate linked check.

On the complete File selection, the first workspace check after import
reused 28 verdicts and ran the capacity query. The second reused 29 and
started no Z3 checks. Both used zero package history rows for proof and
reproduced ledger digest
`e7612d0a8b0f70f8357c7de9f3a71fafdca90674fe7e280c1781c9b0cee550cb`.

The four-function MCP replay uses both File and SQLite. Each starts four
Z3 checks, reuses four verdicts and verifies again after commit and reopen.
Wrong call pins, a non-strict reader guard and the wrong layout limit fail
authoring. Two valid scalar mutations remain without behavioral proof.
Run the solver counterexamples and missing-provider checks with

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --offline \
  --manifest-path draft/build/server/Cargo.toml --features verified-scalar-host \
  --lib -- frame_helpers:: --include-ignored
```

The optional `--owned` replay checks the original 35-member output digest
and four individual member digests, then compares those exact Rust functions
against 342,385 native cases. The layout oracle partitions the payload into
complete five-byte chunks. It exercises lengths 0 through 1285 and counts
0 through 257 plus both I32 extremes. Native execution stays `unchecked`.
Neither these observations nor the source checks establish allocator,
launcher, operating system, I/O or host termination guarantees.

## Same-revision self-build

For the maintained File store and Linux x86-64 O0 selection, extend the
check above with a separately built runtime extractor and verifier. After
preparing the locked Rust 1.85.1 dependencies and verification tools, run
from the repository root with a fresh work directory.

```sh
cargo build --locked --offline --manifest-path draft/build/library/Cargo.toml --example link_bootstrap_owned
cargo build --locked --offline --release --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server --bin llmlang-stage0
bin=draft/build/server/target/release
work=$(mktemp -d)
python3 -B draft/build/server/tests/current_compiler_catalog_e2e.py check \
  "$bin/llmlang-server" "$work/check" --stage0 "$bin/llmlang-stage0" \
  --store file --self-build-linker draft/build/library/target/debug/examples/link_bootstrap_owned
cd "$work/check/selfbuild"
cmp owned.rs reproduced-0.rs
cmp owned.rs reproduced-1.rs
cat inputs.d
```

The [current replay](../../build/server/tests/current_compiler_catalog_e2e.py)
first checks the existing publication, binding and launcher receipts.
Stage 0 finishes and the MCP server closes before the
[self-build](../../build/server/tests/current_compiler_selfbuild.py).
The preparation tool checks the original unit digest, strips all 35 seed
implementations and their re-exports, and records token digests for the
checked launcher and File transaction. The retained runtime supplies the
selected dependencies, checked error and vector ABI, byte argument adapter,
and the archive reader with exact physical file pins and call tickets.
It has a single include for the compiler-owned module. These dependencies
and the Rust admission code remain trusted inputs.

The fresh self-build directory starts with the Stage 1 executable, the
sealed source bundle and the prepared runtime receipt. The compiler
receives the bundle directory itself. Its stdout becomes owned.rs without
rewriting. The verifier checks the complete function roster and hosted
token commitments and emits no source. The driver also requires the
published output digest and independently requests every selected member
in binding order. Rustc dependency output must list only runtime.rs and
owned.rs. The resulting Stage 2 receives the same package twice. Each
response must reproduce owned.rs byte for byte. The digest comparisons
concern emitted Rust, with no requirement on executable byte identity.

The [rebuild receipt](../../build/server/tests/fixtures/compiler_selfbuild.json)
pins the handoff and each of the 35 emitted definitions independently.
The File run restored 49 bindings. The generated `compiler-calls.json`
accounts for 53 edges within the compiler and 39 to stdlib. The selected
runtime also depends on four syscall and two builtin bindings. The seed
Rust was 814,451 bytes, the prepared runtime 194,512 bytes and the owned
module 631,525 bytes. Both generations rejected nine altered bundles on
the check and compile routes, a wrong version and the wrong member scope.
The tool rejected a changed seed, changed runtime receipt, missing or
duplicated frame and changed hosted return. The stock process tests
exercise byte frames, projection, allocation denial and I/O failures.

This establishes the current sealed compiler's Rust rebuild for this
Linux selection only. It does not rebuild the runtime or dependencies
from LLMLang, admit arbitrary package graphs or change the conditional
ownership and transfer proofs.

## Independent source after self-build

From the repository root, reuse the File O0 self-build directory above.
This check takes no Stage 0 executable and makes no MCP build requests.

```sh
python3 -B draft/build/server/tests/current_compiler_independent_e2e.py \
  "$bin/llmlang-server" "$work/check/selfbuild" "$work/independent"
cmp "$work/independent/stage1.rs" "$work/independent/stage2.rs"
```

The test creates a disposable portable package with one public function
`held_guard.spare(length: I32, capacity: I32) -> I32`. It returns one if
`length < capacity` and zero otherwise. This differs from the compiler's
capacity helper at equality. MCP proves the two cases and public refinement,
commits, imports a fresh Git checkout and verifies again. Reversing the
comparison fails verification and commit. The
[receipt](../../build/server/tests/fixtures/compiler_independent.json)
pins both text representations, the semantic identities, binding, obligations,
verification query and expected Rust. No catalog row is added.

The host checks both frames against the same verified receipt before either
compiler sees them. The restored frame comes directly from the named record
after checking the archived bytes, signature, semantic body, implementation,
contract, selected binding, obligations and query. The original submission
has `if length < capacity` and `1_i32`. The stored printer emits
`if (length < capacity)` and `1i32`. The new LLMLang operand guard tracks the
opening parenthesis, requires its matching delimiter and chooses one literal
spelling for both branches. It still accepts only the two parameter names,
strict less-than and return bits zero or one for this signature.

Each generation projects both spellings to the same LSX and 401 identical
Rust bytes. Rustc links the **stored** Stage 2 output directly with a driver
that checks 49 pairs including signed extremes. Both stages reject changed
keys, unmatched delimiters, an unsupported operator, a changed binding name,
wrong literals, mixed spelling and truncation. The projector compares supplied
keys with frame fields. The host independently rejects a changed body under
matching keys, a stale query or a different version before projection.

Whole-package compilation remains sealed. Both stages reject the independent
package bundle. [The archive reader](../../src/server/bootstrap_package_runtime.rs)
checks every sealed file and [the entry builder](../../src/server/bootstrap_package_entry.rs)
selects the member roster, native symbols, exact call tickets and supported
ABI from the compiler build. Accepting another archive would require its own
authenticated member and provider selection, signature and call tickets
and a supported entry ABI. This change adds no such package authority.

## Authoring

Use fresh paths for each phase. The stock launcher is an intermediate
comparison. Only the hosted launcher is selected in this publication.
The stock helper remains the comparison input. In a fresh File store
[hosted publication](../../build/server/tests/current_compiler_guard.py)
stages its 34 named dependencies in call order. It replaces the operand guard
and its row projector, then authors the launcher against the new owned frame.
The other 32 implementations keep their identities. The authoring controls
check both literal branches against the counted writes, run 32 native operand
cases and 192 wrong-width cases, and reject five altered guard proposals.
Preserve the generated archive and its exact verification run records.
A new authoring run can have different timestamps and physical seals.

```sh
cargo build --locked --manifest-path draft/build/library/Cargo.toml --example owned_linux_launcher
python3 -B "$tests/current_compiler_catalog_e2e.py" prepare "$server" "$work/base"
LLMLANG_ACTIVE_RENDERER_PACKAGES="$work/base/catalog/packages" \
LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$work/guard.txt" \
  cargo test --manifest-path "$manifest" --locked --lib \
    active_frame_renderer_vector_links_use_verified_current_publications -- --ignored
python3 -B "$tests/bootstrap_current_unified_regenerate.py" compiler \
  "$server" "$work/stock" "$work/base" "$work/guard.txt"
python3 -B "$tests/current_compiler_catalog_e2e.py" publish "$server" "$work/hosted" \
  --intermediates "$work/stock" --launcher-tool draft/build/library/target/debug/examples/owned_linux_launcher
python3 -B "$tests/current_compiler_catalog_e2e.py" check "$server" "$work/replay" \
  --stage0 "$stage0" --authored "$work/hosted/receipt.json"
```

## Four verified inputs in a separately sealed self-build

Use the same tools as above from the repository root with a fresh output
directory. This is one Linux x86-64 File O0 comparison.

```sh
python3 -B draft/build/server/tests/current_compiler_widths_e2e.py \
  "$bin/llmlang-server" "$work/widths" --stage0 "$bin/llmlang-stage0" \
  --self-build-linker draft/build/library/target/debug/examples/link_bootstrap_owned
```

Ordinary MCP publishes and restores a disposable `scalar_inputs` package.
Its four exact stored bodies become additional public members of a temporary
compiler version **before** the archive is sealed. The same implementations,
signatures, semantic bodies, named bytes and contracts must survive a second
publication and Git restore. The [comparison receipt](../../build/server/tests/fixtures/compiler_widths.json)
pins the two package versions, scalar verification query, both sets of body
and public refinement obligations, shared call obligation, selected members
and Rust output. The build records the physical seed and handoff digests in
`selfbuild/receipt.json` for that run. Publication metadata can vary.

The existing hosted callable route supports these typed forms. Stage 1
rebuilds all 39 selected members and Stage 2 must reproduce the concatenation.
The original 35 emissions retain their existing digests. Both stages also
emit the four members separately from the sealed bundle. Each native driver
checks every U8 input pair for `byte_step` and the exact reverse-argument
call in `step_reverse`, plus 64 pairs each for U64 absolute difference and
I32 maximum. Reordering arguments fails the caller contract. Changing them
under the old archive identity also fails admission.

This exercises a direct implementation and required-contract ticket inside
one selected compiler version. Neither compiler accepts the independent
package as a new compilation unit. Supporting that would still require the
separate authenticated archive and entry ABI described above. The scalar
proofs are verified, the composed package remains partially verified and
the native compiler build remains unchecked. No compiler source, runtime
authority or maintained package selection changes.

## Can the original archive interface select a second package?

**No for the current hosted archive ABI.** Reuse both sets of Stage 1
and Stage 2 executables above. The [boundary check](../../build/server/tests/current_compiler_archive_boundary_e2e.py)
uses ordinary MCP publication and Git restore. It takes no Stage 0 or
self-build linker argument and never rebuilds either compiler.

```sh
python3 -B draft/build/server/tests/current_compiler_archive_boundary_e2e.py \
  "$bin/llmlang-server" "$work/check/selfbuild" "$work/widths/selfbuild" "$work/boundary"
```

[ADR-016](../../adr/016-compiler-bootstrap.md) places runtime support in
the trusted build chain. [ADR-039](../../adr/039-unified-compilation-and-contract-verification.md)
retains the direct implementation and required contract. [ADR-069](../../adr/069-package-verification-run-history.md#proof-cache-admission)
requires current applicable obligations and evidence. None defines a
transfer from a verified publication to a running compiler's member list.

* [Entry construction](../../src/server/bootstrap_package_entry.rs) resolves
  the import closure and embeds the root version, file sizes and digests,
  dump paths and selected root members. Dependency files are also pinned.
  Their presence does not select dependency functions for emission.
  For the direct scalar call, `vector_ticket` requires a unique provider
  and a checked native source symbol. `call_ticket` binds two 64-byte pins,
  18 bytes of ABI information and a bounded qualification field in 242 bytes.
  The bytes carry no independent proof or package authorization.
* [Dispatch](../../src/server/bootstrap_package_runtime.rs) rejects the
  private selector on argv. Public emission matches version, name,
  implementation, scope and all pinned files. Single-directory compilation
  uses those same files and the compiled roster. Extra files grant no
  members. [Record admission](../../src/server/bootstrap_package_member.rs)
  checks stored ranges, hashes, identity fields, named source and prototype.
  Only the adapter supplies the member's authority to the hosted branch.
  Stock projection commands do not select another archive.

The test holds the `capacity` implementation fixed across both compiler
versions. Each generation emits it under its own seal and rejects the other
version and the other files independently. A valid four-member package
with its own index fails even though its functions exactly match the four
added records. Placing it beside the 35-member bundle leaves `capacity`
usable and cannot add `step_reverse`. Only the 39-member seal emits those
four members for the native driver. A fresh publication under the same
39-member VersionHash changes only the verification run dump and index.
The seal rejects even that change, as well as run records transplanted
from the independent proof context. These are file comparisons. Supplying
genuine or forged receipt paths as extra arguments fails the arity check.
The executable does no independent receipt verification.

## Separately verified scalar input

The owner accepted this restricted input on 26 December 2026. The
`verified-scalar-host` feature adds one Linux x86-64 MCP tool,
`emit_verified_scalar_unit`. The original executable cannot authenticate a
second input. A one-time installation links a new **host adapter** to each
already generated 35-member Rust unit. It renames only the outer Rust
entry, delegates existing commands to it and preserves the original archive
seal and private-selector refusal. No compiler-owned declaration changes.
The pair is frozen before any test input is published. There is no per-input
rebuild, seed invocation or change to the compiler catalog.

From the repository root, use the checked File O0 directory above and the
same pinned toolchain. The Cargo JSON stream identifies the exact Rust
dependencies of the adapter. Use a fresh destination.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline \
  --manifest-path draft/build/server/Cargo.toml --features verified-scalar-host \
  --bin llmlang-server --message-format=json > "$work/host-build.jsonl"
python3 -B draft/build/server/tests/current_verified_scalar_e2e.py \
  draft/build/server/target/debug/llmlang-server "$work/check/selfbuild" \
  "$work/host-build.jsonl" "$work/verified"
```

### Admission and handoff

The [installer and replay](../../build/server/tests/current_verified_scalar_e2e.py)
check the original seed, prepared runtime, owned source and unchanged
631,525-byte self-emission. The trusted operator supplies absolute compiler
paths in `LLMLANG_VERIFIED_STAGE1` and `LLMLANG_VERIFIED_STAGE2`, with
matching hashes in their `_SHA256` companions. The installer records these
hashes and the embedded MCP executable digest in `frozen.json`. A new host
executable requires a new installation. Protect the executables, controls,
environment, dependency artifacts, filesystem and process namespace as
part of this single-principal deployment. This assumes a trusted Linux
kernel and procfs, normal credentials and no debugger, privileged credential
forgery, loader injection or control over the trusted processes.

1. MCP accepts only `package_name`, `expected_version_hash`, `stage`
   (`stage1` or `stage2`), `target` (`linux-x86_64`) and optionally the
   previous `expected_unit_digest`. The last field checks equality and
   confers no authority. The [host](../../src/server/verified_scalar.rs)
   restores the live publication and checks it against the immutable
   catalog selection. Verification and encoding use that same in-memory
   program. No input path, Rust source or user-supplied receipt enters
   the compiler. The snapshot digest commits to the restored program
   including run history. Physical container encoding is outside this
   digest. File and SQLite both use the live SPG publication. The host
   repeats [the stored program comparison](../../src/server/publication_storage.rs)
   after output validation. It detects a replacement present at either
   check. The worker receives immutable bytes and never reopens the store.
   These checks do not lock out external writers between observations.
2. Require complete current verification and reproject every body, public
   refinement and call obligation on a private copy with the ordinary
   recorder. Require current verified outcomes and matching historical
   evidence for all IDs. The [recorder](../../src/server/verification_runs.rs)
   supplies the current toolchain digest and verification contexts.
   The evidence includes the language registry and actual query digest.
   Cache counters stay outside the receipt. Reject empty rules, unchecked or partial evidence,
   additional tables, imports, nonportable bindings and program entries.
   [The unit format](../../src/server/verified_scalar/unit.rs) admits two
   through four uniquely bound functions with two same-width parameters
   named `left` and `right` and the same result type, U8, U64 or I32.
   Leaves use the exact stored comparison and guarded return grammar.
   Exactly one member calls a selected leaf with reversed parameters.
3. The unit digest covers ordered binary fields for the package, compiler
   version, package version, snapshot, evidence, v2 profile and declared
   member count, followed by each name,
   implementation, contract, interface, signature hash, body hash, signature
   text, named digest, named bytes and authority. Scope is fixed to portable.
   A closed member roster supplies the symbol definitions. The existing
   242-byte direct-call ticket binds the implementation, identical required
   and provided contract and scalar ABI. No external symbols qualify.
4. The server checks and launches the opened compiler image with empty
   environment and a private Unix datagram pair. The [channel](../../src/server/verified_scalar/channel.rs)
   checks the creating parent's credentials and pinned executable around
   a fresh 32-byte challenge. The host checks the challenge sender against
   its spawned child PID, UID and GID and rechecks the running image.
   The response binds that challenge, protocol, target, actual compiler
   image digest, unit digest and immutable unit. The receiver requires
   the socket creator's kernel-supplied credentials on the response.
   The digest checks integrity. Peer identity comes from Linux. No v1
   fallback is available. Truncation or packets above
   32 KiB fail. Both ends validate the complete unit before the adapter
   invokes the [existing hosted branch](../../src/server/verified_scalar/adapter.rs).
5. The host applies 15-second socket timeouts and a separate 15-second
   collection deadline. It drains nonblocking pipes with a 64 KiB stdout
   limit and refuses any stderr. Handshake or collection failure triggers
   child termination and wait. Both EOFs and successful exit are required.
   The host's `check_output` consumes the exact ordered Rust bytes for
   every signature, branch, operand, checked subtraction, overflow error,
   selected direct call and propagation. Extra bytes or missing members
   invalidate the entire result. Only the original output is returned.
   The source proof covers LLMLang. The compiler, adapter, Rust runtime and
   toolchain retain their previous trust status. This is not a theorem of
   emitted Rust equivalence.

### Focused evidence

| Independently restored unit | Current verified obligations | Identical emitted bytes | Native assertions per generation |
|---|---:|---:|---:|
| `scalar_inputs` | 9 | 1,096 | 131,200 |
| `ordered_gap` | 5 | 542 | 162 |
| Same-name replacement | 5 | 541 | 162 |

The second unit returns `right - left` when `left < right` and `right`
otherwise. The replacement returns `left` on that second branch and
updates its contract and the reversed caller. Neither executable embeds
any of the eight implementation IDs. Each store replays A/B/A, rejects
a valid but uninstalled same-name replacement and then imports it with
the exact previous version. Both selected implementation IDs, the call
edge and all five verification contexts change. Stage2 checks the new
Stage1 receipt after reopening. The test compares the exact results of
both stores in `inputs-test/results.json`.

The harness corrupts disposable live function, binding, obligation and
run tables individually. Each request fails without Rust. By contrast,
misplaced [local proof receipts](../../src/server/proof_receipts.rs) must
cause cache misses. The harness checks two misses, renewed solver work
and unchanged evidence on recovery. Per-store `cache.json` records A and B
cold and warm, A again, replacement, reopen and recovery in that order.
The existing trusted local cache boundary still applies.

Run the credential, framing, cleanup and output controls separately.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --offline \
  --manifest-path draft/build/server/Cargo.toml --features verified-scalar-host \
  --lib -- verified_scalar::
```

The tests include a sibling holding the correct endpoint, wrong image or
nonce, short and oversized challenges, packet and ticket mutations,
missing symbols, altered arithmetic and reversed call order, trailing
bytes, failed exit, stderr, excess output and a stalled child. They cover
the direct trusted child only. General package compilation, imports,
program startup and additional runtime authority remain outside this route.
