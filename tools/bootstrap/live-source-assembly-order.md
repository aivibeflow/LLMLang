# Trace the live producer assembly across invocations

This offline check uses the original and independent receipts for
`37f892bddf5784d157f67dae25dbc2eda120424a` and the archived raw
`producer-O0-1.rs` from the independent run. The original run's raw
producer file was removed by its temporary-directory cleanup. The
checker reconstructs it by finding the unique assembly of unchanged
module bytes whose full SHA-256 matches the original receipt. It tests
all six orders of the three authenticated modules and keeps the
field reader, separator bytes, and host transport byte-exact.

```sh
tar -xOzf "$receipts/measured-rust.tar.gz" producer-O0-1.rs > "$work/producer-O0-1.rs"
PYTHONPATH=tools python3 -B -m bootstrap.native_live_assembly \
  --published "$receipts/published.json.gz" --rerun "$receipts/rerun.json.gz" \
  --producer-rust "$work/producer-O0-1.rs" --check-hash-seeds
```

The first difference is byte offset 91,803, line 232, column 4.
Both measured passes at O0 and O3 contain the same four compiler
modules. The published assembly places `project_command_entry` before
`lower_authenticated_source`. The rerun swaps them. The shared prefix
contains `field_end` and `lower_command_entry`. The equal host
transport suffix begins at offset 104,100 in both files and has
SHA-256 `60e8ceea58aefd8d19dcab0e57ab6bdfad5cde3f7b4a65fdea608ef818ed5dde`.

| Run | Complete measured producer Rust SHA-256 |
| --- | --- |
| Published | `ba6f1549aaa3dda2e4de55b213d5f1edb9eaeffe0312cd1af3b3d210ec9d8424` |
| Independent | `dd10f6654a873ec1b0bb91373e02b4b57af71e1b86f199ee71302070f1aa7108` |

In the pinned
`draft/build/server/tests/bootstrap_scalar_net_projection_e2e.py`, line
612 collects `targets` into a set. Line 821 uses the set's iteration
order to create `active_rust`. Lines 690–694 and 717 preserve that order
when concatenating modules for the next producer. The optional replay
uses Python 3.12.16 with `PYTHONHASHSEED=1` and `3` to reproduce
the two complete assembly hashes without running a compiler. A native
orchestration change can use the authenticated request order to build
`active_rust` and keep the set for membership checks.

The original and independent receipts also record different reader SHA
and stdio archive hashes, different ELF hashes, and identical
assembled launcher Rust. A separate Rust 1.85.1 control built the same
reader SHA wrapper and relinked the same launcher Rust at two absolute
source paths. It held the launcher stdio archive, tool, flags and source
bytes fixed. Both resulting artifacts contained their respective
source paths. The control establishes path sensitivity independently
of the producer order. Attribution of every original archive and ELF
difference remains open.

The full producer inputs differ across invocations. Exact per-module
Rust and host transport bytes match. The two invocations' checked
commands and launcher Rust match. The check compares raw producer bytes. Final ELF reproducibility remains
open.
