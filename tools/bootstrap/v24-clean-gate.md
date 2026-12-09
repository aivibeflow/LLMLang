# Bound v24 clean-checkout gate checkpoint

Run the clean gate with `--v24 --preflight-only`. Preflight verifies the
frozen compiler and dependency snapshots, exact package bytes, native
bindings, and 32 linked definitions. It pins the front-end runner
`64c6c91c`, complete package comparison `18e381df`, and support
regeneration comparison `32714101`. The data-only ABI adapter targets the
published unified verifier `f50b7c63`, built on `eb05900e`. Preflight creates no build artifacts.

The full v24 command still stops before Cargo. The existing v22 command
remains available without `--v24`.

## Fresh front-end and support preparation

The `v24_fresh_frontend.py` phase takes the enclosing run's
`live-cycle.json`, `live-captures` and `carrier/authored.rs`. It verifies the
capture inventory against the live receipt, builds SHA archives from
that run's maintained primitive, and recreates both checker controls
from frozen SPG bytes. It invokes the pinned route proof with those
fresh inputs. The first pass warms up the gate. The second must link
the first measured producer's emitted gate, even when the warmup and
measured Rust bytes match. The phase checks the gate's linked bytes,
input row, producer identity, omission and refusal controls.

The phase seals the exact v24 package and example directories and writes
`v24-abi.json`. The ABI records only canonical function signatures,
implementation-to-signature IDs, and type, layout and binding records.
The verifier compares the entire metadata object with its projection from
the frozen SPG files. It renders the 28 exact scanner declarations from
an allowlist of typed parameters and return types, then validates the
headers in the independently published scanner source. Four separately
authored lowering routes retain their own signatures. A generated Rust
file, evaluator or extra compiler body cannot serve as ABI.

The fixed `v24_host_primitives.rs` adapter provides the four exact
stdin/stdout linkage functions and two byte-vector functions. The
published runner supplies its declared SHA-256 primitive. The ABI
descriptor contains no Rust statements or host primitive bodies.

It also creates the input shape needed by the independent package
runner's `--policy` argument. The `v24-support-preparation` directory
contains freshly linked O0 and O3 rewriters and a receipt tying each to
this run's measured producer capture. These executables are initial
preparation. The measured package's scanner, full lexer and launcher
are derived authored support bodies with distinct source identities.
The 32 canonical package definitions retain their actual SPG identities.
Only raw stdio and SHA-256 are host primitives.

To run the front-end checkpoint after the live capture phase, materialize
the exact front-end tools in a separate directory. Put their `tools` and
`tools/bootstrap` paths first on `PYTHONPATH` and run:

    python3 -B tools/bootstrap/v24_fresh_frontend.py \
      --checkout "$checkout" --run-root "$run" \
      --rustc "$rustc" --linker "$linker" --crypto "$libcrypto"

The output `v24-frontend-inputs/checked-frontend.json` ties the front-end
receipt, linked modules, ABI and support-preparation receipt to the run.
The clean driver seals the original live command paths, logs, and capture
hashes before any consumer starts. Copied captures lack this current-run
provenance. Use `--replay` to exercise preparation from an existing
capture set. Its receipt is ineligible for cold success.

## Data-only support runner

Materialize the exact `f50b7c63` source in an isolated checkout and
apply [the ABI-only adapter](v24_package_data_abi.patch) with
`git apply --check` followed by `git apply`. The adapter changes the
support runner's input and link boundary. The authored support bodies,
source authentication, and package/support emission algorithms remain
those of the published revision.

Run the patched `bootstrap.v24_link_row_policy` with `--fresh-live`,
the matching `--frontend` directory and its receipt digest, and the
sealed `v24-input` bundle. Include this checkout's
`tools/bootstrap` directory on `PYTHONPATH` after the support runner's
`tools` directory. The only ABI input is the prepared run's
`v24-abi.json`. The patch removes the `--oracle` and `--stage0`
parameters. In explicit replay mode pass `--abi-replay`. The command
rejects old capture roots in its normal mode before creating an
output directory.

The `18e381df` and `32714101` package receipts remain comparison
evidence. The data-only adapter consumes the published authored support
sources and can check the pinned emission hashes. Neither prior receipt
nor prior compiler binaries or Rust supply a build input.

## Unified phase and remaining cold gate

After frontend preparation, run `v24_unified_phase.py` with the same run
root and its declared Rust tools and MCP server. The phase materializes
the exact f50 verifier, the pinned SPG publisher, and the Echo source.
The overlay modifies only verifier input boundaries. It authenticates
the data-only ABI and the three newly published SPG rows from the
enclosing run. The old example-suite receipt is not a parameter. Rust
and raw process outcomes are compared directly across the two measured
passes and both optimization levels.

The unified phase checks the actual ELF and command associated with
every one of the 32 v24 definition emissions, three derived support
emissions, three example projector emissions, and 41 checked-in
example cases per stage. It verifies exact Rust byte parity and binds
all example SPG rows to current publication digests. No stage can
substitute an ELF from another pass or carry prepared support beyond
the first link. The result uses the scope
`adr016-v24-unified-phase-evidence`. In replay it explicitly records
the diagnostic capture origin.

The full cold v24 command still stops before Cargo. The own-package
side of f50 consumes the actual immutable package directory through
the authored exporter and invokes the compiler on its selected
frames. The full closure gate additionally expects complete own-package
Rust emitted by a package-directory command on that same stage
executable, together with the fresh live-capture stamp. A diagnostic
replay cannot supply that cold closure receipt.

## Data-only replay result

The patched consumer replayed the freshly prepared front end from a
private copy of the earlier cold run's captures. Each of the four
measured package passes emitted all 32 exact stored definitions and
all three authored support definitions. All 85 refusals per pass, 35
definition omissions per optimization level, and 27 runtime cases per
linked witness matched the published package proof. The 28 typed
scanner headers matched the published scanner declarations. Complete
linked Rust matched across both passes and O0/O3 with the fixed host
adapter. Its SHA-256 is
0dda365fb4e32d118a7a8802eebf4080698dc86129447dc669b6e91bbfe82af0.
The data-only package receipt SHA-256 is
113b19a9a04c4b2a59efac42b0f569551cb7313e4e13f758c6b382ec85ab402c.

The unified successor also passed all 164 shared observations using
fresh example publications generated during the replay. The recorded
compiled v24 package definitions and example outcomes used the same
ELF in each stage and optimization level. The replay receipt remains
distinct from a real clean-checkout closure.

## Before the one-shot cold run

Use an isolated detached checkout of the exact approved gate commit,
with the required pinned Git objects and an offline Cargo home. Choose
a new output directory on the intended target volume. Run:

    python3 -B tools/bootstrap/clean_live_gate.py \
      --checkout "$detached_checkout" --output "$new_run" \
      --toolchain-bin "$rust_toolchain_bin" --cargo-home "$offline_cargo_home" \
      --linker "$linker" --linker-sha256 "$linker_sha256" \
      --z3 "$z3" --z3-sha256 "$z3_sha256" --v24 --preflight-only

The report includes the ABI metadata digest, committed host primitive
source digest, declared crypto artifact digests, and the intended Cargo
target path. It records available RAM after any reported cgroup limit,
free space on the output volume, and competing compiler process names.
The launch floors are 5 GiB RAM and 2 GiB free target volume. Any current
compiler or Cargo process also prevents a cold attempt. Recheck these
values at launch rather than relying on an earlier JSON report.

The gate pins the four functional inputs from the published
[own-package directory proof](v24-own-directory.md) at
`048d5d6018b0c9fd9d99205ae3ac80d0005e7e06`. The detached preflight
records and checks each Git blob. Remove `--preflight-only` for one
locked, offline, single-job attempt against the new target.
The enclosing run generates the live captures, front-end, support,
and example SPG publications. The final receipt rejects replay and
transcripts from a different run.

The final directory receipt requires the actual compiler executable
to emit complete Rust from the frozen package directory and to emit
all three example programs for the 41 contracts. Each own-package
Rust output must link. The Pass 1 link must be the exact executable
used as Pass 2, with a final linked witness from Pass 2. Raw streams,
statuses, complete Rust, and same-ELF case provenance remain required.

The normalized result uses `adr016-v24-fresh-package-closure` and
records the four compiler identities, complete own-package Rust
digests, same-run receipts, and 24 directory refusals. Native example
parity is marked unmeasured. The replay digest in the directory proof
is a comparison observation.
