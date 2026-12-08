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
| Open stdin, read in 4,096-byte chunks, retry interruption, collect through the first LF or EOF | Requires authored entry lowering and its stdin runtime path |
| Split on space, tab and CR, require three tokens, parse optional sign and ASCII digits with checked accumulation | Requires authored entry lowering |
| Call the exact four pinned binary `I64` implementations | `arithmetic-rust` parses each authenticated arithmetic body, derives its checked Rust operation, and distinguishes zero division from overflow |
| Format signed decimal plus LF using an unsigned magnitude, including minimum `I64` | Requires authored entry lowering |
| Select stdout for success and stderr for diagnostics, write all bytes, return the specified status | Requires authored entry lowering and the stream runtime path |

The arithmetic proof executes the emitted leaves at O0 and O3 and
compares 81 operand pairs per operation with an independent `I128`
oracle. Full Calculator process contracts remain a subsequent
two-stage check.
