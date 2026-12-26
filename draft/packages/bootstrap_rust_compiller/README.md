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

The 35 functions have 63 stored obligations and 10 verification runs.
One [frame-layout certificate](../../reports/implementation-073-075-frame-offsets.md)
covers the selected scan's bounded arithmetic and exit condition.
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
is 814,449 bytes. The two resulting processes each emit the same 631,525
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
imports the maintained packages into fresh File and SQLite stores.
It verifies after import, after reopen and with misplaced receipts. It needs no compiler rebuild. Its `proofs.json`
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
| `field_end`, `scan`, `quoted_pin`, `read_decimal`, `operator`, `binary`, `operand_guard`, `call_operands` | Eight scoped `VERIFIED` parser source checks. See the assumptions and observed token inputs below. |
| `reserve_output`, `convert_reserved_output` | No standalone behavioral claims for allocation success, failure or ownership transfer. |
| `authenticated_source`, `command_dispatch`, `command_full`, `command_leaf`, `command_multi`, `emit_join`, `emit_offset`, `emit_read`, `emit_validator`, `guard_dispatch`, `guard_rewrite`, `project_call`, `rewrite_launcher`, `rewrite_prefix`, `rewrite_renderer`, `row_projector` | Sixteen scoped `VERIFIED` projection steps. Whole transformation and output equivalence remain open. |

Only the two allocation helpers remain in `no_behavioral_obligations`.
The 92 linked edges comprise 53 internal and 39 stdlib calls. All internal
edges and nine stdlib edges have stored call-compatibility rows. Of these
62, 59 require an empty contract and have no stored outcome. Two historical
runs each cover the other three edges. `project_helper` to `append_bytes`
is `VERIFIED`. Both `main` and `run_frame` to `io.read` are
`PROVED_UNDER_ASSUMPTION`. The selected `builtin__syscall` boundary is
`ASSUMED`. The remaining 30 linked edges have no such stored row. These
are 16 vector clones, 13 vector extensions and the renderer append checked
in its own capacity evidence.

### Linux projection and write decisions

The [sixteen checks](../../src/server/emission_proof.rs) concern the
selected Linux x86-64 bodies in this package. Each job checks the exact
ImplHash, semantic body, signature, scope and empty contract. The retained
named text must project back to that body. The extractor reads typed
expressions and call arguments at fixed program points in these pinned
bodies. It submits a counterexample query for each local relation.
A changed implementation cannot inherit the job by name or signature.

The reference layouts follow the [documented five-byte records](../../build/server/tests/fixtures/bootstrap_rust_compiller/README.md#historical-frame-formats-and-projection-checkpoints)
and [two-row projection](../../build/server/tests/fixtures/bootstrap_rust_compiller/README.md#project-a-canonical-pinned-call-into-lsc).
In particular, the input fields have little-endian lengths. The LSC
helper length and the four bytes of a numeric constant are big-endian.

A `VERIFIED` result here is a **local lemma**. Inputs are live typed
slices and bindings on entry to the indicated block. Slice equality,
matching prefixes, successful parser outputs and decoded fields are
observations where used. The exact implementations of the eight parsers
have separate scoped checks below. No empty caller contract supplies a
parser result, a valid loop invariant or successful allocation. The
checks place no restrictions on calls through the public interfaces.

| Program points | Relation and boundary |
|---|---|
| `guard_dispatch`, `command_dispatch`, `command_full`, `row_projector` | One field step with `0 <= cursor <= n < USize::MAX`. The observed end is either `n + 1` or in `[cursor + 4, n]`. Fields 0, 2, 3 and 6 require 64 lowercase hex bytes. The check covers the byte predicate and takes the all-bytes result as an observation. After eight decoded fields, the gate requires exhaustion, matching implementation, contract and both signatures, and x86_64/linux for mode 4 or two empty fields otherwise. Selection uses body 1 and source signature 7. |
| `command_dispatch`, `command_full` | Cross-check the exact 20 distinct implementation literals in the selected full handler. With full mode off only zero-based cases 3–5 and 8–14 route directly to it. With full mode on all 20 do. Only case 0 selects launcher mode 4 inside that handler. This does not certify downstream body acceptance. |
| `project_call` | Fourteen-field step under the same end premise. Pin fields are 0, 2, 3, 6, 8, 9 and 12. On entry to the successful construction tail the requested LSC bytes encode two LSW records with a 19-byte first unit, the selected helper operation, ordered caller arguments and final operation. |
| `emit_read`, `emit_offset`, `row_projector` | After the respective guards, compare the complete ordered constructor and append arguments against LSR fallback, LSX offset and LSX guard layouts. Dynamic octets are arbitrary live array entries. This checks which entry goes where, independently of whether an earlier parser populated it correctly. |
| `emit_join`, `emit_validator` | Given valid 256- or 512-byte link tables, the requested name components use consecutive 64-byte implementation and contract windows. Join uses offset, read, read in that order. Validator checks an arbitrary wrapper slot 0–3. |
| `rewrite_prefix` | Strictly more than 13 bytes and the exact scalar prefix are required. The requested replacement orders implementation before contract and keeps the nonempty suffix. |
| `authenticated_source`, `command_leaf`, `command_multi`, `guard_rewrite`, `rewrite_launcher`, `rewrite_renderer` | At a replacement decision after any skip, with `0 <= unchanged <= at < limit <= USize::MAX`, use actual table widths and counts. A fitting equal prefix advances by its positive width, partitions the remaining span and cannot cross the limit. Exhausting the table advances by one. This leaves quoted-region scanning, table semantics, splicing and whole-loop induction open. |

The [caller map](../../build/server/tests/current_compiler_emission.py)
checks 15 incoming edges. `main` calls the two dispatchers, `project_call`,
`rewrite_prefix` and `row_projector`. The command dispatcher calls full and
multi, full calls leaf, and the guard dispatcher calls its rewrite. The
row projector calls four emitters and two rewriters. `authenticated_source`
has no incoming edge in this selection. Every incoming edge retains the
empty requirement and its exact call-compatibility identity. The ledger
also checks every outgoing edge. The 16 vector copies and 13 extensions
have no stored behavioral result. The lemmas concern requested bytes on
the normal path, leaving allocation, successful writes, ownership and
whole-output equivalence open.

The remaining two functions without a local obligation are
`reserve_output` (fallible allocation and error mapping) and
`convert_reserved_output` (consumption of a live allocation and transfer
into a vector). Neither has a selected internal caller. The runtime and
allocator must still establish those resource effects. No receive or
write loop changed. An interrupted attempt without transfer advances no
offset. A later failure need not undo previously written bytes. Eventual
progress and termination remain unproved.

The solver test checks all 16 original conditions, asks for a countermodel
to a mutated condition in each, and refuses 16 wrong rows at the retained
keys. For four frame constructors it also changes a live byte index in
the typed body. Admission rejects the stale identity. Calling only the
extractor on that altered tree in the test yields a layout counterexample.

Run these checks with

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --offline \
  --manifest-path draft/build/server/Cargo.toml --features verified-scalar-host \
  --lib -- emission_proof:: --include-ignored
```

The [native oracle](../../build/server/tests/fixtures/compiler_emission_oracle.rs)
links the original digest-checked 16 members and eight parser dependencies
with the existing vector runtime. Its 7,151 comparisons include every
truncation of 16 guard rows, changed identities, both call orders,
signed fallback encoding, quoted text, and mutation of each of the 256
join link bytes. All 33 rows of the digest-checked historical functions
fixture are byte inputs. The test fixes the ten unconditional and eight
full-mode rows found there, checks both dispatch modes and rejects changed
provider inputs. The other two full-handler keys are absent from this
fixture. The archived validator uses `Usize` and is rejected. A separate
test vector using `USize` checks the four ordered symbols and mutation
of each of the 512 link bytes. No archived function or returned text is
compiled by that test. These finite observations remain unchecked.

### Conditional byte composition for the selected helpers

Run the [composition check](../../build/server/tests/current_compiler_composition_e2e.py)
against the existing Linux File O0 self-build and a new output directory.

```sh
python3 -B "$tests/current_compiler_composition_e2e.py" "$server" \
  "$work/check/selfbuild" "$work/composition"
```

**Claim.** For the exact rows below, under the premises below, the sequence
requested at the launcher output is byte-for-byte equal to the reference
Rust definition. On a successful conforming transfer this is also the
sequence sent by that invocation. The proof covers the following finite
inputs, with no quantification over other source programs.

| Input to the selected compiler | Projected bytes | Renderer appends | Final bytes |
|---|---:|---:|---:|
| Current `capacity` | 39 | 49 | 401 |
| Current `stride` | 79 | 115 | 701 |
| Current `signed_read` | 24 | 35 | 399 |
| Current `layout` with selected stride and reader | 949 | direct join | 1,075 |
| Verified `held_guard.spare`, submitted spelling | 39 | 49 | 401 |
| Same binding, restored named spelling | 39 | 49 | 401 |

The test imports the exact compiler and provider graph on File and SQLite
and checks the ledger above, including the named ASTs, selected bindings,
caller requirements, scoped verdicts and linked Rust evidence. It also
authors, verifies, publishes and restores the [independent guard](../../build/server/tests/fixtures/compiler_independent.json)
on each store. It pins the source, contract, public refinement, query and
both wire encodings. A matching key supplied alongside arbitrary text
cannot substitute for this host check.

The commands use the existing eight-field row encoding, including two
signature fields, portable scope and the selected source signature.
`project-helper` uses mode 3 with no callee (255).
`project-span-helper` uses mode 5 and exactly two implementation/contract
pairs in stride then signed-read order. The outputs name those exact
symbols with the selected Option-returning Rust signatures. These paths
do not use the separate scalar adapter's 242-byte callable tickets.
That adapter enters the launcher's internal callable branch. See the
[conditional scalar byte equivalence](#conditional-scalar-byte-equivalence)
check below for its separate correspondence evidence.

**How the check composes the evidence.**

1. The [finite checker](../../build/server/tests/current_compiler_trace.py)
   interprets the selected typed statements, including nested calls, bounds,
   checked values, conditionals and loops, on the exact input bytes.
   Each visited call uses its selected edge and required contract. It
   independently checks little-endian cursor boundaries and exact exhaustion.
   The launcher and project-helper have compact semantic records. Their
   checked linked receipts, command guards, selected operands, capacities
   and ordered writes supply the outer composition. This is an extracted
   model at those boundaries. The rest of the launcher remains outside it.
2. Compare the constructed records with independent LSX and LSR layouts.
   Evaluate validation, layout and rendering on that actual result.
   Compare every requested span with its corresponding interval in the
   [independent renderer](../../build/server/tests/bootstrap_renderer_reference.py)
   or the join template. Check concatenation in Z3 using two hex digits
   per byte. Reordering adjacent noncommuting chunks or shortening the
   final chunk gives a counterexample. The preflight query checks the
   capacity subtractions for any valid initialized prefix and nonempty
   suffix fitting the 164,931-byte scratch owner.
3. The [append step](../../build/server/tests/fixtures/compiler_append_step.smt2)
   preserves the initialized prefix and correct byte at an arbitrary
   position for any copied subprefix. Complete appends instantiate the
   checked concatenation. Each of 297 renderer requests and 25 helper
   writes is also tested with failure before that request copies bytes.
   A fault after partial progress may leave private bytes initialized.
   The failure branch never offers that private result to stdout.
4. The [transfer step](../../build/server/tests/fixtures/compiler_transfer_step.smt2)
   uses the selected `write_all` suffix, zero initial count, ordinary
   writer and interrupted-error mapping. A positive count bounded by the
   remaining length extends the sent prefix by exactly that count. EINTR
   without transfer leaves the offset unchanged. Other errors preserve
   prior progress and report the transferred count. Successful loop exit
   implies the full length. Nothing here ensures eventual progress.

A separate `project-emitter` control uses the historical renderer row
as inert bytes, with the two current provider pins. The typed rewrite
loop's 236 requests agree with independent quote-aware substitutions
over all 10,698 output bytes. This control confers no current behavioral
contract on the historical renderer. Its text is never compiled.

The two stores reproduce the same sorted JSON evidence digest
`2d0d9fcc793fcfd58a1e02f2e5b69d1bf337bd611087428acbeb60ddb305d89f`.
The harness rejects changed proof identities, body indices, literal tables
and write order. Each frozen generation independently checks seven
positive cases and 34 refusals. A Linux driver links only the five distinct
selected Stage 2 helper definitions and checks 1,386 results. These native
observations remain unchecked.

**Premises and gaps.** The checker, solver, retained semantic projections,
linked boundaries and host selection are trusted for this comparison.
Assume exact successful input delivery through EOF, live disjoint storage,
successful reservation and ownership conversion, conforming vector copies,
appends and stdout transfers without interleaving. No allocator, kernel,
ownership, retry or termination contract is added. The checker does not
establish semantic preservation of arbitrary emitted Rust, equivalence
of the native toolchain, or a general source-to-output theorem. Its
evidence is external to the MCP ledger and does not promote the compiler
above `PARTIALLY_VERIFIED`.

### Parser source checks

The [parser jobs](../../src/server/parser_proof.rs) admit exactly eight
portable implementations in the maintained selection. Each job validates
the implementation, signature, semantic body, supplied contract and named
form. The two leaves must equal their complete typed projections. The six
consumers pass through the [closed form and call checks](../../src/server/token_guard.rs).
Their nine local provider edges use the empty requirement. Result assembly
requires the exact scanner, quoted-pin and operator proofs in dependency
order, including when a local solver verdict was cached.

The [verification conditions](../../src/server/parser_proof/) establish
**local relations** for valid typed slices with input length `n < USize::MAX`.
This makes the rejection sentinel `n + 1` representable. No caller acquires
that precondition or a new public guarantee. The ledger independently
checks 25 incoming call edges to these bodies, including the nine internal
to this group. Their empty requirements supply no parser postconditions.

| Exact body | Checked relation and scope |
|---|---|
| `field_end` | The four guarded header reads decode a little-endian U32. Compare the actual AST shift sum with a base-256 fold. A complete payload returns its exclusive end. A short header or payload returns the sentinel. |
| `scan` | An arbitrary whitespace step on space, tab, CR or LF advances within the input and decreases the remaining length. At loop exit the window must fit and compare equal. Check the two AST byte-range sets for rejection after an ASCII word-ending token, including a following high byte. An invalid cursor remains invalid. |
| `quoted_pin` | After the scanner accepts the opening quote, the same source guard must protect the closing-byte read and the 64-byte comparison. The expected slice must have length 64 and equal those bytes. This helper does no independent hex validation. |
| `read_decimal` | One arbitrary decimal fold step from a prefix value in 0 through I32 maximum, overflow cutoff before continuing, progress, canonical zero and adjacent `_i32` suffix. The four source shifts and stores reconstruct the accepted value in big-endian order. Rejections precede the stores. |
| `operator` | The typed scanner branches select the first non-space byte if it is `+`, `-` or `*`. Otherwise the result is zero. |
| `binary` | A nonzero result requires the complete token chain, a recognized operator and exact exhaustion after whitespace. A zero result can also represent an invalid operator. |
| `operand_guard` | Check an arbitrary slot transition in each of the two fixed loops. The second operand requires a closing parenthesis in the stored form. Each write selects zero for the first match and one on the fallback path. |
| `call_operands` | Check the ordered implementation and contract matches, two argument slots and the operator slot. Success requires both delimiters, the remaining tokens, a nonzero operator and exhaustion. |

The checks use the existing typed forms for control flow, aliasing,
literal order and placement of writes. SMT takes slice equality, token
matches at reached cursors and the consumed prefix as observations.
The scanner and decimal checks concern arbitrary steps and exits. They
do not certify a full source language, complete rendering equivalence,
or termination of the compiler. Both operand writers can overwrite slots
before a failed parse. A wrong output width returns before writes. No
allocator, process, I/O, retry or progress premise changes. In particular
no assumption of eventual write completion follows from parser progress.

The [replay](../../build/server/tests/current_compiler_parser.py) authors
the exact eight named bodies on File and SQLite, checks identical ImplHash
values and compares every query with the complete compiler ledger.
The isolated selection at
`319e5d98e54c777d691b6b97eb51b94c4a4d69337191f76ab934883a505f1a83`
is a test control. No catalog row is added. Each store runs eight fresh
queries, reuses eight verdicts, commits and reopens, then rejects eight
source edits and two wrong pins. Moving intact receipts to the wrong keys
causes eight fresh checks. Run the solver mutation and provider controls with

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --offline \
  --manifest-path draft/build/server/Cargo.toml --features verified-scalar-host \
  --lib -- parser_proof:: --include-ignored
```

The optional [Linux oracle](../../build/server/tests/fixtures/compiler_parser_oracle.rs)
uses the checked self-build emission and verifies all eight member digests
before linking. Its 79,368 comparisons include all byte pairs at the scanner
boundary, missing closing quotes, decimal range and byte order, both guard
spellings, wrong pins and outputs modified on failure. These are finite
observations of the original unchecked native output.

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

On both stores the integrated workspace reused eight local verdicts and
ran 25 queries (capacity, eight parsers and sixteen projection steps).
Restarting with the same toolchain and process environment reused all 33
local verdicts with zero solver calls. The selected CString provider
now replays a certificate bound to the current trap assumption.
Rotating the 30 local receipts (five from import and 25 from
verification) among the wrong keys forced 30 checks, including every projection lemma. In all three phases the
selected stdlib append certificate was independently replayed against
the current body, obligation and query. The current ledger digest is
`0e80093ad90339202f5f54577f3188a18436d29a44f79daffd78243fdfe58c63`.
The previous runtime assumption, frame query and linked digests gave
`7e9af3b6d3b444925773db398e53a75b1bb73e6b38acaa9ba58203c86262adfd`.
The earlier digest
`08f4b39b3ec5ca065cd38c806c2697d87863f048300898bff4bfdfb0b8426a92`
belongs to the standalone local proof run before downstream certificate
replay.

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

## Standalone checked Rust seed

For the maintained Linux x86-64 compiler and its three providers, build
the two host tools with the prepared Rust 1.85.1 dependencies and solver
tools. From the repository root, use a fresh output path.

```sh
export RUSTUP_TOOLCHAIN=1.85.1
target=$(mktemp -d)
cargo build --locked --offline --target-dir "$target" --manifest-path draft/build/library/Cargo.toml --example link_bootstrap_owned
cargo build --locked --offline --target-dir "$target" --manifest-path draft/build/server/Cargo.toml --features verified-scalar-host --bin llmlang-stage0
python3 -B draft/build/server/tests/current_compiler_rust_seed_e2e.py \
  "$target/debug/llmlang-stage0" "$target/debug/examples/link_bootstrap_owned" "$target/run"
```

The [directory check](../../build/server/tests/current_compiler_rust_seed_e2e.py)
clones the actual Git package inputs, derives the root publication and
binding selection from their stored records, and constructs the checked
Protobuf bundle. It also rejects an incomplete binding list and checks
that all three executables refuse a changed provider without writing Rust.

For an existing checked bundle and explicit binding selection, run the
[rebuild driver](../../../tools/bootstrap/rust_seed_rebuild.py) directly.
Use a new output path and keep it outside the bundle.

```sh
python3 -B tools/bootstrap/rust_seed_rebuild.py "$target/debug/llmlang-stage0" \
  "$target/debug/examples/link_bootstrap_owned" "$target/run/bundle" \
  "$target/run/selection.json" "$target/rebuild"
```

The driver asks Stage 0 for `--binding-selection FILE --emit-bootstrap-seed`.
The JSON response contains `rust`, `entry_point` and `bootstrap_package_entry`
from the same checked emission. Without the final flag the CLI still
writes plain Rust. The driver compares the physical archive inventory and
seed digest with this entry, prepares the runtime, and builds Stage 1.
Stage 1 and Stage 2 each receive the bundle directory as their sole
argument. Their unmodified stdout becomes `owned.rs` for the next link,
alongside the extracted `runtime.rs`. Each link checks the compiler-owned
roster and hosted commitments and records rustc dependency inputs.
The final executable must emit the same bytes from the same directory
before the driver writes `rebuild.json`.

This route needs no MCP daemon, saved compiler output or prior link
receipt. It trusts the Rust seed, runtime extractor, provider support,
archive reader and host tools. It checks same-revision source consistency
within the sealed hosted profile. It does not establish arbitrary package
admission, native binary reproducibility or a self-hosted runtime.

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
Rust was 814,449 bytes, the prepared runtime 194,510 bytes and the owned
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
dependencies of the adapter. Use a fresh destination. The HTTP replay
requires Python `jsonschema>=4.18,<5` for Draft 2020-12 validation.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline \
  --manifest-path draft/build/server/Cargo.toml --features verified-scalar-host \
  --bin llmlang-server --message-format=json > "$work/host-build.jsonl"
python3 -B draft/build/server/tests/current_verified_scalar_e2e.py \
  draft/build/server/target/debug/llmlang-server "$work/check/selfbuild" \
  "$work/host-build.jsonl" "$work/verified"
```

The replay reads the live `tools/list` schemas on each daemon. It checks
requests, compares JSON text with structured content on success and
validates the complete response including required `cache_stats` before
separating counters for cold and warm comparisons. Refusals must match
the advertised `ToolError` in metadata and text and omit structured success
content. Negative controls cover malformed requests, stale well-formed
digests, missing counters, invalid nested counts and unexpected fields.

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
   previous `expected_unit_digest`. Omit it for a first request. An explicit
   `null` is invalid. The last field checks equality and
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

### Conditional scalar byte equivalence

Reuse the frozen installation above. The [composition test](../../build/server/tests/current_scalar_composition_e2e.py)
authors fresh inputs after freeze and runs both backends. The output directory
must be new. The test never regenerates a compiler module.

```sh
python3 -B draft/build/server/tests/current_scalar_composition_e2e.py \
  draft/build/server/target/debug/llmlang-server "$work/verified" \
  "$work/host-build.jsonl" "$work/scalar-composition"
```

For the three publications in the table, condition on the authenticated
snapshot, exact verified bindings, successful allocation and conversion,
ordinary Rust slice and checked integer operations, and successful delivery
of the complete output. Under those premises the finite replay checks the
following equality for each unit. The ordered bytes from the pinned callable
branch equal the concatenation of the independently specified member bytes
and the host-accepted output of each frozen generation. The input unit
digests are recomputed from the named Git records and current evidence,
including run-dependent snapshot identities. See `composition.json` for
the packet and output digests and the checked query identities.

* **Source correspondence.** The test reads the named launcher
  `44a576484edf27d873af343bbecd606148f94f671c6a5f1b2936f7589ab6c233`
  from the maintained archive. It pins the full text and its 68,232-byte
  internal callable branch. A [private probe](../../build/server/tests/fixtures/compiler_scalar_probe.rs)
  compiles that branch as Rust with trace observations and bounded stand-ins
  for allocation and I/O. It runs only embedded fixtures. It compares frame,
  stream, start, end and text for all 238 tokens against an independent
  lexical specification. The call in each unit resolves at offset zero of
  its single ticket. It compares 314 nonempty emitted pieces against the
  expected 2,179 bytes and checks the actual Rust unit parser and host
  output checker. Six separate launcher mutations per unit perturb token
  length, required contract comparison, subtraction, error kind, byte
  cursor and member cursor.
* **Local solver checks.** For each permitted roster length 2 through 4,
  sorted names, unique implementation pins and one caller, the first
  implementation match followed by leaf, contract and ABI checks selects
  exactly the eligible member or refuses. Integers represent equality
  classes of complete fields. The four-field frame cursor visits those
  positions in order. Other queries check the initialized append step,
  concrete piece and member concatenation, guarded U8 and U64 differences,
  propagation of either outcome of the reversed call, and the host's
  ordered prefix consumption with exit and final snapshot checks. I32
  only selects a maximum here. The model permits errors from an abstract
  callee. The verified examples do not require an actual overflow.
  Mutated queries must admit counterexamples.
* **Withholding.** The parser rejects all 6,200 strict packet prefixes and
  762 additional edits, including changes at every authority byte. The
  checker rejects every strict output prefix, every single-position low-bit
  change and trailing data. Denied reservation, failure before each byte
  push and a truncated final body leave the probe's private sink empty.
  A failed write can put a prefix into the host pipe. The host discards
  failed children’s output, and checks completeness even on successful
  exit before publishing any Rust. The separate supervision tests above
  exercise the real process boundary.

These solver checks and finite source replays supply no new production
verdict. They rely on the source correspondence of the instrumented Rust
subset, the trusted adapter, the host and the runtime. General lexer and
renderer equivalence on arbitrary inputs, allocator ownership and eventual
I/O progress remain open. The installed compiler's own proof ledger and
the unchecked status of native execution are unchanged.

### Scalar grammar and conditional rule checks

The [rule checker](../../build/server/tests/current_scalar_rules_e2e.py)
reuses the same frozen pair and Cargo artifacts. Use a fresh output directory.

```sh
python3 -B draft/build/server/tests/current_scalar_rules_e2e.py \
  draft/build/server/target/debug/llmlang-server "$work/verified" \
  "$work/host-build.jsonl" "$work/scalar-rules"
```

**Domain.** Under the host checks above, the named source has just these
productions. Spaces and parentheses in the templates are literal. A pin
is exactly 64 lower-case hexadecimal digits. Each signature uses one type
throughout. The two branch operands are chosen independently.

```text
T          = U8 | U64 | I32
signature  = (left: T, right: T) -> T
yes        = left | right | (right - left)
no         = left | right | (left - right)
leaf       = { if (left < right) { return yes; } return no; }
caller     = { return call("implementation", "contract", right, left); }
```

The single caller needs a matching selected leaf, contract and ABI. The
remaining members are leaves. Neither the wire grammar nor the probe
authorizes any package. In particular, the ordinary MCP checks still have
to prove the actual submitted body and contract. Signed subtraction can
overflow on this syntactic domain.

**Rule argument.** The tokenizer starts on byte zero with no tokens.
The partition checker covers each production with maximal words, single
punctuation, skipped spaces and complete quoted pins. It checks the next
byte where a compound operator could start, including the two distinct
tokens in `->`. A symbolic step consumes one byte, stays within the current
interval and decreases the remaining length. Within a quoted pin, every
interior byte is printable and cannot escape or terminate the literal.
The closing delimiter occurs at offset 65. At a token boundary the count
is bounded by the consumed length. Induction over the checked intervals
gives complete coverage without exceeding the 512-byte body bound or the
24,576-token limit. This argument uses the admitted templates only.

The independent emission specification maps each parameter to its
`v_` binding, selects the branch by the original typed comparison and
lowers subtraction to `checked_sub` with `ArithmeticOverflow`. For every
type and branch pair, bit-vector queries compare the machine result and
overflow flag with a subtraction widened by one bit and narrowed only
when representable. Both operands range over the full declared type.
The direct call reverses the arguments and propagates either result.
The existing ticket, four-field cursor and host output checks now cover
all roster lengths 2 through 4. The solver finds counterexamples for
changed steps, arithmetic, lost errors, selection and output guards.

**Source correspondence.** The [isolated probe](../../build/server/tests/fixtures/compiler_scalar_rules.rs)
runs the pinned launcher branch and Rust guards on all 27 typed leaf
productions paired with the three corresponding typed call forms, in both
orders. Each of the 54 traces records the token positions and checks
the source address of each 64-byte emitted symbol. It represents those
slices by distinct frame-indexed implementation and target slots. Literal
bytes and slots must match the independent template in order. Equal
templates remain equal under every consistent substitution of the slots.
The probe also checks all 15,192 strict signature and body prefixes for
failure before any write. It separately recomputes the named checksum on
body truncation and checks adapter refusal. Six source mutations per
pair include two arithmetic edits which must leave subtraction-free
productions unchanged.

The symbolic steps and template equality are conditional on the pinned
code following these same rules for other pin values and roster contexts.
The probe uses two pin assignments and checks the actual slice origins.
It does not prove arbitrary Rust control-flow independence from pin bytes,
the full launcher translation, or a general lexer outside the grammar.
Allocation, successful delivery and host trust remain as above. No new
production proof status arises from these checks.

**Fresh publication.** After freeze, `scalar_choices` adds an I32 caller
sorting before its callee and a U8 minimum. Version
`27ae1c2c751287bbc23fe25212bb9e9ad18a0d800ce744a34f9035f90441f7c7`
has seven verified obligations. File and SQLite check Stage1 cold and
Stage2 on reopen with the exact receipt. All four outputs are identical
at 683 bytes. One native run of those bytes compares both signed symbols
on 25 pairs including the extrema and the minimum on every U8 pair.
The run writes query digests, template evidence, exact pins, invocation
unit and emitted digest to `proof.json`.

### Identifier substitution and roster independence

The [symbolic launcher check](../../build/server/tests/current_scalar_symbolic_e2e.py)
uses the existing frozen installation and the exact v2 grammar above.

```sh
python3 -B draft/build/server/tests/current_scalar_symbolic_e2e.py \
  draft/build/server/target/debug/llmlang-server "$work/verified" \
  "$work/scalar-identifiers"
```

**Conditional result.** Fix a currently verified, authenticated selection
with two to four distinct implementation keys, strictly increasing public
names, canonical frames and exactly one direct call to another member.
Keep the typed productions and edge fixed. Under consistent substitution
of valid keys in the frames, body and ticket, the abstract launcher makes
the same control decisions and changes only the 64-byte definition slots
and the selected call slot. Contract bytes have no output slot. This is
a property of already admitted fields. Real changes to code, contracts,
bindings or versions still require the host to check all identities and
evidence again. A different name order changes the order of complete
member outputs according to the new selection.

**Why this covers more than the recorded pins.** The checker reads the
same named launcher branch and checks the same host, wire, ABI and channel
source digests as the finite replay. It mechanically lifts byte literals,
matches and casts in that branch to a [test byte type](../../build/server/tests/fixtures/compiler_symbolic_bytes.rs).
The lifted text has its own pinned digest. Each implementation digit and
each required-contract digit is a separate variable over all 16 hex
characters. Repeated uses of the same digit share its variable. Distinct
variables may take equal values. No representative assignment is chosen.

* The two hex pattern arms have the same effect. The lifted membership
  test checks their union over the entire domain. Other pattern matches
  and integer casts require concrete bytes. Comparison with a constant
  must have one invariant answer, including the quote and escape tests.
  Comparing two different variables stops the proof. The same variable
  compares equal to itself. This establishes the simulation step for
  each supported byte observation. Copies preserve the variable itself.
* The abstract run checks the output against a vector of constants and
  indexed variables from the independent grammar specification. The
  oracle distinguishes the caller's own key, target key and required
  contract even when concrete bytes could happen to coincide. Injected
  tests for a particular digit, a comparison between distinct symbolic
  slots and a copy from the wrong key all fail the check.
* There are 20 ordered caller/target position pairs across the three
  roster sizes. For each pair the probe runs all 27 typed target forms
  with their matched callers. Other leaves vary across the 540 runs.
  The context argument additionally checks the pinned loop text. Piece
  construction reads only the current frame's four fields. All nine
  argument references are accounted for, and the surrounding frame
  counter, field count, prior assembly and first-argument alias have no
  further uses there. Three nonlocal read mutations fail. Consequently
  changing a neighboring leaf cannot change this member's pieces.
* The tail appends only the current pieces. The empty prefix starts at
  length zero. After member `i` the bound grows by at most 348 bytes,
  so capacity and the host collection limit suffice even at four members.
  The cursor advances four fields and the only write follows the final
  frame. The SMT checks cover the cursor, in-bounds symbol digits,
  tokenizer progress, unique lookup, selected source edge, matching
  public/provided/required contracts and ABI, current version and snapshot,
  and exact output consumption on successful exit. Equality and sorted
  name order are abstracted by integers. The checks compare first-match
  lookup with the unique eligible leaf and find counterexamples when
  individual guards are removed.

**Independent deployment evidence.** The harness authors two fresh
verified units after checking both frozen images. They share three exact
implementation keys. The four-member unit places the caller before the
callee and adds an unrelated signed member. The three-member unit places
the caller last. Both have another U8 leaf with the same signature.
File and SQLite run cold Stage1 and reopened Stage2 with pinned receipts.

| Unit | Version | Verified obligations | Rust bytes |
|---|---|---:|---:|
| axis_before | `f5e40cef4fba749a714f223c7b7fa4e6ed026f338a758ebece2daebace288a95` | 9 | 959 |
| axis_reverse | `83247178a2b4b0cad8c78ba8da2178a40ad5fb237cee6bebcd7f4bbca9c97034` | 7 | 746 |

Each of the eight sessions refuses six damaged binding snapshots and two
stale request pins without Rust, then reproduces the original bytes.
The snapshot controls include swapped, duplicate, missing, changed and
short keys and truncation. They exercise the intact live-store guard.
The inner selection rules are checked separately by the symbolic model.
Native drivers compare each unit's emitted bytes compiled once against
all U8 pairs and nine signed pairs for the extra member. The run records
query digests, version, implementation, receipt and output identities in
`evidence.json`.

The lifting argument depends on the reviewed source transformation,
Rust slice and comparison semantics, faithful lowering and the test
allocation and sink model. The host and its verified snapshot, digest
integrity, OS credentials, process isolation and frozen toolchain remain
trusted. Neither successful allocation nor eventual I/O or process
termination is proved. The result covers structural output and control.
Timing and side channels remain outside it. It supplies no general Rust correctness
theorem, production verification upgrade or new input authority.

### Conditional scalar semantic preservation

For a v2 import-free unit satisfying the admission, source correspondence
and execution premises below, every selected function has the same
result in the typed LLMLang model and the emitted Rust subset model for
every pair of arguments of its declared type. Outcomes distinguish
`Ok(value)` from `Err(ArithmeticOverflow)`. This result applies to each
member, including a call whose target occurs later in the emitted text.

Run the [translation check](../../build/server/tests/current_scalar_semantics_e2e.py)
with the frozen installation above and an empty output directory.

```sh
python3 -B draft/build/server/tests/current_scalar_semantics_e2e.py \
  draft/build/server/target/debug/llmlang-server "$work/verified" \
  "$work/host-build.jsonl" "$work/scalar-semantics"
z3 "$work/scalar-semantics/preservation.smt2"
```

The file contains 54 unsatisfiable disagreement queries followed by
65 satisfiable negative controls. The [stable receipt](../../build/server/tests/fixtures/compiler_scalar_semantics.json)
binds the two projections, exact sources, rule queries and deployment
example. The run adds its installation and unit digest to `semantics.json`.
Neither file is a credential or an MCP verification verdict.

**From the named body to the two syntax trees.**

1. Use the ordinary host's validated named projection, exact public and
   provided contracts, current proof obligations and authenticated call
   edge. [Row validation](../../src/library/semantic_identity.rs) checks
   semantic and implementation identity. [Ordinary scalar replay](../../src/library/named_function_text/ordinary_scalar.rs)
   projects the named body with its retained references and checks both
   the rendered spelling and the reference list. The checker reads the
   actual encoding-v1 AST through MCP and matches every statement and
   expression field. It reconstitutes the spelling and binds each direct
   call to the exact typed leaf, required contract and argument slots.
2. The only possible leaf decisions are a comparison on bindings 0 and
   1, three return expressions on the true path and three on the false
   path. The false path falls through an empty else to a second return.
   With three widths there are 27 typed leaf productions. A caller can
   reach exactly one such production after swapping the two bindings.
   The checker demands equality with this entire set of 54 shapes.
   It uses an unpublished MCP workspace for syntax subjects. No draft
   is submitted to an installed compiler, linked or executed. Some
   signed shapes can overflow and may fail production verification.
3. Replay the symbolic launcher above. Reverse the literal lifting,
   concrete matches, concrete byte reads and hex test and require the
   exact pinned source span. For each typed pair, take the symbolic
   output vector directly from the abstract sink. Its nonliteral bytes
   must be the definition keys and the selected target in exact order.
   Substitute the corresponding AST keys and check every literal byte.
   A separate [syn decoder](../../build/server/tests/fixtures/compiler_scalar_ast.rs)
   reads these bytes and the frozen outputs, including the function
   prototype, parameter bindings, branch, returns, checked subtraction,
   error constructor and both uses of `?`. It follows the Rust syntax
   tree independently of the LLMLang decoder. The exact byte check is
   necessary alongside this restricted decoder.

**Composition argument.** Each source binding denotes the corresponding
parameter. Source comparison and difference use one extra bit with sign
or zero extension. That suffices because each selected return path
performs at most one subtraction. The Rust interpretation uses native
width comparison, wrapped subtraction and a borrow or signed overflow
flag. Only the selected branch contributes a value or an error. The
solver asks whether representability disagrees with success, or whether
a successful result differs after extension. For calls each interpreter
independently looks up the target in its own tree and substitutes the
actual argument slots into the callee. The Rust interpretation propagates
the error before wrapping success. No unconstrained call result or
postcondition substitutes for the callee body.

The selection and frame checks establish one matching symbol for each
reference and preserve isolated member outputs in sorted name order.
No other member changes the local expressions. This reduces any admitted
roster to the checked leaf and single-edge cases. A structural check
also rejects changed argument order when symmetry hides the value change.
Countermodels cover 42 reversed comparisons, 18 observable argument
swaps and five dropped signed overflow results. Six altered source trees
and six unsupported Rust variants must fail decoding or correspondence.

**Deployment and limits.** The fresh two-member U64 unit `ordered_extent`
has five verified obligations. Cold Stage1 on File and Stage2 on SQLite
reconstruct the same 542 bytes, with the caller first. The checker
requires the two concrete queries to equal their previously checked rule
queries byte for byte. This tests the bridge to the installed images.
It does not extend the compiler's production proof ledger.

The theorem is conditional on faithful named projection, the reviewed
lifting and syntax decoders, standard primitive Rust comparison,
`checked_sub`, `Result` and `?` semantics, and unshadowed ABI names.
The inverse text check detects translation drift. A machine proof that
every lifted operation simulates the compiled launcher remains open.
The same applies to the host implementation, authentication, snapshot
integrity and toolchain assumptions above. The check assumes successful
allocation, conversion and complete I/O. It proves neither termination
nor native machine-code correctness and grants no new authority.

### Installed scalar launcher acceptance (U128 and U147)

After the translation check, keep the same absolute paths, Cargo
artifacts, server dep-info and Rust toolchain. Use a fresh output path.

```sh
python3 -B draft/build/server/tests/current_scalar_acceptance_e2e.py \
  draft/build/server/target/debug/llmlang-server "$work/check/selfbuild" \
  "$work/verified" "$work/host-build.jsonl" \
  "$work/scalar-semantics/published/checkout/ordered_extent" "$work/scalar-acceptance"
```

The [audit](../../build/server/tests/current_scalar_acceptance_e2e.py)
checks the indexed archive against the maintained compiler and framing
packages, all 35 named members, selected call graph, seed, runtime and
owned Rust. It lowers the pinned first callable branch of `main` with the
selected stdout and write_all bindings. A [syntax comparison](../../build/server/tests/fixtures/compiler_launcher_ast.rs)
requires that entire expression in both the seed closure and the owned
entry, including error returns, frame and ticket strides and final write.
It detects all three deliberate changes to those last operations.

The audit reconstructs both adapter sources with the installed issuer,
checks the actual rustc dependency sets and relinks each into scratch.
Both images must match the installed bytes. Changing the host requires
reinstalling both adapters even if compiler sources are unchanged.
The installer refuses partial or duplicate stage rosters. Cargo records,
dep-info, source files and the local build environment must be trusted.
The audit records host input hashes but does not reproduce the host binary.

The MCP tool takes an active package name, exact version, Linux x86-64
target and stage. Only omission leaves the optional unit digest open.
Explicit null, positional input, arbitrary bodies, paths and user receipts
are invalid. The server checks live publication and identities, reprojects
current verification on a copy and requires exact obligation coverage
and stored successes. Its digest binds the snapshot, registry, query,
current toolchain, verification contexts, selected bindings and ordered
member fields including the checked call ticket. The host releases Rust
only after clean process completion and exact consumption of the expected
output. Cache statistics are part of the reply, outside the unit digest.

For `ordered_extent` the audit checks all five obligation contexts and
reconstructs the packet from archived rows and returned evidence. Cold
Stage1 and reopened Stage2 on File agree on the complete evidence and
542 bytes (SHA-256 `3deee6d9ef78a14c20be36f0ae9a9707174dcc1be93da402d961d16a821a1a82`).
Nine invalid requests per stage must fail. The generated `acceptance.json`
records this local installation and reply. It grants no authorization.

**Remaining limits.** The translation argument applies to the reviewed
source rules under the preceding premises. AST agreement and repeatable
linking do not prove executable simulation. Trusted host, digest, process
credentials, snapshot and toolchain assumptions remain. Allocation and
ownership in `reserve_output` and `convert_reserved_output`, complete I/O
and eventual progress remain premises. The compiler ledger stays
partially verified and native execution stays unchecked. No imported
package, general compiler, release or clean bootstrap gate is certified.
