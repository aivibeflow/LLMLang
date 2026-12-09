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
selects prepared mode. The stdin implementation `08d2e75e…` reads bytes,
retries interrupted reads and emits the resulting text. Prepared dispatch
`7173029f…` accepts one row for capacity or a guarded read, three for
span, and five for the validator. Its canonical catalog snapshot is
`44ad59677d62690155e6b20e7fcd61eaabb58a4d75bc6b5222f30662cb7e5d81`.
The lowering fixture snapshot is
`e156936bdd71854381310608fc70fa3e4c84380ce896910f265cb0fa42c7f711`.

| Root | Lowering fixture rows | v24 rows | SPG reader rows |
| --- | ---: | ---: | ---: |
| Prepared dispatch | 27 | 17 | 1 |
| Direct frame dispatch | 3 | 5 | 0 |
| Stdin implementation, both branches | 30 | 17 | 1 |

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
  input followed by I32 slot 5. The distinct terminal call with `end`
  remains at [751, 903). The surrounding span uses the existing typed
  graph, including the loop and failure edges.
- `8dc9f7c8…` is the executable direct-frame validator. Its four v24
  callees are capacity `5209a0ce…`, span `5719c493…`, offset
  `40241c20…` and guarded byte read `c9a88278…`. They remain real
  compiler dependencies wherever the frame validator is used.
- `3f6971a5…` is still an executable legacy validator dependency.
  The span and validator paths select its modes 1 and 2
  (`b4baed71…` and `460809f3…`), then check that the result is
  nonempty. These implementations validate tokens and also create
  Rust source bytes. C11 discards those bytes. Its own typed emitter
  formats the final translation.
- The same legacy function contains Rust output branches for the old
  byte emitter and launcher (`abb97c4e…`, `d5f79482…`), and scalar
  Rust projection branches (`085319a7…`, `e9b8e772…`, and
  `dbde2abe…`). They remain in the conservative graph. The prepared
  callers use only modes 1 and 2. Shared decimal and token helpers
  `cf609c00…`, `5dad9395…` and `80565129…` belong to the source
  checks they serve. The separate Rust differential executable and
  test consumers are outside the C11 command's graph.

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

The first dependency replacement is a typed admission result for
the mode-1 and mode-2 checks. Share the existing pin, token, signature
and refusal checks with both backends and let Rust rendering consume
admitted results independently. This gives the C11 candidate a path
away from the Rust-text branches without dropping source validation.
The measured command also needs wider package and output transports
before it can emit and rebuild its own compiler. Neither the catalog
benchmark nor the source inventory establishes that self-build.

See the [original exporter-to-C11 differential](v24-export-to-c11.md)
and the [C11 bootstrap acceptance plan](../../plan-bootstrap.md).
