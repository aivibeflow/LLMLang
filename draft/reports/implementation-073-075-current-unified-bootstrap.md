# Current unified Linux bootstrap boundary

This U128 reproduction starts from PR #1069 commit
`45521f118e6c9e100292b1752f796a748cf59ea1` and Git tree
`7e03eaba6ef7aff1bb2a64e5dc9f9b86465be44a`. It targets the ordinary
hosted Linux x86-64 compiler publication
`7ba1fd1f0be18106aa61b89c90880e818ee616fc4cd15082137dde7f9f5364c5`.
[ADR-016](../adr/016-compiler-bootstrap.md) requires the compiler produced
by the Rust seed to rebuild the same complete compiler source. Both
resulting compilers must emit the same Rust and pass the applicable
acceptance suite.

The observed seed build used a Git archive, a fresh Cargo target, locked
Rust and Cargo 1.85.1, the prepared offline dependency registry, and Z3
4.13.3. The daemon uses the existing `unified-conformance` build feature
for the selected publication profile. The package recipes author the
checked Linux I/O dependencies, the named compiler bodies, and the final
launcher through ordinary MCP.
The cold probe restores the four selected packages in dependency order,
recomputes the named function records' signature, body and implementation
identities, and links the actual stock entry through the normal MCP build.
An independent Protobuf and LZ4 read compares each archived named body
byte for byte with the restored row. The BodyHash check uses the
separate canonical semantic projection.

The fresh dependency and base compiler publications select these versions.

| Package | VersionHash prefix |
| --- | --- |
| `builtin` | `6938aa721b85` |
| `syscalls` | `5740ad6ac92a` |
| `stdlib` | `036018458e73` |
| Base compiler | `cdaa867f8a40` |
| Compiler with validator providers | `2abdc811632d` |
| Compiler with the checked validator | `fe489d9e624b` |
| Compiler with the checked reserved renderer | `eb998e163b80` |
| Compiler with checked `run_frame` | `910c0d54de33` |
| Compiler with exact command projectors | `93a1fdc91f39` |
| Compiler with the caller-owned projection helper | `8799cea4d0cc` |
| Compiler with the checked stock launcher | `7ba1fd1f0be1` |

An independent reauthoring with a second Rust seed build reproduced
the dependency and base-compiler VersionHashes and their imports. Each
package's named records also matched byte for byte. The builtin and
stdlib archives differed in their `verification_runs` table and index.
Both clean compiler authoring runs reproduced the validator and
`run_frame` publication identities and their complete checked evidence.
The fresh stock publication matched the retained publication's main and
helper rows, linked launcher evidence, and named functions dump. The
SHA-256 of that dump is
`03f65677e9a8a06f6645ea1dc7a844c681c3899ebf574d1bfc1fb3f7766258bd`.
The archive comparison found differences only in the two files for
`verification_runs`.

The compiler imports stdlib directly. The selected stdlib brings in
builtin and syscalls, and syscalls independently pins builtin.

```mermaid
flowchart LR
    A[Authenticated unified package bundle] --> B[Standalone Stage 0]
    B --> C[Local constants refused]
    A --> D[Cold MCP verification and native build]
    D --> E[Real stock compiler]
    E --> F[Own package argument refused]
    E --> G[Exact Linux self-projection rows refused]
```

## First refusals

The standalone `llmlang-stage0 <bundle>` command received the canonical
`stage0-bundle.pb` index and the exact Git-restorable unified publications.
It authenticated the root publication and returned exit 1 with empty
stdout and this stderr.

```text
UnsupportedProfile: Stage 0 does not support local constants
```

With only the root VersionHash changed, the same command returns
`ValidationFailed: bundle publication pin mismatch for
bootstrap_rust_compiller`.

The standalone executable profile checks the root local tables before
resolving the bundle dependencies. The selected unified compiler carries
the `stdlib.FileAccess`, `stdlib.IoError` and `stdlib.ReadOutcome` nominal
constants. The checked MCP native path admits those exact
constants and their providers and links the stock executable in a cold
catalog. The standalone profile refusal and the MCP build are separate
observations.

The resulting stock executable also returns exit 1 with empty stdout
and stderr when invoked with either the exact unified package directory
or the bundle containing its dependency closure. Its
current launcher dispatches framed source commands and lacks a
package-directory entry. The same executable refuses both exact named
Linux self-projection frames through the supported command.

| Named subject | Implementation prefix | Frame bytes | Input SHA-256 |
| --- | --- | ---: | --- |
| `main` | `b16dd743f5ec31f5` | 4,515 | `a3fffd9d79e65a650ac3a80f5d51b5acb953e5950dbdf8e3025da795c7368890` |
| `row_projector` | `0f6fef16013b0935e` | 4,919 | `87eeca8e4a76d4ebd71e5390942f5a511a45d34546a9f6a6a6f2b06e1bc34c81` |

The invocation is `compiler project-launcher-projector IMPL CONTRACT
SIGNATURE BUILTIN STDLIB < named-row.frame`. The probe uses the selected
current implementation hashes, their stored signatures and contracts,
and the exact current builtin and stdlib VersionHashes. The current
`command_dispatch` body `751d5c2e…` sends those keys to its ordinary
fallback. That path uses source mode 3 and requires both platform
fields to be empty. These authenticated rows carry `x86_64` and `linux`.
The first refusal on this path precedes body emission. Both frames fit
the 98,305-byte receive window. The same executable accepts an independent
`project-call` case and emits its expected 53 bytes. The no-argument
scalar path emits the independently predicted Rust bytes and rejects the
same frame when truncated.

A full roster probe sends the 35 published compiler-owned rows to
`project-launcher-projector` with their exact pins. This measures the
full projection command only. All 35 refuse to emit. The
`command_multi` row `b9b0d41b…` produces a 123,786-byte exact frame
with SHA-256
`632e8277c15a30890e394555f3f5f1308a5597cd704aaf7a27874c546aa20634`.
It exceeds the receive window before the command dispatcher can inspect
it. This is a separate input-size boundary alongside the current Linux
row admission boundary.

The first cold control imported the previously captured exact compiler
publication against dependencies reauthored from the clean Git source.
A second File and SQLite matrix used the freshly authored compiler and
the independently reauthored dependencies. Both matrices built O0 and
O3 through MCP. They matched the selected imports, all 49 binding
records, and the process probe results. Each run independently recomputed
the identities for 35 named source rows and compared the source text with
the archive. All seed build inputs carried
identical Rust bytes with SHA-256
`e7ea672ef41440c557497f1cfe1cbeee72fa3f88af5dad4f30a52156d31feab3`.
This exact-source comparison covers the Rust seed's output. The four
executables from each matrix also passed the maintained stock-launcher
process cases, including single and paired output, returning allocation
denial, and read and write errors. These executions cover the seed-built
stock process and its supported commands.

The next Stage 2 dependency is a checked current-profile package entry
that authenticates the unified package and selected binding graph and
lowers the reachable current Linux bodies into a complete link input.
That entry must carry the source, proof, resource and exact provider
requirements already enforced by ordinary MCP. The cold seed profile
also needs admission for the selected compiler's nominal constants.
The probe leaves both gates in force.

## Replay

Build from the archived Git revision into an empty target directory
using the pinned toolchain. With the compiled daemon, run the
[regeneration recipe](../build/server/tests/bootstrap_current_unified_regenerate.py)
and the [cold self-build boundary probe](../build/server/tests/bootstrap_current_unified_boundary_e2e.py).
The renderer extraction uses the existing source checker with the
freshly published base catalog. Run the Python recipes from the checkout
containing this report. Its tracked compiler and dependency sources
match the pinned Git archive.

```sh
mkdir -p "$source" "$run"
git archive 45521f118e6c9e100292b1752f796a748cf59ea1 | tar -xf - -C "$source"
CARGO_TARGET_DIR="$target" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo build --locked --offline \
  --features unified-conformance --bin llmlang-stage0 --bin llmlang-server \
  --manifest-path "$source/draft/build/server/Cargo.toml"
python3 -B draft/build/server/tests/bootstrap_current_unified_regenerate.py \
  base "$target/debug/llmlang-server" "$run/base"
LLMLANG_ACTIVE_RENDERER_PACKAGES="$run/base/catalog/packages" \
LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$run/guarded-renderer.txt" \
CARGO_TARGET_DIR="$target" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
cargo test --locked --offline --features unified-conformance \
  --lib --manifest-path "$source/draft/build/server/Cargo.toml" \
  active_frame_renderer_vector_links_use_verified_current_publications -- --ignored
python3 -B draft/build/server/tests/bootstrap_current_unified_regenerate.py \
  compiler "$target/debug/llmlang-server" "$run/compiler" "$run/base" "$run/guarded-renderer.txt"
python3 -B draft/build/server/tests/bootstrap_current_unified_boundary_e2e.py \
  "$target/debug/llmlang-server" "$target/debug/llmlang-stage0" \
  "$run/base/catalog" "$run/compiler/receipt.json" "$run/boundary"
```

The boundary command succeeds when the recorded refusals and independent
positive control are reproduced. It saves the actual commands, bytes,
archive digests, selected bindings and build inputs in the output
directory. No Stage 2 executable was linked, so deterministic
cross-stage emission and rebuilt-artifact acceptance remain open under
U128. The checked named records and pins cover this selected Linux
closure. U147 still requires the broader active-package regeneration,
canonical equivalence, proof and named-record coverage, applicable
release migrations, and final independent audit listed in the plan.
Native Darwin confirmation remains in its separately deferred scope.

## Checked standalone seed and large command receive

This increment starts at PR #1069 commit
`10ebab13bd17210c7d500b14e52da8668fc61d91`. The checked unified bundle
profile imports the exact provider closure and the root through ordinary
publication admission before it emits any source. The current root's
three nominal constant rows and its `stdlib.File` and
`stdlib.TransferError` declarations match pinned stdlib rows byte for
byte. The profile requires the exact selected ordinary main and replays
its linked Rust evidence against the emitted unit. The original hosted
profile still refuses the root's local constants.

Two standalone seed invocations emitted 423,767 identical Rust bytes for
`7ba1fd1f0be18106aa61b89c90880e818ee616fc4cd15082137dde7f9f5364c5`.
The SHA-256 was `e7ea672ef41440c557497f1cfe1cbeee72fa3f88af5dad4f30a52156d31feab3`,
matching the earlier cold MCP builds. The seed-built O0 and O3
executables passed the maintained stock launcher's process cases.

The stock compiler can emit an exact current scalar owned row through
`project-helper`. The selected `capacity` implementation is
`1e7222ad99ceb96ed99a992df63c941a42c8d6f14cd0718c5ee3d677ba17ada7` and its
381-byte named frame yields 401 bytes of Rust. The File and SQLite O0/O3
probes compare those bytes with the independent renderer and reject a
truncated frame and each changed request pin. This entry generates a
scalar helper with its own ABI. It covers part of the source lowering
needed for a full compiler rebuild.

The ordinary launcher admits a second fixed receive window for mode 11.
The typed body carries the chosen window in its canonical receive
limits. The new window holds 131,072 input bytes plus one sentinel byte.
It preserves the stock EOF, interruption, error and full-buffer exits
and the other command limits. The exact 123,786-byte `command_multi`
frame fits that bound with its named source and target fields intact.
Cold File and SQLite builds at O0 and O3 reached EOF after reading all
123,786 bytes. The dispatcher then returned status 1 with empty output.
The full-window control read 131,073 bytes and returned before another
read, while `project-call` retained its 1,285-byte limit. All three
cases released stdin before returning without opening stdout.

The widened checked launcher implementation is
`8bda9379a184d8ce82177884b1bd4954b5680f149de68e9dbcbed3c1f1ea1251`.
It republished as
`7bc8d2ef6ac27ac9ce4883d1b47ac65c0d71d966a601717a438e96ad36ef9917`.
The fresh package still contains 35 named compiler rows and selects 49
bindings. Its standalone seed and cold MCP output share Rust SHA-256
`75e093dff9f3e51502f78d1ddee9074b8c4ec338d3a5756cc9d1bd834ae99b3d`.

For the standalone seed probe, use the baseline cold replay directory
`$run/boundary` from the preceding recipe. Build the updated tools from
the checkout containing this section into a separate target directory.
The window replay uses the helper checkpoint created by the compiler
regeneration phase and the Linux `strace` executable.

```sh
CARGO_TARGET_DIR="$checked_target" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  CARGO_PROFILE_DEV_OPT_LEVEL=1 cargo build --locked --offline \
  --features unified-conformance --bin llmlang-stage0 --bin llmlang-server \
  --manifest-path draft/build/server/Cargo.toml
rustc --edition=2021 --crate-type=cdylib \
  draft/build/server/tests/fixtures/bootstrap_launcher_reservation_fault.rs \
  -o "$run/reservation_fault.so"
python3 -B draft/build/server/tests/bootstrap_checked_unified_seed_e2e.py \
  "$checked_target/debug/llmlang-stage0" "$run/boundary" \
  "$run/reservation_fault.so" "$run/checked-seed"
python3 -B draft/build/server/tests/bootstrap_large_command_window_e2e.py \
  "$checked_target/debug/llmlang-server" "$checked_target/debug/llmlang-stage0" "$run/base/catalog" \
  "$run/compiler/helper-receipt.json" "$run/reservation_fault.so" "$run/large-window"
```

The seed harness tests an incorrect root, provider, and binding pin,
missing, malformed and duplicate input, and repeat emission from the
checked bundle.
The window harness authors and verifies a new named main through ordinary
MCP. It compares fresh File and SQLite source, provider selection, and
native O0/O3 build evidence. The Linux trace checks the full read, EOF,
sentinel exit, and descriptor release before any stdout acquisition on
rejection.

The remaining dependency is the compiler-owned package entry and checked
lowering for every reachable current row. Seed output and scalar
projection do not establish a Stage 2 compiler.

## Source-derived Linux row emission

This increment starts from `f60a41564744cb5924f2838e3ff494cfc6cf1749`.
The ordinary launcher admits a checked source-range operation for the
selected `row_projector` and `command_multi` rows in mode 11. The
authored branch checks the entire named frame, its `x86_64/linux` fields,
the requested implementation, contract and signature, and both dependency
VersionHashes before allocating output. Other requests retain their
existing command routes.

The recipe copies ranges from the actual request and inserts the
specific Rust ABI, type, call and error-veneer syntax. Literal interiors
are outside the rewrite rules. The canonical launcher body stores the
recipe and its exact output capacity. Publication checks the selected
local row and provider graph and independently compares the resulting
Rust item with the ordinary native lowering. The linked-source checker
also checks the emitted branch and the original portable continuation.
The process uses one fallible reservation, checks each push, and acquires
stdout only after the result is complete. On allocation denial it returns
2 with empty stdout.

The owned launcher uses a 192 KiB receive window plus one sentinel for
mode 11. Its named source includes both authenticated input frames, so
the larger window lets the compiler receive its own current launcher
row in full. The earlier portable receive limits and the stock 128 KiB
window remain available for the earlier launcher shapes.

The checked publication is
`009cf2244395af3297a5aecf86fa101537a755397cc1de5fd19fd7b0d57cdab4`.
Its selected ordinary main is
`36a81e92f47dadf2b0d36767e9e7f979a035cb251e6439b0116b0a41aeed0673`.

| Current Linux row | Input frame bytes | Copied named-source bytes | Emitted Rust bytes |
| --- | ---: | ---: | ---: |
| `row_projector` `0f6fef16013b…` | 4,919 | 2,519 | 5,597 |
| `command_multi` `b9b0d41bb808…` | 123,786 | 122,635 | 124,920 |

Use the regenerated helper receipt and allocation denial observer from
the previous recipes. To reproduce this historical publication exactly,
build the daemon, standalone seed and named-source authoring tool and run
the replay from `9bfed3f85f076817df6cadaf3c9ed4c387957211`.

```sh
CARGO_TARGET_DIR="$checked_target" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  CARGO_PROFILE_DEV_OPT_LEVEL=1 cargo build --locked --offline \
  --manifest-path draft/build/library/Cargo.toml --example owned_linux_launcher
CARGO_TARGET_DIR="$checked_target" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  CARGO_PROFILE_DEV_OPT_LEVEL=1 cargo build --locked --offline \
  --features unified-conformance --bin llmlang-stage0 --bin llmlang-server \
  --manifest-path draft/build/server/Cargo.toml
python3 -B draft/build/server/tests/bootstrap_owned_linux_row_e2e.py \
  "$checked_target/debug/llmlang-server" "$checked_target/debug/examples/owned_linux_launcher" \
  "$run/base/catalog" "$run/compiler/helper-receipt.json" \
  "$run/reservation_fault.so" "$run/owned-linux" \
  --stage0 "$checked_target/debug/llmlang-stage0"
```

The replay derives 35 compiler-owned rows and 49 selected bindings from
the restored catalogs. The File and SQLite cold builds at O0 and O3
emitted both Linux items byte-for-byte as independently lowered by the
native backend. Standalone Stage 0 produced the same Rust unit,
SHA-256 `ad84e73262eaf949ace941eeb5a21b34a2ee3457765cb1f9e9de71d14b948b83`.
The O0 and O3 executables linked from that unit emitted both rows as
well. Each process refused changed request pins, source, scope and
framing, and returned 2 with empty stdout on injected allocation denial.

The next current launcher frame is 157,367 bytes. Mode 11 receives it
through EOF and returns 1 with empty output at dispatch. The own-package
directory operand also returns 1 with empty output. These two checked
projections leave the package entry and complete compiler-owned lowering
open, so the replay has no Stage 2 link.

## Shared source-token lowering

The compiler's mode-11 receive and File ownership path also supports
explicit `inspect-linux-bootstrap-tokens` and
`inspect-portable-bootstrap-tokens` requests. Both consume the existing
eight-field named row frame. The two selectors keep the native and
portable scopes separate. The single authored pass walks the original
body and normalizes complete scalar spelling tokens. It preserves
spacing, token order, quoted literals, escaped bytes and longer identifiers.
The tagged byte stream is an intermediate body. Callable emission and
acceptance still require a checked syntax and identity layer.

This branch receives the input body at runtime. Its named source and
canonical profile contain only the shared algorithm, selector and
dependency pins. There are no per-input offsets or rewrite scripts in
this branch. The two earlier Rust projections remain regression controls
for the ordinary mode-11 command. The profile is stored separately from
the original printed named AST and has its own version in the canonical
body used for hashing.

The ordinary verifier checks the fixed source operations and inverts the
emitted selector, reservation, write, slice and return veneers. It checks
both dependency pins against the selected publications. The reservation
uses exactly the body length plus the tag length. The frame walk advances
only after checking the four-byte size and remaining input. Both output
loops write one byte per step into the same reservation. An invalid
frame or token prefix exits before stdout, and any denial or push error
returns status 2 before transferring the result to the write continuation.

The replay command from the preceding section also checks this source
pass. To replay the exact earlier 157,367-byte launcher frame alongside
the new selected closure, give a fresh output directory and pass
`--previous "$run/owned-linux/receipt.json"`. The replay derives the roster
from the selected bindings and recomputes source, implementation and
catalog identities before building. Its `owned-row.json` groups the
selected named bodies by scalar spelling, borrow and bracket syntax,
loops, match, nominal constants, direct and qualified calls, slice
intrinsics and allocation. The independent byte oracle and controls run
through the standard built process, including its File and SQLite cold
restores and the standalone-seeded compiler at both optimization levels.

The replay authored publication
`d8c0ed533d3bd1561177b3d4dc74c315e93b5985ee8e4edc6312e9f7a101716f`
with selected main
`d96946cec1b36d0bb3195f72fd0321c709dc0948b36f7e6916fdf822e39ca082`.
The ordinary verification receipt binds Rust SHA-256
`2da9247d362690730ba4b21c3c6a160ca055926ae5353645193d129ad94c1d4a`
and checks a reservation upper bound of 196,642 bytes including the 34-byte tag.
The prior main's 157,367-byte frame produces 157,070 tagged bytes. Each
cold File and SQLite build at O0 and O3 checks all 35 selected owned bodies
(23 Linux and 12 portable) and the 49-binding closure. The controls include
a frame one byte below the receive sentinel, full-buffer refusal, scope
and pin mismatches, quote and identifier boundaries, and injected
reservation denial returning 2 with empty stdout. The standalone seed
emits the same Rust bytes as all four cold builds. The linked Stage 1
executables at O0 and O3 independently reproduce the complete token
replay and both existing callable projection controls.

| Named row | Frame bytes | Tagged output bytes |
| --- | ---: | ---: |
| Current `main` | 161,279 | 160,982 |
| Earlier exact `main` | 157,367 | 157,070 |
| `command_multi` | 123,786 | 123,384 |
| `row_projector` | 4,919 | 4,520 |
| Portable `field_end` | 676 | 381 |
| Portable `operator` | 950 | 658 |

The roster groups overlap. Of 35 bodies, 25 use the scalar spelling
rules, 30 mention slice intrinsics, 27 use borrow syntax, 23 contain
loops, 17 contain matches, 17 use explicit hash calls, 20 mention
qualified providers, six use allocation operations and two mention
nominal constants. These counts describe the selected source syntax.
They do not establish the semantic lowering of those constructs.
The published compiler invoked with its own package directory still
returns 1 with empty stdout and stderr in every cold build.

The next obligation starts where the frame body becomes a typed
bootstrap-profile subject. The launcher can check envelope pins against
the request and the linked dependency versions. The package entry still
needs to bind each body to the selected package, signatures, contracts
and exact providers instead of trusting the request's claimed
implementation. This authority must be outside the self-input body.
Then the compiler needs a shared checked parser and the ordered lowering
rules for place/borrow handling, intrinsic and provider calls, nominal
constants, status propagation and the callable ABI. A token receipt
cannot authorize or replace those checks. U128 and U147 remain open.

## Checked compiler package entry

The hosted Linux compiler built from the selected token-profile launcher
supports three read-only package operations on its own unified bundle.

```text
<compiler> --check-package <bundle-directory> <root-version>
<compiler> --check-package-member <bundle-directory> <root-version> <qualified-interface> <implementation> <scope>
<compiler> --check-package-callable <bundle-directory> <root-version> <qualified-interface> <implementation> <scope>
```

Build and standalone seed use the same publication authority. The
existing SPG resolver derives the complete declared closure from the
selected root, including transitive providers. The package entry stores
only paths, lengths, fingerprints and selected record identities in the
executable. The compiler checks actual input archive files against this
authority. Its bundle index is the existing checked unified format with
package-name paths and suppliers before their consumers, using package
names to order independent suppliers. A version
supplied on the command line must match the root compiled into the
executable. The stage-zero reader's existing bundle format rules remain
separate from the compiler's exact input comparison.

Before linking the executable, the compiler input check inverts the
sealed package adapter and checks the byte-identical ordinary source
against the existing linked evidence. The adapter has its own full-unit
digest in the build receipt. The regular launcher route and its
independent source correspondence remain covered. Admission and record
decoding finish inside the compiler executable.

The member operations accept either the `portable` or the `linux-x86_64` scope.
They read the actual selected function and signature
records from their pinned input dumps. It verifies each frame again on
the bytes it decodes. The bound callable carries its implementation,
signature, body, contract and platform fields. The operation checks the
original named text against its separate fingerprint, preserving the
distinction from the canonical body hash. The build receipt also records
the resolved calls and provider inputs obtained from the ordinary
compiler build.

The callable operation further decodes a closed prototype subset with
scalar integers, Boolean, shared byte slices, owned byte vectors, and
owned byte allocations. It preserves the declared parameter names and
distinguishes owned allocations from borrowed byte slices. Linux package
verification uses bounded file reads. Record decompression reserves
bounded input and output memory fallibly and returns 2 if allocation
fails. Admission, target, framing and unsupported-prototype refusals
return 1. These inspection operations publish no output bytes.

Reproduce the block using the current conformance daemon and standalone
seed, the token-pass receipt, the earlier exact publication receipt, and
the Linux allocation observer from the preceding sections.

```sh
python3 -B draft/build/server/tests/bootstrap_package_entry_e2e.py \
  "$checked_target/debug/llmlang-server" "$checked_target/debug/llmlang-stage0" \
  "$run/base/catalog" "$run/source-tokens/receipt.json" "$run/owned-linux/receipt.json" \
  "$run/reservation_fault.so" "$run/package-entry"
```

The replay prepares each canonical bundle independently, compares every
archive fingerprint against the built authority, and restores File and
SQLite stores before invoking the real compiler at O0 and O3. It uses
separate controls for the requested version, index version, provider
pin and provider content, missing transitive provider, binding scope,
bad index framing, changed named source, selected member pin, and
allocation denial. It also compares the standalone seed's Rust with
the ordinary MCP build output and executes the admission replay on
both linked Stage 1 artifacts.

The input is publication
`d8c0ed533d3bd1561177b3d4dc74c315e93b5985ee8e4edc6312e9f7a101716f`
with selected main
`d96946cec1b36d0bb3195f72fd0321c709dc0948b36f7e6916fdf822e39ca082`.
The replay checks 145 files across the index, compiler, `builtin`,
`syscalls` and `stdlib`. It admits the 35 selected named records
and decodes 28 supported callable prototypes, nine portable and 19 Linux.
These include portable `capacity` and Linux `convert_reserved_output`.
Every replay returns 2 and leaves stdout empty when the observer denies
the 375-byte reservation for the selected `capacity` record.
The four cold builds and standalone seed produce Rust SHA-256
`7ef55ee3fa82dbb394598ec76fdec6f7c18f4ad3e282c12e37ddb41319152da1`.
The read boundary uses the hosted Linux runtime, a bounded LZ4 and
Protobuf record decoder, and a streaming SHA-256 implementation checked
against the existing `sha2` implementation.

The remaining gate is a reusable owned typed body parser and Rust
emitter fed from these admitted records. The first portable callable
body needs its typed comparison and ordered returns lowered. The first
Linux callable body needs its affine `Allocation<U8>` transfer to
`ByteVec` lowered. The full prototype roster additionally needs the
`LaunchArgs` and `ExitStatus` entry ABI for `main`, mutable byte views for
`call_operands`, `operand_guard` and `read_decimal`, a mutable allocation
loan for `project_helper`, and structural allocation-or-status results
for `render_reserved` and `reserve_output`. The direct package
compilation invocation still refuses. The archive checks and prototype
decodes leave U128, Stage 2 and U147 open.

## Compiler-owned callable body emission

The checked Linux launcher supports an explicit callable emission request.

```text
<compiler> --emit-package-callable <bundle-directory> <root-version> <qualified-interface> <implementation> <scope>
```

The hosted adapter uses the same package, scope, callable identity and
physical record checks as archive admission. It forwards the exact
prototype and named body to the selected launcher with the verified
implementation pin. The transport uses fallible reservations.
The internal selector is available through this handoff. A direct
command-line attempt to use it returns 1.

The named launcher tokenizes and checks both input fields, resolves
parameter uses to their declared slots, and assembles the Rust item.
The I32 grammar accepts two value parameters, ordered comparison guards
with immediate returns and a terminal return. Returns may read either
parameter or use a nonnegative decimal I32 literal within range.
The owned byte grammar accepts one `Allocation<U8>` parameter and one
consuming `allocation::into_values` expression. The Rust wrapper uses the
resolved implementation symbol and the existing checked result and
allocation ABI. Both grammar rules operate on the admitted body syntax.

The ordinary proof gate checks the exact named launcher shape and
independently inverts the linked collection, return and File I/O
veneers. It checks the same pinned stdout and write providers as the
ordinary launcher. Each input field is bounded by 512 bytes and 96
tokens. The cursor advances only over input or a checked token
sequence. A guard adds eight output pieces after checking that the
initialized count is at most 118 in a 128-slot array. Decimal
accumulation reads at most ten digits before the I32 range check.
The output length is checked against 4,096 bytes before reserving
space. The copy loops consume this reservation once, then acquire
stdout. Syntax, type, ownership and archive refusals return 1.
Allocation denial returns 2 before any product is written.

Run the owned Linux launcher replay with `--callable-body` to author
and publish the named bootstrap compiler with this profile.
Then pass its `receipt.json` to the checked package-entry replay above.
The callable replay compiles the Rust emitted by the selected process
with the ordinary allocation runtime, compares its behavior with the
independently lowered native item and checks the expected comparison,
byte contents and ownership transfer. The isolated syntax probe runs
the same named emitter against multiple guards and malformed, mistyped
and invalid ownership inputs.

The named launcher publication is
`87e714165b82f0d16642e006f64db09bf6900cdad7ccd6a5579ee1699b694c19`
with selected main
`4f16e394b94c197581d08ac3eea42fb4efac73b8fc0c39394b64f2ecf0f0652e`.
The four cold File and SQLite builds at O0 and O3 and the standalone
seed agree on Rust SHA-256
`4a47ff09f611dd9571b193fbb322045131d153faba3c073460d68d8a9361870d`.
Both executables linked from the standalone seed and all four MCP
builds emit identical callable items.

| Member | Scope | Rust bytes | SHA-256 |
| --- | --- | ---: | --- |
| `capacity` | Portable | 197 | `493e0ab16ca03d9f6e1e42c54071e455d7d3d2f01cd569b74fc8eda3b561a044` |
| `convert_reserved_output` | Linux x86-64 | 203 | `68820634e7de1b0bac430ec3977b53aa379c5259032f5102b915f112fd8e0502` |

The consumer exercises 25 I32 input pairs, including both integer
extrema, and transfers empty and nonempty allocated byte vectors.
The denial observer refuses the 197-byte emission reservation in the
launcher. The command returns 2 with empty stdout. The package pin,
scope, provider, malformed archive and changed-source controls
return 1 with empty stdout. The isolated emitter additionally
refuses an unknown binding, an untyped or overflowing literal, a
missing final return, a wrong parameter type, a borrowed owner and
a second transfer. Its multiple-guard control links and runs.

The emission route refuses the other 33 selected members. The portable
members are `binary`, `call_operands`, `field_end`, `layout`,
`operand_guard`, `operator`, `quoted_pin`, `read_decimal`, `scan`,
`signed_read` and `stride`. The Linux members are
`authenticated_source`, `command_dispatch`, `command_full`,
`command_leaf`, `command_multi`, `emit_join`, `emit_offset`, `emit_read`,
`emit_validator`, `guard_dispatch`, `guard_rewrite`, `main`,
`project_call`, `project_helper`, `render_reserved`, `reserve_output`,
`rewrite_launcher`, `rewrite_prefix`, `rewrite_renderer`,
`row_projector`, `run_frame` and `validator`.

Plain package compilation still refuses. The next body slices include
one-parameter arithmetic and signed literals, borrowed byte views and
indexing, exact call references, structural results and the launcher
ABI. These require shared typed lowering and independent checks before a
full package emission or Stage 2 link.

## Shared typed expressions in the callable compiler

The `bootstrap-callable/v2` named launcher parses the authenticated
prototype, binds named parameters and immutable locals, and checks each
expression's operand and result types before emitting the item. Fixed
storage holds tokens, operand and operator stacks, and output fragments.
The grammar preserves precedence and left-to-right short-circuit reads.
It emits checked addition, subtraction, multiplication and shift counts.
Shared byte indexing converts the wire `USize` index from `u64` to the
host index type and checks the access. Function signatures keep that
wire width. The `_i32` literal range includes `i32::MIN`. Unsuffixed
decimal tokens have type `USize` and this grammar caps them at
`u32::MAX`. The affine
`Allocation<U8>` transfer retains the checked v1 body path.

Each field is limited to 2,048 bytes and 256 tokens. The lexer reserves
eight untouched lookahead slots. Parameter and total binding counts
are capped at 16 and 32 respectively. A fragment reduction moves at
most the initialized prefix, reserves six slots before moving, and
keeps the original operand order. Only after successful parsing and
length accounting does the launcher request a fallible allocation of
up to 16,384 output bytes. Allocation denial returns status 2 before
opening stdout. The inverse Rust check verifies both named branches
and their exact I/O calls independently of the producer lowering.

Run `bootstrap_owned_linux_row_e2e.py` with `--callable-body` and the
previous publication receipt. Then pass the resulting receipt and
the previous receipt to `bootstrap_package_entry_e2e.py`. The first
command reauthors the current named launcher from the independently
restored dependency and helper publications, and verifies the MCP
apply/verify/commit route. Its File and SQLite builds and the second
command's File, SQLite, and standalone-seed builds reuse the exact
new archived publication and its receipt. The earlier v1 archive is
a separate physical input with its own receipt. The package replay
recomputes file seals, named digests, member identities and bindings
from the archive and emits `callable_coverage` in its JSON summary.

The current coverage groups below use the selected signatures and
named bodies in the package-member replay. Members can require several
unsupported constructs. Refusing an entire item leaves no Rust output.

| Outcome | Selected members | Next required forms |
| --- | --- | --- |
| Typed scalar or borrowed-byte emission | `capacity`, `stride`, `signed_read`, `field_end` | Covered guards, immutable bindings, signed arithmetic, and ordered byte reads |
| Affine owner transfer | `convert_reserved_output` | Covered allocation-to-vector transfer |
| Exact calls and scalar control flow | `binary`, `layout`, `operator`, `quoted_pin` | Ordered borrowed arguments, exact implementation and contract binding, explicit match of a call result, byte literals, branches returning a value, range borrows |
| Scanner | `scan` | Mutable locals, ranked loop, byte patterns and ranges, range borrow |
| Exclusive byte or allocation arguments | `call_operands`, `operand_guard`, `read_decimal`, `project_helper` | Mutable borrowed prototypes and stores, exact calls, reservation and owner transfer |
| Structural results | `reserve_output`, `render_reserved` | Structural result ABI, match, error propagation, caller-owned allocation |
| Frame validator and process I/O | `validator`, `run_frame` | Fixed arrays, loops, exact call outcomes, resource ownership |
| Projectors and other emitters | `authenticated_source`, `command_dispatch`, `command_full`, `command_leaf`, `command_multi`, `emit_join`, `emit_offset`, `emit_read`, `emit_validator`, `guard_dispatch`, `guard_rewrite`, `project_call`, `rewrite_launcher`, `rewrite_prefix`, `rewrite_renderer`, `row_projector` | Byte and array literals, mutable state, slice ranges, exact calls, vector creation and extension, and larger named-body bounds |
| Stock main | `main` | `LaunchArgs`/`ExitStatus` ABI, complete ordered receive/dispatch and provider closure, larger named-body bound |

The first useful exact-call integration is `layout`. Its existing
portable `stride` and `signed_read` providers can now be emitted by the
launcher. The caller still needs typed mutation and loop handling and
an independently checked call bridge that carries the resolved
implementation, required contract, signature, and selected scope.
The first unsupported statement after the count guard is
`let mut index = 0_i32`. The first `stride` call explicitly matches
the call result. The two later
`signed_read` sites consume a value while forwarding a provider error.
All three sites must retain their evaluation and error behavior.

The v2 reauthoring produced publication
`1d025a2b1617acdd002ea8385578facc9d74e86c5398063272920fde47a4ef57`,
main implementation
`5437b753cb663e28bf884f1fde1e8e4724fcb90ce519752f198b7f47a66e7c04`,
and BodyHash
`49adee92f44c87f85b010930d98e9d6f46fc21fe3212ba18a1337f3b1445c88e`.
The named text is 177,261 UTF-8 bytes and its record digest is
`2259741a34e77a2d096306723b875c6a5e84b322d58f29312bb952c76c83222a`.
The physical `functions.dump` SHA-256 for this archived bundle is
`70f58408e75cdae210f7ed3b23a64d1251652ede6305480602e8451172609099`.
The older v1 control restored under its own publication and function
archive seal
`04e8682116e076fc9a54a6d4451238fc78e282513621a9ec64f56d3cad107343`.
Neither physical seal serves as a semantic publication identifier.

| Emitted member | Scope | Rust bytes | SHA-256 |
| --- | --- | ---: | --- |
| `capacity` | Portable | 218 | `81e1f32e8313ecc0abfe233fb2b0aa8ef4b1b41761d9d5f99dfc927dae89ce42` |
| `convert_reserved_output` | Linux x86-64 | 203 | `68820634e7de1b0bac430ec3977b53aa379c5259032f5102b915f112fd8e0502` |
| `stride` | Portable | 367 | `4534ae87b4a7e702821004db88bb6cb2286d0e1200ce76b70c502c5083cd37ea` |
| `signed_read` | Portable | 419 | `6bef948ec026b791c85383b3db996330c4677cf543f094dbedd021c6fd6e669d` |
| `field_end` | Portable | 2,050 | `ee82b04dd769b75d19ff828ccdd494086f487c45790145256f8466ff7b1d75ba` |

The cold package builds at O0 and O3 checked 145 archive files,
including the declared transitive dependencies. File, SQLite and
standalone Stage 0 agreed on the linked Rust SHA-256
`fb94aa277a4ce5878e8dd1027ba98530f228b6c2b591d8e9b0eacb7c58783346`.
The emitted functions linked and ran against separately lowered
native references and direct expected outcomes. The consumer checked
all 256 valid stride offsets and the outside bounds, empty and
populated signed reads with extreme offsets, truncated field headers,
payload overrun and unsigned start bounds. The field oracle uses
`u32::from_le_bytes` and checked slice splitting. It is independent of
the emitter's shift and offset expressions.

The callable entry emitted five of the 35 selected bodies. The other
30 members, an incorrect member pin or scope, wrong package version,
changed provider, malformed index and changed archived source all
returned 1 with empty stdout. The 218- and 2,050-byte output reservation
denials returned 2 with empty stdout. The isolated parser controls
also tested the minimum signed literal, checked arithmetic overflow,
out-of-bounds byte access and short-circuit skipping of an invalid read.
The ordinary package compilation invocation still returned 1 with
empty stdout. There is no Stage 2 compiler from this block.

## Shared control flow, provider tickets, and whole-package admission

The v3 launcher lowers ordered guards and loops with checked mutable
locals, typed conditional bindings, byte patterns and ranges, fixed
arrays, mutable slice stores, and affine allocation transfer. Direct
calls use tickets from the already checked provider selection. Each
ticket carries the exact implementation and required contract plus
result, arity, and ordered parameter tags. It contains neither source
tokens nor a Rust lowering recipe. The emitter checks the original
call-site pins and operand types. It emits `layout`'s `stride` call as
a handled result and forwards errors at the two `signed_read` sites.
Ticket generation allows only direct providers in the exact owned
record set and a closed set of checked types. Package interface calls
still require their separate binding and provider-publication evidence.

The normal one-argument bundle route reads the complete selected
package and dependency closure under the compiled archive seals. It
admits authenticated named text and verified prototype identity
before passing any source to the LLMLang launcher. It reserves room
for at most 64 records and stages at most 1 MiB of handoff bytes.
The launcher holds all emitted fragments in one fallibly reserved
owner. Each member contributes up to 16,384 bytes, and stdout opens
only after the entire sequence completes. A declined member or a
denied reservation leaves stdout empty. This route can still decline
an authenticated package with unsupported bodies.

The individual-member route bounds each prototype at 512 bytes
and each body at 8,192 bytes and 1,024 tokens. The compiler stack
window for the source-frame inspection path is 262,145 bytes,
including the full-buffer sentinel. The ordinary receive proof checks
this same capacity and the ordered smaller mode limits. The v2
publication keeps its original window and callable profile. A source
frame's window does not enlarge the bounded typed decoder.

The table uses the 35 current selections reproduced from the exact
v2 archive at commit `646d9eb8`. The v3 authoring replaces the named
`main`; its identity is recorded separately. The reported first
body checks were located in an instrumented syntax probe, and the
normal package controls check the corresponding accept or decline
status without diagnostic output.

| Owned member | Scope | Named bytes at baseline | First v3 result or remaining gate |
| --- | --- | ---: | --- |
| `authenticated_source` | Linux x86-64 | 2,447 | Conditional binding with an `else if` continuation |
| `binary` | Portable | 1,603 | Emits and links |
| `call_operands` | Portable | 4,167 | Emits and links |
| `capacity` | Portable | 58 | Emits and links |
| `command_dispatch` | Linux x86-64 | 3,585 | No vector-result ticket for exact `command_full` provider `1bfedc85…` |
| `command_full` | Linux x86-64 | 8,269 | 8,192-byte input-field bound |
| `command_leaf` | Linux x86-64 | 90,153 | 8,192-byte input-field bound |
| `command_multi` | Linux x86-64 | 123,350 | 8,192-byte input-field bound |
| `convert_reserved_output` | Linux x86-64 | 38 | Emits and links |
| `emit_join` | Linux x86-64 | 5,086 | 1,024-token lexer bound |
| `emit_offset` | Linux x86-64 | 4,991 | Exclusive reborrow of the fixed byte array `&mut limit[..]` |
| `emit_read` | Linux x86-64 | 2,347 | Exclusive reborrow of the fixed byte array `&mut value[..]` |
| `emit_validator` | Linux x86-64 | 8,150 | Versioned vector creation and provider ABI |
| `field_end` | Portable | 347 | Emits and links |
| `guard_dispatch` | Linux x86-64 | 1,576 | Explicit same-width `USize` cast in a fixed-array initializer |
| `guard_rewrite` | Linux x86-64 | 8,138 | Versioned vector creation and provider ABI |
| `layout` | Portable | 867 | Emits and links |
| `main` | Linux x86-64 | 177,261 | `LaunchArgs`/`ExitStatus` prototype, checked I/O and larger body |
| `operand_guard` | Portable | 2,357 | Emits and links |
| `operator` | Portable | 624 | Emits and links |
| `project_call` | Linux x86-64 | 2,918 | Explicit same-width `USize` cast in a fixed-array initializer |
| `project_helper` | Linux x86-64 | 1,391 | Mutable allocation parameter and selected package calls |
| `quoted_pin` | Portable | 350 | Emits and links |
| `read_decimal` | Portable | 964 | Emits and links |
| `render_reserved` | Linux x86-64 | 14,664 | 8,192-byte input-field bound |
| `reserve_output` | Linux x86-64 | 158 | Emits and links |
| `rewrite_launcher` | Linux x86-64 | 5,279 | Versioned vector creation and provider ABI |
| `rewrite_prefix` | Linux x86-64 | 446 | Open-start byte range `&source[..width]`, followed by the total `ByteVec` ABI |
| `rewrite_renderer` | Linux x86-64 | 13,270 | 8,192-byte input-field bound |
| `row_projector` | Linux x86-64 | 4,486 | Explicit same-width `USize` cast in a fixed-array initializer |
| `run_frame` | Linux x86-64 | 2,574 | `stdlib::io::stdin` nested result, exact binding, and File ownership |
| `scan` | Portable | 640 | Emits and links |
| `signed_read` | Portable | 162 | Emits and links |
| `stride` | Portable | 112 | Emits and links |
| `validator` | Linux x86-64 | 6,333 | Division in the lexer, then guarded patterns and block-valued match arms |

The normal bundle route starts with the selected
`bootstrap_rust_compiller.authenticated_source` member. Its first
unsupported initializer is the conditional byte-slice header with an
`else if` continuation. Independently of that syntax boundary, the
selected `rewrite_prefix` implementation
`53603c8b3b5586b354dfd49bed9b9080e03f4d3daff7bbdaa3c42390abaf8a1d`
uses the total `Vec<u8>` native ABI. The ordinary launcher requires
the exact checked prefix-rewrite classifier and calls its direct
vector-returning provider without an error veneer. The body creates
and extends a vector through the selected stdlib calls. The successful
prefix branch needs `11 + implementation.len() + contract.len() +
(source.len() - 13)` bytes, after the checked `pub fn scalar` prefix
test. The current caller has no checked reservation for that sum. The v3 structural reservation ABI covers the separate
`reserve_output` result, whose current contract already carries an
allocation error byte. Applying that ABI to the total projector edge
requires a checked reservation and ownership correspondence at its
caller, or an explicit-error projector contract and reverified callers.
A successful batch of owned Rust items still needs the exact
dependency-only linkage and the real `LaunchArgs` entry to become
a Stage 2 executable.

Two independent named-source author/verify/commit runs started with
empty catalogs and restored the existing dependency and helper
publications. Both produced the same semantic version
`2a3a9c17e7accb235ab9b11ef4759fe69e5241b61311b05431571e628ffc1ca6`
and main implementation
`dd1ac773e0dfbf1931d812bdbc58af2a7ea439550af7876ce42d392fef13a54f`.
They agreed on the 200,783 named UTF-8 bytes, BodyHash
`ac6cfd35db3087fef85c9546e82102bb38cb1eed74fd4570bf5310b73977553d`,
named record digest
`f274d842571da2a4cb412074ebaf955fac100be0562177ba53f86106a50b5c13`,
and ordinary checked Rust SHA-256
`e5470ceb7ef1f2d1873ca23f0cb99fe0f8edd6bde66e914c81189c20528352c1`.

The two clean Git package archives have the same `functions.dump`
SHA-256 `58b92884b2a31e95a3799e131c03d4619fa7b28bed1e6fbf3a67f5368370def6`.
Of their 36 files, `verification_runs.dump` and
`verification_runs.index.pb` differ. The verification dump SHA-256
is `e236f65e4d4f2cc647da6b0ae2fbc0a4a1a1fc0a2143a30902726d1b61cdd97d`
in the first archive and
`7ccffebd6a5c3091a6ee0341a5351ac7066bfe3b62767ba9cef142589c2d17c2`
in the second. Each physical bundle has its own receipt and seals.
The reproducibility replay uses the second exact archive in both
stores and for the standalone seed.

The first archive's clean checkout was
`285462a8f732dac677e072b83a4380c8c9b960df`. The second was
`ca145e40c2354a73320d2b3e53e800e7f68c912b`. In the O0 File and
SQLite builds of the second bundle, `--check-package` accepted that
exact bundle and refused the copy containing the first archive's two
verification-run files, even with the same requested VersionHash.

Replay the new archive with `bootstrap_owned_linux_row_e2e.py
--callable-body` followed by `bootstrap_package_entry_e2e.py`, using the
v2 receipt as the previous publication and the v3 clean-Git checkout
from the second author run as the current publication. The File and
SQLite O0/O3 package builds, standalone seed, and seed-linked
Stage 1 builds use that same physical bundle and agree on linked
Rust SHA-256
`ca1e818ab25d71838b55a66793b1f4eea837b0f49b0d6e56e701954d03d548c0`.
The stock launcher still emits the existing scoped row and large
command controls through its normal process route.

The callable consumer links all 14 emitted items while renaming the
corresponding native reference graph, including internal edges. It checks
the `layout` count and length boundaries, scanning and operator ordering,
quoted pins, mutable result contents, selector forms, and structural
reservation success and denial against native references and direct
expected values. The exact pin, malformed provider/index, changed
source, bad ticket and truncated ticket controls refuse. The generated
reservation returns the tested error byte on a deterministic allocator
denial. The package transport and output assembly return status 2
with empty stdout on their injected denials. In the isolated launcher,
a valid first item followed by a refused item produces no stdout.
Denying the 32,768-byte reservation for a two-item batch produces no
stdout and returns status 2. The normal whole-package invocation
still returns status 1 with empty stdout. No Stage 2 compiler was linked.

The emitted portable items also passed 3,840 `layout` cases and all
256 following-byte classifications for `scan` at each of O0 and O3.
The `layout` oracle evaluates the frame length rule independently;
the `scan` oracle checks the ASCII word classes and high bytes.
The probe used the exact emitted callable items from the cold package
builds.

## Checked vector bodies and the remaining launcher boundary

The v4 callable profile adds value-producing conditional chains,
shared and exclusive slice ranges, checked scalar arithmetic,
tuple bindings and patterns, nested match arms and guards, and
iteration over typed shared arrays. It retains the exact v3 named
statement for reopening the previous archive. The receive window
remains 262,145 bytes with its full-buffer sentinel. The 262,144-byte
callable body limit, 4,096 tokens plus sentinels, and 16,384 fragments
are separate bounds. Whole-package admission still caps the
authenticated handoff at 1 MiB. The launcher stages at most 262,144
product bytes per member and requests batch storage through one
fallible reservation of at most 16 MiB. It opens stdout only after all
members finish.

The qualified-call tickets use the actual checked provider selection.
The extended ticket adds the qualified name to the exact implementation,
required contract, arity and argument/result type tags. The subject flag
comes from the checked native signature. A provider with the total
vector ABI stays outside this route. The two versioned stdlib vector
operations qualify through the selected provider's existing checked
clone or extend body classifier. The emitted Rust uses shared runtime
copy and append veneers that call `try_reserve_exact` before extending.
The emitted caller receives `AllocationDenied` through its checked
error channel and returns no partial vector.

The following matrix starts from the 35 members in the exact v3
receipt at `06cdf49b`. The v4 authoring changes the named launcher
identity. The package receipt records each selected implementation
and the observed callable status.

| Member group | Members | v4 boundary |
| --- | --- | --- |
| Existing scalar, borrowed and owner operations | `binary`, `call_operands`, `capacity`, `convert_reserved_output`, `field_end`, `layout`, `operand_guard`, `operator`, `quoted_pin`, `read_decimal`, `reserve_output`, `scan`, `signed_read`, `stride` | Closed callable graph |
| Checked vector and validator operations | `authenticated_source`, `command_dispatch`, `command_full`, `command_leaf`, `command_multi`, `emit_join`, `emit_offset`, `emit_read`, `emit_validator`, `guard_dispatch`, `guard_rewrite`, `project_call`, `rewrite_launcher`, `rewrite_renderer`, `row_projector`, `validator` | Closed callable graph |
| Stock launcher | `main` | `LaunchArgs`/`ExitStatus` and the rooted File/command protocol |
| File transaction | `run_frame` | Selected stdin/read/stdout/write ABI, nested results and explicit File ownership |
| Allocation transfer and reborrow | `project_helper` | Mutable allocation prototype and checked ownership of reserved/rendered results |
| Reserved renderer | `render_reserved` | Checked queries and exclusive borrow on an allocation owner, followed by exact no-growth append binding |
| Total vector provider | `rewrite_prefix` | The existing public Rust ABI returns `Vec<u8>` directly. Its exact caller still needs a checked reservation and affine transfer, or an explicit-error reauthoring with reverified callers |

The normal package invocation passes the complete checked archive
selection and named bytes to the launcher. A closed callable consumer
can link all admitted members with the runtime veneers. A Stage 2
executable still needs the five declined bodies, the exact dependency
linkage, and verification of the generated launch and error ABI.

Two independent authorings from empty catalogs reproduced v4
publication `7e071efc75ea96a7078bb9f4e6f52d9c7b96ff3a4383253580d18df39451a528`
and main implementation
`99ad4596e56729bfdf9103d6a01ad6fc2f6c73800bff8134fd91ddf4c0629c52`.
They agreed on 221,881 bytes of named main text, BodyHash
`dce38c261e6852ed798c3a6b68f43d6408c63e1842504c1544ca97a68974da55`,
and the named record digest
`3663d1120c94abbfe8c2adeae8f00ae70768b7dad3bbbbd1ab843c6d23f22525`.
Their clean Git archives were
`9a1321dc278e20ab30f96235629f451b25b27984` and
`c6db20bdc5753941bed807b22bccb77111bacb39`. The function dump SHA-256
was `59bfa9c0f9cfaf0ce3ea5dc320b8b75d1f7da57a607beb83c0751635abcbabc4`
in both. The two archives had different verification-run dumps and
indices. Each O0 store accepted the first exact bundle and rejected
a bundle that substituted those two files from the second authoring,
even with the same requested VersionHash.

The cold replay uses the first physical archive for both stores and
the standalone seed. It compares the unchanged scoped row and large
command controls on the stock launcher. The closed callable consumer
links all 30 emitted definitions and keeps the native reference graph
under separate symbols. It compares valid emitters on the archived
named reader, stride and layout bodies, checks dispatch and malformed
inputs, and injects failures in both the vector copy and the later
reallocation. Both failures reach the checked caller as
`AllocationDenied`, with no returned vector. Package transport and
assembly denial controls require empty stdout.

The ordinary mode-five continuation currently calls the total
`rewrite_prefix` on the completed projection and the two
`LaunchArgs` slices. Its successful prefix branch needs the checked
sum of 11 bytes, both argument lengths, and the projected suffix
length. The existing caller does not reserve and transfer that
capacity. Treating this call as an ordinary checked vector call would
change its verified ABI. The renderer already has a distinct
caller-owned capacity contract, which still needs its ownership
operations and selected append binding in the emitter. The launcher
ABI and File transaction remain separate from the closed callable
graph. The normal package command returned status 1 with empty
stdout and no Stage 2 was linked.

### Reserved allocation owners in callable Rust

The v5 grammar adds mutable reserved-byte allocation parameters and
shared and exclusive allocation reborrows. It lowers capacity and
initialized-length queries to the existing allocation runtime, preserves
checked arithmetic and tuple discriminants, and separates the checked
call error from the inner allocation-owner/status result. The emitted
renderer moves the owner through its terminal result. Its writes use the
selected `stdlib.append_bytes` callable. The package adapter derives each
ticket from the checked provider selection and native ABI, with the
implementation, contract, argument order and qualified name from that
selection. The first cold run exposed the provider's declared
`Sequence<U8>` parameter. The adapter now projects it as a shared slice
only after the maintained bounded-append checker verifies the exact
provider record, required contract, linked Rust ABI and body, and
no-growth allocation runtime. This checker follows the actual re-export
from the record owner module. The ticket carries no emitted body text.
The archived v2, v3 and v4
launcher grammars still reproduce their original named bytes.

The compiler-owned package roster now has 32 callable definitions that
emit and link as a closed graph at O0/O3. This includes the exact
`render_reserved` and `project_helper` definitions. The test links the
ordinary stdlib append dependency and gives the independent native
reference definitions different symbols. The rendered single and paired
bytes match the independent Python frame renderer. Allocation counters
and pointer equality cover the period between reservation and final
owner return. The helper's 164,931-byte allocation-denial test returns
status 2 with the caller's initialized prefix intact. Malformed input
returns status 1 and preserves that prefix. An insufficient renderer
owner returns status 2. Both new members keep their original named
records and identities.

| Callable | Exact implementation | Emitted Rust bytes | SHA-256 |
| --- | --- | ---: | --- |
| `render_reserved` | `1b4ef29e82a580d1f096778decf430a9c8011187ef8543dcf5e7883bbd6e320a` | 25,180 | `4c637fb2534a5d5eca5e1106cba18d5964eed622bfbf09cdd3afbdce65b729e1` |
| `project_helper` | `dc5adbe5747c0d127b2331a7c8b556b6f3615fba38b58743a9f1932070277d88` | 2,569 | `1ed6c645bf551c25e0e94badcf28352c1488629c584d9a3d96719a91f0f59e12` |

Independent MCP authorings started with empty catalogs and reproduced
VersionHash
`02bd1fa5634cd7289f6382f067fd2db7e412347aea0e589e0305c5867098830d`,
main implementation
`b508bdc2a568c75d9b740c4e0d704e4aac14f49fc76e760c38c47af20d62580a`,
BodyHash
`cc996a1529b1f6c66c718f5fe3e18955a240407f2f072bad19fb1bec9ab47ee8`,
and named record digest
`33eaaba34eb06a7c17bc56ee806283b1db0080d9a7c9967a455810df9159ee30`.
The named launcher is 228,728 bytes. The functions dump SHA-256 was
`006c7944b515ccbb27975ca4429df57de587100d48885366c30da9571bf644a6`
in clean Git archives `4d53614e6673ae5fe07d35f375fb5214ada31ad7`
and `db6768a50aa4f23a4299467732340b1d81630260`. Only the
verification-run dump and index differed. Both cold O0 executables
accepted their exact archive and refused the second authoring's two
verification-run files under the same requested VersionHash.

Use the existing command sequence with the current locked Rust toolchain
and prepared Git dependency archive. The first command takes the v4
receipt as its previous named launcher. The second seals and restores the
new exact archive in independent empty File and SQLite catalogs.

```bash
python3 -B draft/build/server/tests/bootstrap_owned_linux_row_e2e.py \
  "$server" "$owned_linux_launcher" "$catalog" "$helper_receipt" \
  "$reservation_observer" "$owner_author" --stage0 "$stage0" \
  --previous "$vector_receipt" --callable-body
python3 -B draft/build/server/tests/bootstrap_package_entry_e2e.py \
  "$server" "$stage0" "$catalog" "$owner_author/receipt.json" \
  "$vector_receipt" "$reservation_observer" "$owner_replay"
```

Both cold stores admitted the same 145-file bundle and produced
identical build and callable receipts at O0 and O3. The independently
linked standalone Stage 1 artifacts agreed with those receipts at
both optimization levels. The binding, signature and body checks run
through the same exact bundle entry. The owner grammar also refuses edits to the
capacity query, exclusive allocation type and inner error variant.
The 41 isolated parser controls include missing or mismatched qualified
calls, wrong exclusive arguments, and allocation query type and arity.
The ordinary self-package invocation still returns status 1 with empty
stdout. The remaining declined members are `main`, `run_frame` and
`rewrite_prefix`. The first requested member that declines is `main`,
whose `LaunchArgs`/`ExitStatus` entry lacks a checked callable wrapper.
The File transaction needs exact qualified I/O and nominal outcome
lowering, beginning at `match stdlib::io::stdin()`. The total
`rewrite_prefix` call still needs the caller to prove the complete
checked reservation and transfer it, or an independently reverified
fallible contract through the existing caller. No Stage 2 executable was
available for cross-generation emission or acceptance testing.

### Complete hosted package generation and Stage 2

The v6 compiler uses the ordinary launcher and frame proof receipts to
admit the hosted argument and File result ABIs. The receipts bind the
exact named records, compiled Rust unit, and selected provider edges.
The compiler reads the named bodies itself. Its hosted pass handles
qualified provider calls, checked result propagation, and nominal I/O
patterns while preserving the lexical scopes that control the File
lifetimes. The stock argument wrapper retains byte arguments and uses
fallible reservation for their vector.

The prefix provider keeps its exact named source and selected vector
requirements. In the v6 seed build, the caller receives a checked
result and returns status 2 on reservation denial. After the early
prefix guard, the reserved length is the checked sum of the 10-byte
header, the implementation length, the one-byte separator, the contract
length, and the projected suffix length. Each initialized prefix stays
within that total. The self-emitted implementation instead uses the
checked vector copy and append operations from the existing callable
backend. Both routes return before opening stdout if allocation fails.

The ordinary one-argument package command emitted 630,609 bytes of
Rust from all 35 selected owned bodies. The SHA-256 was
`d983f86de0529d71ca678a38572a6eb6c27712b2bdf569fec1052717e4415c98`.
The File and SQLite catalogs and standalone Stage 1 agreed at O0 and O3.
The separately emitted launcher, frame transaction, and prefix provider
were 240,094, 3,326, and 1,206 bytes respectively. The package test also
compares the batch with the concatenated individual products in the
exact binding order.

The linker checks the original generated build receipt and the complete
emitted roster. It compares the hosted body and argument ABI against
the independently checked ordinary Rust, including File scopes and
checked provider calls. It rejects missing or duplicate owned items
and a change to a hosted return status. It removes all seed-owned
definitions and their re-exports before installing the 35 generated
definitions. The retained Rust supplies the selected dependencies,
runtime, and package admission wrapper.

The first linked Stage 2 passed the stock and package acceptance
controls at each optimization level and regenerated the exact Stage 1
Rust twice. The File trace checks ordinary and interrupted reads,
early allocation denial before stdout, read and write errors, and the
order of descriptor release. The prefix command produced 1,075 bytes.
Denial at that reservation or resize returned status 2 and empty stdout
in both generations. The package command also refused the substituted
provider, source, scope, and archive controls with empty stdout.

Independent MCP authorings started from empty catalogs and reproduced
VersionHash
`681da5980d1ccc5c06c24ad37bfe37fb7fce4cdd89893a9d287441ee345a6f8d`,
main implementation
`5100ffbbcb96479b1df9d64feb303862024843d00ace57f8879140854bff39ae`,
BodyHash
`2f73dc6ed247de51410a533fcd161313dccd1964250dd703b0e4f870df2d11f7`,
and named record digest
`c7dbfa019660073259bbb7bf98f5b99da95e783897c51d0b9950d3b583148d55`
for 234,534 named bytes. Clean Git archives
`8a2f0219f8ca72ce3df96c8a2ed915068a31dfe2` and
`9deafc8b887e11175c22071ec035126f7784fc80` had the same functions
dump SHA-256
`7e9600e9fbd2b2a7dbd60d4cc4cdb46b95ccdfe2eef3a7705bedcaffc888cb59`.
Their verification-run dump and index were the only differing files.
Both complete cold cycles restored their own verified Git archive
into empty File and SQLite catalogs and reproduced the same 35 owned
definitions byte for byte. The Stage 2 executable for each archive
regenerated its Stage 1 output twice at O0 and twice at O3. The linked
Rust, including its physical archive seal, had SHA-256
`25e7b2290f00de96f16d8b5e395eb753b3439550bae6247a2b30e3364b7e3bbc`
for the first archive and
`a8590e9d855a90d6067472ddfee7135864d47b147768be8a08ca21518eaff520`
for the second. Substituting the two verification-run files under the
same VersionHash yielded status 1 and empty stdout. A 375-byte package
transport denial yielded status 2 and empty stdout.

The standalone Stage 1 and rebuilt Stage 2 processes also agreed on
the 35 named-source token controls and their rejection gates, plus the
scoped Linux `row_projector` and `command_multi` acceptance cases.
This closes the checked hosted Linux replay under U128. U147 still
requires the separately tracked readiness checks.

Build the two Rust tools and the linker with the locked repository
toolchain. Author the v6 launcher twice with the same verified current
dependency catalog, the caller-owned helper receipt, and the v5
launcher receipt as `--previous`, using separate output directories.
The following replays use the two independent authoring receipts.

```bash
cargo build --locked --offline --manifest-path draft/build/library/Cargo.toml \
  --example owned_linux_launcher --example link_bootstrap_owned
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server --bin llmlang-stage0
python3 -B draft/build/server/tests/bootstrap_package_entry_e2e.py \
  "$server" "$stage0" "$catalog" "$first_receipt" "$vector_owner_receipt" \
  "$reservation_observer" "$first_replay" --alternate "$second_receipt"
python3 -B draft/build/server/tests/bootstrap_package_entry_e2e.py \
  "$server" "$stage0" "$catalog" "$second_receipt" "$vector_owner_receipt" \
  "$reservation_observer" "$second_replay" --alternate "$first_receipt"
cmp "$first_replay/stage1-o0/own-package-compile.stdout" \
  "$second_replay/stage1-o0/own-package-compile.stdout"
```

Use one Cargo target directory for both build commands so that the
replay can locate `examples/link_bootstrap_owned` beside the tools.
Each linked Stage 2 remains in its optimization-level replay directory.
