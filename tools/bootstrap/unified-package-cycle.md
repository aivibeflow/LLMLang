# Shared captured package cycle

`bootstrap.unified_package_cycle` re-links both measured compiler
generations from the live v22 cycle at
`37f892bddf5784d157f67dae25dbc2eda120424a`. It uses the authenticated
SPG publications from the Hello World, Echo, and Calculator proofs.
The Echo adapter comes from `746b32546948ec659ae2f5cbcf9746220bd291ab`.
The proof checks its bytes and leaves its source in that branch.

For each optimization level and generation, one measured producer
regenerates all three package modules. The matching launcher links the
three outputs of that invocation set. The launcher accepts a single
absolute package directory and reads the explicit dependency root from
`LLMLANG_BOOTSTRAP_DEPENDENCIES`. The exact package declaration selects
one route. That route checks its pinned inputs before emission. The
original v22 command path remains available on the same executable.

Run `PYTHONPATH=tools python3 -B -m bootstrap.unified_package_cycle --help`
for the complete reproduction interface. Keep each example proof receipt
beside its `portable-package` directory and use the Rust captures and host
stdio archives from the measured cycle. The script checks the receipt,
tool, and generated module pins before compiling. It runs existing
executables and rustc without starting a daemon.

The result records one launcher digest per generation and optimization
level, all three modules it linked, each full program Rust digest, and
the 41 fresh process observations from that same launcher. It also
records the original v22 checker and lowerer checks, 22 frozen compiler
frames, and package and producer refusal controls. Retained native
artifacts are replayed when their exact hashes match the recorded
inputs. The saved native observations remain a separate comparison
source in the report.

This is a captured-cycle reproduction. A fresh clean-checkout proof
must produce and attest its stage captures and module publications from
source in the current run.
