# Bound v24 clean-checkout gate checkpoint

Run the clean gate with `--v24 --preflight-only`. Preflight verifies the
frozen compiler and dependency snapshots, exact package bytes, native
bindings, and 32 linked definitions. It pins the front-end runner
`64c6c91c`, complete package comparison `18e381df`, and support
regeneration comparison `32714101`. Preflight creates no build artifacts.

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
the frozen SPG files. A generated Rust file or extra compiler body
cannot serve as ABI.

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
Replaying this phase against a copy of earlier cold captures exercises
the phase independently. It does not produce a clean-checkout closure
receipt.

## Remaining package integration

The published `18e381df` evidence compares the 32 package definitions.
The `32714101` evidence also measures the scanner, full lexer and package
launcher through both passes. Both are comparison evidence. The
published support runner still takes a Stage 0-produced Rust oracle for
ABI headers and runtime scaffolding. Its command also takes the earlier
32-definition comparison receipt. That comparison may check hashes,
and the future cold adapter must keep it outside compilation inputs.

The remaining package adapter must use the fresh support preparation
above, derive its ABI and runtime linkage from declared metadata and
host primitives, and use the same freshly rebuilt executable for the
compiler package and all three example package directories per stage
and optimization level. No historical compiler Rust or ELF can fill a
link input. The gate requires Pass 2 to link Pass 1's authored support
outputs and the chain to regenerate all 32 stored definitions.

The normalized checker binds the compiler path and ELF digest to the
self-source emission and all 41 raw example contracts, compares exact
Rust and raw streams/status across stages and levels, and rejects
carried gate or support inputs. The package adapter must account for
all processes and linker inputs before it can call this checker. The
published package evidence covers 27 semantic and launcher cases and
does not satisfy the shared 41-example gate.
