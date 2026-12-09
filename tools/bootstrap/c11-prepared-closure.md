# Reachable source of the prepared C11 graph command

Run this source inventory from a checkout of the fixture:

```sh
python3 -B tools/bootstrap/c11_prepared_closure.py --checkout "$PWD" > closure.json
```

The report walks literal implementation and required-contract pairs from
the stdin implementation and both of its dispatch targets. It reads the
checked-in function tables, checks that every explicit callee has a row,
and prints full implementation and signature pins. It records all
branches and lists qualified calls separately. It is a static source
inventory, with kernel/runtime behavior measured by the native fixture
tests. It does not resolve targets for arbitrary packages or prove that
every recorded edge executes.

## Current command

The MCP fixture publishes a small `main() -> ExitStatus` thunk which
selects prepared mode. The stdin implementation `af46593f…` reads bytes,
retries interrupted reads and emits the resulting text. Prepared dispatch
`a685d640…` accepts one row for capacity or a guarded read, three for
span, and five for the validator. Its canonical catalog snapshot is
`44ad59677d62690155e6b20e7fcd61eaabb58a4d75bc6b5222f30662cb7e5d81`.
The lowering fixture snapshot is
`9c30b6c263049707c8502f2e9fb815abd4e8f9368779b58068ae3eb36b9b7a7a`.

| Root | Lowering fixture rows | v24 rows | SPG reader rows |
| --- | ---: | ---: | ---: |
| Prepared dispatch | 44 | 9 | 1 |
| Direct frame dispatch | 3 | 5 | 0 |
| Stdin implementation, both branches | 47 | 9 | 1 |

Counts include the root and each reached definition once. Direct and
prepared roots share code. The separately published `main` thunk and
qualified host operations are outside these columns.

### What runs on the prepared path

- `d74cc35d…` frames the incoming fields. The LLMLang SHA-256
  implementation `b137446b…` from the reader checks exact selected bytes
  in the command. The separately run v24 exporter authenticates the
  pinned catalog and selects rows before streaming them. Its C SHA
  provider belongs to the exporter process.
- The checked source token path feeds capacity, offset and guarded read.
  The span row `5719c493…` now also produces the checked I32 addition and
  local call records from `let last = offset + 4_i32;` at [468, 494) and
  the selected read at [506, 659). The validated call passes the borrowed
  input followed by I32 slot 5. The remaining suffix [660, 948) lowers
  the first zero check, the two checked updates, the loop close, the
  distinct call with `end` at [751, 903), the second zero check and the
  terminal return. The source prefix also supplies the count guard,
  two initializers, loop entry, offset call and result match, and
  offset bounds. All 15 span records are emitted from the selected
  source and consumed by the existing typed C11 renderer.
- `8dc9f7c8…` is the executable direct-frame validator. Its four v24
  callees are capacity `5209a0ce…`, span `5719c493…`, offset
  `40241c20…` and guarded byte read `c9a88278…`. They remain real
  compiler dependencies wherever the frame validator is used.
- The validator's first two selected calls now lower from the admitted
  source to a private typed record. It carries the nonnegative I32
  operands for capacity in argument order, alongside the already
  validated size conversion and match shape. The ordinary validator
  emitter renders the capacity calls from those operands. A private
  receipt retains both original call and immediate ranges as U32.
- The following validator source fragment binds the frame profile
  predicates, checks the header and arity, derives the record count
  for the existing frame layout, and verifies the exact selected span
  implementation and contract. A typed record drives the C11 profile
  cases and header operands. A private receipt records the eleven
  original operand and span-call ranges as U32.
- The following state declarations bind the fixed zero-filled 256
  element kinds and mutable arrays and emit typed initializers for
  the two block positions, closer, exit flag and record index. The
  C11 renderer consumes those five values. The private source receipt
  records their U32 ranges.
- The record loop entry now checks the index/count guard, the exact
  offset match and guarded byte read, and the first three operand
  reads plus the last-byte zero test. The typed displacements drive
  the C11 instruction-byte assembly, with a checked five-byte record
  window. The receipt identifies the loop guard, the two calls and
  the four operands in the original source.
- The operand-rule emitter lowers the next source fragment into typed
  padding and scope-guard operands. The record carries the two padding
  comparisons, invisible-kind defaults, end displacement and the two
  close opcodes. The C11 renderer preserves the visibility checks
  before indexing kinds and uses the typed unary padding operand in
  its rule gate. The private receipt retains all seven U32 ranges.
- The first eight opcode arms lower to eleven typed rule rows. The
  parser checks each admitted opcode and alternation, and reads
  operand and result kinds from source. It derives the parameter,
  Bool immediate and guard-opening actions after checking their
  binding and body forms. Guard opening verifies both block-position
  assignments and the closer. The same row renderer emits these
  rules and the remaining fixture rules. The private receipt
  preserves each arm's U32 range in the original body.
- `affaf882…` verifies the selected eight-field envelope and carries the
  exact implementation, required contract, signature, unqualified
  platform fields and ordered dependency pins into the source checks.
  Mode 1 uses `81bccf65…` and mode 2 uses `f32290ff…`. Both return
  a Boolean after consuming the whole source using the old token and
  pin readers. The fixture's derivation removes the formatter from
  each pinned source guard, and the native regression checks the three
  derived bodies against the published SPG before comparing admissions.
- The report's `legacy_rust_rows` lists eight v24 identities removed from
  the executable graph of both stdin branches. The old dispatcher
  `3f6971a5…`, mode-1 `b4baed71…` and mode-2 `460809f3…` no longer
  run there, and neither do the old scalar branches `085319a7…`,
  `e9b8e772…` and `dbde2abe…`, byte emitter `abb97c4e…` or launcher
  `d5f79482…`. The Rust differential still uses the original compiler.
  Shared framing and source readers `d74cc35d…`, `cf609c00…`,
  `5dad9395…` and `80565129…` remain real dependencies.

## Candidate native package command

Keep the prepared command as the pinned-catalog benchmark. A native
package command will need an authenticated directory reader and selection
of exact package, binding, contract, signature and dependency rows, then
the same typed source and C11 emission path. Establish its reachable
compiler definitions from that entry and link newly emitted bodies.
The current prepared command accepts bounded preselected rows on stdin.

The process boundary includes entry/exit status, byte-oriented streams,
interrupt and output failure handling, allocator and growable byte
buffers, borrowed and mutable slices, checked bounds and integer
operations, and stream cleanup. The directory root will also require
opaque path/argument bytes and explicit file-read lifetime and error
behavior. Report these independently of the LLMLang call count. The
test harness's current native artifact flags do not demonstrate a
standalone post-seed C11 runtime.

The remaining opcode arms start at close-guard r and continue through the remaining scope actions and index advance.
The span now has a complete source-derived typed body for the precise
admitted form. The validator still uses the fixture's pinned typed shape.
The measured command also needs wider package and output transports
before it can emit and rebuild its own compiler. The catalog benchmark
and the source inventory cover the existing prepared command.

See the [original exporter-to-C11 differential](v24-export-to-c11.md)
and the [C11 bootstrap acceptance plan](../../plan-bootstrap.md).
