# ADR-016 bootstrap conformance

[ADR-016](../../draft/adr/016-compiler-bootstrap.md) calls for a Rust seed,
a compiler written in LLMLang, and a repeat build of that compiler. The
driver builds the seed with Cargo. It runs the seed on the compiler's SPG
package and builds the emitted Rust as Stage 1. It runs Stage 1 on the
same package and builds that output as Stage 2. Stage 2 emits Rust from
the same package again. The driver compares the Stage 1 and Stage 2
emissions byte for byte.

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

For a full run, add `--reference-receipts "$reference_receipts"` to the
command above. The directory must contain the four unmodified comparison
receipts from the pinned unified proof, named `hello-stage-cycle.json`,
`echo-stage-cycle.json`, `calculator-stage-cycle.json`, and
`native-baseline.json`. Preflight checks their exact hashes when this
directory is supplied. The cold run publishes the three portable SPG
packages again using the fresh daemon and pairs them with the pinned
comparisons. It uses only the producer and launcher Rust and host stdio
captured during the current run. The report distinguishes historical
native observations from any replay of a retained native ELF.
