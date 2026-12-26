# LLMLang-to-Rust bootstrap compiler

`bootstrap_rust_compiller` is the LLMLang-authored v24 compiler package for
the ADR-016 hosted Linux x86-64 profile. The compiler reads supported
source-command inputs on stdin and emits Rust on stdout. Its LLMLang
source lives in the canonical SPG tables. See the readable
[function bodies](functions.json) and [public interfaces](interfaces.json).

| Public binding | Purpose |
| --- | --- |
| `bootstrap_rust_compiller.main` | Compiler entry point. Dispatches source commands and runs the framed input mode when called without arguments. |
| `bootstrap_rust_compiller.run_frame` | Hosted stdin/stdout entry for the bounded legacy frames described below. |

## Build the compiler

Use the [Stage 0 guide](../../../STAGE0.md#translate-the-compiler-kernel)
to prepare a bundle with this package and the checked-in `builtin`,
`syscalls`, and `stdlib` snapshots in that order. Select both public
bindings for Linux x86-64. Stage 0 emits the compiler's Rust translation
unit. Build that unit with the pinned Rust toolchain and host linker.
For a warm MCP build, import those same three dependencies and this
package in order, then call `build_package` with the imported
`snapshot_id` and target `linux-x86_64`.

## Rebuild evidence

The [v24 two-stage record](../../../../../../tools/bootstrap/v24-two-stage.md)
documents measured compiler regeneration for the archived v24 package
named `bootstrap_scalar`. The [clean-gate checkpoint](../../../../../../tools/bootstrap/v24-clean-gate.md)
gives the pinned checkout, host inputs and reproduction commands. It
records the limits of the cold proof. Run those commands from the pinned
historical checkout.

The current package has a new SPG snapshot and Linux entry identity.
Reproducing the same-source chain for `bootstrap_rust_compiller` requires
new field-selection, lowering and link evidence for those pins. The
published archived source matchers and proof receipts retain their exact
inputs.

## Companion packages

- [bootstrap_scalar_stdio](../bootstrap_scalar_stdio) supplies the
  hosted stdin/stdout linkage used by projected compiler executables.
- [bootstrap_spg_framing](../bootstrap_spg_framing) provides the maintained
  LLMLang SPG reader and package-field framing used by the bootstrap
  proofs.

## Historical frame formats and projection checkpoints

The LS* frame formats below remain useful for testing the current
compiler's framed entry. Run the `bootstrap_scalar_own_*`,
`bootstrap_scalar_recursive_*`, and `bootstrap_scalar_net_projection`
recipes from the [archived v24 source checkout](https://github.com/aivibeflow/LLMLang/tree/37f892bddf5784d157f67dae25dbc2eda120424a)
or the earlier source checkout specified by the recipe. Those scripts
expect the historical `bootstrap_scalar` package directory and use
the reader checkout specified in their commands.

### LS1 scalar representation

LS1 represents one straight-line function with zero to two I32 parameters,
one to 256 I32 instructions, and the last instruction as the function result.
The four-byte header consists of ASCII `LS1` followed by the parameter count
as a raw byte. Each instruction is five bytes and its position gives it a
zero-based index. All numeric fields are raw bytes.

| Opcode | Four operand bytes | Instruction |
| --- | --- | --- |
| `p` | Parameter index, 0, 0, 0 | Read a parameter. Its index must be less than the parameter count. |
| `c` | I32 bits, most significant byte first | Load a signed two's-complement constant. |
| `+`, `-`, `*` | Left index, right index, 0, 0 | Apply checked add, subtract, or multiply. Both operand indexes must be less than the current instruction index. |

The input ends at the last instruction. The length, header, opcode, padding,
and operand checks reject malformed or unsupported inputs. Exit status 0
means Rust was emitted. Status 1 means the input was rejected and stdout is
empty. Status 2 means a stream operation failed.

The emitted function is named `scalar` and returns `Option<i32>`.
Instructions execute in record order and the first arithmetic overflow yields
`None`. This includes overflow in an instruction whose result is unused.
Local names use the two lowercase hexadecimal digits of the instruction
index. The module is independent of the build path, clock, and process
environment.

### Experimental LSX guards and typed locals

LSX retains the LS1 layout, I32 parameters, and Rust ABI. Its four-byte header
begins with ASCII `LSX`. Records retain the five-byte width and zero-based
index. In both formats the last record must produce an I32 result at function
scope.

| Additional opcode | Four operand bytes | Instruction |
| --- | --- | --- |
| `t` | Boolean value (0 or 1), 0, 0, 0 | Introduce a Bool local. |
| `i` | Earlier I32 index, 0, 0, 0 | Copy an I32 local to a new I32 local. |
| `q` | Earlier Bool index, 0, 0, 0 | Copy a Bool local to a new Bool local. |
| `<`, `=` | Earlier I32 indices, 0, 0 | Compare signed I32 values for less than or equality. The result is Bool. |
| `b` | Earlier Bool index, fallthrough index, 0, 0 | Open a forward guard. A true condition enters its block. A false condition skips to the fallthrough record. |
| `r` | Earlier I32 index, 0, 0, 0 | Return that value inside a guard. This must be the record immediately before its fallthrough. |

A guard must contain its return, and its fallthrough must be inside the
function. Guards can appear in sequence. Each guard opens a scope for its
locals. Later root instructions can reference only root locals. Nested guards,
backward edges, and fallthrough from a taken guard are outside LSX. The
emitted Rust uses a lexical `if` block and `return Some(value)`.
Operations in skipped blocks never execute. Checked overflow in a reached
operation still returns `None`.

The native kernel accepts LSX directly on standard input. The committed SPG
bridge below continues to project LS1. This slice covers the shape of
scalar early-return checks and typed local aliases in the compiler bodies.

### Experimental LSL loops and mutable locals

LSL uses ASCII `LSL` in the same four-byte header, five-byte records, and
256-record bound. It extends LSX and keeps its Rust ABI and final I32 result
rule. LSL adds the following opcodes.

| Additional opcode | Four operand bytes | Instruction |
| --- | --- | --- |
| `m` | Earlier I32 index, 0, 0, 0 | Declare a function-scoped mutable I32 local initialized from that operand. |
| `n` | Earlier Bool index, 0, 0, 0 | Declare a function-scoped mutable Bool local initialized from that operand. |
| `s` | Earlier mutable destination, earlier value, 0, 0 | Assign a value of the destination's type. The record produces no value. |
| `w` | Exit index, 0, 0, 0 | Open a loop. The exit index must point to the first record after its closing record. |
| `x` | Earlier Bool index, exit index, 0, 0 | Break if the condition is true. Its target must match the open loop's exit index. |
| `e` | Loop opener index, 0, 0, 0 | Close the loop and start its next iteration. Its backedge must name the open loop. |

Each loop must contain at least one conditional exit. It begins with its first
body record on every iteration. An exit that never becomes true can cause
nontermination. A loop or guard cannot contain another loop or guard. A loop
can read and assign function-scoped mutable locals. Its own local values are
recomputed each iteration and unavailable after the loop. Only initialized,
visible operands of the required type are admitted. The emitted Rust uses
`let mut`, a lexical `loop`, and conditional `break`. No skipped instruction
performs arithmetic.

The standalone kernel accepts LSL on stdin. The committed SPG bridge still
projects LS1. This slice provides counters, mutable flags, and lexical loop
exits used by the shape of the kernel's validator.

### Experimental LSB byte storage

LSB uses ASCII `LSB` in the same four-byte header and keeps the 256-record
bound, LSL operations, and standalone Rust ABI. Storage uses fixed, owned U8
arrays with zero initialization. U8 is distinct from I32 and Bool. Array
operands must name an array declaration.

| Additional opcode | Four operand bytes | Instruction |
| --- | --- | --- |
| `a` | Length minus one, 0, 0, 0 | Declare a function-scoped mutable byte array initialized to zero. Length is 1 through 256. |
| `u` | Byte value, 0, 0, 0 | Introduce a U8 literal local. |
| `j` | Earlier I32 index, 0, 0, 0 | Narrow the value to U8. Return `None` if the value is outside 0 through 255. |
| `k` | Earlier U8 index, 0, 0, 0 | Widen the byte value to I32. |
| `R` | Earlier array, earlier I32 index, 0, 0 | Read a byte and produce a U8 local. |
| `W` | Earlier array, earlier I32 index, earlier U8 value, 0 | Write one byte. The record produces no value. |

The LLMLang kernel checks that array operands name visible declarations,
indices have type I32, and writes use initialized U8 values. The emitted
code checks index conversion and array bounds before each read or write.
An executed access with a negative index or an index at least the array
length returns `None`. Checked I32 overflow still returns `None`. All bytes
are initialized at declaration. Array declarations are function-scoped, and
reads and writes can occur inside permitted loop and guard bodies. The
profile has no array aliases, slicing, resizing, whole-array copies, or U8
arithmetic.

The standalone kernel accepts LSB on stdin. The committed SPG bridge still
projects LS1.

### Experimental LSW wide byte arrays and cursor advance

LSW uses ASCII `LSW` and inherits the LSB record format, operations,
256-record limit, and standalone Rust ABI. It adds a capacity encoding with
an exact upper bound of 1,285 bytes per array. The original LSB array opcode
keeps its 256-byte limit. All storage still consists of zero-initialized
fixed-size arrays.

| Additional opcode | Four operand bytes | Instruction |
| --- | --- | --- |
| `A` | Capacity high byte, capacity low byte, 0, 0 | Declare a function-scoped U8 array with a big-endian capacity from 1 through 1,285. |
| `l` | Earlier array index, 0, 0, 0 | Return the array length as an I32. |
| `d` | Earlier array index, earlier I32 cursor, earlier I32 count, 0 | Add a nonnegative count to a nonnegative cursor with checked I32 arithmetic. Return `None` if either operand is negative, addition overflows, or the result exceeds the array length. |

A cursor may equal the array length as a full-buffer sentinel. Reads and
writes still require an index strictly below the length and return `None`
for the sentinel. The LLMLang validator checks the static capacity and
operand types before emitting Rust. The generated code checks cursor
arithmetic and executed accesses. The standalone kernel accepts LSW on
stdin. The committed SPG bridge continues to project LS1.

The kernel's `[0_u8; 1285]` input buffer, byte accesses, and the bounded
cursor and full-buffer test can now be represented with an I32 cursor. Its
validator's zeroed U8 kind table and bounded byte offsets also fit this
profile. The source's Usize and U64 values, Bool array, division and
remainder, short-circuit operators, nested control flow, branch joins,
`continue`, loop returns, and pattern matching still need lowering.
The kernel also needs slices and vectors, SPG hash-pinned calls and
dependency bindings, stream reads and writes, and package ABI and diagnostic
support.

### Experimental LSC exact local calls

An LSC input is a complete two-function unit. It starts with ASCII `LSC`,
then a two-byte big-endian helper length, the complete helper body, and
the complete caller body. Both bodies have their own `LSW` header,
parameter count, and five-byte records. Each takes zero to two I32
parameters and produces an I32 result when execution succeeds. The whole
unit fits the existing 1,285-byte read buffer. Its 13 header bytes leave
room for at most 254 complete records across both bodies.

| Additional caller opcode | Four operand bytes | Instruction |
| --- | --- | --- |
| `C` | Target slot 0, first argument index or 0, second argument index or 0, 0 | Call the helper declared by this unit. Each required argument is an earlier, visible I32 record. Unused operand bytes must be zero. |

The helper is the sole target and cannot issue calls. A valid call produces
an I32 record and can appear inside a guard or loop. The kernel validates
both bodies and the target, arity, argument types, and operand scopes before
it writes Rust. The generated module defines a
private `helper` and exports `scalar`. Both return `Option<i32>`. A called
helper's checked failure propagates as `None`; a call in a skipped block
never executes.

Raw LSC input uses an exact local slot. The projection below covers one
canonical two-function shape. General SPG function and contract resolution,
calls with Bool, slice or vector arguments and results, recursion,
dependency binding, and stream I/O remain outside this profile. The committed SPG bridge still projects LS1.

### Project a canonical pinned call into LSC

Invoke the native kernel with `project-call` to project a narrow canonical
SPG source pair into existing LSC bytes. Stdin consists of the indexed
LLMLang reader observer's exact `functions` field output followed by its
exact `function_signatures` field output. Each field uses the reader's
four-byte little-endian length and unchanged bytes. No additional framing
is needed. Feed stdout to the same kernel with no arguments to emit Rust.

The input must contain exactly two portable function rows and one shared
signature row for `(left: I32, right: I32) -> I32`. In either row order, the
admitted helper body is `{ return left OP right; }`. The caller has the form
`{ let delta = call("implementation", "contract", ARG, ARG); return delta OP 1_i32; }`.
Each `OP` can be `+`, `-`, or `*`, and either argument can be `left`
or `right`. The projector resolves the two quoted hashes against the
helper row's implementation and provided contract. It rejects duplicate
implementation keys, missing or extra signature rows, wrong signature
pins or types, unsupported syntax, and trailing data before writing output.
Status 1 means rejection with empty stdout. The existing input limit of
1,284 bytes applies.

Use the reader and observer fixture from commit
`f5305f7cdeee17bf8e09a503848df6d743f1bd2e`. The test builds both native
programs through MCP and obtains the exact canonical bytes from an existing
two-function SPG call fixture using its real dump and index files.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_call_projection_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout
```

Package admission and frame/index authentication remain the reader's and
server's responsibility. The projector checks the provided rows and call
shape. It does not derive SPG identities, select bindings, prove contract
refinement, or implement a general LLMLang front end.

### Project the kernel's own capacity check

The kernel's frame validator calls a pinned, portable LLMLang capacity
helper. The helper takes `(length: I32, capacity: I32) -> I32` and returns
zero when capacity is less than length, or one otherwise. The validator
uses it for both frame length bounds and checks record width separately.

Invoke the native kernel with `project-guard IMPLEMENTATION CONTRACT SIGNATURE`.
The three arguments are exact lowercase hexadecimal SPG hashes. Supply one
`functions` row followed by one `function_signatures` row from the indexed
LLMLang reader observer, using the same field bytes as `project-call`.
The selected function must be portable, use the exact I32 signature above,
and have the form `{ if ARG < ARG { return BIT; } return BIT; }`, where each
argument is `length` or `capacity` and each result is `0_i32` or `1_i32`.
The projector checks the pins and complete source before emitting existing
LSX instructions. Feed those bytes to the native kernel without arguments
to obtain Rust.

The test extracts the actual helper's stored body and exact pins into an
isolated canonical SPG view, checks that the frame validator refers to it,
and compares the projected Rust against a native build of that same
implementation. The indexed reader observer provides the projection input.
Unknown pins, unsupported guards, duplicate rows, and truncated input fail
with status 1 and empty stdout. This covers the scalar capacity seam.
The frame validator's byte-slice input, loop, broader control flow, and
calls still require additional profile work.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_own_guard_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout
```

### Project the kernel's own record offset

The frame validator calls a pinned record-offset helper for each record in
the input. Its `(index: I32) -> I32` signature and stored body compute
`4 + index * 5` for indices from 0 through 255 and return `-1` otherwise.
The validator rejects a negative result before indexing the input bytes.

The same `project-guard` command and indexed row input accept this second
source shape. It consists of an `index < 0_i32` guard, a
`LIMIT < index` guard, and the fallthrough `return BASE + index * STRIDE;`.
Each guard returns `-1_i32`. The three uppercase placeholders stand for
nonnegative I32 literals written with decimal digits and the `_i32` suffix.
The only accepted numeral with a leading zero is zero. The projector
parses those literals, checks the three selected pins, and uses existing
LSX guards and checked multiply and add records. The admitted shape is
independent of whitespace between tokens.

The test transports the exact indexed observer bytes from an isolated
SPG view of the compiler's stored helper and compares the emitted Rust to
a native build of that same pinned implementation for all 256 valid
indices and signed boundary cases. Wrong pins, malformed or overflowing
literals, unsupported operators, and ambiguous rows are rejected.
The helper covers the scalar part of record indexing. The validator's
byte-slice reads, iteration, and calls still need a wider source profile.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_own_offset_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout
```

### Project the kernel's own checked opcode read

The validator reads each opcode through a pinned LLMLang helper with
signature `(input: ByteSlice, offset: I32) -> I32`. It returns the widened
byte at the supplied offset or `-1` if the offset is negative or outside
the slice. The validator rejects a negative result before decoding the
record.

The existing `project-guard` command accepts this signature and the
helper's stored source shape. It admits a negative-offset guard, a cast
of offset to Usize, a guard against the slice length, and a single byte
read widened to I32. Both guards must return the same decimal I32 literal
with magnitude at most 2,147,483,647. The projector reads that fallback
from the source, checks the exact selected pins, and emits experimental
LSR. It rejects differing fallbacks, other comparisons, and unsupported
indexing syntax.

LSR keeps the existing four-byte header and five-byte records. Its
header is ASCII `LSR` and the argument count must be 2. Parameter 0 is a
shared byte slice. Parameter 1 is an I32. The standalone Rust function
returns `Option<i32>`. LSR uses LSX scalar records and adds one typed
operation.

| Additional opcode | Four operand bytes | Instruction |
| --- | --- | --- |
| `G` | Earlier byte slice, earlier I32 offset, earlier I32 fallback, 0 | Read the indexed byte as I32. Return the fallback for a negative or out-of-range index. |

The indexed reader supplies the exact rows of the stored helper. The
test compares the emitted Rust to a native build of the same pinned
implementation on valid, truncated, and out-of-range inputs. It covers
the guarded opcode read. Slice formation and mutation, general loop and
call projection, record assembly, and stream I/O remain outside this
source projection.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_own_read_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout
```

### Project the kernel's own frame-span loop

The kernel's validator uses a pinned `(input: ByteSlice, count: I32) -> I32`
helper to check record completeness. It admits counts 1 through 256.
Starting at record zero, it calls the exact record-offset helper for each
record and checks the last byte through the exact guarded byte reader.
The loop advances by one record. The first byte after the final record
must be absent. The validator retains the header and per-opcode checks.

All three functions are read through the indexed LLMLang reader observer.
Use one unchanged function row and its signature row per invocation.
`project-helper IMPLEMENTATION CONTRACT SIGNATURE` emits the supported
offset or byte-read helper as a Rust function named for its implementation
and provided contract. `project-frame IMPLEMENTATION CONTRACT SIGNATURE
OFFSET_IMPLEMENTATION OFFSET_CONTRACT READ_IMPLEMENTATION READ_CONTRACT`
emits Rust for the span loop. It validates the entire stored loop shape
and checks every quoted call pin before emission. The emitted Rust uses
the same identity-derived names, checks cursor and offset arithmetic, and
exports `scalar(input: &[u8], count: i32) -> Option<i32>`.

This is a bounded source shape with one zero-based loop, unit stride,
fixed record size, and explicit return paths for malformed spans. Other
loop tests, strides, control transfers, and call targets are rejected.
The test transports reader-selected rows and concatenates the LLMLang
emitter's three unchanged Rust outputs. It compares the result with a
native LLMLang build of those same pinned rows across complete, truncated,
trailing, and out-of-range record streams. This test exercises the
span helper independently of opcode dispatch and scope state.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_own_frame_loop_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout
```

### Project the complete frame validator

The kernel can project its stored `(input: ByteSlice, callee_arity: U8) -> Bool`
validator and its four exact helper dependencies from indexed SPG source.
It accepts the checked validator shape, including the header and span
checks, opcode guards, typed operands, scope cleanup, loop edges, byte
storage and borrowed reads, and local-call target and argument checks.
The existing validator body and its SPG pins are unchanged.

Feed one reader-selected function row and its signature row to each
invocation. Use `project-helper IMPLEMENTATION CONTRACT SIGNATURE` for
the capacity, offset, and byte-read functions. Use the following mode to
emit the frame-span loop as a linked helper. Each implementation and
provided contract pair determines the emitted Rust helper name.

```text
project-span-helper IMPLEMENTATION CONTRACT SIGNATURE OFFSET_IMPLEMENTATION OFFSET_CONTRACT READ_IMPLEMENTATION READ_CONTRACT
```

The validator mode checks the complete source token sequence and each
quoted call pin.

```text
project-validator IMPLEMENTATION CONTRACT SIGNATURE CAPACITY_IMPLEMENTATION CAPACITY_CONTRACT SPAN_IMPLEMENTATION SPAN_CONTRACT OFFSET_IMPLEMENTATION OFFSET_CONTRACT READ_IMPLEMENTATION READ_CONTRACT
```

It emits `validate(input: &[u8], callee_arity: u8) -> bool` with the same
guard and state operations and explicitly adapts each helper's return ABI.
It rejects unsupported syntax, changed scopes or call targets, and
mismatched rows or pins. This mode accepts at most 8192 bytes of framed
source. Earlier modes retain their 1284-byte input limit.

Concatenate the five emitted Rust modules and compile them together.
The end-to-end differential checks the entire validator against a native
MCP build of the same five pinned functions. It checks complete and
malformed streams, including scope escape, wrong operand types, and
invocation arity and target errors. This covers the frame validator's
source closure. The test uses the existing native MCP build to run
the projector.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_own_validator_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout
```

### Project the kernel's Rust emitter

Feed one unchanged indexed function row and its signature row to the
emitter projection. Pass the builtin and stdlib snapshot IDs selected by
the kernel's dependency versions.

```text
project-emitter IMPLEMENTATION CONTRACT SIGNATURE BUILTIN_SNAPSHOT STDLIB_SNAPSHOT
```

This mode admits the pinned `(input: ByteSlice, helper: Bool, callee_arity:
U8) -> ByteVec` function. It checks the exact source bytes, selected
implementation, provided contract and signature, and both dependency
snapshot IDs. The LLMLang projector lowers vector construction to a
slice copy, ordered vector appends to Rust's `extend_from_slice`,
`slice::len` to `len`, and `Usize` to `usize`. It copies the remaining
source, including quoted byte literals and escapes, into the emitted Rust.
Its input limit is 12,288 framed bytes.

The emitted `emit(input: &[u8], helper: bool, callee_arity: u8) -> Vec<u8>`
uses the same checked-frame precondition as the native function. Run the
projected validator before calling it. The differential builds the
exact native closure and projected Rust at O0 and O3 with overflow checks
enabled. It compares output bytes on admitted programs, rejection before
emission on malformed frames, and the empty result for a well-framed
unsupported opcode. It also checks source and dependency pin rejection.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_own_emitter_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout
```

The validator and emitter source closures also feed the normal compiler
executable described below.

### Build the projected compiler executable

Run the source-specific launch test to assemble and verify a Linux
x86-64 compiler. Pass `--output` to keep the verified O3 executable.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_own_launch_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout \
  --output /absolute/path/to/bootstrap-scalar
```

The executable accepts the usual binary program on stdin, takes no
arguments, and writes Rust to stdout. It supports standalone frames and
LSC helper/caller modules. It returns 0 after a successful write, 1 for
an invalid argument or frame, and 2 for an input or output error. The
normal path accepts at most 1284 bytes.

The seed's native entry calls the stored Linux x86-64 `run_frame`
function through its selected interface. That body contains the
existing read loop, validation, emission, and write status handling.
Feed its unchanged indexed function row and signature row to the seed.

```text
project-launch IMPLEMENTATION CONTRACT SIGNATURE STDIO_SNAPSHOT
```

The LLMLang projector checks the entire stored body, its platform,
the function pins, and the `bootstrap_scalar_stdio` snapshot. The
emitted Rust calls the separately projected validator and emitter.
It links the MCP-built stdio archive for the exact selected `stdin`,
`read`, `stdout`, and `write_all` bindings. The archive only adapts
those providers to the native link boundary. It leaves the read
loop, frame dispatch, and status decisions in the projected body.

The test checks the provider call obligations, compares exact process
output and status at O0 and O3, and compiles and runs an LSC result.
It also tests refused input and arguments, errors opening or reading
stdin, and errors opening or writing stdout.

The projected compiler executable handles framed program input.
The separate emitter projector below handles its source input.

### Rebuild the emitter through its projected source checker

The seed can lower three unchanged indexed functions from the
`project-emitter` path. The field reader and emitter body projector
retain their complete bodies. The shared row checker specializes to
mode 3 after checking the complete stored source, including the
branches outside that specialization.

```text
project-projector IMPLEMENTATION CONTRACT SIGNATURE BUILTIN_SNAPSHOT STDLIB_SNAPSHOT
```

Supply one function row and its signature row per invocation using
the indexed reader. This seed command accepts at most 16,384 framed
bytes. It checks the existing implementation, contract, signature,
and dependency pins. The LLMLang lowering copies admitted source into
Rust while adapting slice and vector operations and exact function
calls. The generated mode-3 checker still validates field bounds,
target scope, pins, and the candidate emitter body.

The test compiles the three generated modules with an argument and
byte transport harness. It removes the native seed executables before
running that projector. The generated projector consumes the
unchanged emitter row using the existing `project-emitter` arguments
and reproduces the native emitter Rust. The test links that Rust
into the projected compiler with the separately generated validator
and launch modules and verifies process output. The receipt records
source identities, stdin and stdout digests, executed binary
digests, and the linked stdio archive at each optimization level.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_recursive_emitter_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout \
  --receipt /absolute/path/to/emitter-rebuild.json
```

This emitter-only run uses seed projections for the validator and
launch modules. The next run also regenerates the validator closure
through a projected source checker.

### Rebuild the validator closure without executing the seed

The seed can lower the existing row checker and its validator, span,
and linked-helper projectors from unchanged indexed SPG source.
Each input uses one function row and its signature row. The mode
checks the whole stored body, signature, implementation, provided
contract, and the two dependency snapshots before lowering.

```text
project-validator-projector IMPLEMENTATION CONTRACT SIGNATURE BUILTIN_SNAPSHOT STDLIB_SNAPSHOT
```

This mode accepts up to 16,384 framed bytes. It admits the exact
projector functions for the validator closure. The row checker
specializes to source modes 0–3. Calls lower to Rust functions
matched by their original implementation and contract pins.
The existing `project-projector` supplies the same field reader
and emitter projector used in the preceding run.

The differential builds the seed, projects the admitted functions and
initial compiler modules, and captures native reference output at
O0 and O3. It then shuts down the build server and removes both seed
executables. The generated projector reads the actual stored
capacity, record-offset, indexed-read, frame-span, validator, and
emitter rows and checks their pins. It emits all six Rust modules.
The test rebuilds the projector with that output and runs it again
to check exact output, including rejection of changed pins and
malformed rows. It links the second pass's output to the existing
projected launcher and pinned stdio archive.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_recursive_validator_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout \
  --receipt /absolute/path/to/validator-rebuild.json
```

The receipt identifies the indexed rows, removed seeds, executed
projectors, emitted Rust, final compiler, and linked stdio archive
for each optimization level. This run uses the projected normal
frame entry point. The next run also lowers the source-command
entry point and its call and launch projectors.

### Run the projected source-command launcher

The seed command below admits unchanged indexed projector rows and
the Linux x86-64 command entry from commit `c8298b23`. The test
reads that entry through the indexed SPG reader from the archived
parent package. The LLMLang lowering checks its exact canonical
body, implementation, contract, signature, platform, and dependency
snapshots before specializing out the two Stage 0 projector modes.

```text
project-launcher-projector IMPLEMENTATION CONTRACT SIGNATURE BUILTIN_SNAPSHOT STDLIB_SNAPSHOT
```

This mode accepts up to 32,768 framed bytes. It also lowers the actual
local-call and launch projector dependencies and the shared row
checker. The resulting executable supports the existing source
commands and normal framed program input. It uses the pinned stdio
archive and a Rust module wrapper to link the normal launch function
without exporting a second executable entry point.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_recursive_launcher_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout \
  --receipt /absolute/path/to/source-launcher-rebuild.json
```

Stage 0 supplies the command entry and projector implementation
modules. It also produces the first runtime closure. After the
native seeds are removed, the first command executable regenerates
the validator, its four helpers, the emitter, and the normal launcher
from their stored rows. The second command executable links those
regenerated Rust modules and runs the source commands again. The
local-call test feeds its projected LSC frame to the same executable
and compiles and runs the resulting Rust. Both passes compare exact
source-command outputs and process statuses with the native reference
at O0 and O3.

The receipt records each compiler-owned input Rust module's origin,
the producing executable's ELF hash, and the hashes of the
regenerated runtime Rust. The pinned stdio archive and the linking
wrapper are listed separately. In this run, the command-entry and
projector implementation modules come from Stage 0 in both passes.
The next run regenerates the command-entry module after Stage 0.

### Regenerate the source-command entry

The seed's `project-launcher-projector` command uses an exact
entry-row checker and a source lowerer for the original Linux
x86-64 command entry from `c8298b23`. The test projects those two
LLMLang functions and links them with the existing projected field
reader into an independent producer. The producer takes the same
archived SPG entry row, signature row, and dependency pins as the
native command. Its Rust transport handles arguments and bytes.

Before either measured pass, the test deletes the two native
seeds and the Stage 0 entry Rust. It compiles the other modules
alone and checks the missing-main error. Only then does it run the
projected producer and build with the regenerated entry module. At O0
and O3 the entry Rust must match the native reference byte for byte.
The rebuilt compiler runs the existing source-command and frame
differentials and compiles and executes the projected local call.

| Compiler-owned module | Previous launcher run | This launcher run |
| --- | --- | --- |
| `command_main` | Stage 0 | Measured entry producer |
| Other launcher projector modules | 18 from Stage 0 | 18 from Stage 0 |
| Validator, four helpers, emitter, normal launcher | Stage 0 in pass 1, regenerated in pass 2 | Stage 0 in pass 1, regenerated in pass 2 |
| Entry producer checker and lowerer | No separate producer | Stage 0 inputs to the producer |

The producer reuses the same Stage 0 field reader as the compiler.
The receipt counts its two additional compiler-owned modules
separately from the 18 remaining Stage 0 launcher modules. Host
stdio, Rust linking, and the producer transport are separate
from both sets. The receipt records source row pins,
producer ELF hashes, Rust hashes, and the failed-link control.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_recursive_entry_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout \
  --receipt /absolute/path/to/recursive-entry.json
```

The bootstrap projectors and the two producer modules still require
Stage 0. The measured launcher keeps the existing source-command
profile. A same-source Stage 2 rebuild and its shared parity suite
remain unverified.

### Regenerate the field reader and emitter projector

The entry producer also accepts the unchanged portable `field_end`
and `lower_emitter` rows. It checks each row's scope, implementation,
contract, signature, dependency snapshots, and exact canonical body.
It emits their Rust through the existing source scanner and the
portable leaf lowering rules. The seed's existing projector
commands share this path for these two rows.

The first producer starts with the Stage 0 field reader. With both
native seeds removed, it regenerates the command entry and both
portable modules. The first rebuilt launcher uses all three outputs.
The second producer links the regenerated field reader and
reproduces all three modules. The second launcher uses that output
and the previous launcher's regenerated validator, helper, emitter,
and normal-launch Rust.

| Compiler-owned module | Previous run | This run |
| --- | --- | --- |
| `command_main` | Generated producer | Generated producer |
| `field_end` | Stage 0 in both passes | Initial producer input from Stage 0, regenerated for both launchers and the second producer |
| `lower_emitter` | Stage 0 in both passes | Generated producer |
| Other launcher projector modules | 16 Stage 0-only | 16 Stage 0-only |
| Producer checker and lowerer | Two Stage 0-only | Two Stage 0-only |
| Total Stage 0-only compiler modules | 20 | 18 |

The test removes the Stage 0 Rust for all three regenerated modules.
It verifies the missing-main error, the launcher's missing-emitter
projector error, and the second producer's missing-field-reader
error before linking the regenerated replacements. The receipts
record each Rust module's producer ELF and Rust hashes separately
from the stdio archive and host transport.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_net_projection_e2e.py \
  draft/build/server/target/debug/llmlang-server /absolute/path/to/reader-checkout \
  --receipt /absolute/path/to/net-projection.json
```

The bootstrap commands and the remaining compiler-owned projector
modules still require Stage 0. The stdio archive, transport, and
Rust linker remain host inputs. A same-source Stage 2 rebuild and
its shared parity suite remain unverified.

### Regenerate the portable scanner group

Package version 20 extends the existing entry producer to the unchanged
canonical rows for `token`, `quoted`, `read_i32`, `operator`, and
`parse_helper`. Calls within the scanner group use exact
local implementation and contract pins. The group uses the existing
byte scanner and bounded rewrites for slice length, scalar types, and
pinned direct calls. The integer reader keeps its mutable byte slice
and its original range and length checks. The producer requires the
canonical row, scope, signature, contract, and linked snapshots before
it emits Rust. The seed validator command also projects its existing
token, quoted-hash, and integer scanners. The operator and helper
parser still require the launcher projector command.

| Compiler-owned modules | Previous cycle | This cycle |
| --- | --- | --- |
| Portable scanners | 5 Stage 0-only | 5 regenerated in each pass |
| Other launcher dependencies | 11 Stage 0-only | 11 Stage 0-only |
| Producer checker and lowerer | 2 Stage 0-only | 2 Stage 0-only |
| Total Stage 0-only compiler modules | 18 | 13 |

Both launcher passes link the regenerated scanner group after the
Stage 0 copies and both seed executables are deleted. The existing
test command covers the expanded group at O0 and O3. It compares the
scanner Rust to the bytes previously emitted by the general projector,
tests the scanner functions directly, and rejects a mutated call target,
a mismatched signature, and a truncated row. Separate missing-symbol
checks omit each scanner while preserving the earlier launcher and
producer link controls. Reports still distinguish each generated
module's producer from the host transport and linker inputs.

### Regenerate the launcher projector group

Package version 21 routes the ten remaining portable launcher
projectors through the LLMLang entry producer. They reuse its source
scanner, native scalar spelling, buffer operations, and exact call
rewrites. The producer admits each row by its canonical body, scope,
implementation, signature, contract, and dependency snapshots.

The group covers validator and frame emission, guard parsing,
offset and indexed-read projection, helper linkage and naming,
normal launch projection, call projection, and caller parsing.
Calls to the scanners use their existing local pins. Helper linkage
calls the validator and emitter through their existing pins.
The validator projector command keeps its existing allowlist.
The launcher projector command accepts up to 98,304 input bytes
to carry the expanded producer's canonical row. Other command
limits stay as before.

| Compiler-owned modules | Previous cycle | This cycle |
| --- | --- | --- |
| Portable launcher projectors | 10 Stage 0-only | 10 regenerated in each pass |
| Row dispatcher and shared append implementation | 1 Stage 0-only | 1 Stage 0-only |
| Producer checker and lowerer | 2 Stage 0-only | 2 Stage 0-only |
| Total Stage 0-only compiler modules | 13 | 3 |

The existing test command deletes both native seeds and the initial Rust
for the regenerated projectors. Each pass compares their Rust with the
bytes emitted by package version 20 and links the regenerated replacements.
The omission controls check every new symbol and retain the existing
missing-main and missing-field-reader cases. The two launchers then
exercise validator, emitter, call, and normal-launch parity.

The row dispatcher still owns two mode-specific lowering paths and the
shared append implementation. The producer checker and lowerer still
need an authenticated way to admit their own canonical rows. The
measured cycle retains those three compiler-owned Stage 0 inputs.

### Regenerate the full row dispatcher

Package version 22 admits the unchanged canonical row dispatcher
through the LLMLang producer. Its full launcher projection emits
the shared append implementation and retains the exact dispatcher
calls. The legacy Stage 0 modes continue to use their existing row
projection path.

| Compiler-owned inputs | Previous cycle | This cycle |
| --- | --- | --- |
| Full row dispatcher and shared append implementation | Stage 0 | Regenerated in both passes |
| Active producer checker and lowerer | 2 Stage 0-only | 2 Stage 0-only |
| Total Stage 0-only compiler modules | 3 | 2 |

The same producer admits the exact archived v21 checker row and
reproduces its previous Rust bytes. A separate probe links that
regenerated checker to the active lowerer and exercises the archived
checker’s admissions. Both producer passes continue to use the active
checker. The test also supplies the active checker row to the portable
producer and requires rejection. Its frame fits the portable transport.

The active checker’s admission table contains exact implementation
identities, and the active lowerer embeds exact admitted bodies.
An attempt to put either active function’s own identity or body
directly into these tables would change the identity being admitted.
The remaining cycle needs an authenticated target handoff rooted
outside those implementation bodies, plus a lowering rule for active
checker and lowerer rows. The larger lowerer row also requires the
reader’s separate transport work. The measured run still carries both
active modules from Stage 0.

### Regenerate the active v22 checker

Package version 23 retains the active v22 checker and its exact
lowerer dependency. The LLMLang source rewriter emits the checker
and reproduces its own Rust from authenticated canonical rows.
The focused test links the two immutable SPG rows as inputs, checks
the implementation, contract, signature and dependency pins, and
hands the exact body and signature bytes to the LLMLang rewriter.
The test host performs byte comparison and transport. The rewriter
performs source scanning and all Rust emission.

| Compiler-owned inputs | Previous cycle | This cycle |
| --- | --- | --- |
| Active v22 checker | Stage 0 | Regenerated before pass 1 and reproduced in each pass |
| Authenticated source rewriter | Absent | Stage 0 once for warm-up, then regenerated |
| Exact active v22 lowerer | Stage 0 | Stage 0 in both passes |
| Total Stage 0-only compiler modules | 2 | 1 |

With the native seeds removed, the warm-up rewriter emits the exact
checker and its own Rust. The test discards that executable before
building the first producer. The second producer links the two
outputs from the first producer. Both emit the same checker Rust as
v22 and preserve the existing launcher and compiler projections.
Missing-symbol controls also omit the checker and the rewriter in
turn. Tampered row bytes and dependency pins are rejected.

The pinned handoff applies to the two measured rows and keeps the
16,384-byte portable input bound. The active v22 lowerer still
requires portable transport, source admission, and lowering before
the same-source rebuild can close.

### Lower the exact v22 lowerer from a host-fed fixture

Package version 24 can emit Rust for the unchanged v22 lowerer once
its 91,675-byte canonical row is authenticated. The LLMLang rewriter
selects the lowerer header from the verified signature and rewrites
its source with the same bounded scanner used for the checker.
The expected Rust comes from the v22 projector reference.

Pass the optional test flag to run the experiment:

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_net_projection_e2e.py   /path/to/llmlang-server /path/to/pinned-reader-checkout   --host-fed-lowerer --receipt /tmp/lowerer-host-fixture.json
```

The test links the exact row as data after reading it through the
indexed LLMLang SPG reader. Both producers use the regenerated
lowerer and verify byte-for-byte Rust parity with the reference.
The omission controls require a link failure without it. Truncated
or changed fixtures, wrong pins, and an unsupported canonical
source row are rejected. The receipts record every compiler module
and mark the lowerer input as a host-fed fixture.

Also pass `--authored-lowerer-input-receipt` and
`--authored-lowerer-input-receipt-sha256` to consume the output
from the separately verified LLMLang-authored reader. After
removing the native seeds, the test verifies the reader executable
for each optimization level, runs its exact pinned invocation,
and links the unchanged stdout bytes as the test fixture. The
receipts distinguish that reader execution from the compiler
modules linked into each producer.

The default portable path retains the Stage 0 lowerer and its
16,384-byte input limit. A direct portable handoff still needs to
dispatch the authored reader's admitted byte slice to the source
rewriter. The reader stdout currently feeds the linked fixture in
this experiment.

### Connect the live lowerer input

The live cycle accepts the authored reader receipt and the exact
`v22_runtime_input.rs` adapter from reader revision
`d083ad2854822d63fdd47c87dd30e4514d8c1f13`. The adapter owns the
bounded read and pin checks for the 91,675-byte frame. It uses the
maintained LLMLang SHA-256 implementation from the authored
reader and passes the verified body and signature to the rewriter.

Use `--live-lowerer-receiver` and `--live-lowerer-receiver-sha256`
with `--authored-lowerer-input-receipt` and its digest. Pass the
maintained exporter with `--live-field-reader`. The receipt's
directory supplies its pinned `bundle`, `authored.rs`, and authored
gate executables. For each accepted lowerer request, the harness
pipes the exporter's stdout to the authored gate and the gate's
stdout to the producer. The small-input command limit stays the
same. No lowerer row fixture is linked in live mode.

A separate preparatory producer and launcher run after both native
seeds are removed. The first measured producer links the
preparatory field scanner, checker, rewriter, and lowerer. Both
measured launchers link the current producer's projector modules
and the preceding launcher's regenerated runtime modules. The
receipt verifies those producer identities and records the actual
ELF hashes, the receiver Rust digest, and the host link inputs.

The package-to-Rust interface required by the shared conformance
driver and the clean-checkout gate remain separate from this
source-command cycle.

### Run the source-specific checks

Use Linux x86-64 with Cargo, rustc, a native linker, and GNU objcopy.
The server uses Z3 for the byte-sequence checks during publication and build.
Put Z3 4.13.3 on `PATH` or set `Z3` to its executable path.
Run from the repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml
python3 -B draft/build/server/tests/bootstrap_scalar_e2e.py \
  draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/bootstrap_scalar_lsx_e2e.py \
  draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/bootstrap_scalar_lsl_e2e.py \
  draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/bootstrap_scalar_lsb_e2e.py \
  draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/bootstrap_scalar_lsw_e2e.py \
  draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/bootstrap_scalar_lsc_e2e.py \
  draft/build/server/target/debug/llmlang-server
```

The tests import the checked-in package through MCP, build it, execute its
native entry point against positive and negative inputs, check exact and
repeatable emission, and compile and execute the emitted Rust.
The LSC test runs the same argument-order and overflow cases through the
emitted Rust and a reference SPG package authored with an exact pinned
LLMLang call.

### Emit Rust from a committed scalar package

Build the server as shown above. Import `builtin`, `syscalls`, `stdlib`,
and this package into the server in that order. Build this package with
`build_package` for `linux-x86_64` and use its returned artifact as
`KERNEL`. The bridge consumes an ordinary committed SPG package directory
and a fully qualified interface name.

```sh
draft/build/server/target/debug/llmlang-bootstrap-scalar \
  /path/to/KERNEL /path/to/SPG_PACKAGE package.interface > scalar.rs
```

The bridge uses canonical package import and verifies snapshot identity and
scalar types through the existing server admission path. It opens an empty
catalog, so the input package must have no dependencies. The package's selected
binding version resolves the named interface for Linux x86-64. The selected
function must use edition `2.5.8.1.1`, zero to two `I32` parameters, and a
single `return try_arithmetic(expression);` with an `Option<I32>` result.
The expression may contain parameters, explicitly typed `i32` literals,
and binary `+`, `-`, and `*`. Literals use the checked-scalar source
syntax and operands lower in left-to-right evaluation order. The bridge
rejects explicit C exports and projections exceeding 256 LS1 records.

The bridge passes the LS1 bytes to the supplied kernel executable. On
success, stdout is the kernel's standalone Rust module. The kernel must
exit zero, emit more than whitespace to stdout, and leave stderr empty. Its
Rust ABI is `pub fn scalar(...) -> Option<i32>`, using parameters in signature
order.
An intermediate overflow returns `None`. SPG contracts and package interface
names remain package metadata. The bridge performs the usual structural
and type validation during import. Proof of behavioral contracts remains
the responsibility of the existing verification workflow.

On package admission or projection failure the bridge exits with status 1
and writes a diagnostic with the server error code to stderr. A kernel
failure also exits with status 1 and uses the `KernelFailed` diagnostic.
These failures emit no Rust on stdout. The caller supplies the trusted
kernel executable built from this package.

The bridge gives Stage 1 an input path for this fixture profile. Compiling
the kernel itself still requires a profile with byte slices, buffers,
loops, function calls, and stream I/O, as well as full package ABI and
diagnostic integration.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_bridge_e2e.py \
  draft/build/server/target/debug/llmlang-server \
  draft/build/server/target/debug/llmlang-bootstrap-scalar
```

The bridge test commits two SPG packages through MCP. It compiles and runs
Rust emitted from the eligible I32 interface, then checks the diagnostic
and empty stdout for the equivalent I64 interface.
