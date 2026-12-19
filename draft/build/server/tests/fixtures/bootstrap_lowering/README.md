# C11 bootstrap fixture for the v24 frame-span loop and helpers

This private test package exercises a target-independent lowering step
and a C11 emitter for the [C11 bootstrap plan](../../../../../../plan-bootstrap.md).
Its LLMLang function
`lower_lsx` receives the existing LSX offset projection and records result
types, control flow, and arithmetic failure. `lower_lsr` takes the guarded
opcode-read projection. The fixture's `emit_c11` entry calls the matching
lowerer and emits C11 from its typed records. The input comes
from the maintained compiler's policy-checked source projection. The
lowerer reuses the v24 frame validator by exact implementation and
contract. The offset route takes one I32 argument and supports parameter
reads, I32 constants, signed less-than, forward guards, early returns,
and checked addition, subtraction and multiplication. The opcode route takes a
borrowed byte slice and an I32 offset, and supports the exact four-record
shape of the current LSR projector. Both return an empty vector for
unsupported or invalid input. `lower_span` and `emit_span_c11` add the
exact frame-span caller and its loop.

## Reachable source

The current fixture uses binding version `2` and pins
[`bootstrap_spg_framing`](../../../../../packages/bootstrap_spg_framing/README.md)
at version `2`. Updating the reader dependency changed the publication
and verification context. The 51 function implementations retain their
identities.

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
`syscall` and `trap` in builtin. The frame validator calls both selected
helpers: record offset `(index: I32) -> I32` and checked opcode read
`(input: ByteSlice, offset: I32) -> I32`. The fixture reads each stored
function and matching signature through the indexed SPG reader. The
existing `project-guard` command checks the implementation, required
contract and signature pins and produces LSX for offset and LSR for read.

The frame validator also calls the pinned span helper
`(input: ByteSlice, count: I32) -> I32`. That helper calls record offset
once and opcode read twice in its stored body. The loop uses
`offset(index)` and `read(input, last)`; the trailing-byte check uses
`read(input, end)`.

The broader closure still needs general calls and loops, slice formation
and mutation, more scalar types, casts, matches, ownership, cleanup,
and host I/O. The projections carry record order and indices. Source
spans from the original SPG body need a separate handoff for diagnostics.

## Fixture encoding

The result begins with `LO1` and one arity byte. Each record contains the
operation, result type, failure kind, and four operand bytes. Result type
0 denotes an operation with no value, 1 denotes I32, 2 denotes Bool, and
3 denotes a borrowed byte slice, 4 denotes U8, and 5 denotes a fixed
byte array. The `G` record names the slice, signed
offset, and I32 fallback. Failure kind 1 means signed I32 overflow.
The local-call record `C` uses failure kind 2 for a false callee result.
Kinds 3 and 4 represent bounds and byte conversion failures.
Kind 0 has no explicit failure edge. Operand bytes retain the source
frame's record indices and constant bit order. A forward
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
constants in I64, widens both arithmetic operands before adding, subtracting
or multiplying, checks the I32 bounds, and narrows only on success. Each
guard becomes a C `if` block. Its return exits before later records
execute. The complete unit uses C11 standard headers and compiles
separately from the test consumer.

The read unit provides `bool bootstrap_read_i32(const uint8_t *input,
size_t length, int32_t offset, int32_t *out)`. It tests the signed offset
and the upper bound before converting the indexed byte to I32. C11
short-circuiting prevents indexing for negative or out-of-range offsets.
The stored fallback is a successful I32 result. The caller supplies a
valid output pointer and readable storage for the declared span. An
empty span may use a null input pointer.

The import and test path uses fixture SPG under `tests/fixtures`. The
compiler's checked-in package and bootstrap proof inputs retain their
existing identities. This fixture covers the scalar offset projection
and representative overflow controls plus the opcode-read projection.
Slice formation and mutation, general loop and call projection, and
self-build require additional coverage.

## Prepared SPG command

The tests import the checked-in v24 package at the explicit compiler
snapshot. The maintained indexed reader decodes the original function
and signature dumps. The harness selects verified row pairs by their
implementation and signature pins. A request begins with the 64-byte
ASCII snapshot selector, followed by the existing little-endian
length-prefixed SPG row pairs. Requests are limited to 16,384 bytes.

| Selected root | Ordered prepared rows | Generated C11 entry |
| --- | --- | --- |
| Capacity | Capacity | `bootstrap_capacity_i32` |
| Span | Span, offset, guarded read | `bootstrap_frame_span` |
| Validator | Validator, capacity, span, offset, guarded read | `bootstrap_frame_validate` |

MCP builds one hosted executable per optimization level. The same
executable accepts all three requests. It checks the exact selected raw
row digests. For the validator it extracts the verified implementation,
contract and signature fields and passes them to the existing typed
lowerers. The generated translation unit includes the validator and
its four selected dependencies. The regressions compile the command's
actual stdout and compare against the pinned Rust projections.

Before projection, a private fixture receipt records the SHA-256 and
half-open byte ranges within each selected canonical root body. The
capacity receipt names its signed comparison. The span receipt
distinguishes its `last` and `end` reads of the same callee. The
validator receipt records both ordered capacity calls, its span call,
offset call and guarded read. The probe checks the source bytes and
ordered argument expressions. Receipts stay within the fixture.

The shared ASCII source tokenizer keeps original byte positions as
little-endian U32 half-open ranges, independent of the typed operand
slots. The input is capped at 1 MiB, the existing exporter limit. Each
token stores eight bytes. The 4,096-token limit caps the location tape
at 32 KiB even for punctuation-dense inputs. Quoted 64-digit lowercase
hex pins form single tokens. The narrow scalar adapter retains its
255-byte and 96-token limits and converts locations only after the
source length is checked.

For the authenticated 951-byte span row the typed command checks two
token sequences with the same selected callee and contract. The ranges
are [506, 659) for the call with the local named `last` and [751, 903)
for the call with `end`. Private probes check larger coordinates and
refuse excess source bytes or tokens with empty stdout.

The prepared path lowers the checked addition assigned to `last` and
both reads from the admitted source. The suffix parser emits the
zero checks, both checked assignments, the loop close and the terminal
return. It reads the three immediate I32 operands from the source and
limits them to one decimal digit for the current C11 emitter. The
private source probe checks seven U32 half-open ranges, source-derived
operand changes, malformed syntax and unsupported operand forms.
The same path lowers the source prefix, including the count check,
initial values, loop entry, exact offset call and result match, and
offset bounds. Its lower bounds and initializers use one decimal
digit and its upper bounds fit in two bytes in the current renderer.
Private probes check the exact offset implementation and contract,
the match's successful value and zero error result, the original U32
ranges, and source changes in all six immediate operands. All 15
span records now come from the admitted source. See the
[prepared command's source inventory](../../../../../../tools/bootstrap/c11-prepared-closure.md).

## Validator capacity entry

The validator's opening two capacity calls use the exact same selected
implementation and required contract. The source parser checks the
length guard, size conversion, call argument order and match result.
It records the two nonnegative I32 immediates, and the C11 emitter
renders the calls from those values. A private receipt records the
original call and operand byte ranges as U32. The rest of the
validator continues through its existing typed lowering.

The next fragment binds the validator's profile locals and verifies
the header guard, arity, fixed record layout, and the selected span
call. It emits typed profile labels and arity operands for the C11
dispatch, with a private receipt for the eleven U32 source ranges.
Raw probes mutate labels and arity and verify the generated C11.
The following source slice checks the fixed zero-filled 256 element
arrays, binds the local names and types, and emits a typed record for
the five scalar state initializers. Their U32 ranges are preserved in
the private probe. The records support Boolean constants and one
decimal digit for the admitted numeric initializer forms.

The loop parser lowers the index/count guard, the selected
offset match and byte read, and the four metadata displacements
from the original source. The C11 renderer uses these operands
within its checked five-byte record window. The private probe
retains seven U32 spans for the guard, calls and displacements.
The following source slice lowers the padding tests, visible-kind
lookups, block-end comparison and closer rejection before the
opcode match. Its seven typed operands drive those parts of the
existing C11 rule emitter. The match and state updates still use
the typed rule and scope fixture for the remaining arms.

The first eight opcode match arms generate eleven typed rule rows.
The parser checks opcode alternatives, operand and result kinds,
padding gates, and the parameter, Bool immediate and guard-opening
actions against their source. The guard action checks the two block
position assignments and the closer binding. The private receipt
identifies the eight original arm ranges. The close-guard r arm
and later state actions use the existing fixture.

## Scalar source lowering

The prepared capacity root and the span graph's offset helper use the
same scalar parser. Its byte cursor follows the ASCII whitespace and
maximal-word rules in the [historical v24 full lexer](../../../../../../tools/bootstrap/v24-support-source/full-lexer.ll).
It uses the pinned v24 decimal I32 reader. The parser resolves exact
I32 parameter names and emits typed records for checked addition,
subtraction, and multiplication. Multiplication binds first.
It accepts a braced body, zero or more `if lhs < rhs { return value; }`
guards, and a terminal I32 return. Decimal constants use the `_i32`
suffix and allow a leading minus within the signed magnitude supported
by that reader. Source bodies are bounded to 255 bytes and 96 tokens.

The prepared graph checks the row digest and uses the respective
parameter names from the pinned signature before parsing. The private
receipt pairs the canonical body hash with half-open token byte
ranges from the pre-normalization cursor. The MCP test confirms those
ranges against the two original bodies. Separate private parser
probes exercise wrong integer types, unknown names, truncation and
trailing input. Modified original rows are rejected under their
original pins.

The guarded byte reader takes one immutable I32-to-Usize local between
the signed-negative and upper-bound checks. The parser checks that the
local is used for both the comparison against the input slice length
and the final byte index. It parses the two negative I32 fallback
literals and requires the same value. The result uses the existing
typed guarded-read operation and I32 byte conversion. The prepared
command accepts the original read row as a single graph and uses the
same source parser for the read helper in the span and validator graphs.

For the 164-byte canonical read body, the private receipt identifies
the upper-bound comparison at bytes [84, 110) and the converted byte
read at [141, 160). The differential compares a separately compiled
C11 consumer with the existing Rust projection, including empty and
maximum-length slices, all byte values and both fallback paths.
Substituting another local, changing the indexed local, or making the
two fallbacks disagree refuses in the private parser. The authenticated
routes also refuse those changed bodies under the original row pins.

The span caller and validator retain their existing exact projections.
General declarations, loops, and pinned calls require additional
source rules.

## Exact frame-span calls

The span request contains the selected caller's implementation, contract
and signature hashes, followed by the two ordered callee implementation
and contract pairs. Each hash occupies 64 ASCII bytes. An indexed SPG
function/signature row pair follows. `lower_span` requires the exact
seven pins and calls the maintained frame-span projector to reuse its
whole-source and call-operand admission. It only tests whether admission
refused. The C11 path consumes typed records independently of the
projector's Rust output.

The typed span output starts with `LF1` and the four callee pins. It
uses the existing seven-byte operation/type/effect/operand layout for
the admitted span shape. It describes value slots, range returns, the
loop and checked increments, and three call records. Call slot 0 is
the record-offset function. Its failure returns the source's value
`0`. Call slot 1 is the guarded opcode reader. It takes the borrowed
slice before the signed offset. The loop passes `last`, while the
trailing check passes `end`. Bounds failure and overflow remain distinct
from an ordinary unsuccessful span result.

The C11 test independently compiles and links caller, offset, and read
units. The callee units come from the earlier LSX and LSR routes using
the same pinned source rows. The Rust baseline uses the maintained
`project-frame` and `project-helper` commands. Tests include complete,
truncated, and trailing data for every admitted count, and boundary
counts outside the range. Separate controls replace one callee at a
time to check the offset failure's successful `0` and the read
failure's propagated failure. Wrong pins, swapped targets, swapped
read arguments, and substitutions between `last` and `end` refuse with
empty stdout. This proves one pinned loop and its calls. General function
resolution and linking across packages remain future work.

## Closed span module and capacity helper

`emit_bundle_c11` takes the selected span, offset and opcode-read rows
as three little-endian length-prefixed records. Each contains the
existing function/signature field pair from the indexed SPG observer.
The LLMLang admission routine requires exactly the three ordered rows
and their raw field digests. It reuses the maintained reader's SHA-256
implementation and the compiler's pinned source projectors. Missing,
duplicate, reordered, changed, or trailing records prevent translation.

Both the span emitter and the scalar helper emitter derive each linked
symbol from its full implementation and contract pins. The existing
typed call slot determines the signature and argument order. The
single emitted translation unit contains caller and callees and needs
no fixture-specific helper names at link time. The test compares the
closed unit with generated Rust as well as checking the separate
caller-and-callee object route.

`emit_capacity_c11` admits the exact reachable capacity row
`5209a0ce…` and passes the maintained projector's two-argument LSX to
the same typed scalar emitter. The comparison uses both argument
orders on signed-boundary inputs. The existing one-argument scalar
entry retains its original rejection of a two-argument frame.

| Reachable from `run_frame` | C11 fixture coverage |
| --- | --- |
| Record offset `40241c20…` | Closed span callee |
| Guarded read `c9a88278…` | Closed span callee |
| Frame span `5719c493…` | Closed module with both callees |
| Capacity `5209a0ce…` | Two-I32 guarded scalar |
| Frame validator `8dc9f7c8…` | Assembled validator for LS1/LSX/LSL/LSB/LSW/LSR, linked with all four pinned helpers. The differential covers all 29 source opcodes. |
| Byte emission `bcf4453a…` | Needs append and mutable byte-buffer lowering. |
| Stream root `55968948…` | Needs the remaining calls, stream I/O and host effects. |

The assembled validator covers the exact five-function dependency set
above. The next steps are the byte emitter and stream root. A C11-built
`run_frame` would still emit Rust for its input frames.

## Validator scope state

The fixture admits the actual validator's function/signature row only.
The request carries the validator's implementation, contract and
signature hashes, then four ordered helper implementation/contract pairs.
It checks the exact raw row digest and reuses the existing full-source
validator projector for admission. The C11 path consumes typed records
for the scope tail; it does not read the Rust projection.

The typed operations share the seven-byte operation/type/effect/operand
layout. They cover a conditional, a bounded loop, indexed U8 stores to
the 256-slot kind array, Usize increments, and resetting a Usize bound
and U8 closer. A closed block clears the local kind slots before the
closing record, resets the block bounds, records the closing kind, and
advances the index. An open block records the current kind and advances
the index. Outer kinds and mutable flags survive. The C test ABI checks
the array extent and scope bounds before writing a byte.

The test compiles the actual Rust projector's scope tail as a reference
for the C11 state transitions and checks every resulting array byte and
local value. It also executes the complete Rust projection on the
admitted guard and the rejected post-guard use of a local. Changed
store or loop operands, wrong links, missing bytes, or an invalid slice
extent refuse before any partial output or state mutation. This check
isolates the validator's scope tail. The assembled validator test also
exercises that tail through complete frames.

## Validator scalar operand rules

The LS1/LSX step admits the same exact v24 validator row through the
scope lowerer. Its seven-byte `VO1` rule records carry the opcode, result
kind, two required operand kinds, padding rule, guard-profile requirement
and special action. They describe the source match cases for `p`, `c`,
`+`, `-`, `*`, `t`, `i`, `q`, `<`, `=`, `b`, and `r`. Conditions
include prior-slot visibility, width-specific padding, and forward guard
successors. Dispatch stages updated block state locally. It commits
the result through the generated scope-tail function only after the
checks succeed.

The LS1/LSX frame differential compares the full Rust projection
with the assembled C11 entry. The test also inspects each refused
step for changes to kinds, mutability, block bounds, closer, index
and loop-exit state.

## LSL mutable locals and loop validation

The same authenticated rule table admits the six LSL operations
`m`, `n`, `s`, `w`, `x`, and `e`. The emitted C11 step checks
mutable I32 and Bool declarations, assignment to an existing mutable
slot of the same type, loop entry and exit targets, and the closing
backedge. It clears the exit flag when opening a loop. A successful
step records the type through the established scope tail, then commits
the mutable flag and loop state. Refused steps leave both slot arrays
and all control state unchanged.

The differential retains all 23,722 LS1/LSX frames and adds authentic
mutable-countdown frames, Bool mutation and multiple loops. Distinct
refusals exercise immutable and differently typed destinations,
nested blocks, a missing or mismatched exit, a wrong backedge and
a local used after loop closure.

## LSB and LSW storage rules

The authenticated validator table admits the small and wide declarations
`a` and `A`, array length and cursor checks `l` and `d`, byte
immediates and conversions `u`, `j`, and `k`, and byte reads and
writes `R` and `W`. It extends the same visible-slot and operand
checks used by LS1/LSX/LSL. A shared third-slot check resolves the I32
advance amount or U8 store value before committing validator state.
Wide capacities must be in 1 through 1,285. A zero operand in the
small declaration encodes a one-byte array.

Tests compare both storage profiles with the full Rust projection on
bounded byte mutations and curated input. They distinguish invalid
extent, array kind, index kind, value kind, missing prior slots,
unsupported profile and declarations inside a scope. The fixture also
checks a wide buffer frame with a loop, cursor advance and store.
Each refused step leaves its kind and mutability arrays, index, and
scope and exit state untouched. This is validation of frame types,
operands and encoded extent. Executing the array instructions is a
separate compiler-emission boundary.

## Borrowed slices, local calls, and assembled validation

The same rules now check LSR's `G` operands as an earlier borrowed
slice, an earlier I32 offset, and an earlier I32 fallback. Only
parameter zero of LSR has the borrowed-slice kind, and LSR requires
two parameters. LSW's `C` checks local callee slot zero, exact arity
0–2, the ordered I32 operand slots, and unused argument bytes.
Arity 255 denotes no selected callee. Reversing two visible I32 slots
remains valid for a two-argument call. The validator checks types
and arity and does not execute the call.

`emit_validator_c11` admits the authenticated validator and its ordered
bindings before emitting the frame entry. That entry checks the header
and span, walks records through the pinned offset and byte-read helpers,
and applies the typed rules and scope transitions. The C11 test calls
this entry for every frame and compares with the full existing Rust
projection on the same bytes and callee arity. It enumerates the source
match's 29 opcodes and compares them to the typed table. Malformed or
changed source rows and wrong helper pins refuse with empty output.
The frame corpus covers invalid header, extent, operand order and kind,
arity, forward reference, and padding as well as admitted frames.

## Scoped stdin compiler

The MCP-built `bootstrap-c11-O0` and `bootstrap-c11-O3` commands read a
single binary frame through the pinned stdlib input API. The fixture
uses the exact v24 validator implementation and contract and its
four pinned helpers. The LSC envelope contains a two-byte big-endian
helper length followed by an LSW helper and an LSW caller. It validates
the helper with no callee and validates
the caller against the helper's actual arity. Both bodies must lower
to supported typed records before it renders either function.

| Frame | Admitted operations in this stdin compiler |
| --- | --- |
| LS1 | `p c + - *` with zero, one or two I32 parameters |
| LSX | LS1 plus `t i q < = b r` |
| LSL | LSX plus `m n s w x e` |
| LSB | LSL plus `a u j k R W` |
| LSW | LSB plus `A l d` |
| LSR | LSX plus `G` with a borrowed byte slice and an I32 offset |
| LSC | An LSW helper and caller. The caller can also use `C` with 0–2 I32 operands. |

The v24 validator checks operands, scope, extent, and final I32 type.
The stdin compiler refuses operations outside the selected row. LSC owns its arrays separately in each function and passes only
I32 arguments across the call.

The same scalar renderer emits checked addition, subtraction and
multiplication, forward guards, and direct calls to the one helper
in the module. The LSL path adds typed I32 and Bool mutable slots,
assignment, and bounded frame validation of loop targets. C11
declarations, assignments, and `while`/`break` preserve slot
lifetime and transfer order. A taken break bypasses operations
in the rest of the loop body. Argument indices preserve the frame's
order. The caller uses the helper's `bool` result before reading the
written I32. Returning `-1` is independent of arithmetic failure. The translation
includes a C11 `main` accepting one decimal argument per scalar
parameter. The generated LSR executable instead takes one signed
offset argument and reads the borrowed bytes from its own stdin.
It passes the pointer and exact received length to its generated
function during that call. Empty input supplies a null pointer and
zero length. Up to 1,285 raw bytes are accepted and an oversize or
failed read exits 2. The frame and its runtime byte payload go to
separate processes. The compiler supports a 1,284-byte input limit.
The number of opcode records and fixed output fragments bound memory use
during translation. The command checks the final size before writing
any bytes. It returns 0 on success, 1 on refused input, or 2 on stream
I/O failure.

The differential builds the hosted compiler through MCP and sends
each direct frame profile to the same stdin entry. It derives the
opcode groups from the pinned v24 validator row and verifies that
each opcode admitted by each profile appears in a frame whose
generated C11 was compiled and executed. It compares
raw status, stdout and stderr with the existing Rust projector and
checked arithmetic expectations. Full C11 output is identical at O0
and O3. LS1 exercises checked arithmetic without guard operations.
LSX covers both outcomes of a guard, I32 and Bool copies,
equality, and a closed slot that cannot be read later. The comparison
also covers a reversed two-argument call, genuine `-1`, helper and
caller overflow, and input refusal with empty output.
The existing authored countdown frame exercises zero, one and multiple
iterations and checked accumulation. Separate cases cover a Bool
assignment observed after the backedge and an exit that skips an
otherwise overflowing instruction. Invalid assignment, loop exit
and backedge targets, and reads from a closed loop refuse before
writing C11.

The LSB and LSW paths use the same validator and typed renderer.
`a` and `A` declare independent fixed arrays initialized to zero.
`R` copies a byte to a U8 slot and `W` writes one byte after
checking the signed index. `u`, `j`, and `k` cover byte constants,
checked narrowing, and widening. LSW adds `l` for array length and
`d` for a checked cursor advance. Cursor advance allows the one-past
position. A read or write at that position refuses before indexing.
The C11 path computes the sum in I64 before checking capacity and
narrowing. The same storage rules apply within each LSC module body.

The storage comparison runs the existing 1,285-byte fill loop, separate
read and write bounds cases, cursor and narrowing failures, and an
overwrite that leaves a previously loaded byte and a second array
unchanged. Runtime bounds failures return status 1 from the generated
program. Invalid capacities and operand types return status 1 from the
compiler with empty stdout.
The borrowed-read differential projects the checked-in v24 opcode
reader from its pinned SPG implementation and signature. It checks an
empty span, binary bytes including NUL and high bytes, the exact maximum
input size, and negative and large offsets. Additional LSR frames verify
`INT32_MIN` and `INT32_MAX` as successful fallback values. The storage
call test reverses the I32 arguments and reads the caller's array again
after the callee has written to its own array.
This route covers direct binary frames through to a C11 executable
for the profiles above. The hosted fixture is built by the native
Rust backend. Reading a package directory, authenticating its source
closure, and rebuilding the compiler in C11 are separate milestones.

```sh
python3 -B draft/build/server/tests/bootstrap_c11_stdin_e2e.py \
  /absolute/path/to/llmlang-server --compiler-out /tmp/bootstrap-c11
python3 -c 'import sys; sys.stdout.buffer.write(bytes.fromhex("4c535801700000000063000000012d00010000"))' \
  | /tmp/bootstrap-c11/bootstrap-c11-O3 > /tmp/scalar.c
cc -std=c11 -O3 /tmp/scalar.c -o /tmp/scalar
/tmp/scalar 0
```

## Run the fixture

Use a compatible MCP server, Z3, Rust toolchain, and C compiler on
Linux x86-64. The test imports the fixture SPG after the v24 compiler,
builds both at O0 and O3, and links a small Rust adapter for byte I/O.
It compares emitted C bytes across both levels. A separately compiled
C11 consumer and a consumer of the existing Rust output run the same
inputs and must match status, stdout, and stderr. Cases cover all 256
valid offset indices, guard short-circuiting, checked addition and
multiplication overflow, and guarded reads from empty through
1,285-byte spans. Rejection tests cover the source projector's altered
bounds check, wrong pins, malformed LSR, and a valid LSR shape outside
this fixture. A refusal leaves stdout empty.

```sh
python3 -B draft/build/server/tests/bootstrap_lowering_e2e.py \
  /absolute/path/to/llmlang-server
python3 -B draft/build/server/tests/bootstrap_c11_span_e2e.py \
  /absolute/path/to/llmlang-server
python3 -B draft/build/server/tests/bootstrap_c11_validator_scope_e2e.py \
  /absolute/path/to/llmlang-server
```
