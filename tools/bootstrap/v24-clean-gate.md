# Bound v24 clean-checkout gate checkpoint

Run the clean gate with `--v24 --preflight-only`. Preflight verifies the
frozen compiler and dependency snapshots, exact package bytes, native
bindings, and 32 linked definitions. It pins the front-end runner
`64c6c91c`, complete package comparison `18e381df`, and support
regeneration comparison `32714101`. The data-only ABI adapter targets the
published support-source consumer `eb05900e`. Preflight creates no build artifacts.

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

Materialize the exact `eb05900e` source in an isolated checkout and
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

## Remaining package integration

The full cold v24 command still stops before Cargo. Its final package
adapter must run the current v24 package and all three checked-in
example packages using the same rebuilt executable per stage and
optimization level. The normalized checker binds each compiler path and
ELF digest to self-source emission and all 41 example contracts, and
requires exact Rust and raw stream/status parity. It rejects a carried
gate or support input. The derived package support path measures 32
stored definitions, three derived support definitions and 27 semantic
and launcher cases. That evidence does not supply the common 41-example
run on the rebuilt v24 executables.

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
