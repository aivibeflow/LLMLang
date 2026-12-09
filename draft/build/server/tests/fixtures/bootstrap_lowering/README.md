# C11 bootstrap fixture for the v24 record-offset helper

This private test package exercises a target-independent lowering step and a C11 emitter for the
[C11 bootstrap plan](../../../../../../plan-bootstrap.md). Its LLMLang function
`lower_lsx` receives the existing LSX projection and records result types,
control flow, and arithmetic failure. The fixture's `emit_c11` entry calls
that exact lowerer and emits C11 from its typed records. The input comes
from the maintained compiler's policy-checked source projection. The
lowerer reuses the v24 frame validator by exact implementation and
contract. It requires one I32 argument and supports parameter reads,
I32 constants, signed less-than, forward guards, early returns, checked
addition and checked multiplication. Unsupported or invalid input returns
an empty vector.

## Reachable source

The fixture imports the exact [v24 compiler](../../../../../packages/bootstrap_rust_compiller)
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
from the original SPG body need a separate handoff for source diagnostics.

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

The encoding stays internal to the fixture. The C11 entry consumes only
typed records returned by the pinned lowering call. It buffers the entire
translation and returns an empty vector if input admission fails.

## C11 behavior

The generated unit provides `bool bootstrap_scalar_i32(int32_t input,
int32_t *out)`. A true result writes an I32 to the caller's output slot.
A false result signals overflow and leaves that slot untouched. The
caller supplies a valid output pointer. The emitter reconstructs signed
constants in I64, widens both arithmetic operands before adding or
multiplying, checks the I32 bounds, and narrows only on success. Each
guard becomes a C `if` block. Its return exits before later records
execute. The complete unit uses C11 standard headers and compiles
separately from the test consumer.

The import and test path uses fixture SPG under `tests/fixtures`. The
compiler's checked-in package and bootstrap proof inputs retain their
existing identities. This fixture covers the scalar offset projection
and representative overflow controls. Wider bootstrap lowering and
self-build require additional implementation and evidence.

## Run the fixture

Use a compatible MCP server, Z3, Rust toolchain, and C compiler on
Linux x86-64. The test imports the fixture SPG after the v24 compiler,
builds both at O0 and O3, and links a small Rust adapter for byte I/O.
It compares emitted C bytes across both levels. A separately compiled
C11 consumer and a consumer of the existing Rust output run the same
inputs and must match status, stdout, and stderr. Cases cover all 256
valid offset indices, guard short-circuiting, checked addition and
multiplication overflow, and malformed or unsupported frame refusal
with empty stdout.

```sh
python3 -B draft/build/server/tests/bootstrap_lowering_e2e.py \
  /absolute/path/to/llmlang-server
```
