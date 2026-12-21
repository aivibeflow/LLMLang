# ADR-016 Stage 0 Rust emitter

Use Rust 1.85.1 with the `x86_64-unknown-linux-gnu` target, a Linux x86-64
host, and the host C compiler and linker. Prepare the dependencies from
[Cargo.lock](Cargo.lock) once with `cargo +1.85.1 fetch --locked --manifest-path
draft/build/server/Cargo.toml`. From the repository root, build and emit
with the prepared inputs.

```sh
cargo +1.85.1 build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-stage0
draft/build/server/target/debug/llmlang-stage0 /absolute/path/to/spg-package > generated.rs
rustc +1.85.1 --edition=2021 --target x86_64-unknown-linux-gnu --crate-type rlib generated.rs
```

The input directory contains `package.json`, `manifest.json`, and the
canonical SPG tables for one snapshot. Historical packages select a
binding version by label. The unified candidate uses the VersionHash
and can omit the label. An optional `functions.json` dump shows the
stored bodies for inspection. Stage 0 reads the
SPG records, validates the snapshot and function bodies, resolves the
selected bindings, then writes a Rust translation unit to stdout. It
reports input errors on stderr, exits nonzero, and emits no source for
rejected input. Invoke `rustc` separately on successful output.

Stage 0 reads historical packages of edition `2.5.8.1.1` and exercises
a subset of the [unified candidate](../library/README.md#unified-profile-candidate)
for that edition. A manifest whose `profile` equals its `language_version`
selects the unified reader. The manifest omits `dependencies`, the import
slots live in `imports`, and every body has a canonical AST envelope.

The historical library path accepts dependency-free edition 2.5.8.1.1 libraries with
portable bindings and synchronous checked scalar functions over `Bool`
and fixed-width integer types. It supports the existing scalar control
flow, comparison, checked arithmetic, and exact scalar calls.
Checked scalar functions return Rust `Result` with `LlmlangError`.
Arithmetic overflow and division by zero remain distinct outcomes across
Rust optimization levels. The scalar `try_arithmetic` profile emits
`Option` with overflow mapped to `None`. Find an export's Rust symbol
by prefixing its selected implementation hash with `llmlang_source_`.

The library profile rejects foreign imports and exports, local constants and
records, and proof-dependent lowering such as `total_scalar`.

## Admit unified-profile packages

A unified-profile library passes portable checked-scalar admission
through the same AST to scalar IR conversion as the native build.
The converter's supported subset is the body surface of the current
increment — scalar parameters and results, `let`/`return`/`fail`/`if`
statements, integer conversions, comparisons, checked arithmetic and
exact direct calls. A total callable form, a proof-dependent narrowing
conversion, a resolved package call, or any node outside that subset
fails closed with the Stage 0 profile diagnostic, like the historical
`total_scalar` refusal. A unified foreign declaration is the canonical
foreign envelope and stays outside the library profile like every C
import row.

A unified-profile library must declare no `native_package` IMPORTS slots:
like the historical manifest dependencies, the package dependencies of an
executable reach Stage 0 only through the bundle. Native-library rows are
admitted but authorize nothing without a foreign declaration, which the
profile rejects.

An executable bundle that imports unified dependencies needs a Stage 0
binary built with `--features unified-conformance`. Use a Protobuf
`stage0-bundle.pb` with the hosted or freestanding transport profile.
For the root and each dependency, give the relative `path`,
`package_name`, `version_hash` and complete `imports` map. Entries
must agree with the loaded publications. The executable declares
`builtin` and `stdlib` in its `native_package` slots. The resolver checks
the selected versions and fails on a missing or mismatched provider.
Historical bundles keep `stage0-bundle.json` and the original positional
dependency and identity checks.

Run the [unified-profile gate](../../../tools/bootstrap/README.md#qualify-the-unified-profile-publication-and-stage-0-path)
to exercise a single library. The conformance server publishes the
probe and imports it into a fresh state. The ordinary server must
refuse both unified creation and import pending AG-3. Stage 0 emits
the library twice for byte comparison and a compiled oracle check.
This probe leaves the clean compiler bootstrap and executable bundle
qualification separate.

## Translate the compiler kernel

The executable profile uses the existing hosted Linux x86-64 Rust backend.
The default profile admits one public binding for ordinary `main` and
safe synchronous local source. The hosted profile also accepts multiple
public bindings when the caller supplies the exact selection described
below.
It uses the normal native graph validation and verification gates.
Provide Z3 4.13.3 through the `Z3` environment variable or on `PATH` for
the native build's byte-sequence checks.

The hosted `llmlang.stage0.linux-x86_64.checked-unified.v1` profile takes a
Protobuf bundle and an explicit binding selection. The bundle must list the
complete pinned provider closure in dependency order. Every local constant
and structure declaration must match the row at the same identity in a
selected provider. This mode uses ordinary cold publication import and
requires linked Rust evidence for the selected stock launcher and emitted
source. The selection preserves the existing portable and Linux-specific
binding scopes.

For the [historical-profile compiler](../../packages/bootstrap_rust_compiller), copy
that package and its dependency closure into a bundle directory. Write
`stage0-bundle.json` using the copied packages' metadata. The Stage 0
reader recomputes each snapshot ID and checks the exact versions declared
in the manifests.

```python
import json
from pathlib import Path

bundle = Path("/absolute/path/to/bundle")

def entry(name):
    metadata = json.loads((bundle / name / "package.json").read_text())
    return {"path": name, "snapshot_id": metadata["snapshot_id"]}

index = {
    "profile": "llmlang.stage0.linux-x86_64.v1",
    "package": entry("bootstrap_rust_compiller"),
    "dependencies": [entry(name) for name in ("builtin", "syscalls", "darwin_io", "stdlib")],
}
(bundle / "stage0-bundle.json").write_text(json.dumps(index, indent=2) + "\n")
```

Save the binding selection shown below as `bindings.json`. The generated Rust
uses the hosted Rust linker and standard library.

```sh
draft/build/server/target/debug/llmlang-stage0 /absolute/path/to/bundle --binding-selection /absolute/path/to/bindings.json > stage1.rs
rustc +1.85.1 --edition=2021 --target x86_64-unknown-linux-gnu -C overflow-checks=yes stage1.rs -o stage1
printf 'LS1\000c\000\000\000\007' | ./stage1 > scalar.rs
python3 -B draft/build/server/tests/stage0_kernel_e2e.py draft/build/server/target/debug/llmlang-stage0
```

The frame emits a Rust function that returns `Some(7)`. The regression
also checks malformed frames and stale selector pins.

### Select the public bindings of a hosted kernel

Pass `--binding-selection` with a JSON file when the authenticated hosted
snapshot has several public interfaces. Keep the exact binding selection
in a separate file from `stage0-bundle.json`. The archived v24 field
export recipes use their own pinned reader and bundle.

Use `entry_point` to name the package's ordinary `main`. List each public
interface from the snapshot's selected binding version once under
`bindings`, with its exact implementation and required contract hashes.
This option accepts one exact Linux x86-64 binding per interface. The root
and dependency snapshots are still loaded and authenticated before
emission.

The current compiler selects these two Linux x86-64 bindings.

```json
{
  "entry_point": "bootstrap_rust_compiller.main",
  "bindings": [
    {
      "interface": "bootstrap_rust_compiller.main",
      "required_contract": "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
      "implementation": "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac"
    },
    {
      "interface": "bootstrap_rust_compiller.run_frame",
      "required_contract": "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
      "implementation": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
    }
  ]
}
```

Historical bundles retain their original snapshot and interface names.
The version 14 compiler snapshot
`fce4c37a84e6e462686aa786e99f33c7ed8bdeb622ea5da561ae46ce282d6e2d`
uses this selection:

```json
{
  "entry_point": "bootstrap_scalar.main",
  "bindings": [
    {
      "interface": "bootstrap_scalar.main",
      "implementation": "97780a27183ca557d43a57d5a957e5306ee8831f4522be2cb389c280a2087182",
      "required_contract": "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
    },
    {
      "interface": "bootstrap_scalar.run_frame",
      "implementation": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
      "required_contract": "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
    }
  ]
}
```

```sh
llmlang-stage0 /absolute/path/to/v14-bundle --binding-selection /absolute/path/to/selection.json > stage1.rs
python3 -B draft/build/server/tests/stage0_kernel_e2e.py /absolute/path/to/llmlang-stage0 \
  --multi-binding-kernel /absolute/path/to/v14-sources/draft/packages/bootstrap_scalar
```

Use the canonical version 14 package from
`f682269b5a4f64608e5ab5c26a2290826429e98e` for that regression. It checks
explicit selection and pin failures, confirms identical emitted Rust when
the selection order and bundle location change, and compiles and runs the
result on scalar, guard, and local-call frames.

The compiled kernel takes experimental LS1 records on stdin and emits Rust
on stdout. To rebuild itself in Stage 2, it needs package and snapshot
admission, binding and dependency resolution, and lowering for its own
function calls, branches, loops, slices, byte buffers, and I/O. Its current
LS1 instruction set covers straight-line checked scalar arithmetic.

## Translate the archived freestanding SPG reader

Use bundle profile `llmlang.stage0.linux-x86_64.freestanding.v1` for
the freestanding `bootstrap_spg_framing` reader from the archived seed
revision identified in the [bootstrap replay guide](../../../tools/bootstrap/README.md).
Use the reader, `builtin`, `syscalls`, and `stdlib` from that replay's
inputs. Read each snapshot ID from the corresponding `package.json` and
resolve the Z3
4.13.3 executable through `Z3` for native verification. Stage 0 applies
the same package validation and safe synchronous source checks to both
executable profiles. It checks that the backend produces the runtime
selected in the bundle profile and that the output requires no extra
native link inputs.

Build emitted Rust with the Linux x86-64 native backend's freestanding
flags. Set `bootstrap_linker` to the absolute path of the declared
linker driver.

```sh
draft/build/server/target/debug/llmlang-stage0 /absolute/path/to/reader-bundle > reader.rs
rustc +1.85.1 --edition=2021 --target x86_64-unknown-linux-gnu \
  --crate-type bin --crate-name llmlang_native \
  -C target-cpu=x86-64 -C debuginfo=2 -C overflow-checks=yes \
  -C panic=abort -C relocation-model=static -C link-arg=-nostartfiles \
  -C link-arg=-static -C "linker=$bootstrap_linker" reader.rs -o reader
./reader < /absolute/reader-inputs/draft/packages/stdlib/functions.dump
```

To check the complete path, build the Stage 0 binary as above and run the
smoke test with `readelf` available. Restore the reader and its system
packages into the same package directory. The active reader uses hosted
stdlib I/O and has a separate
[MCP smoke test](tests/bootstrap_spg_framing_e2e.py).

```sh
reader_inputs=$(mktemp -d)
git archive 364c533136f1a452878f960ae376a8f65f02a316 \
  draft/packages/builtin draft/packages/syscalls draft/packages/stdlib |
  tar -xf - -C "$reader_inputs"
git archive aae7e37715a2cf23c7a82fc8dbd32a8fa4637448 \
  draft/packages/bootstrap_spg_framing |
  tar -xf - -C "$reader_inputs"
python3 -B draft/build/server/tests/stage0_spg_reader_e2e.py \
  draft/build/server/target/debug/llmlang-stage0 \
  "$reader_inputs/draft/packages/bootstrap_spg_framing" \
  --linker "$bootstrap_linker"
```

The test defaults to dependency packages beside the supplied reader.
Use `--packages` if the archived system packages are in a separate
directory. The default dump is `stdlib/functions.dump` from those
dependencies.

The smoke test checks byte-for-byte repeat emission, profile and dependency
pin rejection, and a binary with no ELF interpreter or shared library
dependencies. It feeds the checked-in `stdlib/functions.dump` to the
reader and expects status 0. It then removes the final byte of the dump
and expects status 1. Both cases must produce empty stdout and stderr.
These checks cover the seed-built reader's dump framing and decoding.
Stage 2 additionally requires typed row and snapshot admission, binding
resolution, and compiler lowering.

## Build the pinned v14 projector inputs

`tools/bootstrap/stage0_v14_artifacts.py` archives the three exact Git
revisions below. It builds the Rust seed from the archived server with
Cargo's locked offline mode, then asks that seed to emit and link the
hosted v14 `bootstrap_scalar` kernel and maintained
`bootstrap_spg_framing` reader. The kernel selects the exact public
`main` and `run_frame` bindings.

From a clean checkout of this command, fetch the source revisions before
starting the offline build:

```sh
git fetch --no-tags origin \
  5a95f3af4a00548e2e7c38e25a858613a85eacc2 \
  f682269b5a4f64608e5ab5c26a2290826429e98e \
  ab3a56d392fc9d2b9dda45acbfe714f942fd8108

python3 -B tools/bootstrap/stage0_v14_artifacts.py \
  --checkout "$PWD" --output /absolute/path/to/new-output \
  --toolchain-bin /absolute/path/to/rust-1.85.1/bin \
  --cargo-home /absolute/path/to/prepared-offline-cargo-home \
  --linker /absolute/path/to/linker --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 /absolute/path/to/z3 --z3-sha256 "$bootstrap_z3_sha256"
```

Use Linux x86-64, Python 3.12 or newer, Z3 4.13.3, and a Cargo home
populated for the archived lockfile. Supply the linker and solver hashes
from the artifacts you intend to use. The output directory must be new.
For repeated runs, `--cargo-target` can name a dedicated reusable target
outside the checkout. Cargo checks the archived manifest and lockfile on
each run, and the receipt records whether it reported the seed as fresh.

To reuse the seed from a previous build of the exact pinned source, supply
`--cached-seed /absolute/path/to/llmlang-stage0` and
`--cached-seed-sha256 "$previous_seed_sha256"` instead of `--cargo-target`.
Use the digest from that build's record. The command verifies the
cached executable hash, rearchives the pinned inputs, and regenerates
both projector executables. The receipt records the cached-seed mode
explicitly. The prior build record supplies the cached seed's provenance.

The backend/harness can consume `kernel` and `reader` from the output
directory. The receipt `stage0-v14-artifacts.json` records source archive,
file, generated Rust, and executable SHA-256 hashes, alongside ELF
type, interpreter, and shared libraries. Each seed emission must match
a second emission byte-for-byte. The reader's `bundle-fields` output
feeds the kernel's `project-launch` entry point and both outputs are
checked against the pinned v14 bytes. The command also checks a framed
arithmetic case, malformed frames, and wrong snapshot and stdio pins.

This command covers the initial projector executables and their launch
source. ELF hashes are specific to the actual Rust toolchain and linker
build, and the two executables use the hosted runtime. The projected
launcher still needs the separately produced pinned
`bootstrap_scalar_stdio` archive and its projected support functions
when an executable is linked.

## Build the v14 stdio archive and link the public-input launcher

The launcher uses two producer commands. `produce-stdio` uses the
declared host MCP executable to import the pinned builtin, syscalls,
stdlib and `bootstrap_scalar_stdio` package snapshots. Its only
`build_package` request builds the optimized Linux x86-64 stdio
archive. It checks the four bridge exports and records the archive
digest and host toolchain in `stdio-archive.json`.

```sh
python3 -B tools/bootstrap/stage0_v14_launcher.py produce-stdio \
  --checkout "$PWD" --output /absolute/path/to/new-stdio-output \
  --server "$bootstrap_server" --server-sha256 "$bootstrap_server_sha256" \
  --rustc "$bootstrap_rustc" --rustc-sha256 "$bootstrap_rustc_sha256" \
  --z3 "$bootstrap_z3" --z3-sha256 "$bootstrap_z3_sha256"
```

Run `link-launcher` with the exact Stage 0 artifact receipt from the
previous section and the exact stdio archive receipt. Supply the SHA-256
of each receipt. Keep each receipt beside the artifacts it identifies.

```sh
python3 -B tools/bootstrap/stage0_v14_launcher.py link-launcher \
  --checkout "$PWD" --output /absolute/path/to/new-launch-output \
  --stage0-receipt "$bootstrap_stage0_receipt" \
  --stage0-receipt-sha256 "$bootstrap_stage0_receipt_sha256" \
  --stdio-receipt "$bootstrap_stdio_receipt" \
  --stdio-receipt-sha256 "$bootstrap_stdio_receipt_sha256" \
  --rustc "$bootstrap_rustc" --rustc-sha256 "$bootstrap_rustc_sha256" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256"
```

The link command uses the maintained reader to obtain the seven exact
public function/signature field records. The Stage 0-built v14 kernel
projects those records into the helper, validator, emitter and launch
Rust in the new output directory. Rustc links that source against the
verified host archive. The command compares the launcher to the
Stage 0-built kernel with the v14 frame and process-failure fixture.
`launcher-handoff.json` records the two receipt pins, field and Rust
hashes, archive hash, tools and launcher ELF separately. This covers
the v14 launch profile and its declared stdio bridge.

## Build the v17 source-command launcher

The v17 handoff uses compiler revision
`4f43fe264395233932d6cca431737b7cc0bc01de`, snapshot
`28c5822b033f9c0636a000cc4c12c3939aebcabb9f298f8a29130bdd60e80dbf`.
Stage 0 selects the v17 `main` and `run_frame` bindings. The public
recursive-launcher fixture defines the projected command entry from
the v16 parent `c8298b23db9e15d996271d31e2bd8bbd71ef6526`. Its fixed
projector accepts that parent entry. The v17 entry is used to drive the
initial projection.

Fetch those two source objects and the pinned Rust seed and maintained
reader revisions listed above. Use the stdio archive receipt produced
by `produce-stdio`. The v17 command checks that the archive's package
inputs match the archived v17 stdio package and dependencies byte for
byte.

```sh
python3 -B tools/bootstrap/stage0_v17_launcher.py \
  --checkout "$PWD" --output /absolute/path/to/new-v17-output \
  --toolchain-bin /absolute/path/to/rust-1.85.1/bin \
  --cargo-home /absolute/path/to/prepared-offline-cargo-home \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 "$bootstrap_z3" --z3-sha256 "$bootstrap_z3_sha256" \
  --stdio-receipt "$bootstrap_stdio_receipt" \
  --stdio-receipt-sha256 "$bootstrap_stdio_receipt_sha256"
```

A dedicated `--cargo-target` allows Cargo to revalidate a build cache.
For a previously verified build of the exact Rust seed, use
`--cached-seed` with its recorded `--cached-seed-sha256`.

Both v17 source-command drivers project the launcher from authenticated
field records through the archived fixture's commands. The assembler
uses the fixture's link module and links the verified host stdio
archive. The build compares O0 and O3 generated Rust, exercises frame
and process failures, and checks source-command output and rejection.
`v17-launcher-handoff.json` records the actual Rust hashes, producer
ELFs, host archive pin, toolchain, and linked ELFs.

## Check recursive-entry admission against the current command rows

Fetch the recursive-entry revision
`57235debb158ea330da22c98fd000dab9c65963a` alongside v16, v17,
and the maintained reader revision. Use an archived Cargo seed
receipt from the v14 build beside its pinned `llmlang-stage0`, plus the
host stdio archive receipt beside its archive.

```sh
python3 -B tools/bootstrap/stage0_recursive_entry_gate.py \
  --checkout "$PWD" --output /absolute/path/to/new-entry-check \
  --rustc "$bootstrap_rustc" --rustc-sha256 "$bootstrap_rustc_sha256" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 "$bootstrap_z3" --z3-sha256 "$bootstrap_z3_sha256" \
  --seed-receipt "$bootstrap_stage0_receipt" \
  --seed-receipt-sha256 "$bootstrap_stage0_receipt_sha256" \
  --stdio-receipt "$bootstrap_stdio_receipt" \
  --stdio-receipt-sha256 "$bootstrap_stdio_receipt_sha256"
```

The maintained reader authenticates all three public command rows.
The v18 driver freshly projects the recursive-entry producer's three
modules. Its archived transport and modules form the O0 and O3
producer executables. Each native driver and projected producer must
emit the same Rust for the explicit v16 control. They must refuse the
v17 and v18 rows, a v17 row presented with the v16 implementation pin,
and reversed dependency pins.


The v17 target extends the existing projector's exact implementation
and body checks and adds link targets for the two additional recursive
calls. The projector keeps the v17 dispatch in the emitted entry.
Rustc links that entry with the three seed-carried projector modules,
the pinned host stdio archive, and a library from the freshly emitted
v17 Stage 0 translation. The library's ABI exports supply the existing
compiler functions called by the entry.

The linked target must project the exact v17 row again and emit the
same Rust. In this target, the full entry mode admits only v17. It
refuses the v16 control row, a wrong implementation or dependency
pin, and a changed v17 body. The O0 and O3 launchers must match the
native frame and process-failure fixture. `recursive-entry-gate.json`
records the published-profile controls, the v17 target, the carried
native translation, and the separate archive, Rust, and ELF hashes.

## Check v18 and v19 entry admission without the native backend archive

Fetch the v19 source revision
`59732e043ee8d20d2024aad8f5274ace8863fa15` and the v16 and v18
revisions used by the entry checks above. Run the diagnostic with a
pinned v17 handoff receipt beside its Stage 0 and reader executables.

```sh
python3 -B tools/bootstrap/stage0_current_entry_diagnostic.py \
  --checkout "$PWD" --output /absolute/path/to/new-v19-diagnostic \
  --tool-receipt "$bootstrap_v17_receipt" \
  --tool-receipt-sha256 "$bootstrap_v17_receipt_sha256" \
  --rustc "$bootstrap_rustc" --linker "$bootstrap_linker" --z3 "$bootstrap_z3"
```

The reader admits the exact v18 and v19 command rows and refuses a
v19 row requested under the v18 snapshot. The v19 native driver and
the portable entry producer must accept the prior v16 command control
and the field-length and emitter-projector leaves at O0 and O3.
The two current command rows and the v19 launcher-selector and
recursive-emitter route rows fit within the portable transport limit.
Both producers refuse those target requests.

The v19 driver projects its 26,019-byte lowerer row through the native
32,768-byte input profile. The archived portable transport caps input
at 16,384 bytes and refuses that same row. The portable executable
links only the three freshly projected guard, lowerer, and field-length
modules with the published transport. Its receipt records those module
origins and separately identifies the native control executable.

## Carry the exact v21 lowerer row

Fetch `77c234a5bfedbaeb95de3520bf6735f345b2eb0a` and use a
pinned v17 handoff receipt beside its Stage 0 and maintained reader
executables.

```sh
python3 -B tools/bootstrap/stage0_v21_lowerer_carrier.py verify \
  --checkout "$PWD" --output /absolute/path/to/new-v21-carrier-output \
  --tool-receipt "$bootstrap_v17_receipt" \
  --tool-receipt-sha256 "$bootstrap_v17_receipt_sha256" \
  --rustc "$bootstrap_rustc" --linker "$bootstrap_linker" --z3 "$bootstrap_z3"
```

The reader authenticates the v21 snapshot
`084ad95c711128a72a86eed0c5917af097be3723a266d5499237eb6bb1c6f3a0`
and exports its exact 75,335-byte lowerer row. The carrier reads at
most 75,336 bytes so it can detect overflow. It requires the exact
length and digest, and checks the snapshot, implementation, contract,
signature, and ordered builtin and stdlib pins before forwarding the
unchanged bytes to the existing native `project-launcher-projector`
target. The published v21 native mode accepts up to 98,304 bytes. The
published portable producer retains its 16,384-byte bound and its
existing target admission.

The verification compares direct and carried output at O0 and O3.
It rejects truncated, malformed, and over-bound input, a wrong source
snapshot, and reversed dependency pins. Use the generated
`v21-lowerer-target.json` and its SHA-256 for standalone carriage:

```sh
python3 -B tools/bootstrap/stage0_v21_lowerer_carrier.py carry \
  --receipt "$bootstrap_lowerer_target_receipt" \
  --receipt-sha256 "$bootstrap_lowerer_target_sha256" --level O3 \
  < "$bootstrap_lowerer_fields"
```

`carry` writes the native target's pinned Rust to stdout. The target
receipt records the reader and native executable identities. The
carrier receipt records the bounded-input and pin checks.

## Roundtrip the v21 lowerer row through a portable observer

Use the pinned v17 handoff receipt beside its maintained reader. The
verification archives the exact v21 revision above and invokes the
reader for the lowerer field row.

```sh
python3 -B tools/bootstrap/stage0_v21_portable_observer.py \
  --checkout "$PWD" --output /absolute/path/to/new-v21-observer-output \
  --tool-receipt "$bootstrap_v17_receipt" \
  --tool-receipt-sha256 "$bootstrap_v17_receipt_sha256" \
  --rustc "$bootstrap_rustc" --linker "$bootstrap_linker"
```

The portable observer accepts the single invocation recorded in
`v21-portable-observer.json`. Its arguments are `observe-fields`, the
snapshot, package, implementation, contract, signature, builtin
snapshot, and stdlib snapshot, in that order. Stdin is the existing
raw reader field frame. The observer reads at most 75,336 bytes,
including one overflow probe, and compares the complete input with
the authenticated 75,335-byte row embedded at build time. It writes
the unchanged input on success.

The observer links with Rust's standard library. The O0 and O3
verification checks byte equality and empty output for truncated,
over-bound, malformed, changed-body, and wrong-pin requests.
`project-launcher-projector` remains unsupported by this observer.
The receipt records the exact reader output, tool hashes, observer
source and executable hashes, and the command results.

The same observer supports the exact v22 row with `--profile v22`.
Fetch the frozen source commit
`fb587274bde200c462db2ff2cacdd25fd4098f7b`, tree
`45e67021fc940288d39cedc54ad9c3cd744fb19e`. This profile authenticates
snapshot `a464fc9e37200ef96f923aac7ebcca3d9778d30bacacbb5e42c1401d321b37f8`
and the v22 lowerer implementation
`bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238`.
The maintained reader exports 91,675 bytes. The v22 observer reads at
most 91,676 bytes, including one overflow probe. Its ordered builtin
and stdlib snapshot pins come from the v22 archive and are checked
against the packaged dependency versions. The default profile remains
v21. Each executable embeds just the chosen row, its length, and its
exact invocation pins.

This Rust host observer checks transport and identity. The
LLMLang-authored producer still needs an entry wired to its own bounded
input path and the exact source and dependency pins before it can
receive that row itself.

## Admit the exact v22 row in a LLMLang-authored entry

Use the verified v17 tool receipt, v22 Rust observer receipt, and their
artifacts. The pinned host server publishes a canonical SPG fixture in
a local state directory. Stage 0 emits the fixture's Rust.

```sh
python3 -B tools/bootstrap/stage0_v22_authored_input.py \
  --checkout "$PWD" --output /absolute/path/to/new-authored-output \
  --tool-receipt "$bootstrap_v17_receipt" \
  --tool-receipt-sha256 "$bootstrap_v17_receipt_sha256" \
  --observer-receipt "$bootstrap_v22_observer_receipt" \
  --observer-receipt-sha256 "$bootstrap_v22_observer_receipt_sha256" \
  --server "$bootstrap_server" --server-sha256 "$bootstrap_server_sha256" \
  --rustc "$bootstrap_rustc" --linker "$bootstrap_linker" --z3 "$bootstrap_z3"
```

The LLMLang entry checks the exact invocation and ordered dependency
pins, reads at most 91,676 bytes including the overflow probe, and
requires the exact 91,675-byte row and SHA-256. The fixture replays the
maintained reader's SHA-256 function under the original implementation
identity. The accepted entry writes the bytes it read. O0 and O3 are
compared against the independently compiled Rust observer, including
wrong-pin, malformed, truncated, overflow, and unsupported projection
controls. The authored entry handles framing and identity. A compiler
dispatch path still needs to connect those admitted bytes to the
lowerer.
