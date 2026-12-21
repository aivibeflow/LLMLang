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
