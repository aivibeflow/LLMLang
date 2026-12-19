# ADR-016 bootstrap conformance

[ADR-016](../../draft/adr/016-compiler-bootstrap.md) calls for a Rust seed,
a compiler written in LLMLang, and a repeat build of that compiler. The
driver builds the seed with Cargo. It runs the seed on the compiler's SPG
package and builds the emitted Rust as Stage 1. It runs Stage 1 on the
same package and builds that output as Stage 2. Stage 2 emits Rust from
the same package again. The driver compares the Stage 1 and Stage 2
emissions byte for byte.

The current [v24 LLMLang-to-Rust compiler package](../../draft/packages/bootstrap_rust_compiller)
is independently buildable with the [Stage 0 bundle and exact binding selection](../../draft/build/server/STAGE0.md#translate-the-compiler-kernel).
The historical `bootstrap_scalar` runs below use frozen source revisions
and retain their exact package, binding, and snapshot identities.


Each stage sees the same positive and negative cases. The driver builds
and runs the positive translations and checks exit status, stdout, and
stderr against the fixture. Rejections must have the expected nonzero exit
status, the expected diagnostic in stderr, and empty stdout. Stage 1 and
Stage 2 must also emit the same Rust for each positive case.

## Run the driver

Use Python 3.11+, Linux x86-64, and the installed Rust 1.85.1
`x86_64-unknown-linux-gnu` toolchain. Pass the actual toolchain's bin
directory. Prepare a Cargo home with the seed's locked dependencies
before going offline. Use a clean host with the declared GNU linker
driver, linker, sysroot, C runtime, and assembler. Record the host image
or package versions with the run. Supply the expected SHA-256 of the
linker driver from that host's toolchain manifest.

```sh
python3 -B tools/bootstrap_conformance.py \
  --seed-manifest /absolute/checkout/draft/build/server/Cargo.toml \
  --seed-bin llmlang-stage0 \
  --additional-source /absolute/checkout/draft/src \
  --additional-source /absolute/checkout/draft/build/library \
  --additional-source /absolute/checkout/language-components.toml \
  --compiler-input /absolute/path/to/compiler-spg-package \
  --cases /absolute/path/to/cases.json \
  --toolchain-bin /absolute/path/to/rust-1.85.1/bin \
  --cargo-home /absolute/path/to/prepared-cargo-home \
  --linker /absolute/path/to/cc --linker-sha256 "$bootstrap_linker_sha256" \
  --output /absolute/path/to/new-bootstrap-run
```

The driver runs Cargo with `--locked --offline` and a fresh target
directory, sets the compiler and linker explicitly, and starts subprocesses
with a fixed locale, time zone and environment. Run on a network-disabled
host for clean-machine evidence. The host image, prepared Cargo inputs,
repository revision and complete declared source closure are operator inputs.
Use `--additional-source` for source inputs outside the seed crate and
compiler package. The driver records their hashes. The supplied compiler
and host tools are trusted inputs.

Each compiler accepts a single absolute package directory argument and
writes a standalone Rust translation unit to stdout. Exit status zero and
empty stderr indicate successful emission. The runner uses Rust 2021 with
overflow checks enabled and builds for `x86_64-unknown-linux-gnu` using the
declared linker driver. The compiler package must emit a native executable
that implements the same package-to-Rust interface.

The output directory must be new. It contains stage binaries, the
emitted Rust, and separate stdout and stderr logs. A successful run
writes `evidence.json` with the scope, input hashes, commands, stage
identities and matching Rust hashes. Stage 1 and Stage 2 have distinct
paths and build invocations. Native binaries from those two builds may
have identical contents. A failed run leaves command logs for inspection.

## Case manifests

Paths in the JSON list resolve relative to the manifest. A `run` entry
contains `name`, `kind`, `input`, `exit`, `stdout` and `stderr`.
For library translations, add an `oracle` path to a Rust file that
provides a `main` and calls the generated functions. The driver appends it
only when building the fixture and compares the compiler's unmodified
emissions. A `reject` entry contains `name`, `kind`, `input`, `exit`
and `diagnostic`, a required substring of stderr.

The checked-in [case manifest](cases.json) exercises two existing
executable SPG examples and a package whose wire profile is unsupported.
It requires an emitter whose profile covers those examples, including
their dependencies. The initial Stage 0 prototype covers dependency-free
scalar libraries. Use `--seed-only --cases /absolute/path/to/scalar-cases.json`
in place of `--compiler-input` and the full-chain suite to exercise that
narrower profile. Its evidence scope is `stage0-conformance`.

The executable compiler SPG package and a shared profile that can translate
it are required for the three-stage check. The full chain has yet to be
verified. Run the harness controls independently with

```sh
python3 -B -m unittest discover -s tools -p test_bootstrap_conformance.py -v
```

## Pinned live two-pass proof from a fresh checkout

`clean_live_gate.py` materializes the frozen live suite and the separately
pinned reader tooling from Git objects. It builds the MCP daemon and the
reference Stage 0 command with locked, offline Cargo in a fresh target
directory. It then creates the stdio archive, native field reader, observer
receipt, and LLMLang-authored carrier with the pinned scripts before running
the existing O0/O3 live proof. The proof still exercises the live exporter,
authored receiver, and producer pipeline during each generation.

Use a clean, full checkout of the commit containing the gate, Linux x86-64,
Python 3.12+, Rust and Cargo 1.85.1 installed as real binaries, Z3 4.13.3,
a GNU C toolchain, binutils, and the system LZ4 shared library. Prepare a
Cargo home containing registry dependencies for both pinned lockfiles.
The output parent must exist and have room for two Rust builds. Use a new
output path outside the repository. Use linker and Z3 digests from your
declared host tool distribution.

```sh
python3 -B tools/bootstrap/clean_live_gate.py \
  --checkout "$PWD" --output "$run" \
  --toolchain-bin "$toolchain_bin" --cargo-home "$offline_cargo_home" \
  --linker "$linker" --linker-sha256 "$linker_sha256" \
  --z3 "$z3" --z3-sha256 "$z3_sha256" \
  --fetch-missing --preflight-only
```

`--fetch-missing` fetches only missing pinned Git commits from `origin`.
After preflight, rerun the command with both `--fetch-missing` and
`--preflight-only` removed. Preflight checks source objects and host tool
identities. The build verifies availability of the offline dependencies.
The run records declared executable hashes, including the system C linker
used by existing suite commands, and preserves stage stdout and stderr.
After both O0 and O3 pass, the gate writes
`clean-checkout-live-cycle.json` with receipt hashes and the server and field
reader ELF hashes. Use a fresh output path to retry a failed run.

The evidence scope is the pinned live two-pass proof. Language conformance
and the 41-example suite have their own entry points and receipts.

### Run the unified package suite

The clean gate runs the pinned unified verifier after the live cycle.
One compiler per generation and optimization level must compile all three
checked-in package directories. The gate verifies the complete
Hello World, Echo, and Calculator Rust output, the 41 raw process
contracts, all live generation captures, and each package module's
fresh production and linkage. The source-command suite and its omission
controls still run before the package suite.

The cold gate publishes all three portable SPG packages with the current
daemon and passes their directories to the pinned verifier. The verifier
independently authenticates the binary tables, indexes, selected bindings,
and package snapshots from the current publications. It then checks the
same-run captures, raw process parity, and complete Rust bytes. No
historical comparison directory is needed. Native parity is recorded as
unmeasured for this cold command.

## Qualify the unified-profile publication and Stage 0 path

The suite above pins the historical revisions v14 through v24, and those
pins stay untouched. The [unified-profile gate](unified_profile_gate.py)
is the separate gate for the unified SPG profile (ADR-073/074/075): it
qualifies the new-profile toolchain path beside the pinned chain without
revising it. The gate publishes one `syscalls.unified-probe` candidate
through the shipped-package publisher's unified branch
(`syscalls_package.py --unified-probe` and the shared
[`unified_publishing.py`](../../draft/build/server/unified_publishing.py)
helper), imports the committed publication into a fresh server with its
content-addressed identity and no version label, and runs Stage 0 on the
committed unified package twice. The two emissions must be byte-identical,
and the compiled emission must pass an oracle over the admitted
checked-scalar body. Two fail-closed controls complete the receipt:
unified authoring refuses a total-form body before publication, and
Stage 0 refuses a unified library whose `native_package` IMPORTS slot is
only reachable through an executable bundle.

Use the [conformance server](../../draft/docs/server.md#author-a-unified-profile-package)
for publication and fresh import. Supply the ordinary binary separately
to check that both `create_package` and `import_package` return
`UnsupportedProfile` for the candidate pending AG-3. The ordinary Stage 0
binary reads the dependency-free library probe. The gate starts one
daemon per private state directory and stops them when it ends.

Run from the repository root with Python 3.11+, Rust 1.85.1 and the
[verifier toolchain](../../draft/docs/toolchain-environment.md). Choose
a temporary directory outside the checkout. As in the
[CI build](../../.github/workflows/llmlang-server-build.yml), save the
conformance binary before rebuilding with the default features.

```sh
work=$(mktemp -d)
manifest=draft/build/server/Cargo.toml
cargo +1.85.1 build --locked --manifest-path "$manifest" --target-dir "$work/build" \
  --bin llmlang-server --features unified-conformance
cp "$work/build/debug/llmlang-server" "$work/llmlang-server-conformance"
cargo +1.85.1 build --locked --manifest-path "$manifest" --target-dir "$work/build" \
  --bin llmlang-server --bin llmlang-stage0
PYTHONPATH=tools RUSTUP_TOOLCHAIN=1.85.1 python3 -B tools/bootstrap/unified_profile_gate.py \
  --checkout "$PWD" --output "$work/result" \
  --server "$work/llmlang-server-conformance" \
  --production-server "$work/build/debug/llmlang-server" \
  --stage0 "$work/build/debug/llmlang-stage0"
```

Inspect `$work/result/unified-profile-gate.json` for the package name,
VersionHash, emitted Rust digest, commands and four refusal controls.
The receipt includes temporary paths, so compare identifiers and digests
across runs. This one library check does not qualify the shipped packages,
a clean compiler bootstrap or a release migration.

## Check the historical seed-built LS1 kernel

Use the [archived hosted LS1 kernel checkout](https://github.com/aivibeflow/LLMLang/tree/d8f9469c1db0ce75eeadaacbd3d6de25c9e7df41)
and a Stage 0 checkout that supports the executable bundle profile.
Prepare one bundle containing that historical `bootstrap_scalar` and
its matching `builtin`, `syscalls`, and `stdlib` SPG directories. Follow the bundle
format in the Stage 0 guide (`draft/build/server/STAGE0.md` in that
checkout). The bundle index pins each snapshot and the harness
fingerprints the bundle's files. Supply Z3 4.13.3 for the native
verification performed by Stage 0. Get the expected Z3 and linker SHA-256
values from the prepared host toolchain manifest. The harness checks the
resolved Z3 executable's digest and version, passes its absolute path in
`Z3`, and records its identity in the evidence.

```sh
python3 -B tools/bootstrap_conformance.py \
  --seed-manifest /absolute/stage0-checkout/draft/build/server/Cargo.toml \
  --seed-bin llmlang-stage0 \
  --additional-source /absolute/stage0-checkout/draft/src \
  --additional-source /absolute/stage0-checkout/draft/build/library \
  --additional-source /absolute/stage0-checkout/language-components.toml \
  --kernel-input /absolute/path/to/kernel-bundle \
  --toolchain-bin /absolute/path/to/rust-1.85.1/bin \
  --cargo-home /absolute/path/to/prepared-cargo-home \
  --linker /absolute/path/to/cc --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 /absolute/path/to/z3 --z3-sha256 "$bootstrap_z3_sha256" \
  --output /absolute/path/to/new-kernel-run
```

Stage 0 emits Rust twice from the same bundle. The harness compares the
two emissions byte for byte and builds the kernel. It feeds binary LS1
fixtures to the kernel's stdin without decoding them. An accepted case
must emit the exact expected Rust bytes with empty stderr. The harness
also compiles that Rust with an oracle that checks successful arithmetic
and overflow. A rejected case must exit with status 1 and leave stdout
and stderr empty.

The default [LS1 manifest](kernel-cases.json) contains checked arithmetic,
a truncated record, and an invalid operand reference. To supply another
suite, use `--cases` with a JSON list. Every row gives `name`, `kind`
(`run` or `reject`), and a `stdin` file. A `run` row also gives a `rust`
file containing the exact expected stdout and an `oracle` file with a
Rust `main` that checks the emitted functions. Resolve paths relative to
the manifest.

A passing run records scope `seed-built-kernel-conformance`, the kernel
artifact and matching Rust hashes, and the bytes fed to each kernel run
through its stdin fingerprint. The bounded LS1 instruction set checks
the kernel's scalar emission. A self-rebuild still requires the compiler
to translate its own SPG package and dependencies.

## Reproduce the seed-built kernel and reader together

Use Python 3.12+, Git, GNU `readelf`, and the pinned host tools described
above. This suite archives three exact Git commits from the local checkout.
It uses canonical SPG packages generated through the repository's MCP
tooling and the system snapshots from the Stage 0 revision. Working-tree
contents cannot substitute for those package or seed inputs.

If the commits are missing locally, fetch them before the offline run.

```sh
git fetch --no-tags origin \
  364c533136f1a452878f960ae376a8f65f02a316 \
  d8f9469c1db0ce75eeadaacbd3d6de25c9e7df41 \
  aae7e37715a2cf23c7a82fc8dbd32a8fa4637448
```

From the checkout root, pass the prepared offline Cargo home, Rust 1.85.1
toolchain bin, and the host toolchain manifest's linker and Z3 pins.

```sh
python3 -B tools/bootstrap_conformance.py --seed-suite . \
  --toolchain-bin /absolute/path/to/rust-1.85.1/bin \
  --cargo-home /absolute/path/to/prepared-cargo-home \
  --linker /absolute/path/to/cc --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 /absolute/path/to/z3 --z3-sha256 "$bootstrap_z3_sha256" \
  --output /absolute/path/to/new-seed-suite-run
```

The driver builds Stage 0 once from locked Cargo sources into a new
target directory. It disables Cargo compiler wrappers and incremental
compilation for this run. Stage 0 emits each program twice from its
pinned bundle. The driver compares both emissions byte for byte and
links the programs with their respective native runtime flags.

The hosted kernel runs the LS1 fixture suite above. The freestanding
reader must have no ELF interpreter or shared-library dependency. It
receives the pinned `stdlib/functions.dump` bytes on stdin, then the
same bytes with the final byte removed. These runs must return 0 and 1,
respectively, with empty stdout and stderr.

The run records one `evidence.json` with scope
`seed-built-kernel-and-reader-conformance`. It records the source commits,
package and fixture file hashes, tools, commands, stdin fingerprints,
and both programs' emitted Rust and executable identities. The suite
qualifies the seed-built kernel and reader. Rebuilding the compiler
from its own complete SPG sources remains a separate milestone.

## Replay the one-interface SPG fixture

The replay CLI takes one absolute package directory. Configure the
generated reader and kernel with `--reader` and `--kernel`. It writes the
kernel's Rust bytes to stdout with empty stderr on success. This matches
the Stage 0 package argument and stream convention and gives a future
native Stage 1 a concrete CLI boundary to implement.

The [committed MCP fixture](replay/scalar_bridge_fixture) selects version
1 of `scalar_bridge_fixture.compute`. The function takes two `I32` values
and evaluates `(left + 1) * (right - -2)` with checked arithmetic. It has
no dependencies. The [pin file](replay/pins.json) fixes the whole package
file set and the separately authored [LS1 fixture](replay/compute.ls1).
For fixture provenance, the canonical package was saved with
`publish(client, "1", "I32")` from
`draft/build/server/tests/bootstrap_scalar_bridge_e2e.py`. The tracked
package files come from that MCP commit.

The adapter sends each original `.dump` to the indexed reader on stdin.
It invokes `reader TABLE ABSOLUTE_INDEX_PATH` for `functions` and
`function_signatures`, using private copies of the pinned indexes. The
reader checks both dump/index pairs and returns status without writing
decoded rows to stdout. The adapter then
sends the pinned LS1 bytes to the kernel without transformation. Its host
logic checks identity and subprocess results. The LS1 bytes are a test
input produced in advance. Package-to-LS1 decoding, binding resolution,
and lowering still need a native path before a package-to-Rust compiler
or Stage 2 can be qualified.

Use artifacts built by the pinned seed. Run the combined seed suite above
to obtain its `kernel` executable from `d8f9469c1db0ce75eeadaacbd3d6de25c9e7df41`.
Generate the indexed reader from `bootstrap_spg_framing` at
`4914fdf840dbc2c9103b901f6741043e4c7d3f92`, snapshot
`e9027717be0d75f008cae05baa2ef242528e07480e49d663a43b526ddd4f7f8c`.
Use the hosted bundle profile in the Stage 0 guide with the same pinned
system packages used by the suite. The typed reader's `LaunchArgs`
entry requires the hosted profile. Pass the explicit Z3 4.13.3 executable
in `Z3` to Stage 0, and use the same Rust toolchain and linker driver
to build the generated Rust.

```sh
"$stage0" "$typed_reader_bundle" > "$work/typed-reader.rs"
"$rustc" --edition=2021 --target x86_64-unknown-linux-gnu \
  -C overflow-checks=yes -C "linker=$bootstrap_linker" \
  "$work/typed-reader.rs" -o "$work/typed-reader"

python3 -B tools/bootstrap/package_replay.py \
  --reader "$work/typed-reader" --kernel "$suite/kernel" \
  "$PWD/tools/bootstrap/replay/scalar_bridge_fixture" > "$work/scalar.rs"

python3 -B tools/bootstrap_package_replay_e2e.py \
  --reader "$work/typed-reader" --kernel "$suite/kernel" \
  --rustc "$rustc" --linker "$bootstrap_linker" --output "$work/replay-evidence"
```

A package byte mismatch exits 1 with empty stdout and
`UnsupportedProfile: package bytes differ from the pinned replay fixture`
on stderr. The adapter reports reader or kernel failure as
`ReaderFailed: TABLE: exited with status N` or
`KernelFailed: exited with status N` for a clean nonzero exit. Unexpected
child output or an unsuccessful launch also exits 1 with a diagnostic
and empty stdout. The conformance command checks truncated dump and wrong index offset rejection,
compares replay output with direct kernel output and the Rust fixture,
and runs the compiled arithmetic oracle. Its evidence scope is
`pinned-package-replay`.

### Compose the pinned integration inputs

Start from the replay tools at
`1a030bf3b7a168f089edd2e9525dea7879fc6afa`, which include the clean
seed suite at `7bf3d9158a9ffefc6395b3017870df20cd5e8ddf`. Select the
following existing subtrees in an isolated checkout.

| Component | Commit | Selected paths |
| --- | --- | --- |
| Stage 0 executable profiles and runtime packages | `364c533136f1a452878f960ae376a8f65f02a316` | `draft/src`, `draft/build/server`, `draft/build/library`, and the pinned system packages |
| Freestanding framing fixture used by `--seed-suite` | `aae7e37715a2cf23c7a82fc8dbd32a8fa4637448` | Archived by the suite into its own bundle |
| Hosted indexed reader used by replay | `4914fdf840dbc2c9103b901f6741043e4c7d3f92` | `draft/packages/bootstrap_spg_framing` and its optional native smoke test |
| Hosted LS1 kernel | `d8f9469c1db0ce75eeadaacbd3d6de25c9e7df41` | `draft/packages/bootstrap_scalar` |

Run the clean `--seed-suite .` command above. It archives the framing
fixture from its pinned commit, even when the checkout contains the
newer indexed reader. Then assemble the separate hosted bundle from
the indexed reader in the checkout, using the Stage 0 smoke helper.
Set `suite` to the suite output, `work` to a fresh directory,
`rustc` and `bootstrap_linker` to the same pinned tools, and `Z3`
to the same pinned solver used by the suite.

```sh
stage0="$suite/seed-target/x86_64-unknown-linux-gnu/debug/llmlang-stage0"
typed_reader_bundle="$work/indexed-reader-bundle"
PYTHONPATH="$PWD/draft/build/server/tests" python3 -B - "$typed_reader_bundle" <<'PY'
import json
from pathlib import Path
import sys

from stage0_kernel_e2e import prepare_bundle

bundle = Path(sys.argv[1]).resolve()
reader = Path("draft/packages/bootstrap_spg_framing").resolve()
index = prepare_bundle(bundle, reader)
(bundle / "stage0-bundle.json").write_text(json.dumps(index) + "\n", encoding="utf-8")
PY
```

Build the indexed reader and run the replay conformance command above.
The clean suite and replay write separate evidence scopes.

## Qualify a native source interface

The [canonical local-call fixture](native-call/scalar_call_fixture)
was committed through MCP using the reference fixture in
`draft/build/server/tests/bootstrap_scalar_lsc_e2e.py`. The fixture
is a dependency-free v15 package bundle at snapshot
`7effae873dc2be708a5853a98fbb73c61d5d22c76a055962727b6f34b2523dcb`.
Select `scalar_call_fixture.compute` explicitly. Its caller uses an
exact implementation and contract pin to call a checked subtraction
helper, reverses the arguments, and adds one to the result.

The native conformance runner expects these stage interfaces.

| Stage | Arguments | Input and output |
| --- | --- | --- |
| Indexed reader | `TABLE ABSOLUTE_INDEX_PATH` | Canonical dump bytes on stdin, silent success |
| Native selector | `ABSOLUTE_PACKAGE_DIRECTORY QUALIFIED_INTERFACE` | Admit the package and resolve the selected binding. Emit the admitted canonical function and signature fields in the existing little-endian observer format on stdout. |
| Native projector | `project-call` | Receive those exact field bytes on stdin and emit LSC bytes on stdout. |
| Native kernel | No arguments | Receive those exact LSC bytes on stdin and emit Rust on stdout. |

Use a selector that verifies package identity and resolves the named
binding in its selected version, and a generated LLMLang projector and
kernel. A projector that accepts reader-observer bytes only does not
provide the selector capability. The same generated executable can
implement both projection and emission.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.native_source_e2e \
  --reader "$indexed_reader" --selector "$native_selector" \
  --projector "$native_projector" --kernel "$lsc_kernel" \
  --interface scalar_call_fixture.compute \
  --rustc "$rustc" --linker "$bootstrap_linker" \
  --output "$work/native-source-evidence"
```

The runner records stage executable hashes, the canonical package file
hashes, and the stdout and stdin hashes at each handoff. It repeats the
native pipeline and compares the source, LSC, and Rust byte for byte.
It also checks the result against the Rust fixture and runs the
arithmetic oracle. The selector must return 1 with empty stdout for an
absent interface and for a bundle whose manifest uses an unsupported
wire profile.

While native selection is unavailable, use `--components-only` and omit
`--selector` and `--projector`. This mode checks the actual indexed
reader and feeds a test control LSC stream to the actual kernel. Use the
reader from the pinned indexed replay run and an LSC-capable kernel such
as the Stage 0-built package at
`f2d398a33bffc08c92998188fede858926249b6e`. The evidence scope is
`native-source-components-only`. The full mode fails with
`MissingNativeCapability` and creates no evidence when either native
input stage is missing. The control stream is never read in full mode.
Neither scope qualifies compiler self-compilation.

## Native field provider for the own-guard CLI

The optional package-to-Rust driver uses a reader-provided field export
for the kernel's own-guard profile. It accepts one absolute canonical
package directory, a qualified interface, an expected snapshot ID, and
an expected signature hash. Prepare the package from an already checked
dependency bundle.

The proposed maintained-reader provider command is:

```text
reader selected-fields PACKAGE INTERFACE SNAPSHOT IMPLEMENTATION CONTRACT SIGNATURE
```

On success it returns exactly one canonical six-field function row
followed by the corresponding two-field signature row. The bytes use
the existing four-byte little-endian field lengths and payloads.
Stdout contains only those bytes, and stderr is empty. The provider
checks the requested snapshot, selected interface, implementation,
contract, and signature. A rejected request returns 1 with empty stdout
and stderr.

The driver gives the native reader a private copy of the canonical
package and runs `package`, `snapshot`, and `resolve`. The implementation
and contract arguments for the export come from the native `resolve`
reply. It sends the exported bytes unchanged to the native kernel's
`project-guard` operation, using those pins and the expected signature.
It then sends the resulting LSX bytes unchanged to the same kernel to
emit Rust. An optional field SHA-256 pin compares the complete export
with an independently recorded fixture. A success receipt records the
package file hashes, native tool identities, and the exact stream hashes
at every handoff.

### Exercise the export boundary

The [canonical own-guard fixture](provider-guard/package) comes from
the Stage 0-selected-fields validation of
`scalar_own_guard_fixture.capacity`. Its [pins](provider-guard/pins.json)
include the expected field and Rust hashes from that validation. Use a
generated reader and own-guard kernel from the same pinned bootstrap
environment.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.native_package_to_rust \
  --reader "$reader" --kernel "$kernel" \
  --snapshot-id bf871e338123b98a2a6ac11256a79ee300daf09d402a7ebacbd9163f009e6256 \
  --signature-pin 06628e673b26c4b5b3cba64f573e18b11606b7cf83a4cf640fd44a1536118557 \
  --fields-sha256 48d470d573332cdcfc2fffc242c892022f6d35b57d72505d6201f24d0a2d0ef4 \
  --evidence "$work/native-guard-evidence.json" \
  "$PWD/tools/bootstrap/provider-guard/package" scalar_own_guard_fixture.capacity
```

The maintained reader at
`d0e9833206a9f00d34a766acf697d729c93af06b`, built by Stage 0 from
`24ae2b77297e7eb0850f3a073db3b93af08218c4`, accepts this fixture's
package, snapshot, and binding. It has no `selected-fields` command.
The invocation above exits 1 with `FieldExportUnavailable`, empty
stdout, and no success receipt. A wrong snapshot or absent interface
stops at its earlier native check. Once the provider is implemented,
the same command can qualify the native own-guard path. A successful
own-guard path covers one selected interface. Rebuilding the compiler
from its complete package remains the Stage 2 milestone.

### Build and prove the provider path from a clean checkout

The proof runner archives the Stage 0 and kernel sources from
`24ae2b77297e7eb0850f3a073db3b93af08218c4` and the reader package from
an explicitly supplied full Git commit. It requires the reader's
independent SPG snapshot pin. It builds the seed offline, supplies
explicit dependency bundles, and checks repeated Rust emission before
linking the reader and kernel.

For the known missing-export check, fetch the following commits if they
are absent from the local Git object store. Use a clean checkout and
prepared dependencies under an external Cargo home.

```sh
git fetch --no-tags origin \
  24ae2b77297e7eb0850f3a073db3b93af08218c4 \
  d0e9833206a9f00d34a766acf697d729c93af06b

PYTHONPATH=tools python3 -B -m bootstrap.native_provider_proof \
  --checkout "$PWD" --output "$work/provider-missing" \
  --cargo-target "$work/provider-target" \
  --toolchain-bin "$rust_bin" --cargo-home "$cargo_home" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 "$bootstrap_z3" --z3-sha256 "$bootstrap_z3_sha256" \
  --reader-revision d0e9833206a9f00d34a766acf697d729c93af06b \
  --reader-snapshot b9f3077274bc9f56e3a79833de44caf35f9235dad0ca3f0968bae9b2bee987e4 \
  --expect-missing-export
```

This check expects the command to reject an absent interface and a
wrong snapshot, then reach the unavailable export for the valid fixture
with empty stdout and no driver success receipt. It records the
separate scope `verified-missing-provider-export`.

When the maintainer publishes the export, fetch that exact commit, pass
its commit and package snapshot pins, omit `--expect-missing-export`,
and use fresh output and target directories. The full run checks the
selected implementation, contract, and signature in the native
command arguments. It compares field, LSX, and Rust handoff hashes,
repeats the package-to-Rust command, and runs the arithmetic oracle
against the generated Rust. A wrong signature must fail without a
success receipt. The successful scope is `native-guard-provider-proof`
for the one fixture interface. Compiler self-compilation remains the
Stage 2 milestone.

The maintained export revision for the positive guard fixture is
`c3fc018b12e684ac3b6bed885664cb635ed3224c` with reader package snapshot
`f2683c564fd1ef2fd3d307186256cbd0e8ce0613ba720b3a4fb793c268054b44`.
Pass these as `--reader-revision` and `--reader-snapshot` in the command
above. The positive proof also checks that the reader rejects direct
export requests with wrong implementation or contract pins.

To reuse the seed from a completed clean run with the same frozen source,
pass that run's evidence JSON as `--seed-receipt` in place of
`--cargo-target`. The proof checks the recorded offline build, archived
seed source hashes, host-tool hashes, and Stage 0 executable before
generating fresh reader and kernel artifacts. The new receipt includes
the seed receipt's SHA-256.

### Prove the bounded record offset

Pass `--record-offset` with the maintained reader revision and snapshot
above. Fetch the kernel commit before the run.

```sh
git fetch --no-tags origin 48c793df5118ff3bed47aa225bf1f6e8e8f18db7
```

The runner uses that commit's `bootstrap_scalar` package at snapshot
`9d791282ea7ed870f1ca49fc8221ea0122ce832d09c1159bbbc4b7afca2708cd`.
It archives the package separately from the frozen Stage 0 build inputs
and generates a fresh reader and kernel. The existing native driver
selects `scalar_own_offset_fixture.offset` from the
[canonical record-offset fixture](provider-record/package), published
using the kernel revision's existing `publish_exact_slice` helper with
signature `(index: I32) -> I32` and one validator reference. The change set
declared the reader's required `builtin` `0.4.32` and `stdlib` `0.9.41`
dependency pins and bound the interface for Linux x86-64. The publisher
checked that the fixture's function and signature rows exactly match
the kernel rows. The proof consumes the committed package via the
generated reader.

The [fixture pins](provider-record/pins.json) identify its canonical
fields, projected LSX, and emitted Rust. The runtime covers all 256 valid indices and
six out-of-range indices. Out-of-range indices return `Some(-1)` from
the compiled function. An incorrect snapshot, absent interface, wrong
signature or field hash instead makes the compilation command fail
without Rust or a success receipt. Direct provider requests with
wrong implementation or contract pins also fail before projection. The
projector itself refuses the exact admitted fields with a wrong
implementation pin and emits neither LSX nor Rust.
The evidence scope is `native-record-offset-provider-proof`, a proof
of one unchanged bounded function used by the validator.

### Prove the frame validator from selected fields

Use the same maintained reader revision and snapshot and fetch kernel
revision `48c793df5118ff3bed47aa225bf1f6e8e8f18db7` as above. Prepare
the five fixture packages separately with an existing native
`llmlang-server` and the pinned solver. The publisher reuses the kernel
revision's validator test to publish the unchanged function and signature
rows. Each fixture exposes one named Linux x86-64 binding, which matches
the maintained reader's singleton binding profile.

```sh
Z3="$bootstrap_z3" PYTHONPATH=tools python3 -B -m bootstrap.native_validator_fixtures \
  --checkout "$PWD" --server "$llmlang_server" --output "$work/validator-packages"

PYTHONPATH=tools python3 -B -m bootstrap.native_provider_proof \
  --checkout "$PWD" --output "$work/validator-proof" \
  --validator-fixtures "$work/validator-packages" \
  --toolchain-bin "$rust_bin" --cargo-home "$cargo_home" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 "$bootstrap_z3" --z3-sha256 "$bootstrap_z3_sha256" \
  --reader-revision c3fc018b12e684ac3b6bed885664cb635ed3224c \
  --reader-snapshot f2683c564fd1ef2fd3d307186256cbd0e8ce0613ba720b3a4fb793c268054b44
```

The proof itself invokes the generated reader and kernel. It checks the
snapshot, binding, implementation, contract, signature and exact field
bytes for all five functions. The kernel's existing `project-helper`,
`project-span-helper` and `project-validator` commands emit the Rust
modules. The driver passes dependency pins in the kernel's documented order
and concatenates the emitted modules. Neither the proof nor the driver
runs the fixture publisher.

The runner checks independent pins for each Rust module, repeats emission,
executes 19 accepted and rejected frames, and checks that a wrong package
snapshot or helper pin emits no output. The scope is
`native-validator-provider-proof`. This qualifies the full frame validator
and its four helpers. The emitter, entry point, and Stage 2 rebuild remain
outside this proof.

For the combined validator and emitter proof, fetch
`9ed4d858bf74e52cab098e62cbf1a4be235106d4` and add `--with-emitter` to
the fixture preparation command. Pass the snapshot ID printed on the
`emit` line as `--emitter-snapshot` to the proof command. Use new output
directories. Each MCP publication timestamps the emitter's verification
runs, so its snapshot ID can change. The reader checks the exact supplied
snapshot and the driver checks independently pinned emitted fields.
The runner uses the
kernel snapshot `5dca2d8e067c3ece8c0532153a8967d8d7c704ee8dc94e02890c16c3b8360d7e`
and passes the verified builtin and stdlib bundle snapshot IDs to the
native `project-emitter` command. It checks both dependency-pin refusals.
The projected validator gates each frame before the projected emitter
handles it. The runner compares the emitted Rust byte for byte with
the Stage 0-built kernel for the scalar and guard cases, and checks
that both executables reject the truncated frame with empty stdout.
The evidence scope is `native-validator-emitter-provider-proof`.
Projecting the kernel entry point and rebuilding the compiler remain
separate work.

### Verify a saved projected launcher

Fetch the pinned launcher and reader commits before running the producer.
Use the Linux x86-64 native server, pinned Rust, and Z3 described above.

```sh
git fetch --no-tags origin \
  f682269b5a4f64608e5ab5c26a2290826429e98e \
  c3fc018b12e684ac3b6bed885664cb635ed3224c

PYTHONPATH=tools python3 -B -m bootstrap.native_launch_producer \
  --checkout "$PWD" --output "$work/saved-launch" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3"

PYTHONPATH=tools python3 -B -m bootstrap.native_launch_proof \
  --launch-receipt "$work/saved-launch/producer.json" \
  --reader-receipt "$work/validator-emitter-proof/evidence.json" \
  --rustc "$rust_bin/rustc" --cargo-home "$cargo_home" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --output "$work/saved-launch-proof"
```

The producer runs the pinned upstream launch test and preserves the tested
O3 ELF, the linked stdio archive, the projected Rust, and the MCP-built
source projector. Its receipt records the kernel and dependency package
snapshot IDs, file hashes, and the native-build and Rust-link artifact
hashes. The upstream test exercises both optimization levels, including
invalid frames, unsupported arguments, and input and output errors.

Use the preceding combined validator and emitter proof for the maintained
reader receipt. The launcher proof checks the saved artifacts against their
receipts. The generated reader selects the bounded record-offset fixture's
original canonical fields. The MCP-built kernel runs `project-guard` on
those fields. The saved launcher receives the exact LSX stream and emits
Rust. A second run repeats the handoff. The emitted program returns
`Some(-1)` for an out-of-range index. Invalid snapshot and signature
requests and direct attempts to submit the unprojected source to the saved
launcher instead exit with status 1 and empty stdout.

The evidence scope is `native-own-record-saved-launch-proof`. The
producer invokes the MCP-built seed to project the launcher, validator,
and emitter and to build the stdio archive and comparison artifacts.
The provider proof reuses that seed for source projection. The saved
launcher runs independently once it receives a projected frame. It
refuses both projection arguments and raw canonical fields. Stage 2
requires source projection in the saved executable.

### Isolate the saved source projector

The source-seam harness admits the canonical package with the generated
reader. It passes the byte-exact selected fields and pins to one saved
ELF. Each call runs in a fresh bubblewrap root with a read-only executable
and three runtime libraries. Only the reader calls mount the canonical
package. The sandbox exposes neither the host filesystem nor a process
filesystem. It blocks socket creation and clears the environment. The
acceptance command takes no native-projector path and uses no fallback.
It records the mounted executable and exact arguments for each call,
with input, output and seccomp filter hashes.

The launcher at `f682269b` refuses source projection. Use its production
receipt from the preceding check to exercise the refusal. Omit
`--expect-unavailable` to verify the CLI exits 1 and leaves only the
invocation journal. A refusal never produces Rust or a success receipt.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.native_source_seam \
  --profile record-offset --expect-unavailable \
  --candidate "$work/saved-launch/projected-launch" --candidate-sha256 "$launch_sha256" \
  --producer-receipt "$work/saved-launch/producer.json" \
  --reader-receipt "$work/validator-emitter-proof/evidence.json" \
  --bwrap-sha256 "$bwrap_sha256" --output "$work/seam-unavailable"
```

The published recursive-emitter source at
`1e639543a042a9148a89f78aa54d45bf351e6d8d` supplies a positive slice.
Its tree `5ac31aaa909050e5fc26b7741e9544e1ca4bdb01` matches the previous
local source tree. The producer preserves the upstream O0 and O3
projectors and logs native projector and Rust compiler invocations.
The maintained reader at `ab3a56d392fc9d2b9dda45acbfe714f942fd8108`
authenticates the published compiler and all three dependency snapshots.
It exports the emitter from that bundle by exact implementation,
provided contract, and signature pins.

```sh
git fetch --no-tags origin \
  1e639543a042a9148a89f78aa54d45bf351e6d8d \
  ab3a56d392fc9d2b9dda45acbfe714f942fd8108 \
  c3fc018b12e684ac3b6bed885664cb635ed3224c \
  24ae2b77297e7eb0850f3a073db3b93af08218c4

PYTHONPATH=tools python3 -B -m bootstrap.native_saved_projector_producer \
  --checkout "$PWD" --output "$work/recursive-projector" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3"

PYTHONPATH=tools python3 -B -m bootstrap.native_source_bundle \
  --checkout "$PWD" --output "$work/authenticated-bundle" \
  --seed-receipt "$work/provider-missing/missing-export-evidence.json" \
  --toolchain-bin "$rust_bin" --cargo-home "$cargo_home" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 "$bootstrap_z3" --z3-sha256 "$bootstrap_z3_sha256"

PYTHONPATH=tools python3 -B -m bootstrap.native_source_seam \
  --profile own-emitter --bundle-receipt "$work/authenticated-bundle/bundle.json" \
  --candidate "$work/recursive-projector/projector-O3" \
  --candidate-sha256 "$projector_sha256" \
  --producer-receipt "$work/recursive-projector/producer.json" \
  --bwrap-sha256 "$bwrap_sha256" --output "$work/seam-emitter"
```

Use the offline Stage 0 build receipt from the missing-export check above.
Supply the SHA-256 of each named executable. The projector's generated Rust
source hash is `553246159863786d54ac818ff8ef8136d5108bbd791e06343927da2c723a51cc`.
The isolated reader's field stream and the isolated projector's Rust
match the emitter's [fixture hashes](provider-validator/pins.json).
Keep the receipts alongside the saved artifacts, since executable hashes
can vary between build directories. The harness also checks wrong bundle
snapshot, implementation, and projector dependency pins.

The native seed runs before isolation and remains in producer provenance.
The positive projection covers one canonical emitter row. For a later
kernel, bundle preparation accepts explicit `--kernel-revision` and
`--kernel-snapshot` pins. The reusable `verify_bundle` and `bundle_fields`
helpers handle authenticated row transport. Projecting the complete
compiler still requires the remaining source projectors.

### Rebuild the validator and run the linked compiler in isolation

Fetch the published recursive-validator revision
`c8298b23db9e15d996271d31e2bd8bbd71ef6526` and the two reader revisions
listed above. Run the authenticated-bundle command with the following
additional pins, using a fresh output directory.

```sh
git fetch --no-tags origin c8298b23db9e15d996271d31e2bd8bbd71ef6526
```

Pass `--kernel-revision c8298b23db9e15d996271d31e2bd8bbd71ef6526` and
`--kernel-snapshot c8a8456aa79023aefa9f9afeacc8dcb8ed9ec326c83fd3aa5710c439a03aa81d`.
Use `--reader-build-receipt` with a previous authenticated reader
build receipt to reuse the reader if its Stage 0 seed, host tools,
and complete source bundle match. The kernel bundle is always archived
from the new pinned kernel revision. Then run the validator proof with
the same pinned host tools.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.native_recursive_validator \
  --checkout "$PWD" --bundle-receipt "$work/validator-bundle/bundle.json" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --cargo-home "$cargo_home" --bwrap-sha256 "$bwrap_sha256" \
  --output "$work/recursive-validator-proof"
```

The preparation phase uses the published test's native reference builder.
It records the native projector invocations and shuts down the server.
The measured phase removes both native seed executables. The confined
reader then authenticates the published compiler and dependencies and
hands the exact validator, capacity, offset, read, span, and emitter
rows to the projected executable. The second projector links the first
pass's regenerated validator and emitter. The final executable links
the second pass's Rust and the retained launcher with the pinned native
stdio archive. Each acceptance and refusal must match the native
reference output and status. The final LSC output also compiles and runs.

The receipt records the source row, producing executable, and Rust hash
for each module. The initial source-projector modules, the seed-projected
runtime launcher, and the host-only argument and byte transport are
retained inputs. Rustc and the linker are host tools. The projected
compiler and each runtime test run in the same confinement as the
projector. ELF hashes identify actual builds separately from byte-exact
Rust comparisons. On a failure the command preserves the failing phase
and completed invocations in `failure.json`.

The proof scope is `isolated-authenticated-recursive-validator-and-launcher`.
A same-source Stage 2 requires rebuilding the retained projector and
launcher inputs as well.

### Use the offline multi-binding Stage 0 seed

The offline seed producer archives the public Rust producer
`5a95f3af4a00548e2e7c38e25a858613a85eacc2`, builds with locked cached
Cargo dependencies, and emits the authenticated v16 validator kernel.
Its explicit binding file pins both `bootstrap_scalar.main` and
`bootstrap_scalar.run_frame`. It checks two identical Rust emissions
and a wrong-main-pin refusal with empty stdout.

```sh
git fetch --no-tags origin 5a95f3af4a00548e2e7c38e25a858613a85eacc2

PYTHONPATH=tools python3 -B -m bootstrap.native_offline_seed \
  --checkout "$PWD" --bundle-receipt "$work/validator-bundle/bundle.json" \
  --output "$work/offline-seed" --cargo-target "$work/offline-target" \
  --cargo-home "$cargo_home" --cargo "$rust_bin/cargo" --rustc "$rust_bin/rustc" \
  --linker "$bootstrap_linker" --z3 "$bootstrap_z3"
```

With an interrupted target, use `--reuse-cargo-target` to reuse its
dependency products. The target must have no Stage 0 executable.
Use a fresh output directory. `--cargo-attempts` retries killed
compiler subprocesses and records each Cargo result.

Add `--offline-seed-receipt "$work/offline-seed/offline-seed.json"` to
the recursive-validator proof command. Its preparation links O0 and O3
reference executables from the verified Stage 0 Rust. The harness records
each remaining MCP build, including the observer and stdio archive, and
rejects any MCP build of the validator kernel in this mode. Projection
of the initial projector modules and runtime launcher still uses the
offline-linked seed. The two measured passes and final launcher checks
use the same confinement and fixture parity checks.

### Verify the regenerated command entry and normal launcher

Fetch the published entry compiler at
`57235debb158ea330da22c98fd000dab9c65963a`. It extends the published
v17 launcher chain with a v18 seed bundle. Prepare its authenticated
bundle with the same `bootstrap.native_source_bundle` command as above.

```sh
git fetch --no-tags origin 57235debb158ea330da22c98fd000dab9c65963a
```

Pass `--kernel-revision 57235debb158ea330da22c98fd000dab9c65963a` and
`--kernel-snapshot 905cb366e50d90a924133b7a9da0a4282150ba2082ef124b0a5b1dd29eacba93`.
Keep the separate authenticated v16 bundle for the archived command entry.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.native_recursive_entry \
  --checkout "$PWD" --bundle-receipt "$work/entry-bundle/bundle.json" \
  --parent-bundle-receipt "$work/validator-bundle/bundle.json" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --cargo-home "$cargo_home" --bwrap-sha256 "$bwrap_sha256" \
  --output "$work/isolated-entry-proof"
```

The harness runs the published entry test's build and parity cases. The
confined reader checks the archived command entry against the v16
bundle. It checks the normal launcher, shared row projector, call
projector, and launcher projector against the v18 bundle. These five
field streams must match the native reference byte for byte.

The missing-main control requires rustc to exit 1 with E0601 and leave
no executable. Both measured passes regenerate the command main in the
isolated entry producer. Pass two links the normal launcher emitted by
pass one. Each pass checks the published source-command and native
process cases, and compiles and runs the published local-call assertions.
The seed must be retired before any measured executable runs.

The receipt separates the 18 carried projector modules, the two
additional entry-producer functions from the seed, the host argument
transport and stdio archive, and the genuinely regenerated command and
runtime modules. It records the ELF used by each call independently of
the Rust source hashes. The scope is
`isolated-authenticated-recursive-entry`.

When the offline producer admits this bundle, run
`bootstrap.native_offline_seed` with the v18 bundle and the existing
`--reuse-stage0-receipt "$work/offline-seed/offline-seed.json"` instead
of `--cargo-target`. The reuse check compares the exact Rust producer
source archive, host tools, and executable hash. The producer re-emits
the v18 Rust twice and verifies the wrong-main-pin refusal. Pass its new
receipt as `--offline-seed-receipt` to use the offline-linked reference
kernel. The observer, stdio, and initial seed projections remain
separately recorded preparation inputs.

### Verify the two-leaf reduction in seed-only projectors

Fetch the published reduction and prepare a new authenticated bundle with
`bootstrap.native_source_bundle`. Keep the v16 validator bundle for the
archived command entry.

```sh
git fetch --no-tags origin 59732e043ee8d20d2024aad8f5274ace8863fa15

PYTHONPATH=tools python3 -B -m bootstrap.native_source_bundle \
  --checkout "$PWD" --output "$work/net-bundle" \
  --kernel-revision 59732e043ee8d20d2024aad8f5274ace8863fa15 \
  --kernel-snapshot ce0d0c0b10c25024a6aa918986f54020d49b12c745beb1ea5464ea5382ab7f8c \
  --seed-receipt "$seed_receipt" --reader-build-receipt "$work/validator-bundle/bundle.json" \
  --toolchain-bin "$rust_bin" --cargo-home "$cargo_home" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --z3 "$bootstrap_z3" --z3-sha256 "$bootstrap_z3_sha256"

PYTHONPATH=tools python3 -B -m bootstrap.native_offline_seed \
  --checkout "$PWD" --bundle-receipt "$work/net-bundle/bundle.json" \
  --output "$work/net-offline-seed" \
  --reuse-stage0-receipt "$work/offline-seed/offline-seed.json" \
  --cargo-home "$cargo_home" --cargo "$rust_bin/cargo" --rustc "$rust_bin/rustc" \
  --linker "$bootstrap_linker" --z3 "$bootstrap_z3"

PYTHONPATH=tools python3 -B -m bootstrap.native_net_projection \
  --checkout "$PWD" --bundle-receipt "$work/net-bundle/bundle.json" \
  --parent-bundle-receipt "$work/validator-bundle/bundle.json" \
  --offline-seed-receipt "$work/net-offline-seed/offline-seed.json" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --cargo-home "$cargo_home" --bwrap-sha256 "$bwrap_sha256" \
  --output "$work/isolated-net-proof"
```

Use a fresh output directory for each command. The source reader verifies
seven unchanged field streams, including `field_end` and the implementation
of `lower_emitter`. The runner verifies the full Rust bytes passed to rustc,
then ties the linked executable hashes to the actual confined invocations.
The second producer links the first producer's `field_end` output. Each
launcher links its own producer's `lower_emitter` output. The link controls
require E0601 for a missing main and E0425 for each missing projector leaf.

The receipt verifies 16 carried launcher projector modules and two
producer-only functions, down from 18 and two. It reports host stdio,
transport, toolchain, and runtime inputs separately. The offline seed emits
the initial kernel Rust. Native observation and the host stdio archive can
still use MCP during preparation. Both native reference kernels must be
retired before the confined measurement.

The O0 and O3 receipts compare assembled Rust, exit status, stdin, stdout,
and stderr for each producer and launcher pass. They record the ELF hashes
separately. This proof covers two regenerated leaves with 18 seed-only
inputs still carried forward. Stage 2 requires rebuilding those inputs.

To reuse the public v14 host archive, take the `stdio-archive.json` and
sibling `libllmlang_native.rlib` produced by
`stage0_v14_launcher produce-stdio` from
`8cc39a975b95f1a127ab82bf705d8999884a68fb`. Add
`--stdio-receipt "$work/v14-stdio/stdio-archive.json"` and
`--stdio-receipt-sha256 "$stdio_receipt_sha256"` to the proof command.
The runner compares the receipt's stdio and dependency files with the
v19 checkout, checks the rustc and archive identities, and uses that
archive for O3. O0 still builds its host archive during preparation.

### Audit the v17 own-entry handoff against v19

Use the saved O0 and O3 `own-launcher-*` ELFs and sibling Rust files
from the published `5d822ec12cd68b41246c3ec0c2a05226d89fad86`
gate. Keep the v19 proof's `producer-O3-2`, `compiler-O3-2`, and
their sibling Rust files.

```sh
git fetch --no-tags origin 5d822ec12cd68b41246c3ec0c2a05226d89fad86 \
  4f43fe264395233932d6cca431737b7cc0bc01de \
  59732e043ee8d20d2024aad8f5274ace8863fa15

PYTHONPATH=tools python3 -B -m bootstrap.native_entry_handoff_audit \
  --checkout "$PWD" --gate-receipt "$work/v17/recursive-entry-gate.json" \
  --gate-sha256 "$v17_gate_sha256" \
  --net-receipt "$work/isolated-net-proof/evidence.json" --net-sha256 "$net_receipt_sha256" \
  --net-producer "$work/isolated-net-proof/producer-O3-2" \
  --net-compiler "$work/isolated-net-proof/compiler-O3-2" \
  --parent-bundle-receipt "$work/validator-bundle/bundle.json" > "$work/v17-v19-handoff.json"
```

The authenticated v17 row reproduces the command entry linked into both
v17 launchers. The v19 second-pass producer accepts the authenticated
v16 row and refuses v17. The rebuilt v19 launcher refuses both full-entry
requests. These are compiler admission checks. The comparison records the
v18 and v19 producer requests for each of the three projector modules.
Only `field_end` has identical canonical fields and Rust across the two
receipts. The guard and lowerer still have Stage 0 provenance in v19.
The v17 runtime also carries a Stage 0 compiler library. The receipt
lists its ABI wrappers, host stdio, and the audited runtime tools separately.

### Verify the five portable scanners in v20

Fetch the scan closure at `6c7230836efe64fe04c82072f04636be83942c6d`.
Use the two-leaf proof's bundle and offline-seed commands with this
revision and snapshot
`755e858a96f93ea6d2457b91096e469887d3d8b6dfed1c8f491cb7d20451cd58`.
Keep the v16 bundle and the successful v19 proof receipt.

```sh
git fetch --no-tags origin 6c7230836efe64fe04c82072f04636be83942c6d

PYTHONPATH=tools python3 -B -m bootstrap.native_portable_scanners \
  --checkout "$PWD" --bundle-receipt "$work/scanner-bundle/bundle.json" \
  --parent-bundle-receipt "$work/validator-bundle/bundle.json" \
  --offline-seed-receipt "$work/scanner-offline-seed/offline-seed.json" \
  --prior-net-receipt "$work/isolated-net-proof/evidence.json" \
  --prior-net-sha256 "$net_receipt_sha256" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --cargo-home "$cargo_home" --bwrap-sha256 "$bwrap_sha256" \
  --output "$work/isolated-scanner-proof"
```

The same optional host stdio receipt can supply O3 after its source and
tool checks pass. The audit verifies `token`, `quoted`, `read_i32`,
`operator`, and `parse_helper` against their authenticated v19 fields and
Rust. Both v20 launchers link those five modules from their own producer.
Each missing module triggers a separate link failure. The seed validator
mode still admits the first three scanners and refuses the operator and
helper parser. Both measured passes run the scanner boundary assertions
and compare the producer, launcher, and scanner-probe Rust and process
results across O0 and O3.

The receipt accounts for the reduction from 18 to 13 seed-only compiler
modules. It records host stdio, transport, runtime fixtures, and link
inputs separately. ELF hashes identify individual builds. Stage 2 still
requires rebuilding the carried inputs.

### Verify the ten portable launcher projectors in v21

Fetch `77c234a5bfedbaeb95de3520bf6735f345b2eb0a` and prepare its
authenticated bundle and offline seed. Use the preceding commands with
snapshot `084ad95c711128a72a86eed0c5917af097be3723a266d5499237eb6bb1c6f3a0`.
Keep the v16 reader bundle and the v20 scanner proof's `evidence.json`.
If the scanner receipt is compressed, decompress it and pin the SHA-256
of the resulting JSON.

```sh
git fetch --no-tags origin 77c234a5bfedbaeb95de3520bf6735f345b2eb0a

PYTHONPATH=tools python3 -B -m bootstrap.native_portable_projectors \
  --checkout "$PWD" --bundle-receipt "$work/projector-bundle/bundle.json" \
  --parent-bundle-receipt "$work/validator-bundle/bundle.json" \
  --offline-seed-receipt "$work/projector-offline-seed/offline-seed.json" \
  --prior-net-receipt "$work/isolated-scanner-proof/evidence.json" \
  --prior-net-sha256 "$scanner_receipt_sha256" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --cargo-home "$cargo_home" --bwrap-sha256 "$bwrap_sha256" \
  --output "$work/isolated-projector-proof"
```

The optional pinned host stdio receipt can supply the O3 archive. Each
pass checks that the ten projectors' authenticated fields and generated
Rust match the v20 receipt, and that the linked launcher consumes the
Rust emitted by its own producer. The generated producer rejects eleven
wrong inputs with empty output. The launcher and producer missing-module
controls check each omitted source and required compiler diagnostic.

The receipt names the three remaining Stage 0 modules and records each
selected source, seed executable, and emitted Rust hash. The launcher
carries the `row_projector` dispatcher. The entry producer carries the
`project_command_entry` checker and `lower_command_entry` lowerer. Host
stdio and the argument transport remain separate. The proof compares
Rust and process results and records individual ELF hashes. Stage 2
still requires rebuilding the three carried modules.

### Verify the v22 row dispatcher and archived checker probe

Fetch `fb587274bde200c462db2ff2cacdd25fd4098f7b` and prepare its
authenticated bundle and offline seed with snapshot
`a464fc9e37200ef96f923aac7ebcca3d9778d30bacacbb5e42c1401d321b37f8`.
Keep the v21 projector bundle and proof receipt and the v16 reader bundle.

```sh
git fetch --no-tags origin fb587274bde200c462db2ff2cacdd25fd4098f7b

PYTHONPATH=tools python3 -B -m bootstrap.native_row_dispatcher \
  --checkout "$PWD" --bundle-receipt "$work/dispatcher-bundle/bundle.json" \
  --parent-bundle-receipt "$work/validator-bundle/bundle.json" \
  --archived-checker-bundle-receipt "$work/projector-bundle/bundle.json" \
  --offline-seed-receipt "$work/dispatcher-offline-seed/offline-seed.json" \
  --prior-net-receipt "$work/isolated-projector-proof/evidence.json" \
  --prior-net-sha256 "$projector_receipt_sha256" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --cargo-home "$cargo_home" --bwrap-sha256 "$bwrap_sha256" \
  --output "$work/isolated-dispatcher-proof"
```

As in v21, the optional pinned host stdio receipt can supply the O3
archive. Both measured launchers link the `row_projector` Rust emitted
by their own producer. The dispatcher omission must give E0425 for
`project_row` and leave no executable. The receipt compares Rust and
process results across O0 and O3 and records individual ELF hashes.

The reduction from three to two Stage 0 inputs leaves
`project_command_entry` and `lower_command_entry` active in the entry
producer. A separately linked probe uses the authenticated v21 checker,
the carried lowerer, and the current field reader. The probe emits the
canonical entry and refuses the wrong dependency snapshot and dispatcher
requests. The receipt excludes this probe from the active closure.

### Run the checked-in Hello World, Echo, and Calculator cases

`bootstrap.native_example_cases` reads all 41 process contracts from
the three committed v22 example packages. The receipt records raw
argument and stream bytes as hex, including empty and non-UTF-8 arguments.
It preserves the exact process exit code and uses the contract's
capture, broken-pipe, or full stdout sink.

Use the existing executable server and the same host tools as the other
proof commands. Calculator requires the pinned Boogie 3.5.5 verifier.
The `--server` run records the results as a native seed baseline.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.native_example_cases \
  --checkout "$PWD" --output "$work/example-seed-proof" \
  --server "$llmlang_server" --boogie "$boogie" \
  --rustc "$rust_bin/rustc" --linker "$bootstrap_linker" \
  --z3 "$bootstrap_z3" --cargo-home "$cargo_home"
```

To exercise the v22 compile gate, add the uncompressed dispatcher
`--gate-receipt`, its `--gate-sha256`, and the v22
`--reader-bundle-receipt`. Keep the measured executables and Rust beside
their recorded paths. The reader attempts exact selected-field export.
If it refuses, the runner records the refusal and uses the repository's
native seed byte observer to supply fields for the isolated producer
gate. The receipt distinguishes seed-observed fields and compile refusals
from runtime errors such as Calculator's division by zero.

When both stages implement the package-directory-to-Rust interface,
supply `--stage1` and `--stage2` in place of the server and gate
arguments. Each compiler receives the same absolute example package
paths. The same process contracts run on each emitted program, and all
Rust and observations must match across the two compilers. This mode
assumes the separate bootstrap proof has already established the two
compilers' lineage.

Use the [clean-checkout inventory](clean-checkout.md) to verify the pinned
case inputs independently and identify the remaining admission and lineage
requirements.

### Authenticate the checked-in Hello World package

`bootstrap.hello_world_fields` builds a separate LLMLang-authored reader
profile for the exact v22 Hello World package. The runtime takes the
package directory and an explicit dependency root:

```sh
hello-reader-O0 selected-fields "$package" 0001-hello-world.main \
  "$snapshot" "$implementation" "$contract" "$signature" "$dependency_root"
```

The dependency root contains the archived `builtin`, `syscalls`, and
`stdlib` directories. The reader verifies the checked-in declarations,
table dumps, and indexes for all four packages. It decodes the function
and signature from the authenticated dump buffers and writes their
existing length-prefixed fields. The native observer supplies the
independent comparison fingerprint. This exact-byte profile accepts
only the pinned v15 Hello World fixture and its dependency closure.

Run `PYTHONPATH=tools python3 -B -m bootstrap.hello_world_fields --help`
for the pin and tool arguments. Use the pre-existing pinned server for
package publication and Stage 0 for Rust emission. The proof compares
the O0 and O3 fields with the archived native observer fingerprint and
exercises integrity and pin refusals. `--baseline JSON SHA256` verifies
that the four historical portable-producer refusals used those exact
bytes. `--producer ELF SHA256` repeats the refusal using freshly
authored fields and a supplied producer. The published reader result
establishes admission and field export. The package-to-Rust command
still requires producer support for the Hello World entry.

### Verify the v23 active checker and rewriter

Fetch `cb4cebb62c554adf10fca660d560b7694b5a69b8` and prepare its
authenticated bundle and offline seed with snapshot
`4a08cb8219d370f20832d0bbe219dc69154eeca812798b84b04a55edb77f4585`.
Use the v22 dispatcher proof as the previous receipt and the v21 bundle
for the separate archived checker probe.

```sh
git fetch --no-tags origin cb4cebb62c554adf10fca660d560b7694b5a69b8

PYTHONPATH=tools python3 -B -m bootstrap.native_active_checker \
  --checkout "$PWD" --bundle-receipt "$work/checker-bundle/bundle.json" \
  --parent-bundle-receipt "$work/validator-bundle/bundle.json" \
  --archived-checker-bundle-receipt "$work/projector-bundle/bundle.json" \
  --offline-seed-receipt "$work/checker-offline-seed/offline-seed.json" \
  --prior-net-receipt "$work/isolated-dispatcher-proof/evidence.json" \
  --prior-net-sha256 "$dispatcher_receipt_sha256" \
  --server "$llmlang_server" --rustc "$rust_bin/rustc" --z3 "$bootstrap_z3" \
  --linker "$bootstrap_linker" --linker-sha256 "$bootstrap_linker_sha256" \
  --cargo-home "$cargo_home" --bwrap-sha256 "$bwrap_sha256" \
  --output "$work/isolated-checker-proof"
```

The v23 warmup uses the seed-emitted rewriter and two exact framed rows
from the generated reader. The host transport pins those frames and
passes their bodies and signatures to the LLMLang rewriter. The first
measured producer links the checker and rewriter emitted by that
warmup. The second measured producer links the corresponding outputs
of the first. The omission controls require E0425 for each absent
producer module. Both optimization levels compare the warmup and measured
producer Rust, launcher Rust, and process results.

The active closure carries only the authenticated v22
`lower_command_entry`. The separate archived checker probe and the
one-time seed rewriter warmup have their own provenance. The receipt
keeps host stdio, frozen transport fixtures, and individual ELF hashes
separate. This proof covers the reduction from two persistent compiler
inputs to one.
