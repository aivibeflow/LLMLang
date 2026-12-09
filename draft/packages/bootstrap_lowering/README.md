# Typed lowering for the v24 record-offset helper

This package exercises one target-independent lowering step for the
[C11 bootstrap plan](../../../plan-bootstrap.md). Its LLMLang function
`lower_lsx` receives the existing LSX projection and records result types,
control flow, and arithmetic failure for a later emitter. The input comes
from the maintained compiler's policy-checked source projection. The
lowerer reuses the v24 frame validator by exact implementation and
contract. It requires one I32 argument and supports parameter reads,
I32 constants, signed less-than, forward guards, early returns, checked
addition and checked multiplication. Unsupported or invalid input returns
an empty vector.

## Reachable source

The fixture imports the exact [v24 compiler](../bootstrap_rust_compiller)
snapshot and walks the MCP-resolved call graph from both Linux bindings.
It counts portable dependencies reached by source calls. Host glue that
the native backend inserts, including runtime allocation and cleanup,
needs separate inventory.

| Binding | Compiler | stdlib | syscalls | builtin |
| --- | ---: | ---: | ---: | ---: |
| `bootstrap_rust_compiller.main` | 32 | 7 | 3 | 2 |
| `bootstrap_rust_compiller.run_frame` | 7 | 7 | 3 | 2 |

The compiler contains 33 function rows. The two entries reach 32 distinct
local functions. STDIO and vector operations account for the seven stdlib
calls. The graph reaches `read`, `write`, and `fcntl` in syscalls and
`syscall` and `trap` in builtin. The frame validator calls the selected
`(index: I32) -> I32` offset helper. The fixture reads the stored function
and matching signature through the existing indexed SPG reader, then
runs `project-guard` on those bytes. This uses the actual source
implementation rather than a sample that imitates the helper.

The broader closure still needs slice and array operations, more scalar
types, casts, loops, mutation, resolved calls, matches, ownership,
cleanup, and host I/O. The existing source projectors cover some of these
as separate LS* forms. This package reads only the scalar LSX subset
above. The LSX projection carries record order and indices. Source spans
from the original SPG body need a separate handoff before a later emitter
can report source diagnostics.

## Fixture encoding

The result begins with `LO1` and one arity byte. Each record contains the
operation, result type, failure kind, and four operand bytes. Result type
0 denotes an operation with no value, 1 denotes I32, and 2 denotes Bool.
Failure kind 1 means signed I32 overflow. Kind 0 has no explicit failure
edge. Operand bytes retain LSX indices and constant bit order. A forward
guard falls through to its saved successor when false. A taken guard
ends at its explicit return. The final `R` record names the fallthrough
result. A return value of `-1` from a guard is an ordinary I32 value and
remains distinct from an overflow failure.

This encoding is local to the bounded fixture. The next C11 test can
consume the typed records and verify ordered guards, checked arithmetic,
and both return paths against the existing Rust output.

## Run the fixture

Use a compatible MCP server, Z3, and Rust toolchain on Linux x86-64.
The test imports the checked-in SPG, builds the compiler and lowering
package at O0 and O3, and links a small Rust adapter for byte I/O. It
checks exact typed output and silent refusal of malformed and unsupported
frames. The compiler's existing Rust emitter provides the behavior check
for the selected offset helper.

```sh
python3 -B draft/build/server/tests/bootstrap_lowering_e2e.py \
  /absolute/path/to/llmlang-server
```
