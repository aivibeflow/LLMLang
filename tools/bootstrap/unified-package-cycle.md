# Shared captured package cycle

`bootstrap.unified_package_cycle` re-links both measured compiler
generations from the live v22 cycle at
`37f892bddf5784d157f67dae25dbc2eda120424a`. It uses the authenticated
SPG publications from the Hello World, Echo, and Calculator proofs.
The Echo adapter comes from `746b32546948ec659ae2f5cbcf9746220bd291ab`.
The proof checks its bytes and leaves its source in that branch. It
reconstructs each portable module recipe and authoritative file inventory
from the pinned source archives.

For each optimization level and generation, one measured producer
regenerates all three package modules. The matching launcher links the
three outputs of that invocation set. The launcher accepts a single
absolute package directory and reads the explicit dependency root from
`LLMLANG_BOOTSTRAP_DEPENDENCIES`. The exact package declaration selects
one route. That route checks its pinned inputs before emission. The
original v22 command path remains available on the same executable.

Run `PYTHONPATH=tools python3 -B -m bootstrap.unified_package_cycle --help`
for the complete reproduction interface. Supply the current SPG roots
as `--hello-publication`, `--echo-publication`, and
`--calculator-publication`, alongside the measured Rust captures and
host stdio archives. The verifier authenticates each publication's
binary tables, indexes, canonical recipe, selected binding, and
snapshot. It derives the producer arguments and row digest directly
from that publication. It runs existing executables and rustc without
starting a daemon.

The cold adapter can call `verify(args)` with `Path` values for
`hello_publication`, `echo_publication`, and `calculator_publication`.
The existing measured input pins remain in `PINNED`. The output retains
`stages`, `commands`, and the `pins` and `sha256` entries under
`module_rows`. Each module row also records the publication path and
the fresh runtime authority inventory and digest.

The result records one launcher digest per generation and optimization
level, all three modules it linked, each full program Rust digest, and
the 41 fresh process observations from that same launcher. It also
records the original v22 checker and lowerer checks, 22 frozen compiler
frames, and package and producer refusal controls. Checked-in contracts
and fresh cross-generation byte comparisons run on every invocation.
Optional `--hello-receipt`, `--echo-receipt`, `--calculator-receipt`,
and `--native-receipt` inputs are read after generation. Their pins
appear under `reference_pins`. Retained native artifacts are replayed
when their hashes match. The `native_baseline` map is empty when no
native reference was supplied.

Run `PYTHONPATH=tools python3 -B -m bootstrap.test_unified_publication`
with the three current SPG roots to check refusal of a changed
snapshot, bad index, wrong source body, rehashed wrong binding, and
truncated verification frame.

This is a captured-cycle reproduction. A fresh clean-checkout proof
must produce and attest its stage captures and module publications from
source in the current run.
