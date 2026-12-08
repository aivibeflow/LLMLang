# Exact Calculator admission and arithmetic projection

The Calculator profile authenticates the v15 package at
`a1d16f49cbb4e603a42722000fd9359d0f96dcc2bdff3120859bf3780d41c1dc`
from source revision `fb587274bde200c462db2ff2cacdd25fd4098f7b`. The
explicit dependency directory supplies `builtin`, `syscalls`, and
`stdlib` in that installation order. The root directly declares
`builtin` 0.4.32 and `stdlib` 0.9.41. The `syscalls` package is in
the transitive closure. File digests bind the exact declarations,
dump tables, and indexes for all four packages.

Use the Stage 0-produced reader with the pinned entry arguments.

```sh
calculator-reader-O0 selected-fields "$package" 0003-calculator.main \
    "$snapshot" "$implementation" "$contract" "$signature" "$dependency_root"
```

`selected-fields` emits the entry function and signature as eight
length-prefixed fields. `closure-fields` emits that pair first, then
one pair per arithmetic implementation in ascending implementation-hash
order. Run `PYTHONPATH=tools python3 -B -m bootstrap.calculator_fields --help`
for the reproduction command and tool pins. The proof compares all five
pairs with a separately built native observer. Both readers consume the
binary package dump files. The fixture keeps process-case and verification
records opaque while authenticating their exact bytes.

| Checked-in operation group | Current boundary |
| --- | --- |
| Open stdin, read in 4,096-byte chunks, retry interruption, collect through the first LF or EOF | Project the source read loop onto the Linux stdin primitives |
| Split on space, tab and CR, require three tokens, parse optional sign and ASCII digits with checked accumulation | Translate source operations and preserve the source control flow |
| Call the exact four pinned binary `I64` implementations | `arithmetic-rust` parses each authenticated arithmetic body, derives its checked Rust operation, and distinguishes zero division from overflow |
| Format signed decimal plus LF using an unsigned magnitude, including minimum `I64` | Translate source operations and preserve the source control flow |
| Select stdout for success and stderr for diagnostics, write all bytes, return the specified status | Project the source stream selection and write to the Linux stdout/stderr primitives |

The arithmetic proof executes the emitted leaves at O0 and O3 and
compares 81 operand pairs per operation with an independent `I128`
oracle. Full Calculator process contracts remain a subsequent
two-stage check.

## Project the Calculator entry

Use `bootstrap.calculator_projector` after generating the authenticated
reader receipt and its adjacent O0/O3 executables. The dedicated
projector takes `project-calculator-entry`, the Calculator snapshot,
entry implementation, contract and signature, then the pinned
`builtin`, `syscalls`, and `stdlib` snapshots. Pipe the reader's
5,525-byte `closure-fields` output into its stdin. The first 4,157 bytes
are the separately checked entry pair.

The projector lowers the canonical entry's operations and keeps its
control flow and literals. It resolves each call from the implementation
and contract fields of the four arithmetic rows. The emitted Rust
links Linux file-descriptor primitives for stdin, stdout, and stderr.
The process cases exercise record boundaries, tokenization, arithmetic
errors, and routing as separately named observations.

The proof compares all 27 checked-in cases at O0 and O3 against the
hash-pinned native receipt. Supply `--native-elf` with the original
pinned executable to replay those native observations. The dedicated
projector is produced by Stage 0. Integration into the measured
authored compilers and their runtime comparison remain separate.

## Regenerate in the measured compiler cycle

Run `PYTHONPATH=tools python3 -B -m bootstrap.calculator_stage_cycle --help`
for the captured-cycle proof. Supply the archived v22 cycle receipt and
its per-generation Rust captures, the frame comparison receipt, the
maintained SHA input, and the pinned native Calculator receipt. The
proof regenerates the Calculator module in each measured producer and
links that generation's output to its matching launcher. The exact
Calculator compiler row has a separate 18 KiB profile bound. The v22
routes retain their original input limits.

The resulting compiler accepts the absolute Calculator package directory
as its single argument and reads the explicit dependency directory from
`LLMLANG_CALCULATOR_DEPENDENCIES`. The filesystem adapter exposes
`calculator_package::project` so combined launchers can register the
Calculator and Echo package routes separately.

The proof compares full emitted Rust and all 27 checked-in observations
in both generations at O0 and O3. It also repeats the frozen v22 lowerer,
checker and 22 compiler frames. The native receipt and fresh authored
observations have separate entries in the report. Supply the exact
`--native-elf` to repeat the native execution locally. This experiment
re-links verified captures. Fresh clean-checkout lineage remains a
separate proof.
